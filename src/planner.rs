use crate::{
    model::{Layout, MouseButton, Point, Rect},
    profiles::{InputDevice, Timing, TimingProfile},
    timeline::{
        Contact, EventKind, Generator, Key, MAX_DURATION_US, MAX_EVENTS, Timeline, TouchPhase,
        validate_layout,
    },
};
use anyhow::{Context, Result, ensure};
use rand::{RngExt, SeedableRng, rngs::SmallRng};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod typing;
pub use crate::model::TypingLanguage;
pub use typing::{KeyboardLayout, MistakeCharacters};

pub const GENERATOR_VERSION: u32 = 2;

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// Seeds the planner. Reuse the same recipe and generator version to reproduce a plan.
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Display snapshot for actions that use physical desktop coordinates.
    pub layout: Option<Layout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Starting pointer position for mouse paths, in signed physical desktop pixels.
    pub mouse_start: Option<Point>,
    #[cfg_attr(feature = "mcp", schemars(length(min = 1, max = 256)))]
    pub actions: Vec<Action>,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Wait {
        ms: u32,
    },
    MouseMove {
        target: Rect,
    },
    Click {
        target: Rect,
        #[serde(default)]
        button: MouseButton,
        #[serde(default = "once")]
        count: u8,
        #[serde(default)]
        hold_ms: Option<u32>,
        #[serde(default)]
        follow: Follow,
    },
    MouseDrag {
        from: Rect,
        to: Rect,
        #[serde(default)]
        button: MouseButton,
    },
    MouseButton {
        button: MouseButton,
        down: bool,
    },
    Scroll {
        #[serde(default)]
        target: Option<Rect>,
        delta: i16,
        #[serde(default)]
        horizontal: bool,
        #[serde(default = "once")]
        pulses: u8,
    },
    KeyTap {
        key: Key,
        #[serde(default)]
        hold_ms: Option<u32>,
    },
    KeyPress {
        key: Key,
        down: bool,
    },
    Chord {
        keys: Vec<Key>,
        #[serde(default)]
        hold_ms: Option<u32>,
    },
    TypeText {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        /// Allow seeded mistakes when true. False types the requested text even with a correction.
        /// When omitted, a supplied correction still applies.
        mistakes: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keyboard_layout: Option<KeyboardLayout>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        language: Option<TypingLanguage>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mistake_characters: Option<MistakeCharacters>,
        #[serde(default)]
        correction: Option<Correction>,
    },
    TouchTap {
        point: Point,
        #[serde(default = "once")]
        count: u8,
        #[serde(default)]
        hold_ms: Option<u32>,
    },
    TouchStroke {
        from: Point,
        to: Point,
        duration_ms: u32,
        #[serde(default)]
        flick: bool,
    },
    TwoFinger {
        center: Point,
        #[serde(default)]
        translation: Point,
        span_px: u32,
        #[serde(default = "unit_scale")]
        scale: f64,
        #[serde(default)]
        degrees: f64,
        duration_ms: u32,
    },
}

const fn once() -> u8 {
    1
}

const fn unit_scale() -> f64 {
    1.0
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Follow {
    #[default]
    Off,
    Settle,
    Park {
        target: Rect,
    },
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    pub after_chars: usize,
    pub wrong_ascii: String,
    #[serde(default)]
    pub pause_ms: Option<u32>,
}

pub fn plan(recipe: &Recipe) -> Result<Timeline> {
    plan_with_timing(recipe, None)
}

pub fn plan_profiled(recipe: &Recipe, profile: &TimingProfile) -> Result<Timeline> {
    profile.validate()?;
    plan_with_timing(recipe, Some(profile))
}

fn plan_with_timing(recipe: &Recipe, timing: Option<&TimingProfile>) -> Result<Timeline> {
    ensure!(
        (1..=256).contains(&recipe.actions.len()),
        "Supply 1 to 256 actions"
    );
    if let Some(layout) = &recipe.layout {
        validate_layout(layout)?;
    }
    let generator = timing.map_or(
        Generator::Baseline {
            version: GENERATOR_VERSION,
        },
        |profile| Generator::TimingProfile {
            version: profile.profile_version,
            device: profile.device,
            trained_unix_ms: profile.trained_unix_ms,
        },
    );
    let mut planner = Planner {
        timeline: Timeline::new(generator, recipe.seed, recipe.layout.clone()),
        timing,
        rng: SmallRng::seed_from_u64(recipe.seed),
        at_us: 0,
        cursor: recipe.mouse_start,
        placed_cursor: false,
    };
    for (i, action) in recipe.actions.iter().enumerate() {
        planner
            .action(action)
            .with_context(|| format!("Action {}", i + 1))?;
        ensure!(
            planner.at_us <= MAX_DURATION_US && planner.timeline.events.len() <= MAX_EVENTS,
            "Recipe exceeds the timeline duration or event limit"
        );
    }
    planner.timeline.validate()?;
    Ok(planner.timeline)
}

struct Planner<'a> {
    timing: Option<&'a TimingProfile>,
    timeline: Timeline,
    rng: SmallRng,
    at_us: u64,
    cursor: Option<Point>,
    placed_cursor: bool,
}

impl Planner<'_> {
    fn action(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Wait { ms } => self.wait(*ms),
            Action::MouseMove { target } => {
                self.delay(100, 260);
                self.move_to(*target)?;
            }
            Action::Click {
                target,
                button,
                count,
                hold_ms,
                follow,
            } => {
                ensure!((1..=2).contains(count), "Click count must be 1 or 2");
                self.delay(110, 290);
                self.move_to(*target)?;
                self.delay(25, 75);
                let hold = limit_duration(*hold_ms, 10_000)?;
                ensure!(
                    *count == 1 || hold.is_none_or(|ms| ms <= 150),
                    "Hold exceeds double-click timing"
                );
                for index in 0..*count {
                    if index != 0 {
                        self.delay(65, 115);
                    }
                    self.button(*button, true);
                    self.interval(hold, 48, 91);
                    self.button(*button, false);
                }
                self.follow(*follow)?;
            }
            Action::MouseDrag { from, to, button } => {
                self.delay(110, 260);
                self.move_to(*from)?;
                self.delay(25, 75);
                self.button(*button, true);
                self.delay(55, 110);
                self.move_to(*to)?;
                self.delay(38, 80);
                self.button(*button, false);
            }
            Action::MouseButton { button, down } => {
                self.place_cursor();
                self.button(*button, *down);
            }
            Action::Scroll {
                target,
                delta,
                horizontal,
                pulses,
            } => {
                ensure!(
                    *delta != 0 && (1..=32).contains(pulses),
                    "Invalid wheel delta or burst length"
                );
                self.delay(90, 230);
                if let Some(target) = target {
                    self.move_to(*target)?;
                    self.delay(25, 70);
                } else {
                    self.place_cursor();
                }
                for index in 0..*pulses {
                    if index != 0 {
                        self.delay(35, 100);
                    }
                    self.emit(EventKind::MouseWheel {
                        delta: *delta,
                        horizontal: *horizontal,
                    });
                }
            }
            Action::KeyTap { key, hold_ms } => {
                self.profile_delay(
                    InputDevice::Keyboard,
                    |p| p.reaction,
                    (105, 220),
                    (15, 5_000),
                );
                self.tap_keys(&[*key], limit_duration(*hold_ms, 10_000)?);
            }
            Action::KeyPress { key, down } => self.key(*key, *down),
            Action::Chord { keys, hold_ms } => {
                ensure!(
                    (2..=8).contains(&keys.len()),
                    "Supply 2 to 8 keys for a chord"
                );
                ensure!(
                    keys.iter().all(|key| matches!(key, Key::Scan { .. })),
                    "A chord requires physical scan codes"
                );
                self.profile_delay(
                    InputDevice::Keyboard,
                    |p| p.reaction,
                    (130, 270),
                    (15, 5_000),
                );
                self.tap_keys(keys, limit_duration(*hold_ms, 10_000)?);
            }
            Action::TypeText {
                text,
                mistakes,
                keyboard_layout,
                language,
                mistake_characters,
                correction,
            } => self.type_text(
                text,
                *mistakes,
                correction.as_ref(),
                typing::MistakeOptions {
                    layout: keyboard_layout.unwrap_or_default(),
                    language: *language,
                    characters: mistake_characters.unwrap_or_default(),
                },
            )?,
            Action::TouchTap {
                point,
                count,
                hold_ms,
            } => {
                ensure!((1..=2).contains(count), "Tap count must be 1 or 2");
                let hold = limit_duration(*hold_ms, 10_000)?;
                ensure!(
                    *count == 1 || hold.is_none_or(|ms| ms <= 150),
                    "Hold exceeds double-tap timing"
                );
                self.profile_delay(InputDevice::Touch, |p| p.reaction, (115, 300), (15, 5_000));
                for index in 0..*count {
                    if index != 0 {
                        self.profile_delay(InputDevice::Touch, |p| p.gap, (90, 140), (25, 300));
                    }
                    let max = if *count == 2 { 150 } else { 1_000 };
                    let ms = hold.unwrap_or_else(|| {
                        self.profile_ms(InputDevice::Touch, |p| p.hold, (65, 115), (15, max))
                    });
                    self.gesture(ms, |_| [*point]);
                }
            }
            Action::TouchStroke {
                from,
                to,
                duration_ms,
                flick,
            } => {
                limit_duration(Some(*duration_ms), 10_000)?;
                self.profile_delay(InputDevice::Touch, |p| p.reaction, (115, 270), (15, 5_000));
                self.gesture(*duration_ms, |t| {
                    [interpolate(*from, *to, if *flick { t } else { smooth(t) })]
                });
            }
            Action::TwoFinger {
                center,
                translation,
                span_px,
                scale,
                degrees,
                duration_ms,
            } => {
                limit_duration(Some(*duration_ms), 10_000)?;
                ensure!(
                    (8..=10_000).contains(span_px)
                        && (0.25..=4.0).contains(scale)
                        && (-360.0..=360.0).contains(degrees),
                    "Invalid two-finger span, scale, or rotation"
                );
                self.profile_delay(InputDevice::Touch, |p| p.reaction, (130, 310), (15, 5_000));
                self.gesture(*duration_ms, |t| {
                    let t = smooth(t);
                    let radius = f64::from(*span_px) * 0.5 * (1.0 + (*scale - 1.0) * t);
                    let (sin, cos) = (degrees.to_radians() * t).sin_cos();
                    let x = f64::from(center.x) + f64::from(translation.x) * t;
                    let y = f64::from(center.y) + f64::from(translation.y) * t;
                    [-1.0, 1.0]
                        .map(|sign| round_point(x + sign * radius * cos, y + sign * radius * sin))
                });
            }
        }
        Ok(())
    }

    fn emit(&mut self, event: EventKind) {
        self.timeline.push(self.at_us, event);
    }

    fn wait(&mut self, ms: u32) {
        self.at_us += u64::from(ms) * 1_000;
    }

    fn delay(&mut self, min: u32, max: u32) {
        let ms = self.rng.random_range(min..=max);
        self.wait(ms);
    }

    fn profile_ms(
        &mut self,
        device: InputDevice,
        metric: fn(&TimingProfile) -> Timing,
        fallback: (u32, u32),
        bounds: (u32, u32),
    ) -> u32 {
        match self.timing.filter(|p| p.device == device) {
            Some(profile) => metric(profile).sample(&mut self.rng, fallback, bounds),
            None => self.rng.random_range(fallback.0..=fallback.1),
        }
    }

    fn profile_delay(
        &mut self,
        device: InputDevice,
        metric: fn(&TimingProfile) -> Timing,
        fallback: (u32, u32),
        bounds: (u32, u32),
    ) {
        let ms = self.profile_ms(device, metric, fallback, bounds);
        self.wait(ms);
    }

    fn interval(&mut self, duration: Option<u32>, min: u32, max: u32) {
        match duration {
            Some(ms) => self.wait(ms),
            None => self.delay(min, max),
        }
    }

    fn button(&mut self, button: MouseButton, down: bool) {
        self.emit(EventKind::MouseButton { button, down });
    }

    fn key(&mut self, key: Key, down: bool) {
        self.emit(EventKind::Key { key, down });
    }

    fn tap_keys(&mut self, keys: &[Key], hold: Option<u32>) {
        for key in keys {
            self.key(*key, true);
        }
        if let Some(ms) = hold {
            self.wait(ms);
        } else {
            self.profile_delay(InputDevice::Keyboard, |p| p.hold, (60, 108), (5, 600));
        }
        for key in keys.iter().rev() {
            self.key(*key, false);
        }
    }

    fn place_cursor(&mut self) {
        if let Some(point) = self.cursor.filter(|_| !self.placed_cursor) {
            self.emit(EventKind::MouseMove { point });
            self.placed_cursor = true;
        }
    }

    fn move_to(&mut self, target: Rect) -> Result<()> {
        let layout = self
            .timeline
            .layout
            .as_ref()
            .context("Supply a display layout")?;
        let display = target_display(layout, target)?;
        let mid = target.center();
        let x = target.width() / 5;
        let y = target.height() / 5;
        let point = Point {
            x: mid.x + self.rng.random_range(-x..=x),
            y: mid.y + self.rng.random_range(-y..=y),
        };
        self.move_to_point(
            point,
            display,
            f64::from(target.width().min(target.height())),
        )
    }

    fn move_to_point(&mut self, point: Point, display: usize, width: f64) -> Result<()> {
        let layout = self
            .timeline
            .layout
            .as_ref()
            .context("Supply a display layout")?;
        let start = self
            .cursor
            .context("Supply mouse_start for mouse movement")?;
        let from = layout
            .display_at(start)
            .context("Mouse start is outside the displays")?;
        let route = route(layout, from, display, start, point)?;
        let total: f64 = route.iter().map(|(a, b, _)| a.distance(*b)).sum();
        self.place_cursor();
        let difficulty = (1.0 + total / width.max(1.0)).log2();
        let duration = (75.0 + 78.0 * difficulty) * self.rng.random_range(0.85..=1.15);
        for (a, b, bounds) in route {
            if a == b {
                continue;
            }
            let distance = a.distance(b);
            let ms = (duration * distance / total).round().max(1.0) as u32;
            let steps = ms.div_ceil(12);
            let start_us = self.at_us;
            let dx = f64::from(b.x - a.x);
            let dy = f64::from(b.y - a.y);
            let bend = self.rng.random_range(-0.08..=0.08) * (80.0 / distance).min(1.0);
            for index in 1..=steps {
                let t = smooth(f64::from(index) / f64::from(steps));
                let offset = (std::f64::consts::PI * t).sin() * bend;
                let sample = round_point(
                    f64::from(a.x) + dx * t - dy * offset,
                    f64::from(a.y) + dy * t + dx * offset,
                );
                let sample = bounds.map_or(sample, |rect| rect.clip_point(sample));
                self.at_us = start_us + u64::from(ms) * 1_000 * u64::from(index) / u64::from(steps);
                self.emit(EventKind::MouseMove { point: sample });
            }
        }
        self.cursor = Some(point);
        Ok(())
    }

    fn follow(&mut self, follow: Follow) -> Result<()> {
        match follow {
            Follow::Off => {}
            Follow::Park { target } => {
                self.delay(90, 235);
                self.move_to(target)?;
            }
            Follow::Settle => {
                let point = self.cursor.context("No cursor position to settle from")?;
                let layout = self
                    .timeline
                    .layout
                    .as_ref()
                    .context("Supply a display layout")?;
                let display = layout
                    .display_at(point)
                    .context("Cursor is outside the displays")?;
                let display_bounds = layout.displays[display].bounds;
                let scale = (f64::from(layout.displays[display].dpi) / 96.0).clamp(0.5, 5.0);
                let end = display_bounds.clip_point(round_point(
                    f64::from(point.x) + scale * self.rng.random_range(-4.0..=4.0),
                    f64::from(point.y) + scale * self.rng.random_range(-4.0..=4.0),
                ));
                self.delay(35, 115);
                self.move_to_point(end, display, 18.0)?;
            }
        }
        Ok(())
    }

    fn gesture<const N: usize>(&mut self, duration_ms: u32, path: impl Fn(f64) -> [Point; N]) {
        let frame = |points: [Point; N], phase| EventKind::TouchFrame {
            contacts: points
                .into_iter()
                .enumerate()
                .map(|(i, point)| Contact::new(i as u32 + 1, phase, point))
                .collect(),
        };
        let start = self.at_us;
        self.emit(frame(path(0.0), TouchPhase::Down));
        let frame_ms = self
            .timing
            .filter(|p| p.device == InputDevice::Touch)
            .map_or(16, |p| p.frame.sample(&mut self.rng, (16, 16), (4, 100)));
        let steps = duration_ms.div_ceil(frame_ms).max(2);
        // Windows expects the up frame at the last updated position.
        for index in 1..steps {
            self.at_us =
                start + u64::from(duration_ms) * 1_000 * u64::from(index) / u64::from(steps);
            self.emit(frame(
                path(f64::from(index) / f64::from(steps - 1)),
                TouchPhase::Move,
            ));
        }
        self.at_us = start + u64::from(duration_ms) * 1_000;
        self.emit(frame(path(1.0), TouchPhase::Up));
    }
}

fn limit_duration(value: Option<u32>, max: u32) -> Result<Option<u32>> {
    ensure!(
        value.is_none_or(|ms| (1..=max).contains(&ms)),
        "Duration must be 1 to {max} ms"
    );
    Ok(value)
}

fn target_display(layout: &Layout, target: Rect) -> Result<usize> {
    layout
        .displays
        .iter()
        .position(|display| {
            let b = display.bounds;
            b.left <= target.left
                && target.left < target.right
                && target.right <= b.right
                && b.top <= target.top
                && target.top < target.bottom
                && target.bottom <= b.bottom
        })
        .context("A target rectangle must be entirely within one display")
}

type Segment = (Point, Point, Option<Rect>);

fn route(
    layout: &Layout,
    from: usize,
    to: usize,
    start: Point,
    end: Point,
) -> Result<Vec<Segment>> {
    let mut parents = vec![None; layout.displays.len()];
    parents[from] = Some(from);
    let mut queue = VecDeque::from([from]);
    while let Some(current) = queue.pop_front() {
        if current == to {
            break;
        }
        for (neighbor, parent) in parents.iter_mut().enumerate() {
            if parent.is_none() && layout.seam(current, neighbor).is_some() {
                *parent = Some(current);
                queue.push_back(neighbor);
            }
        }
    }
    let mut monitors = vec![to];
    let mut current = to;
    while current != from {
        current =
            parents[current].context("No shared monitor edges connect the start and target")?;
        monitors.push(current);
    }
    monitors.reverse();

    let mut segments = Vec::new();
    let mut point = start;
    for pair in monitors.windows(2) {
        let (vertical, edge, first, last) = layout.seam(pair[0], pair[1]).expect("routed seam");
        let crossing = if vertical {
            Point {
                x: edge,
                y: end.y.clamp(first, last - 1),
            }
        } else {
            Point {
                x: end.x.clamp(first, last - 1),
                y: edge,
            }
        };
        let before = layout.displays[pair[0]].bounds;
        let exit = before.clip_point(crossing);
        let entry = layout.displays[pair[1]].bounds.clip_point(crossing);
        segments.push((point, exit, Some(before)));
        segments.push((exit, entry, None));
        point = entry;
    }
    segments.push((point, end, Some(layout.displays[to].bounds)));
    Ok(segments)
}

fn smooth(t: f64) -> f64 {
    t * t * t * (10.0 + t * (-15.0 + 6.0 * t))
}

fn interpolate(a: Point, b: Point, t: f64) -> Point {
    round_point(
        f64::from(a.x) * (1.0 - t) + f64::from(b.x) * t,
        f64::from(a.y) * (1.0 - t) + f64::from(b.y) * t,
    )
}

fn round_point(x: f64, y: f64) -> Point {
    Point {
        x: x.round() as i32,
        y: y.round() as i32,
    }
}

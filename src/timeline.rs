use crate::{
    model::{Condition, Layout, MouseButton, Point, Rect},
    profiles::InputDevice,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_EVENTS: usize = 100_000;
pub const MAX_DURATION_US: u64 = 30 * 60 * 1_000_000;
pub const MAX_TOUCH_CONTACTS: usize = 256;
pub const BUNDLE_VERSION: u32 = 1;

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PlanFile {
    Single(Timeline),
    Bundle {
        bundle_version: u32,
        plans: Vec<Timeline>,
    },
}

impl PlanFile {
    pub fn plans(&self) -> Result<&[Timeline]> {
        match self {
            Self::Single(plan) => Ok(std::slice::from_ref(plan)),
            Self::Bundle {
                bundle_version,
                plans,
            } => {
                ensure!(
                    *bundle_version == BUNDLE_VERSION,
                    "Unsupported plan bundle version {bundle_version}"
                );
                ensure!(!plans.is_empty(), "The plan bundle is empty");
                Ok(plans)
            }
        }
    }

    pub fn select(&self, round: Option<usize>) -> Result<&[Timeline]> {
        let plans = self.plans()?;
        match round {
            Some(round) => round
                .checked_sub(1)
                .and_then(|index| plans.get(index))
                .map(std::slice::from_ref)
                .with_context(|| format!("Round {round} does not exist")),
            None => Ok(plans),
        }
    }

    pub fn select_one(&self, round: Option<usize>) -> Result<&Timeline> {
        let plans = self.select(round)?;
        ensure!(plans.len() == 1, "Choose one round from the plan bundle");
        Ok(&plans[0])
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeline {
    pub schema_version: u32,
    pub generator: Generator,
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    pub events: Vec<Event>,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Generator {
    Baseline {
        version: u32,
    },
    TimingProfile {
        version: u32,
        device: InputDevice,
        trained_unix_ms: u64,
    },
    MouseModel {
        version: u32,
        trained_unix_ms: u64,
        fitted_layout_key: String,
        condition: Condition,
    },
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub t_us: u64,
    pub seq: usize,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventKind {
    MouseMove { point: Point },
    MouseButton { button: MouseButton, down: bool },
    MouseWheel { delta: i16, horizontal: bool },
    Key { key: Key, down: bool },
    TouchFrame { contacts: Vec<Contact> },
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Key {
    Scan {
        code: u8,
        #[serde(default)]
        extended: bool,
    },
    Unicode {
        unit: u16,
    },
}

impl Key {
    pub const fn scan(code: u8) -> Self {
        Self::Scan {
            code,
            extended: false,
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub id: u32,
    pub phase: TouchPhase,
    pub point: Point,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Rect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<u16>,
}

impl Contact {
    pub fn new(id: u32, phase: TouchPhase, point: Point) -> Self {
        Self {
            id,
            phase,
            point,
            area: None,
            pressure: None,
            orientation: None,
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

impl Timeline {
    pub fn new(generator: Generator, seed: u64, layout: Option<Layout>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            generator,
            seed,
            layout,
            events: Vec::new(),
        }
    }

    pub fn push(&mut self, t_us: u64, kind: EventKind) {
        self.events.push(Event {
            t_us,
            seq: self.events.len(),
            kind,
        });
    }

    pub fn duration_us(&self) -> u64 {
        self.events.last().map_or(0, |event| event.t_us)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == SCHEMA_VERSION,
            "Unsupported timeline schema version {}",
            self.schema_version
        );
        ensure!(
            !self.events.is_empty() && self.events.len() <= MAX_EVENTS,
            "A timeline must contain 1 to {MAX_EVENTS} events"
        );
        if let Some(layout) = &self.layout {
            validate_layout(layout)?;
        }
        let mut previous_us = 0;
        let mut state = InputState::default();
        for (seq, event) in self.events.iter().enumerate() {
            ensure!(
                event.seq == seq && (previous_us..=MAX_DURATION_US).contains(&event.t_us),
                "Event {} has an invalid timestamp or sequence number",
                seq + 1
            );
            previous_us = event.t_us;
            state
                .apply(&event.kind, self.layout.as_ref())
                .with_context(|| format!("Event {} at {} µs", seq + 1, event.t_us))?;
        }
        ensure!(
            state.presses.is_empty() && state.contacts.is_empty(),
            "The timeline ends with held input"
        );
        Ok(())
    }
}

pub fn validate_layout(layout: &Layout) -> Result<()> {
    ensure!(
        (1..=128).contains(&layout.displays.len()) && layout.outputs >= layout.displays.len(),
        "Invalid display count"
    );
    for display in &layout.displays {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = display.bounds;
        ensure!(
            (-1_000_000..=1_000_000).contains(&left)
                && (-1_000_000..=1_000_000).contains(&top)
                && (left + 1..=1_000_000).contains(&right)
                && (top + 1..=1_000_000).contains(&bottom)
                && (1..=65_535).contains(&display.dpi),
            "Invalid geometry for display {}",
            display.device
        );
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Press {
    Button(MouseButton),
    Key(Key),
}

#[derive(Default)]
pub(crate) struct InputState {
    presses: Vec<Press>,
    contacts: BTreeMap<u32, Contact>,
}

impl InputState {
    pub(crate) fn apply(&mut self, event: &EventKind, layout: Option<&Layout>) -> Result<()> {
        match event {
            EventKind::MouseMove { point } => {
                display_at(layout, *point)?;
            }
            EventKind::MouseButton { button, down } => self.press(Press::Button(*button), *down)?,
            EventKind::MouseWheel { delta, .. } => ensure!(*delta != 0, "Zero wheel delta"),
            EventKind::Key { key, down } => {
                match *key {
                    Key::Scan { code, .. } => {
                        ensure!((1..=0x7f).contains(&code), "Invalid physical scan code");
                    }
                    Key::Unicode { unit } => ensure!(unit != 0, "Invalid Unicode input unit"),
                }
                self.press(Press::Key(*key), *down)?;
            }
            EventKind::TouchFrame { contacts } => self.update_contacts(contacts, layout)?,
        }
        Ok(())
    }

    fn press(&mut self, press: Press, down: bool) -> Result<()> {
        match (down, self.presses.iter().position(|held| *held == press)) {
            (true, None) => self.presses.push(press),
            (false, Some(index)) => {
                self.presses.remove(index);
            }
            (true, Some(_)) => anyhow::bail!("{press:?} is already down"),
            (false, None) => anyhow::bail!("{press:?} was not pressed"),
        }
        Ok(())
    }

    fn update_contacts(&mut self, contacts: &[Contact], layout: Option<&Layout>) -> Result<()> {
        ensure!(
            (1..=MAX_TOUCH_CONTACTS).contains(&contacts.len()),
            "Invalid touch frame size"
        );
        let prior_display = self
            .contacts
            .first_key_value()
            .map(|(_, contact)| display_at(layout, contact.point))
            .transpose()?;
        let mut display = prior_display;
        let mut seen = BTreeSet::new();
        for contact in contacts {
            ensure!(
                contact.id != 0 && seen.insert(contact.id),
                "Invalid or repeated contact ID"
            );
            let current = display_at(layout, contact.point)?;
            ensure!(
                *display.get_or_insert(current) == current,
                "A touch gesture must stay within one display"
            );
            if let Some(area) = contact.area {
                ensure!(
                    area.contains(contact.point),
                    "Contact area must contain its point"
                );
            }
            ensure!(
                contact.pressure.is_none_or(|pressure| pressure <= 1024)
                    && contact.orientation.is_none_or(|angle| angle < 360),
                "Invalid touch pressure or orientation"
            );
            match (contact.phase, self.contacts.get(&contact.id)) {
                (TouchPhase::Down, None) | (TouchPhase::Move, Some(_)) => {}
                (TouchPhase::Up | TouchPhase::Cancel, Some(previous)) => {
                    ensure!(
                        contact.point == previous.point,
                        "A contact must lift at its last position"
                    );
                }
                _ => anyhow::bail!("Invalid touch lifecycle for contact {}", contact.id),
            }
        }
        ensure!(
            self.contacts.keys().all(|id| seen.contains(id)),
            "A touch frame must include every active contact"
        );
        for contact in contacts {
            match contact.phase {
                TouchPhase::Down | TouchPhase::Move => {
                    self.contacts.insert(contact.id, contact.clone());
                }
                TouchPhase::Up | TouchPhase::Cancel => {
                    self.contacts.remove(&contact.id);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn releases(self) -> Vec<EventKind> {
        let mut events = Vec::new();
        if !self.contacts.is_empty() {
            let contacts = self
                .contacts
                .into_values()
                .map(|mut contact| {
                    contact.phase = TouchPhase::Cancel;
                    contact
                })
                .collect();
            events.push(EventKind::TouchFrame { contacts });
        }
        events.extend(self.presses.into_iter().rev().map(|press| match press {
            Press::Button(button) => EventKind::MouseButton {
                button,
                down: false,
            },
            Press::Key(key) => EventKind::Key { key, down: false },
        }));
        events
    }
}

fn display_at(layout: Option<&Layout>, point: Point) -> Result<usize> {
    layout
        .context("Physical pixel coordinates require a display layout")?
        .display_at(point)
        .with_context(|| format!("Point ({}, {}) is outside the displays", point.x, point.y))
}

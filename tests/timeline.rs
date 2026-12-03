use anyhow::{Result, bail};
use mimetism::{
    model::{Display, Layout, MouseButton, Point, Rect},
    planner::{
        self, Action, Correction, Follow, KeyboardLayout, MistakeCharacters, Recipe, TypingLanguage,
    },
    scheduler::{self, Backend, Clock, Status},
    timeline::{Contact, EventKind, Generator, Key, Timeline, TouchPhase},
};
use std::cell::Cell;

fn display(device: &str, bounds: Rect, dpi: u32, primary: bool) -> Display {
    Display {
        device: device.into(),
        name: device.into(),
        bounds,
        primary,
        dpi,
        rotation_degrees: 0,
        refresh_hz: 60,
        digitizers: Vec::new(),
    }
}

fn small_layout() -> Layout {
    Layout {
        outputs: 1,
        displays: vec![display(
            "Primary",
            Rect::centered(Point { x: 320, y: 240 }, 640, 480),
            144,
            true,
        )],
    }
}

fn backspace_down(event: &EventKind) -> bool {
    matches!(event, EventKind::Key { key, down: true } if *key == Key::scan(0x0e))
}

fn typed_text(plan: &Timeline) -> Result<String> {
    let mut units = Vec::new();
    for event in &plan.events {
        if let EventKind::Key {
            key: Key::Unicode { unit },
            down: true,
        } = event.kind
        {
            units.push(unit);
        } else if backspace_down(&event.kind) {
            units.pop().expect("a repair must erase a typed letter");
        }
    }
    Ok(String::from_utf16(&units)?)
}

#[test]
fn seeded_mixed_recipe_round_trips_with_post_click_motion_and_corrected_text() -> Result<()> {
    let center = Point { x: 240, y: 185 };
    let target = Rect::centered(center, 76, 42);
    let parking = Rect::centered(Point { x: 590, y: 365 }, 24, 18);
    let recipe = Recipe {
        seed: 20,
        layout: Some(small_layout()),
        mouse_start: Some(Point { x: 60, y: 85 }),
        actions: vec![
            Action::Click {
                button: MouseButton::Left,
                target,
                count: 2,
                hold_ms: None,
                follow: Follow::Park { target: parking },
            },
            Action::TypeText {
                text: "Oi João ☀ 😀".into(),
                mistakes: None,
                keyboard_layout: None,
                language: None,
                mistake_characters: None,
                correction: Some(Correction {
                    after_chars: 5,
                    wrong_ascii: "zz".into(),
                    pause_ms: Some(350),
                }),
            },
            Action::TwoFinger {
                center,
                translation: Point { x: 48, y: 10 },
                span_px: 90,
                scale: 0.5,
                degrees: 30.0,
                duration_ms: 240,
            },
            Action::TouchStroke {
                from: center,
                to: Point { x: 270, y: 225 },
                duration_ms: 16,
                flick: true,
            },
        ],
    };
    let recipe = serde_json::from_slice::<Recipe>(&serde_json::to_vec(&recipe)?)?;
    let plan = planner::plan(&recipe)?;
    assert_eq!(plan, planner::plan(&recipe)?);
    assert_eq!(
        plan,
        serde_json::from_slice::<Timeline>(&serde_json::to_vec(&plan)?)?
    );

    let mut button_ups = Vec::new();
    let mut last_move = Point::default();
    let mut last_mouse_us = 0;
    let mut touch = None;
    for event in &plan.events {
        match &event.kind {
            EventKind::MouseMove { point } => {
                last_move = *point;
                last_mouse_us = event.t_us;
            }
            EventKind::MouseButton { down: true, .. } => assert!(target.contains(last_move)),
            EventKind::MouseButton { down: false, .. } => button_ups.push(event.t_us),
            EventKind::TouchFrame { contacts } => {
                touch = Some(contacts);
            }
            _ => {}
        }
    }
    assert_eq!(button_ups.len(), 2);
    assert!(last_mouse_us > button_ups[1] && parking.contains(last_move));
    assert_eq!(typed_text(&plan)?, "Oi João ☀ 😀");
    let final_contacts = touch.unwrap();
    assert_eq!(final_contacts[0].phase, TouchPhase::Up);
    assert_eq!(final_contacts[0].point, Point { x: 270, y: 225 });

    let report = scheduler::dry_run(&plan)?;
    assert_eq!(report.status, Status::Completed);
    assert!(report.cleanup.is_empty());
    assert_eq!(report.dispatches.len(), plan.events.len());
    for (actual, expected) in report.dispatches.iter().zip(&plan.events) {
        assert!(actual.accepted);
        assert_eq!(actual.seq, expected.seq);
        assert_eq!(actual.attempted_us, expected.t_us);
    }
    Ok(())
}

fn typing_plan(
    text: &str,
    seed: u64,
    mistakes: Option<bool>,
    correction: Option<Correction>,
) -> Result<Timeline> {
    planner::plan(&Recipe {
        seed,
        layout: None,
        mouse_start: None,
        actions: vec![Action::TypeText {
            text: text.into(),
            mistakes,
            keyboard_layout: None,
            language: None,
            mistake_characters: None,
            correction,
        }],
    })
}

#[test]
fn clean_typing_keeps_variable_timing_and_can_disable_a_scripted_correction() -> Result<()> {
    let text = "Please send the final draft.";
    let script = Correction {
        after_chars: 4,
        wrong_ascii: "zx".into(),
        pause_ms: Some(350),
    };
    let clean = typing_plan(text, 42, None, None)?;
    assert_eq!(
        clean,
        typing_plan(text, 42, Some(false), Some(script.clone()))?
    );
    assert_eq!(typed_text(&clean)?, text);
    assert!(!clean.events.iter().any(|event| backspace_down(&event.kind)));
    let (keystrokes, remainder) = clean.events.as_chunks::<2>();
    assert!(remainder.is_empty());
    let holds = keystrokes
        .iter()
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect::<Vec<_>>();
    assert!(holds.iter().all(|us| (60_000..=108_000).contains(us)));
    assert!(holds.iter().any(|&us| us != holds[0]));

    let scripted = typing_plan(text, 42, None, Some(script.clone()))?;
    assert_eq!(scripted, typing_plan(text, 42, Some(true), Some(script))?);
    assert_eq!(typed_text(&scripted)?, text);
    assert_eq!(
        scripted
            .events
            .iter()
            .filter(|event| backspace_down(&event.kind))
            .count(),
        2
    );
    Ok(())
}

#[test]
fn automatic_typing_mistakes_are_seeded_and_repaired_after_a_pause() -> Result<()> {
    let text = "Please check the schedule before sending the final confirmation. Olá, João 😀!";
    let mut exercised_repair = false;
    for seed in 0..16 {
        let plan = typing_plan(text, seed, Some(true), None)?;
        assert_eq!(typed_text(&plan)?, text);
        for (index, event) in plan.events.iter().enumerate() {
            if backspace_down(&event.kind)
                && matches!(
                    plan.events[index - 1].kind,
                    EventKind::Key {
                        key: Key::Unicode { .. },
                        down: false
                    }
                )
            {
                assert!(event.t_us - plan.events[index - 1].t_us >= 140_000);
                exercised_repair = true;
            }
        }
        assert_eq!(plan, typing_plan(text, seed, Some(true), None)?);
    }
    assert!(exercised_repair);

    let no_eligible_letters = "你好 😀";
    let plan = typing_plan(no_eligible_letters, 42, Some(true), None)?;
    assert_eq!(typed_text(&plan)?, no_eligible_letters);
    assert!(!plan.events.iter().any(|event| backspace_down(&event.kind)));
    Ok(())
}

fn configured_typing_plan(
    text: &str,
    seed: u64,
    layout: KeyboardLayout,
    language: Option<TypingLanguage>,
    characters: MistakeCharacters,
) -> Result<Timeline> {
    planner::plan(&Recipe {
        seed,
        layout: None,
        mouse_start: None,
        actions: vec![Action::TypeText {
            text: text.into(),
            mistakes: Some(true),
            keyboard_layout: Some(layout),
            language,
            mistake_characters: Some(characters),
            correction: None,
        }],
    })
}

fn repair_observations(plan: &Timeline) -> Result<Vec<(String, u64)>> {
    let mut units = Vec::new();
    let mut repairs = Vec::new();
    let mut erasing = false;
    for (index, event) in plan.events.iter().enumerate() {
        if let EventKind::Key {
            key: Key::Unicode { unit },
            down: true,
        } = event.kind
        {
            erasing = false;
            units.push(unit);
        } else if backspace_down(&event.kind) {
            if !erasing {
                repairs.push((
                    String::from_utf16(&units)?,
                    event.t_us - plan.events[index - 1].t_us,
                ));
            }
            erasing = true;
            units.pop().expect("a repair must erase a typed character");
        }
    }
    Ok(repairs)
}

#[test]
fn automatic_typing_can_overlap_neighbor_keys_and_repair_a_missed_shift() -> Result<()> {
    let text = "+".repeat(80);
    let mut found_overlap = false;
    let mut found_modifier = false;
    for seed in 0..16 {
        let plan = configured_typing_plan(
            &text,
            seed,
            KeyboardLayout::Us,
            None,
            MistakeCharacters::Any,
        )?;
        assert_eq!(typed_text(&plan)?, text);
        found_overlap |= plan.events.windows(2).any(|events| {
            events.iter().all(|event| {
                matches!(
                    event.kind,
                    EventKind::Key {
                        key: Key::Unicode { .. },
                        down: true
                    }
                )
            })
        });
        found_modifier |= repair_observations(&plan)?
            .iter()
            .any(|(text, _)| text.ends_with('='));
    }
    assert!(found_overlap && found_modifier);
    Ok(())
}

#[test]
fn language_errors_and_omissions_show_later_repairs() -> Result<()> {
    let cases = [
        (
            "schedule",
            "calendar",
            KeyboardLayout::Us,
            TypingLanguage::English,
        ),
        (
            "sessão",
            "seção",
            KeyboardLayout::Abnt2,
            TypingLanguage::BrazilianPortuguese,
        ),
        (
            "compte",
            "conte",
            KeyboardLayout::Azerty,
            TypingLanguage::French,
        ),
    ];
    let mut saw_omission = false;
    for (word, alternative, layout, language) in cases {
        let shortened: Vec<String> = word
            .char_indices()
            .map(|(index, ch)| format!("{}{}", &word[..index], &word[index + ch.len_utf8()..]))
            .collect();
        let mut saw_word = false;
        for seed in 0..256 {
            let plan = configured_typing_plan(
                word,
                seed,
                layout,
                Some(language),
                MistakeCharacters::Letters,
            )?;
            assert_eq!(typed_text(&plan)?, word);
            for (visible, pause) in repair_observations(&plan)? {
                if visible == alternative {
                    assert!(pause >= 380_000);
                    saw_word = true;
                } else if !word.starts_with(&visible)
                    && shortened
                        .iter()
                        .any(|candidate| candidate.starts_with(&visible))
                    && pause >= 260_000
                {
                    saw_omission = true;
                }
            }
            if saw_word && saw_omission {
                break;
            }
        }
        assert!(saw_word, "expected an alternative for {word}");
    }
    assert!(saw_omission);
    Ok(())
}

#[test]
fn numeric_and_letter_filters_keep_repairs_inside_the_selected_character_class() -> Result<()> {
    let digits = "0123456789".repeat(4);
    let mixed = "Schedule 1234+ before sending.";
    let mut saw_numeric_repair = false;
    for seed in 0..16 {
        let plan = configured_typing_plan(
            &digits,
            seed,
            KeyboardLayout::Azerty,
            Some(TypingLanguage::French),
            MistakeCharacters::Numbers,
        )?;
        assert_eq!(typed_text(&plan)?, digits);
        for event in &plan.events {
            match event.kind {
                EventKind::Key {
                    key: Key::Unicode { unit },
                    down: true,
                } => {
                    assert!((u16::from(b'0')..=u16::from(b'9')).contains(&unit));
                }
                _ if backspace_down(&event.kind) => saw_numeric_repair = true,
                _ => {}
            }
        }
        let plan = configured_typing_plan(
            mixed,
            seed,
            KeyboardLayout::Us,
            Some(TypingLanguage::English),
            MistakeCharacters::Letters,
        )?;
        assert_eq!(typed_text(&plan)?, mixed);
        let typed_symbols: String = plan
            .events
            .iter()
            .filter_map(|event| match event.kind {
                EventKind::Key {
                    key: Key::Unicode { unit },
                    down: true,
                } => char::from_u32(u32::from(unit)),
                _ => None,
            })
            .filter(|ch| !ch.is_alphabetic())
            .collect();
        assert_eq!(typed_symbols, " 1234+  .");
    }
    assert!(saw_numeric_repair);
    Ok(())
}

#[test]
fn mouse_moves_through_connected_monitor_edges_and_rejects_a_desktop_gap() -> Result<()> {
    let bounds = [
        Rect {
            left: -200,
            top: 0,
            right: 0,
            bottom: 120,
        },
        Rect {
            left: 0,
            top: 82,
            right: 120,
            bottom: 182,
        },
        Rect {
            left: 80,
            top: 182,
            right: 270,
            bottom: 302,
        },
    ];
    let mut recipe = Recipe {
        seed: 42,
        mouse_start: Some(Point { x: -170, y: 25 }),
        actions: vec![Action::MouseMove {
            target: Rect::centered(Point { x: 185, y: 247 }, 12, 12),
        }],
        layout: Some(Layout {
            outputs: 3,
            displays: vec![
                display("Left", bounds[0], 96, false),
                display("Bridge", bounds[1], 144, true),
                display("Right", bounds[2], 192, false),
            ],
        }),
    };
    let plan = planner::plan(&recipe)?;
    let layout = plan.layout.as_ref().unwrap();
    let mut route: Vec<_> = plan
        .events
        .iter()
        .filter_map(|e| {
            let EventKind::MouseMove { point } = e.kind else {
                return None;
            };
            Some(layout.display_at(point).unwrap())
        })
        .collect();
    route.dedup();
    assert_eq!(route, vec![0, 1, 2]);
    recipe.layout.as_mut().unwrap().displays.remove(1);
    assert!(
        format!("{:#}", planner::plan(&recipe).unwrap_err()).contains("No shared monitor edges")
    );
    Ok(())
}

fn schedule() -> Timeline {
    let mut plan = Timeline::new(Generator::Baseline { version: 1 }, 2, Some(small_layout()));
    let keyboard = |down| EventKind::Key {
        key: Key::scan(0x1d),
        down,
    };
    let button = |down| EventKind::MouseButton {
        button: MouseButton::Left,
        down,
    };
    let frame = |phase| EventKind::TouchFrame {
        contacts: vec![
            Contact::new(1, phase, Point { x: 250, y: 130 }),
            Contact::new(2, phase, Point { x: 290, y: 130 }),
        ],
    };
    plan.push(2_000, keyboard(true));
    plan.push(2_000, button(true));
    plan.push(2_000, frame(TouchPhase::Down));
    plan.push(20_000, frame(TouchPhase::Move));
    plan.push(40_000, frame(TouchPhase::Up));
    plan.push(45_000, button(false));
    plan.push(45_000, keyboard(false));
    plan
}

#[test]
fn rejects_unbalanced_input_and_inconsistent_touch_frames() {
    let plan = schedule();
    assert!(plan.validate().is_ok());

    let mut invalid = plan.clone();
    invalid.events[1].seq = 0;
    assert!(format!("{:#}", invalid.validate().unwrap_err()).contains("timestamp or sequence"));
    let mut invalid = plan.clone();
    invalid.events.pop();
    assert!(format!("{:#}", invalid.validate().unwrap_err()).contains("ends with held input"));
    let mut invalid = plan.clone();
    let EventKind::TouchFrame { contacts } = &mut invalid.events[3].kind else {
        unreachable!()
    };
    contacts.pop();
    assert!(format!("{:#}", invalid.validate().unwrap_err()).contains("every active contact"));
    let mut invalid = plan;
    let EventKind::TouchFrame { contacts } = &mut invalid.events[4].kind else {
        unreachable!()
    };
    contacts[0].point.x += 1;
    assert!(format!("{:#}", invalid.validate().unwrap_err()).contains("lift at its last position"));
}

#[derive(Default)]
struct SimulatedClock(Cell<u64>);

impl Clock for &SimulatedClock {
    fn now_us(&self) -> u64 {
        self.0.get()
    }

    fn wait_us(&mut self, us: u64) {
        self.0.set(self.0.get() + us);
    }
}

#[derive(Default)]
struct Recorder {
    accepted: Vec<EventKind>,
    releases: Vec<EventKind>,
    fail_at: Option<usize>,
}

impl Backend for Recorder {
    fn dispatch(&mut self, event: &EventKind) -> Result<()> {
        if self.fail_at == Some(self.accepted.len()) {
            bail!("Synthetic dispatch failure");
        }
        self.accepted.push(event.clone());
        Ok(())
    }

    fn release(&mut self, event: &EventKind) -> Result<()> {
        self.releases.push(event.clone());
        if self.fail_at.is_some() && matches!(event, EventKind::TouchFrame { .. }) {
            bail!("Synthetic cleanup failure");
        }
        Ok(())
    }
}

#[test]
fn cancellation_and_dispatch_failure_release_every_accepted_hold() -> Result<()> {
    let plan = schedule();
    for failing in [false, true] {
        let mut backend = Recorder {
            fail_at: failing.then_some(3),
            ..Default::default()
        };
        let clock = SimulatedClock::default();
        let report = scheduler::play(&plan, &mut backend, &mut &clock, || {
            !failing && clock.0.get() >= 10_000
        })?;

        assert_eq!(
            report.status,
            if failing {
                Status::Failed
            } else {
                Status::Cancelled
            }
        );
        assert_eq!(backend.accepted.len(), 3);
        assert_eq!(report.dispatches.len(), if failing { 4 } else { 3 });
        assert_eq!(report.dispatches.last().unwrap().accepted, !failing);
        assert_eq!(report.cleanup.len(), 3);
        assert_eq!(report.cleanup[0].accepted, !failing);
        assert!(report.cleanup[1..].iter().all(|release| release.accepted));
        let EventKind::TouchFrame { contacts } = &backend.releases[0] else {
            unreachable!()
        };
        assert_eq!(contacts.len(), 2);
        assert!(
            contacts
                .iter()
                .all(|contact| contact.phase == TouchPhase::Cancel)
        );
        assert_eq!(backend.releases[1], plan.events[5].kind);
        assert_eq!(backend.releases[2], plan.events[6].kind);
    }
    Ok(())
}

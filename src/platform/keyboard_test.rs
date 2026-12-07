use crate::model::{Task, TypingLanguage};
use anyhow::{Result, ensure};
use mimetism::{
    planner::{Action, Recipe, plan_profiled},
    profiles::{InputDevice, TimingProfile},
    timeline::{BUNDLE_VERSION, EventKind, Key, PlanFile, Timeline},
};
use serde::{Deserialize, Serialize};

pub const REPORT_FILE: &str = "keyboard-validation.json";

#[derive(Deserialize, Serialize)]
pub(super) struct Report {
    pub trained_unix_ms: u64,
    pub rounds: Vec<TestRound>,
}

impl Report {
    pub fn plan_file(&self) -> PlanFile {
        PlanFile::Bundle {
            bundle_version: BUNDLE_VERSION,
            plans: self.rounds.iter().map(|round| round.plan.clone()).collect(),
        }
    }
}

#[derive(Deserialize, Serialize)]
pub(super) struct TestRound {
    pub task: Task,
    pub prompt: String,
    pub typed: String,
    pub plan: Timeline,
}

pub(super) struct Run {
    pub report: Report,
    index: usize,
    applied: usize,
    started: u64,
    next_at: Option<u64>,
    text: Vec<u16>,
}

impl Run {
    pub fn new(
        profile: &TimingProfile,
        languages: &[TypingLanguage],
        started: u64,
        seed: u64,
    ) -> Result<Self> {
        ensure!(
            profile.device == InputDevice::Keyboard && !languages.is_empty(),
            "Keyboard tests require a keyboard profile and at least one typing language"
        );
        let rounds = languages
            .iter()
            .copied()
            .cycle()
            .take(super::replay::UI_ROUNDS)
            .enumerate()
            .map(|(index, language)| {
                let sentences = language.sentences();
                let prompt = sentences[index / languages.len() % sentences.len()].to_owned();
                let plan = plan_profiled(
                    &Recipe {
                        seed: seed.wrapping_add(index as u64),
                        layout: None,
                        mouse_start: None,
                        actions: vec![Action::TypeText {
                            text: prompt.clone(),
                            mistakes: Some(false),
                            keyboard_layout: None,
                            language: Some(language),
                            mistake_characters: None,
                            correction: None,
                        }],
                    },
                    profile,
                )?;
                Ok(TestRound {
                    task: language.copy_task(),
                    prompt,
                    typed: String::new(),
                    plan,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            report: Report {
                trained_unix_ms: profile.trained_unix_ms,
                rounds,
            },
            index: 0,
            applied: 0,
            started,
            next_at: None,
            text: Vec::new(),
        })
    }

    pub fn current(&self) -> Option<(usize, &TestRound)> {
        self.report
            .rounds
            .get(self.index)
            .map(|round| (self.index + 1, round))
    }

    pub fn tick(&mut self, now: u64) -> bool {
        if let Some(next) = self.next_at {
            if now < next {
                return false;
            }
            self.index += 1;
            self.started = now;
            self.applied = 0;
            self.next_at = None;
            self.text.clear();
            return true;
        }
        let Some(round) = self.report.rounds.get_mut(self.index) else {
            return false;
        };
        let old_len = self.text.len();
        let elapsed = now.saturating_sub(self.started);
        for event in round.plan.events[self.applied..]
            .iter()
            .take_while(|event| event.t_us <= elapsed)
        {
            if let EventKind::Key {
                key: Key::Unicode { unit },
                down: true,
            } = event.kind
            {
                self.text.push(unit);
            }
            self.applied += 1;
        }
        if self.applied == round.plan.events.len() {
            self.next_at = Some(now + 450_000);
        }
        let changed = old_len != self.text.len();
        if changed {
            round.typed = String::from_utf16_lossy(&self.text);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mimetism::timeline::Generator;

    #[test]
    fn keyboard_replay_uses_fitted_timing_and_reproduces_multilingual_text() {
        let mut profile =
            TimingProfile::empty(InputDevice::Keyboard, uuid::Uuid::new_v4().to_string());
        profile.trained_unix_ms = 17;
        profile
            .trial_ids
            .extend((0..3).map(|_| uuid::Uuid::new_v4().to_string()));
        profile.reaction.record(450_000, 15, 5000);
        profile.hold.record(80_000, 5, 1000);
        profile.gap.record(120_000, 5, 1000);
        let languages = [TypingLanguage::BrazilianPortuguese, TypingLanguage::French];
        let mut run = Run::new(&profile, &languages, 0, 29).unwrap();
        assert!(!run.tick(449_999));
        assert!(run.tick(450_000));
        assert_eq!(run.current().unwrap().1.typed, "O");
        for now in (460_000..60_000_000).step_by(10_000) {
            run.tick(now);
            if run.current().is_none() {
                break;
            }
        }
        assert!(run.current().is_none());
        assert_eq!(run.report.rounds.len(), super::super::replay::UI_ROUNDS);
        for (index, round) in run.report.rounds.iter().enumerate() {
            assert_eq!(round.task, languages[index % languages.len()].copy_task());
            assert_eq!(round.typed, round.prompt);
            assert!(matches!(
                round.plan.generator,
                Generator::TimingProfile {
                    device: InputDevice::Keyboard,
                    trained_unix_ms: 17,
                    ..
                }
            ));
        }
        assert_eq!(
            run.report.plan_file().plans().unwrap().len(),
            run.report.rounds.len()
        );
    }
}

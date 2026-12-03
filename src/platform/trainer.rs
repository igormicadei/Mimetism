use super::{App, Page, enable, export_path, replay, win};
use crate::{
    storage::{self, Collection},
    training::{Audit, PROFILE_FILE, Profile, ValidationReport},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNA, ShowWindow};

pub(super) struct Trainer {
    pub audit: Audit,
    pub profile: Option<Profile>,
    pub validation: Option<ValidationReport>,
    pub note: String,
    job: Option<Receiver<Result<Profile>>>,
}

impl Trainer {
    pub fn is_training(&self) -> bool {
        self.job.is_some()
    }
}

impl App {
    pub(super) fn refresh_workspace_controls(&self) {
        let s = &self.selector;
        let trainer = self.trainer.as_ref();
        let is_busy = trainer.is_some_and(Trainer::is_training);
        let collecting = self.page == Page::Collect;
        let toggle = |handle, visible| unsafe {
            ShowWindow(handle, if visible { SW_SHOWNA } else { SW_HIDE });
        };
        for handle in [
            s.setup, s.tasks, s.displays, s.start, s.practice, s.coverage, s.folder, s.export,
            s.delete,
        ]
        .into_iter()
        .chain(s.groups)
        {
            toggle(handle, collecting);
        }
        toggle(s.train_model, self.page == Page::Train);
        toggle(s.validate_model, self.page == Page::Inference);
        toggle(s.export_plans, self.page == Page::Inference);
        enable(s.collection, !is_busy && self.job.is_none());
        enable(
            s.delete,
            !is_busy && self.collection.is_some() && self.job.is_none(),
        );
        enable(
            s.train_model,
            !is_busy && trainer.is_some_and(|trainer| trainer.audit.recognized >= 3),
        );
        enable(
            s.validate_model,
            !is_busy
                && trainer
                    .and_then(|t| t.profile.as_ref())
                    .is_some_and(|p| !p.conditions(&self.layout).is_empty()),
        );
        enable(
            s.export_plans,
            !is_busy
                && trainer
                    .and_then(|t| t.validation.as_ref())
                    .is_some_and(|r| !r.results.is_empty()),
        );
        win::set_text(
            s.train_model,
            if is_busy {
                "Training…"
            } else {
                "Train mouse model"
            },
        );
        for tab in s.nav {
            self.invalidate(tab);
        }
    }

    pub(super) fn navigate(&mut self, page: Page) {
        self.page = page;
        if page != Page::Collect && self.trainer.is_none() {
            self.load_selected_trainer();
        }
        self.refresh_selector();
    }

    pub(super) fn load_selected_trainer(&mut self) {
        let Some(collection) = &self.collection else {
            return;
        };
        let mut trainer = Trainer {
            audit: Audit::from_collection(collection),
            profile: None,
            validation: None,
            note: String::new(),
            job: None,
        };
        if collection.path.join(PROFILE_FILE).is_file() {
            match Profile::load(&collection.path) {
                Ok(profile) if profile.collection_id == collection.manifest.collection_id => {
                    trainer.validation = storage::read_json::<ValidationReport>(
                        &collection.path.join(replay::VALIDATION_FILE),
                    )
                    .ok()
                    .filter(|report| report.trained_unix_ms == profile.trained_unix_ms);
                    trainer.profile = Some(profile);
                }
                Ok(_) => {
                    trainer.note = "The saved profile belongs to a different collection.".into()
                }
                Err(error) => trainer.note = format!("Could not open the saved profile. {error:#}"),
            }
        }
        self.trainer = Some(trainer);
    }

    pub(super) fn start_model_training(&mut self) -> Result<()> {
        let collection = self
            .collection
            .as_ref()
            .context("Select a saved collection first")?;
        let trainer = self
            .trainer
            .as_mut()
            .context("Open the mouse model screen first")?;
        ensure!(trainer.job.is_none(), "Training is already running");
        let root = self.root.clone();
        let collection_id = collection.manifest.collection_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        trainer.job = Some(rx);
        trainer.note = "Checking the trial files and fitting the mouse model…".into();
        thread::spawn(move || {
            let fit = || -> Result<Profile> {
                let collection = Collection::open(&root, &collection_id)?;
                let trained = Profile::train(&collection)?;
                trained.save(&collection.path)?;
                Ok(trained)
            };
            let _ = tx.send(fit());
        });
        self.refresh_workspace_controls();
        self.invalidate(self.main);
        Ok(())
    }

    pub(super) fn poll_model_training(&mut self) {
        let Some(trainer) = &mut self.trainer else {
            return;
        };
        let Some(job) = &trainer.job else {
            return;
        };
        match job.try_recv() {
            Ok(Ok(profile)) => {
                trainer.note = "Profile saved to this collection.".into();
                trainer.validation = None;
                trainer.profile = Some(profile);
            }
            Ok(Err(error)) => trainer.note = format!("Training failed. {error:#}"),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => trainer.note = "The training worker stopped.".into(),
        }
        trainer.job = None;
        self.refresh_workspace_controls();
        self.invalidate(self.main);
    }

    pub(super) fn start_model_validation(&mut self) -> Result<()> {
        let trainer = self
            .trainer
            .as_ref()
            .context("Open the mouse model screen first")?;
        ensure!(
            trainer.job.is_none() && self.playback.is_none(),
            "Wait for the current operation to finish"
        );
        let profile = trainer
            .profile
            .as_ref()
            .context("Train a mouse model first")?;
        let run = replay::Run::new(profile, &self.layout, replay::UI_ROUNDS)?;
        let participants: BTreeSet<_> =
            run.conditions.iter().flat_map(|c| [c.from, c.to]).collect();
        self.rounds_left = run.conditions.len();
        self.level_round = 0;
        self.practice = false;
        self.paused = false;
        self.note.clear();
        self.open_screens(&participants)?;
        self.playback = Some(run);
        self.next_round()
    }

    pub(super) fn finish_model_validation(&mut self) -> Result<()> {
        let Some(run) = self.playback.take() else {
            return Ok(());
        };
        let collection = self.collection.as_ref().context("Collection closed")?;
        let trainer = self.trainer.as_mut().context("Mouse trainer closed")?;
        let report = run.report(&self.layout);
        if report.results.is_empty() {
            trainer.note = "Validation paused before a round finished.".into();
            return Ok(());
        }
        storage::write_json(&collection.path.join(replay::VALIDATION_FILE), &report)?;
        trainer.note = if self.paused {
            format!("{} Completed tests saved.", self.note)
        } else {
            "Validation complete. Replay results saved.".into()
        };
        trainer.validation = Some(report);
        Ok(())
    }

    pub(super) fn export_model_plans(&mut self) -> Result<()> {
        let trainer = self.trainer.as_mut().context("Select a saved collection")?;
        let profile = trainer
            .profile
            .as_ref()
            .context("Train a mouse model first")?;
        let report = trainer
            .validation
            .as_ref()
            .context("Run the inference tests first")?;
        let plans = report.plan_file(profile, Some(&self.layout))?;
        if let Some(path) = export_path(
            self.main,
            &self.root,
            "mouse-plans.json",
            "json",
            "Input plans",
        )? {
            storage::write_json(&path, &plans)?;
            let count = report.results.len();
            let noun = if count == 1 { "plan" } else { "plans" };
            trainer.note = format!("Exported {count} test {noun}.");
            self.invalidate(self.main);
        }
        Ok(())
    }
}

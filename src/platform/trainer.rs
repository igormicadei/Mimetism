use super::{App, Page, dialog, enable, export_path, profile_file_dialog, replay, win};
use crate::{
    model::Status,
    profile_store::{StoredProfile, matches_device},
    storage::{self, Collection},
    training::{Audit, PROFILE_FILE, Profile, ValidationReport},
};
use anyhow::{Context, Result, ensure};
use mimetism::profiles::{InputDevice, TimingProfile};
use std::{
    collections::BTreeSet,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CB_GETCURSEL, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, SW_HIDE, SW_SHOWNA, ShowWindow,
};

pub(super) struct Trainer {
    pub audit: Audit,
    pub profile: Option<Profile>,
    pub validation: Option<ValidationReport>,
    pub note: String,
    timing: [Option<TimingProfile>; 2],
    counts: [usize; 2],
    sessions: [usize; 2],
    job: Option<Receiver<Result<StoredProfile>>>,
}

impl Trainer {
    pub fn is_training(&self) -> bool {
        self.job.is_some()
    }

    pub fn timing(&self, device: InputDevice) -> Option<&TimingProfile> {
        match device {
            InputDevice::Keyboard => self.timing[0].as_ref(),
            InputDevice::Touch => self.timing[1].as_ref(),
            InputDevice::Mouse => None,
        }
    }

    pub fn recognized(&self, device: InputDevice) -> usize {
        match device {
            InputDevice::Mouse => self.audit.recognized,
            InputDevice::Keyboard => self.counts[0],
            InputDevice::Touch => self.counts[1],
        }
    }

    pub fn sessions(&self, device: InputDevice) -> usize {
        match device {
            InputDevice::Mouse => self.audit.sessions,
            InputDevice::Keyboard => self.sessions[0],
            InputDevice::Touch => self.sessions[1],
        }
    }

    pub fn refresh_counts(&mut self, collection: &Collection) {
        self.audit = Audit::from_collection(collection);
        for (index, device) in [InputDevice::Keyboard, InputDevice::Touch]
            .into_iter()
            .enumerate()
        {
            let eligible = collection.summaries.iter().filter(|round| {
                round.usable()
                    && round.status == Status::Recognized
                    && matches_device(round.trial.condition.task, device)
            });
            self.counts[index] = eligible.clone().count();
            self.sessions[index] = eligible
                .map(|r| &r.session_id)
                .collect::<BTreeSet<_>>()
                .len();
        }
    }

    fn has_profile(&self, device: InputDevice) -> bool {
        if device == InputDevice::Mouse {
            self.profile.is_some()
        } else {
            self.timing(device).is_some()
        }
    }

    fn set_profile(&mut self, value: StoredProfile) {
        match value {
            StoredProfile::Mouse(mouse) => {
                self.profile = Some(*mouse);
                self.validation = None;
            }
            StoredProfile::Timing(profile) => {
                let index = usize::from(profile.device == InputDevice::Touch);
                self.timing[index] = Some(profile);
            }
        }
    }
}

impl App {
    pub(super) fn profile_device(&self) -> InputDevice {
        let index = win::send(self.selector.profile_device, CB_GETCURSEL, 0, 0).max(0) as usize;
        InputDevice::ALL.get(index).copied().unwrap_or_default()
    }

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
        for handle in [
            s.profile_device,
            s.train_model,
            s.fine_tune,
            s.import_profile,
            s.export_profile,
        ] {
            toggle(handle, self.page == Page::Train);
        }
        toggle(s.validate_model, self.page == Page::Inference);
        toggle(s.export_plans, self.page == Page::Inference);
        enable(s.collection, !is_busy && self.job.is_none());
        enable(
            s.delete,
            !is_busy && self.collection.is_some() && self.job.is_none(),
        );
        let device = self.profile_device();
        let ready = !is_busy && self.job.is_none() && self.collection.is_some();
        let has_profile = trainer.is_some_and(|trainer| trainer.has_profile(device));
        let recognized = trainer.map_or(0, |trainer| trainer.recognized(device));
        enable(s.profile_device, !is_busy);
        enable(s.train_model, ready && recognized >= 3);
        enable(s.fine_tune, ready && has_profile && recognized > 0);
        enable(s.import_profile, ready);
        enable(s.export_profile, ready && has_profile);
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
                "Train fresh"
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
            audit: Audit::default(),
            profile: None,
            validation: None,
            note: String::new(),
            timing: [None, None],
            counts: [0; 2],
            sessions: [0; 2],
            job: None,
        };
        trainer.refresh_counts(collection);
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
        for device in [InputDevice::Keyboard, InputDevice::Touch] {
            let path = collection.path.join(device.file_name());
            if path.is_file() {
                match StoredProfile::read(device, &path) {
                    Ok(profile) => trainer.set_profile(profile),
                    Err(error) => {
                        trainer.note =
                            format!("Could not open the {} profile. {error:#}", device.label())
                    }
                }
            }
        }
        self.trainer = Some(trainer);
    }

    pub(super) fn start_model_training(&mut self, fine_tune: bool) -> Result<()> {
        let device = self.profile_device();
        let collection = self
            .collection
            .as_ref()
            .context("Select a saved collection first")?;
        let trainer = self
            .trainer
            .as_mut()
            .context("Open the training screen first")?;
        ensure!(trainer.job.is_none(), "Training is already running");
        let root = self.root.clone();
        let collection_id = collection.manifest.collection_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        trainer.job = Some(rx);
        trainer.note = format!(
            "{} the {} profile…",
            if fine_tune { "Fine-tuning" } else { "Fitting" },
            device.label().to_lowercase()
        );
        thread::spawn(move || {
            let fit = || -> Result<StoredProfile> {
                let collection = Collection::open(&root, &collection_id)?;
                let base = fine_tune
                    .then(|| StoredProfile::read(device, &collection.path.join(device.file_name())))
                    .transpose()?;
                let trained = StoredProfile::fit(&collection, device, base)?;
                trained.save(&collection)?;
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
                trainer.note = format!(
                    "{} profile saved with {} fitted rounds.",
                    profile.device().label(),
                    profile.info().samples
                );
                trainer.set_profile(profile);
            }
            Ok(Err(error)) => trainer.note = format!("Training failed. {error:#}"),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => trainer.note = "The training worker stopped.".into(),
        }
        trainer.job = None;
        self.refresh_workspace_controls();
        self.invalidate(self.main);
    }

    pub(super) fn import_selected_profile(&mut self) -> Result<()> {
        let device = self.profile_device();
        let collection = self
            .collection
            .as_ref()
            .context("Select a saved collection first")?;
        let trainer = self
            .trainer
            .as_mut()
            .context("Open the training screen first")?;
        ensure!(
            !trainer.is_training(),
            "Finish the current training job first"
        );
        let Some(path) =
            profile_file_dialog(self.main, &self.root, None, "json", "Input profiles")?
        else {
            return Ok(());
        };
        if collection.path.join(device.file_name()).is_file()
            && dialog(
                self.main,
                "Replace profile",
                &format!(
                    "Replace the {} profile in this collection?",
                    device.label().to_lowercase()
                ),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            ) != IDYES
        {
            return Ok(());
        }
        let imported = StoredProfile::import(collection, device, &path)?;
        trainer.set_profile(imported);
        trainer.note = format!(
            "{} profile imported. Add new rounds and choose Fine-tune to update it.",
            device.label()
        );
        self.refresh_workspace_controls();
        self.invalidate(self.main);
        Ok(())
    }

    pub(super) fn export_selected_profile(&mut self) -> Result<()> {
        let device = self.profile_device();
        let collection = self
            .collection
            .as_ref()
            .context("Select a saved collection first")?;
        let trainer = self
            .trainer
            .as_mut()
            .context("Open the training screen first")?;
        ensure!(
            !trainer.is_training(),
            "Finish the current training job first"
        );
        let profile = StoredProfile::read(device, &collection.path.join(device.file_name()))?;
        if let Some(path) = export_path(
            self.main,
            &self.root,
            device.file_name(),
            "json",
            "Input profiles",
        )? {
            profile.write(&path)?;
            trainer.note = format!("{} profile exported.", device.label());
            self.invalidate(self.main);
        }
        Ok(())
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

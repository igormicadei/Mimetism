use super::{
    App, Page, dialog, enable, export_path, keyboard_test, profile_file_dialog, replay, win,
};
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
    pub keyboard_report: Option<keyboard_test::Report>,
    pub keyboard_run: Option<keyboard_test::Run>,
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
                if profile.device == InputDevice::Keyboard {
                    self.keyboard_report = None;
                }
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
        let testing = trainer.is_some_and(|trainer| trainer.keyboard_run.is_some());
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
            s.train_model,
            s.fine_tune,
            s.import_profile,
            s.export_profile,
        ] {
            toggle(handle, self.page == Page::Train);
        }
        toggle(s.profile_device, !collecting);
        toggle(s.validate_model, self.page == Page::Inference);
        toggle(s.export_plans, self.page == Page::Inference);
        enable(s.collection, !is_busy && !testing && self.job.is_none());
        enable(
            s.delete,
            !is_busy && self.collection.is_some() && self.job.is_none(),
        );
        let device = self.profile_device();
        let ready = !is_busy && self.job.is_none() && self.collection.is_some();
        let has_profile = trainer.is_some_and(|trainer| trainer.has_profile(device));
        let recognized = trainer.map_or(0, |trainer| trainer.recognized(device));
        enable(s.profile_device, !is_busy && !testing);
        enable(s.train_model, ready && recognized >= 3);
        enable(s.fine_tune, ready && has_profile && recognized > 0);
        enable(s.import_profile, ready);
        enable(s.export_profile, ready && has_profile);
        enable(
            s.validate_model,
            !is_busy
                && trainer.is_some_and(|trainer| match device {
                    InputDevice::Mouse => trainer
                        .profile
                        .as_ref()
                        .is_some_and(|p| !p.conditions(&self.layout).is_empty()),
                    InputDevice::Keyboard => trainer.timing(device).is_some(),
                    InputDevice::Touch => false,
                }),
        );
        enable(
            s.export_plans,
            !is_busy
                && !testing
                && trainer.is_some_and(|trainer| match device {
                    InputDevice::Mouse => trainer
                        .validation
                        .as_ref()
                        .is_some_and(|report| !report.results.is_empty()),
                    InputDevice::Keyboard => trainer
                        .keyboard_report
                        .as_ref()
                        .is_some_and(|report| !report.rounds.is_empty()),
                    InputDevice::Touch => false,
                }),
        );
        win::set_text(
            s.validate_model,
            if testing {
                tr!("Stop tests", "Parar testes")
            } else {
                tr!("Run 5 tests", "Rodar 5 testes")
            },
        );
        win::set_text(
            s.train_model,
            if is_busy {
                tr!("Training…", "Treinando…")
            } else {
                tr!("Train fresh", "Treinar perfil")
            },
        );
        for tab in s.nav {
            self.invalidate(tab);
        }
    }

    pub(super) fn navigate(&mut self, page: Page) {
        if page != Page::Inference
            && let Some(trainer) = &mut self.trainer
        {
            trainer.keyboard_run = None;
        }
        self.page = page;
        self.refresh_control_paint();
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
            keyboard_report: None,
            keyboard_run: None,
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
                    trainer.note = tr!(
                        "The saved profile belongs to a different collection.",
                        "O perfil salvo pertence a outra coleção."
                    )
                    .into()
                }
                Err(error) => {
                    trainer.note = trf!(
                        "Could not open the saved profile. {error:#}",
                        "Não foi possível abrir o perfil salvo. {error:#}"
                    )
                }
            }
        }
        for device in [InputDevice::Keyboard, InputDevice::Touch] {
            let path = collection.path.join(device.file_name());
            if path.is_file() {
                match StoredProfile::read(device, &path) {
                    Ok(profile) => trainer.set_profile(profile),
                    Err(error) => {
                        trainer.note = trf!(
                            "Could not open the {} profile. {error:#}",
                            "Não foi possível abrir o perfil de {}. {error:#}",
                            super::localize::device_label(device)
                        )
                    }
                }
            }
        }
        if let Some(keyboard) = trainer.timing(InputDevice::Keyboard) {
            trainer.keyboard_report = storage::read_json::<keyboard_test::Report>(
                &collection.path.join(keyboard_test::REPORT_FILE),
            )
            .ok()
            .filter(|report| report.trained_unix_ms == keyboard.trained_unix_ms);
        }
        self.trainer = Some(trainer);
    }

    pub(super) fn start_model_training(&mut self, fine_tune: bool) -> Result<()> {
        let device = self.profile_device();
        let collection = self.collection.as_ref().context(tr!(
            "Select a saved collection first",
            "Selecione uma coleção salva primeiro"
        ))?;
        let trainer = self.trainer.as_mut().context(tr!(
            "Open the training screen first",
            "Abra a tela de treino primeiro"
        ))?;
        ensure!(
            trainer.job.is_none(),
            tr!(
                "Training is already running",
                "Já há um treino em andamento"
            )
        );
        let root = self.root.clone();
        let collection_id = collection.manifest.collection_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        trainer.job = Some(rx);
        trainer.note = trf!(
            "{} the {} profile…",
            "{} o perfil de {}…",
            if fine_tune {
                tr!("Fine-tuning", "Ajustando")
            } else {
                tr!("Fitting", "Treinando")
            },
            super::localize::device_label(device).to_lowercase()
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
                trainer.note = trf!(
                    "{} profile saved with {} fitted rounds.",
                    "Perfil de {} salvo com {} rodadas usadas no treino.",
                    super::localize::device_label(profile.device()),
                    profile.info().samples
                );
                trainer.set_profile(profile);
            }
            Ok(Err(error)) => {
                trainer.note = trf!("Training failed. {error:#}", "O treino falhou. {error:#}")
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                trainer.note = tr!(
                    "The training worker stopped.",
                    "O processo de treino foi interrompido."
                )
                .into()
            }
        }
        trainer.job = None;
        self.refresh_workspace_controls();
        self.invalidate(self.main);
    }

    pub(super) fn import_selected_profile(&mut self) -> Result<()> {
        let device = self.profile_device();
        let collection = self.collection.as_ref().context(tr!(
            "Select a saved collection first",
            "Selecione uma coleção salva primeiro"
        ))?;
        let trainer = self.trainer.as_mut().context(tr!(
            "Open the training screen first",
            "Abra a tela de treino primeiro"
        ))?;
        ensure!(
            !trainer.is_training(),
            tr!(
                "Finish the current training job first",
                "Aguarde o treino atual terminar"
            )
        );
        let Some(path) = profile_file_dialog(
            self.main,
            &self.root,
            None,
            "json",
            tr!("Input profiles", "Perfis de entrada"),
        )?
        else {
            return Ok(());
        };
        if collection.path.join(device.file_name()).is_file()
            && dialog(
                self.main,
                tr!("Replace profile", "Substituir perfil"),
                &trf!(
                    "Replace the {} profile in this collection?",
                    "Substituir o perfil de {} nesta coleção?",
                    super::localize::device_label(device).to_lowercase()
                ),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            ) != IDYES
        {
            return Ok(());
        }
        let imported = StoredProfile::import(collection, device, &path)?;
        trainer.set_profile(imported);
        trainer.note = trf!(
            "{} profile imported. Add new rounds and choose Fine-tune to update it.",
            "Perfil de {} importado. Faça novas rodadas e escolha Ajustar perfil para atualizá-lo.",
            super::localize::device_label(device)
        );
        self.refresh_workspace_controls();
        self.invalidate(self.main);
        Ok(())
    }

    pub(super) fn export_selected_profile(&mut self) -> Result<()> {
        let device = self.profile_device();
        let collection = self.collection.as_ref().context(tr!(
            "Select a saved collection first",
            "Selecione uma coleção salva primeiro"
        ))?;
        let trainer = self.trainer.as_mut().context(tr!(
            "Open the training screen first",
            "Abra a tela de treino primeiro"
        ))?;
        ensure!(
            !trainer.is_training(),
            tr!(
                "Finish the current training job first",
                "Aguarde o treino atual terminar"
            )
        );
        let profile = StoredProfile::read(device, &collection.path.join(device.file_name()))?;
        if let Some(path) = export_path(
            self.main,
            &self.root,
            device.file_name(),
            "json",
            tr!("Input profiles", "Perfis de entrada"),
        )? {
            profile.write(&path)?;
            trainer.note = trf!(
                "{} profile exported.",
                "Perfil de {} exportado.",
                super::localize::device_label(device)
            );
            self.invalidate(self.main);
        }
        Ok(())
    }

    pub(super) fn start_model_validation(&mut self) -> Result<()> {
        match self.profile_device() {
            InputDevice::Keyboard => return self.start_keyboard_test(),
            InputDevice::Touch => return Ok(()),
            InputDevice::Mouse => {}
        }
        let trainer = self.trainer.as_ref().context(tr!(
            "Open the mouse model screen first",
            "Abra a tela do modelo de mouse primeiro"
        ))?;
        ensure!(
            trainer.job.is_none() && self.playback.is_none(),
            tr!(
                "Wait for the current operation to finish",
                "Aguarde a operação atual terminar"
            )
        );
        let profile = trainer.profile.as_ref().context(tr!(
            "Train a mouse model first",
            "Treine um modelo de mouse primeiro"
        ))?;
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

    fn start_keyboard_test(&mut self) -> Result<()> {
        let options = self.selected_options();
        let languages = self.typing_languages(&options);
        let trainer = self.trainer.as_mut().context(tr!(
            "Select a saved collection",
            "Selecione uma coleção salva"
        ))?;
        if trainer.keyboard_run.take().is_none() {
            let profile = trainer.timing(InputDevice::Keyboard).context(tr!(
                "Train a keyboard profile first",
                "Treine um perfil de teclado primeiro"
            ))?;
            trainer.keyboard_run = Some(keyboard_test::Run::new(
                profile,
                &languages,
                self.clock.now(),
                rand::random(),
            )?);
        }
        self.refresh_workspace_controls();
        self.invalidate(self.main);
        Ok(())
    }

    pub(super) fn poll_keyboard_test(&mut self) -> Result<()> {
        let Some(trainer) = &mut self.trainer else {
            return Ok(());
        };
        let Some(run) = &mut trainer.keyboard_run else {
            return Ok(());
        };
        if !run.tick(self.clock.now()) {
            return Ok(());
        }
        if run.current().is_some() {
            self.invalidate(self.main);
            return Ok(());
        }
        let report = trainer.keyboard_run.take().unwrap().report;
        let save = self.collection.as_ref().map_or(Ok(()), |collection| {
            storage::write_json(&collection.path.join(keyboard_test::REPORT_FILE), &report)
        });
        trainer.keyboard_report = Some(report);
        self.refresh_workspace_controls();
        self.invalidate(self.main);
        save
    }

    pub(super) fn finish_model_validation(&mut self) -> Result<()> {
        let Some(run) = self.playback.take() else {
            return Ok(());
        };
        let collection = self
            .collection
            .as_ref()
            .context(tr!("Collection closed", "A coleção foi fechada"))?;
        let trainer = self
            .trainer
            .as_mut()
            .context(tr!("Mouse trainer closed", "O treino do mouse foi fechado"))?;
        let report = run.report(&self.layout);
        if report.results.is_empty() {
            trainer.note = tr!(
                "Validation paused before a round finished.",
                "A validação foi interrompida antes do fim da primeira rodada."
            )
            .into();
            return Ok(());
        }
        storage::write_json(&collection.path.join(replay::VALIDATION_FILE), &report)?;
        trainer.note = if self.paused {
            trf!(
                "{} Completed tests saved.",
                "{} Os testes concluídos foram salvos.",
                self.note
            )
        } else {
            tr!(
                "Validation complete. Replay results saved.",
                "Validação concluída. Os resultados foram salvos."
            )
            .into()
        };
        trainer.validation = Some(report);
        Ok(())
    }

    pub(super) fn export_model_plans(&mut self) -> Result<()> {
        let device = self.profile_device();
        let trainer = self.trainer.as_mut().context(tr!(
            "Select a saved collection",
            "Selecione uma coleção salva"
        ))?;
        let no_test = tr!(
            "Run the inference tests first",
            "Execute os testes de inferência primeiro"
        );
        let (plans, filename) = if device == InputDevice::Keyboard {
            let report = trainer.keyboard_report.as_ref().context(no_test)?;
            (report.plan_file(), "keyboard-plans.json")
        } else {
            let profile = trainer.profile.as_ref().context(tr!(
                "Train a mouse model first",
                "Treine um modelo de mouse primeiro"
            ))?;
            let report = trainer.validation.as_ref().context(no_test)?;
            (
                report.plan_file(profile, Some(&self.layout))?,
                "mouse-plans.json",
            )
        };
        if let Some(path) = export_path(
            self.main,
            &self.root,
            filename,
            "json",
            tr!("Input plans", "Planos de entrada"),
        )? {
            storage::write_json(&path, &plans)?;
            let count = plans.plans()?.len();
            let noun = if count == 1 {
                tr!("plan", "plano")
            } else {
                tr!("plans", "planos")
            };
            trainer.note = trf!(
                "Exported {count} test {noun}.",
                "Exportação concluída. {count} {noun} de teste."
            );
            self.invalidate(self.main);
        }
        Ok(())
    }
}

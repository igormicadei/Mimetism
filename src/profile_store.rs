//! Fit and exchange desktop profiles without copying the captured event streams.

use crate::{
    model::{Status, Task},
    planner::{self, Recipe},
    profiles::{InputDevice, TimingProfile},
    sdk::ModelSource,
    storage::{self, Collection, RecordedEvent},
    training::Profile,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, to_value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use windows_sys::Win32::UI::Input::Pointer::{POINTER_FLAG_DOWN, POINTER_FLAG_UP};

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ProfileRequest {
    Train {
        device: InputDevice,
        collection_id: String,
        base: Option<ModelSource>,
        data_dir: Option<PathBuf>,
    },
    Import {
        device: InputDevice,
        collection_id: String,
        path: PathBuf,
        data_dir: Option<PathBuf>,
    },
    Export {
        device: InputDevice,
        model: ModelSource,
        path: PathBuf,
        data_dir: Option<PathBuf>,
    },
    Inspect {
        device: InputDevice,
        model: ModelSource,
        data_dir: Option<PathBuf>,
    },
    Plan {
        device: InputDevice,
        model: ModelSource,
        recipe: Recipe,
        data_dir: Option<PathBuf>,
    },
}

impl ProfileRequest {
    pub(crate) fn default_data_dir(&mut self, directory: PathBuf) {
        let field = match self {
            Self::Train { data_dir, .. }
            | Self::Import { data_dir, .. }
            | Self::Export { data_dir, .. }
            | Self::Inspect { data_dir, .. }
            | Self::Plan { data_dir, .. } => data_dir,
        };
        field.get_or_insert(directory);
    }

    pub(crate) fn run(self) -> Result<Value> {
        match self {
            Self::Train {
                device,
                collection_id,
                base,
                data_dir,
            } => {
                let (root, _lock) = storage::open_root(data_dir)?;
                let collection = Collection::open(&root, &collection_id)?;
                let base = base
                    .map(|model| load_model(model, device, &root))
                    .transpose()?;
                let profile = StoredProfile::fit(&collection, device, base)?;
                profile.save(&collection)?;
                Ok(to_value(profile.info())?)
            }
            Self::Import {
                device,
                collection_id,
                path,
                data_dir,
            } => {
                let (root, _lock) = storage::open_root(data_dir)?;
                let collection = Collection::open(&root, &collection_id)?;
                let profile = StoredProfile::import(&collection, device, &path)?;
                Ok(to_value(profile.info())?)
            }
            Self::Export {
                device,
                model,
                path,
                data_dir,
            } => {
                let profile = load_model(model, device, &root(data_dir)?)?;
                profile.write(&path)?;
                Ok(to_value(profile.info())?)
            }
            Self::Inspect {
                device,
                model,
                data_dir,
            } => Ok(to_value(
                load_model(model, device, &root(data_dir)?)?.info(),
            )?),
            Self::Plan {
                device,
                model,
                recipe,
                data_dir,
            } => {
                ensure!(
                    device != InputDevice::Mouse,
                    "Use plan_mouse for a fitted mouse target"
                );
                let profile = load_model(model, device, &root(data_dir)?)?;
                let StoredProfile::Timing(profile) = profile else {
                    unreachable!()
                };
                Ok(to_value(planner::plan_profiled(&recipe, &profile)?)?)
            }
        }
    }
}

fn root(path: Option<PathBuf>) -> Result<PathBuf> {
    path.map_or_else(storage::root, Ok)
}

fn load_model(model: ModelSource, device: InputDevice, root: &Path) -> Result<StoredProfile> {
    match model {
        ModelSource::File { path } => StoredProfile::read(device, &path),
        ModelSource::Collection { collection_id } => {
            ensure!(
                uuid::Uuid::parse_str(&collection_id).is_ok(),
                "Invalid collection identifier"
            );
            StoredProfile::read(device, &root.join(collection_id).join(device.file_name()))
        }
    }
}

#[derive(Serialize)]
pub(crate) struct ProfileInfo {
    device: InputDevice,
    collection_id: String,
    trained_unix_ms: u64,
    pub samples: usize,
}

pub(crate) enum StoredProfile {
    Mouse(Box<Profile>),
    Timing(TimingProfile),
}

impl StoredProfile {
    pub(crate) fn device(&self) -> InputDevice {
        match self {
            Self::Mouse(_) => InputDevice::Mouse,
            Self::Timing(profile) => profile.device,
        }
    }

    pub(crate) fn info(&self) -> ProfileInfo {
        let (collection_id, trained_unix_ms, samples) = match self {
            Self::Mouse(value) => (
                &value.collection_id,
                value.trained_unix_ms,
                value.audit.fit_samples,
            ),
            Self::Timing(value) => (
                &value.collection_id,
                value.trained_unix_ms,
                value.trial_ids.len(),
            ),
        };
        ProfileInfo {
            device: self.device(),
            collection_id: collection_id.clone(),
            trained_unix_ms,
            samples,
        }
    }

    pub(crate) fn read(device: InputDevice, path: &Path) -> Result<Self> {
        if device == InputDevice::Mouse {
            return Ok(Self::Mouse(Box::new(Profile::load_file(path)?)));
        }
        let profile: TimingProfile = storage::read_json(path)?;
        profile.validate()?;
        ensure!(
            profile.device == device,
            "This file is a {} profile",
            profile.device.label()
        );
        Ok(Self::Timing(profile))
    }

    pub(crate) fn import(
        collection: &Collection,
        device: InputDevice,
        path: &Path,
    ) -> Result<Self> {
        let mut profile = Self::read(device, path)?;
        if let Self::Mouse(mouse) = &mut profile {
            mouse.attach_to_collection(&collection.manifest.collection_id);
        }
        profile.save(collection)?;
        Ok(profile)
    }

    pub(crate) fn write(&self, path: &Path) -> Result<()> {
        match self {
            Self::Mouse(profile) => profile.save_file(path),
            Self::Timing(profile) => storage::write_json(path, profile),
        }
    }

    pub(crate) fn save(&self, collection: &Collection) -> Result<()> {
        self.write(&collection.path.join(self.device().file_name()))
    }

    pub(crate) fn fit(
        collection: &Collection,
        device: InputDevice,
        base: Option<Self>,
    ) -> Result<Self> {
        ensure!(
            base.as_ref().is_none_or(|base| base.device() == device),
            "Profile kind does not match"
        );
        if device == InputDevice::Mouse {
            let base = base.map(|base| match base {
                Self::Mouse(mouse) => *mouse,
                Self::Timing(_) => unreachable!(),
            });
            return Ok(Self::Mouse(Box::new(Profile::fit(collection, base)?)));
        }
        let previous = base.is_some();
        let id = &collection.manifest.collection_id;
        let mut profile = match base {
            Some(Self::Timing(profile)) => profile,
            Some(Self::Mouse(_)) => unreachable!(),
            None => TimingProfile::empty(device, id.clone()),
        };
        let old_count = profile.trial_ids.len();
        for round in &collection.summaries {
            let task = round.trial.condition.task;
            if !matches_device(task, device)
                || !round.usable()
                || round.status != Status::Recognized
                || profile.trial_ids.contains(&round.trial_id)
            {
                continue;
            }
            let Some(cue) = round.cue_us else { continue };
            let Ok(events) = collection.trial_events(round) else {
                continue;
            };
            let sampled = match device {
                InputDevice::Keyboard => keyboard(&events, cue, &mut profile),
                InputDevice::Touch => touch(&events, cue, task, &mut profile),
                InputDevice::Mouse => unreachable!(),
            };
            if sampled {
                profile.trial_ids.insert(round.trial_id.clone());
            }
        }
        let added = profile.trial_ids.len() - old_count;
        ensure!(
            added >= if previous { 1 } else { 3 },
            "Collect {} successful {} rounds with timing data",
            if previous {
                "a new set of"
            } else {
                "at least three"
            },
            device.label().to_lowercase()
        );
        profile.collection_id.clone_from(id);
        profile.trained_unix_ms = storage::unix_ms().max(profile.trained_unix_ms.saturating_add(1));
        profile.validate()?;
        Ok(Self::Timing(profile))
    }
}

pub(crate) fn matches_device(task: Task, device: InputDevice) -> bool {
    match device {
        InputDevice::Mouse => task.mouse(),
        InputDevice::Keyboard => task.typing(),
        InputDevice::Touch => task.touch(),
    }
}

fn keyboard(events: &[RecordedEvent], cue: u64, profile: &mut TimingProfile) -> bool {
    let mut first_down = None;
    let mut active = BTreeMap::new();
    let mut last_up = None;
    let mut holds = Vec::new();
    let mut gaps = Vec::new();
    for event in events
        .iter()
        .filter(|e| e.kind == "raw_key" && e.t_us >= cue)
    {
        let Some(vk) = event.data["virtual_key"].as_u64() else {
            continue;
        };
        if !matches!(vk, 0x20 | 0x30..=0x5a | 0x60..=0x6f | 0xba..=0xe2) {
            continue;
        }
        let key = (
            event.data["device"].as_u64(),
            event.data["scan_code"].as_u64(),
            vk,
            event.data["flags"].as_u64().unwrap_or(0) & 6,
        );
        match event.data["down"].as_bool() {
            Some(true) if event.data["repeat"].as_bool() != Some(true) => {
                first_down.get_or_insert(event.t_us);
                active.entry(key).or_insert(event.t_us);
                if let Some((time, word)) = last_up.take() {
                    gaps.push((event.t_us.saturating_sub(time), word));
                }
            }
            Some(false) => {
                if let Some(time) = active.remove(&key) {
                    holds.push(event.t_us.saturating_sub(time));
                    last_up = Some((event.t_us, vk == 0x20));
                }
            }
            _ => {}
        }
    }
    let Some(onset) = first_down.and_then(|t| t.checked_sub(cue)) else {
        return false;
    };
    if holds.is_empty() || !(15_000..=5_000_000).contains(&onset) {
        return false;
    }
    profile.reaction.record(onset, 15, 5_000);
    for hold in holds {
        profile.hold.record(hold, 5, 600);
    }
    for (gap, word) in gaps {
        if word {
            profile.word_gap.record(gap, 5, 2_500);
        } else {
            profile.gap.record(gap, 5, 1_200);
        }
    }
    true
}

fn touch(events: &[RecordedEvent], cue: u64, task: Task, profile: &mut TimingProfile) -> bool {
    let mut active = BTreeMap::new();
    let mut first_down = None;
    let mut last_up = None;
    let mut previous_frame = None;
    let mut holds = Vec::new();
    let mut gaps = Vec::new();
    let mut frames = Vec::new();
    for event in events
        .iter()
        .filter(|e| e.kind == "touch_frame" && e.t_us >= cue)
    {
        let Some(contacts) = event.data["contacts"].as_array() else {
            continue;
        };
        let Some(at) = contacts
            .iter()
            .map(|c| {
                c["input_us"]
                    .as_u64()
                    .unwrap_or(event.t_us)
                    .clamp(cue, event.t_us)
            })
            .min()
        else {
            continue;
        };
        if !active.is_empty()
            && let Some(previous) = previous_frame
        {
            frames.push(at.saturating_sub(previous));
        }
        previous_frame = Some(at);
        for contact in contacts {
            let (Some(id), Some(flags)) = (contact["id"].as_u64(), contact["flags"].as_u64())
            else {
                continue;
            };
            let flags = flags as u32;
            if flags & POINTER_FLAG_DOWN != 0 {
                if active.is_empty()
                    && let Some(up) = last_up.take()
                {
                    gaps.push(at.saturating_sub(up));
                }
                first_down.get_or_insert(at);
                active.entry(id).or_insert(at);
            }
            if flags & POINTER_FLAG_UP != 0
                && let Some(down) = active.remove(&id)
            {
                holds.push(at.saturating_sub(down));
                if active.is_empty() {
                    last_up = Some(at);
                }
            }
        }
    }
    let Some(onset) = first_down.and_then(|t| t.checked_sub(cue)) else {
        return false;
    };
    if holds.is_empty() || !(15_000..=5_000_000).contains(&onset) {
        return false;
    }
    profile.reaction.record(onset, 15, 5_000);
    if matches!(task, Task::Tap | Task::DoubleTap) {
        for hold in holds {
            profile.hold.record(hold, 15, 1_000);
        }
    }
    if task == Task::DoubleTap {
        for gap in gaps {
            profile.gap.record(gap, 25, 300);
        }
    }
    for frame in frames {
        profile.frame.record(frame, 4, 100);
    }
    true
}

use crate::model::{
    self, Condition, Counts, Layout, Options, QUOTA_VERSION, SCHEMA_VERSION, Summary,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub fn id() -> String {
    Uuid::new_v4().to_string()
}

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub quota_version: u32,
    pub collection_id: String,
    pub name: String,
    pub created_unix_ms: u64,
    pub options: Options,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub schema_version: u32,
    pub collector_version: String,
    pub session_id: String,
    pub collection_id: String,
    pub started_unix_ms: u64,
    pub qpc_origin: i64,
    pub qpc_frequency: i64,
    pub layout_key: String,
    pub layout: Layout,
    pub settings: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub t_us: u64,
    pub seq: usize,
    pub kind: &'static str,
    pub data: Value,
}

#[derive(Debug, Deserialize)]
pub struct RecordedEvent {
    pub t_us: u64,
    pub seq: usize,
    pub kind: String,
    pub data: Value,
}

#[derive(Debug)]
pub struct Collection {
    pub path: PathBuf,
    pub manifest: Manifest,
    pub sessions: Vec<Session>,
    pub summaries: Vec<Summary>,
    pub warnings: Vec<String>,
}

pub fn root() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").context("Windows did not supply LOCALAPPDATA")?;
    Ok(default_collections(Path::new(&base)))
}

pub(crate) fn default_collections(base: &Path) -> PathBuf {
    let current = base.join("Mimetism").join("Collections");
    if current.is_dir() {
        return current;
    }
    let legacy = base.join("HumanInteraction").join("Collections");
    if legacy.is_dir() { legacy } else { current }
}

#[cfg(windows)]
pub fn open_root(root: Option<PathBuf>) -> Result<(PathBuf, File)> {
    use std::os::windows::fs::OpenOptionsExt;

    let root = root.map_or_else(self::root, Ok)?;
    fs::create_dir_all(&root)?;
    let root = root.canonicalize()?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(root.join(".collector.lock"))
        .context("This data folder is already open in Mimetism or cannot be written")?;
    Ok((root, lock))
}

pub fn list(root: &Path) -> Result<Vec<Manifest>> {
    fs::create_dir_all(root)?;
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| Uuid::parse_str(name).is_ok()) else {
            continue;
        };
        if let Ok(manifest) = read_json::<Manifest>(&entry.path().join("collection.json"))
            && manifest.collection_id == name
            && manifest.schema_version == SCHEMA_VERSION
        {
            entries.push(manifest);
        }
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.created_unix_ms));
    Ok(entries)
}

impl Collection {
    pub fn layout_counts(&self, layout: &Layout) -> BTreeMap<Condition, Counts> {
        let exact = layout.key();
        let compatible: BTreeSet<_> = self
            .sessions
            .iter()
            .filter(|s| s.layout.same_capture_layout(layout))
            .map(|s| s.layout_key.as_str())
            .collect();
        model::counts(&self.summaries, |key| {
            key == exact || compatible.contains(key)
        })
    }

    pub fn selected_displays(&self, layout: &Layout) -> Option<&BTreeSet<String>> {
        let selections = &self.manifest.options.displays;
        selections.get(&layout.key()).or_else(|| {
            self.sessions
                .iter()
                .rev()
                .filter(|s| s.layout.same_capture_layout(layout))
                .find_map(|s| selections.get(&s.layout_key))
        })
    }
    pub fn trial_events(&self, summary: &Summary) -> Result<Vec<RecordedEvent>> {
        let path = self
            .path
            .join("sessions")
            .join(&summary.session_id)
            .join(format!("{}.jsonl", summary.trial_id));
        let mut lines = BufReader::new(File::open(&path)?).lines();
        let header: Value = serde_json::from_str(&lines.next().context("Empty trial file")??)?;
        ensure!(
            header["record"] == "trial" && header["data"]["trial_id"] == summary.trial_id,
            "Wrong trial header"
        );
        let mut previous = summary.started_us;
        let mut events = Vec::new();
        for (index, line) in lines.enumerate() {
            let row: Value = serde_json::from_str(&line?)?;
            ensure!(
                row["record"] == "event" && row["trial_id"] == summary.trial_id,
                "Mismatched event envelope"
            );
            let event: RecordedEvent = serde_json::from_value(row["data"].clone())?;
            ensure!(
                event.seq == index && event.t_us >= previous && event.t_us <= summary.finished_us,
                "Invalid event order"
            );
            previous = event.t_us;
            events.push(event);
        }
        Ok(events)
    }
    pub fn create(root: &Path, name: String, options: Options) -> Result<Self> {
        let manifest = Manifest {
            collection_id: id(),
            schema_version: SCHEMA_VERSION,
            quota_version: QUOTA_VERSION,
            name,
            options,
            created_unix_ms: unix_ms(),
        };
        let path = root.join(&manifest.collection_id);
        fs::create_dir_all(root)?;
        fs::create_dir(&path)?;
        fs::create_dir(path.join("sessions"))?;
        write_json(&path.join("collection.json"), &manifest)?;
        Ok(Self {
            path,
            manifest,
            sessions: Vec::new(),
            summaries: Vec::new(),
            warnings: Vec::new(),
        })
    }

    pub fn open(root: &Path, collection_id: &str) -> Result<Self> {
        ensure!(
            Uuid::parse_str(collection_id).is_ok(),
            "Invalid collection identifier"
        );
        let path = root.join(collection_id);
        let manifest: Manifest = read_json(&path.join("collection.json"))?;
        ensure!(
            manifest.schema_version == SCHEMA_VERSION
                && manifest.quota_version == QUOTA_VERSION
                && manifest.collection_id == collection_id,
            "This collection uses an unsupported format"
        );
        let mut collection = Self {
            path,
            manifest,
            sessions: Vec::new(),
            summaries: Vec::new(),
            warnings: Vec::new(),
        };
        for entry in fs::read_dir(collection.path.join("sessions"))? {
            let directory = entry?.path();
            let metadata = directory.join("session.json");
            if !metadata.is_file() {
                continue;
            }
            let session: Session = match read_json(&metadata) {
                Ok(session) => session,
                Err(error) => {
                    collection.warnings.push(error.to_string());
                    continue;
                }
            };
            if session.collection_id != collection_id {
                continue;
            }
            for item in fs::read_dir(&directory)? {
                let file = item?.path();
                if file
                    .extension()
                    .is_none_or(|extension| extension != "jsonl")
                {
                    continue;
                }
                match load_summary(&file) {
                    Ok(summary)
                        if summary.session_id == session.session_id
                            && summary.layout_key == session.layout_key =>
                    {
                        collection.summaries.push(summary);
                    }
                    Ok(_) => collection
                        .warnings
                        .push(format!("Mismatched trial metadata in {}", file.display())),
                    Err(error) => collection.warnings.push(error.to_string()),
                }
            }
            collection.sessions.push(session);
        }
        collection
            .sessions
            .sort_by_key(|session| session.started_unix_ms);
        Ok(collection)
    }

    pub fn start_session(&mut self, session: Session) -> Result<PathBuf> {
        let directory = self.path.join("sessions").join(&session.session_id);
        fs::create_dir(&directory)?;
        write_json(&directory.join("session.json"), &session)?;
        self.sessions.push(session);
        Ok(directory)
    }

    #[cfg(windows)]
    pub fn save_options(&mut self, options: Options) -> Result<()> {
        if self.manifest.options != options {
            let manifest = Manifest {
                options,
                ..self.manifest.clone()
            };
            write_json(&self.path.join("collection.json"), &manifest)?;
            self.manifest = manifest;
        }
        Ok(())
    }

    pub fn delete(self, root: &Path) -> Result<()> {
        let path = self.path.canonicalize()?;
        ensure!(
            path.parent() == Some(root.canonicalize()?.as_path())
                && Uuid::parse_str(&self.manifest.collection_id).is_ok(),
            "Invalid collection path"
        );
        fs::remove_dir_all(path).context("Could not delete the collection")
    }

    pub fn export(&self, path: &Path) -> Result<()> {
        let path = path
            .parent()
            .context("Choose an export directory")?
            .canonicalize()?
            .join(path.file_name().context("Choose an export filename")?);
        ensure!(
            !path.starts_with(&self.path),
            "Choose a destination outside this collection folder"
        );
        atomic(&path, |output| {
            write_line(
                output,
                &json!({ "record": "collection", "data": self.manifest }),
            )?;
            for session in &self.sessions {
                write_line(output, &json!({ "record": "session", "data": session }))?;
                let dir = self.path.join("sessions").join(&session.session_id);
                for entry in fs::read_dir(dir)? {
                    let file = entry?.path();
                    if file
                        .extension()
                        .is_some_and(|extension| extension == "jsonl")
                    {
                        std::io::copy(&mut File::open(file)?, output)?;
                    }
                }
            }
            Ok(())
        })
    }
}

fn load_summary(path: &Path) -> Result<Summary> {
    let read = || -> Result<Summary> {
        let mut lines = BufReader::new(File::open(path)?).lines();
        let value: Value = serde_json::from_str(&lines.next().context("Empty trial file")??)?;
        ensure!(value["record"] == "trial", "Expected a trial record");
        let summary: Summary = serde_json::from_value(value["data"].clone())?;
        let trial = &summary.trial;
        ensure!(
            trial.start_zone < 9
                && trial.target_zone < 9
                && trial.size_class < 3
                && trial.variant < 4,
            "Invalid trial coverage fields"
        );
        ensure!(
            path.file_stem()
                .is_some_and(|name| name == summary.trial_id.as_str()),
            "Invalid trial identifier"
        );
        Ok(summary)
    };
    read().with_context(|| format!("Could not read {}", path.display()))
}

pub fn save_trial(
    directory: &Path,
    summary: Summary,
    events: Arc<Vec<Event>>,
) -> Receiver<Result<()>> {
    let path = directory.join(format!("{}.jsonl", summary.trial_id));
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let result = atomic(&path, |writer| {
            write_line(writer, &json!({ "record": "trial", "data": summary }))?;
            for event in events.iter() {
                write_line(
                    writer,
                    &json!({ "record": "event", "trial_id": summary.trial_id, "data": event }),
                )?;
            }
            Ok(())
        });
        let _ = sender.send(result);
    });
    receiver
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let read = || -> Result<T> { Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?) };
    read().with_context(|| format!("Could not read {}", path.display()))
}

pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    atomic(path, |writer| write_line(writer, value))
}

fn write_line<T: Serialize>(writer: &mut BufWriter<File>, value: &T) -> Result<()> {
    serde_json::to_writer(&mut *writer, value)?;
    writer.write_all(b"\n")?;
    Ok(())
}

fn atomic(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> Result<()>) -> Result<()> {
    let parent = path.parent().context("The output needs a directory")?;
    let tmp = parent.join(format!("{}.partial", id()));
    let complete = || -> Result<()> {
        let mut writer =
            BufWriter::new(OpenOptions::new().create_new(true).write(true).open(&tmp)?);
        write(&mut writer)?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        replace(&tmp, path)?;
        Ok(())
    };
    let result = complete().with_context(|| format!("Could not save {}", path.display()));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from: Vec<_> = from.as_os_str().encode_wide().chain([0]).collect();
    let to: Vec<_> = to.as_os_str().encode_wide().chain([0]).collect();
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> Result<()> {
    Ok(fs::rename(from, to)?)
}

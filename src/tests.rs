use crate::{
    model::{
        self, Condition, Counts, Digitizer, Display, Layout, Options, Point, Rect, Setup, Status,
        Summary, Task, Trial,
    },
    storage::{self, Collection, Event, Session},
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

fn display(device: &str, bounds: Rect, dpi: u32) -> Display {
    Display {
        device: device.into(),
        name: device.into(),
        bounds,
        dpi,
        primary: device == "A",
        rotation_degrees: 0,
        refresh_hz: 60,
        digitizers: vec![],
    }
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

fn options(tasks: &[Task]) -> Options {
    Options {
        setup: Setup::Both,
        tasks: tasks.iter().copied().collect(),
        displays: BTreeMap::new(),
    }
}

fn layout() -> Layout {
    Layout {
        outputs: 3,
        displays: vec![
            display("A", rect(0, 0, 1920, 1080), 144),
            display("B", rect(-1280, -480, 0, 544), 96),
            display("C", rect(50, -1250, 1530, -500), 120),
        ],
    }
}

#[test]
fn mixed_dpi_extended_desktop_has_directed_crossings_and_separate_within_display_rounds() {
    let layout = layout();
    let (required, unavailable) = model::requirements(&layout, &options(&[Task::Point]));
    assert_eq!(required.len(), 5);
    assert_eq!(required.iter().filter(|r| r.zones).count(), 3);
    assert_eq!(unavailable.len(), 4);
    assert_eq!(layout.seam(0, 1), Some((true, 0, 0, 544)));
    let directions: BTreeSet<_> = required
        .iter()
        .filter(|row| row.condition.from != row.condition.to)
        .map(|row| (row.condition.from, row.condition.to))
        .collect();
    assert_eq!(directions, BTreeSet::from([(0, 1), (1, 0)]));
    for row in required {
        let home = &layout.displays[row.condition.from];
        let target = &layout.displays[row.condition.to];
        for seed in 0..64 {
            let trial = Trial::new(&layout, row.condition, &Counts::default(), seed);
            assert!(home.bounds.contains(trial.start));
            assert_eq!(trial.target.intersect(target.bounds), Some(trial.target));
            assert_eq!(trial.target.width(), target.px(trial.target_dip));
        }
    }
    let mut changed = layout.clone();
    changed.displays[0].dpi = 120;
    assert_ne!(changed.key(), layout.key());
    changed.displays.truncate(1);
    assert_eq!(changed.mode(), Setup::Single);
    assert_eq!(
        model::requirements(&changed, &options(&[Task::Point])).0[0].total,
        150
    );
}

#[test]
fn screen_zone_missing_prevents_completion_even_after_total_target() {
    let mut layout = layout();
    layout.displays.truncate(1);
    let requirement = &model::requirements(&layout, &options(&[Task::Point])).0[0];
    let mut counts = Counts {
        usable: 150,
        recognized: 140,
        starts: [9; 9],
        targets: [10; 9],
        sizes: [5; 3],
        ..Default::default()
    };
    counts.targets[8] = 0;
    assert_eq!(counts.remaining(requirement), 3);
    let mut corner_trials = 0;
    for seed in 0..70 {
        let trial = Trial::new(&layout, requirement.condition, &counts, seed);
        corner_trials += usize::from(trial.target_zone == 8);
    }
    assert_eq!(corner_trials, 70);
    counts.targets[8] = 3;
    assert_eq!(counts.remaining(requirement), 0);
}

#[test]
fn touch_gestures_respect_digitizer_mapping_and_contact_capacity() {
    let mut layout = layout();
    let area = rect(-1100, -320, -30, 520);
    layout.displays[1].digitizers.push(Digitizer {
        index: 0,
        sensor_himetric: rect(0, 0, 13000, 9000),
        screen: area,
        contacts: 2,
    });
    let (required, unavailable) = model::requirements(
        &layout,
        &options(&[Task::Tap, Task::Pinch, Task::MultiSwipe]),
    );
    assert_eq!(required.len(), 2);
    assert_eq!(unavailable.len(), 1);
    assert!(
        required
            .iter()
            .all(|row| row.condition.from == 1 && row.condition.to == 1)
    );
    for row in required {
        for seed in 0..30 {
            let trial = Trial::new(&layout, row.condition, &Counts::default(), seed);
            assert_eq!(trial.target.intersect(area), Some(trial.target));
            assert!(area.contains(trial.requested_end));
        }
    }
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn renamed_app_discovers_legacy_collections_and_prefers_the_new_folder_when_present() {
    let data = Scratch(std::env::temp_dir().join(format!("mimetism-data-test-{}", storage::id())));
    let current = data.0.join("Mimetism").join("Collections");
    assert_eq!(storage::default_collections(&data.0), current);

    let legacy = data.0.join("HumanInteraction").join("Collections");
    let collection =
        Collection::create(&legacy, "Existing session".into(), options(&[Task::Point])).unwrap();
    let discovered = storage::default_collections(&data.0);
    assert_eq!(discovered, legacy);
    let opened = Collection::open(&discovered, &collection.manifest.collection_id).unwrap();
    assert_eq!(opened.manifest.name, "Existing session");

    fs::create_dir_all(&current).unwrap();
    assert_eq!(storage::default_collections(&data.0), current);
    assert!(collection.path.join("collection.json").is_file());
}

#[test]
fn completed_rounds_resume_once_and_carry_through_export() {
    let root = Scratch(std::env::temp_dir().join(format!("mimetism-test-{}", storage::id())));
    let layout = layout();
    let mut collection =
        Collection::create(&root.0, "Test".into(), options(&[Task::Point])).unwrap();
    let collection_id = collection.manifest.collection_id.clone();
    let layout_key = layout.key();
    let condition = Condition {
        from: 0,
        to: 1,
        task: Task::Point,
    };
    for status in [Status::Recognized, Status::Miss, Status::Interrupted] {
        let session_id = storage::id();
        let dir = collection
            .start_session(Session {
                schema_version: model::SCHEMA_VERSION,
                collector_version: "test".into(),
                session_id: session_id.clone(),
                collection_id: collection_id.clone(),
                started_unix_ms: storage::unix_ms(),
                qpc_origin: 0,
                qpc_frequency: 1_000_000,
                layout_key: layout_key.clone(),
                layout: layout.clone(),
                settings: json!({}),
            })
            .unwrap();
        let summary = Summary {
            trial_id: storage::id(),
            session_id,
            layout_key: layout_key.clone(),
            trial: Trial::new(&layout, condition, &Counts::default(), 12),
            started_us: 10,
            cue_us: Some(30),
            finished_us: 40,
            status,
            practice: false,
            outcome: "test".into(),
            events_dropped: 0,
        };
        let events = Arc::new(vec![Event {
            t_us: 30,
            seq: 0,
            kind: "cue",
            data: json!({}),
        }]);
        storage::save_trial(&dir, summary, events)
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        fs::write(dir.join("crash.partial"), b"{\"record\":").unwrap();
    }
    drop(collection);
    let reopened = Collection::open(&root.0, &collection_id).unwrap();
    assert_eq!(reopened.sessions.len(), 3);
    assert!(reopened.warnings.is_empty());
    let mut duplicate = reopened.summaries.clone();
    duplicate.extend(reopened.summaries.clone());
    let counts = model::counts(&duplicate, |key| key == layout_key);
    assert_eq!(counts[&condition].usable, 2);
    assert_eq!(counts[&condition].recognized, 1);
    assert!(model::counts(&duplicate, |key| key == "other layout").is_empty());
    let mut renamed = layout.clone();
    renamed.displays[0].name = "Windows supplied a different friendly name".into();
    assert_eq!(reopened.layout_counts(&renamed)[&condition].usable, 2);
    renamed.displays[0].dpi += 24;
    assert!(reopened.layout_counts(&renamed).is_empty());
    let export = root.0.join("export.jsonl");
    reopened.export(&export).unwrap();
    let records = fs::read_to_string(export).unwrap();
    assert_eq!(records.lines().count(), 10);
    assert!(
        records
            .lines()
            .all(|line| serde_json::from_str::<serde_json::Value>(line).is_ok())
    );
}

#[test]
fn sample_start_and_end_are_saved_in_physical_desktop_coordinates() {
    let layout = layout();
    let point = Point { x: -1278, y: -479 };
    assert_eq!(layout.display_at(point), Some(1));
    assert_eq!(layout.displays[1].bounds.zone(point), 0);
    assert_eq!(layout.display_at(Point { x: 1940, y: 100 }), None);
    assert_eq!(layout.displays[0].px(60), 90);
}

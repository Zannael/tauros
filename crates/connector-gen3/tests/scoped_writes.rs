//! G3-012: a write loads and checks what its change set needs. A map edit does not
//! read trainers, scripts or the sources scanned for flags, so a broken file there
//! does not stop it; an edit of that part, and an empty set (the validation before
//! a build or the tests), still read and report it.

mod common;

use std::fs;
use std::time::Instant;
use tauros_connector_gen3::Gen3Connector;
use tauros_model::*;

const PATHS: [&str; 4] = ["src", "include", "data", "tools/trainerproc"];

fn paint() -> ChangeSet {
    ChangeSet::new("Paint Route 101", Provenance::Human).with(Change::SetBlocks {
        layout: LayoutId::from("LAYOUT_ROUTE101"),
        blocks: vec![BlockEdit { x: 0, y: 0, metatile: 2, collision: 0, elevation: 3 }],
    })
}

fn loads(violations: &[Violation], file: &str) -> bool {
    violations.iter().any(|v| v.rule == "project.load" && v.message.contains(file))
}

#[test]
fn a_map_edit_reads_only_what_it_needs() {
    let Some(engine) = common::engine() else { return };
    let dir = common::fixture(&engine, "g3-scoped", &PATHS);
    let mut c = Gen3Connector::open(dir.path(), None).unwrap();

    // Timings of the same paint with everything loaded (an empty set's load) and scoped.
    let started = Instant::now();
    c.validate(&ChangeSet::new("full", Provenance::Human));
    let full = started.elapsed();
    let started = Instant::now();
    assert!(c.validate(&paint()).iter().all(|v| v.severity != Severity::Error));
    eprintln!("validate: whole project {full:?}, map edit {:?}", started.elapsed());

    // Broken trainers: the map edit still validates and writes.
    let party = dir.path().join("src/data/trainers.party");
    let good = fs::read_to_string(&party).unwrap();
    fs::write(&party, format!("{good}\n=== TRAINER_ROXANNE_1 ===\nName: Twice\n")).unwrap();
    let applied = c.apply(&paint()).unwrap();
    assert_eq!(applied.touched, ["data/layouts/Route101/map.bin"]);
    // A trainer edit and the whole-project check read the file and report it.
    let trainer = ChangeSet::new("remove", Provenance::Human).with(Change::RemoveTrainer { id: TrainerId::from("TRAINER_ROXANNE_1") });
    assert!(loads(&c.validate(&trainer), "trainers.party"), "{:?}", c.validate(&trainer));
    assert!(loads(&c.validate(&ChangeSet::new("full", Provenance::Human)), "trainers.party"));
    fs::write(&party, good).unwrap();

    // A duplicated Poryscript scene: map edits go on, scene edits and the whole check stop.
    let scenes = dir.path().join("data/scripts/scenes");
    fs::create_dir_all(&scenes).unwrap();
    fs::write(scenes.join("Route101_EventScript_RouteSign.pory"), "script Route101_EventScript_RouteSign { end }\n").unwrap();
    let mut moved = paint();
    if let Change::SetBlocks { blocks, .. } = &mut moved.changes[0] { blocks[0].metatile = 3; }
    c.apply(&moved).unwrap();
    let scene = ChangeSet::new("scene", Provenance::Human).with(Change::RemoveScene { label: ScriptLabel::from("Route101_EventScript_RouteSign") });
    assert!(loads(&c.validate(&scene), "Route101_EventScript_RouteSign"), "{:?}", c.validate(&scene));
    assert!(loads(&c.validate(&ChangeSet::new("full", Provenance::Human)), "Route101_EventScript_RouteSign"));
}

/// The quick metatile count agrees with the renderer on every id of every layout.
#[test]
fn metatile_counts_agree_with_the_renderer() {
    use tauros_connector_gen3::maps::{Layouts, LAYOUTS_FILE};
    use tauros_connector_gen3::render::{MetatileCounts, TilesetPair};
    let Some(engine) = common::engine() else { return };
    let layouts = Layouts::parse(&fs::read_to_string(engine.join(LAYOUTS_FILE)).unwrap()).unwrap();
    // One layout per tileset pair is enough: the counts depend only on the pair.
    let mut seen = std::collections::BTreeSet::new();
    for layout in layouts.all().iter().filter(|l| seen.insert((l.primary_tileset.clone(), l.secondary_tileset.clone()))) {
        let counts = MetatileCounts::read(&engine, layout);
        let pair = TilesetPair::load(&engine, layout, &mut Vec::new());
        for id in 0..=0x3FFu16 {
            assert_eq!(counts.defines(id), pair.metatile(id).is_some(), "{} metatile {id:#x}", layout.id);
        }
    }
    assert!(seen.len() > 50, "{} tileset pairs", seen.len());
}

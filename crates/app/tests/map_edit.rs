//! APP-009: map edits from the Maps view through the project session, against
//! `git archive` copies of the pinned expansion: paint, events, resize and new
//! maps, each one manual commit the view reads back; refused edits write nothing.
//! With `TAUROS_DOCKER_TESTS=1` the edited project builds in the container.
#[path = "../../connector-gen3/tests/common/mod.rs"]
mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use tauros_app::history::list_history;
use tauros_app::map_edit::{constant_case, MapEdit, NewMap};
use tauros_app::mcp_host::ProjectSession;
use tauros_model::{BlockEdit, Event, EventKind, Position};

const PATHS: [&str; 4] = ["src", "include", "data", "tools/trainerproc"];

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn paint(x: u16, y: u16, metatile: u16) -> MapEdit {
    MapEdit::Paint { blocks: vec![BlockEdit { x, y, metatile, collision: 1, elevation: 3 }] }
}

/// The edits the owner's walkthrough makes, applied to `project`.
fn edit_route101(project: &ProjectSession) {
    project.preview_maps().unwrap();
    let route = "MAP_ROUTE101";
    let before = project.map_view(route).unwrap();
    let metatile = if before.metatiles[5 * 20 + 4] == 0x001 { 0x002 } else { 0x001 };
    let started = std::time::Instant::now();
    project.check_point(route, 5, 5).unwrap();
    eprintln!("boot point check: {:?}", started.elapsed());
    let started = std::time::Instant::now();
    let result = project.edit_map(route, &paint(4, 5, metatile)).unwrap();
    eprintln!("one paint edit: {:?}", started.elapsed());
    let started = std::time::Instant::now();
    let other = if before.metatiles[6 * 20 + 4] == 0x001 { 0x002 } else { 0x001 };
    project.edit_map(route, &paint(4, 6, other)).unwrap();
    eprintln!("second paint edit: {:?}", started.elapsed());
    assert_eq!(result.touched, ["data/layouts/Route101/map.bin"]);
    let after = project.map_view(route).unwrap();
    assert_eq!((after.metatiles[5 * 20 + 4], after.collision[5 * 20 + 4]), (metatile, 1));
    assert_ne!(before.image, after.image, "the view draws the painted block");

    // NPC #0 moves; its fields stay (Route 101 has no warps).
    let first = before.events.iter().position(|e| e.kind() == EventKind::Npc).expect("Route 101 has no NPC");
    let mut moved = before.events[first].clone();
    let Event::Npc { position, .. } = &mut moved else { unreachable!() };
    *position = Position { x: position.x + 1, ..*position };
    let result = project.edit_map(route, &MapEdit::UpdateEvent { kind: EventKind::Npc, index: 0, event: moved.clone() }).unwrap();
    assert!(result.summary.starts_with("Move npc #0 of MAP_ROUTE101 to"), "{}", result.summary);
    assert_eq!(result.touched, ["data/maps/Route101/map.json"]);
    assert_eq!(project.map_view(route).unwrap().events[first], moved);

    // An NPC is added, edited and removed again.
    let npc = Event::Npc {
        local_id: None, graphics: "OBJ_EVENT_GFX_BOY_1".into(), position: Position { x: 10, y: 10, elevation: Some(3) },
        movement: Some("MOVEMENT_TYPE_FACE_DOWN".into()), script: None, visibility_flag: None, extensions: Default::default(),
    };
    let npcs = before.events.iter().filter(|e| e.kind() == EventKind::Npc).count();
    project.edit_map(route, &MapEdit::AddEvent { event: npc.clone() }).unwrap();
    // The connector fills a new NPC's Gen 3 fields (movement range, trainer type…).
    let added = project.map_view(route).unwrap().events.into_iter().filter(|e| e.kind() == EventKind::Npc).nth(npcs).unwrap();
    assert!(matches!(&added, Event::Npc { graphics, extensions, .. } if graphics == "OBJ_EVENT_GFX_BOY_1" && extensions.contains_key("trainer_type")), "{added:?}");
    let mut edited = added.clone();
    if let Event::Npc { graphics, .. } = &mut edited { *graphics = "OBJ_EVENT_GFX_GIRL_1".into(); }
    let result = project.edit_map(route, &MapEdit::UpdateEvent { kind: EventKind::Npc, index: npcs, event: edited.clone() }).unwrap();
    assert_eq!(result.summary, format!("Edit npc #{npcs} of MAP_ROUTE101"));
    assert!(project.map_view(route).unwrap().events.contains(&edited));
    project.edit_map(route, &MapEdit::RemoveEvent { kind: EventKind::Npc, index: npcs }).unwrap();
    assert_eq!(project.map_view(route).unwrap().events.len(), before.events.len());

    // Grown by two columns, filled with metatile 1.
    project.edit_map(route, &MapEdit::Resize { width: 22, height: 20, fill_metatile: Some(1) }).unwrap();
    let grown = project.map_view(route).unwrap();
    assert_eq!((grown.width, grown.metatiles[21]), (22, 1));

    // A new map on its own layout, then painted.
    let new = NewMap { name: "TaurosMeadow".into(), group: Some("gMapGroup_TownsAndRoutes".into()), layout: None, width: 12, height: 10,
        primary_tileset: Some("gTileset_General".into()), secondary_tileset: Some("gTileset_Petalburg".into()) };
    let created = project.create_map(&new).unwrap();
    assert_eq!(created.map, "MAP_TAUROS_MEADOW");
    project.edit_map("MAP_TAUROS_MEADOW", &paint(0, 0, 0x200)).unwrap();
    let meadow = project.map_view("MAP_TAUROS_MEADOW").unwrap();
    assert_eq!((meadow.width, meadow.height, meadow.metatiles[0]), (12, 10, 0x200));
}

#[test]
fn edits_are_manual_commits_the_view_reads_back() {
    let Some(engine) = common::engine() else { return };
    let dir = common::fixture(&engine, "app-map-edit", &PATHS);
    let project = ProjectSession::open(dir.path(), None, None).unwrap();
    let start = git(dir.path(), &["rev-parse", "HEAD"]);
    edit_route101(&project);
    let history = list_history(dir.path(), 20).unwrap();
    let ours: Vec<_> = history.iter().take(9).collect();
    assert!(ours.iter().all(|e| format!("{:?}", e.origin) == "Human"), "{ours:#?}");
    assert_eq!(git(dir.path(), &["rev-list", "--count", &format!("{}..HEAD", start.trim())]).trim(), "9");
    assert!(git(dir.path(), &["status", "--porcelain"]).is_empty());

    // Refused edits write nothing.
    let head = git(dir.path(), &["rev-parse", "HEAD"]);
    for (edit, cause) in [
        (paint(30, 0, 1), "outside"),
        (paint(0, 0, 0x3FF), "not defined"),
        (MapEdit::RemoveEvent { kind: EventKind::Trigger, index: 99 }, "no trigger #99"),
        (MapEdit::Resize { width: 0, height: 20, fill_metatile: None }, "at least 1x1"),
    ] {
        let err = project.edit_map("MAP_ROUTE101", &edit).unwrap_err();
        assert!(err.contains(cause), "{edit:?}: {err}");
    }
    assert_eq!(git(dir.path(), &["rev-parse", "HEAD"]), head);
    assert!(git(dir.path(), &["status", "--porcelain"]).is_empty());

    // The paint palette lists the primary set, then the secondary from 0x200.
    let sheet = project.metatile_sheet("MAP_ROUTE101").unwrap();
    assert!(sheet.primary_count > 0 && sheet.ids.len() > sheet.primary_count);
    assert_eq!(sheet.ids[sheet.primary_count], 0x200);
    assert!(sheet.behavior_names.values().any(|n| n == "MB_TALL_GRASS"));
    let options = project.map_options().unwrap();
    assert!(options.groups.contains(&"gMapGroup_TownsAndRoutes".to_owned()));
    assert!(options.layouts.iter().any(|l| l.id == "LAYOUT_TAUROS_MEADOW"));
}

/// New maps get their id from their name the way the game's maps are named.
#[test]
fn map_ids_follow_the_games_naming() {
    let Some(engine) = common::engine() else { return };
    let groups = fs::read_to_string(engine.join("data/maps/map_groups.json")).unwrap();
    let mut total = 0;
    let mut differ = Vec::new();
    for entry in fs::read_dir(engine.join("data/maps")).unwrap().flatten() {
        let Ok(text) = fs::read_to_string(entry.path().join("map.json")) else { continue };
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let (Some(id), Some(name)) = (json["id"].as_str(), json["name"].as_str()) else { continue };
        // FRLG maps carry a `_Frlg` folder suffix their ids do not have.
        if !groups.contains(&format!("\"{name}\"")) || name.ends_with("_Frlg") { continue }
        total += 1;
        if format!("MAP_{}", constant_case(name)) != id { differ.push(format!("{name} -> {id}")); }
    }
    eprintln!("{} of {total} map ids follow the rule; others: {:?}", total - differ.len(), &differ[..differ.len().min(12)]);
    assert!(total > 500 && differ.is_empty(), "{differ:?}");
}

#[test]
fn edited_maps_build_in_the_container() {
    let Some(engine) = common::engine() else { return };
    if std::env::var_os("TAUROS_DOCKER_TESTS").is_none() {
        eprintln!("SKIPPED: set TAUROS_DOCKER_TESTS=1 to run the container build tests");
        return;
    }
    let toolchain = tauros_connector_gen3::toolchain::Toolchain::for_repository(&common::repo_root()).unwrap();
    let Some(dir) = common::built_fixture(&engine, "app-map-edit-build") else { return };
    let project = ProjectSession::open(dir.path(), Some(toolchain), None).unwrap();
    edit_route101(&project);
    let built = project.build_only().unwrap_or_else(|e| panic!("build failed: {e}"));
    assert!(built.ok, "{:?}", built.diagnostics);
    let syms = fs::read_to_string(dir.path().join("pokeemerald.sym")).unwrap();
    for label in ["TaurosMeadow_MapScripts", "TaurosMeadow_Layout_Blockdata", "TaurosMeadow"] {
        assert!(syms.lines().any(|l| l.ends_with(&format!(" {label}"))), "{label} not linked");
    }
}

/// Prepares the project the owner opens in Tauros and then in Porymap: a full copy
/// of the pinned expansion, built when the base build exists.
/// `TAUROS_MAP_EDIT_CHECK_DIR=<empty dir> cargo test -p tauros-app --test map_edit prepare_check_project -- --ignored`
#[test]
#[ignore = "prepares a manual check project; needs TAUROS_MAP_EDIT_CHECK_DIR"]
fn prepare_check_project() {
    let Some(engine) = common::engine() else { return };
    let Some(target) = std::env::var_os("TAUROS_MAP_EDIT_CHECK_DIR") else { panic!("set TAUROS_MAP_EDIT_CHECK_DIR") };
    let dir = common::built_fixture(&engine, "app-map-edit-check").unwrap_or_else(|| common::fixture(&engine, "app-map-edit-check", &[]));
    let ok = Command::new("cp").arg("-a").arg(dir.path().join(".")).arg(&target).status().unwrap().success();
    assert!(ok, "copy failed");
}

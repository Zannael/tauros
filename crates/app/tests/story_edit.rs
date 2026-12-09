//! APP-002 exercises the same model-backed reads and writes as the editor IPC.
#[path = "../../connector-gen3/tests/common/mod.rs"]
mod common;

use std::fs;
use tauros_app::history::list_history;
use tauros_app::mcp_host::ProjectSession;
use tauros_app::story_edit::{EditorData, EditorKind, EditorSave};
use tauros_connector_gen3::toolchain::Toolchain;
use tauros_model::{FlagId, ItemId, MapId, Scene, ScriptLabel, ScriptLanguage, Trainer};

fn read_trainer(project: &ProjectSession, id: &str) -> Trainer {
    let EditorData::Trainers { records, .. } = project.story_data(EditorKind::Trainers).unwrap()
    else {
        unreachable!()
    };
    records
        .into_iter()
        .find(|trainer| trainer.id.0 == id)
        .unwrap()
}

fn edit_trainer(project: &ProjectSession) -> Trainer {
    let original = read_trainer(project, "TRAINER_ROXANNE_1");
    let mut draft = original.clone();
    draft.party.members[0].level += 1;
    draft.party.members[0].held_item = Some(ItemId::from("ITEM_ORAN_BERRY"));
    let applied = project
        .story_save(EditorSave::Trainers {
            expected: Some(original.clone()),
            draft: draft.clone(),
        })
        .unwrap();
    assert_eq!(applied.touched, ["src/data/trainers.party"]);
    assert_eq!(read_trainer(project, &draft.id.0), draft);

    let mut stale = original.clone();
    stale.name = "Stale edit".into();
    assert!(project
        .story_save(EditorSave::Trainers {
            expected: Some(original),
            draft: stale,
        })
        .unwrap_err()
        .contains("changed on disk"));
    assert!(project
        .story_save(EditorSave::Trainers {
            expected: None,
            draft: draft.clone(),
        })
        .unwrap_err()
        .contains("already exists"));
    let unchanged = project
        .story_save(EditorSave::Trainers {
            expected: Some(draft.clone()),
            draft: draft.clone(),
        })
        .unwrap();
    assert!(unchanged.commit.is_none());
    draft
}

#[test]
fn trainer_party_roundtrips_and_stale_saves_are_refused() {
    let Some(engine) = common::engine() else {
        return;
    };
    let fixture = common::fixture(
        &engine,
        "story-trainer",
        &["src", "include", "data", "tools/trainerproc"],
    );
    let project = ProjectSession::open(fixture.path(), None, None).unwrap();
    let draft = edit_trainer(&project);
    let history = list_history(fixture.path(), 5).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(format!("{:?}", history[0].origin), "Human");
    assert_eq!(
        read_trainer(
            &ProjectSession::open(fixture.path(), None, None).unwrap(),
            &draft.id.0
        ),
        draft,
    );
}

#[test]
fn trainer_and_poryscript_edits_compile_and_link() {
    let Some(engine) = common::engine() else {
        return;
    };
    if std::env::var_os("TAUROS_DOCKER_TESTS").is_none() {
        eprintln!("SKIPPED: set TAUROS_DOCKER_TESTS=1 to run the container build test");
        return;
    }
    let Some(fixture) = common::built_fixture(&engine, "story-build") else {
        return;
    };
    let toolchain = Toolchain::for_repository(&common::repo_root()).unwrap();
    let project = ProjectSession::open(fixture.path(), Some(toolchain), None).unwrap();
    let draft = edit_trainer(&project);

    let mut new_trainer = draft.clone();
    new_trainer.id = "TRAINER_TAUROS_EDITOR".into();
    new_trainer.name = "TAUROS".into();
    project
        .story_save(EditorSave::Trainers {
            expected: None,
            draft: new_trainer.clone(),
        })
        .unwrap();
    assert_eq!(read_trainer(&project, &new_trainer.id.0), new_trainer);

    let label = "Route101_EventScript_TaurosEditor";
    let mut scene = Scene {
        label: ScriptLabel::from(label),
        map: Some(MapId::from("MAP_ROUTE101")),
        language: ScriptLanguage::Poryscript,
        source: format!("script {label} {{\n    end\n}}\n"),
    };
    let first = project
        .story_save(EditorSave::Scripts {
            expected: None,
            draft: scene.clone(),
            allocate_flags: vec![],
        })
        .unwrap();
    assert!(first.touched.iter().any(|path| path.ends_with(".inc")));
    let original = scene.clone();
    scene.source =
        format!("script {label} {{\n    setflag(FLAG_TAUROS_EDITOR_SCENE)\n    end\n}}\n");
    project
        .story_save(EditorSave::Scripts {
            expected: Some(original),
            draft: scene.clone(),
            allocate_flags: vec![FlagId::from("FLAG_TAUROS_EDITOR_SCENE")],
        })
        .unwrap();

    let mut invalid = scene.clone();
    invalid.source = format!("script {label} {{\n    if (\n}}\n");
    let failure = project
        .story_save(EditorSave::Scripts {
            expected: Some(scene.clone()),
            draft: invalid,
            allocate_flags: vec![FlagId::from("FLAG_TAUROS_EDITOR_INVALID")],
        })
        .unwrap_err();
    assert!(
        failure.contains(".pory") && failure.contains("line"),
        "{failure}"
    );
    let flags = fs::read_to_string(fixture.path().join("include/constants/flags.h")).unwrap();
    assert!(
        flags.contains("FLAG_TAUROS_EDITOR_SCENE") && !flags.contains("FLAG_TAUROS_EDITOR_INVALID")
    );

    let reopened = ProjectSession::open(fixture.path(), None, None).unwrap();
    let EditorData::Scripts { records } = reopened.story_data(EditorKind::Scripts).unwrap() else {
        unreachable!()
    };
    assert!(records.contains(&scene));
    let references = reopened
        .story_references("FLAG_TAUROS_EDITOR_SCENE")
        .unwrap();
    assert!(references
        .iter()
        .any(|reference| reference.scene && reference.label == label));
    let history = list_history(fixture.path(), 10).unwrap();
    assert_eq!(history.len(), 5);
    assert!(history[..4]
        .iter()
        .all(|commit| format!("{:?}", commit.origin) == "Human"));
    let build = project.build_only().unwrap();
    assert!(build.ok, "{:?}", build.diagnostics);
    let symbols = fs::read_to_string(fixture.path().join("pokeemerald.sym")).unwrap();
    assert!(symbols
        .lines()
        .any(|line| line.ends_with(&format!(" {label}"))));
}

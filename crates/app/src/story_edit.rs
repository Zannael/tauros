//! Model-backed data and optimistic saves for the Trainers and Scripts views.
use serde::{Deserialize, Serialize};
use tauros_model::{
    Applied, Change, ChangeSet, Connector, ConnectorError, Event, FlagId, ProjectSnapshot,
    Provenance, Scene, ScriptLanguage, Species, Trainer,
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorKind {
    Trainers,
    Scripts,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EditorData {
    Trainers {
        records: Vec<Trainer>,
        species: Vec<Species>,
    },
    Scripts {
        records: Vec<Scene>,
    },
}

impl EditorData {
    pub fn from_snapshot(kind: EditorKind, snapshot: ProjectSnapshot) -> Self {
        match kind {
            EditorKind::Trainers => Self::Trainers {
                records: snapshot.trainers.into_values().collect(),
                species: snapshot.species.into_values().collect(),
            },
            EditorKind::Scripts => Self::Scripts {
                records: snapshot
                    .scenes
                    .into_values()
                    .filter(|scene| scene.language == ScriptLanguage::Poryscript)
                    .collect(),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EditorSave {
    Trainers {
        expected: Option<Trainer>,
        draft: Trainer,
    },
    Scripts {
        expected: Option<Scene>,
        draft: Scene,
        allocate_flags: Vec<FlagId>,
    },
}

fn check_current<T: PartialEq>(expected: Option<&T>, current: Option<&T>) -> Result<(), String> {
    if expected == current {
        return Ok(());
    }
    Err(if expected.is_none() {
        "This identifier already exists. Choose a different one."
    } else {
        "This entry changed on disk. Reload it before saving."
    }
    .into())
}

pub fn save(connector: &mut dyn Connector, edit: EditorSave) -> Result<Applied, String> {
    let snapshot = connector.load().map_err(|error| error.to_string())?;
    let changes = match edit {
        EditorSave::Trainers { expected, draft } => {
            if expected.as_ref().is_some_and(|old| old.id != draft.id) {
                return Err("An existing trainer's identifier cannot be changed.".into());
            }
            check_current(expected.as_ref(), snapshot.trainers.get(&draft.id))?;
            let verb = if expected.is_some() { "Edit" } else { "Create" };
            ChangeSet::new(format!("{verb} trainer {}", draft.id), Provenance::Human)
                .with(Change::UpsertTrainer { trainer: draft })
        }
        EditorSave::Scripts {
            expected,
            draft,
            allocate_flags,
        } => {
            if draft.language != ScriptLanguage::Poryscript {
                return Err("The Scripts editor accepts Poryscript scenes.".into());
            }
            if expected
                .as_ref()
                .is_some_and(|old| old.label != draft.label)
            {
                return Err("An existing scene's label cannot be changed.".into());
            }
            check_current(expected.as_ref(), snapshot.scenes.get(&draft.label))?;
            let verb = if expected.is_some() { "Edit" } else { "Create" };
            let mut changes =
                ChangeSet::new(format!("{verb} scene {}", draft.label), Provenance::Human);
            for id in allocate_flags {
                changes = changes.with(Change::AllocateFlag { id });
            }
            changes.with(Change::UpsertScene { scene: draft })
        }
    };
    connector.apply(&changes).map_err(|error| match error {
        ConnectorError::Build(diagnostics) => diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.file {
                Some(file) => format!("{file}: {}", diagnostic.message),
                None => diagnostic.message.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.to_string(),
    })
}

#[derive(Serialize)]
pub struct Reference {
    pub label: String,
    pub map: Option<String>,
    pub scene: bool,
    pub event_index: Option<usize>,
}

/// Find identifier references in modelled scene text and map event bindings.
/// The label's own scene (including its declaration) is excluded.
pub fn references(snapshot: ProjectSnapshot, symbol: &str) -> Vec<Reference> {
    if symbol.is_empty()
        || !symbol
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Vec::new();
    }
    let mut found = Vec::new();
    for scene in snapshot
        .scenes
        .into_values()
        .filter(|scene| scene.label.0 != symbol)
    {
        if scene
            .source
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|token| token == symbol)
        {
            found.push(Reference {
                label: scene.label.0,
                map: scene.map.map(|map| map.0),
                scene: scene.language == ScriptLanguage::Poryscript,
                event_index: None,
            });
        }
    }
    for map in snapshot.maps.into_values() {
        let mut counts = std::collections::BTreeMap::new();
        for (index, event) in map.events.iter().enumerate() {
            let number = counts.entry(event.kind()).or_insert(0);
            *number += 1;
            let script = match event {
                Event::Npc { script, .. } | Event::Background { script, .. } => script.as_ref(),
                Event::Trigger { script, .. } => Some(script),
                Event::Warp { .. } => None,
            };
            if script.is_some_and(|script| script.0 == symbol) {
                found.push(Reference {
                    label: format!("{} · {:?} {number}", map.name, event.kind()),
                    map: Some(map.id.0.clone()),
                    scene: false,
                    event_index: Some(index),
                });
            }
        }
    }
    found
}

//! Shared read-only model queries. The connector supplies game data and
//! vocabularies, while entity fields come from the model's serde schemas.

use schemars::{schema_for, JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauros_model::{
    Connection, Connector, Event, Flag, Map, Party, PartyMember, ProjectSnapshot, Scene, Species,
    Trainer,
};

use crate::domain::DomainToolError;

macro_rules! entity_kinds {
    ($($kind:ident => ($entity:ty, $identity:literal)),+ $(,)?) => {
        #[derive(Clone, Copy, Deserialize, Serialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        pub enum EntityKind { $($kind),+ }

        impl EntityKind {
            const ALL: &[Self] = &[$(Self::$kind),+];

            fn schema(self) -> Schema {
                match self { $(Self::$kind => schema_for!($entity)),+ }
            }

            fn identity(self) -> &'static str {
                match self { $(Self::$kind => $identity),+ }
            }
        }
    }
}

entity_kinds! {
    Trainer => (Trainer, "trainer ID"),
    Party => (Party, "trainer ID"),
    PartyMember => (PartyMember, "trainer ID / zero-based slot, joined by /"),
    Map => (Map, "map ID"),
    Event => (Event, "map ID / event kind / zero-based index within kind, joined by /"),
    Connection => (Connection, "map ID / zero-based connection index, joined by /"),
    Scene => (Scene, "scene label"),
    Species => (Species, "species ID"),
    Flag => (Flag, "flag ID"),
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescribeRequest {
    /// Restrict entity schemas to this kind.
    pub kind: Option<EntityKind>,
    /// Return a page of constants in this named vocabulary.
    pub vocabulary: Option<String>,
    /// Case-insensitive substring in the constant name (requires vocabulary).
    pub contains: Option<String>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Filter {
    /// Compare a JSON value exactly (case-sensitive for strings).
    Eq { field: String, value: Value },
    /// Compare a text field using a case-insensitive substring.
    Contains { field: String, value: String },
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryRequest {
    pub kind: EntityKind,
    /// All clauses must match. Use dotted fields, with decimal indices for arrays.
    pub filter: Option<Vec<Filter>>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetRequest {
    pub kind: EntityKind,
    /// Exact ID from query.
    pub id: String,
}

pub(crate) fn error(kind: &str, message: impl Into<String>) -> DomainToolError {
    DomainToolError {
        ok: false,
        kind: kind.into(),
        message: message.into(),
        violations: Vec::new(),
        diagnostics: Vec::new(),
    }
}

pub(crate) fn page_size(limit: Option<usize>) -> Result<usize, DomainToolError> {
    let limit = limit.unwrap_or(25);
    if !(1..=100).contains(&limit) {
        return Err(error("invalid_request", "limit must be between 1 and 100"));
    }
    Ok(limit)
}

pub fn describe(connector: &dyn Connector, req: DescribeRequest) -> Result<Value, DomainToolError> {
    let vocab = connector
        .constant_vocabularies()
        .map_err(DomainToolError::from_connector_error)?;
    if let Some(name) = req.vocabulary {
        let constants = vocab
            .get(&name)
            .ok_or_else(|| error("not_found", format!("unknown vocabulary {name}")))?;
        let term = req.contains.unwrap_or_default().to_lowercase();
        let limit = page_size(req.limit)?;
        let offset = req.offset.unwrap_or_default();
        let mut matches = constants
            .iter()
            .filter(|value| value.to_lowercase().contains(&term));
        let page: Vec<_> = matches.by_ref().skip(offset).take(limit).collect();
        let next_offset = matches.next().map(|_| offset + page.len());
        return Ok(json!({ "vocabulary": name, "constants": page, "next_offset": next_offset }));
    }
    if req.contains.is_some() || req.offset.is_some() || req.limit.is_some() {
        return Err(error(
            "invalid_request",
            "constant filters and pagination require vocabulary",
        ));
    }
    let kinds = req
        .kind
        .as_ref()
        .map_or(EntityKind::ALL, std::slice::from_ref);
    Ok(json!({
        "game": connector.info(),
        "kinds": kinds.iter().map(|kind| json!({
            "kind": kind, "id": kind.identity(), "schema": kind.schema(),
        })).collect::<Vec<_>>(),
        "vocabularies": vocab.iter().map(|(name, constants)| json!({
            "name": name, "count": constants.len(),
        })).collect::<Vec<_>>(),
    }))
}

struct Row {
    id: String,
    parent: Option<String>,
    entity: Value,
}

impl Row {
    fn new(id: impl Into<String>, parent: Option<&str>, entity: impl Serialize) -> Self {
        Self {
            id: id.into(),
            parent: parent.map(str::to_owned),
            entity: json!(entity),
        }
    }

    fn field(&self, field: &str) -> Option<Value> {
        match field {
            "id" => Some(json!(self.id)),
            "parent" => Some(json!(self.parent)),
            other => {
                let mut value = &self.entity;
                for part in other.split('.') {
                    value = if value.is_array() {
                        value.get(part.parse::<usize>().ok()?)?
                    } else {
                        value.get(part)?
                    };
                }
                Some(value.clone())
            }
        }
    }
}

fn rows(kind: EntityKind, snapshot: &ProjectSnapshot) -> Box<dyn Iterator<Item = Row> + '_> {
    match kind {
        EntityKind::Trainer => Box::new(
            snapshot
                .trainers
                .iter()
                .map(|(id, entity)| Row::new(&id.0, None, entity)),
        ),
        EntityKind::Party => Box::new(
            snapshot
                .trainers
                .iter()
                .map(|(id, trainer)| Row::new(&id.0, Some(&id.0), &trainer.party)),
        ),
        EntityKind::PartyMember => Box::new(snapshot.trainers.iter().flat_map(|(id, trainer)| {
            trainer
                .party
                .members
                .iter()
                .enumerate()
                .map(move |(slot, member)| Row::new(format!("{id}/{slot}"), Some(&id.0), member))
        })),
        EntityKind::Map => Box::new(
            snapshot
                .maps
                .iter()
                .map(|(id, entity)| Row::new(&id.0, None, entity)),
        ),
        EntityKind::Event => Box::new(snapshot.maps.iter().flat_map(|(id, map)| {
            let mut indices = std::collections::BTreeMap::new();
            map.events.iter().map(move |event| {
                let index = indices.entry(event.kind()).or_insert(0);
                let kind = json!(event.kind());
                let row = Row::new(
                    format!("{id}/{}/{index}", kind.as_str().unwrap_or_default()),
                    Some(&id.0),
                    event,
                );
                *index += 1;
                row
            })
        })),
        EntityKind::Connection => Box::new(snapshot.maps.iter().flat_map(|(id, map)| {
            map.connections
                .iter()
                .enumerate()
                .map(move |(index, connection)| {
                    Row::new(format!("{id}/{index}"), Some(&id.0), connection)
                })
        })),
        EntityKind::Scene => Box::new(
            snapshot
                .scenes
                .iter()
                .map(|(id, entity)| Row::new(&id.0, None, entity)),
        ),
        EntityKind::Species => Box::new(
            snapshot
                .species
                .iter()
                .map(|(id, entity)| Row::new(&id.0, None, entity)),
        ),
        EntityKind::Flag => Box::new(
            snapshot
                .flags
                .iter()
                .map(|(id, entity)| Row::new(&id.0, None, entity)),
        ),
    }
}

pub fn query(connector: &dyn Connector, req: QueryRequest) -> Result<Value, DomainToolError> {
    let limit = page_size(req.limit)?;
    let offset = req.offset.unwrap_or_default();
    let snapshot = connector
        .load()
        .map_err(DomainToolError::from_connector_error)?;
    let filters = req.filter.unwrap_or_default();
    let mut matching = rows(req.kind, &snapshot).filter(|row| {
        filters.iter().all(|filter| match filter {
            Filter::Eq { field, value } => row.field(field).as_ref() == Some(value),
            Filter::Contains { field, value } => row
                .field(field)
                .and_then(|current| {
                    current
                        .as_str()
                        .map(|text| text.to_lowercase().contains(&value.to_lowercase()))
                })
                .unwrap_or(false),
        })
    });
    let items: Vec<_> = matching
        .by_ref()
        .skip(offset)
        .take(limit)
        .map(|row| {
            json!({
                "id": row.id, "parent": row.parent, "name": row.entity.get("name"),
            })
        })
        .collect();
    let next_offset = matching.next().map(|_| offset + items.len());
    Ok(json!({ "kind": req.kind, "items": items, "next_offset": next_offset }))
}

pub fn get(connector: &dyn Connector, req: GetRequest) -> Result<Value, DomainToolError> {
    let snapshot = connector
        .load()
        .map_err(DomainToolError::from_connector_error)?;
    let row = rows(req.kind, &snapshot)
        .find(|row| row.id == req.id)
        .ok_or_else(|| error("not_found", format!("no entity with ID {}", req.id)))?;
    Ok(json!({ "kind": req.kind, "id": row.id, "parent": row.parent, "entity": row.entity }))
}

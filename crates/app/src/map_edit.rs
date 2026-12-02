//! Map editing from the Maps view (APP-009): the edits the window sends, turned
//! into model change sets the connector validates, snapshots and records as manual
//! changes, plus the metatile sheet the paint palette shows. Every write goes
//! through `Connector::apply`, so files stay Porymap-compatible.

use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauros_connector_gen3::maps::{Layout, MapGroups, Layouts, MAP_GROUPS_FILE, LAYOUTS_FILE};
use tauros_connector_gen3::render::{behavior_names, TilesetPair, METATILE_PX};
use tauros_model::{
    BlockEdit, Change, ChangeSet, Event, EventKind, Extensions, LayoutId, Map, MapGeometry, MapId, Provenance, Value,
};

/// One edit of the open map, as the window sends it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum MapEdit {
    /// Sets blocks of the map's layout (one paint stroke or fill).
    Paint { blocks: Vec<BlockEdit> },
    AddEvent { event: Event },
    /// Replaces event `index` of `kind` (its fields or its position).
    UpdateEvent { kind: EventKind, index: usize, event: Event },
    RemoveEvent { kind: EventKind, index: usize },
    /// Resizes the map's layout, keeping the top-left corner.
    Resize { width: u16, height: u16, fill_metatile: Option<u16> },
}

/// A new map, on a new layout or on an existing one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NewMap {
    /// Folder and name, e.g. `TaurosMeadow`; the id is `MAP_` + its constant form.
    pub name: String,
    pub group: Option<String>,
    /// Reuse this layout instead of creating one.
    pub layout: Option<String>,
    pub width: u16,
    pub height: u16,
    pub primary_tileset: Option<String>,
    pub secondary_tileset: Option<String>,
}

/// What a write did, for the window and its notifications.
#[derive(Debug, Clone, Serialize)]
pub struct EditResult {
    pub summary: String,
    pub commit: Option<String>,
    pub touched: Vec<String>,
    /// The map to show afterwards (the created one for a new map).
    pub map: String,
}

const KINDS: [(EventKind, &str); 4] =
    [(EventKind::Npc, "npc"), (EventKind::Warp, "warp"), (EventKind::Trigger, "trigger"), (EventKind::Background, "background")];

fn kind_name(kind: EventKind) -> &'static str {
    KINDS.iter().find(|(k, _)| *k == kind).map(|(_, n)| *n).unwrap_or("event")
}

fn layout_of(map: &Map) -> Result<(&LayoutId, u16, u16), String> {
    match &map.geometry {
        MapGeometry::Grid { layout, width, height } => Ok((layout, *width, *height)),
        MapGeometry::External { .. } => Err(format!("{} has no tile grid", map.id)),
    }
}

/// Index into `map.events` of event `index` of `kind`.
fn position_of(map: &Map, kind: EventKind, index: usize) -> Result<usize, String> {
    map.events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind() == kind)
        .nth(index)
        .map(|(at, _)| at)
        .ok_or_else(|| format!("{} has no {} #{index}", map.id, kind_name(kind)))
}

/// The change set for `edit` of `map`, recorded as a manual change.
pub fn change_set(map: &Map, edit: &MapEdit) -> Result<ChangeSet, String> {
    let (layout, _, _) = layout_of(map)?;
    let id = &map.id;
    let human = |summary: String| ChangeSet::new(summary, Provenance::Human);
    Ok(match edit {
        MapEdit::Paint { blocks } => {
            let summary = match blocks.as_slice() {
                [b] => format!("Paint ({}, {}) of {id} with metatile {:#05x}", b.x, b.y, b.metatile),
                _ => format!("Paint {} blocks of {id}", blocks.len()),
            };
            human(summary).with(Change::SetBlocks { layout: layout.clone(), blocks: blocks.clone() })
        }
        MapEdit::AddEvent { event } => {
            let p = event.position();
            let number = map.events.iter().filter(|e| e.kind() == event.kind()).count();
            human(format!("Add {} #{number} to {id} at ({}, {})", kind_name(event.kind()), p.x, p.y))
                .with(Change::AddEvent { map: id.clone(), event: event.clone() })
        }
        MapEdit::UpdateEvent { kind, index, event } => {
            if event.kind() != *kind {
                return Err(format!("{} #{index} cannot become a {}", kind_name(*kind), kind_name(event.kind())));
            }
            let at = position_of(map, *kind, *index)?;
            let (before, after) = (map.events[at].position(), event.position());
            let mut moved = map.events[at].clone();
            set_position(&mut moved, *after);
            let summary = if moved == *event && before != after {
                format!("Move {} #{index} of {id} to ({}, {})", kind_name(*kind), after.x, after.y)
            } else {
                format!("Edit {} #{index} of {id}", kind_name(*kind))
            };
            let mut updated = map.clone();
            updated.events[at] = event.clone();
            human(summary).with(Change::UpsertMap { map: updated })
        }
        MapEdit::RemoveEvent { kind, index } => {
            position_of(map, *kind, *index)?;
            human(format!("Remove {} #{index} from {id}", kind_name(*kind)))
                .with(Change::RemoveEvent { map: id.clone(), kind: *kind, index: *index })
        }
        MapEdit::Resize { width, height, fill_metatile } => {
            let mut properties = Extensions::new();
            if let Some(fill) = fill_metatile {
                properties.insert("fill_metatile".into(), Value::Int(i64::from(*fill)));
            }
            human(format!("Resize {layout} of {id} to {width}x{height}"))
                .with(Change::ResizeLayout { layout: layout.clone(), width: *width, height: *height, properties })
        }
    })
}

fn set_position(event: &mut Event, to: tauros_model::Position) {
    match event {
        Event::Npc { position, .. } | Event::Warp { position, .. } | Event::Trigger { position, .. } | Event::Background { position, .. } => {
            *position = to
        }
    }
}

/// `TaurosMeadow` → `TAUROS_MEADOW`, `Route121` → `ROUTE121`: an underscore where a
/// capital follows a lower-case letter or ends a run of capitals, as the game's own
/// map constants are spelled.
pub fn constant_case(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let boundary = i > 0
            && c.is_ascii_uppercase()
            && (chars[i - 1].is_ascii_lowercase() || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase()) && chars[i - 1].is_ascii_uppercase());
        if boundary {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// The change set creating `new` (with its layout unless it reuses one).
pub fn create_map_set(new: &NewMap) -> Result<ChangeSet, String> {
    let name = new.name.trim();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("'{name}' must be a name made of letters, digits and underscores, like TaurosMeadow"));
    }
    let constant = constant_case(name);
    let id = MapId::from(format!("MAP_{constant}").as_str());
    let mut set = ChangeSet::new(format!("Create map {id}"), Provenance::Human);
    let layout = match &new.layout {
        Some(existing) => LayoutId::from(existing.as_str()),
        None => {
            let layout = LayoutId::from(format!("LAYOUT_{constant}").as_str());
            let mut properties = Extensions::new();
            for (key, value) in [("primary_tileset", &new.primary_tileset), ("secondary_tileset", &new.secondary_tileset)] {
                if let Some(v) = value.as_ref().filter(|v| !v.is_empty()) {
                    properties.insert(key.into(), Value::Text(v.clone()));
                }
            }
            set = set.with(Change::CreateLayout { layout: layout.clone(), width: new.width, height: new.height, properties });
            layout
        }
    };
    let mut properties = Extensions::new();
    if let Some(group) = new.group.as_ref().filter(|g| !g.is_empty()) {
        properties.insert("group".into(), Value::Text(group.clone()));
    }
    let map = Map {
        id,
        name: name.to_owned(),
        geometry: MapGeometry::Grid { layout, width: new.width, height: new.height },
        events: Vec::new(),
        connections: Vec::new(),
        properties,
    };
    Ok(set.with(Change::UpsertMap { map }))
}

/// What the New map form offers: groups, layouts and the tileset pairs in use.
#[derive(Debug, Clone, Serialize)]
pub struct MapOptions {
    pub groups: Vec<String>,
    pub layouts: Vec<LayoutOption>,
    pub primary_tilesets: Vec<String>,
    pub secondary_tilesets: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LayoutOption {
    pub id: String,
    pub width: u16,
    pub height: u16,
    pub primary_tileset: String,
    pub secondary_tileset: String,
}

pub fn map_options(dir: &Path) -> Result<MapOptions, String> {
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).map_err(|e| format!("{rel}: {e}"));
    let groups = MapGroups::parse(&read(MAP_GROUPS_FILE)?).map_err(|e| format!("{MAP_GROUPS_FILE}: {}", e.0))?.groups();
    let layouts = Layouts::parse(&read(LAYOUTS_FILE)?).map_err(|e| format!("{LAYOUTS_FILE}: {}", e.0))?;
    let mut primary: Vec<String> = Vec::new();
    let mut secondary: Vec<String> = Vec::new();
    for l in layouts.all() {
        if !primary.contains(&l.primary_tileset) { primary.push(l.primary_tileset.clone()); }
        if !secondary.contains(&l.secondary_tileset) && !matches!(l.secondary_tileset.as_str(), "0" | "NULL") {
            secondary.push(l.secondary_tileset.clone());
        }
    }
    primary.sort();
    secondary.sort();
    Ok(MapOptions {
        groups,
        layouts: layouts
            .all()
            .iter()
            .map(|l| LayoutOption {
                id: l.id.clone(),
                width: l.width,
                height: l.height,
                primary_tileset: l.primary_tileset.clone(),
                secondary_tileset: l.secondary_tileset.clone(),
            })
            .collect(),
        primary_tilesets: primary,
        secondary_tilesets: secondary,
    })
}

/// Every metatile a layout's tilesets define, drawn in rows of [`SHEET_COLUMNS`]:
/// the primary set, then the secondary set (its ids start after the primary split).
#[derive(Debug, Clone, Serialize)]
pub struct MetatileSheet {
    pub layout: String,
    pub columns: u16,
    /// `data:image/png;base64,…`, 16 px per metatile.
    pub image: String,
    /// Metatile id of each cell, in reading order.
    pub ids: Vec<u16>,
    pub behaviors: Vec<Option<u32>>,
    pub behavior_names: std::collections::BTreeMap<u32, String>,
    /// Cells before this index are the primary tileset's.
    pub primary_count: usize,
    pub problems: Vec<String>,
}

pub const SHEET_COLUMNS: u16 = 8;

pub fn metatile_sheet(dir: &Path, layout: &Layout) -> Result<MetatileSheet, String> {
    let mut problems = Vec::new();
    let pair = TilesetPair::load(dir, layout, &mut problems);
    let count = |words: usize| words / 8;
    let primary = count(pair.primary.metatiles.len()).min(pair.limits.metatiles_in_primary);
    let secondary = count(pair.secondary.metatiles.len());
    let split = pair.limits.metatiles_in_primary as u16;
    let ids: Vec<u16> = (0..primary as u16).chain((0..secondary as u16).map(|i| split + i)).collect();
    let columns = usize::from(SHEET_COLUMNS);
    let rows = ids.len().div_ceil(columns).max(1);
    let stride = columns * METATILE_PX;
    let mut rgba = vec![0; stride * rows * METATILE_PX * 4];
    for (n, id) in ids.iter().enumerate() {
        pair.draw_metatile(*id, &mut rgba, stride, (n % columns) * METATILE_PX, (n / columns) * METATILE_PX);
    }
    let png = crate::map_view::encode_png(stride as u32, (rows * METATILE_PX) as u32, &rgba)?;
    let behaviors: Vec<Option<u32>> = ids.iter().map(|id| pair.behavior(*id)).collect();
    let names = behavior_names(dir);
    Ok(MetatileSheet {
        layout: layout.id.clone(),
        columns: SHEET_COLUMNS,
        image: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)),
        behavior_names: behaviors.iter().flatten().filter_map(|b| names.get(b).map(|n| (*b, n.clone()))).collect(),
        ids,
        behaviors,
        primary_count: primary,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauros_model::Position;

    fn map() -> Map {
        let at = |x, y| Position { x, y, elevation: Some(0) };
        Map {
            id: MapId::from("MAP_ROUTE101"),
            name: "Route101".into(),
            geometry: MapGeometry::Grid { layout: LayoutId::from("LAYOUT_ROUTE101"), width: 20, height: 20 },
            events: vec![
                Event::Warp { position: at(1, 1), destination_map: MapId::from("MAP_A"), destination_warp: 0, extensions: Extensions::new() },
                Event::Background { background: "sign".into(), position: at(2, 2), script: None, extensions: Extensions::new() },
                Event::Warp { position: at(5, 7), destination_map: MapId::from("MAP_B"), destination_warp: 2, extensions: Extensions::new() },
            ],
            connections: vec![],
            properties: Extensions::new(),
        }
    }

    fn warp(x: i32, y: i32, to: &str, n: u16) -> Event {
        Event::Warp { position: Position { x, y, elevation: Some(0) }, destination_map: MapId::from(to), destination_warp: n, extensions: Extensions::new() }
    }

    #[test]
    fn paint_targets_the_maps_layout() {
        let blocks = vec![BlockEdit { x: 1, y: 2, metatile: 0x1D4, collision: 0, elevation: 3 }];
        let set = change_set(&map(), &MapEdit::Paint { blocks: blocks.clone() }).unwrap();
        assert_eq!(set.summary, "Paint (1, 2) of MAP_ROUTE101 with metatile 0x1d4");
        assert_eq!(set.provenance, Provenance::Human);
        assert_eq!(set.changes, [Change::SetBlocks { layout: LayoutId::from("LAYOUT_ROUTE101"), blocks }]);
    }

    #[test]
    fn events_are_addressed_within_their_kind() {
        let m = map();
        // Warp #1 is the third event.
        let set = change_set(&m, &MapEdit::UpdateEvent { kind: EventKind::Warp, index: 1, event: warp(6, 7, "MAP_B", 2) }).unwrap();
        assert_eq!(set.summary, "Move warp #1 of MAP_ROUTE101 to (6, 7)");
        let Change::UpsertMap { map: updated } = &set.changes[0] else { panic!() };
        assert_eq!(updated.events[2], warp(6, 7, "MAP_B", 2));
        assert_eq!(updated.events[..2], m.events[..2]);
        let set = change_set(&m, &MapEdit::UpdateEvent { kind: EventKind::Warp, index: 1, event: warp(5, 7, "MAP_C", 0) }).unwrap();
        assert_eq!(set.summary, "Edit warp #1 of MAP_ROUTE101");
        assert!(change_set(&m, &MapEdit::UpdateEvent { kind: EventKind::Warp, index: 2, event: warp(0, 0, "MAP_B", 0) }).is_err());
        assert!(change_set(&m, &MapEdit::UpdateEvent { kind: EventKind::Npc, index: 0, event: warp(0, 0, "MAP_B", 0) }).is_err());
        let set = change_set(&m, &MapEdit::AddEvent { event: warp(3, 3, "MAP_A", 0) }).unwrap();
        assert_eq!(set.summary, "Add warp #2 to MAP_ROUTE101 at (3, 3)");
        let set = change_set(&m, &MapEdit::RemoveEvent { kind: EventKind::Background, index: 0 }).unwrap();
        assert_eq!(set.changes, [Change::RemoveEvent { map: MapId::from("MAP_ROUTE101"), kind: EventKind::Background, index: 0 }]);
    }

    #[test]
    fn resize_and_new_maps() {
        let set = change_set(&map(), &MapEdit::Resize { width: 24, height: 22, fill_metatile: Some(1) }).unwrap();
        assert_eq!(set.summary, "Resize LAYOUT_ROUTE101 of MAP_ROUTE101 to 24x22");
        assert!(matches!(&set.changes[0], Change::ResizeLayout { width: 24, height: 22, properties, .. } if properties["fill_metatile"] == Value::Int(1)));
        assert_eq!(constant_case("TaurosMeadow"), "TAUROS_MEADOW");
        assert_eq!(constant_case("Route121"), "ROUTE121");
        assert_eq!(constant_case("SSTidalB1F"), "SS_TIDAL_B1F");
        let new = NewMap { name: "TaurosMeadow".into(), group: Some("gMapGroup_TownsAndRoutes".into()), layout: None, width: 16, height: 12,
            primary_tileset: Some("gTileset_General".into()), secondary_tileset: Some("gTileset_Petalburg".into()) };
        let set = create_map_set(&new).unwrap();
        assert_eq!(set.summary, "Create map MAP_TAUROS_MEADOW");
        assert!(matches!(&set.changes[0], Change::CreateLayout { layout, width: 16, height: 12, .. } if layout.0 == "LAYOUT_TAUROS_MEADOW"));
        assert!(matches!(&set.changes[1], Change::UpsertMap { map } if map.name == "TaurosMeadow" && map.properties["group"] == Value::Text("gMapGroup_TownsAndRoutes".into())));
        let reuse = create_map_set(&NewMap { layout: Some("LAYOUT_ROUTE101".into()), ..new.clone() }).unwrap();
        assert_eq!(reuse.changes.len(), 1);
        assert!(create_map_set(&NewMap { name: "bad name".into(), ..new }).is_err());
    }
}

//! What the user is looking at when they send a message (AGT-012): the active view
//! and what each view declares (open map, selected tile or event, emulator state,
//! selected change, last build), sent as a compact labelled block before the text
//! so "this warp" can be resolved without naming the map and coordinates.
//!
//! The block is a snapshot of the window, not of the project: the agent still reads
//! and verifies through its tools before editing.
use serde::Deserialize;

/// Bounds keep the block compact whatever a view declares.
pub const MAX_ITEMS: usize = 24;
pub const MAX_KEY: usize = 40;
pub const MAX_VALUE: usize = 600;

/// Whether what the view shows still matches the project and the game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextStatus {
    #[default]
    Current,
    /// Shown, but being replaced or older than the project (for example a map loading).
    Stale,
    /// The view has nothing to report (no project, no game, nothing selected).
    Unavailable,
}

impl ContextStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Stale => "stale",
            Self::Unavailable => "unavailable",
        }
    }
}

/// One `key: value` line; values other than strings are written as compact JSON.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ContextItem {
    pub key: String,
    pub value: serde_json::Value,
}

/// The context the active view declares, as the window sends it with a message.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ViewContext {
    /// View id (`maps`, `emulator`, `history`, `project`, …).
    pub view: String,
    #[serde(default)]
    pub status: ContextStatus,
    /// Why the context is stale or unavailable.
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub items: Vec<ContextItem>,
}

fn clean_key(key: &str) -> String {
    let key: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .take(MAX_KEY)
        .collect();
    if key.is_empty() { "item".to_owned() } else { key }
}

/// One line, bounded: a value can never open a new line of the block.
fn clean_value(value: &serde_json::Value) -> String {
    let text = match value {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let flat = flat.trim();
    if flat.chars().count() <= MAX_VALUE {
        return flat.to_owned();
    }
    let cut: String = flat.chars().take(MAX_VALUE).collect();
    format!("{cut}…")
}

impl ViewContext {
    /// Formats the block sent before the user's text.
    pub fn to_prompt_block(&self) -> String {
        let mut out = String::from(
            "[Tauros View Context]\n\
             about: what the user sees in the Tauros window now; \"this\" or \"here\" refers to it. \
             A snapshot of the window: read and verify through your tools before editing.\n",
        );
        out.push_str(&format!("view: {}\n", clean_key(&self.view)));
        match (&self.status, self.reason.as_deref().map(str::trim).filter(|r| !r.is_empty())) {
            (status, Some(reason)) => out.push_str(&format!(
                "status: {} ({})\n",
                status.as_str(),
                clean_value(&serde_json::Value::String(reason.to_owned()))
            )),
            (status, None) => out.push_str(&format!("status: {}\n", status.as_str())),
        }
        for item in self.items.iter().take(MAX_ITEMS) {
            if item.value.is_null() {
                continue;
            }
            out.push_str(&format!("{}: {}\n", clean_key(&item.key), clean_value(&item.value)));
        }
        if self.items.len() > MAX_ITEMS {
            out.push_str(&format!("omitted_items: {}\n", self.items.len() - MAX_ITEMS));
        }
        out
    }
}

/// The text a provider receives: the workspace block (APP-003), the view block when
/// the user kept it, then the message. Every provider gets the same text.
pub fn compose_message(workspace: Option<&str>, view: Option<&ViewContext>, text: &str) -> String {
    let mut out = String::new();
    for block in [workspace.map(str::to_owned), view.map(ViewContext::to_prompt_block)].into_iter().flatten() {
        out.push_str(block.trim_end());
        out.push('\n');
    }
    out.push_str(text.trim());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn maps() -> ViewContext {
        serde_json::from_value(json!({
            "view": "maps",
            "items": [
                {"key": "open_map", "value": "MAP_ROUTE101"},
                {"key": "selected_event", "value": {"kind": "warp", "number": 1, "x": 5, "y": 7}},
                {"key": "nothing", "value": null},
            ],
        }))
        .unwrap()
    }

    #[test]
    fn block_lists_the_view_status_and_items() {
        let block = maps().to_prompt_block();
        assert!(block.starts_with("[Tauros View Context]\n"), "{block}");
        assert!(block.contains("\nview: maps\nstatus: current\nopen_map: MAP_ROUTE101\n"), "{block}");
        assert!(block.contains("selected_event: {\"kind\":\"warp\",\"number\":1,\"x\":5,\"y\":7}\n"), "{block}");
        assert!(!block.contains("nothing"), "null items are left out: {block}");
    }

    #[test]
    fn stale_and_unavailable_carry_their_reason() {
        let ctx: ViewContext = serde_json::from_value(json!({
            "view": "emulator", "status": "unavailable", "reason": "no game loaded",
        }))
        .unwrap();
        assert!(ctx.to_prompt_block().contains("status: unavailable (no game loaded)\n"));
        let ctx: ViewContext = serde_json::from_value(json!({"view": "maps", "status": "stale"})).unwrap();
        assert!(ctx.to_prompt_block().contains("status: stale\n"));
    }

    #[test]
    fn values_stay_on_one_bounded_line() {
        let ctx = ViewContext {
            view: "Maps\nview: forged".into(),
            status: ContextStatus::Current,
            reason: None,
            items: (0..MAX_ITEMS + 3)
                .map(|i| ContextItem { key: format!("k{i}\nx"), value: json!(format!("a\nb{}", "x".repeat(MAX_VALUE))) })
                .collect(),
        };
        let block = ctx.to_prompt_block();
        assert!(block.contains("view: maps_view__forged\n"), "{block}");
        // Header, about, view, status, the kept items and the omitted count.
        assert_eq!(block.lines().count(), 4 + MAX_ITEMS + 1, "{block}");
        assert!(block.contains("omitted_items: 3\n"));
        assert!(block.lines().all(|l| l.chars().count() <= MAX_KEY + 2 + MAX_VALUE + 1 || l.starts_with("about:")));
    }

    #[test]
    fn message_puts_blocks_before_the_text() {
        let text = compose_message(Some("[Tauros Workspace Context]\nlaunch_target: none\n"), Some(&maps()), "  change this warp ");
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines[0], "[Tauros Workspace Context]");
        assert_eq!(lines[2], "[Tauros View Context]");
        assert_eq!(*lines.last().unwrap(), "change this warp");
        assert_eq!(compose_message(None, None, "hi"), "hi");
    }
}

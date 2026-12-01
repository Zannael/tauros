//! AGT-012: the view context the window sends with a message reaches the turn of
//! every provider, before the user's text, against deterministic peers that echo
//! what they received.
#[path = "../../connector-gen3/tests/common/mod.rs"]
mod common;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use serde_json::json;
use tauros_agent_bridge::antigravity::AntigravityConfig;
use tauros_agent_bridge::claude_sidecar::ClaudeSidecarConfig;
use tauros_agent_bridge::codex::CodexConfig;
use tauros_agent_bridge::{AgentEvent, AuthMode, FinishReason};
use tauros_app::chat::{antigravity_backend, claude_backend, codex_backend, Chat};
use tauros_app::view_context::{compose_message, ViewContext};
use tauros_mcp::TaurosServer;

const WORKSPACE: &str = "[Tauros Workspace Context]\nselected_preview_map: MAP_ROUTE101 (5, 7)\n";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn project() -> common::TempDir {
    let dir = common::TempDir::new("view-context-game");
    for args in [&["init", "-q"][..], &["config", "user.name", "Tauros Test"], &["config", "user.email", "test@users.noreply.github.com"],
                 &["commit", "-q", "--allow-empty", "-m", "initial"]] {
        assert!(Command::new("git").current_dir(dir.path()).args(args).status().unwrap().success());
    }
    dir
}

/// A warp selected in the Maps view, as the window declares it.
fn selected_warp() -> ViewContext {
    serde_json::from_value(json!({
        "view": "maps",
        "items": [
            {"key": "open_map", "value": "MAP_ROUTE101 (20x20)"},
            {"key": "selected_tile", "value": "(5, 7) metatile 0x001 walkable elevation 3"},
            {"key": "selected_event", "value": "warp #1 at (5, 7): destination_map=MAP_LITTLEROOT_TOWN destination_warp=0"},
        ],
    }))
    .unwrap()
}

/// Sends `text` and returns the turn's text, status messages and tool names.
fn turn(chat: &Chat, text: &str) -> String {
    let (tx, rx) = mpsc::channel();
    chat.send(text, move |event| { let _ = tx.send(event); }).unwrap();
    let mut seen = String::new();
    loop {
        match rx.recv_timeout(Duration::from_secs(60)).expect("turn timed out") {
            AgentEvent::TextDelta { delta, .. } => seen.push_str(&delta),
            AgentEvent::Status { message, .. } => seen.push_str(&format!("[{message}]")),
            AgentEvent::ToolCallStarted { name, .. } => seen.push_str(&format!("[tool:{name}]")),
            AgentEvent::TurnCompleted { finish_reason, .. } => {
                assert_eq!(finish_reason, FinishReason::Completed, "{seen}");
                break;
            }
            _ => {}
        }
    }
    while chat.busy() {
        std::thread::sleep(Duration::from_millis(10));
    }
    seen
}

/// The peer saw both blocks, in order, ahead of the message.
fn assert_received(seen: &str, message: &str) {
    let workspace = seen.find("[Tauros Workspace Context]").unwrap_or_else(|| panic!("workspace block missing: {seen}"));
    let view = seen.find("[Tauros View Context]").unwrap_or_else(|| panic!("view block missing: {seen}"));
    assert!(workspace < view, "{seen}");
    for line in ["view: maps\n", "status: current\n", "open_map: MAP_ROUTE101 (20x20)\n",
                 "selected_event: warp #1 at (5, 7): destination_map=MAP_LITTLEROOT_TOWN destination_warp=0"] {
        assert!(seen.contains(line), "{line:?} missing: {seen}");
    }
    if !message.is_empty() {
        assert!(seen[view..].contains(message), "{seen}");
    }
}

#[test]
fn antigravity_turn_receives_the_view_context() {
    let home = common::TempDir::new("view-context-agy-home");
    let dir = project();
    let (home_path, dir_path) = (home.path().to_owned(), dir.path().to_owned());
    let chat = Chat::new(move || {
        let mut config = AntigravityConfig::new(&home_path);
        config.binary = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/agy_acp_server.py");
        antigravity_backend(config, None, dir_path.clone(), None)
    });
    let seen = turn(&chat, &compose_message(Some(WORKSPACE), Some(&selected_warp()), "context?"));
    assert_received(&seen, "context?");
    // Removing the chip sends the message without the view block.
    let seen = turn(&chat, &compose_message(Some(WORKSPACE), None, "context?"));
    assert!(seen.contains("[Tauros Workspace Context]") && !seen.contains("[Tauros View Context]"), "{seen}");
}

#[test]
fn codex_turn_receives_the_view_context() {
    let home = common::TempDir::new("view-context-codex-home");
    let dir = project();
    let (home_path, dir_path) = (home.path().to_owned(), dir.path().to_owned());
    let chat = Chat::new(move || {
        let mut config = CodexConfig::new(&home_path);
        config.binary = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codex_app_server.py");
        let server = TaurosServer::default().with_operation_gate(Arc::new(Mutex::new(())));
        codex_backend(config, Some(server), dir_path.clone(), AuthMode::HostSignIn, None)
    });
    let seen = turn(&chat, &compose_message(Some(WORKSPACE), Some(&selected_warp()), "context?"));
    assert_received(&seen, "context?");
}

#[test]
fn claude_turn_receives_the_view_context() {
    let sidecar = ClaudeSidecarConfig::from_repo_root(&repo_root());
    assert!(sidecar.entry_script.is_file(), "run `npm --prefix sidecar/claude-agent-sdk run build` first");
    let chat = Chat::new(move || {
        let extra = BTreeMap::from([("test_driver".to_owned(), json!("direct_mcp"))]);
        claude_backend(sidecar.clone(), Some(TaurosServer::default()), repo_root(), extra)
    });
    // The direct_mcp driver reads its directive from the last line and reports the rest.
    let status = json!({"tool": "tauros_status", "arguments": {}}).to_string();
    let seen = turn(&chat, &compose_message(Some(WORKSPACE), Some(&selected_warp()), &status));
    assert_received(&seen, "");
    assert!(seen.contains("tauros_status]"), "the directive on the last line still ran: {seen}");
}

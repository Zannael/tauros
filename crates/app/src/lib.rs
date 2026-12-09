//! Desktop launch path, chat, change-history and in-process MCP host helpers shared by the Tauri shell and tests.
pub mod chat;
pub mod emu_config;
pub mod emu_files;
pub mod emu_inspect;
pub mod history;
pub mod launch;
pub mod mcp_host;
pub mod native_edit;
pub mod playback;
pub mod codex_tools;
pub mod codex_login;
pub mod native_mcp;
pub mod antigravity_login;

pub mod voice;
pub mod claude_dictation;
pub mod mapgen;
pub mod map_view;
pub mod map_edit;
pub mod view_context;
pub mod story_edit;

pub mod shutdown;
pub mod projects;
mod project_sources;

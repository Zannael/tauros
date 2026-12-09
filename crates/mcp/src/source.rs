//! Read-only source access provided by the host. This layer has no filesystem
//! or shell access and receives no project path from the agent.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::domain::DomainToolError;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadRequest {
    /// UTF-8 source path relative to the open project.
    pub path: String,
    /// Zero-based UTF-8 byte offset (for example next_offset from the last page).
    pub offset: Option<usize>,
    /// Maximum bytes to return, from 4 to 16384. Defaults to 8192.
    pub length: Option<usize>,
}

#[derive(Serialize)]
pub struct SourcePage {
    pub path: String,
    pub offset: usize,
    pub line: usize,
    pub text: String,
    pub next_offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchRequest {
    /// Nonempty case-sensitive literal to find within a line.
    pub text: String,
    /// Optional project-relative source file or directory.
    pub path: Option<String>,
    /// Number of matching lines already consumed.
    pub offset: Option<usize>,
    /// Maximum matching lines to return, from 1 to 50. Defaults to 20.
    pub limit: Option<usize>,
}

#[derive(Serialize)]
pub struct SourceMatch {
    pub path: String,
    pub line: usize,
    /// UTF-8 byte offset at the beginning of the line.
    pub offset: usize,
    pub excerpt: String,
}

#[derive(Serialize)]
pub struct SearchPage {
    pub matches: Vec<SourceMatch>,
    pub next_offset: Option<usize>,
}

pub trait ProjectSources: Send + Sync {
    fn read(&self, req: ReadRequest) -> Result<SourcePage, DomainToolError>;
    fn search(&self, req: SearchRequest) -> Result<SearchPage, DomainToolError>;
}

//! Confined reads of game project source files for the shared MCP host.
use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use tauros_mcp::domain::DomainToolError;
use tauros_mcp::source::{
    ProjectSources, ReadRequest, SearchPage, SearchRequest, SourceMatch, SourcePage,
};

const MAX_FILE: usize = 2 * 1024 * 1024;
const MAX_PAGE: usize = 16 * 1024;

pub struct GameSources {
    root: PathBuf,
    directory: File,
}

impl GameSources {
    pub fn open(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let directory = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&root)?;
        Ok(Self { root, directory })
    }

    fn relative(&self, path: &str) -> Result<PathBuf, DomainToolError> {
        if Path::new(path).is_absolute() {
            return Err(error("source_path", "use a project-relative path"));
        }
        crate::native_edit::source_relative(&self.root, Path::new(path))
            .map_err(|message| error("source_path", message))
    }

    /// Resolve each component relative to an open directory, refusing symlinks
    /// even if a path changes between directory enumeration and opening a file.
    fn open_relative(&self, path: &Path) -> io::Result<File> {
        let mut dir = self.directory.try_clone()?;
        let mut parts = path.iter().peekable();
        while let Some(part) = parts.next() {
            let name = CString::new(part.as_bytes())?;
            let mut flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
            if parts.peek().is_some() {
                flags |= libc::O_DIRECTORY;
            }
            // name is NUL-terminated and dir remains open across the syscall.
            let fd = unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags) };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            // A successful openat returns a fresh descriptor owned by this File.
            dir = unsafe { File::from_raw_fd(fd) };
        }
        Ok(dir)
    }

    fn read_text(&self, relative: &Path) -> io::Result<String> {
        if !source_name(relative) {
            return Err(io::Error::other("expected a source file"));
        }
        let file = self.open_relative(relative)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(io::Error::other(
                "expected a regular source file without hardlinks",
            ));
        }
        if metadata.len() > MAX_FILE as u64 {
            return Err(io::Error::other("source file exceeds 2 MiB"));
        }
        let mut text = String::new();
        file.take(MAX_FILE as u64 + 1).read_to_string(&mut text)?;
        if text.len() > MAX_FILE {
            return Err(io::Error::other("source file exceeds 2 MiB"));
        }
        Ok(text)
    }

    fn filenames(&self, prefix: Option<&Path>) -> Result<Vec<String>, DomainToolError> {
        let mut git = Command::new("git");
        git.current_dir(&self.root).args([
            "-c",
            "core.fsmonitor=false",
            "--literal-pathspecs",
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ]);
        if let Some(prefix) = prefix {
            git.arg(prefix);
        }
        let listed = git
            .output()
            .map_err(|failure| error("source_read", failure.to_string()))?;
        if !listed.status.success() {
            return Err(error(
                "source_read",
                "could not list the open project's sources",
            ));
        }
        let mut paths: Vec<_> = listed
            .stdout
            .split(|byte| *byte == 0)
            .filter_map(|path| std::str::from_utf8(path).ok())
            .filter(|path| source_name(Path::new(path)))
            .map(str::to_owned)
            .collect();
        paths.sort_unstable();
        paths.dedup();
        Ok(paths)
    }
}

fn source_name(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some(
            "c" | "h"
                | "s"
                | "S"
                | "inc"
                | "asm"
                | "pory"
                | "party"
                | "json"
                | "ld"
                | "mk"
                | "txt"
                | "md"
                | "py"
                | "lua"
                | "rs"
                | "toml"
                | "yml"
                | "yaml"
                | "cfg"
                | "ini"
                | "sh"
                | "hpp"
                | "cpp"
        )
    ) || matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("Makefile" | "makefile" | "GNUmakefile")
    )
}

fn error(kind: &str, message: impl Into<String>) -> DomainToolError {
    DomainToolError {
        ok: false,
        kind: kind.into(),
        message: message.into(),
        violations: Vec::new(),
        diagnostics: Vec::new(),
    }
}

impl ProjectSources for GameSources {
    fn read(&self, req: ReadRequest) -> Result<SourcePage, DomainToolError> {
        let path = self.relative(&req.path)?;
        let length = req.length.unwrap_or(8192);
        if !(4..=MAX_PAGE).contains(&length) {
            return Err(error(
                "invalid_request",
                "length must be between 4 and 16384",
            ));
        }
        let text = self
            .read_text(&path)
            .map_err(|failure| error("source_read", failure.to_string()))?;
        let start = req.offset.unwrap_or_default();
        if !text.is_char_boundary(start) {
            return Err(error(
                "invalid_request",
                "offset must be a UTF-8 character boundary in the file",
            ));
        }
        let end = text.floor_char_boundary((start + length).min(text.len()));
        Ok(SourcePage {
            path: path.to_string_lossy().into_owned(),
            offset: start,
            line: text[..start].bytes().filter(|byte| *byte == b'\n').count() + 1,
            text: text[start..end].to_owned(),
            next_offset: (end < text.len()).then_some(end),
        })
    }

    fn search(&self, req: SearchRequest) -> Result<SearchPage, DomainToolError> {
        let limit = req.limit.unwrap_or(20);
        if !(1..=50).contains(&limit)
            || req.text.is_empty()
            || req.text.len() > 256
            || req.text.contains(['\n', '\r'])
        {
            return Err(error(
                "invalid_request",
                "use a single-line literal of 1–256 bytes and a limit of 1–50",
            ));
        }
        let prefix = req
            .path
            .as_deref()
            .map(|path| self.relative(path))
            .transpose()?;
        let (filenames, explicit_file) = match &prefix {
            Some(path) => {
                let meta = self
                    .open_relative(path)
                    .and_then(|entry| entry.metadata())
                    .map_err(|failure| error("source_path", failure.to_string()))?;
                if meta.is_dir() {
                    (self.filenames(Some(path))?, false)
                } else {
                    (vec![path.to_string_lossy().into_owned()], true)
                }
            }
            None => (self.filenames(None)?, false),
        };
        let mut skip = req.offset.unwrap_or_default();
        let mut matches = Vec::new();
        for filename in filenames {
            let Ok(path) = self.relative(&filename) else {
                continue;
            };
            let text = match self.read_text(&path) {
                Ok(text) => text,
                Err(failure) if explicit_file => {
                    return Err(error("source_read", failure.to_string()))
                }
                Err(_) => continue,
            };
            let mut offset = 0;
            for (index, line) in text.split_inclusive('\n').enumerate() {
                if let Some(at) = line.find(&req.text) {
                    if skip != 0 {
                        skip -= 1;
                    } else {
                        if matches.len() == limit {
                            return Ok(SearchPage {
                                matches,
                                next_offset: Some(req.offset.unwrap_or_default() + limit),
                            });
                        }
                        let start = line.floor_char_boundary(at.saturating_sub(96));
                        let end = line.floor_char_boundary(
                            (start + 384).min(line.trim_end_matches(['\r', '\n']).len()),
                        );
                        matches.push(SourceMatch {
                            path: filename.clone(),
                            line: index + 1,
                            offset,
                            excerpt: line[start..end].to_owned(),
                        });
                    }
                }
                offset += line.len();
            }
        }
        Ok(SearchPage {
            matches,
            next_offset: None,
        })
    }
}

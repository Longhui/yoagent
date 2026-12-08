//! Per-working-directory conversation memory for the CLI example.
//!
//! The CLI saves the agent's full message history after every turn and
//! restores it at startup, so restarting in the same directory continues the
//! conversation. The library itself does no file I/O — this is app policy,
//! kept in the example (see `docs/design-philosophy.md`).
//!
//! Files live in `~/.yoagent/sessions/` (override the root with
//! `YOAGENT_SESSIONS_DIR`), one per canonical working directory. A file is a
//! small envelope around the same JSON array `Agent::save_messages` produces:
//!
//! ```json
//! { "version": 1, "cwd": "E:\\work\\yoagent", "model": "qwen3-8b", "messages": [ ... ] }
//! ```

use std::io;
use std::path::{Path, PathBuf};

use yoagent::AgentMessage;

const VERSION: u64 = 1;
const MAX_SLUG: usize = 40;

/// The session file belonging to one working directory.
pub struct SessionFile {
    path: PathBuf,
    cwd: PathBuf,
}

impl SessionFile {
    /// The session file for the current working directory, or `None` when
    /// memory is disabled.
    pub fn from_env(enabled: bool) -> Option<Self> {
        if !enabled {
            return None;
        }
        let cwd = std::env::current_dir().ok()?;
        let cwd = std::fs::canonicalize(&cwd).unwrap_or(cwd);
        let path = sessions_root().join(session_file_name(&cwd));
        Some(Self { path, cwd })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The messages saved for this directory, if any.
    ///
    /// A missing file is not an error. A corrupt or unrecognised one is
    /// reported and treated as empty: the user's file is left alone, and the
    /// next save replaces it.
    pub fn load(&self) -> Option<Vec<AgentMessage>> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => {
                eprintln!("memory: cannot read {}: {e}", self.path.display());
                return None;
            }
        };
        let value: serde_json::Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(e) => {
                eprintln!("memory: ignoring corrupt {}: {e}", self.path.display());
                return None;
            }
        };
        if value.get("version").and_then(serde_json::Value::as_u64) != Some(VERSION) {
            eprintln!(
                "memory: ignoring {}: unsupported version",
                self.path.display()
            );
            return None;
        }
        // The file name already hashes the directory; this guards against a
        // moved/renamed file or a (theoretical) hash collision loading another
        // project's history.
        let cwd = self.cwd.to_string_lossy();
        let saved_cwd = value
            .get("cwd")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let same = if cfg!(windows) {
            saved_cwd.eq_ignore_ascii_case(&cwd)
        } else {
            saved_cwd == cwd
        };
        if !same {
            eprintln!(
                "memory: ignoring {}: saved for another directory",
                self.path.display()
            );
            return None;
        }
        let Some(messages) = value.get("messages") else {
            eprintln!("memory: ignoring {}: no messages", self.path.display());
            return None;
        };
        match serde_json::from_value(messages.clone()) {
            Ok(messages) => Some(messages),
            Err(e) => {
                eprintln!("memory: ignoring {}: {e}", self.path.display());
                None
            }
        }
    }

    /// Write the history atomically (temp file + rename), so a crash mid-write
    /// cannot leave a truncated session behind.
    pub fn save(&self, messages: &[AgentMessage], model: &str) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let value = serde_json::json!({
            "version": VERSION,
            "cwd": self.cwd.to_string_lossy(),
            "model": model,
            "messages": messages,
        });
        let json = serde_json::to_vec(&value).map_err(io::Error::other)?;
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.path)
    }

    /// Remove this directory's saved history. A missing file is fine.
    pub fn clear(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn sessions_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("YOAGENT_SESSIONS_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".yoagent")
        .join("sessions")
}

fn session_file_name(cwd: &Path) -> String {
    let key = cwd.to_string_lossy();
    // Windows paths are case-insensitive: `E:\work` and `E:\Work` are one
    // directory and must share a session.
    #[cfg(windows)]
    let key = key.to_lowercase();
    format!("{}-{:016x}.json", slug(cwd), fnv1a64(key.as_bytes()))
}

/// A readable prefix for the file name: the tail of the path with everything
/// outside `[a-z0-9]` folded to `-`.
fn slug(path: &Path) -> String {
    let mut out = String::new();
    for ch in path.to_string_lossy().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-');
    let tail = &out[out.len().saturating_sub(MAX_SLUG)..];
    let tail = tail.trim_start_matches('-');
    if tail.is_empty() {
        "cwd".to_string()
    } else {
        tail.to_string()
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

//! Built-in tools. The filesystem and shell tools need a native host (the
//! `native` feature); `SharedStateTool` works everywhere.

#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub mod bash;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub mod edit;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub mod file;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub mod list;
pub mod sandbox;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub mod search;
pub mod shared_state_tool;

#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub use bash::BashTool;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub use edit::EditFileTool;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub use file::{
    ReadFileTool, ReadLog, WriteFileTool, DEFAULT_MAX_IMAGE_BYTES, DEFAULT_READ_MAX_LINES,
};
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub use list::ListFilesTool;
pub use sandbox::PathSandbox;
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub use search::SearchTool;
pub use shared_state_tool::SharedStateTool;

#[cfg(feature = "native")]
use crate::types::AgentTool;

/// Resolve one of the Unix-style helper programs (`bash`, `find`, `grep`).
///
/// On Windows `CreateProcessW` searches `System32` before `PATH`, so a bare
/// `bash` resolves to the WSL launcher and a bare `find` to the DOS utility —
/// neither understands the GNU command lines these tools build. Prefer Git
/// for Windows, which ships the real userland, then fall back to the bare
/// name. `YOAGENT_UNIX_BIN` can point at another directory holding them.
#[cfg(all(feature = "native", windows))]
pub(crate) fn unix_bin(name: &str) -> std::path::PathBuf {
    let file = format!("{name}.exe");
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("YOAGENT_UNIX_BIN") {
        roots.push(std::path::PathBuf::from(dir));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        roots.push(std::path::PathBuf::from(pf).join("Git"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(std::path::PathBuf::from(local).join("Programs/Git"));
    }
    if let Some(cmder) = std::env::var_os("CMDER_ROOT") {
        roots.push(std::path::PathBuf::from(cmder).join("vendor/git-for-windows"));
    }
    for root in roots {
        // bash lives in Git\bin; the GNU userland in usr\bin.
        for sub in ["usr/bin", "bin"] {
            let candidate = root.join(sub).join(&file);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    name.into()
}

#[cfg(all(feature = "native", not(windows)))]
pub(crate) fn unix_bin(name: &str) -> std::path::PathBuf {
    name.into()
}

/// Get the standard set of coding agent tools (native hosts only).
///
/// `read_file` and `write_file` share a fresh [`ReadLog`], so `write_file`
/// refuses to overwrite a file that `read_file` returned only part of. Call
/// this once per agent: each call has its own log.
#[cfg(feature = "native")]
#[cfg_attr(docsrs, doc(cfg(feature = "native")))]
pub fn default_tools() -> Vec<Box<dyn AgentTool>> {
    let read_log = ReadLog::new();
    vec![
        Box::new(BashTool::default()),
        Box::new(ReadFileTool::default().with_read_log(read_log.clone())),
        Box::new(WriteFileTool::new().with_read_log(read_log)),
        Box::new(EditFileTool::new()),
        Box::new(ListFilesTool::default()),
        Box::new(SearchTool::default()),
    ]
}

//! Where a name read from a document may lead. A plan, a manifest or a cache index can come from someone else, so a file name in it stays under
//! the folder it is read from (`below`). While the MCP server runs a command, every such path also stays inside its root (`allowed`).

use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};

thread_local! {
    static ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Keeps this thread inside a folder until it is dropped.
pub(crate) struct Fence(Option<PathBuf>);

/// Paths taken from documents stay inside `root` (a canonical path) until the answer is dropped.
pub(crate) fn enter(root: &Path) -> Fence {
    Fence(ROOT.with(|r| r.replace(Some(root.to_path_buf()))))
}

impl Drop for Fence {
    fn drop(&mut self) {
        ROOT.with(|r| *r.borrow_mut() = self.0.take());
    }
}

/// Whether `path` may be opened here: always without a fence, else only when it is really inside the folder (links followed).
pub(crate) fn allowed(path: &Path) -> bool {
    ROOT.with(|r| match &*r.borrow() {
        None => true,
        Some(root) => path.canonicalize().is_ok_and(|p| p.starts_with(root)),
    })
}

/// Import expands directories and plans new files. Apply MCP's reserved-path
/// checks to every child and require absolute arguments after MCP resolution.
pub(crate) fn import_allowed(path: &Path) -> bool {
    ROOT.with(|r| match &*r.borrow() {
        None => true,
        Some(root) => {
            path.is_absolute()
                && path
                    .to_str()
                    .is_some_and(|s| crate::cmd::mcp::user_path(root, s).is_ok())
        }
    })
}

/// Whether `name` stays under the folder it is joined to: relative, with no `..` and no drive.
pub(crate) fn is_below(name: &str) -> bool {
    let mut parts = Path::new(name).components().peekable();
    parts.peek().is_some() && parts.all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// `name` under `base`; `None` when it would leave that folder or the fence.
pub(crate) fn below(base: &Path, name: &str) -> Option<PathBuf> {
    let p = is_below(name).then(|| base.join(name))?;
    (!p.exists() || allowed(&p)).then_some(p)
}

#[cfg(test)]
#[path = "fence_tests.rs"]
mod tests;

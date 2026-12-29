//! The answers of `mcp --apps`, `--connect` and `--disconnect` on the command line; the work is in `apps`.

use mzlab_core::error::{Error, Result};

use super::{apps, usage};
use crate::Outcome;

#[derive(Default)]
pub(super) struct Own {
    pub list: bool,
    pub connect: Option<String>,
    pub disconnect: Option<String>,
    pub dry: bool,
}

impl Own {
    pub fn asked(&self) -> bool {
        self.list || self.connect.is_some() || self.disconnect.is_some() || self.dry
    }

    pub fn answer(self, root: Option<String>, share: &str, peaks: bool, json: bool) -> Outcome {
        let n = [self.list, self.connect.is_some(), self.disconnect.is_some()];
        if n.iter().filter(|x| **x).count() != 1 {
            return usage("use one of --apps, --connect APP and --disconnect APP".into());
        }
        if self.connect.is_some() && root.is_none() {
            let why =
                "--connect needs --root FOLDER: the only folder the assistant may read and write";
            return usage(why.into());
        }
        match self.text(root, share, peaks, json) {
            Ok(t) => Outcome::ok(format!("{t}\n").into_bytes()),
            Err(e) => Outcome::fail_error(&e),
        }
    }

    fn text(self, root: Option<String>, share: &str, peaks: bool, json: bool) -> Result<String> {
        let home = apps::home()?;
        let (done, action) = match (self.connect, self.disconnect, root) {
            (Some(id), _, Some(root)) => {
                let folder = std::path::absolute(&root).map_err(|e| {
                    Error::new("err.cli.out")
                        .with("path", &root)
                        .with("detail", e)
                })?;
                let ask = apps::Ask {
                    root: folder.to_string_lossy().into_owned(),
                    share: share.into(),
                    peaks,
                };
                let d = apps::connect(&home, &id, &ask, &folder, self.dry)?;
                (d, "connect")
            }
            (_, Some(id), _) => (apps::disconnect(&home, &id, self.dry)?, "disconnect"),
            (_, _, root) => {
                let all = apps::list(&home, root.as_deref());
                return Ok(if json {
                    apps::list_json(&all)
                } else {
                    lines(&all)
                });
            }
        };
        if json {
            return Ok(apps::done_json(&done, action, self.dry));
        }
        let file = done.file.display();
        Ok(match (done.changed, self.dry) {
            (false, _) => format!("{file}: nothing to change"),
            (_, true) => format!("would write {file}\n{}", done.text)
                .trim_end()
                .into(),
            _ if done.app == "claude" => {
                format!("{file}: open it, and Claude Desktop asks to install mzLab")
            }
            _ => format!("{file}: done, restart the app"),
        })
    }
}

fn lines(all: &[apps::App]) -> String {
    let line = |a: &apps::App| {
        let state = match (a.found, a.connected) {
            _ if !a.problem.is_empty() => a.problem.as_str(),
            (false, _) => "not found",
            (_, None) => "found; see its Settings, Extensions",
            (_, Some(true)) => "connected",
            (_, Some(false)) => "not connected",
        };
        format!("{:<9} {}: {state}", a.id, a.name)
    };
    all.iter().map(line).collect::<Vec<_>>().join("\n")
}

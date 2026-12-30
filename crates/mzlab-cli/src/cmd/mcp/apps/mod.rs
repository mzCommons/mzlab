//! `mcp --apps`, `--connect APP`, `--disconnect APP`: registers this program as the `mzlab` server in the AI apps of this computer. Two apps read a
//! file of their own (`json.rs` LM Studio, `toml.rs` ChatGPT and Codex): only the `mzlab` entry changes, a copy is kept first, and a file that cannot be
//! read is left alone. Claude Desktop gets an extension file (`.mcpb`) that starts the installed program and asks the person itself: its settings file
//! is not edited, because on Windows the Store version reads another place. The desktop app calls the same functions.

mod bundle;
mod json;
mod toml;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};

use super::config::{arguments, program};
use super::log::LOG_FILE;
use crate::extract::jstr;

/// An AI app: `dir` (under the home folder) is there when it was used on this computer at least once.
struct Known {
    id: &'static str,
    name: &'static str,
    file: &'static str,
}

const FILES: [Known; 2] = [
    Known {
        id: "codex",
        name: "ChatGPT and Codex",
        file: ".codex/config.toml",
    },
    Known {
        id: "lmstudio",
        name: "LM Studio",
        file: ".lmstudio/mcp.json",
    },
];

/// The ids `--connect` and `--disconnect` take, in the order of the list.
pub const IDS: &str = "claude, codex, lmstudio";

/// What the server is started with.
pub struct Ask {
    pub root: String,
    pub share: String,
    pub peaks: bool,
}

/// One row of `--apps`.
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    /// The settings of the app are on this computer (Claude Desktop: its folder is).
    pub found: bool,
    /// `None`: only the app itself knows (Claude Desktop).
    pub connected: Option<bool>,
    /// The arguments mzLab is registered with, as they stand in the file.
    pub args: Vec<String>,
    /// Seconds since 1970 of the last call an AI app made in the work folder.
    pub used: Option<u64>,
    /// Why the file cannot be used, for a person.
    pub problem: String,
}

/// What a connect or a disconnect did, or would do with `dry`.
pub struct Done {
    pub app: &'static str,
    /// The file changed or written.
    pub file: PathBuf,
    /// The copy of the file as it was.
    pub copy: Option<PathBuf>,
    /// The new text of a settings file; empty for an extension file.
    pub text: String,
    pub changed: bool,
}

pub fn home() -> Result<PathBuf> {
    let var = |k| std::env::var_os(k).filter(|v| !v.is_empty());
    let own = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    var(own)
        .map(PathBuf::from)
        .ok_or_else(|| Error::new("err.mcp.apps.home"))
}

/// Where Claude Desktop keeps its data, to tell whether it is on this computer.
fn claude_dirs(home: &Path) -> Vec<PathBuf> {
    [
        "Library/Application Support/Claude",
        "AppData/Roaming/Claude",
        "AppData/Local/Claude-Data",
        "AppData/Local/Packages/Claude_pzs8sxrjxfjjc",
        ".config/Claude",
    ]
    .iter()
    .map(|d| home.join(d))
    .collect()
}

fn used(root: &str) -> Option<u64> {
    let t = std::fs::metadata(Path::new(root).join(LOG_FILE)).ok()?;
    let t = t.modified().ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
}

fn root_of(args: &[String]) -> Option<&String> {
    args.iter()
        .position(|a| a == "--root")
        .and_then(|i| args.get(i + 1))
}

fn read(file: &Path) -> Result<String> {
    match std::fs::read(file) {
        Ok(b) => String::from_utf8(b).map_err(|_| bad(file, "it is not UTF-8 text")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(bad(file, e)),
    }
}

fn bad(file: &Path, why: impl std::fmt::Display) -> Error {
    Error::new("err.mcp.apps.file")
        .with("file", file.display())
        .with("why", why)
}

/// The arguments of the `mzlab` entry of a settings file, `None` when it has none.
fn entry(k: &Known, file: &Path, text: &str) -> Result<Option<Vec<String>>> {
    let r = if k.id == "codex" {
        toml::args(text)
    } else {
        json::args(text)
    };
    r.map_err(|why| bad(file, why))
}

/// Every AI app this version knows. `claude_root`: the folder Claude Desktop was given, when the caller remembers it.
pub fn list(home: &Path, claude_root: Option<&str>) -> Vec<App> {
    let mut all = vec![App {
        id: "claude",
        name: "Claude Desktop",
        found: claude_dirs(home).iter().any(|d| d.is_dir()),
        connected: None,
        args: Vec::new(),
        used: claude_root.and_then(used),
        problem: String::new(),
    }];
    for k in &FILES {
        let file = home.join(k.file);
        let (args, problem) = match read(&file).and_then(|t| entry(k, &file, &t)) {
            Ok(a) => (a, String::new()),
            Err(e) => {
                let why = e.params.iter().find(|(k, _)| *k == "why");
                (None, why.map_or(e.to_string(), |(_, w)| w.to_string()))
            }
        };
        all.push(App {
            id: k.id,
            name: k.name,
            found: file.parent().is_some_and(Path::is_dir),
            connected: Some(args.is_some()),
            used: args.as_deref().and_then(root_of).and_then(|r| used(r)),
            args: args.unwrap_or_default(),
            problem,
        });
    }
    all
}

fn known(id: &str) -> Result<&'static Known> {
    FILES.iter().find(|k| k.id == id).ok_or_else(|| {
        Error::new("err.mcp.apps.unknown")
            .with("app", id)
            .with("apps", IDS)
    })
}

/// Replaces the file in one step, after a copy of what it was (`FILE.before-mzlab`, kept from the first change on).
fn put(k: &Known, file: PathBuf, old: &str, new: String, dry: bool) -> Result<Done> {
    let changed = old != new;
    let mut copy = None;
    if changed && !dry {
        let near = |ext: &str| {
            let mut n = file.clone().into_os_string();
            n.push(ext);
            PathBuf::from(n)
        };
        // a settings file kept elsewhere through a link stays a link
        let target = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        if !old.is_empty() {
            let c = near(".before-mzlab");
            if !c.exists() {
                std::fs::copy(&target, &c).map_err(|e| bad(&c, e))?;
            }
            copy = Some(c);
        }
        let tmp = near(".mzlab-new");
        std::fs::File::create(&tmp)
            .and_then(|mut f| {
                std::io::Write::write_all(&mut f, new.as_bytes())?;
                f.sync_all()
            })
            .and_then(|()| match std::fs::metadata(&target) {
                Ok(m) => std::fs::set_permissions(&tmp, m.permissions()),
                Err(_) => Ok(()),
            })
            .and_then(|()| std::fs::rename(&tmp, &target))
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                bad(&file, e)
            })?;
    }
    Ok(Done {
        app: k.id,
        file,
        copy,
        text: new,
        changed,
    })
}

/// Registers mzLab in the app `id`. For `claude` it writes the extension file into `folder`; opening it is up to the caller.
pub fn connect(home: &Path, id: &str, ask: &Ask, folder: &Path, dry: bool) -> Result<Done> {
    let (exe, via) = program();
    let exe = exe.to_string_lossy();
    let args = arguments(via, &ask.root, &ask.share, ask.peaks);
    if id == "claude" {
        let file = folder.join("mzLab.mcpb");
        if !dry {
            let zip = bundle::build(&exe, &args).map_err(|e| bad(&file, e))?;
            std::fs::create_dir_all(folder)
                .and_then(|()| crate::emit::write_whole(&file, &zip))
                .map_err(|e| bad(&file, e))?;
        }
        return Ok(Done {
            app: "claude",
            file,
            copy: None,
            text: String::new(),
            changed: true,
        });
    }
    let k = known(id)?;
    let file = home.join(k.file);
    // an app that never ran here has no folder: a file made for it would look like a connection that nobody reads
    if !file.parent().is_some_and(Path::is_dir) {
        return Err(Error::new("err.mcp.apps.missing").with("app", k.name));
    }
    let old = read(&file)?;
    entry(k, &file, &old)?;
    let new = if k.id == "codex" {
        toml::with(&old, &exe, &args)
    } else {
        json::with(&old, &exe, &args)
    };
    put(
        k,
        file.clone(),
        &old,
        new.map_err(|why| bad(&file, why))?,
        dry,
    )
}

/// Takes only mzLab out of the settings of the app `id`.
pub fn disconnect(home: &Path, id: &str, dry: bool) -> Result<Done> {
    if id == "claude" {
        return Err(Error::new("err.mcp.apps.claude_off"));
    }
    let k = known(id)?;
    let file = home.join(k.file);
    let old = read(&file)?;
    let new = match entry(k, &file, &old)? {
        None => old.clone(),
        Some(_) if k.id == "codex" => toml::without(&old),
        Some(_) => json::without(&old).map_err(|why| bad(&file, why))?,
    };
    put(k, file, &old, new, dry)
}

fn list_of(a: &[String]) -> String {
    a.iter().map(|x| jstr(x)).collect::<Vec<_>>().join(",")
}

/// `mcp-apps/1`.
pub fn list_json(apps: &[App]) -> String {
    let rows: Vec<String> = apps
        .iter()
        .map(|a| {
            format!(
                "{{\"id\":{},\"name\":{},\"found\":{},\"connected\":{},\"args\":[{}],\"last_used\":{},\"problem\":{}}}",
                jstr(a.id),
                jstr(a.name),
                a.found,
                a.connected.map_or("null".into(), |c| c.to_string()),
                list_of(&a.args),
                a.used.map_or("null".into(), |t| t.to_string()),
                jstr(&a.problem)
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"mcp-apps/1\",\"apps\":[{}]}}",
        rows.join(",")
    )
}

/// `mcp-connect/1`.
pub fn done_json(d: &Done, action: &str, dry: bool) -> String {
    let copy = d
        .copy
        .as_ref()
        .map_or("null".into(), |c| jstr(&c.to_string_lossy()));
    format!(
        "{{\"schema\":\"mcp-connect/1\",\"action\":{},\"app\":{},\"file\":{},\"copy\":{copy},\"changed\":{},\"dry_run\":{dry}}}",
        jstr(action),
        jstr(d.app),
        jstr(&d.file.to_string_lossy()),
        d.changed
    )
}

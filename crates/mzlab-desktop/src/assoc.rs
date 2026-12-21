//! «Open these files with mzLab»: the four kinds of file the app offers to open by default (mzML, Thermo raw, SCIEX wiff and its companion), the answer the page
//! gets, and the Linux way to do it (user files only: `mimeapps.list`, a MIME definition, a `.desktop` for an AppImage). macOS and Windows are in `assoc_os.rs`.
//! Nothing here runs before the user says Yes, and nothing is forced: a system that asks the user to confirm (Windows) is only opened on the right page.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// A kind of file offered to the system as «open with mzLab».
pub struct Kind {
    /// last extension, lower case, without the dot (what macOS and the bundle see)
    pub ext: &'static str,
    /// what the page and the Linux definition call it
    pub label: &'static str,
    pub mime: &'static str,
    /// the pattern of the Linux MIME definition (the companion keeps its two extensions)
    pub glob: &'static str,
    /// the bytes that tell the kind from another one with the same name (`.raw` is also a photo format): octal escapes of the MIME definition
    pub magic: Option<&'static str>,
}

/// The kinds mzLab reads and offers. Same MIME types as `fileAssociations` of `tauri.conf.json` (`tests/assoc.rs` compares them).
/// `.raw` is shared with other programs: Waters and Agilent data are folders and cannot be associated, so only the Thermo file is claimed.
pub const KINDS: [Kind; 4] = [
    Kind {
        ext: "mzml",
        label: ".mzML",
        mime: "application/x-mzml",
        glob: "*.mzML",
        magic: None,
    },
    Kind {
        ext: "raw",
        label: ".raw (Thermo)",
        mime: "application/x-thermo-raw",
        glob: "*.raw",
        // 01 A1, then "Finnigan" in UTF-16: the header of a Thermo file
        magic: Some("\\001\\241F\\000i\\000n\\000n\\000i\\000g\\000a\\000n\\000"),
    },
    Kind {
        ext: "wiff",
        label: ".wiff",
        mime: "application/x-sciex-wiff",
        glob: "*.wiff",
        magic: None,
    },
    Kind {
        ext: "scan",
        label: ".wiff.scan",
        mime: "application/x-sciex-wiff-scan",
        glob: "*.wiff.scan",
        magic: None,
    },
];

/// What the page learns after Yes. `outcome`: `done` (set), `partial` (some kinds set, `skipped` says which and the page shows the steps for those),
/// `settings` (the system's own page was opened: the user confirms there), `steps` (nothing could be done here: the page shows the steps).
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Applied {
    pub outcome: &'static str,
    pub done: Vec<String>,
    pub skipped: Vec<String>,
    pub reason: Option<String>,
}

impl Applied {
    pub fn steps(reason: impl Into<String>) -> Applied {
        Applied {
            outcome: "steps",
            reason: Some(reason.into()),
            ..Default::default()
        }
    }
}

/// Is mzLab already the program that opens these files? `unknown`: the system gives no answer (Windows) or every kind is claimed by another program.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    Default,
    Other,
    Unknown,
}

// ---------------------------------------------------------------- Linux: files of the user only

/// The folders of the freedesktop specifications, taken from the environment (or given by a test).
pub struct Dirs {
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub data_dirs: Vec<PathBuf>,
}

impl Dirs {
    pub fn from_env() -> Option<Dirs> {
        let env = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let home = env("HOME");
        let config_home =
            env("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config")))?;
        let data_home =
            env("XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share")))?;
        let data_dirs = match std::env::var("XDG_DATA_DIRS") {
            Ok(v) if !v.is_empty() => v.split(':').map(PathBuf::from).collect(),
            _ => vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ],
        };
        Some(Dirs {
            config_home,
            data_home,
            data_dirs,
        })
    }

    fn mimeapps(&self) -> PathBuf {
        self.config_home.join("mimeapps.list")
    }
}

/// The `.desktop` file of the installed app (package), by its usual names, in the folders of the user and of the system.
pub fn find_desktop(d: &Dirs) -> Option<String> {
    let folders = std::iter::once(d.data_home.join("applications"))
        .chain(d.data_dirs.iter().map(|p| p.join("applications")));
    for f in folders {
        for n in ["mzlab.desktop", "mzLab.desktop"] {
            if f.join(n).is_file() {
                return Some(n.to_string());
            }
        }
    }
    None
}

/// `Exec` values quote the program; characters that the quoting rules make awkward are refused (the page then shows the steps).
fn exec_safe(p: &Path) -> Option<String> {
    let s = p.to_str()?;
    (!s.chars()
        .any(|c| matches!(c, '"' | '\\' | '`' | '$' | '%' | '\n')))
    .then(|| s.to_string())
}

/// The text of the `.desktop` file written for an AppImage (no package installs one).
pub fn desktop_text(exec: &str) -> String {
    let mimes: String = KINDS.iter().map(|k| format!("{};", k.mime)).collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=mzLab\nComment=Analysis of mass spectrometry data\nExec=\"{exec}\" %F\nTerminal=false\nCategories=Education;Science;\nMimeType={mimes}\n"
    )
}

/// The MIME definition of the four kinds (`~/.local/share/mime/packages/mzlab.xml`); a kind that shares its name with another format has a `magic` rule,
/// so the system tells them apart by content instead of by name.
pub fn mime_xml() -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n");
    for k in &KINDS {
        x.push_str(&format!(
            "  <mime-type type=\"{}\">\n    <comment>mzLab data ({})</comment>\n",
            k.mime, k.label
        ));
        x.push_str(&format!("    <glob pattern=\"{}\"/>\n", k.glob));
        if let Some(m) = k.magic {
            x.push_str(&format!("    <magic priority=\"60\"><match type=\"string\" offset=\"0\" value=\"{m}\"/></magic>\n"));
        }
        x.push_str("  </mime-type>\n");
    }
    x.push_str("</mime-info>\n");
    x
}

fn section_of(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

/// `mimeapps.list` with `desktop` as the default program of each MIME type. Everything else in the file is kept as it is.
pub fn set_defaults(text: &str, desktop: &str, mimes: &[&str]) -> String {
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut found) = (false, false);
    let mut pending: Vec<&str> = mimes.to_vec();
    let flush = |out: &mut Vec<String>, pending: &mut Vec<&str>| {
        for m in pending.drain(..) {
            out.push(format!("{m}={desktop};"));
        }
    };
    for line in text.lines() {
        if let Some(s) = section_of(line) {
            if inside {
                flush(&mut out, &mut pending);
            }
            inside = s == "Default Applications";
            found |= inside;
            out.push(line.to_string());
            continue;
        }
        let key = line.split('=').next().unwrap_or("").trim();
        if inside && mimes.contains(&key) && line.contains('=') {
            pending.retain(|m| *m != key);
            out.push(format!("{key}={desktop};"));
        } else {
            out.push(line.to_string());
        }
    }
    if inside {
        flush(&mut out, &mut pending);
    } else if !found {
        if out.last().is_some_and(|l| !l.is_empty()) {
            out.push(String::new());
        }
        out.push("[Default Applications]".to_string());
        flush(&mut out, &mut pending);
    }
    out.join("\n") + "\n"
}

/// The first program of `mime` in the `[Default Applications]` section.
pub fn default_of(text: &str, mime: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        if let Some(s) = section_of(line) {
            inside = s == "Default Applications";
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        if k.trim() == mime {
            return v
                .split(';')
                .map(str::trim)
                .find(|x| !x.is_empty())
                .map(str::to_string);
        }
    }
    None
}

fn write_if_changed(p: &Path, text: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(p).is_ok_and(|t| t == text) {
        return Ok(());
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("part");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, p)
}

/// Runs a tool of the desktop that refreshes its caches; absent or failing is not an error (the cache is rebuilt at the next login).
fn refresh(tool: &str, arg: &Path) {
    let _ = std::process::Command::new(tool).arg(arg).output();
}

/// The program of the user's choice for the four kinds: the installed `.desktop`, or one written for the AppImage that is running.
pub fn apply_linux(d: &Dirs, appimage: Option<&Path>) -> Applied {
    let desktop = match find_desktop(d) {
        Some(n) => n,
        None => {
            let Some(exec) = appimage.and_then(exec_safe) else {
                return Applied::steps("no mzlab.desktop file");
            };
            let name = "mzlab.desktop".to_string();
            let apps = d.data_home.join("applications");
            if write_if_changed(&apps.join(&name), &desktop_text(&exec)).is_err() {
                return Applied::steps("the .desktop file could not be written");
            }
            refresh("update-desktop-database", &apps);
            name
        }
    };
    let mime_dir = d.data_home.join("mime");
    if write_if_changed(&mime_dir.join("packages/mzlab.xml"), &mime_xml()).is_err() {
        return Applied::steps("the MIME definition could not be written");
    }
    refresh("update-mime-database", &mime_dir);
    let list = d.mimeapps();
    let old = std::fs::read_to_string(&list).unwrap_or_default();
    let mimes: Vec<&str> = KINDS.iter().map(|k| k.mime).collect();
    if write_if_changed(&list, &set_defaults(&old, &desktop, &mimes)).is_err() {
        return Applied::steps("mimeapps.list could not be written");
    }
    Applied {
        outcome: "done",
        done: KINDS.iter().map(|k| k.label.to_string()).collect(),
        ..Default::default()
    }
}

/// `Default` when the user's `mimeapps.list` names the installed program for all four kinds, `Other` when it does not (or names none).
pub fn standing_linux(d: &Dirs) -> Standing {
    let Some(desktop) = find_desktop(d).or_else(|| {
        d.data_home
            .join("applications/mzlab.desktop")
            .is_file()
            .then(|| "mzlab.desktop".into())
    }) else {
        return Standing::Unknown;
    };
    let text = std::fs::read_to_string(d.mimeapps()).unwrap_or_default();
    if KINDS
        .iter()
        .all(|k| default_of(&text, k.mime).as_deref() == Some(desktop.as_str()))
    {
        Standing::Default
    } else {
        Standing::Other
    }
}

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
        // an AppImage puts its own folder in XDG_DATA_DIRS: the `.desktop` in there is not one the system can start
        let data_dirs = outside(data_dirs, env("APPDIR").as_deref());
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

/// `dirs` without the ones inside `inner` (the mounted AppImage).
pub fn outside(dirs: Vec<PathBuf>, inner: Option<&Path>) -> Vec<PathBuf> {
    dirs.into_iter()
        .filter(|d| !inner.is_some_and(|i| d.starts_with(i)))
        .collect()
}

/// The `.desktop` file of the installed app, by its usual names: the package's first (the one written for an AppImage may be of a file long gone).
pub fn find_desktop(d: &Dirs) -> Option<String> {
    let folders = d
        .data_dirs
        .iter()
        .chain(std::iter::once(&d.data_home))
        .map(|p| p.join("applications"));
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

/// Missing in the files that older versions wrote: the icon (written beside, `write_own`), and the class of the window that lets the dock put it under that icon.
const LOOK: &str = "Icon=io.github.freeesta.mzlab\nStartupWMClass=mzlab\n";

/// The text of the `.desktop` file written for an AppImage (no package installs one).
pub fn desktop_text(exec: &str) -> String {
    let mimes: String = KINDS.iter().map(|k| format!("{};", k.mime)).collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=mzLab\nComment=Analysis of mass spectrometry data\nExec=\"{exec}\" %F\nTerminal=false\nCategories=Education;Science;\n{LOOK}MimeType={mimes}\n"
    )
}

/// A file written here for `exec`, by this version or by one before `LOOK`.
fn is_own(text: &str, exec: &str) -> bool {
    let now = desktop_text(exec);
    text == now || text == now.replace(LOOK, "")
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
    let _ = crate::sys_command::system(tool).arg(arg).output();
}

const ICON: &[u8] = include_bytes!("../icons/128x128.png");

/// The `.desktop` written for an AppImage, in the folder of the user.
const OWN: &str = "mzlab.desktop";

/// Writes the user's `.desktop` for this AppImage; the reason when it cannot.
fn write_own(d: &Dirs, image: &Path) -> Result<(), &'static str> {
    let exec =
        exec_safe(image).ok_or("the path of the AppImage cannot be written in a .desktop file")?;
    let apps = d.data_home.join("applications");
    write_if_changed(&apps.join(OWN), &desktop_text(&exec))
        .map_err(|_| "the .desktop file could not be written")?;
    // without it the system only shows a plain icon
    let icons = d.data_home.join("icons/hicolor/128x128/apps");
    let _ = std::fs::create_dir_all(&icons);
    let _ = std::fs::write(icons.join("io.github.freeesta.mzlab.png"), ICON);
    refresh("update-desktop-database", &apps);
    Ok(())
}

/// The program of the user's choice for the four kinds: a running AppImage gets its own `.desktop` (always written again: the file may have moved),
/// otherwise the installed one.
pub fn apply_linux(d: &Dirs, appimage: Option<&Path>) -> Applied {
    let desktop = match appimage {
        Some(image) => match write_own(d, image) {
            Ok(()) => OWN.to_string(),
            Err(why) => return Applied::steps(why),
        },
        None => match find_desktop(d) {
            Some(n) => n,
            None => return Applied::steps("no mzlab.desktop file"),
        },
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

/// After Yes, a new version is often a new AppImage beside the old one, which is then deleted: the `.desktop` written for the old file is
/// pointed at the running one, only when the program it starts is gone; the file of an older version gets its icon. True when it was written.
pub fn follow_appimage(d: &Dirs, image: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(d.data_home.join("applications").join(OWN)) else {
        return false;
    };
    let Some(old) = text.split_once("Exec=\"").and_then(|x| x.1.split_once('"')) else {
        return false;
    };
    // only a file written here, and not one whose program still works
    let same = Path::new(old.0) == image && text != desktop_text(old.0);
    is_own(&text, old.0) && (same || !Path::new(old.0).exists()) && write_own(d, image).is_ok()
}

/// `Default` when the user's `mimeapps.list` names the installed program (or the `.desktop` of the running AppImage) for all four kinds,
/// `Other` when it does not (or names none).
pub fn standing_linux(d: &Dirs, appimage: Option<&Path>) -> Standing {
    let desktop = match appimage {
        Some(image) => {
            let ours = std::fs::read_to_string(d.data_home.join("applications").join(OWN));
            match (ours, exec_safe(image)) {
                (Ok(t), Some(e)) if is_own(&t, &e) => OWN.to_string(),
                _ => return Standing::Other,
            }
        }
        None => match find_desktop(d) {
            Some(n) => n,
            None => return Standing::Unknown,
        },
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

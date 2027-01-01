//! Linux: the program that opens a kind of file, in files of the user only (`mimeapps.list`, the MIME definitions, a `.desktop` for an AppImage).
//! Compiled everywhere: the tests run it in a temporary home on every system.

use crate::assoc::{Kind, Seen, KINDS};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

/// The text of the `.desktop` file written for an AppImage (no package installs one): it claims only the types that the user turned on.
pub fn desktop_text(exec: &str, mimes: &[&str]) -> String {
    let mimes: String = mimes.iter().map(|m| format!("{m};")).collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=mzLab\nComment=Analysis of mass spectrometry data\nExec=\"{exec}\" %F\nTerminal=false\nCategories=Education;Science;\n{LOOK}MimeType={mimes}\n"
    )
}

/// The types a `.desktop` file claims.
fn claimed(text: &str) -> Vec<&str> {
    let line = text.lines().find_map(|l| l.strip_prefix("MimeType="));
    line.map(|l| l.split(';').filter(|m| !m.is_empty()).collect())
        .unwrap_or_default()
}

/// A file written here for `exec`, by this version or by one before `LOOK`.
fn is_own(text: &str, exec: &str) -> bool {
    let now = desktop_text(exec, &claimed(text));
    text == now || text == now.replace(LOOK, "")
}

/// The MIME definitions, the same file that the package installs. `.raw` has a rule on the content: a photo with that name is not taken.
pub const MIME_XML: &str = include_str!("../linux/mzlab-mime.xml");

fn section_of(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

/// `mimeapps.list` with `desktop` as the default program of each MIME type, or with no choice for them. Everything else in the file is kept as it is.
pub fn set_defaults(text: &str, desktop: Option<&str>, mimes: &[&str]) -> String {
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut found) = (false, false);
    let mut pending: Vec<&str> = desktop.map(|_| mimes.to_vec()).unwrap_or_default();
    let line_of = |m: &str| desktop.map(|p| format!("{m}={p};"));
    let flush = |out: &mut Vec<String>, pending: &mut Vec<&str>| {
        out.extend(pending.drain(..).filter_map(line_of));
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
            out.extend(line_of(key));
        } else {
            out.push(line.to_string());
        }
    }
    if inside {
        flush(&mut out, &mut pending);
    } else if !found && desktop.is_some() {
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
    first_of(text, "Default Applications", mime, |_| true)
}

fn first_of(
    text: &str,
    section: &str,
    mime: &str,
    accept: impl Fn(&str) -> bool,
) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        if let Some(s) = section_of(line) {
            inside = s == section;
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        if k.trim() == mime {
            return v
                .split(';')
                .map(str::trim)
                .find(|x| !x.is_empty() && accept(x))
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

/// The file written for an AppImage, when it is there.
fn own_text(d: &Dirs) -> Option<String> {
    std::fs::read_to_string(d.data_home.join("applications").join(OWN)).ok()
}

/// Writes the user's `.desktop` for this AppImage; the reason when it cannot.
fn write_own(d: &Dirs, image: &Path, mimes: &[&str]) -> Result<(), &'static str> {
    let exec =
        exec_safe(image).ok_or("the path of the AppImage cannot be written in a .desktop file")?;
    let apps = d.data_home.join("applications");
    write_if_changed(&apps.join(OWN), &desktop_text(&exec, mimes))
        .map_err(|_| "the .desktop file could not be written")?;
    // without it the system only shows a plain icon
    let icons = d.data_home.join("icons/hicolor/128x128/apps");
    let _ = std::fs::create_dir_all(&icons);
    let _ = std::fs::write(icons.join("io.github.freeesta.mzlab.png"), ICON);
    refresh("update-desktop-database", &apps);
    Ok(())
}

/// The `.desktop` file that starts this program: the one of the package, or the one written for the running AppImage. None: not installed, or not written yet.
fn ours(d: &Dirs, appimage: Option<&Path>) -> Option<String> {
    let Some(image) = appimage else {
        return find_desktop(d);
    };
    let (text, exec) = (own_text(d)?, exec_safe(image)?);
    is_own(&text, &exec).then(|| OWN.to_string())
}

/// The folders of the `.desktop` files, the user's first.
fn applications(d: &Dirs) -> impl Iterator<Item = PathBuf> + '_ {
    std::iter::once(&d.data_home)
        .chain(&d.data_dirs)
        .map(|p| p.join("applications"))
}

/// The text of an installed `.desktop` file.
fn installed(d: &Dirs, desktop: &str) -> Option<String> {
    applications(d).find_map(|f| std::fs::read_to_string(f.join(desktop)).ok())
}

/// The program that opens `mime`, as the desktop decides it: the first choice written in a list and still installed, else the first program that claims the type.
fn program_of(d: &Dirs, mime: &str) -> Option<String> {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok();
    let there = |n: &str| installed(d, n).is_some();
    let lists =
        std::iter::once(d.mimeapps()).chain(applications(d).map(|f| f.join("mimeapps.list")));
    let chosen = lists
        .filter_map(read)
        .find_map(|t| first_of(&t, "Default Applications", mime, there));
    chosen.or_else(|| {
        applications(d)
            .filter_map(|f| read(f.join("mimeinfo.cache")))
            .find_map(|t| first_of(&t, "MIME Cache", mime, there))
    })
}

fn name_of(d: &Dirs, desktop: &str) -> Option<String> {
    let text = installed(d, desktop)?;
    let name = text.lines().find_map(|l| l.strip_prefix("Name="))?;
    Some(name.trim().to_string())
}

/// Who opens each of `KINDS`; the reason when this copy of mzLab cannot be the program of a type.
pub fn seen(d: &Dirs, appimage: Option<&Path>) -> Result<Vec<Seen>, String> {
    let ours = ours(d, appimage);
    if ours.is_none() && appimage.is_none() {
        return Err("no mzlab.desktop file".into());
    }
    let one = |k: &Kind| {
        let program = program_of(d, k.mime);
        Seen {
            ours: program.is_some() && program == ours,
            by: program.and_then(|p| name_of(d, &p)),
        }
    };
    Ok(KINDS.iter().map(one).collect())
}

/// Turns `kinds` on or off for the user. `before` keeps, by extension, the program that had a type, to give it back.
pub fn set(
    d: &Dirs,
    appimage: Option<&Path>,
    kinds: &[&Kind],
    on: bool,
    before: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let was: Vec<Option<String>> = kinds.iter().map(|k| program_of(d, k.mime)).collect();
    let mut nothing_left = false;
    let desktop = match appimage {
        Some(image) => {
            let old = ours(d, appimage).and_then(|_| own_text(d));
            let mut mimes = old.as_deref().map(claimed).unwrap_or_default();
            mimes.retain(|m| kinds.iter().all(|k| k.mime != *m));
            if on {
                mimes.extend(kinds.iter().map(|k| k.mime));
            }
            write_own(d, image, &mimes)?;
            nothing_left = mimes.is_empty();
            OWN.to_string()
        }
        None => find_desktop(d).ok_or("no mzlab.desktop file")?,
    };
    let mime_dir = d.data_home.join("mime");
    if on {
        write_if_changed(&mime_dir.join("packages/mzlab.xml"), MIME_XML)
            .map_err(|_| "the MIME definition could not be written")?;
        refresh("update-mime-database", &mime_dir);
    } else if nothing_left {
        // the files are again what they were before the first choice
        let _ = std::fs::remove_file(mime_dir.join("packages/mzlab.xml"));
        refresh("update-mime-database", &mime_dir);
    }
    let list = d.mimeapps();
    let mut text = std::fs::read_to_string(&list).unwrap_or_default();
    for (k, was) in kinds.iter().zip(was) {
        if on {
            if let Some(other) = was.filter(|w| *w != desktop) {
                before.insert(k.ext(), other);
            }
            text = set_defaults(&text, Some(&desktop), &[k.mime]);
        } else {
            let back = before.remove(&k.ext());
            text = set_defaults(&text, back.as_deref(), &[k.mime]);
        }
    }
    write_if_changed(&list, &text).map_err(|_| "mimeapps.list could not be written".to_string())
}

/// After a choice, a new version is often a new AppImage beside the old one, which is then deleted: the `.desktop` written for the old file is
/// pointed at the running one, only when the program it starts is gone; the file of an older version gets its icon. True when it was written.
pub fn follow_appimage(d: &Dirs, image: &Path) -> bool {
    let Some(text) = own_text(d) else {
        return false;
    };
    let Some(old) = text.split_once("Exec=\"").and_then(|x| x.1.split_once('"')) else {
        return false;
    };
    let mimes = claimed(&text);
    // only a file written here, and not one whose program still works
    let same = Path::new(old.0) == image && text != desktop_text(old.0, &mimes);
    is_own(&text, old.0)
        && (same || !Path::new(old.0).exists())
        && write_own(d, image, &mimes).is_ok()
}

/// `follow_appimage` as the start of the app does it. A portable copy leaves the computer as it found it: the choice it remembers was made with
/// it, maybe on another computer, and the program it would write goes away with the drive.
pub fn follow_at_start(d: &Dirs, image: &Path, portable: bool) -> bool {
    !portable && follow_appimage(d, image)
}

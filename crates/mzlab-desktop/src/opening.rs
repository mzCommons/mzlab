//! Files opened from outside the window (double click in the file manager, `mzlab file.mzML`, «Open with»): which arguments are files
//! the app can open, the queue the page empties when it is ready, and the rule of the notice «make mzLab the default app?».
//! Pure logic (no window): `main.rs` feeds it, `tests/opening.rs` proves it.

use crate::libraries::Config;
use crate::path_text::real;
use mzlab_core::zipread;
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Extensions that name a folder (Agilent `.D`, Bruker `.d`): the file dialog cannot pick them, the system cannot associate them.
const FOLDER_ONLY: [&str; 1] = [".d"];
const MULTI_FILE_LEADS: [&str; 4] = [".run", ".dx", ".dat", ".ffc"];
/// Too generic to claim from the system (netCDF is also climate and model data, `.ms` is also a text of SIRIUS, `.ibd` a table of MySQL, `.h5` a file of any science, `.arw` a photo of a camera, `.ch`, `.uv` and `.unt` files of many programs, `.dx`, `.jdx` and `.jcamp` mostly infrared and NMR texts of JCAMP, `.spc` the same of GRAMS, `.run` an installer of Linux, `.jsp` mostly a Java web page, `.prm`, `.dat`, `.asc`, `.res`, `.result`, `.bin`, `.pos`, `.im`, `.op`, `.cf`, `.did` and `.scn` files of many programs, `.dxf` a drawing of AutoCAD, `.caf` a sound of Apple): the dialog offers it, the associations do not.
const NOT_ASSOCIATED: [&str; 35] = [
    ".nc", ".ms", ".ibd", ".h5", ".arw", ".ch", ".uv", ".unt", ".dx", ".bin", ".pos", ".im", ".op",
    ".prm", ".dat", ".asc", ".res", ".result", ".jdx", ".jcamp", ".spc", ".run", ".dxf", ".cf",
    ".did", ".caf", ".scn", ".jsp", ".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt",
];
/// The SCIEX companion of a `.wiff`: opened through its `.wiff`.
const WIFF_SCAN: &str = ".wiff.scan";
/// The drawing file of the editor (Ketcher JSON): not data, it goes to the drawing editor and is not in the readers' registry.
pub const DRAWING: &str = ".ket";

/// ONE source: the extensions of the readers' registry (`mzlab_lettori::estensioni()`, the same list the site's pickers get), without the folder-only ones.
/// Lower case with the dot; a companion such as `.wiff.scan` is kept whole.
pub fn file_extensions() -> Vec<String> {
    mzlab_lettori::estensioni()
        .into_iter()
        .filter(|e| !FOLDER_ONLY.contains(e))
        .map(str::to_string)
        .collect()
}

/// The extensions the dialog filter takes: the last component without dot (a filter cannot hold `mzml.gz`, so `gz` is offered), in both lower and UPPER case (the OS filters differ in case handling).
pub fn dialog_extensions() -> Vec<String> {
    let mut v = Vec::new();
    for e in file_extensions() {
        let b = e.rsplit('.').next().unwrap_or_default().to_string();
        v.push(b.to_ascii_uppercase());
        v.push(b);
    }
    // the data file of a Bruker run alone: no reader lists its extension, its first bytes tell it (`mzlab_lettori::is_lone_bruker`)
    v.extend(["BAF", "baf", "YEP", "yep"].map(String::from));
    v.push("ZIP".to_string());
    v.push("zip".to_string());
    v.sort();
    v.dedup();
    v
}

/// The extensions registered as file associations (no dot, lower case, without repeats): what `tauri.conf.json` must list.
/// The OS sees only the last extension, so the companion `.wiff.scan` is registered as `scan` (weakest claim, never the default: see `plan_from_args`,
/// which refuses a `.scan` that is not `.wiff.scan`); compressed `.mzml.gz` has no association of its own.
/// Folder formats (Waters `.raw` folder, Agilent `.D`, Bruker `.d`) cannot be associated by any OS: they stay drag and drop / «Open».
pub fn associated_extensions() -> Vec<String> {
    let mut v: Vec<String> = file_extensions()
        .into_iter()
        .filter(|e| !NOT_ASSOCIATED.contains(&e.as_str()))
        .filter(|e| e.matches('.').count() == 1 || e == WIFF_SCAN)
        .map(|e| e.rsplit('.').next().unwrap_or_default().to_string())
        .collect();
    v.push(DRAWING.trim_start_matches('.').to_string());
    v.sort();
    v.dedup();
    v
}

fn lower_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Is it a `.zip` that exists, also one under the name of a run (`S1.raw`)? Its mass-spectrometry files are inflated and opened (`State::pick_zip`).
pub fn is_zip(p: &Path) -> bool {
    let name = lower_name(p);
    p.is_file() && (name.ends_with(".zip") || zipread::named_as_run(&name, || start(p)))
}

/// The first bytes of a file; none when it cannot be read.
fn start(p: &Path) -> Vec<u8> {
    let mut b = Vec::new();
    let _ = File::open(p).and_then(|f| f.take(4).read_to_end(&mut b));
    b
}

/// Is it a drawing file (`.ket`) that exists?
pub fn is_drawing(p: &Path) -> bool {
    lower_name(p).ends_with(DRAWING) && p.is_file()
}

/// Is it a folder dataset (Waters `.raw`, Agilent `.D`, Bruker `.d`, a sample of the Bruker flex series)?
pub fn is_folder_dataset(p: &Path) -> bool {
    mzlab_lettori::folder::is_run(p)
}

/// Does the path name something the app opens: a file whose name ends with an extension of the readers' registry, a folder dataset or a drawing?
pub fn is_openable(p: &Path) -> bool {
    let name = lower_name(p);
    (file_extensions().iter().any(|e| name.ends_with(e.as_str())) && p.is_file())
        || is_folder_dataset(p)
        || mzlab_lettori::is_lone_bruker(p)
        || is_drawing(p)
        || is_zip(p)
}

/// The arguments that are not options (program name already removed) as paths; relative ones are taken from `cwd`. A second launch gives them as text (`path_text`).
fn candidates<'a>(
    args: &'a [impl AsRef<OsStr>],
    cwd: Option<&'a Path>,
) -> impl Iterator<Item = PathBuf> + 'a {
    args.iter()
        .map(AsRef::as_ref)
        .filter(|a| !a.as_encoded_bytes().starts_with(b"-"))
        .map(move |a| {
            real(match cwd {
                Some(c) => c.join(a),
                None => PathBuf::from(a),
            })
        })
}

/// The files among the command line arguments. Options and anything else are ignored.
pub fn paths_from_args(args: &[String], cwd: Option<&Path>) -> Vec<PathBuf> {
    candidates(args, cwd).filter(|p| is_openable(p)).collect()
}

/// What an opening from outside becomes: the files to queue and the names of the `.scan` files refused (the page says why, in the user's language: `predef.scan.needs.wiff`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub files: Vec<PathBuf>,
    pub refused: Vec<String>,
}

/// What the system asked to open: `X.wiff.scan` is opened as the `.wiff` beside it (same folder, case-insensitive) together with itself, a `.wiff` takes its
/// `.wiff.scan` along (an `.imzML` and its `.ibd` the same), a `.wiff.scan` without its `.wiff` and a `.scan` of another maker are refused with a message and nothing is opened for them.
pub fn plan_from_paths(paths: impl IntoIterator<Item = PathBuf>) -> Plan {
    let mut plan = Plan::default();
    let add = |plan: &mut Plan, p: PathBuf| {
        if !plan.files.contains(&p) {
            plan.files.push(p);
        }
    };
    for p in paths {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let low = name.to_lowercase();
        if low.ends_with(".scan") && p.is_file() {
            if !low.ends_with(WIFF_SCAN) {
                plan.refused.push(name);
                continue;
            }
            // the pairing rule is the engine's (`mzlab_lettori::pair`), the same the CLI and the site follow
            match mzlab_lettori::pair::companion_in_dir(&p).and_then(|c| c.found) {
                Some(w) => {
                    add(&mut plan, w);
                    add(&mut plan, p);
                }
                None => plan.refused.push(name),
            }
        } else if low.ends_with(".ibd") && p.is_file() {
            // alone it goes to the page, which says that the `.imzML` is missing
            if let Some(x) = mzlab_lettori::pair::companion_in_dir(&p).and_then(|c| c.found) {
                add(&mut plan, x);
            }
            add(&mut plan, p);
        } else if (low.ends_with(".wiff") || low.ends_with(".imzml")) && p.is_file() {
            let scan = mzlab_lettori::pair::companion_in_dir(&p).and_then(|c| c.found);
            add(&mut plan, p);
            if let Some(s) = scan {
                add(&mut plan, s);
            }
        } else if MULTI_FILE_LEADS.iter().any(|e| low.ends_with(e)) && p.is_file() {
            let others = mzlab_lettori::pair::others_in_dir(&p);
            add(&mut plan, p);
            for o in others {
                add(&mut plan, o);
            }
        } else if is_openable(&p) {
            add(&mut plan, p);
        }
    }
    plan
}

/// `paths` with the other half of each `.imzML` or `.ibd`, and the other files of each `.run`, `.dx`, `.dat` or `.FFC`, right after it, when it lies beside it and was not given: the user picks or drops one file, the app has the folder.
pub fn with_image_half(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    use mzlab_lettori::pair::{half_of, others_in_dir, Half};
    let shared = |p: &Path| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        let image = matches!(half_of(&name), Some(Half::Imzml | Half::Ibd));
        let more = MULTI_FILE_LEADS
            .iter()
            .any(|e| name.to_lowercase().ends_with(e));
        (image || more) && p.is_file()
    };
    let mut out: Vec<PathBuf> = Vec::with_capacity(paths.len());
    for p in &paths {
        out.push(p.clone());
        let others = if shared(p) {
            others_in_dir(p)
        } else {
            Vec::new()
        };
        for other in others {
            if !paths.contains(&other) && !out.contains(&other) {
                out.push(other);
            }
        }
    }
    out
}

/// `paths_from_args` followed by `plan_from_paths`: the command line and the second launch use it.
pub fn plan_from_args(args: &[impl AsRef<OsStr>], cwd: Option<&Path>) -> Plan {
    plan_from_paths(candidates(args, cwd))
}

/// Files that arrived before the page could take them (cold start, or the window still loading): the page empties it with `take_opened`.
/// Refused `.scan` names wait the same way, each once, so the page can say why in its language.
#[derive(Default)]
pub struct Pending(Mutex<Vec<PathBuf>>, Mutex<Vec<String>>, Mutex<Vec<PathBuf>>);

impl Pending {
    pub fn push(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for p in paths {
            if !g.contains(&p) {
                g.push(p);
            }
        }
    }

    pub fn push_refused(&self, names: impl IntoIterator<Item = String>) {
        let mut g = self.1.lock().unwrap_or_else(|e| e.into_inner());
        for n in names {
            if !g.contains(&n) {
                g.push(n);
            }
        }
    }

    pub fn take_refused(&self) -> Vec<String> {
        std::mem::take(&mut *self.1.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn take(&self) -> Vec<PathBuf> {
        let v = std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()));
        if !v.is_empty() {
            self.2
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone_from(&v);
        }
        v
    }

    /// The last files taken wait again: the page that took them did not finish its start (`shim/start-again.js`).
    pub fn put_back(&self) {
        let v = std::mem::take(&mut *self.2.lock().unwrap_or_else(|e| e.into_inner()));
        self.push(v);
    }

    /// How many files wait for the page (the start check reports it).
    pub fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// How the user answered the notice for good: «Yes» (did the setting of the system) or «Don't ask again».
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeAnswer {
    #[serde(rename = "si")]
    Yes,
    #[serde(rename = "mai")]
    Never,
}

/// Counts one batch of files opened from outside and says whether the notice is due: at every other opening (the first, the third, …)
/// until the user answers for good. «No (not now)» changes nothing, so the next opening is skipped and the one after asks again.
pub fn record_opening(c: &mut Config) -> bool {
    let ask = c.risposta.is_none() && c.aperture.is_multiple_of(2);
    c.aperture = c.aperture.saturating_add(1);
    ask
}

/// Counts one start of the app and says whether the question is due: at the second start and once more at the eighth, until the user answers for good.
/// Nobody who never double-clicks a file from outside would be asked otherwise, and the first start is left alone.
pub fn record_launch(c: &mut Config) -> bool {
    c.launches = c.launches.saturating_add(1);
    c.risposta.is_none() && matches!(c.launches, 2 | 8)
}

/// The answer of the user: `Some` ends the notice, `None` is «not now».
pub fn answer_notice(c: &mut Config, r: Option<NoticeAnswer>) {
    if r.is_some() {
        c.risposta = r;
    }
}

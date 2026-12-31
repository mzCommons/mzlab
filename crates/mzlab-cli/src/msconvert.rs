//! SCIEX `.wiff2` through the user's own ProteoWizard: the file is encrypted and mzLab does not read it (`LEGAL.md`), so `file convert`
//! starts the `msconvert` installed on the computer and keeps the mzML it writes. mzLab ships no ProteoWizard or SCIEX file.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::convert_report::{fail, summary, write_report, Info, Item};
use crate::Outcome;

/// Set by the app's Cancel button; read while a converter runs.
static CANCEL: AtomicBool = AtomicBool::new(false);
/// What a cancelled conversion says (the app tells it apart from a failure).
pub const CANCELLED: &str = "the conversion was cancelled";
/// What a computer without a converter says.
pub const NOT_FOUND: &str = "ProteoWizard msconvert was not found";

/// Stops the converter that runs now, or the next one before it starts, until `allow_conversion`.
pub fn cancel_conversion() {
    CANCEL.store(true, Ordering::SeqCst);
}

pub fn allow_conversion() {
    CANCEL.store(false, Ordering::SeqCst);
}

/// The name of the container of this process, so that a cancel can remove it (killing `docker run` leaves it running).
fn container() -> String {
    format!("mzlab-msconvert-{}", std::process::id())
}

/// Runs the converter until it ends or the user cancels.
fn run_to_end(by: &Converter, mut command: Command) -> Result<ExitStatus, String> {
    if CANCEL.load(Ordering::SeqCst) {
        return Err(CANCELLED.into());
    }
    // its messages go to stderr: stdout stays the list of files of this command
    let mut child = command
        .stdout(std::io::stderr())
        .spawn()
        .map_err(|e| format!("the converter did not start: {e}"))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(status);
        }
        if CANCEL.load(Ordering::SeqCst) {
            if matches!(by, Converter::Docker) {
                let mut rm = Command::new("docker");
                rm.args(["rm", "-f", &container()]);
                let _ = rm.stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

const HINT: &str = if cfg!(windows) {
    "get SCIEX MS Data Converter (sciex.com/software-downloads) and make an mzML with it, or install ProteoWizard \
(proteowizard.sourceforge.io) or pass --msconvert PATH"
} else {
    "convert on a Windows PC with SCIEX MS Data Converter (sciex.com/software-downloads), or install Docker and run \
`docker pull proteowizard/pwiz-skyline-i-agree-to-the-vendor-licenses` (that accepts the vendor licenses), then run this again"
};
/// The ProteoWizard image; used only when the user has it already: nothing is ever downloaded (`--pull never`).
const IMAGE: &str = "proteowizard/pwiz-skyline-i-agree-to-the-vendor-licenses";

/// What converts: an installed `msconvert`, or Docker with the image of ProteoWizard.
enum Converter {
    Installed(PathBuf),
    Docker,
}

fn converter(given: Option<&Path>) -> Option<Converter> {
    if let Some(exe) = find(given) {
        return Some(Converter::Installed(exe));
    }
    let named = given.is_some() || std::env::var_os("MZLAB_MSCONVERT").is_some();
    let has_image = || {
        let mut c = Command::new("docker");
        c.args(["image", "inspect", IMAGE]);
        c.stdout(Stdio::null()).stderr(Stdio::null());
        c.status().is_ok_and(|s| s.success())
    };
    (!named && !cfg!(windows) && has_image()).then_some(Converter::Docker)
}

/// The command that writes the mzML of `input` into `into`.
fn command(by: &Converter, input: &Path, into: &Path) -> Result<Command, String> {
    let options = ["--mzML", "--zlib", "-o"];
    match by {
        Converter::Installed(exe) => {
            let mut c = Command::new(exe);
            c.arg(input).args(options).arg(into);
            Ok(c)
        }
        Converter::Docker => {
            let full = std::path::absolute(input).map_err(|e| e.to_string())?;
            let (Some(dir), Some(name)) = (full.parent(), full.file_name()) else {
                return Err(format!("{} has no folder", input.display()));
            };
            let mount = |from: &Path, to: &str| {
                let mut m = from.as_os_str().to_os_string();
                m.push(to);
                m
            };
            let mut c = Command::new("docker");
            c.args(["run", "--rm", "--pull", "never", "--network", "none"]);
            c.arg("--name").arg(container());
            c.args(["--platform", "linux/amd64", "-e", "WINEDEBUG=-all"]);
            c.arg("-v").arg(mount(dir, ":/data:ro"));
            c.arg("-v").arg(mount(
                &std::path::absolute(into).map_err(|e| e.to_string())?,
                ":/out",
            ));
            c.args([IMAGE, "wine", "msconvert"]);
            c.arg(Path::new("/data").join(name))
                .args(options)
                .arg("/out");
            Ok(c)
        }
    }
}

fn is_wiff2(p: &Path) -> bool {
    p.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("wiff2"))
}

/// The `.wiff` beside a `.wiff2` when its `.wiff.scan` is there too: mzLab reads that pair itself.
fn readable_pair(p: &Path) -> Option<PathBuf> {
    let wiff = p.with_extension("wiff");
    (wiff.is_file() && p.with_extension("wiff.scan").is_file()).then_some(wiff)
}

/// Replaces each `.wiff2` that has a readable pair beside it with its `.wiff`, saying so.
fn prefer_pairs(inputs: &mut [PathBuf]) {
    for p in inputs.iter_mut().filter(|p| is_wiff2(p)) {
        if let Some(wiff) = readable_pair(p) {
            crate::said::say(&format!(
                "note: {} is read from {} and its .wiff.scan",
                p.display(),
                wiff.display()
            ));
            *p = wiff;
        }
    }
}

/// `msconvert`: the path given, else `MZLAB_MSCONVERT`, else the PATH, else the usual Windows install folders (newest first).
fn find(given: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = given {
        return p.is_file().then(|| p.to_path_buf());
    }
    if let Some(p) = std::env::var_os("MZLAB_MSCONVERT") {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let exe = format!("msconvert{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let on_path = std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(&exe))
        .find(|p| p.is_file());
    on_path.or_else(|| installed(&exe))
}

/// The installs of the ProteoWizard Windows installer: `ProteoWizard/<version>/` of Program Files or of the user's `Apps`.
fn installed(exe: &str) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let roots = [("ProgramFiles", ""), ("LOCALAPPDATA", "Apps")];
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for (var, under) in roots {
        let Some(root) = std::env::var_os(var) else {
            continue;
        };
        let root = PathBuf::from(root).join(under);
        for dir in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            if !dir
                .file_name()
                .to_string_lossy()
                .starts_with("ProteoWizard")
            {
                continue;
            }
            let here = dir.path();
            let inner = std::fs::read_dir(&here).into_iter().flatten().flatten();
            for d in inner.map(|e| e.path()).chain([here.clone()]) {
                let p = d.join(exe);
                if let Ok(t) = p.metadata().and_then(|m| m.modified()) {
                    found.push((t, p));
                }
            }
        }
    }
    found.into_iter().max().map(|f| f.1)
}

fn mzml_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut made: Vec<PathBuf> = entries
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("mzml"))
        })
        .collect();
    made.sort();
    made
}

/// The folder of the conversion of `input`, named by the SHA-256 of the `.wiff2` and of its `.wiff.scan`: the same bytes are not converted twice.
fn cache_of(input: &Path, work: &Path) -> Result<PathBuf, String> {
    let mut name = String::from("wiff2");
    for member in [input.to_path_buf(), input.with_extension("wiff.scan")] {
        if member.is_file() {
            let (_, sha) =
                crate::flow_set::digest_known(&member, None).map_err(|e| e.to_string())?;
            name.push('-');
            name.extend(sha.chars().take(16));
        }
    }
    Ok(work.join(name))
}

/// The mzML files of `input`, and whether they were already there.
fn convert(
    by: &Converter,
    input: &Path,
    work: &Path,
    fresh: bool,
) -> Result<(Vec<PathBuf>, bool), String> {
    let into = cache_of(input, work)?;
    let done = into.join("done");
    if !fresh && done.is_file() && !mzml_files(&into).is_empty() {
        return Ok((mzml_files(&into), true));
    }
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).map_err(|e| e.to_string())?;
    let made = match run_to_end(by, command(by, input, &into)?) {
        Ok(s) if s.success() => mzml_files(&into),
        Ok(s) => {
            let _ = std::fs::remove_dir_all(&into);
            return Err(format!("msconvert failed ({s})"));
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&into);
            return Err(e);
        }
    };
    if made.is_empty() {
        return Err("msconvert wrote no mzML".into());
    }
    std::fs::write(done, b"").map_err(|e| e.to_string())?;
    Ok((made, false))
}

fn info(input: &Path) -> Box<Info> {
    Box::new(Info {
        label: input
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        sample_id: None,
        reader: Some("proteowizard-msconvert"),
        input_bytes: input.metadata().map_or(0, |m| m.len()),
        empty: false,
    })
}

/// Puts what `msconvert` made into `out`; a different file there is replaced only with `--fresh`.
fn place(made: &Path, out: &Path, fresh: bool) -> Result<(PathBuf, String), String> {
    let to = out.join(made.file_name().unwrap_or_default());
    let digest = |p: &Path| crate::flow_set::digest_known(p, None).map_err(|e| e.to_string());
    let sha = digest(made)?.1;
    if to.exists() && !fresh && digest(&to)?.1 != sha {
        return Err(format!("{} already exists; pass --fresh", to.display()));
    }
    crate::emit::publish(made, &to).map_err(|e| crate::emit::output_error(&to, e).to_string())?;
    Ok((to, sha))
}

fn items_of(by: &Converter, input: &Path, work: &Path, out: &Path, fresh: bool) -> Vec<Item> {
    let name = input.display().to_string();
    let failed = |cause: String| Item::Failed {
        input: name.clone(),
        info: info(input),
        cause,
    };
    let started = std::time::Instant::now();
    let (files, skipped) = match convert(by, input, work, fresh) {
        Ok(made) => made,
        Err(cause) => return vec![failed(cause)],
    };
    let done = |f: &PathBuf| match place(f, out, fresh) {
        Err(cause) => failed(cause),
        Ok((to, sha256)) => {
            let (spectra, conv, notes) = crate::convert_report::head_of(&to);
            Item::Done {
                input: name.clone(),
                output: to.display().to_string(),
                info: info(input),
                sha256,
                spectra,
                seconds: started.elapsed().as_secs_f64(),
                skipped,
                conv,
                notes,
                flagged: None,
                lost: None,
                spectrum_type: None,
                dad_delay: None,
                rename: None,
            }
        }
    };
    files.iter().map(done).collect()
}

/// The run of inputs that are all `.wiff2`.
struct Run<'a> {
    pub(crate) inputs: &'a [PathBuf],
    pub(crate) out: &'a Path,
    pub(crate) work: &'a Path,
    pub(crate) given: Option<&'a Path>,
    pub(crate) report: Option<&'a Path>,
    pub(crate) json: bool,
    pub(crate) dry_run: bool,
    pub(crate) fresh: bool,
    /// An option of mzLab's own conversion was passed: `msconvert` would not follow it.
    pub(crate) own_options: bool,
}

/// `None` when no input is a `.wiff2`; else the outcome of converting them with the user's `msconvert`.
fn outcome(run: &Run) -> Option<Outcome> {
    if !run.inputs.iter().any(|p| is_wiff2(p)) {
        return None;
    }
    let help = "mzlab-cli file convert --help";
    if !run.inputs.iter().all(|p| is_wiff2(p)) || run.own_options {
        let msg = ".wiff2 files go to ProteoWizard msconvert: pass them alone, without conversion options or --sample";
        return Some(fail(2, msg, help));
    }
    if let Some(p) = run.inputs.iter().find(|p| !p.is_file()) {
        return Some(fail(4, &format!("{} is missing", p.display()), help));
    }
    let Some(by) = converter(run.given) else {
        let msg = format!("the .wiff2 is encrypted and mzLab does not read it; {NOT_FOUND}");
        return Some(fail(4, &msg, HINT));
    };
    crate::said::say(&format!(
        "note: .wiff2 files are converted by the msconvert of ProteoWizard ({}), not by mzLab",
        match &by {
            Converter::Installed(exe) => exe.display().to_string(),
            Converter::Docker => format!("Docker image {IMAGE}"),
        }
    ));
    let items: Vec<Item> = if run.dry_run {
        run.inputs
            .iter()
            .map(|p| Item::Planned {
                input: p.display().to_string(),
                output: run.out.display().to_string(),
                info: info(p),
                rename: None,
            })
            .collect()
    } else {
        run.inputs
            .iter()
            .flat_map(|p| items_of(&by, p, run.work, run.out, run.fresh))
            .collect()
    };
    if run.dry_run {
        let paths = run.inputs.iter().map(|p| format!("{}\n", p.display()));
        return Some(match run.json {
            true => Outcome::ok(crate::convert_report::report(&items, run.out, true).into_bytes()),
            false => Outcome::ok(paths.collect::<String>().into_bytes()),
        });
    }
    if let Some(o) = write_report(run.report, &items, run.out) {
        return Some(o);
    }
    Some(summary(&items, run.out, run.json))
}

/// The answer of `file convert` for inputs that are all `.wiff2`; `None` when mzLab reads them itself.
pub(super) fn instead(a: &mut super::Args, out: &Path, work: &Path) -> Option<Outcome> {
    prefer_pairs(&mut a.inputs);
    outcome(&Run {
        inputs: &a.inputs,
        out,
        work,
        given: a.msconvert.as_deref(),
        report: a.report.as_deref(),
        json: a.json,
        dry_run: a.dry_run,
        fresh: a.fresh,
        own_options: !a.sets.is_empty() || a.sample.is_some() || a.name_by_sample,
    })
}

#[cfg(all(test, unix))]
#[path = "msconvert_tests.rs"]
mod tests;

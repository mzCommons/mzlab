//! `mzlab-cli peak qc FILE... --mz M --rt MIN` (`qaqc/1`): one control ion along a series of files, the measures of the QA/QC panel. The members after `files`
//! are the bytes `mzlab_core::qaqc` gives the app (`rpc.rs`) and the site (`mzlab-wasm` `qaqc_ion`) for `api/qaqc`: numbers only, no verdict.

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::qaqc::{self, Plan};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::samples::role_and_minutes;

use crate::extract::{self, jstr, Parsed};
use crate::raw_cmd::{missing, name_of};
use crate::sample_select::members::{self, Picked};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli peak qc: one control ion (an internal standard, a known ion) along a series of files, as JSON (qaqc/1), the measures of the QA/QC panel:
per file the RT, its shift from the expected one, area, area over the median, m/z found and error in ppm; for the series the CV of the areas (all and QC files),
the drift per file, the mass accuracy and, with --ratio, the sample/blank ratio. A file without the ion has a null row. Numbers only, no verdict.
The area is in counts x s, with the limits and the baseline of `peak auto` (--ppm) or `peak auto-lr` (--da): each row gives them in `line`, and `limits` is \"window\"
where no limits were found and the whole window was measured: such a row counts neither in the RT drift nor in the mass accuracy.

usage: mzlab-cli peak qc FILE... --mz M --rt MIN [--win MIN] [--ppm P | --da D] [--roles R1,R2,...] [--ratio] [--thr T] [--ms-level N] [--sample LIST] [--out PATH]

  FILE        an mzML, or any file the app reads; the order given is the order of the series
  --mz M      the m/z of the ion (of a formula: `mzlab-cli ion mz`)
  --rt MIN    the expected retention time, min; the highest point within --win of it is the peak (default 0.5)
  --ppm P     half width of the extraction window in ppm, for high resolution (the errors in ppm are given)
  --da D      half width in Da instead, for unit resolution (no error in ppm)
              without --ppm and --da the analyzer of the scans decides (the first file that has them): 5 ppm at high resolution, else 0.5 Da; stderr says which
  --roles     one per file: sample, blank, qc, standard or dark; default what the file name says; `files` shows the roles used
  --ratio     area of each file over the mean area of the blanks, compared with --thr (default 3)
  --ms-level  default 1
  --sample    the samples of a file with several (.wiff), one entry of the series each: 1,3 or 1-4; default its first sample
  --out PATH  write there instead of the standard output
exit 0 answered (also when no file has the ion), 1 a file could not be read, 2 usage, 3 answered but a file was read only in part, 4 a file is missing, 5 unknown sample, 6 --out not writable";

const ROLES: [&str; 5] = ["sample", "blank", "qc", "standard", "dark"];

/// The role the panel shows for a file name (`qaqc.js` `FROM_SAMPLES`): the roles of the sample table, folded into the five of the panel.
fn role_of_name(name: &str) -> &'static str {
    match role_and_minutes(name).0 {
        "blank" => "blank",
        "dark" => "dark",
        "qc" => "qc",
        "std" | "calibration" => "standard",
        _ => "sample",
    }
}

/// The entries of the series: every file, or with `--sample` every chosen sample of a file with several.
fn series(files: Vec<PathBuf>, want: Option<&str>) -> Result<Vec<Picked>> {
    if let Some(list) = want {
        return members::expand(&files, &crate::sample_select::parse(list)?);
    }
    Ok(files.into_iter().map(Picked::whole).collect())
}

/// The name that says the role of an entry: the chosen sample's own, else the file's.
fn name_in_series(m: &Picked) -> String {
    match m.id {
        Some(_) => m.sample.clone(),
        None => name_of(&m.path),
    }
}

fn roles_of(p: &Parsed, series: &[Picked]) -> std::result::Result<Vec<String>, String> {
    let Some(v) = p.get("--roles") else {
        return Ok(series
            .iter()
            .map(|m| role_of_name(&name_in_series(m)).into())
            .collect());
    };
    let roles: Vec<String> = v.split(',').map(|r| r.trim().to_lowercase()).collect();
    if let Some(r) = roles.iter().find(|r| !ROLES.contains(&r.as_str())) {
        return Err(format!(
            "unknown role {r}; --roles takes {}",
            ROLES.join(", ")
        ));
    }
    if roles.len() != series.len() {
        return Err(format!(
            "--roles needs one role per file: {} roles for {} files",
            roles.len(),
            series.len()
        ));
    }
    Ok(roles)
}

/// The question of the panel, written as the query of `api/qaqc`.
fn query_of(p: &Parsed, roles: &[String], hr: bool) -> std::result::Result<String, String> {
    let above = |k: &str| match p.num(k)? {
        Some(x) if x <= 0.0 => Err(format!("{k} needs a number above 0")),
        x => Ok(x),
    };
    let mz = above("--mz")?.ok_or("peak qc needs --mz M")?;
    let rt = p
        .num("--rt")?
        .filter(|x| *x >= 0.0)
        .ok_or("peak qc needs --rt MIN, the expected retention time")?;
    let (tol, unit) = match (above("--ppm")?, above("--da")?) {
        (Some(_), Some(_)) => return Err("--ppm and --da exclude each other".into()),
        (None, Some(d)) => (d, "da"),
        (Some(ppm), None) => (ppm, "ppm"),
        (None, None) if hr => (5.0, "ppm"),
        (None, None) => (0.5, "da"),
    };
    if p.get("--thr").is_some() && !p.flag("--ratio") {
        return Err("--thr goes with --ratio".into());
    }
    let (win, thr) = (
        above("--win")?.unwrap_or(0.5),
        above("--thr")?.unwrap_or(3.0),
    );
    let ks: Vec<String> = (0..roles.len()).map(|k| k.to_string()).collect();
    let mut q = format!(
        "k={}&roles={}&mz={mz}&rt={rt}&win={win}&tol={tol}&unit={unit}&level={}&thr={thr}",
        ks.join(","),
        roles.join(","),
        p.level()?
    );
    if p.flag("--ratio") {
        q.push_str("&ratio=1");
    }
    Ok(q)
}

/// The question at high and at unit resolution: one and the same with `--ppm` or `--da`, else the analyzer of the first file with scans picks (`hr`).
struct Asked {
    high: Plan,
    unit: Plan,
    level: u8,
    hr: Option<bool>,
}

impl Asked {
    fn of(p: &Parsed, roles: &[String]) -> std::result::Result<Asked, String> {
        let plan = |hr: bool| match qaqc::plan(&Query::parse(&query_of(p, roles, hr)?)) {
            Some(Ok(plan)) => Ok(plan),
            _ => Err("peak qc: the question cannot be read (see --help)".to_string()),
        };
        let given = p.get("--ppm").is_some() || p.get("--da").is_some();
        Ok(Asked {
            high: plan(true)?,
            unit: plan(false)?,
            level: p.level()?,
            hr: given.then_some(true),
        })
    }

    /// Picks the window from the scans just opened, once; what stderr says about it.
    fn look<R: ReadAt>(&mut self, routes: &mut Routes<R>) -> Result<&'static str> {
        if self.hr.is_some() {
            return Ok("");
        }
        self.hr = routes.level_is_hr(self.level)?;
        Ok(match self.hr {
            Some(true) => "note: high-resolution scans: window 5 ppm (--ppm or --da change it)\n",
            Some(false) => "note: unit-resolution scans: window 0.5 Da (--da or --ppm change it)\n",
            None => "",
        })
    }

    fn plan(&self) -> &Plan {
        match self.hr {
            Some(false) => &self.unit,
            _ => &self.high,
        }
    }
}

/// The row of one entry (`None`: the ion is not there) and what stderr says about it.
fn measure(asked: &mut Asked, k: usize, m: &Picked) -> Result<(Option<qaqc::Row>, String)> {
    extract::with_tmp("qc", |tmp| {
        let mut s = extract::open_sample(&m.path, m.id, tmp)?;
        let mut note = s.note.clone();
        note.push_str(asked.look(&mut s.routes)?);
        let row = asked.plan().measure(k as u32, &mut s.routes)?;
        if row.is_none() {
            note.push_str(&format!(
                "note: {} has no spectra: its row is null\n",
                s.name
            ));
        }
        Ok((row.flatten(), note))
    })
}

fn entry(m: &Picked, role: &str) -> String {
    let (id, name) = match m.id {
        Some(id) => (id.to_string(), jstr(&m.sample)),
        None => ("null".into(), "null".into()),
    };
    format!(
        "{{\"file\":{},\"sample\":{id},\"sample_name\":{name},\"role\":{}}}",
        jstr(&name_of(&m.path)),
        jstr(role)
    )
}

const VALUED: [&str; 10] = [
    "--mz",
    "--rt",
    "--win",
    "--ppm",
    "--da",
    "--roles",
    "--thr",
    "--ms-level",
    "--sample",
    "--out",
];

pub fn run(args: Vec<String>) -> Outcome {
    match extract::parse(args, &VALUED, &["--ratio"]) {
        Ok(Some(p)) => answer(&p).unwrap_or_else(|o| o),
        Ok(None) => Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Outcome::fail(&e),
    }
}

fn answer(p: &Parsed) -> std::result::Result<Outcome, Outcome> {
    let usage = |e: String| Outcome::fail(&e);
    let failed = |e: Error| crate::sample_select::fail(&e);
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() {
        return Err(usage("peak qc needs a file (see --help)".into()));
    }
    // the numbers are read before any file is opened
    query_of(p, &[], true).map_err(usage)?;
    if let Some(e) = missing(&files) {
        return Err(failed(e));
    }
    let series = series(files, p.get("--sample")).map_err(failed)?;
    let roles = roles_of(p, &series).map_err(usage)?;
    let mut asked = Asked::of(p, &roles).map_err(usage)?;
    let (mut rows, mut notes) = (Vec::new(), String::new());
    for (k, m) in series.iter().enumerate() {
        let (row, note) =
            measure(&mut asked, k, m).map_err(|e| failed(e.with("file", name_of(&m.path))))?;
        rows.push(row);
        notes.push_str(&note);
    }
    let head: Vec<String> = series
        .iter()
        .zip(&roles)
        .map(|(m, r)| entry(m, r))
        .collect();
    // the measures follow as the core writes them, the bytes of `api/qaqc`
    let measures = asked.plan().finish(&rows);
    let json = format!(
        "{{\"schema\":\"qaqc/1\",\"files\":[{}],{}\n",
        head.join(","),
        &measures[1..]
    );
    let mut o = crate::emit(json, &p.out());
    if o.code == 0 {
        o.stderr.push_str(&notes);
    }
    Ok(o)
}

#[cfg(test)]
#[path = "peak_qc_cmd_tests.rs"]
mod tests;

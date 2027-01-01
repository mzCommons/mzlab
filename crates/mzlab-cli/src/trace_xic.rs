//! `mzlab-cli trace xic`: the extracted ion chromatogram of one m/z (`trace/1`, `rt_min,intensity`) or of a list of m/z (`trace-set/1`, a wide CSV).
//! Every trace is the page's `api/xic` answer for that m/z, so the points are the bytes the site draws; `--smooth` is the engine's 1-2-1 / 1-4-6-4-1
//! filter (`peak1d::smooth`) and `--dry-run` names what would be extracted without opening the file's data.

use mzlab_core::error::{Error, Result};
use mzlab_core::mzcal::{Offset, Spec};

use crate::extract::{self, Parsed};
use crate::trace_cmd::cap::Cap;
use crate::trace_cmd::{self, Answer};
use ions::IonAsk;
#[path = "trace_xic_ions.rs"]
mod ions;
#[path = "trace_xic_rtref.rs"]
mod rtref;
use crate::Outcome;

#[path = "trace_xic_doc.rs"]
mod doc;
#[path = "trace_xic_help.rs"]
mod help;
pub use help::HELP_XIC;

/// Most ions one call extracts (each one reads the section once).
const MAX_IONS: usize = 500;

struct Job {
    file: std::path::PathBuf,
    sample: Option<u32>,
    win: Option<(f64, f64)>,
    csv: bool,
    out: Option<std::path::PathBuf>,
    mz: Vec<f64>,
    /// Half-window in ppm (`Some`) or Da (`None`, with `da`).
    ppm: Option<f64>,
    da: f64,
    /// No `--ppm`, `--da` or `--tol`: the window comes from the resolution of the file.
    auto: bool,
    level: u8,
    pol: Option<i8>,
    /// `--id`: the channel whose scans are read (`file channels`).
    id: Option<String>,
    smooth: Option<usize>,
    dry: bool,
    /// `--sweep` as `(lo, hi, step)` and whether the half-window is the default STEP/2.
    sweep: Option<((f64, f64, f64), bool)>,
    off: mzlab_core::mzcal::Spec,
    rt_ref: Option<mzlab_core::rtref::Spec>,
    ions: Option<IonAsk>,
    bg: Option<mzlab_core::trace_fondo::Fondo>,
    /// `--n`: at most about 2N points per trace (absent: every trace whole).
    thin: Cap,
}

impl Job {
    /// The stderr line when `--sweep` took the half-window itself.
    fn default_note(&self) -> String {
        match self.sweep {
            Some((_, true)) => format!(
                "note: --tol defaults to STEP/2 = {} Da\n",
                extract::jnum(self.da)
            ),
            _ => String::new(),
        }
    }

    /// Half-window in Da of `mz`.
    fn tol(&self, mz: f64) -> f64 {
        self.ppm.map_or(self.da, |p| mz * p * 1e-6)
    }
}

/// `--ppm`, `--da` or `--tol`: exactly one, positive; `(ppm, da)`.
fn tolerance(p: &Parsed) -> std::result::Result<(Option<f64>, f64), String> {
    let tol = match p.get("--tol") {
        None => None,
        Some(t) => {
            let low = t.to_lowercase();
            let (num, ppm) = match (low.strip_suffix("ppm"), low.strip_suffix("da")) {
                (Some(n), _) => (n, true),
                (_, Some(n)) => (n, false),
                _ => return Err("--tol needs a unit: 10ppm or 0.2da".into()),
            };
            let v = num
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or("--tol needs a number and a unit: 10ppm or 0.2da")?;
            Some((v, ppm))
        }
    };
    match (p.num("--ppm")?, p.num("--da")?, tol) {
        (None, None, None) => Ok((None, 0.5)),
        (Some(ppm), None, None) | (None, None, Some((ppm, true))) if ppm > 0.0 => {
            Ok((Some(ppm), 0.0))
        }
        (None, Some(da), None) | (None, None, Some((da, false))) if da > 0.0 => Ok((None, da)),
        (a, b, c) if u8::from(a.is_some()) + u8::from(b.is_some()) + u8::from(c.is_some()) > 1 => {
            Err("give one of --ppm, --da, --tol".into())
        }
        _ => Err("the tolerance needs a positive number".into()),
    }
}

/// `--sweep` as `((lo, hi, step), centres)`; `--mz` and `--sweep` are one or the other.
#[allow(clippy::type_complexity)]
fn sweep(p: &Parsed) -> std::result::Result<Option<((f64, f64, f64), Vec<f64>)>, String> {
    let Some(spec) = p.get("--sweep") else {
        return Ok(None);
    };
    let centres = mzlab_core::routes_sweep::parse_sweep(spec).map_err(|e| {
        e.params
            .iter()
            .fold(e.key.to_string(), |a, (k, v)| format!("{a} {k}={v}"))
    })?;
    let n: Vec<f64> = spec
        .split(':')
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    Ok(Some(((n[0], n[1], n[2]), centres)))
}

/// `--mz`: one or more positive numbers, no repeats.
fn ions(p: &Parsed) -> std::result::Result<Vec<f64>, String> {
    let list = p.get("--mz").ok_or("trace xic needs --mz")?;
    let mut mz: Vec<f64> = Vec::new();
    for w in list.split(',') {
        let v = w
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or(format!(
                "--mz needs positive numbers separated by commas, not \"{w}\""
            ))?;
        if mz.contains(&v) {
            return Err(format!("--mz lists {v} twice"));
        }
        mz.push(v);
    }
    if mz.len() > MAX_IONS {
        return Err(format!("--mz takes at most {MAX_IONS} ions"));
    }
    Ok(mz)
}

/// `--polarity +|-`.
fn polarity(p: &extract::Parsed) -> std::result::Result<Option<i8>, String> {
    match p.get("--polarity") {
        None => Ok(None),
        Some("+") => Ok(Some(1)),
        Some("-") => Ok(Some(-1)),
        Some(_) => Err("--polarity takes + or -".into()),
    }
}

/// `--smooth 3|5`.
fn smooth(p: &Parsed) -> std::result::Result<Option<usize>, String> {
    match p.get("--smooth") {
        None => Ok(None),
        Some("3") => Ok(Some(3)),
        Some("5") => Ok(Some(5)),
        Some(_) => Err("--smooth takes 3 or 5".into()),
    }
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let Some(p) = extract::parse(
        args,
        &[
            "--mz",
            "--sweep",
            "--id",
            "--ppm",
            "--da",
            "--tol",
            "--smooth",
            "--rt",
            "--ms-level",
            "--polarity",
            "--mz-offset",
            "--rt-ref",
            "--sample",
            "--format",
            "--out",
            "--scan-type",
            "--set",
            "--background",
            "--n",
        ],
        &["--dry-run", "--ions", "--whole"],
    )?
    else {
        return Ok(Err(HELP_XIC));
    };
    let file = trace_cmd::one_file(&p, "trace xic")?;
    if p.get("--mz").is_some() == p.get("--sweep").is_some() {
        return Err("err.xic.sweep.mz".into());
    }
    let sw = sweep(&p)?;
    let given = ["--ppm", "--da", "--tol"]
        .iter()
        .any(|f| p.get(f).is_some());
    let (mz, ppm, da, sweep) = match sw {
        None => {
            let (ppm, da) = tolerance(&p)?;
            (ions(&p)?, ppm, da, None)
        }
        Some((spec, centres)) => {
            let (ppm, da) = if given {
                tolerance(&p)?
            } else {
                (None, spec.2 / 2.0)
            };
            (centres, ppm, da, Some((spec, !given)))
        }
    };
    let pol = polarity(&p)?;
    let id = p.get("--id").map(str::to_string);
    let clash = ["--sweep", "--ms-level", "--polarity", "--rt-ref"];
    if id.is_some() && (p.flag("--ions") || clash.iter().any(|f| p.get(f).is_some())) {
        return Err("--id names the scans of a channel: not with --sweep, --ms-level, --polarity, --rt-ref or --ions".into());
    }
    let ions = ions::parse_flags(&p)?;
    let bg = crate::plain::background_flag::flag(&p, ions.is_some())?;
    Ok(Ok(Job {
        thin: Cap::from_flags(&p)?,
        bg,
        ions,
        sample: p.sample(&file)?,
        win: p.window()?,
        csv: p.csv()?,
        out: p.out(),
        file,
        mz,
        ppm,
        da,
        auto: !given && sweep.is_none(),
        level: p.level()?,
        pol,
        id,
        smooth: smooth(&p)?,
        dry: p.flag("--dry-run"),
        sweep,
        off: crate::mz_offset::flag(&p)?,
        rt_ref: rtref::flag(&p)?,
    }))
}

/// Why a trace has no signal (`None` when it has some): the section holds no scan of that level and polarity, the ion is absent, or the window cut it all.
fn emptiness(a: &Answer, win: Option<(f64, f64)>) -> Result<Option<&'static str>> {
    let bad = || Error::new("error.badIndex");
    let rt_body = extract::array_body(&a.text, "rt").ok_or_else(bad)?;
    let y_body = extract::array_body(&a.text, "y").ok_or_else(bad)?;
    if rt_body.is_empty() {
        return Ok(Some("no_scans_in_section"));
    }
    let seen = |t: &str| !t.parse::<f64>().is_ok_and(|v| v == 0.0);
    if !y_body.split(',').any(seen) {
        return Ok(Some("no_signal"));
    }
    let Some((lo, hi)) = win else {
        return Ok(None);
    };
    let mut any = false;
    for (rt, y) in rt_body.split(',').zip(y_body.split(',')) {
        if rt.parse::<f64>().is_ok_and(|v| v >= lo && v <= hi) && seen(y) {
            any = true;
            break;
        }
    }
    Ok((!any).then_some("outside_window"))
}

/// The `xicplan/1` document: what the run would extract.
fn plan(j: &Job, off: &mzlab_core::mzcal::Offset) -> String {
    let num = extract::jnum;
    let list =
        j.mz.iter()
            .map(|&m| {
                format!(
                    "{{\"id\":{},\"mz\":{},\"tolerance_da\":{},\"tolerance_ppm\":{}}}",
                    extract::jstr(&format!("xic:{}", num(m))),
                    num(m),
                    if j.auto {
                        "null".to_string()
                    } else {
                        num(j.tol(m))
                    },
                    j.ppm.map_or("null".to_string(), num)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
    let name = j
        .file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let win = j.win.map_or("null".to_string(), |(l, h)| {
        format!("[{},{}]", num(l), num(h))
    });
    let sweep = j.sweep.map_or(String::new(), |((lo, hi, step), dflt)| {
        format!(
            ",\"sweep\":{{\"lo\":{},\"hi\":{},\"step\":{},\"n\":{},\"tol_default\":{dflt}}},\"matrix_bytes_per_scan\":{}",
            num(lo),
            num(hi),
            num(step),
            j.mz.len(),
            j.mz.len() * 8
        )
    });
    let channel = (j.id.as_deref()).map_or(String::new(), |id| {
        format!(",\"channel\":{}", extract::jstr(id))
    });
    let ions = j.ions.as_ref().map_or(String::new(), |i| {
        let mut o = mzlab_core::json::Out::default();
        crate::raw_xic_ions::member(&mut o, i);
        o.0
    }) + &rtref::plan_member(j.rt_ref)
        + &channel;
    format!(
        "{{\"schema\":\"xicplan/1\",\"dry_run\":true,\"file\":{},\"sample\":{},\"ms_level\":{},\"polarity\":{},\"smooth\":{},\"rt_window_min\":{win},\"format\":\"{}\",\"output\":{},\"n_traces\":{}{}{sweep}{}{}{ions},\"traces\":[{list}]}}",
        extract::jstr(&name),
        j.sample.map_or("null".to_string(), |s| s.to_string()),
        j.level,
        j.pol.map_or("null".to_string(), |p| format!("\"{}\"", if p > 0 { "+" } else { "-" })),
        j.smooth.map_or("null".to_string(), |k| k.to_string()),
        if j.csv { "csv" } else { "json" },
        j.out
            .as_ref()
            .map_or("null".to_string(), |p| extract::jstr(&p.to_string_lossy())),
        j.mz.len(),
        j.thin.plan(),
        if off.members().is_empty() { "" } else { "," },
        off.members()
    )
}

/// The documents of a run: one extraction of every ion (one call for a sweep), each with its evidence, then the one document, the set or the wide CSV.
/// The ppm window of the run: the one asked; with none, that of the file (said on stderr), `None` for Da.
fn window(j: &Job, s: &mut extract::Sample) -> Result<Option<f64>> {
    if !j.auto {
        return Ok(j.ppm);
    }
    let level = (j.id.as_deref().and_then(|c| c.strip_prefix("dd:")))
        .and_then(|l| l.parse().ok())
        .unwrap_or(j.level);
    let ppm = mzlab_core::peakwidth::file_ppm(&mut s.routes.idx, level)?;
    let (v, unit) = ppm.map_or((j.da, "Da"), |q| (q, "ppm"));
    s.note += &format!(
        "note: no window given: ±{} {unit}, from the resolution of the file\n",
        extract::jnum(v)
    );
    Ok(ppm)
}

fn run(j: &Job, tmp: &std::path::Path) -> Result<(String, String)> {
    let mut s = extract::open_sample(&j.file, j.sample, tmp)?;
    s.note += &j.default_note();
    let off = j.off.resolve(&mut s.routes.idx, j.pol)?;
    s.note += &crate::mz_offset::lines(&s.name, &off);
    s.routes.mz_off = off.da;
    let ppm = window(j, &mut s)?;
    let tol = |m: f64| ppm.map_or(j.da, |q| m * q * 1e-6);
    let shift = rtref::measure(&mut s, j.rt_ref.map(|r| (r, tol(r.mz))), j.level, j.pol)?;
    s.routes.pol = j.pol;
    let both = j.id.is_none() && s.routes.mixes_polarities(j.level)?;
    if both {
        s.note += &format!(
            "warning: {}: positive and negative scans take turns, and each trace has the points of both: add --polarity + or -\n",
            s.name
        );
    }
    let mut answers = Vec::new();
    let tols: Vec<f64> = j.mz.iter().map(|&m| tol(m)).collect();
    // `--sweep` is one call for the whole matrix (`Routes::xic_sweep`); a list is one extraction per ion, as the page asks them (the sweep is not
    // faster per call in-process, so a list does not pay its memory check)
    let mut found = if j.sweep.is_some() {
        let v = trace_cmd::xic_answers(&mut s, &j.mz, &tols, j.level, j.pol, j.smooth)?;
        // the CLI exits after assembling this output, so free the sweep matrix before building documents
        s.routes.forget_sweep();
        v
    } else {
        let mut v = Vec::with_capacity(j.mz.len());
        for (&mz, &tol) in j.mz.iter().zip(&tols) {
            v.push(match &j.id {
                Some(id) => trace_cmd::xic_of_channel(&mut s, id, mz, tol, j.smooth)?,
                None => trace_cmd::xic_answer(&mut s, mz, tol, j.level, j.pol, j.smooth)?,
            });
        }
        v
    }
    .into_iter();
    let asked = match &j.ions {
        Some(i) => Some(ions::ask(
            &mut s, &j.mz, &tols, j.level, j.pol, j.smooth, i,
        )?),
        None => None,
    };
    let split = asked.as_ref().map(|(t, _)| ions::split(t)).transpose()?;
    if let Some(sp) = &split {
        s.note += &ions::note(sp);
    }
    for &mz in &j.mz {
        let id = format!("xic:{}", extract::jnum(mz));
        let a = found.next().ok_or(Error::new("error.badIndex"))?;
        let mut a = rtref::apply(shift.as_ref(), a);
        if both {
            a.evidence += ",\"both_polarities\":true";
        }
        if let Some(p) = ppm {
            a.evidence += &format!(",\"tolerance_ppm\":{}", extract::jnum(p));
        }
        if !off.members().is_empty() {
            a.evidence += &format!(",{}", off.members());
        }
        if let (Some(sp), Some((_, log))) = (&split, &asked) {
            a.evidence += &ions::evidence(sp, log);
        }
        if let Some(why) = emptiness(&a, j.win)? {
            a.evidence += &format!(",\"empty\":true,\"empty_reason\":\"{why}\"");
            s.note += &format!(
                "note: xic:{} is empty ({}); exit 0, the trace is all zero or absent\n",
                extract::jnum(mz),
                why.replace('_', " ")
            );
            // a systematic shift of the m/z axis looks like an absent ion: name the flag that measures and corrects it
            if off.is_silent() {
                s.note += &format!("hint: {}\n", crate::mz_offset::SHIFT_HINT);
            }
        }
        let a = crate::plain::background_flag::answer(a, j.bg.as_ref(), &id, &mut s.note)?;
        answers.push((mz, a));
    }
    let (text, thinned) = doc::assemble(j, &s, answers, split.as_ref())?;
    Ok((text, s.note.clone() + &thinned))
}

pub fn xic(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if j.dry {
        // the plan is what the run would do: the file must exist (exit 4), nothing is read from it
        if let Err(e) = std::fs::metadata(&j.file) {
            return Outcome::fail_error(
                &Error::new("err.flow.io").with("detail", format!("{}: {e}", j.file.display())),
            );
        }
        // an `auto` offset is the one thing the plan reads data for: its evidence is part of what the run would do
        let planned = match j.off {
            Spec::Auto { .. } | Spec::Polar { .. } => extract::with_tmp("xic", |tmp| {
                let mut s = extract::open_sample(&j.file, j.sample, tmp)?;
                let off = j.off.resolve(&mut s.routes.idx, j.pol)?;
                let note = crate::mz_offset::lines(&s.name, &off);
                Ok((off, note))
            }),
            Spec::Fixed(da) => Ok((Offset::fixed(da), String::new())),
            Spec::Zero => Ok((Offset::default(), String::new())),
        };
        return trace_cmd::finish(
            planned.map(|(off, note)| (plan(&j, &off), j.default_note() + &note)),
            &j.out,
        );
    }
    let mut o = trace_cmd::finish(extract::with_tmp("xic", |tmp| run(&j, tmp)), &j.out);
    // the refusal of the matrix is a data limit (1) and has a way out; a memory refusal of the index build keeps the code of its key
    let swept = o.error.as_ref().is_some_and(|f| {
        f.key == "error.memoryBudget"
            && f.params.iter().any(|(k, v)| k == "fase" && v == "xicSweep")
    });
    if swept {
        o.code = crate::exit::DATA;
        return o.with_hint(
            "sweep a narrower LO:HI or a larger STEP, or split the sweep in several calls",
        );
    }
    o
}

#[cfg(test)]
#[path = "trace_xic_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "trace_xic_sweep_tests.rs"]
mod sweep_tests;

#[cfg(test)]
#[path = "trace_xic_rtref_tests.rs"]
mod rtref_tests;

#[cfg(test)]
#[path = "trace_xic_channel_tests.rs"]
mod channel_tests;

#[cfg(test)]
#[path = "trace_xic_thin_tests.rs"]
mod thin_tests;

//! `mzlab-cli dad subtract|spectrum|trace|ms-at|delay|peaks|purity`: the DAD / PDA matrix of a file for agents, the same engine routes as the site and the app (`itemroutes`,
//! `wiff::dad_ops`). Every answer is JSON on stdout with stable keys; progress and errors go to stderr; with `--json` an error is also an `error/1` on stdout.
//! Exit codes: 0 done, 1 data error (no DAD, nothing overlaps, no scan or peak found), 2 usage, 4 a file that is missing, 5 a `--sample` the file does not have.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use mzlab_core::itemroutes::{pda_sub_args, pda_subtract_data, PdaView};
use mzlab_core::mzmlhead::{in_counts, Mzml};
use mzlab_core::pdapeaks::MsOpts;
use mzlab_core::routes::Query;
use mzlab_core::wiff::dad::DadData;
use mzlab_core::wiff::dad_peaks::PeakOpts;

use crate::dad_ms::with_ms;
use crate::dad_msat::{delay_evidence, has_peaks, nearest};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli dad: the optical (DAD / PDA) matrix of a file as JSON, for agents.

usage: mzlab-cli dad subtract A B [--view report|map|spectrum|trace] [--scale none|max|tic|fit|FACTOR] [--shift MIN|auto] [--rt T0[,T1]] [--nm N0[,N1]]
       mzlab-cli dad spectrum FILE --rt T0[,T1] [--minus B [--scale S] [--shift MIN|auto]]
       mzlab-cli dad trace FILE --nm N0[,N1] [--minus B [--scale S] [--shift MIN|auto]] [--format json|csv]
       mzlab-cli dad ms-at FILE --rt T [--offset MIN] [--level N]
       mzlab-cli dad delay FILE
       mzlab-cli dad peaks FILE [--nm N0[,N1]] [--top N] [--offset MIN|auto] [--level N] [--format json|csv]
       mzlab-cli dad purity FILE --rt START,END [--nm N0,N1] [--set min_rel=F,threshold_deg=D,noise_factor=K]

  --shift auto  estimate the shift of B from the two total traces (cross-correlation, refined below one step); the answer's `sub.align` gives it with its
              correlation, search range and window, and stderr logs it. A number is minutes: B is read at t - shift (positive moves B later)
  subtract    A minus B: B is interpolated onto the grid of A, what B does not cover is dropped; the answer's `sub` says every step (ranges, steps, rows and
              columns kept, shift, scale, warnings). The default view is the report alone; map, spectrum and trace add the data of the difference
  spectrum    the UV spectrum (absorbance against nm) at the retention time(s) --rt; with --minus, of the difference
  trace       the UV trace (absorbance against minutes) at the wavelength(s) --nm; with --minus, of the difference
  ms-at       the spectrum of the MS scan nearest to the UV time + --offset (minutes, signed, default 0) and the TIC; `scan_rt`, `gap_min`, `ms_range` and
              `warnings` say which scan was taken; an empty spectrum or a time outside the scans is exit 1, never an empty answer
  delay       the offset the engine estimates by matching the UV peaks with the TIC (`delay`, `peaks`, `corr`): evidence to accept or not, never applied here
              (`file convert --dad-delay auto|MIN` applies it at conversion); too few matching peaks, or traces too short to compare, is exit 1
  peaks       the peaks of the UV trace (total, or the band --nm) with their lambda-max (the apex spectrum less the rows at the peak's edges) and, for each, the
              --top (default 5) strongest ions of the MS scan nearest to its time + the DAD-MS delay: --offset auto (default) is the engine's estimate, logged on
              stderr and kept in `offset`, a number is minutes; `rt_ms`, `scan_rt`, `gap_min` and `warnings` say which scan was taken; csv has a row per ion
  purity      UV peak purity (dad-purity/1): each spectrum of the peak START..END (minutes; its edges are the baseline, a straight line in time) against
              the apex spectrum over --nm (default all): cosine, angle and the threshold angle of each point (noise_factor x the angle noise alone gives,
              or threshold_deg), the points over it and the least similarity. min_rel (default 0.1): the least height compared, a share of the apex
  --sample ID the sample of a file with several (.wiff); --minus-sample ID the same for B
  --format F  trace: json (default) or csv with the header rt_min,intensity, the input of every `peak` command (a difference: its rows too); peaks: a row per ion
  --json      accepted; every answer is JSON, and an error is also an error/1 document on stdout
  --out PATH  write there instead of the standard output
exit codes: 0 done, 1 data error (no DAD, nothing overlaps, no scan or peak found), 2 usage, 4 a file missing or unreadable, 5 a sample id the file does not have";

struct Req {
    verb: String,
    files: Vec<PathBuf>,
    sample: Option<u32>,
    minus_sample: Option<u32>,
    minus: Option<PathBuf>,
    view: String,
    scale: String,
    shift: f64,
    auto: bool,
    rt: Option<(f64, f64)>,
    nm: Option<(f64, f64)>,
    offset: f64,
    offset_auto: bool,
    offset_given: bool,
    top: usize,
    level: u8,
    csv: bool,
    json: bool,
    out: Option<PathBuf>,
    /// `--set` of `dad purity` as the JSON object of the engine.
    set: String,
}

fn pair(v: &str, what: &str) -> std::result::Result<(f64, f64), String> {
    let num = |x: &str| x.parse::<f64>().ok().filter(|x| x.is_finite());
    let (a, b) = v.split_once(',').unwrap_or((v, v));
    Ok((
        num(a).ok_or(format!("{what} needs numbers"))?,
        num(b).ok_or(format!("{what} needs numbers"))?,
    ))
}

/// A number of minutes (or any finite float) given to `--shift` and `--offset`.
fn minutes(v: String, what: &str) -> std::result::Result<f64, String> {
    v.parse()
        .ok()
        .filter(|x: &f64| x.is_finite())
        .ok_or(format!("{what} needs minutes"))
}

fn sample_id(v: String, what: &str) -> std::result::Result<u32, String> {
    v.parse().map_err(|_| format!("{what} needs a sample id"))
}

/// One option and its value into `r`; `Ok(false)` for `--help`.
fn option(
    r: &mut Req,
    a: &str,
    it: &mut impl Iterator<Item = String>,
) -> std::result::Result<bool, String> {
    let mut val = |what: &str| it.next().ok_or(format!("{what} needs a value"));
    match a {
        "--help" | "-h" => return Ok(false),
        "--json" => r.json = true,
        "--out" => r.out = Some(PathBuf::from(val("--out")?)),
        "--minus" => r.minus = Some(PathBuf::from(val("--minus")?)),
        "--view" => r.view = val("--view")?,
        "--format" => {
            r.csv = match val("--format")?.as_str() {
                "json" => false,
                "csv" => true,
                _ => return Err("--format needs json or csv".into()),
            }
        }
        "--scale" => r.scale = val("--scale")?,
        "--shift" => {
            let v = val("--shift")?;
            r.auto = v == "auto";
            r.shift = if r.auto { 0.0 } else { minutes(v, "--shift")? };
        }
        "--offset" => {
            let v = val("--offset")?;
            r.offset_auto = v == "auto";
            r.offset_given = true;
            r.offset = if r.offset_auto {
                0.0
            } else {
                minutes(v, "--offset")?
            };
        }
        "--top" => {
            r.top = val("--top")?
                .parse()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("--top needs a number above 0")?
        }
        "--level" => {
            r.level = val("--level")?
                .parse()
                .map_err(|_| "--level needs a number")?
        }
        "--rt" => r.rt = Some(pair(&val("--rt")?, "--rt")?),
        "--set" => r.set = set_json(&r.set, &val("--set")?)?,
        "--nm" => r.nm = Some(pair(&val("--nm")?, "--nm")?),
        "--sample" => r.sample = Some(sample_id(val("--sample")?, "--sample")?),
        "--minus-sample" => {
            r.minus_sample = Some(sample_id(val("--minus-sample")?, "--minus-sample")?)
        }
        o if o.starts_with("--") => return Err(format!("unknown option {o}")),
        _ => r.files.push(PathBuf::from(a)),
    }
    Ok(true)
}

/// The checks that need the whole command line: the verb, the number of files, and the options that belong to one verb only.
fn check(r: &mut Req) -> std::result::Result<(), String> {
    if ![
        "subtract", "spectrum", "trace", "ms-at", "delay", "peaks", "purity",
    ]
    .contains(&r.verb.as_str())
    {
        return Err(format!("unknown dad verb {}", r.verb));
    }
    let want = if r.verb == "subtract" { 2 } else { 1 };
    if r.files.len() != want {
        return Err(format!(
            "dad {} takes {want} file{}",
            r.verb,
            if want == 1 { "" } else { "s" }
        ));
    }
    if r.verb == "subtract" {
        r.minus = r.files.pop();
    }
    if r.csv && !["trace", "peaks"].contains(&r.verb.as_str()) {
        return Err("--format is for dad trace and dad peaks".into());
    }
    if r.offset_auto && r.verb != "peaks" {
        return Err("--offset auto is for dad peaks".into());
    }
    if r.verb != "subtract" && r.view != "report" {
        return Err("--view is for dad subtract".into());
    }
    if !r.set.is_empty() && r.verb != "purity" {
        return Err("--set is for dad purity".into());
    }
    if r.verb == "purity" && r.rt.is_none_or(|(a, b)| a == b) {
        return Err("dad purity needs --rt START,END".into());
    }
    if r.minus.is_some() && !["subtract", "spectrum", "trace"].contains(&r.verb.as_str()) {
        return Err("--minus is for spectrum and trace".into());
    }
    Ok(())
}

fn parse(args: Vec<String>) -> std::result::Result<Option<Req>, String> {
    let mut it = args.into_iter();
    let verb = it
        .next()
        .ok_or("dad needs a verb: subtract, spectrum, trace, ms-at, delay, peaks or purity")?;
    if verb == "--help" || verb == "-h" {
        return Ok(None);
    }
    let mut r = Req {
        verb,
        files: vec![],
        sample: None,
        minus_sample: None,
        minus: None,
        view: "report".into(),
        scale: "none".into(),
        shift: 0.0,
        auto: false,
        rt: None,
        nm: None,
        offset: 0.0,
        offset_auto: false,
        offset_given: false,
        top: 5,
        level: 1,
        csv: false,
        json: false,
        out: None,
        set: String::new(),
    };
    while let Some(a) = it.next() {
        if !option(&mut r, &a, &mut it)? {
            return Ok(None);
        }
    }
    check(&mut r)?;
    Ok(Some(r))
}

pub(crate) fn idx_err(e: std::io::Error) -> Error {
    Error::new("err.file.index").with("detail", e)
}

/// The position of the sample `sample` (none: the first) among `ids`; `err.sample.unknown` (exit 5) naming the ids the file has when it is not there.
pub(crate) fn sample_at(ids: &[u32], sample: Option<u32>) -> Result<usize> {
    let Some(id) = sample else { return Ok(0) };
    mzlab_core::readers::selection::resolve(ids, &[id])?;
    Ok(ids.iter().position(|&s| s == id).unwrap_or(0))
}

/// `err.session.fileNotFound` (exit 4) for an input that is not there, before any reader tries to open it.
fn exists(file: &Path) -> Result<()> {
    if file.exists() {
        return Ok(());
    }
    Err(Error::new("err.session.fileNotFound").with("name", file.display()))
}

/// The DAD matrix of `file`: an mzML through the engine's own read, any other file through its reader, the same matrix the site and the app serve.
pub(crate) fn dad_of(file: &Path, sample: Option<u32>) -> Result<Arc<DadData>> {
    Ok(dad_scaled(file, sample)?.0)
}

/// [`dad_of`], and whether its intensities are counts of a scale the file does not give, which is also said on stderr.
fn dad_scaled(file: &Path, sample: Option<u32>) -> Result<(Arc<DadData>, bool)> {
    if file.to_string_lossy().to_lowercase().ends_with(".mzml") {
        let f = File::open(file).map_err(idx_err)?;
        let size = f.metadata().map_err(idx_err)?.len();
        let mut m = Mzml::new(f, size);
        // the engine does not decode Numpress and zstd arrays: a file without a matrix there is asked to its reader too
        let d = match m.dad()? {
            Some(d) => d,
            None => reader_dad(file, sample).map_err(|_| Error::new("err.pda.none"))?,
        };
        crate::said::uv_counts(m.uv_unknown);
        return Ok((Arc::new(d), m.uv_unknown));
    }
    Ok((Arc::new(reader_dad(file, sample)?), false))
}

/// The DAD matrix of `file` as its reader gives it.
fn reader_dad(file: &Path, sample: Option<u32>) -> Result<DadData> {
    let mut l = crate::lock_mass_opt::open(
        crate::flow_set::file_set(file)?,
        &mzlab_core::readers::Limits::desktop(),
    )?;
    let ids: Vec<u32> = l.samples().iter().map(|s| s.id).collect();
    let k = sample_at(&ids, sample)?;
    l.dad_data(k)?.ok_or_else(|| Error::new("err.pda.none"))
}

/// `dad peaks`: the optical matrix of the file, then the engine route with the MS side of the same file.
fn peaks_answer(c: &Req) -> Result<String> {
    let da = dad_of(&c.files[0], c.sample)?;
    let po = PeakOpts {
        nm: c.nm,
        ..PeakOpts::default()
    };
    let offset = (!c.offset_auto && c.offset_given).then_some(c.offset);
    let mo = MsOpts {
        level: c.level,
        top: c.top,
        offset,
    };
    with_ms(&c.files[0], c.sample, &mut |s| s.peaks(&da, &po, &mo))
}

/// What a `subtract`, `spectrum` or `trace` is asked for: the view and its window (`--rt` for a spectrum, `--nm` for a trace); `report` is the report alone.
fn sub_view(c: &Req) -> Result<(&'static str, f64, f64)> {
    let window = |p: Option<(f64, f64)>, what: &str| {
        p.ok_or_else(|| Error::new("err.pda.window").with("need", what))
    };
    Ok(match (c.verb.as_str(), c.view.as_str()) {
        ("spectrum", _) | ("subtract", "spectrum") => {
            let (x, y) = window(c.rt, "--rt")?;
            ("spectrum", x, y)
        }
        ("trace", _) | ("subtract", "trace") => {
            let (x, y) = window(c.nm, "--nm")?;
            ("trace", x, y)
        }
        (_, "map") => ("map", 0.0, 0.0),
        _ => ("report", 0.0, 0.0),
    })
}

/// The shift `--shift auto` found, on stderr: the answer's `sub.align` carries the same numbers.
fn shift_note(a: &DadData, b: &DadData, o: &mzlab_core::wiff::dad_ops::SubOpts) -> String {
    let f = mzlab_core::wiff::dad_align::dad_align(a, b, o.focus);
    let warn = if f.warnings.is_empty() {
        String::new()
    } else {
        format!(" [{}]", f.warnings.join(", "))
    };
    format!("dad: shift auto = {:.4} min (correlation {:.3}, {:.3} with no shift; {} {} .. {} min){warn}\n", f.shift_min, f.corr, f.corr_at_zero, f.basis, f.window_min.0, f.window_min.1)
}

/// The answer; what goes to stderr (the shift found by `--shift auto`) is appended to `notes`.
fn run_req(c: &Req, notes: &mut String) -> Result<String> {
    let a = &c.files[0];
    for f in c.files.iter().chain(c.minus.iter()) {
        exists(f)?;
    }
    match c.verb.as_str() {
        "subtract" | "spectrum" | "trace" => {
            let (da, counts) = dad_scaled(a, c.sample)?;
            let named = |t: String| if counts { in_counts(t) } else { t };
            let view = sub_view(c)?;
            let Some(b) = &c.minus else {
                return match view.0 {
                    "spectrum" => mzlab_core::wiff::dad_uv::dad_spectrum_json(&da, view.1, view.2),
                    _ => mzlab_core::wiff::dad_uv::dad_wavelength_json(&da, view.1, view.2),
                }
                .map(named)
                .ok_or_else(|| Error::new("err.pda.none"));
            };
            let db = dad_of(b, c.minus_sample)?;
            let (o, pv) = pda_sub_args(
                if view.0 == "report" { "map" } else { view.0 },
                view.1,
                view.2,
                &c.scale,
                c.shift,
                c.auto,
            )?;
            if o.auto_shift {
                *notes += &shift_note(&da, &db, &o);
            }
            if view.0 == "report" {
                let (_, rep) = mzlab_core::wiff::dad_ops::dad_subtract(&da, &db, &o)?;
                return Ok(format!("{{\"sub\":{}}}", rep.to_json()));
            }
            debug_assert!(matches!(
                pv,
                PdaView::Map | PdaView::Spectrum(..) | PdaView::Wavelength(..)
            ));
            pda_subtract_data(&da, &db, &o, pv).map(named)
        }
        "ms-at" => {
            let window = |p: Option<(f64, f64)>, what: &str| {
                p.ok_or_else(|| Error::new("err.pda.window").with("need", what))
            };
            let (t, _) = window(c.rt, "--rt")?;
            let ms = t + c.offset;
            let tic = Query::parse(&format!("kind=tic&level={}", c.level));
            with_ms(a, c.sample, &mut |s| {
                // a window of one instant holds no scan unless its time is exactly the asked one: take the scan nearest to it and say which
                let pick = nearest(&s.scan_times(c.level)?, ms, c.level)?;
                let spec = Query::parse(&format!("rt0={0}&rt1={0}&level={1}", pick.rt, c.level));
                let spectrum = s.spectrum(&spec)?;
                has_peaks(&spectrum, &pick, c.level)?;
                let warn: Vec<String> = pick.warnings.iter().map(|w| format!("\"{w}\"")).collect();
                Ok(format!(
                    "{{\"rt_uv\":{t},\"rt_ms\":{ms},\"offset_min\":{},\"level\":{},\"ms_file\":{},\"scan_rt\":{},\"gap_min\":{},\"ms_range\":[{},{}],\"warnings\":[{}],\"spectrum\":{spectrum},\"tic\":{}}}",
                    c.offset,
                    c.level,
                    json_str(&a.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())),
                    pick.rt,
                    pick.gap,
                    pick.range.0,
                    pick.range.1,
                    warn.join(","),
                    s.tic(&tic)?
                ))
            })
        }
        "peaks" => peaks_answer(c),
        "purity" => purity_answer(a, c),
        _ => with_ms(a, c.sample, &mut |s| delay_evidence(s.delay()?, s.has_uv())),
    }
}

/// `dad purity`: the `dad-purity/1` of the peak `--rt` over `--nm` (every wavelength when not given).
fn purity_answer(a: &Path, c: &Req) -> Result<String> {
    let ((rt0, rt1), (nm0, nm1)) = (
        c.rt.unwrap_or_default(),
        c.nm.unwrap_or((f64::NAN, f64::NAN)),
    );
    let ask = mzlab_core::wiff::dad_purity::Ask {
        rt0,
        rt1,
        nm0,
        nm1,
        set: c.set.clone(),
    };
    mzlab_core::wiff::dad_purity::purity_json(&*dad_of(a, c.sample)?, &ask)
}

/// `--set a=1,b=2` added to the JSON object `have` (`{..}` or empty); the engine refuses a name or a value it does not take.
fn set_json(have: &str, v: &str) -> std::result::Result<String, String> {
    let mut o = mzlab_core::json::Out::default();
    o.raw(have.strip_suffix('}').unwrap_or("{"));
    for item in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (k, x) = item
            .split_once('=')
            .ok_or(format!("--set needs NAME=VALUE: {item}"))?;
        let x: f64 = x
            .parse()
            .ok()
            .filter(|x: &f64| x.is_finite())
            .ok_or(format!("--set {k} needs a number"))?;
        o.raw(if o.0.len() > 1 { "," } else { "" })
            .str(k)
            .raw(":")
            .num(x);
    }
    Ok(o.raw("}").0.clone())
}

fn json_str(s: &str) -> String {
    let mut o = mzlab_core::json::Out::default();
    o.str(s);
    o.0
}

/// The `rt_min,intensity` table of a trace answer (`{"rt":[..],"y":[..],..}`, plain or of a difference): the tokens are the engine's own, as `trace chrom` prints them.
fn trace_csv(text: &str) -> Result<String> {
    let bad = || crate::error_text::answer_error("trace answer");
    let x = crate::extract::tokens(text, "rt").ok_or_else(bad)?;
    let y = crate::extract::tokens(text, "y").ok_or_else(bad)?;
    Ok(crate::extract::points_csv(
        "rt_min",
        "intensity",
        &crate::extract::pairs(&x, &y, None),
    ))
}

/// The files read as their first sample because no option says which: one hint each (stderr).
fn first_samples(c: &Req) -> String {
    let cmd = format!("dad {}", c.verb);
    let which = [("--sample", c.sample), ("--minus-sample", c.minus_sample)];
    let asked = c.files.iter().chain(c.minus.iter()).zip(which);
    asked
        .filter(|(_, (_, sample))| sample.is_none())
        .map(|(f, (option, _))| {
            crate::sample_select::members::first_hint(f, &cmd).replace("--sample", option)
        })
        .collect()
}

pub fn run(args: Vec<String>) -> Outcome {
    if let [verb, rest @ ..] = args.as_slice()
        && crate::cmd::wants_help(rest)
    {
        let text = crate::cmd::verb_help::of(HELP, &format!("dad {verb}"));
        return Outcome::ok(format!("{text}\n").into_bytes());
    }
    let c = match parse(args) {
        Ok(Some(c)) => c,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let mut notes = String::new();
    let answer = run_req(&c, &mut notes).and_then(|t| {
        if c.verb == "peaks" {
            notes += &crate::dad_msat::offset_note(&t);
        }
        if c.verb == "delay" {
            notes += &crate::dad_msat::delay_note(&t);
        }
        match (c.csv, c.verb.as_str()) {
            (true, "peaks") => crate::dad_msat::peaks_csv(&t),
            (true, _) => trace_csv(&t),
            _ => Ok(t + "\n"),
        }
    });
    match answer {
        Ok(t) => {
            let mut o = crate::emit(t, &c.out);
            o.stderr += &notes;
            o.stderr += &first_samples(&c);
            o
        }
        Err(e) => {
            let mut o = Outcome::fail_error(&e).with_hint(match e.key {
            "err.sample.unknown" => "list the samples with `mzlab-cli sample list FILE --json`",
            "err.session.fileNotFound" => "check the path",
            "err.dad.delayNoPeaks" => "no delay can be trusted here: give the lag in minutes yourself, `dad ms-at FILE --rt T --offset MIN` or `dad peaks FILE --offset MIN`",
            _ => "see mzlab-cli dad --help",
        });
            // the first sample can lack what another one has
            if e.key == "err.pda.none" {
                o.stderr += &first_samples(&c);
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "dad_tests.rs"]
mod tests;

//! `mzlab-cli trace chrom`: any trace of a file as `trace/1` JSON or a `rt_min,intensity` CSV (what `peak-*` read). `chrom` serves every channel `file channels`
//! lists (TIC, BPC, scan types, SRM/SIM transitions, UV, analog) with the answers of the page's `api/chrom` and `api/mrm`; `trace xic` (trace_xic.rs) is `api/xic`.
//! The number tokens are the route's own, so the points are the bytes the site draws.

#[path = "trace_cap.rs"]
pub(crate) mod cap;

use std::path::PathBuf;

use mzlab_core::channels::{Famiglia, Source};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed, Sample};
use crate::Outcome;
use cap::Cap;

#[path = "trace_render.rs"]
mod render;
pub(crate) use render::{render_named, render_thin, Thinning};

pub const HELP_CHROM: &str = "mzlab-cli trace chrom: the trace of a channel of a file as JSON (trace/1) or CSV (rt_min,intensity).

usage: mzlab-cli trace chrom FILE --id ID [--sample ID] [--rt A,B] [--n N | --whole] [--background SPEC] [--with-mz] [--format json|csv] [--out PATH]

  FILE        an mzML, or any single file the app reads (.raw, mzXML, .wiff, ...)
  --id ID     a channel `file channels` lists: tic, bpc, ms:<key>, dd:<level>, srm:<q1>><q3>[@ce], uv:twc, uv:<nm>±<bw>, an:<i>; uv:auto answers the XWC band
              proposed from the DAD matrix (uvband/1) instead of a trace; an id the file does not have: exit 5
  --sample ID the sample of a file with several (.wiff); default the first, the others are named on the standard error
  --rt A,B    keep the points with A <= rt <= B (minutes); for uv:auto the window the band is proposed in
  --n N       at most about 2N points: the lowest and the highest of N equal intervals, after --rt (the analog route's own reduction);
              default N = 2000 for the JSON answer (a trace of up to 4000 points stays whole); the CSV, the input of the `peak` commands, stays whole; the evidence logs it (thinning: points kept and dropped, cap default)
  --whole     every point, no cap (the answer can be large: an SRM channel of 20000 points is about 250 KB); not with --n
  --format F  json (default) or csv with the header rt_min,intensity, the input of every `peak` command
  --background SPEC  background of the Data view taken off the whole trace before --rt: auto[:w=MIN,zd=MIN] | poly[:order=N,below=PCT,tol=T] | arpls[:lam=L,ratio=R] | mean:A-B | median:A-B | line:A-B,C-D; not for uv:auto
  --with-mz   bpc only: add the m/z of the base peak of every point (`mz` array beside `y`, `null` where a scan has no peak; CSV: a third column `mz`), cut and thinned with the points
  --out PATH  write there instead of the standard output

Many traces or files: `peak table FILE... --auto` (every channel of every file, one call), `peak table --traces A.json --traces B.json --auto`
(the trace xic answers of many files) or the Flow step chrom.transitions (a target list of SIM ions / SRM transitions with S/N); never one call per trace.";

/// A trace the way a route gives it, plus what produced it.
pub(crate) struct Answer {
    /// `{"rt":[..],"y":[..]}` (or the band of `uv:auto`).
    pub(crate) text: String,
    pub(crate) y_unit: String,
    /// The members of `evidence`, no braces.
    pub(crate) evidence: String,
    pub(crate) schema: &'static str,
}

pub(crate) fn tail(file: &str, s: &Sample) -> String {
    let sample = s.sample.map_or("null".to_string(), |i| i.to_string());
    format!("\"file\":{},\"sample\":{sample}", extract::jstr(file))
}

fn rounded_trace(t: &[f64], y: &[f64]) -> String {
    let mut o = Out::default();
    o.raw("{\"rt\":")
        .rounded(t, 4)
        .raw(",\"y\":")
        .levels(y)
        .raw("}");
    o.0
}

fn family_ev(source: &str, id: &str, extra: &str) -> String {
    format!(
        "\"source\":{},\"channel\":{}{extra}",
        extract::jstr(source),
        extract::jstr(id)
    )
}

/// A UV or analog channel (`uv:*`, `an:*`): its trace from the mzML, or the band `uv:auto` proposes. Every point: the cap `thin` comes after `--rt`.
fn uv_answer(s: &mut Sample, id: &str, thin: Cap, win: Option<(f64, f64)>) -> Result<Answer> {
    // Only matrix reads use the original file. TWC and analog offsets address the shell.
    use mzlab_core::channels_uv::{read_id, Reading};
    let m = match read_id(id) {
        Some(Reading::Nm(..) | Reading::Auto) => s.optical.as_mut().unwrap_or(&mut s.mzml),
        _ => &mut s.mzml,
    };
    if id == "uv:auto" {
        let text = match win {
            Some((a, b)) => mzlab_core::channels_uv::spettro(m, id, a, b)?,
            None => mzlab_core::channels_uv::trace(m, &s.chroms, id, 0)?,
        };
        return Ok(Answer {
            text,
            y_unit: String::new(),
            evidence: family_ev("mzml:uv", id, ""),
            schema: "uvband/1",
        });
    }
    let text = mzlab_core::channels_uv::trace(m, &s.chroms, id, 0)?;
    // the analog route names its unit (bar, psi, ...); a UV trace is in mAU
    let y_unit = mzlab_core::json::parse(text.as_bytes())
        .ok()
        .and_then(|v| v.get("unit").and_then(|u| u.str().map(String::from)))
        .unwrap_or_else(|| {
            if id.starts_with("an:") {
                "counts".into()
            } else {
                "mAU".into()
            }
        });
    let y_unit = if id.starts_with("uv:") && unknown_uv(s)? {
        crate::said::uv_counts(true);
        "counts".into()
    } else {
        y_unit
    };
    let cap = thin
        .n()
        .map(|n| format!(",\"max_points_per_extreme\":{n}"))
        .unwrap_or_default();
    Ok(Answer {
        text,
        y_unit,
        evidence: family_ev("mzml:uv-analog", id, &cap),
        schema: "trace/1",
    })
}

/// Whether the optical spectra of the file are counts of a scale it does not give.
fn unknown_uv(s: &mut Sample) -> Result<bool> {
    match s.chroms.iter().find(|c| c.sums_spectra()) {
        Some(c) => s.mzml.uv_counts(c),
        None => Ok(false),
    }
}

/// mzML uses detector counts when the source declared no specific unit.
fn trace_unit(unit: &str) -> &str {
    match unit.trim() {
        "" | "number of detector counts" => "counts",
        u => u,
    }
}

/// The sum of the SRM traces by time (what `file channels` calls `tic` for a file with no TIC of its own).
fn srm_sum(s: &mut Sample) -> Result<(Vec<f64>, Vec<f64>, String)> {
    let mut pts: Vec<(f64, f64)> = Vec::new();
    let mut common = None;
    for ch in s.chroms.iter().filter(|x| x.kind == "srm") {
        let (t, y, unit) = s.mzml.chromatogram_with_unit(ch)?;
        let unit = trace_unit(&unit);
        match &common {
            None => common = Some(unit.to_string()),
            Some(u) if u != unit => common = Some("mixed".to_string()),
            _ => {}
        }
        pts.extend(t.into_iter().zip(y));
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut sum: Vec<(f64, f64)> = Vec::new();
    for (t, y) in pts {
        match sum.last_mut() {
            Some(l) if l.0 == t => l.1 += y,
            _ => sum.push((t, y)),
        }
    }
    let (t, y) = sum.into_iter().unzip();
    Ok((t, y, common.unwrap_or_else(|| "counts".into())))
}

/// The trace of channel `id`: the route of the page for scan channels, the chromatogram of the mzML for transitions, UV and analog channels.
/// The tokens of the `mz` array of a `--with-mz` answer; a channel without one (a stored chromatogram, a UV trace) is a usage error, never an empty column.
fn base_peak_mz(a: &Answer) -> Result<Vec<String>> {
    match extract::tokens(&a.text, "mz") {
        Some(t) => Ok(t.into_iter().map(str::to_string).collect()),
        None => Err(Error::new("err.cli.usage").with(
            "message",
            "--with-mz needs the bpc channel of a file with scans".to_string(),
        )),
    }
}

fn chrom_answer(
    s: &mut Sample,
    id: &str,
    thin: Cap,
    win: Option<(f64, f64)>,
    with_mz: bool,
) -> Result<Answer> {
    if mzlab_core::channels_uv::read_id(id).is_some() {
        return uv_answer(s, id, thin, win);
    }
    let channels = s.routes.canali();
    let unknown = || channels.unknown(id);
    let c = channels.v[channels.find(id).ok_or_else(unknown)?].clone();
    let meta = format!(
        ",\"family\":{},\"label\":{},\"ms_level\":{},\"polarity\":{}",
        extract::jstr(c.famiglia.name()),
        extract::jstr(&c.label),
        c.livello,
        c.pol
    );
    match (c.famiglia, &c.source) {
        (_, Source::Cromatogramma(i)) => {
            let ch = s
                .chroms
                .iter()
                .find(|x| x.index as i64 == *i)
                .ok_or_else(unknown)?;
            let (t, y, unit) = s.mzml.chromatogram_with_unit(ch)?;
            Ok(Answer {
                text: rounded_trace(&t, &y),
                y_unit: trace_unit(&unit).to_string(),
                evidence: family_ev("mzml:chromatogram", id, &meta),
                schema: "trace/1",
            })
        }
        (_, Source::Somma) => {
            let (t, y, y_unit) = srm_sum(s)?;
            Ok(Answer {
                text: rounded_trace(&t, &y),
                y_unit,
                evidence: family_ev("sum:srm", id, &meta),
                schema: "trace/1",
            })
        }
        _ => {
            let kind = if c.famiglia == Famiglia::Bpc {
                "bpc"
            } else {
                "tic"
            };
            let mut q = vec![("channel".into(), id.into()), ("kind".into(), kind.into())];
            if with_mz && kind == "bpc" {
                q.push(("withmz".into(), "1".into()));
            }
            let q = Query(q);
            let text = s.routes.handle("/api/chrom", &q)?.ok_or_else(unknown)?;
            let ev = format!(
                "{},\"route\":\"/api/chrom\",\"query\":{}",
                family_ev("route", id, &meta),
                extract::jstr(&format!(
                    "channel={id}&kind={kind}{}",
                    if with_mz && kind == "bpc" {
                        "&withmz=1"
                    } else {
                        ""
                    }
                ))
            );
            Ok(Answer {
                text,
                y_unit: "counts".into(),
                evidence: ev,
                schema: "trace/1",
            })
        }
    }
}

/// The stderr line of a cap that dropped points (`--n`, or the default cap); `what` names the command. A whole trace says nothing.
pub(crate) fn thinning_note(what: &str, cap: Cap, done: Option<Thinning>) -> String {
    done.map_or(String::new(), |(n, b, k)| {
        cap::dropped_line(what, cap, n, b, k)
    })
}

pub(crate) fn finish(r: Result<(String, String)>, out: &Option<PathBuf>) -> Outcome {
    match r {
        Err(e) => crate::sample_select::fail(&e),
        Ok((t, note)) => {
            let mut o = crate::emit(t, out);
            if o.code == 0 {
                o.stderr = note;
            }
            o
        }
    }
}

/// `--n N`: a whole number of 1 or more, or absent.
pub(crate) fn n_flag(p: &Parsed) -> std::result::Result<Option<usize>, String> {
    match p.num("--n")? {
        Some(v) if v < 1.0 => Err("--n needs a whole number of 1 or more".into()),
        v => Ok(v.map(|v| v as usize)),
    }
}

pub(crate) fn one_file(p: &Parsed, what: &str) -> std::result::Result<PathBuf, String> {
    match p.pos.as_slice() {
        [f] => Ok(PathBuf::from(f)),
        [] => Err(format!("{what} needs a file")),
        _ => Err(format!("{what} takes one file")),
    }
}

/// Applies optional background subtraction and renders `a`, borrowing `mz` tokens directly when `--background` is absent.
fn render_chrom(
    a: Answer,
    s: &mut Sample,
    bg: Option<&mzlab_core::trace_fondo::Fondo>,
    id: &str,
    (with_mz, win, csv, thin): (bool, Option<(f64, f64)>, bool, Cap),
) -> Result<(String, Option<Thinning>, usize)> {
    let mz_owned = if with_mz && bg.is_some() {
        Some(base_peak_mz(&a)?)
    } else {
        None
    };
    let a = crate::plain::background_flag::answer(a, bg, id, &mut s.note)?;
    let mz_borrowed = if with_mz && mz_owned.is_none() {
        Some(extract::tokens(&a.text, "mz").ok_or_else(|| {
            Error::new("err.cli.usage").with(
                "message",
                "--with-mz needs the bpc channel of a file with scans".to_string(),
            )
        })?)
    } else {
        None
    };
    let mz_refs: Option<Vec<&str>> = mz_owned
        .as_ref()
        .map(|v| v.iter().map(String::as_str).collect())
        .or(mz_borrowed);
    render_named(
        &a,
        s,
        win,
        csv,
        id,
        mz_refs.as_deref().map(|r| ("mz", r)),
        thin,
    )
}

pub fn chrom(args: Vec<String>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        let Some(p) = extract::parse(
            args,
            &[
                "--id",
                "--sample",
                "--rt",
                "--n",
                "--format",
                "--out",
                "--background",
            ],
            &["--whole", "--with-mz"],
        )?
        else {
            return Ok(Err(HELP_CHROM));
        };
        let file = one_file(&p, "trace chrom")?;
        let id = p.get("--id").ok_or("trace chrom needs --id")?.to_string();
        // every trace is capped (--n N, default 2000 intervals); --whole keeps every point
        let thin = Cap::from_flags(&p)?;
        let bg = p
            .get("--background")
            .map(mzlab_core::trace_fondo_spec::parse_spec)
            .transpose()?;
        let with_mz = p.flag("--with-mz");
        Ok(Ok((
            bg,
            with_mz,
            p.sample(&file)?,
            p.window()?,
            p.csv()?,
            p.out(),
            file,
            id,
            thin,
        )))
    };
    let (bg, with_mz, sample, win, csv, out, file, id, thin) = match go() {
        Ok(Ok(a)) => a,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    finish(
        extract::with_tmp("trace", |tmp| {
            let mut s = extract::open_sample(&file, sample, tmp)?;
            let a = chrom_answer(&mut s, &id, thin, win, with_mz)?;
            let (doc, done, _) =
                render_chrom(a, &mut s, bg.as_ref(), &id, (with_mz, win, csv, thin))?;
            Ok((
                doc,
                s.note.clone() + &thinning_note("trace chrom", thin, done),
            ))
        }),
        &out,
    )
}

/// `api/xic` of the page: the sum of the peaks within `tol` Da of `mz` in the scans of one level, by scan.
pub(crate) fn xic_answer(
    s: &mut Sample,
    mz: f64,
    tol: f64,
    level: u8,
    pol: Option<i8>,
    smooth: Option<usize>,
) -> Result<Answer> {
    s.routes.pol = pol;
    let kind = s.routes.xic_type(mz, tol, level)?;
    let text = match smooth {
        None => s.routes.xic(mz, tol, level)?,
        // the same route the site asks (`/api/xic` with `smooth`), so the bytes are the site's
        Some(k) => {
            let q = Query(vec![
                ("mz".into(), mz.to_string()),
                ("tol".into(), tol.to_string()),
                ("level".into(), level.to_string()),
                ("smooth".into(), k.to_string()),
            ]);
            s.routes
                .handle("/api/xic", &q)?
                .ok_or_else(|| Error::new("error.badIndex"))?
        }
    };
    let mut a = xic_wrap(s, text, mz, tol, level, pol, smooth);
    a.evidence += &kind.map_or(String::new(), |k| format!(",\"scan_type\":\"{k}\""));
    Ok(a)
}

/// The XIC inside the scans of channel `id` (`/api/xic?channel=`, the call of the page when a channel is chosen).
pub(crate) fn xic_of_channel(
    s: &mut Sample,
    id: &str,
    mz: f64,
    tol: f64,
    smooth: Option<usize>,
) -> Result<Answer> {
    let channels = s.routes.canali();
    let c = channels.v[channels.find(id).ok_or_else(|| channels.unknown(id))?].clone();
    let mut q = vec![
        ("channel".into(), id.into()),
        ("mz".into(), mz.to_string()),
        ("tol".into(), tol.to_string()),
    ];
    q.extend(smooth.map(|k| ("smooth".into(), k.to_string())));
    let text = (s.routes.handle("/api/xic", &Query(q))?).ok_or_else(|| channels.unknown(id))?;
    let mut a = xic_wrap(s, text, mz, tol, c.livello, None, smooth);
    a.evidence += &format!(
        ",\"channel\":{},\"scans_in_channel\":{}",
        extract::jstr(id),
        c.n
    );
    Ok(a)
}

/// The answers of several ions at once (one pass over the peaks, `Routes::sweep_traces`): each is the text `xic_answer` gives for that ion alone.
pub(crate) fn xic_answers(
    s: &mut Sample,
    mzs: &[f64],
    tols: &[f64],
    level: u8,
    pol: Option<i8>,
    smooth: Option<usize>,
) -> Result<Vec<Answer>> {
    s.routes.pol = pol;
    let texts = s.routes.sweep_traces(mzs, tols, level, smooth)?;
    texts
        .into_iter()
        .zip(mzs.iter().zip(tols))
        .map(|(t, (&m, &tol))| {
            let mut a = xic_wrap(s, t, m, tol, level, pol, smooth);
            let kind = s.routes.xic_type(m, tol, level)?;
            a.evidence += &kind.map_or(String::new(), |k| format!(",\"scan_type\":\"{k}\""));
            Ok(a)
        })
        .collect()
}

fn xic_wrap(
    s: &mut Sample,
    text: String,
    mz: f64,
    tol: f64,
    level: u8,
    pol: Option<i8>,
    smooth: Option<usize>,
) -> Answer {
    let used = s.routes.idx.trace_scans(level, pol);
    let ev = format!(
        "\"route\":\"/api/xic\",\"mz\":{},\"tolerance_da\":{},\"ms_level\":{level},\"polarity\":{},\"scans_in_section\":{used}",
        extract::jnum(mz),
        extract::jnum(tol),
        pol.map_or("null".to_string(), |p| format!("\"{}\"", if p > 0 { "+" } else { "-" })),
    );
    let ev = match smooth {
        Some(k) => format!("{ev},\"smooth\":{k}"),
        None => ev,
    } + &s.routes.idx.trace_adds(level, pol);
    Answer {
        text,
        y_unit: "counts".into(),
        evidence: ev,
        schema: "trace/1",
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;

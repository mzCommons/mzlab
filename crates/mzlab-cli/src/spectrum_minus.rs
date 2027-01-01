//! `spectrum get --minus FILE [--minus-sample ID] [--minus-rt A,B[,C,D]]`: the mean spectrum of a window minus the mean spectrum of a blank (another
//! file, another sample of the same file, or one or two background windows of the same run: before and after a peak). It is the engine's own `specdiff::spectrum_diff` (the page's `/api/spectrum` with `bgk`), so the lines
//! are the ones the site and the app draw; the choices made here (the blank's window, the factor, the clip) are written in the evidence.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};

use crate::extract::{self, Parsed, Sample};
use crate::spectrum_cmd::{scan_index, At};

/// The background window(s) of the blank: one, or two averaged as one mean of all their scans.
pub(crate) type Windows = ((f64, f64), Option<(f64, f64)>);

/// The blank: its opened sample and the window(s) the user gave (`None`: the window of the main spectrum, or the blank's scan nearest to it).
pub(crate) struct Minus {
    pub sample: Sample,
    pub window: Option<Windows>,
}

/// `--minus-rt A`, `A,B` or `A,B,C,D` (minutes; each pair sorted).
pub(crate) fn windows(v: &str) -> std::result::Result<Windows, String> {
    let bad = || "--minus-rt needs minutes: A, A,B or A,B,C,D (two background windows)".to_string();
    let n: Vec<f64> = v
        .split(',')
        .map(|x| {
            x.trim()
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(bad)
        })
        .collect::<std::result::Result<_, _>>()?;
    let pair = |a: f64, b: f64| (a.min(b), a.max(b));
    match n.as_slice() {
        [a] => Ok((pair(*a, *a), None)),
        [a, b] => Ok((pair(*a, *b), None)),
        [a, b, c, d] => Ok((pair(*a, *b), Some(pair(*c, *d)))),
        _ => Err(bad()),
    }
}

/// The blank of `--minus FILE [--minus-sample ID] [--minus-rt A,B[,C,D]]`: its file (`FILE` itself with only `--minus-sample` or only `--minus-rt`),
/// sample and window(s): four numbers are two background windows (before and after a peak) averaged as one.
#[allow(clippy::type_complexity)]
pub(crate) fn blank_of(
    p: &Parsed,
    file: &Path,
) -> std::result::Result<Option<(PathBuf, Option<u32>, Option<Windows>)>, String> {
    let named = p.get("--minus").map(PathBuf::from);
    if named.is_none() && p.get("--minus-sample").is_none() && p.get("--minus-rt").is_none() {
        return Ok(None);
    }
    let blank = named.unwrap_or_else(|| file.to_path_buf());
    let window = p.get("--minus-rt").map(windows).transpose()?;
    let id = p.sample_of("--minus-sample", &blank)?;
    Ok(Some((blank, id, window)))
}

/// The factor of the blank and the tolerance of the engine's request (`bgf`, `bgtol` defaults), named in the evidence.
const FACTOR: f64 = 1.0;
const TOL_PPM: f64 = 5.0;

/// Opens the blank under `tmp` (its own index, next to the main one).
pub(crate) fn open(
    file: &Path,
    sample: Option<u32>,
    window: Option<Windows>,
    tmp: &Path,
) -> Result<Minus> {
    let dir: PathBuf = tmp.join("minus");
    std::fs::create_dir_all(&dir).map_err(|e| Error::new("err.file.index").with("detail", e))?;
    Ok(Minus {
        sample: extract::open_sample(file, sample, &dir)?,
        window,
    })
}

/// The answer of `spectrum_diff` for the main window `win` (`single`: one scan, so the blank's scan nearest to it is the blank), and the `minus`
/// evidence member (no braces).
pub(crate) fn answer(
    s: &mut Sample,
    m: &mut Minus,
    base: &[(&str, String)],
    win: (f64, f64),
    single: bool,
    level: u8,
) -> Result<(String, String)> {
    let mut bg_scan = "null".to_string();
    let bg2 = m.window.and_then(|w| w.1);
    let bg = match (m.window, single) {
        (Some((w, _)), _) => w,
        (None, false) => win,
        (None, true) => {
            let i = scan_index(&mut m.sample, &At::Nearest(win.0), level, true, None)?
                .ok_or_else(|| m.sample.routes.unanswered(level))?;
            let sc = &m.sample.routes.idx.scans[i];
            bg_scan = format!(
                "{{\"scan_no\":{},\"rt_min\":{}}}",
                sc.number(i),
                extract::jnum(m.sample.routes.idx.stated(sc.rt))
            );
            (sc.rt, sc.rt)
        }
    };
    if m.window.is_some() || !single {
        for w in [Some(bg), bg2].into_iter().flatten() {
            crate::spectrum_cmd::pol::check(&mut m.sample, level, w, None)?;
        }
    }
    let mut q = base.to_vec();
    q.extend([
        ("bgk", "1".to_string()),
        ("bgrt0", bg.0.to_string()),
        ("bgrt1", bg.1.to_string()),
        ("bgev", "1".to_string()),
    ]);
    if let Some((a, b)) = bg2 {
        q.extend([("bgrt2", a.to_string()), ("bgrt3", b.to_string())]);
    }
    let text: String = q
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let query = mzlab_core::routes::Query::parse(&text);
    // a single-precision profile level has its spacing in the mzML, not in the index
    s.routes.prime_steps(&mut s.mzml.r)?;
    m.sample.routes.prime_steps(&mut m.sample.mzml.r)?;
    let req = s
        .routes
        .diff_request(&query)?
        .ok_or_else(|| Error::new("err.spectrum.minus"))?;
    let out = mzlab_core::specdiff::spectrum_diff(&mut s.routes, Some(&mut m.sample.routes), &req)?
        .ok_or_else(|| Error::new("err.spectrum.minus"))?;
    let (binned, bg_ev) = engine_members(&out, base)?;
    let ev = format!(
        "\"minus\":{{\"file\":{},\"sample\":{},\"window_min\":[{},{}],\"scan\":{bg_scan},\"factor\":{},\"clip\":true,\"tol_ppm\":{}{binned}{bg_ev}}}",
        extract::jstr(&m.sample.name),
        m.sample.sample.map_or("null".to_string(), |i| i.to_string()),
        extract::jnum(bg.0),
        extract::jnum(bg.1),
        extract::jnum(FACTOR),
        extract::jnum(TOL_PPM),
    );
    Ok((out, ev))
}

/// From the engine's answer: with `--bin` the order and the blank's own offset (resolved on the blank), and its `bg` member (the window(s), their
/// scans, the lines clipped below zero and their sum); each with a leading comma, empty when absent.
fn engine_members(out: &str, base: &[(&str, String)]) -> Result<(String, String)> {
    let v = mzlab_core::json::parse(out.as_bytes())?;
    let bg_ev = v.get("bg").map_or(String::new(), |b| {
        let mut o = mzlab_core::json::Out::default();
        mzlab_core::json::write_value(&mut o, b);
        format!(",\"bg\":{}", o.0)
    });
    let binned = if base.iter().any(|(k, _)| *k == "rebin") {
        let m = |k: &str| {
            let mut o = mzlab_core::json::Out::default();
            mzlab_core::json::write_value(
                &mut o,
                v.get(k).unwrap_or(&mzlab_core::json::Value::Null),
            );
            o.0
        };
        format!(
            ",\"order\":\"bin_then_subtract\",\"mz_offset_da\":{},\"mz_offset\":{},\"scans\":{}",
            m("blank_mz_offset_da"),
            m("blank_mz_offset"),
            m("blank_scans")
        )
    } else {
        String::new()
    };
    Ok((binned, bg_ev))
}

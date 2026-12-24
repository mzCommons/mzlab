//! The ion mobility of a file (`docs/agenti/mobility-map.md`): the map of m/z against mobility over a time window (`mobility-map/1`) and the
//! mobilogram of one ion (`mobilogram/1`). Site (`mzlab-mobility-wasm`), app and `mzlab-cli trace mobility` run `route`, so the bytes are the same.

#[path = "mobility_rows.rs"]
mod rows;

use crate::ccs::Gas;
use crate::error::{Error, Result};
use crate::idxread::{ReadAt, Scan};
use crate::json::{round, Out};
use crate::mobility_axis::{Axis, Rows};
use crate::routes::{Query, Routes};
use crate::source::{Scansioni, SpectrumPoints};

/// Cells of the map when the request does not say, and at most.
const COLS: (usize, usize) = (600, 2000);
const ROWS: (usize, usize) = (300, 1000);

/// The scans a request takes.
struct Ask {
    level: u8,
    rt: (f64, f64),
}

/// What the scans of a window give: the axis, its unit, the scans that have a mobility and the time of the first and the last.
struct Found {
    axis: Axis,
    unit: &'static str,
    scans: usize,
    rt: (f64, f64),
}

/// `/api/mobility`: with `mz` the mobilogram of that ion (`tol` in Da or `ppm`), else the map (`mz0`, `mz1`, `nmz`, `nmob`). `rt0`..`rt1` in minutes
/// (default the whole run; a window between two scans takes the nearest), `level` (default 1). With `z` (and `gas`, `temp`) the apex has its CCS.
/// With `ions` the answer is that of many ions, each with its own window (`mobility_rows`).
pub fn route<R: ReadAt, S: Scansioni + ?Sized>(
    r: &mut Routes<R>,
    q: &Query,
    src: &mut S,
) -> Result<String> {
    if q.get("ions").is_some() {
        return rows::route(r, q, src);
    }
    let rt = (
        q.num("rt0")?.unwrap_or(f64::NEG_INFINITY),
        q.num("rt1")?.unwrap_or(f64::INFINITY),
    );
    let ask = Ask {
        level: q.level(),
        rt: (rt.0.min(rt.1), rt.0.max(rt.1)),
    };
    match q.num("mz")? {
        Some(mz) => mobilogram(r, q, src, &ask, mz),
        None => map(r, q, src, &ask),
    }
}

fn bad(name: &str, v: impl std::fmt::Display) -> Error {
    Error::new("err.request.badValue")
        .with("name", name)
        .with("value", v)
}

fn mobilogram<R: ReadAt, S: Scansioni + ?Sized>(
    r: &Routes<R>,
    q: &Query,
    src: &mut S,
    ask: &Ask,
    mz: f64,
) -> Result<String> {
    let tol = match (q.num("tol")?, q.num("ppm")?) {
        (Some(t), _) => t,
        (None, p) => mz * p.unwrap_or(20.0) * 1e-6,
    };
    if !(mz.is_finite() && mz > 0.0) {
        return Err(bad("mz", mz));
    }
    if !(tol.is_finite() && tol > 0.0) {
        return Err(bad("tol", tol));
    }
    let f = sweep(r, src, ask, 1, usize::MAX, |m| {
        ((m - mz).abs() <= tol).then_some(0)
    })?;
    let gas = Gas::of(q)?;
    let z = crate::ccs::charge(q)?;
    let mut o = head("mobilogram/1", ask, &f);
    o.raw(",\"mz\":")
        .num(mz)
        .raw(",\"tol\":")
        .num(round(tol, 6));
    if let Some(z) = z {
        o.raw(",\"z\":").int(i64::from(z));
        gas.write(&mut o);
    }
    o.raw(",\"apex\":");
    match crate::mobility_axis::apex(&f.axis.mob, &f.axis.sums) {
        Some(p) => {
            o.raw("{\"mob\":").num(round(p.mob, 6));
            o.raw(",\"y\":")
                .num(crate::smallint::rounded_one(p.y))
                .raw(",\"width\":");
            match p.width {
                Some(w) => o.num(round(w, 6)),
                None => o.raw("null"),
            };
            // a drift time in ms has no CCS without the calibration of the instrument
            if let (Some(z), "k0") = (z, f.unit) {
                o.raw(",\"ccs\":").num(round(gas.ccs(p.mob, mz, z), 3));
            }
            o.raw("}")
        }
        None => o.raw("null"),
    };
    o.raw(",\"mob\":")
        .rounded(&f.axis.mob, 6)
        .raw(",\"y\":")
        .levels(&f.axis.sums)
        .raw("}");
    Ok(o.0)
}

fn map<R: ReadAt, S: Scansioni + ?Sized>(
    r: &mut Routes<R>,
    q: &Query,
    src: &mut S,
    ask: &Ask,
) -> Result<String> {
    let (cols, rows) = (cells(q, "nmz", COLS)?, cells(q, "nmob", ROWS)?);
    let whole = match (q.num("mz0")?, q.num("mz1")?) {
        (Some(a), Some(b)) => (a, b),
        (a, b) => {
            let w = extent(r, ask.level)?;
            (a.unwrap_or(w.0), b.unwrap_or(w.1))
        }
    };
    let (lo, hi) = (whole.0.min(whole.1), whole.0.max(whole.1));
    if !(lo.is_finite() && hi.is_finite()) {
        return Err(bad("mz0", lo));
    }
    // a window of no width still has cells of some width
    let hi = if hi > lo { hi } else { lo + 0.01 };
    let cell = (hi - lo) / cols as f64;
    let f = sweep(r, src, ask, cols, rows, |m| {
        // `m` is in the window: the quotient is from 0 to `cols`
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        (m >= lo && m <= hi).then(|| (((m - lo) / cell) as usize).min(cols - 1))
    })?;
    let mut o = head("mobility-map/1", ask, &f);
    o.raw(",\"mz0\":")
        .num(lo)
        .raw(",\"mz1\":")
        .num(hi)
        .raw(",\"nmz\":")
        .int(cols as i64);
    o.raw(",\"nmob\":")
        .int(f.axis.mob.len() as i64)
        .raw(",\"steps\":")
        .int(f.axis.steps as i64);
    o.raw(",\"sum\":").num(round(f.axis.sums.iter().sum(), 1));
    o.raw(",\"mob\":")
        .rounded(&f.axis.mob, 6)
        .raw(",\"data\":\"");
    // the map is drawn on a colour scale: 32 bits hold more than it shows
    #[allow(clippy::cast_possible_truncation)]
    let v: Vec<f32> = f.axis.sums.iter().map(|y| *y as f32).collect();
    crate::json::encode_f32(&v, &mut o.0);
    o.raw("\"}");
    Ok(o.0)
}

/// A number of cells of the request, from 1 to the most the answer holds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped
fn cells(q: &Query, name: &str, (default, most): (usize, usize)) -> Result<usize> {
    match q.num(name)? {
        None => Ok(default),
        Some(n) if n >= 1.0 => Ok((n as usize).min(most)),
        Some(n) => Err(bad(name, n)),
    }
}

/// The lowest and the highest m/z of the level: its peaks are sorted in the index.
fn extent<R: ReadAt>(r: &mut Routes<R>, level: u8) -> Result<(f64, f64)> {
    let si = r
        .idx
        .section_of(level, r.pol)
        .ok_or_else(|| no_scans(level))?;
    let n = r.idx.sections.get(si).map_or(0, |s| s.n_peaks);
    let mut w = (0.0, 0.0);
    if n > 0 {
        r.idx.each_peak(si, 0, 1, &mut |_, m, _| w.0 = m)?;
        r.idx.each_peak(si, n - 1, n, &mut |_, m, _| w.1 = m)?;
    }
    Ok(w)
}

fn no_scans(level: u8) -> Error {
    Error::new("err.dad.msNoLevel").with("level", level)
}

fn head(schema: &str, ask: &Ask, f: &Found) -> Out {
    let mut o = Out::default();
    o.raw("{\"schema\":")
        .str(schema)
        .raw(",\"unit\":")
        .str(f.unit)
        .raw(",\"level\":")
        .int(i64::from(ask.level));
    o.raw(",\"rt0\":")
        .num(round(f.rt.0, 4))
        .raw(",\"rt1\":")
        .num(round(f.rt.1, 4))
        .raw(",\"scans\":")
        .int(f.scans as i64);
    o
}

/// The scans of the level (and of the polarity shown) in the window, else the one nearest to it.
pub(crate) fn chosen<R: ReadAt>(r: &Routes<R>, level: u8, rt: (f64, f64)) -> Result<Vec<usize>> {
    let of = |s: &&(usize, &Scan)| s.1.level == level && r.pol.is_none_or(|p| s.1.polarity == p);
    let all: Vec<(usize, &Scan)> = r.idx.scans.iter().enumerate().filter(|s| of(&s)).collect();
    let inside: Vec<usize> = all
        .iter()
        .filter(|s| s.1.rt >= rt.0 && s.1.rt <= rt.1)
        .map(|s| s.0)
        .collect();
    if !inside.is_empty() {
        return Ok(inside);
    }
    let gap = |t: f64| (rt.0 - t).max(t - rt.1);
    let near = all
        .iter()
        .min_by(|a, b| gap(a.1.rt).total_cmp(&gap(b.1.rt)));
    near.map(|s| vec![s.0]).ok_or_else(|| no_scans(level))
}

fn sweep<R: ReadAt, S: Scansioni + ?Sized>(
    r: &Routes<R>,
    src: &mut S,
    ask: &Ask,
    cols: usize,
    rows: usize,
    column: impl Fn(f64) -> Option<usize>,
) -> Result<Found> {
    let mut sums = Rows::new(cols);
    let (mut unit, mut rt, mut scans) = ("", (f64::INFINITY, f64::NEG_INFINITY), 0u32);
    for k in chosen(r, ask.level, ask.rt)? {
        let Some(sc) = r.idx.scans.get(k) else {
            continue;
        };
        let Some(SpectrumPoints {
            mz,
            y,
            mob,
            unit: u,
        }) = src.mobility_points(sc)?
        else {
            continue;
        };
        if unit.is_empty() {
            unit = u;
        }
        // one axis has one unit
        if u != unit {
            continue;
        }
        let points = mz.iter().zip(&y).zip(mob.iter().cycle());
        sums.add_scan(scans, points.map(|((m, y), v)| (column(*m), *v, *y)));
        rt = (rt.0.min(sc.rt), rt.1.max(sc.rt));
        scans += 1;
    }
    if scans == 0 {
        return Err(Error::new("err.mobility.none"));
    }
    Ok(Found {
        axis: sums.finish(rows),
        unit,
        scans: scans as usize,
        rt,
    })
}

/// An answer of `route` as CSV: `mz,mobility,intensity` of the cells of the map that hold something (the m/z at their centre), or
/// `mobility,intensity` of every step of a mobilogram.
pub fn csv(answer: &str) -> Result<String> {
    use base64::Engine;
    use std::fmt::Write;
    let broken = || bad("answer", "mobility");
    let v = crate::json::parse(answer.as_bytes())?;
    let numbers = |k: &str| -> Vec<f64> {
        v.get(k)
            .map_or(&[][..], |a| a.arr())
            .iter()
            .filter_map(|x| x.f64())
            .collect()
    };
    let (mob, one) = (numbers("mob"), |k: &str| {
        v.get(k).and_then(|x| x.f64()).ok_or_else(broken)
    });
    let mut o = String::new();
    let Some(data) = v.get("data").and_then(|d| d.str()) else {
        o.push_str("mobility,intensity\n");
        for (m, y) in mob.iter().zip(numbers("y")) {
            let _ = writeln!(o, "{m},{y}");
        }
        return Ok(o);
    };
    let (lo, hi, cols) = (one("mz0")?, one("mz1")?, one("nmz")?);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| broken())?;
    let y: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap_or_default()))
        .collect();
    o.push_str("mz,mobility,intensity\n");
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a count this module wrote
    for (m, row) in mob.iter().zip(y.chunks((cols as usize).max(1))) {
        for (i, y) in row.iter().enumerate().filter(|c| *c.1 > 0.0) {
            let mz = lo + (i as f64 + 0.5) * (hi - lo) / cols;
            let _ = writeln!(
                o,
                "{},{m},{}",
                round(mz, 5),
                crate::smallint::rounded_one(f64::from(*y))
            );
        }
    }
    Ok(o)
}

//! The ion mobility of many ions of a file in one call (`mobility-rows/1`, `docs/agenti/mobility-map.md`): each ion with its own time window, for the
//! rows of a feature table. The apex, the width and the CCS of an ion are those of its mobilogram (`mobility_map`), whatever the other ions are.

use crate::ccs::Gas;
use crate::error::{Error, Result};
use crate::idxread::{ReadAt, Scan};
use crate::json::{round, Out, Value};
use crate::mobility_axis::{apex, Rows};
use crate::mobility_map::chosen;
use crate::routes::{Query, Routes};
use crate::source::Scansioni;
use std::collections::BTreeMap;

/// One ion of the request: `[id, mz, rt0, rt1, z]`, `z` 0 for a charge that is not known.
struct Ion {
    id: u32,
    mz: f64,
    rt: (f64, f64),
    z: u32,
}

/// The points of a scan by m/z, each with the position of its mobility in `ramp`.
struct Points {
    unit: &'static str,
    ramp: Vec<f64>,
    mz: Vec<f64>,
    y: Vec<f64>,
    at: Vec<u32>,
}

fn bad(name: &str) -> Error {
    Error::new("err.request.badValue")
        .with("name", name)
        .with("value", "")
}

fn ions(text: &str) -> Result<Vec<Ion>> {
    let v = crate::json::parse(text.as_bytes()).map_err(|_| bad("ions"))?;
    let one = |r: &Value| -> Option<Ion> {
        let n: Vec<f64> = r.arr().iter().filter_map(Value::f64).collect();
        let [id, mz, a, b, z] = <[f64; 5]>::try_from(n).ok()?;
        let whole = |x: f64, most: f64| x >= 0.0 && x <= most && x.fract() == 0.0;
        if !whole(id, f64::from(u32::MAX)) || !whole(z.abs(), 1000.0) || !(mz > 0.0 && a <= b) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole numbers in range
        Some(Ion {
            id: id as u32,
            mz,
            rt: (a, b),
            z: z.abs() as u32,
        })
    };
    v.arr()
        .iter()
        .map(|r| one(r).ok_or_else(|| bad("ions")))
        .collect()
}

fn points<S: Scansioni + ?Sized>(src: &mut S, sc: &Scan) -> Result<Option<Points>> {
    let Some(p) = src.mobility_points(sc)? else {
        return Ok(None);
    };
    let mut place: BTreeMap<u64, u32> = BTreeMap::new();
    let (mut ramp, mut of) = (Vec::new(), Vec::with_capacity(p.mz.len()));
    for m in p.mob.iter().cycle().take(p.mz.len()) {
        // the steps come one after the other: most points have the mobility of the point before
        let at = match (ramp.last(), of.last()) {
            (Some(l), Some(k)) if *l == *m => *k,
            _ => *place.entry(m.to_bits()).or_insert_with(|| {
                ramp.push(*m);
                u32::try_from(ramp.len() - 1).unwrap_or(0)
            }),
        };
        of.push(at);
    }
    let mut order: Vec<usize> = (0..p.mz.len().min(p.y.len())).collect();
    let mz = |i: usize| p.mz.get(i).copied().unwrap_or(0.0);
    crate::sortc::slice_by(&mut order, |a, b| mz(*a).total_cmp(&mz(*b)));
    let take = |v: &[f64]| order.iter().filter_map(|i| v.get(*i).copied()).collect();
    Ok(Some(Points {
        unit: p.unit,
        mz: take(&p.mz),
        y: take(&p.y),
        at: order.iter().filter_map(|i| of.get(*i).copied()).collect(),
        ramp,
    }))
}

/// `/api/mobility_rows`: `ions` (a JSON list of `[id, mz, rt0, rt1, z]`, times in minutes), `ppm` (20), `gas`, `temp`, `level` (1). The answer has
/// `[id, mobility, width, ccs]` for each ion with a signal, in the order of the request; `width` and `ccs` can be null.
pub fn route<R: ReadAt, S: Scansioni + ?Sized>(
    r: &Routes<R>,
    q: &Query,
    src: &mut S,
) -> Result<String> {
    let ions = ions(q.get("ions").unwrap_or("[]"))?;
    let (ppm, gas, level) = (q.num("ppm")?.unwrap_or(20.0), Gas::of(q)?, q.level());
    if !(ppm.is_finite() && ppm > 0.0) {
        return Err(bad("ppm"));
    }
    // by the start of the window, so that a scan is read once and dropped when no later ion can need it
    let mut order: Vec<usize> = (0..ions.len()).collect();
    let start = |i: usize| ions.get(i).map_or(0.0, |x| x.rt.0);
    crate::sortc::slice_by(&mut order, |a, b| start(*a).total_cmp(&start(*b)));
    let mut held: BTreeMap<usize, Option<Points>> = BTreeMap::new();
    let mut found: Vec<Option<[Option<f64>; 3]>> = ions.iter().map(|_| None).collect();
    let mut unit = "";
    for i in order {
        let Some(ion) = ions.get(i) else { continue };
        let scans = chosen(r, level, ion.rt)?;
        let first = scans.first().copied().unwrap_or(0);
        held.retain(|k, _| *k >= first);
        let (mut sums, mut n, mut own) = (Rows::new(1), 0, "");
        let tol = ion.mz * ppm * 1e-6;
        for k in scans {
            if let (false, Some(sc)) = (held.contains_key(&k), r.idx.scans.get(k)) {
                held.insert(k, points(src, sc)?);
            }
            let Some(Some(p)) = held.get(&k) else {
                continue;
            };
            if own.is_empty() {
                own = p.unit;
            }
            if own != p.unit {
                continue;
            }
            let from = p.mz.partition_point(|m| *m < ion.mz - tol);
            let own = p.mz.iter().zip(&p.y).zip(&p.at).skip(from);
            let near = own.take_while(|x| (*x.0 .0 - ion.mz).abs() <= tol);
            let near =
                near.filter_map(|((_, y), at)| Some((Some(0), *p.ramp.get(*at as usize)?, *y)));
            sums.add_scan(n, p.ramp.iter().map(|m| (None, *m, 0.0)).chain(near));
            n += 1;
        }
        if unit.is_empty() {
            unit = own;
        }
        // one answer has one unit
        if own.is_empty() || own != unit {
            continue;
        }
        let axis = sums.finish(usize::MAX);
        if let (Some(a), Some(f)) = (apex(&axis.mob, &axis.sums), found.get_mut(i)) {
            let ccs = (ion.z > 0 && unit == "k0").then(|| gas.ccs(a.mob, ion.mz, ion.z));
            *f = Some([Some(a.mob), a.width, ccs]);
        }
    }
    if unit.is_empty() && !ions.is_empty() {
        return Err(Error::new("err.mobility.none"));
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"mobility-rows/1\",\"unit\":").str(unit);
    o.raw(",\"ppm\":").num(ppm);
    gas.write(&mut o);
    o.raw(",\"rows\":[");
    let rows = ions
        .iter()
        .zip(&found)
        .filter_map(|(i, f)| Some((i, (*f)?)));
    for (n, (ion, f)) in rows.enumerate() {
        o.raw(if n > 0 { ",[" } else { "[" }).int(i64::from(ion.id));
        for (v, digits) in f.iter().zip([6, 6, 3]) {
            o.raw(",");
            match v {
                Some(v) => o.num(round(*v, digits)),
                None => o.raw("null"),
            };
        }
        o.raw("]");
    }
    o.raw("]}");
    Ok(o.0)
}

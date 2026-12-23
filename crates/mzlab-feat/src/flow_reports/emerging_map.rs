//! Proposes the explicit history that the emerging-signals report reads (`settings.mappings`).
//! Rows of one attrib/1 table that are the same ion in different campaigns are joined by
//! m/z, polarity and retention time after a per-campaign shift; each track is keyed by its
//! smallest `row_uid`, so the key does not depend on row or file order. A join is never
//! silent: two rows that both fit stay together as alternatives and the match is `ambiguous`.
use super::emerging_isotopes as isotopes;
use super::emerging_spectra as spectra;
use super::{array, bad, field, key, Result, Value};
use mzlab_core::json::{parse, write_value};
use mzlab_core::jsonb::{num, opt, text, Obj};
use mzlab_core::sortc;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
#[path = "emerging_map_tests.rs"]
mod tests;

struct Opts {
    ppm: f64,
    rt: f64,
    blank: f64,
}

struct Row<'a> {
    uid: &'a str,
    mz: f64,
    pol: &'a str,
    adduct: &'a str,
    blank: Option<f64>,
    /// campaign position to (smallest detected file_uid, mean apex of the detected files)
    seen: BTreeMap<usize, (&'a str, f64)>,
    /// campaign position to the file shown when the row is not detected there
    other: BTreeMap<usize, &'a str>,
    rt: f64,
}

fn number(s: &Value, k: &str, default: f64) -> Result<f64> {
    match s.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.f64().filter(|x| x.is_finite() && *x > 0.).ok_or_else(bad),
    }
}

fn opts(s: &Value) -> Result<Opts> {
    Ok(Opts {
        ppm: number(s, "mz_ppm", 5.)?,
        rt: number(s, "rt_min", 0.3)?,
        blank: number(s, "blank_ratio", 1. / 3.)?,
    })
}

fn median(v: &mut [f64]) -> f64 {
    sortc::slice_by(v, |a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.
    }
}

/// Campaign position of each usable file (a sample that is not excluded): `files` is `inputs.files` of the readiness document.
fn campaigns<'a>(req: &'a Value, order: &[&str]) -> Result<BTreeMap<&'a str, usize>> {
    let mut out = BTreeMap::new();
    for f in array(req, "files")? {
        let c = f.get("campaign").and_then(Value::str).unwrap_or("");
        let usable = f.get("role").and_then(Value::str) == Some("sample")
            && f.get("sample_exclusion").and_then(Value::str) == Some("");
        if let Some(p) = order.iter().position(|x| *x == c).filter(|_| usable) {
            out.insert(key(f, "file_uid")?, p);
        }
    }
    Ok(out)
}

fn rows<'a>(attrib: &'a Value, place: &BTreeMap<&'a str, usize>) -> Result<Vec<Row<'a>>> {
    let uids: Vec<&str> = array(attrib, "files")?
        .iter()
        .map(|f| key(f, "file_uid"))
        .collect::<Result<_>>()?;
    let mut cells = BTreeMap::new();
    for m in array(attrib, "measures")? {
        cells.insert(
            field(m, "id")?.f64().ok_or_else(bad)? as i64,
            array(m, "cells")?,
        );
    }
    let mut out = Vec::new();
    for r in array(attrib, "rows")? {
        let id = field(r, "id")?.f64().ok_or_else(bad)? as i64;
        let c = cells
            .get(&id)
            .filter(|c| c.len() == uids.len())
            .ok_or_else(bad)?;
        let mut row = Row {
            uid: key(r, "row_uid")?,
            mz: field(r, "mz")?.f64().filter(|x| *x > 0.).ok_or_else(bad)?,
            pol: r.get("polarity").and_then(Value::str).unwrap_or(""),
            adduct: r.get("adduct").and_then(Value::str).unwrap_or(""),
            blank: r.get("blank_ratio").and_then(Value::f64),
            seen: BTreeMap::new(),
            other: BTreeMap::new(),
            rt: 0.,
        };
        let mut sums: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
        for (uid, cell) in uids.iter().zip(c.iter()) {
            let Some(&p) = place.get(uid) else { continue };
            let detected = cell.get("state").and_then(Value::str) == Some("detected");
            let apex = cell
                .get("apex")
                .and_then(Value::f64)
                .filter(|a| a.is_finite());
            if let (true, Some(a)) = (detected, apex) {
                let e = sums.entry(p).or_default();
                e.0 += a;
                e.1 += 1;
                let first = row.seen.get(&p).map_or(*uid, |s| s.0.min(*uid));
                row.seen.insert(p, (first, 0.));
            } else {
                // an absent file is the better witness of a gap than a file that was never acquired
                let absent = cell.get("state").and_then(Value::str) == Some("absent");
                let held = row.other.get(&p).copied();
                if held.is_none() || (absent && held.is_some_and(|h| h > *uid)) {
                    row.other.insert(p, uid);
                }
            }
        }
        for (p, (s, n)) in sums {
            if let Some(v) = row.seen.get_mut(&p) {
                v.1 = s / n as f64;
            }
        }
        if !row.seen.is_empty() {
            out.push(row);
        }
    }
    sortc::slice_by(&mut out, |a, b| a.uid.cmp(b.uid));
    if out.windows(2).any(|w| w[0].uid == w[1].uid) {
        return Err(bad());
    }
    Ok(out)
}

/// Shift of each campaign against the first one: the median over rows seen in both. Under three rows there is no shift.
fn shifts(rows: &[Row], n: usize) -> Vec<(f64, usize)> {
    (0..n)
        .map(|p| {
            let mut d: Vec<f64> = rows
                .iter()
                .filter_map(|r| Some(r.seen.get(&p)?.1 - r.seen.get(&0)?.1))
                .collect();
            if p == 0 || d.len() < 3 {
                (0., d.len())
            } else {
                (median(&mut d), d.len())
            }
        })
        .collect()
}

fn align(rows: &mut [Row], shift: &[(f64, usize)]) {
    for r in rows {
        let v: Vec<f64> = r.seen.iter().map(|(p, s)| s.1 - shift[*p].0).collect();
        r.rt = v.iter().sum::<f64>() / v.len() as f64;
    }
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn ppm(a: f64, b: f64) -> f64 {
    (a - b).abs() / a.min(b) * 1e6
}

/// Groups of row indices, each sorted by row_uid. Two rows are joined when they were never seen in the same campaign.
fn groups(rows: &[Row], o: &Opts) -> Vec<Vec<usize>> {
    let mut by_mz: Vec<usize> = (0..rows.len()).collect();
    sortc::slice_by(&mut by_mz, |a, b| rows[*a].mz.total_cmp(&rows[*b].mz));
    let mut parent: Vec<usize> = (0..rows.len()).collect();
    for (k, &i) in by_mz.iter().enumerate() {
        for &j in &by_mz[k + 1..] {
            if ppm(rows[i].mz, rows[j].mz) > o.ppm {
                break;
            }
            let (a, b) = (&rows[i], &rows[j]);
            if a.pol == b.pol
                && (a.rt - b.rt).abs() <= o.rt
                && !a.seen.keys().any(|p| b.seen.contains_key(p))
            {
                let (x, y) = (root(&mut parent, i), root(&mut parent, j));
                parent[x.max(y)] = x.min(y);
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..rows.len() {
        let r = root(&mut parent, i);
        out.entry(r).or_default().push(i);
    }
    out.into_values().collect()
}

fn unique(rows: &[Row], g: &[usize]) -> bool {
    let mut seen = BTreeSet::new();
    g.iter()
        .all(|&i| rows[i].seen.keys().all(|p| seen.insert(*p)))
}

fn mapping(r: &Row, track: &str, p: usize, file: &str, order: &[&str], s: &Value) -> Obj {
    let mut m = Obj::new()
        .put("track_id", text(track))
        .put("row_uid", text(r.uid))
        .put("file_uid", text(file))
        .put("campaign", text(order[p]))
        .put("mz", num(r.mz))
        .put("aligned_rt_min", num(r.rt));
    if let Some(b) = r.blank {
        m.set("blank_ratio", num(b));
    }
    if let Some(given) = s.get("spectra").and_then(|x| x.get(r.uid)) {
        for k in ["spectrum_ref", "spectrum"] {
            m.set(k, given.get(k).cloned().unwrap_or(Value::Null));
        }
    }
    // the method and the sensitivity of each campaign are the chemist's to state; without them the report says so
    if let Some(v) = s.get("versions").and_then(|v| v.get(order[p])) {
        for (from, to) in [
            ("method", "method_version"),
            ("sensitivity", "sensitivity_version"),
        ] {
            if let Some(x) = v.get(from).and_then(Value::str) {
                m.set(to, text(x));
            }
        }
    }
    m
}

fn track(
    rows: &[Row],
    g: &[usize],
    order: &[&str],
    o: &Opts,
    s: &Value,
) -> Result<(Value, Vec<Value>)> {
    let first = &rows[g[0]];
    let id = format!("t:{}", first.uid);
    let sure = unique(rows, g);
    let same = g.iter().all(|&i| rows[i].adduct == first.adduct);
    let (mut dppm, mut drt) = (0f64, 0f64);
    for &i in g {
        dppm = dppm.max(ppm(first.mz, rows[i].mz));
        drt = drt.max((first.rt - rows[i].rt).abs());
    }
    let alt = |me: &str| {
        Value::Arr(
            g.iter()
                .map(|&i| rows[i].uid)
                .filter(|u| *u != me && !sure)
                .map(text)
                .collect(),
        )
    };
    let uids: Vec<&str> = g.iter().map(|&i| rows[i].uid).collect();
    let verdict = spectra::check(s, &uids)?;
    let iso = isotopes::check(s, &uids)?.verdict;
    let mut maps = Vec::new();
    for p in 0..order.len() {
        let hit: Vec<&Row> = g
            .iter()
            .map(|&i| &rows[i])
            .filter(|r| r.seen.contains_key(&p))
            .collect();
        let shown = if hit.is_empty() { vec![first] } else { hit };
        for r in shown {
            let file = r
                .seen
                .get(&p)
                .map(|s| s.0)
                .or_else(|| r.other.get(&p).copied());
            let Some(file) = file else { continue };
            let mut m = mapping(r, &id, p, file, order, s);
            let mut ev = vec![];
            if !r.adduct.is_empty() && same {
                ev.push(text("adduct"));
            }
            if verdict.verdict != "differ" && spectra::peaks(s, r.uid).is_some() {
                ev.push(text("spectrum"));
            }
            if iso != "differ" && isotopes::pattern(s, r.uid).is_some() {
                ev.push(text("isotope"));
            }
            m.set("match", text(if sure { "unique" } else { "ambiguous" }));
            m.set("alternatives", alt(r.uid));
            m.set("evidence", Value::Arr(ev));
            if let Some(b) = r.blank {
                m.set("background", Value::Bool(b >= o.blank));
            }
            if let Some(d) = s.get("drift").and_then(Value::bool) {
                m.set("drift", Value::Bool(d));
            }
            maps.push(m.done());
        }
    }
    let rows_of = Value::Arr(g.iter().map(|&i| text(rows[i].uid)).collect());
    let t = Obj::new()
        .put("track_id", text(&id))
        .put("rows", rows_of)
        .put("match", text(if sure { "unique" } else { "ambiguous" }))
        .put("max_mz_ppm", num(dppm))
        .put("max_rt_min", num(drt))
        .put("spectrum_check", text(verdict.verdict))
        .put("spectrum_similarity", opt(verdict.similarity))
        .put("isotope_check", text(iso))
        .done();
    Ok((t, maps))
}

/// `emerging-map/1`: the tracks and the mappings for `settings.mappings`, from `{attrib, files, settings}`: the attrib/1 table,
/// `inputs.files` of the readiness document of `flow report --inputs` (campaign, role, exclusion) and the settings (`campaigns` in time order; optional `mz_ppm`, `rt_min`, `blank_ratio`, `drift`, `spectra`).
pub fn run(bytes: &[u8]) -> Result<String> {
    let req = parse(bytes)?;
    let s = field(&req, "settings")?;
    let o = opts(s)?;
    let order: Vec<&str> = array(s, "campaigns")?
        .iter()
        .map(|v| v.str().filter(|c| !c.trim().is_empty()).ok_or_else(bad))
        .collect::<Result<_>>()?;
    if order.is_empty() || order.iter().collect::<BTreeSet<_>>().len() != order.len() {
        return Err(bad());
    }
    let place = campaigns(&req, &order)?;
    let mut table = rows(field(&req, "attrib")?, &place)?;
    let shift = shifts(&table, order.len());
    align(&mut table, &shift);
    let mut tracks = Vec::new();
    for g in groups(&table, &o) {
        tracks.push(track(&table, &g, &order, &o, s)?);
    }
    sortc::slice_by(&mut tracks, |a, b| {
        a.0.get("track_id")
            .and_then(Value::str)
            .cmp(&b.0.get("track_id").and_then(Value::str))
    });
    let shifts = order.iter().zip(&shift).map(|(c, (d, n))| {
        Obj::new()
            .put("campaign", text(c))
            .put("shift_min", opt(Some(*d)))
            .i("rows", *n as i64)
            .done()
    });
    let out = Obj::new()
        .put("schema", text("emerging-map/1"))
        .put(
            "campaigns",
            Value::Arr(order.iter().map(|c| text(c)).collect()),
        )
        .put("shifts", Value::Arr(shifts.collect()))
        .put(
            "tracks",
            Value::Arr(tracks.iter().map(|t| t.0.clone()).collect()),
        )
        .put(
            "mappings",
            Value::Arr(tracks.into_iter().flat_map(|t| t.1).collect()),
        )
        .done();
    let mut text = mzlab_core::json::Out::default();
    write_value(&mut text, &out);
    Ok(text.0)
}

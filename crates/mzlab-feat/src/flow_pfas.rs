//! The text of the PFAS evidence (`pfas/1`): for each feature of a table its candidate formula (the composition search, the formula with fluorine, a small
//! error and few double bonds), MD/C and m/C, and the diagnostic fragments, neutral losses and CF2 ladder of the best MS2 scan of the files that isolated it. Every automatic choice
//! (the formula among the candidates, the scan among the scans) is in the output with its evidence; nothing says what an ion is. An ion that may be a standard labelled with 13C
//! has `labelled` and no formula (`pfas::label`).
//! The browser calls `pfas_features`, `pfas_ms2_rows` (once per file, as `formula.ms1` does) and `pfas_join`; the CLI calls `pfas_read`: the same bytes.

use crate::flow_ms2::{read_table, Data, Named, Table};
use crate::flow_pfas_chlorine::{self as chlorine_row, formula_fields};
use crate::flow_pfas_scans::{scans_of, Target};
use crate::pfas::label::{self, Partners};
use crate::pfas::{chlorine, pick_formula, search, Candidate, Evidence, Hit, Tol, LABELLED};
use crate::sortc::SortC;
use mzlab_core::composition::{compose, parse_elements, Opts};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Out, Value};
use std::borrow::Cow;

/// The default element ranges of the composition search.
pub const ELEMENTS: &str = "C:1-30,H:0-10,F:3-40,O:0-6,N:0-1,S:0-1";

/// The rows of the table looked at when nothing is set: about ten times the ions of a wide screening of one matrix, a few seconds of formula search.
pub const MAX_FEATURES: usize = 5000;

/// The parameters of the evidence and their defaults (`--set NAME=VALUE`); every default taken is printed in `params`.
pub struct Params {
    pub ion: String,
    pub tol_ppm: f64,
    pub ms2_tol_ppm: f64,
    pub ms2_tol_da: f64,
    pub min_rel: f64,
    pub prec_tol: f64,
    pub rt_tol: f64,
    pub max_features: usize,
    pub max_candidates: usize,
    pub min_f: u32,
    pub scans: usize,
    pub elements: String,
}

impl Params {
    pub fn from_params(p: &[(String, Value)]) -> Params {
        let get = |n: &str| p.iter().find(|(k, _)| k == n).map(|(_, v)| v);
        let num = |n: &str, d: f64| {
            get(n)
                .and_then(Value::f64)
                .filter(|v| *v >= 0.0)
                .unwrap_or(d)
        };
        Params {
            ion: get("ion")
                .and_then(Value::str)
                .unwrap_or("[M-H]-")
                .to_string(),
            tol_ppm: num("tol_ppm", 3.0),
            ms2_tol_ppm: num("ms2_tol_ppm", 5.0),
            ms2_tol_da: num("ms2_tol_da", 0.002),
            min_rel: num("min_rel", 1.0),
            prec_tol: num("prec_tol", 0.02),
            rt_tol: num("rt_tol", 0.5),
            max_features: num("max_features", MAX_FEATURES as f64) as usize,
            max_candidates: num("max_candidates", 50.0) as usize,
            min_f: num("min_f", 3.0) as u32,
            scans: num("scans", 3.0) as usize,
            elements: get("elements")
                .and_then(Value::str)
                .unwrap_or(ELEMENTS)
                .to_string(),
        }
    }

    fn pol(&self) -> i8 {
        if self.ion.ends_with('-') {
            -1
        } else {
            1
        }
    }

    fn json(&self, out: &mut Out) {
        out.raw("{\"ion\":").str(&self.ion);
        for (k, v) in [
            ("tol_ppm", self.tol_ppm),
            ("ms2_tol_ppm", self.ms2_tol_ppm),
            ("ms2_tol_da", self.ms2_tol_da),
            ("min_rel", self.min_rel),
            ("prec_tol", self.prec_tol),
            ("rt_tol", self.rt_tol),
            ("max_features", self.max_features as f64),
            ("max_candidates", self.max_candidates as f64),
            ("min_f", f64::from(self.min_f)),
            ("scans", self.scans as f64),
        ] {
            out.raw(",\"").raw(k).raw("\":").num(v);
        }
        out.raw(",\"elements\":").str(&self.elements).raw("}");
    }
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |p| p.0)
}

pub(crate) fn round(x: f64, nd: i32) -> f64 {
    let f = 10f64.powi(nd);
    (x * f).round() / f
}

fn cell(t: &Table, n: usize, k: usize) -> &str {
    t.rows[n].get(k).map_or("", String::as_str)
}

/// The rows looked at, in table order: all of them, or the `max` with the largest area in any sample. A table is sorted by m/z, so its first rows would be only the lightest
/// ions; without area columns there is no size to compare and the first `max` stay.
fn examined(t: &Table, max: usize) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..t.rows.len()).collect();
    if rows.len() > max {
        let size: Vec<f64> = rows
            .iter()
            .map(|&n| {
                let area = |k: usize| cell(t, n, k).parse::<f64>().unwrap_or(0.0);
                t.areas.iter().map(|a| area(a.1)).fold(0.0, f64::max)
            })
            .collect();
        rows.sortc_by(|&a, &b| size[b].total_cmp(&size[a]).then(a.cmp(&b)));
        rows.truncate(max);
        rows.sortc_by(usize::cmp);
    }
    rows
}

/// The id, m/z and RT of feature `n` (RT NaN when the cell is empty).
fn feature(t: &Table, n: usize) -> (String, f64, f64) {
    let num = |k| cell(t, n, k).parse::<f64>().unwrap_or(f64::NAN);
    (cell(t, n, t.id).to_string(), num(t.mz), num(t.rt))
}

/// The charge of a row without its sign; 1 when the table has none.
fn charge(t: &Table, n: usize) -> u8 {
    let z = t.charge.and_then(|k| cell(t, n, k).parse::<i8>().ok());
    z.map_or(1, |z| z.unsigned_abs().max(1))
}

pub(crate) fn candidates(p: &Params, mz: f64) -> Result<Vec<Candidate>> {
    let o = Opts {
        elements: Some(parse_elements(&p.elements)?),
        ion: &p.ion,
        tol: p.tol_ppm,
        max_results: p.max_candidates,
        ..Opts::default()
    };
    let v = json::parse(compose(mz, &o)?.as_bytes())?;
    Ok(v.get("results")
        .map(Value::arr)
        .unwrap_or(&[])
        .iter()
        .map(|x| {
            let num = |k: &str| x.get(k).and_then(Value::f64).unwrap_or(0.0);
            Candidate {
                formula: x
                    .get("formula")
                    .and_then(Value::str)
                    .unwrap_or("")
                    .to_string(),
                ppm: num("delta_ppm"),
                rdb: num("rdb"),
            }
        })
        .collect())
}

/// The objects of the features looked at (`examined`), without their MS2 part, in table order; the formula and its evidence are in them.
pub fn pfas_features(params: &[(String, Value)], table: &[u8]) -> Result<Vec<String>> {
    let (p, t) = (Params::from_params(params), read_table(table)?);
    let partners = Partners::new(&t);
    let pick = |mz: f64| pick_formula(&candidates(&p, mz).ok()?, p.min_f, p.tol_ppm);
    let formula_at = |mz: f64| pick(mz).map(|c| c.0.formula);
    examined(&t, p.max_features)
        .into_iter()
        .map(|n| {
            let (id, mz, rt) = feature(&t, n);
            let mut o = Out::default();
            o.raw("{\"id\":")
                .str(&id)
                .raw(",\"mz\":")
                .num(mz)
                .raw(",\"rt\":")
                .num(rt);
            let native = partners.native((n, mz, rt), p.tol_ppm, &formula_at);
            match candidates(&p, mz) {
                Ok(c) if native.is_some() => {
                    let own = pick_formula(&c, p.min_f, p.tol_ppm);
                    let native = native.as_ref().map(|x| {
                        let (id, mz, _) = feature(&t, x.row);
                        (x, id, mz)
                    });
                    label::fields(
                        &mut o,
                        native.as_ref().map(|x| (x.0, x.1.as_str(), x.2)),
                        false,
                        own.as_ref().map(|c| c.0.formula.as_str()),
                        own.as_ref().map_or(0, |c| c.1 as i64),
                    );
                }
                Ok(c) => formula_fields(&mut o, mz, pick_formula(&c, p.min_f, p.tol_ppm)),
                Err(e)
                    if matches!(
                        e.key,
                        "err.comp.ion" | "err.comp.element" | "err.comp.unknown" | "err.comp.range"
                    ) =>
                {
                    return Err(e)
                }
                Err(e) => {
                    o.raw(",\"formula\":null,\"error\":").str(e.key);
                }
            }
            o.raw("}");
            Ok(o.0)
        })
        .collect()
}

/// The object of a feature whose MS2 scan `ms2` lost 13CO2: a possible labelled standard, so its unlabelled formula is no longer the choice.
fn with_loss<'a>(f: &'a str, ms2: &str) -> Cow<'a, str> {
    let lost = LABELLED
        .iter()
        .any(|(id, _)| ms2.contains(&format!("{{\"id\":\"{id}\"")));
    let Some((head, _)) = f.split_once(",\"formula\":").filter(|_| lost) else {
        return Cow::Borrowed(f);
    };
    if f.contains(",\"labelled\":{") {
        let (one, both) = ("[\"native\"]", "[\"native\",\"loss_13CO2\"]");
        return Cow::Owned(f.replacen(one, both, 1));
    }
    let v = json::parse(f.as_bytes()).unwrap_or(Value::Null);
    let mut o = Out::default();
    o.raw(head);
    label::fields(
        &mut o,
        None,
        true,
        v.get("formula").and_then(Value::str),
        v.get("candidates").and_then(Value::f64).unwrap_or(0.0) as i64,
    );
    o.raw("}");
    Cow::Owned(o.0)
}

fn hits(out: &mut Out, key: &str, h: &[Hit], loss: bool) {
    out.raw(",\"").raw(key).raw("\":[");
    for (i, x) in h.iter().enumerate() {
        out.raw(if i > 0 { "," } else { "" })
            .raw("{\"id\":")
            .str(x.id)
            .raw(",\"label\":")
            .str(x.label);
        out.raw(if loss { ",\"dm\":" } else { ",\"mz\":" })
            .num(round(x.expected, 6));
        out.raw(",\"observed\":")
            .num(round(x.observed, 6))
            .raw(",\"ppm\":")
            .num(round(x.ppm, 3));
        out.raw(",\"rel\":").num(round(x.rel, 2)).raw("}");
    }
    out.raw("]");
}

/// The object of the scan chosen for a feature: where it is, how it was chosen and its evidence.
fn scan_text(file: &str, tested: usize, s: (usize, &str, f64, f64), ev: &Evidence) -> String {
    let mut o = Out::default();
    o.raw("{\"file\":")
        .str(file)
        .raw(",\"scan\":")
        .int(s.0 as i64 + 1)
        .raw(",\"id\":")
        .str(s.1);
    o.raw(",\"rt\":")
        .num(s.2)
        .raw(",\"precursor\":")
        .num(s.3)
        .raw(",\"scans_tested\":")
        .int(tested as i64);
    o.raw(",\"evidence\":")
        .int(ev.n() as i64)
        .raw(",\"peaks\":")
        .int(ev.peaks as i64);
    hits(&mut o, "fragments", &ev.frags, false);
    hits(&mut o, "losses", &ev.losses, true);
    o.raw(",\"cf2_pairs\":").int(ev.cf2 as i64).raw("}");
    o.0
}

/// The rows of one MS2 file (`name`, `data`): for each feature the best scan of this file, as `position TAB evidence TAB object`. The scans that count are the MS2 of the
/// ion of the feature (`Ms2Scan::is_of`) whose RT is within `rt_tol` min of the feature; the `scans` nearest in RT are searched and
/// the one with the most evidence wins (the nearest on a tie). A file whose decoding does not fit in `cap` bytes is refused (`error.memoryBudget`, phase `read`).
pub fn pfas_ms2_rows(
    params: &[(String, Value)],
    table: &[u8],
    name: &str,
    data: &mut Data,
    (held, cap): (usize, usize),
) -> Result<Vec<String>> {
    let (p, t) = (Params::from_params(params), read_table(table)?);
    let rows_of = examined(&t, p.max_features);
    let targets: Vec<Target> = rows_of
        .iter()
        .map(|&n| {
            let (_, mz, rt) = feature(&t, n);
            let tol = mz * p.tol_ppm * 4.0 / 3.0 * 1e-6;
            Target { mz, rt, tol }
        })
        .collect();
    let scans = scans_of(data, held, cap, p.pol(), &targets)?;
    let ms2 = scans.ms2;
    let mut rows = Vec::new();
    for (at, (&Target { mz, rt, .. }, ms1)) in targets.iter().zip(&scans.ms1).enumerate() {
        if let Some((ratio, m)) = chlorine::ratio(ms1) {
            rows.push(chlorine_row::row(at, m, ratio));
        }
        let mut cand: Vec<(f64, usize)> = ms2
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.is_of(mz, p.prec_tol) && (rt.is_nan() || (s.rt - rt).abs() <= p.rt_tol)
            })
            .map(|(j, s)| (if rt.is_nan() { 0.0 } else { (s.rt - rt).abs() }, j))
            .collect();
        cand.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut best: Option<(usize, Evidence)> = None;
        for &(_, j) in cand.iter().take(p.scans) {
            let s = &ms2[j];
            let tol = Tol {
                ppm: p.ms2_tol_ppm,
                da: p.ms2_tol_da,
            };
            let ev = search(
                &s.mz,
                &s.y,
                mz,
                charge(&t, rows_of[at]),
                p.pol(),
                tol,
                p.min_rel,
            );
            if best.as_ref().is_none_or(|b| ev.n() > b.1.n()) {
                best = Some((j, ev));
            }
        }
        if let Some((j, ev)) = best {
            let s = &ms2[j];
            let text = scan_text(
                stem(name),
                cand.len().min(p.scans),
                (s.index, &s.id, s.rt, s.prec.unwrap_or(mz)),
                &ev,
            );
            rows.push(format!("{at}\t{}\t{text}", ev.n()));
        }
    }
    Ok(rows)
}

/// The `pfas/1` text from the objects of `pfas_features` and the rows of every file (`pfas_ms2_rows`, in the order of the files): a feature takes the scan with the most evidence
/// over the files (the first file on a tie). `table` gives the number of its rows, so a reader sees when some were left out.
pub fn pfas_join(
    params: &[(String, Value)],
    table: &[u8],
    features: &[String],
    ms2: &[String],
    n_files: usize,
) -> Result<String> {
    let (p, t) = (Params::from_params(params), read_table(table)?);
    let mut best: Vec<Option<(usize, &str)>> = vec![None; features.len()];
    // the M+2 ratio of each feature in the file where its ion is strongest
    let mut m2: Vec<Option<(f64, f64)>> = vec![None; features.len()];
    for r in ms2 {
        let mut it = r.splitn(3, '\t');
        let (Some(n), Some(e), Some(o)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let Ok(n) = n.parse::<usize>() else {
            continue;
        };
        if e == chlorine_row::TAG {
            chlorine_row::keep(&mut m2, n, o);
            continue;
        }
        let Ok(e) = e.parse::<usize>() else {
            continue;
        };
        if n < best.len() && best[n].is_none_or(|b| e > b.0) {
            best[n] = Some((e, o));
        }
    }
    let mut o = Out::default();
    o.raw("{\"format\":\"pfas/1\",\"algorithm\":\"pfas_evidence\",\"params\":");
    p.json(&mut o);
    o.raw(",\"choices\":[\"formula: among the candidates with at least min_f fluorines and one carbon, the smallest (3 ppm / tol_ppm)^2 + rings and double bonds (the first on a tie)\",");
    o.raw("\"labelled: an ion within 0.1 min of an ion with a formula, 2 to 14 times 13C - 12C heavier within tol_ppm and over 5 times its natural isotope in a sample, or an ion that loses more 13CO2 than CO2 in the MS2, is a possible labelled standard; its unlabelled formula is in instead_of, not in formula\",");
    o.raw("\"scan: among the MS2 scans of each file that selected the ion within prec_tol (a window over 5 m/z, as in DIA: that holds it) and rt_tol, the scans nearest in RT are searched and the one with the most evidence wins (the first on a tie)\",");
    o.raw("\"chlorine: when the MS1 scans within 0.1 min of a feature (the file where its ion is strongest) show an M+2 of 0.25-0.46 or 0.57-0.78 of the ion, the same along the peak, one or two chlorines, the formula is searched again with them (default elements only); the one replaced is in chlorine.instead_of\",");
    o.raw("\"features: a table with more than max_features rows keeps those with the largest area in any sample (the first rows when it has no area)\",");
    o.raw(
        "\"evidence: fragments + losses + 1 when there is a CF2 ladder; hints, never a label\"],",
    );
    o.raw("\"ms2_files\":")
        .int(n_files as i64)
        .raw(",\"table_features\":")
        .int(t.rows.len() as i64)
        .raw(",\"features\":[");
    for (i, f) in features.iter().enumerate() {
        let f = match m2[i] {
            Some((_, ratio)) => chlorine_row::apply(&p, f, ratio)?,
            None => f.clone(),
        };
        let f = with_loss(&f, best[i].map_or("", |b| b.1));
        o.raw(if i > 0 { "," } else { "" })
            .raw(f.strip_suffix('}').unwrap_or(&f));
        o.raw(",\"ms2\":")
            .raw(best[i].map_or("null", |b| b.1))
            .raw("}");
    }
    o.raw("]}");
    Ok(o.0)
}

/// `pfas/1` over whole files: the plain-bytes test of the `.wasm`.
pub fn pfas_text(
    params: &[(String, Value)],
    table: &[u8],
    files: &[Named],
    cap: usize,
) -> Result<String> {
    let names: Vec<&str> = files.iter().map(|f| f.0).collect();
    pfas_read(params, table, &names, |k| Ok(files[k].1.into()), cap)
}

/// `pfas/1` with one MS2 file in memory at a time (`read(k)` gives the bytes of `names[k]`): the CLI route, so a series needs the memory of its largest file.
pub fn pfas_read<'a>(
    params: &[(String, Value)],
    table: &[u8],
    names: &[&str],
    read: impl Fn(usize) -> Result<Cow<'a, [u8]>>,
    cap: usize,
) -> Result<String> {
    let features = pfas_features(params, table)?;
    if features.is_empty() {
        return Err(Error::new("err.pfas.empty"));
    }
    let mut rows = Vec::new();
    for (k, name) in names.iter().enumerate() {
        let bytes = read(k)?;
        let held = bytes.len();
        let mut data = Data::Bytes(&bytes);
        rows.extend(pfas_ms2_rows(params, table, name, &mut data, (held, cap))?);
    }
    pfas_join(params, table, &features, &rows, names.len())
}

/// `pfas-plan/1` for `--dry-run`: the parameters with their defaults, the files, how many features would be looked at; nothing is computed.
pub fn pfas_plan(params: &[(String, Value)], table: &[u8], files: &[&str]) -> Result<String> {
    let (p, t) = (Params::from_params(params), read_table(table)?);
    let mut o = Out::default();
    o.raw("{\"format\":\"pfas-plan/1\",\"params\":");
    p.json(&mut o);
    o.raw(",\"features\":")
        .int(t.rows.len() as i64)
        .raw(",\"examined\":")
        .int(t.rows.len().min(p.max_features) as i64);
    o.raw(",\"ms2_files\":[");
    for (i, f) in files.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(stem(f));
    }
    o.raw("]}");
    Ok(o.0)
}

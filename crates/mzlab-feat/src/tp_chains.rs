//! `tp.chains@1`: the table of a products search from a polymer (`tp.generate` of chains, `quant.targets`): one row per product with its chain length, end
//! groups, loss and reaction, the area in each file and whether it is a real signal; and the series, the products of one family whose retention time follows `n`.
//! Takes the texts of the three steps and returns CSV and JSON: `flow run` (`mzlab-cli`) and the `.wasm` `flowtab` run this one function.

use std::collections::{BTreeMap, BTreeSet};

use mzlab_core::csv_out::{csv_cell, csv_cells, csv_text};
use mzlab_core::csv_safe::{records, strip_guard};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, round, Out, Value};

use crate::flow_ms2::json_params;
use crate::flow_screen_suspects::polymer::{longest, parse_label, Member, SHORTEST_SERIES};

/// A target whose m/z the union took from this hypothesis (both are rounded).
const SAME_MZ: f64 = 1e-4;

/// The defaults of the two limits of a hit, as `steps/chains.rs` declares them.
pub const MIN_SN: f64 = 10.0;
pub const MIN_POINTS: f64 = 7.0;

/// The two texts of the step.
pub struct Made {
    pub csv: String,
    pub json: String,
}

/// What `quant.targets` said of one target in one file.
#[derive(Clone, Default)]
struct Cell {
    area: Option<f64>,
    rt: Option<f64>,
    state: &'static str,
}

struct Areas {
    files: Vec<String>,
    cells: BTreeMap<(usize, String), Cell>,
}

/// One name of one product: its chain, the reaction, the formula and the target that was measured.
struct Row {
    polymer: String,
    ends: String,
    loss: (String, u32),
    reaction: String,
    n: u32,
    formula: String,
    adduct: String,
    mz: f64,
    target: String,
    /// Names of chains and products that share this formula: the signal cannot say which.
    shared: usize,
    state: &'static str,
    rt: Option<f64>,
    series: usize,
    /// The row of the feature table with this signal, when the table has one.
    feature: Option<String>,
}

type Family = (String, String, (String, u32), String);

struct Series {
    family: Family,
    rises: bool,
    members: Vec<Member>,
    present: usize,
    expected: usize,
    missing: Vec<u32>,
    /// Members whose signal no series before this one (the simpler ones) has; 0: the series is another reading of signals already explained.
    own: usize,
}

fn input(what: &str) -> Error {
    Error::new("err.tp.chains").with("value", what)
}

/// The step on its texts: the parameters as JSON, the registry of `tp.generate`, the `union/1` of `features.union` and the CSV of `quant.targets`.
pub fn chains_text(params: &str, hypotheses: &[u8], union: &[u8], areas: &[u8]) -> Result<Made> {
    chains_of(&json_params(params)?, hypotheses, union, areas)
}

pub fn chains_of(
    params: &[(String, Value)],
    hypotheses: &[u8],
    union: &[u8],
    areas: &[u8],
) -> Result<Made> {
    let limit = |name: &str, default: f64| {
        let v = params.iter().find(|p| p.0 == name).and_then(|p| p.1.f64());
        v.unwrap_or(default)
    };
    let (min_sn, min_points) = (limit("min_sn", MIN_SN), limit("min_points", MIN_POINTS));
    let measured = read_areas(areas, min_sn, min_points)?;
    let (targets, features) = targets_of(union)?;
    let mut rows = rows_of(hypotheses, &targets)?;
    for r in &mut rows {
        (r.state, r.rt) = judge(&measured, &r.target);
        r.feature = r.rt.and_then(|rt| features.row(r.mz, rt));
    }
    let series = series_of(&mut rows);
    crate::sortc::any_by(&mut rows, |a, b| {
        (rank(a.state).cmp(&rank(b.state)))
            .then_with(|| a.polymer.cmp(&b.polymer))
            .then_with(|| a.reaction.cmp(&b.reaction))
            .then_with(|| a.ends.cmp(&b.ends))
            .then_with(|| a.loss.cmp(&b.loss))
            .then(a.n.cmp(&b.n))
    });
    Ok(Made {
        csv: table(&rows, &series, &measured),
        json: document((min_sn, min_points), &rows, &series, &measured),
    })
}

fn rank(state: &str) -> u8 {
    match state {
        "hit" => 0,
        "weak" => 1,
        _ => 2,
    }
}

/// `file,id,area,height,sn,rt,flag,state,points,...`: a detected peak is a hit when its S/N and number of points reach the two limits, else weak.
fn read_areas(text: &[u8], min_sn: f64, min_points: f64) -> Result<Areas> {
    let text = std::str::from_utf8(text).map_err(|_| input("areas"))?;
    let mut lines = records(text).map(|(_, l)| csv_cells(l));
    let head = lines.next().ok_or_else(|| input("areas"))?;
    let col = |name: &str| {
        head.iter()
            .position(|h| h == name)
            .ok_or_else(|| input(name))
    };
    let [file, id, area, sn, rt, state, points] = [
        col("file")?,
        col("id")?,
        col("area")?,
        col("sn")?,
        col("rt")?,
        col("state")?,
        col("points")?,
    ];
    let mut out = Areas {
        files: Vec::new(),
        cells: BTreeMap::new(),
    };
    for l in lines.filter(|l| l.len() == head.len()) {
        let name = strip_guard(&l[file]).to_string();
        let at = match out.files.iter().position(|f| *f == name) {
            Some(at) => at,
            None => {
                out.files.push(name);
                out.files.len() - 1
            }
        };
        let number = |c: usize| l[c].parse::<f64>().ok();
        let strong = number(sn).is_some_and(|v| v >= min_sn)
            && number(points).is_some_and(|v| v >= min_points);
        let cell = Cell {
            area: number(area),
            rt: number(rt),
            state: match (l[state] == "absent", strong) {
                (true, _) => "absent",
                (false, true) => "hit",
                (false, false) => "weak",
            },
        };
        out.cells.insert((at, l[id].clone()), cell);
    }
    Ok(out)
}

/// The rows of the feature table (the other series of the union), with the tolerances the union joined rows by. Its targets cannot say which of
/// them a chain is: the registry has no retention time, so the peak `quant.targets` measured picks the row.
struct Features {
    da: f64,
    rt_tol: f64,
    /// m/z, RT and row id.
    rows: Vec<(f64, f64, String)>,
}

impl Features {
    /// The row nearest in time among those within both tolerances.
    fn row(&self, mz: f64, rt: f64) -> Option<String> {
        let mut best: Option<(f64, &String)> = None;
        for (m, t, id) in &self.rows {
            let off = (t - rt).abs();
            if (m - mz).abs() <= self.da && off <= self.rt_tol && best.is_none_or(|b| off < b.0) {
                best = Some((off, id));
            }
        }
        best.map(|b| b.1.clone())
    }
}

/// The m/z and target id of every row the first series (the suspects table) gave to `features.union`, and the rows of the other series.
fn targets_of(union: &[u8]) -> Result<(Vec<(f64, String)>, Features)> {
    let v = json::parse(union)?;
    let list = |v: &Value, k: &str| v.get(k).map(|a| a.arr().to_vec()).unwrap_or_default();
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::str).map(String::from);
    let param = |k: &str| v.get("params").and_then(|p| p.get(k)).and_then(Value::f64);
    let first = list(&v, "series")
        .first()
        .and_then(|s| text(s, "name"))
        .ok_or_else(|| input("union"))?;
    let mut out = Vec::new();
    let mut features = Features {
        da: param("da").ok_or_else(|| input("union"))?,
        rt_tol: param("rt_tol").ok_or_else(|| input("union"))?,
        rows: Vec::new(),
    };
    for t in list(&v, "targets") {
        let id = text(&t, "id").ok_or_else(|| input("union"))?;
        for m in list(&t, "members") {
            let number = |k: &str| m.get(k).and_then(Value::f64);
            let Some(mz) = number("mz") else { continue };
            if text(&m, "series").as_deref() == Some(first.as_str()) {
                out.push((mz, id.clone()));
            } else if let (Some(rt), Some(row)) = (number("rt"), text(&m, "id")) {
                features.rows.push((mz, rt, row));
            }
        }
    }
    crate::sortc::any_by(&mut out, |a, b| a.0.total_cmp(&b.0));
    Ok((out, features))
}

/// One row for every chain name a hypothesis has: its label and the names in `alternatives` (`FORMULA (label)`).
fn rows_of(hypotheses: &[u8], targets: &[(f64, String)]) -> Result<Vec<Row>> {
    let v = json::parse(hypotheses)?;
    let list = v.get("hypotheses").ok_or_else(|| input("hypotheses"))?;
    let mut out = Vec::new();
    for h in list.arr() {
        let text = |k: &str| h.get(k).and_then(Value::str).unwrap_or("").to_string();
        let Some(mz) = h.get("mz").and_then(Value::f64) else {
            continue;
        };
        let at = targets.partition_point(|t| t.0 < mz - SAME_MZ);
        let Some(target) = targets.get(at).filter(|t| (t.0 - mz).abs() <= SAME_MZ) else {
            continue;
        };
        let other = h.get("alternatives").map(Value::arr).unwrap_or_default();
        let mut names = vec![text("label")];
        names.extend(
            other
                .iter()
                .filter_map(Value::str)
                .filter_map(|a| Some(a.split_once(" (")?.1.strip_suffix(')')?.to_string())),
        );
        let shared = names.len();
        for name in &names {
            let Some((o, reaction)) = parse_label(name) else {
                continue;
            };
            out.push(Row {
                polymer: o.polymer.clone(),
                ends: o.ends.clone(),
                loss: o.loss.clone(),
                reaction: reaction.to_string(),
                n: o.n,
                formula: text("formula"),
                adduct: text("adduct"),
                mz,
                target: target.1.clone(),
                shared,
                state: "absent",
                rt: None,
                series: 0,
                feature: None,
            });
        }
    }
    if out.is_empty() {
        return Err(input("hypotheses"));
    }
    Ok(out)
}

/// The best state of a target over the files, and the time of its largest peak of that state.
fn judge(a: &Areas, target: &str) -> (&'static str, Option<f64>) {
    let mut best: (&'static str, f64, Option<f64>) = ("absent", 0.0, None);
    for f in 0..a.files.len() {
        let Some(c) = a.cells.get(&(f, target.to_string())) else {
            continue;
        };
        let area = c.area.unwrap_or(0.0);
        if rank(c.state) < rank(best.0) || (c.state == best.0 && area > best.1) {
            best = (c.state, area, c.rt);
        }
    }
    (best.0, if best.0 == "absent" { None } else { best.2 })
}

fn family(r: &Row) -> Family {
    (
        r.polymer.clone(),
        r.reaction.clone(),
        r.loss.clone(),
        r.ends.clone(),
    )
}

/// The families whose hits elute in the order of `n` (three or more lengths), and the number of its series on each row that is in one.
fn series_of(rows: &mut [Row]) -> Vec<Series> {
    let mut families: BTreeMap<Family, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        families.entry(family(r)).or_default().push(i);
    }
    let mut out = Vec::new();
    for (key, at) in families {
        let mut hits: Vec<Member> = at
            .iter()
            .filter(|&&i| rows[i].state == "hit")
            .filter_map(|&i| Some((rows[i].n, rows[i].rt?, i)))
            .collect();
        crate::sortc::any_by(&mut hits, |a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let (up, down) = (longest(&hits, true), longest(&hits, false));
        let rises = up.len() >= down.len();
        let members = if rises { up } else { down };
        if members.len() < SHORTEST_SERIES {
            continue;
        }
        let asked: BTreeSet<u32> = at.iter().map(|&i| rows[i].n).collect();
        let seen: BTreeSet<u32> = hits.iter().map(|m| m.0).collect();
        out.push(Series {
            family: key,
            rises,
            present: seen.len(),
            expected: asked.len(),
            missing: asked.difference(&seen).copied().collect(),
            members,
            own: 0,
        });
    }
    // the simplest explanation first: no reaction, then no loss, then the longer series
    crate::sortc::any_by(&mut out, |a, b| {
        let key = |s: &Series| (!s.family.1.is_empty(), s.family.2 .1 > 0);
        key(a)
            .cmp(&key(b))
            .then(b.members.len().cmp(&a.members.len()))
            .then_with(|| a.family.cmp(&b.family))
    });
    let mut explained: BTreeSet<String> = BTreeSet::new();
    for (i, s) in out.iter_mut().enumerate() {
        let targets: BTreeSet<String> =
            s.members.iter().map(|m| rows[m.2].target.clone()).collect();
        s.own = targets.difference(&explained).count();
        explained.extend(targets);
        for m in &s.members {
            rows[m.2].series = i + 1;
        }
    }
    out
}

fn loss_text(loss: &(String, u32)) -> String {
    match loss {
        (_, 0) => String::new(),
        (m, 1) => m.clone(),
        (m, k) => format!("{k} {m}"),
    }
}

fn number(v: Option<f64>, places: usize) -> String {
    v.map(|v| round(v, places).to_string()).unwrap_or_default()
}

fn table(rows: &[Row], series: &[Series], a: &Areas) -> String {
    let mut out = String::from(
        "polymer,n,ends,loss,reaction,formula,adduct,mz,rt,state,series,series_present,series_expected,series_own,shared,target",
    );
    for f in &a.files {
        for k in ["area", "state"] {
            out.push(',');
            out.push_str(&csv_text(&format!("datafile:{f}:{k}"), ','));
        }
    }
    out.push('\n');
    for r in rows {
        let s = r.series.checked_sub(1).map(|i| &series[i]);
        let count = |v: Option<usize>| v.map(|v| v.to_string()).unwrap_or_default();
        let cells = [
            csv_text(&r.polymer, ','),
            r.n.to_string(),
            csv_text(&r.ends, ','),
            csv_text(&loss_text(&r.loss), ','),
            csv_text(&r.reaction, ','),
            csv_text(&r.formula, ','),
            csv_cell(&r.adduct, ','),
            number(Some(r.mz), 5),
            number(r.rt, 4),
            r.state.to_string(),
            count(s.map(|_| r.series)),
            count(s.map(|s| s.present)),
            count(s.map(|s| s.expected)),
            count(s.map(|s| s.own)),
            r.shared.to_string(),
            csv_cell(&r.target, ','),
        ];
        out.push_str(&cells.join(","));
        for f in 0..a.files.len() {
            let cell = a.cells.get(&(f, r.target.clone())).cloned();
            let cell = cell.unwrap_or_default();
            out.push(',');
            out.push_str(&number(cell.area, 1));
            out.push(',');
            out.push_str(cell.state);
        }
        out.push('\n');
    }
    out
}

fn document(limits: (f64, f64), rows: &[Row], series: &[Series], a: &Areas) -> String {
    let count = |state: &str| rows.iter().filter(|r| r.state == state).count() as i64;
    let mut o = Out::default();
    o.raw("{\"format\":\"tp-chains/1\",\"params\":{\"min_sn\":")
        .num(limits.0)
        .raw(",\"min_points\":")
        .num(limits.1)
        .raw("},\"counts\":{\"rows\":")
        .int(rows.len() as i64)
        .raw(",\"hits\":")
        .int(count("hit"))
        .raw(",\"signals\":")
        .int(signals(rows))
        .raw(",\"weak\":")
        .int(count("weak"))
        .raw(",\"series\":")
        .int(series.len() as i64)
        .raw("},\"files\":[");
    for (i, f) in a.files.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(f);
    }
    o.raw("],\"series\":[");
    for (i, s) in series.iter().enumerate() {
        write_series(&mut o, i, s);
    }
    o.raw("],\"rows\":[");
    for (i, r) in rows.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        write_row(&mut o, r, a);
    }
    o.raw("]}\n");
    o.0
}

/// The measured targets that are a hit (several names can read one signal).
fn signals(rows: &[Row]) -> i64 {
    let hits = rows.iter().filter(|r| r.state == "hit");
    hits.map(|r| &r.target).collect::<BTreeSet<_>>().len() as i64
}

fn write_series(o: &mut Out, i: usize, s: &Series) {
    let (polymer, reaction, loss, ends) = &s.family;
    o.raw(if i > 0 { "," } else { "" })
        .raw("{\"series\":")
        .int(i as i64 + 1)
        .raw(",\"polymer\":")
        .str(polymer)
        .raw(",\"ends\":")
        .str(ends)
        .raw(",\"loss\":")
        .str(&loss_text(loss))
        .raw(",\"reaction\":")
        .str(reaction)
        .raw(",\"rt\":")
        .str(if s.rises { "rises" } else { "falls" })
        .raw(",\"present\":")
        .int(s.present as i64)
        .raw(",\"expected\":")
        .int(s.expected as i64)
        .raw(",\"own\":")
        .int(s.own as i64)
        .raw(",\"missing\":[");
    for (j, n) in s.missing.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" }).int(i64::from(*n));
    }
    o.raw("],\"members\":[");
    for (j, (n, rt, _)) in s.members.iter().enumerate() {
        o.raw(if j > 0 { "," } else { "" })
            .raw("{\"n\":")
            .int(i64::from(*n))
            .raw(",\"rt\":")
            .num(round(*rt, 4))
            .raw("}");
    }
    o.raw("]}");
}

fn write_row(o: &mut Out, r: &Row, a: &Areas) {
    o.raw("{\"polymer\":")
        .str(&r.polymer)
        .raw(",\"n\":")
        .int(i64::from(r.n))
        .raw(",\"ends\":")
        .str(&r.ends)
        .raw(",\"loss\":")
        .str(&loss_text(&r.loss))
        .raw(",\"reaction\":")
        .str(&r.reaction)
        .raw(",\"formula\":")
        .str(&r.formula)
        .raw(",\"adduct\":")
        .str(&r.adduct)
        .raw(",\"mz\":")
        .num(round(r.mz, 5));
    if let Some(rt) = r.rt {
        o.raw(",\"rt\":").num(round(rt, 4));
    }
    o.raw(",\"state\":").str(r.state);
    if r.series > 0 {
        o.raw(",\"series\":").int(r.series as i64);
    }
    o.raw(",\"shared\":")
        .int(r.shared as i64)
        .raw(",\"target\":")
        .str(&r.target);
    if let Some(row) = &r.feature {
        o.raw(",\"feature\":").str(row);
    }
    o.raw(",\"files\":[");
    for f in 0..a.files.len() {
        let cell = a.cells.get(&(f, r.target.clone())).cloned();
        let cell = cell.unwrap_or_default();
        o.raw(if f > 0 { "," } else { "" })
            .raw("{\"state\":")
            .str(cell.state);
        if let Some(area) = cell.area {
            o.raw(",\"area\":").num(round(area, 1));
        }
        o.raw("}");
    }
    o.raw("]}");
}

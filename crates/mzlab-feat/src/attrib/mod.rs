//! The attribution table (`attrib/1`): one document that the site, the app and the CLI read. One row per aligned ion signal (or per transition peak); the
//! family (adducts, isotopes) is a view above it and nothing is summed silently. Four views over the same rows: Overview, Measures (one cell per file),
//! Evidence and Review (the decisions of the chemist). Rows are named by `row_uid`, files by `file_uid` (`keys`), so a decision follows its row.
//! A cell is `detected`, `targeted`, `filled`, `absent` or `not acquired`; a filled cell is never a detection and a measured zero stays zero.
//! `error` and `not processed` are in `STATES` for the run record that will carry them; the table itself never holds them.

pub mod decide;
mod from_annot;
pub(crate) use from_annot::MAX_ALTERNATIVES;
mod history;
pub(crate) mod hit_name;
pub mod keys;
pub mod returned;
mod route;

use mzlab_core::budget::sha256_hex;
use mzlab_core::json::Out;

use crate::aligned::{no_peak, Aligned, CELL_DETECTED, CELL_FILLED, CELL_NA, CELL_TARGETED};
use crate::filters_blank::{blank_level, covers, BlankOpts};
use crate::filters_nts::reference_blanks;
use crate::rowident::adduct_names;
use crate::samples::Sample;
use crate::tp_block::status_word;
use crate::view::Order;
use decide::Decisions;

pub const SCHEMA: &str = "attrib/1";
/// The words of a cell, in the order of the schema.
pub const STATES: [&str; 7] = [
    "detected",
    "targeted",
    "filled",
    "absent",
    "not acquired",
    "error",
    "not processed",
];

/// The word of a cell state of the table.
pub fn state_word(state: u8) -> &'static str {
    match state {
        CELL_DETECTED => STATES[0],
        CELL_TARGETED => STATES[1],
        CELL_FILLED => STATES[2],
        CELL_NA => STATES[4],
        _ => STATES[3],
    }
}

/// What an identification step says of a row (`identities` of the request); a row nobody names is `Unknown`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ident {
    pub(crate) level: String,
    pub(crate) name: String,
    pub(crate) alternatives: Vec<String>,
    pub(crate) polarity: String,
    /// The rival compounds of the best hit and why each lost (`rivals` of `annot/1`), as the step wrote them.
    pub(crate) rivals: Vec<Rival>,
}

/// One rival: its name, score, the gates it fails and the reason (`lower_score` or `gates`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Rival {
    pub(crate) name: String,
    pub(crate) score: Option<f64>,
    pub(crate) failed: Vec<String>,
    pub(crate) why: String,
}

/// The area of a peak the detection found: nothing for a filled or an empty cell.
fn found_area(t: &Aligned, r: usize, f: usize) -> Option<f64> {
    let c = t.cell(r, f);
    (!no_peak(t.state[c]) && t.state[c] != CELL_FILLED).then(|| t.area[c])
}

fn mean_area(t: &Aligned, r: usize, files: &[usize]) -> Option<f64> {
    let v: Vec<f64> = files.iter().filter_map(|&f| found_area(t, r, f)).collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// The text a decision is tied to: what the chemist sees of a row besides its position. A change of any of it drops the decision.
pub(crate) fn evidence_of(t: &Aligned, r: usize, who: &Ident) -> String {
    let (neutral, ion) = if t.ident.is_empty() {
        (f64::NAN, 0)
    } else {
        (t.ident.neutral[r], t.ident.ion[r])
    };
    let (m2, pu) = if t.meta.is_empty() {
        (u32::MAX, -1.0)
    } else {
        (t.meta.ms2_file[r], t.meta.ms2_purity[r])
    };
    let text = format!(
        "evidence/1\0{}\0{}\0{}\0{:016x}\0{ion}\0{m2}\0{:.2}",
        who.level,
        who.name,
        who.alternatives.join("|"),
        neutral.to_bits(),
        pu
    );
    sha256_hex(text.as_bytes())[..20].to_string()
}

/// The adduct of a row and its polarity: the identification step says the polarity; without it the charge of the adduct does.
fn adduct_and_polarity<'a>(
    t: &Aligned,
    r: usize,
    who: &'a Ident,
) -> (Option<&'static str>, &'a str) {
    let adduct = t
        .ident
        .ion
        .get(r)
        .copied()
        .filter(|&i| i > 0)
        .map(|i| adduct_names()[usize::from(i) - 1]);
    let pol = match (who.polarity.as_str(), adduct) {
        ("", Some(a)) if a.ends_with('+') => "positive",
        ("", Some(a)) if a.ends_with('-') => "negative",
        (p, _) => p,
    };
    (adduct, pol)
}

/// The best MS2 of a row: its file and purity, or `null`.
fn ms2_of(t: &Aligned, r: usize, o: &mut Out) {
    match t
        .meta
        .ms2_file
        .get(r)
        .copied()
        .filter(|&f| f != crate::aligned::NO_FILE)
    {
        Some(f) => o
            .raw("{\"file\":")
            .int(i64::from(f))
            .raw(",\"purity\":")
            .num(f64::from(t.meta.ms2_purity[r]))
            .raw("}"),
        None => o.raw("null"),
    };
}

/// The rows of the table with what the views need to write them.
struct Views<'a> {
    t: &'a Aligned,
    who: &'a [(u32, Ident)],
    rows_uid: Vec<String>,
    evid: Vec<String>,
    blanks: Vec<usize>,
    real: Vec<usize>,
    active: usize,
    /// The rows in the order of the answer.
    order: Vec<usize>,
}

impl Views<'_> {
    /// The mean of a row over some files as the blank filter takes it: a file without a peak counts as 0. `None` when no file measured the row.
    fn mean_level(&self, r: usize, files: &[usize]) -> Option<f64> {
        if !files.iter().any(|&f| covers(self.t, r, f)) {
            return None;
        }
        let opts = BlankOpts {
            detected_only: true,
            ..BlankOpts::default()
        };
        // no factor is read in area, so this cannot fail
        blank_level(self.t, None, &opts, r, files).ok()
    }

    fn ident_of(&self, r: usize) -> Ident {
        let id = self.t.id(r);
        self.who
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, x)| x.clone())
            .unwrap_or_default()
    }

    /// The Overview: one entry per row.
    fn overview(&self, o: &mut Out) {
        let t = self.t;
        for (i, &r) in self.order.iter().enumerate() {
            let who = self.ident_of(r);
            let (d, ta, fi) = t.state_counts(r);
            let cell = t.cell(r, self.active.min(t.n_files.saturating_sub(1)));
            let shown = t.n_files > 0 && !no_peak(t.state[cell]);
            // `blank_ratio` is mean blank over mean sample; `sample_to_blank` is the number a reader sees: the largest sample over the blank
            let br = match (mean_area(t, r, &self.blanks), mean_area(t, r, &self.real)) {
                (Some(b), Some(s)) if s > 0.0 => Some(b / s),
                _ => None,
            };
            let blank = self.mean_level(r, &self.blanks);
            let found = self.real.iter().filter_map(|&f| found_area(t, r, f));
            let sb = blank
                .filter(|&b| b > 0.0)
                .and_then(|b| Some(found.reduce(f64::max)? / b));
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"id\":")
                .int(i64::from(t.id(r)))
                .raw(",\"row_uid\":")
                .str(&self.rows_uid[r])
                .raw(",\"level\":");
            if who.level.is_empty() {
                o.raw("null")
            } else {
                o.str(&who.level)
            };
            o.raw(",\"name\":")
                .str(if who.name.is_empty() {
                    "Unknown"
                } else {
                    &who.name
                })
                .raw(",\"alternatives\":[");
            for (i, a) in who.alternatives.iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" }).str(a);
            }
            o.raw("],\"mz\":").num(t.mz[r]);
            if let Some(q3) = t.q3.get(r) {
                o.raw(",\"q3\":").num(*q3);
            }
            let (adduct, pol) = adduct_and_polarity(t, r, &who);
            o.raw(",\"rt\":").num(t.rt[r]).raw(",\"polarity\":");
            if pol.is_empty() {
                o.raw("null")
            } else {
                o.str(pol)
            };
            o.raw(",\"adduct\":");
            match adduct {
                Some(a) => o.str(a),
                None => o.raw("null"),
            };
            o.raw(",\"area\":");
            if shown {
                o.num(t.area[cell])
            } else {
                o.raw("null")
            };
            o.raw(",\"detected\":")
                .int(i64::from(d))
                .raw(",\"targeted\":")
                .int(i64::from(ta))
                .raw(",\"filled\":")
                .int(i64::from(fi));
            o.raw(",\"files\":")
                .int(t.n_files as i64)
                .raw(",\"blank_ratio\":")
                .opt(br)
                .raw(",\"sample_mean\":")
                .opt(self.mean_level(r, &self.real))
                .raw(",\"blank_mean\":")
                .opt(blank)
                .raw(",\"sample_to_blank\":")
                .opt(sb)
                .raw(",\"ms2\":");
            ms2_of(t, r, o);
            o.raw(",\"tp\":")
                .str(t.tp.status.get(r).map_or("none", |&c| status_word(c)))
                .raw(",\"evidence\":")
                .str(&self.evid[r])
                .raw("}");
        }
    }

    /// The Measures: one cell per file in every row.
    fn measures(&self, o: &mut Out) {
        let t = self.t;
        for (i, &r) in self.order.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"id\":")
                .int(i64::from(t.id(r)))
                .raw(",\"cells\":[");
            let level = self.mean_level(r, &self.blanks).filter(|&b| b > 0.0);
            for f in 0..t.n_files {
                let to_blank = level
                    .filter(|_| self.real.contains(&f))
                    .and_then(|b| Some(found_area(t, r, f)? / b));
                let c = t.cell(r, f);
                let st = t.state[c];
                let on = !no_peak(st);
                o.raw(if f > 0 { "," } else { "" })
                    .raw("{\"state\":")
                    .str(state_word(st))
                    .raw(",\"area\":");
                if on {
                    o.num(t.area[c])
                } else {
                    o.raw("null")
                };
                o.raw(",\"height\":");
                if on {
                    o.num(f64::from(t.height[c]))
                } else {
                    o.raw("null")
                };
                o.raw(",\"apex\":")
                    .num(f64::from(t.apex_rt[c]))
                    .raw(",\"width\":")
                    .num(f64::from(t.width[c]))
                    .raw(",\"snr\":");
                match t.snr.get(c) {
                    Some(s) => o.num(f64::from(*s)),
                    None => o.raw("null"),
                };
                o.raw(",\"to_blank\":").opt(to_blank).raw("}");
            }
            o.raw("]}");
        }
    }

    /// The rivals of the best hit of a row and why each lost.
    fn rivals(&self, r: usize, o: &mut Out) {
        o.raw(",\"rivals\":[");
        for (i, v) in self.ident_of(r).rivals.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"name\":")
                .str(&v.name)
                .raw(",\"score\":")
                .opt(v.score)
                .raw(",\"why\":")
                .str(&v.why)
                .raw(",\"failed\":[");
            for (k, g) in v.failed.iter().enumerate() {
                o.raw(if k > 0 { "," } else { "" }).str(g);
            }
            o.raw("]}");
        }
        o.raw("]");
    }

    /// The Evidence of each row.
    fn evidence(&self, o: &mut Out) {
        let t = self.t;
        for (i, &r) in self.order.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"id\":")
                .int(i64::from(t.id(r)))
                .raw(",\"neutral_mass\":")
                .opt(t.ident.neutral.get(r).copied());
            if t.meta.is_empty() {
                o.raw(",\"quality\":null");
            } else {
                let m = t.meta.get(r);
                o.raw(",\"quality\":{\"rt_start\":")
                    .num(f64::from(m.rt_lo))
                    .raw(",\"rt_end\":")
                    .num(f64::from(m.rt_hi))
                    .raw(",\"shape\":")
                    .num(f64::from(m.q_shape));
                o.raw(",\"snr\":")
                    .num(f64::from(m.q_snr))
                    .raw(",\"m1_over_m\":")
                    .num(f64::from(m.iso_m1))
                    .raw("}");
            }
            self.rivals(r, o);
            o.raw(",\"detected_by_peak_finding\":")
                .raw(
                    if t.ident
                        .src
                        .get(r)
                        .is_some_and(|s| s & crate::aligned_meta::SRC_DETECTED != 0)
                    {
                        "true"
                    } else {
                        "false"
                    },
                )
                .raw("}");
        }
    }

    /// The Review: the decisions, each with the id its row has now.
    fn review(&self, o: &mut Out, decisions: &Decisions) {
        let t = self.t;
        for (n, d) in decisions.0.iter().enumerate() {
            let id = self
                .rows_uid
                .iter()
                .position(|u| *u == d.row_uid)
                .map_or(0, |r| t.id(r));
            o.raw(if n > 0 { "," } else { "" })
                .raw("{\"id\":")
                .int(i64::from(id))
                .raw(",\"row_uid\":")
                .str(&d.row_uid);
            for (k, v) in [
                ("proposed", &d.proposed),
                ("decided", &d.level),
                ("reason", &d.reason),
                ("date", &d.date),
                ("before", &d.before),
                ("after", &d.level),
            ] {
                o.raw(",").str(k).raw(":").str(v);
            }
            o.raw("}");
        }
    }

    /// The keys of the rows (`attrib-keys/1`).
    fn keys(&self, o: &mut Out) {
        o.raw(",\"keys\":{\"schema\":")
            .str(keys::SCHEMA)
            .raw(",\"rows\":[");
        for (r, u) in self.rows_uid.iter().enumerate() {
            o.raw(if r > 0 { "," } else { "" })
                .raw("{\"id\":")
                .int(i64::from(self.t.id(r)))
                .raw(",\"row_uid\":")
                .str(u)
                .raw("}");
        }
        o.raw("]}");
    }
}

/// The notices: the decisions dropped because their evidence changed, and the splits and merges that ask for a review.
fn notices(o: &mut Out, dropped: &[String], review: &[(String, &str)]) {
    let mut first = true;
    let mut sep = || if std::mem::take(&mut first) { "" } else { "," };
    for u in dropped {
        o.raw(sep())
            .raw("{\"code\":\"decision.dropped\",\"row_uid\":")
            .str(u)
            .raw("}");
    }
    for (u, kind) in review {
        o.raw(sep())
            .raw("{\"code\":\"decision.review\",\"kind\":")
            .str(kind)
            .raw(",\"row_uid\":")
            .str(u)
            .raw("}");
    }
}

/// `attrib/1` of a table. `who`: the identification of each row id; `decisions`: those of the run file (the ones whose evidence changed are dropped and
/// named in `notices`); `active`: the file whose area the Overview shows; `order`: the order of
/// the rows in Overview, Measures and Evidence. The table is not changed.
pub(crate) fn document(
    t: &Aligned,
    samples: &[Sample],
    who: &[(u32, Ident)],
    decisions: &mut Decisions,
    active: usize,
    order: Order,
) -> String {
    let uids: Vec<String> = samples.iter().map(keys::file_uid).collect();
    let (rows_uid, collisions) = keys::row_uids(t, &uids);
    let kind = |k: &str| -> Vec<usize> {
        (0..t.n_files)
            .filter(|&f| samples.get(f).is_some_and(|s| s.kind == k))
            .collect()
    };
    let mut v = Views {
        t,
        who,
        rows_uid,
        evid: Vec::new(),
        blanks: reference_blanks(samples),
        real: kind("sample"),
        active,
        order: order.all(t),
    };
    v.evid = (0..t.len())
        .map(|r| evidence_of(t, r, &v.ident_of(r)))
        .collect();
    let now: Vec<(String, String)> = v
        .rows_uid
        .iter()
        .cloned()
        .zip(v.evid.iter().cloned())
        .collect();
    let (history, review) = history::links(t, &uids, &v.rows_uid, decisions);
    let dropped = decisions.reconcile(&now);
    let mut o = Out::default();
    o.raw("{\"schema\":").str(SCHEMA).raw(",\"states\":[");
    for (i, s) in STATES.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(s);
    }
    o.raw("],\"files\":[");
    for (f, u) in uids.iter().enumerate() {
        o.raw(if f > 0 { "," } else { "" })
            .raw("{\"file\":")
            .str(samples.get(f).map_or("", |s| s.file.as_str()))
            .raw(",\"file_uid\":")
            .str(u)
            .raw("}");
    }
    o.raw("],\"collisions\":")
        .int(collisions as i64)
        .raw(",\"rows\":[");
    v.overview(&mut o);
    o.raw("],\"measures\":[");
    v.measures(&mut o);
    o.raw("],\"evidence\":[");
    v.evidence(&mut o);
    o.raw("],\"review\":[");
    v.review(&mut o, decisions);
    o.raw("],\"notices\":[");
    notices(&mut o, &dropped, &review);
    o.raw("],\"history\":")
        .raw(&history)
        .raw(",\"decisions\":")
        .raw(&decisions.to_json());
    v.keys(&mut o);
    if order != Order::Table {
        // where each entry of `rows` sits in the table (from 0), for documents that name a row by its position
        o.raw(",\"order\":[");
        for (i, r) in v.order.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).int(*r as i64);
        }
        o.raw("]");
    }
    o.raw("}");
    o.0
}

pub use route::route;

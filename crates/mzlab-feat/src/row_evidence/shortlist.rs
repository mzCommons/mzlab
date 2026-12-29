//! The shortlist of `row-evidence/1`: a proposal. Each row stays, or goes to a group with the first reason that applies; nothing is deleted and no saved
//! result changes. A row in `keep` always stays, with the reason it would have had.

use mzlab_core::json::{round, Out};

use super::read::{counts, share};
use super::{num, text, word, Row, Table};
use crate::tp::*;

/// A row in the blank stays when its largest treated area is at least this many times the one of the blank.
const BLANK_RATIO: f64 = 3.0;
/// Least share of heavy atoms in common with the parent for a formula no rule ties to it.
const FORMULA_SHARE: f64 = 0.5;
/// The groups, in the order the reasons are tried.
const REASONS: [&str; 7] = [
    "in_source",
    "blank",
    "dark",
    "t0",
    "no_evidence",
    "formula_far",
    "same_ion",
];

/// Why a row is left out: the reason and its number or name (`key`, text of the value).
struct Why {
    reason: &'static str,
    detail: Vec<(&'static str, String)>,
}

impl Why {
    fn new(reason: &'static str) -> Why {
        let detail = Vec::new();
        Why { reason, detail }
    }

    fn with(mut self, key: &'static str, f: impl FnOnce(&mut Out)) -> Why {
        let mut o = Out::default();
        f(&mut o);
        self.detail.push((key, o.0));
        self
    }
}

/// The control that shows the row: the one the products were made with, else a signal in the blank too close to that of the samples.
fn control(r: &Row) -> Option<Why> {
    let ratio = |k: &str| num(r.tab, k);
    if r.status() == Some(ST_CONTROL) {
        let notes = super::code(r.tab, "notes").unwrap_or(0);
        let (reason, key) = if notes & NOTE_BLANK != 0 {
            ("blank", "blank_ratio")
        } else if notes & NOTE_DARK != 0 {
            ("dark", "blank_ratio")
        } else if notes & NOTE_T0 != 0 || ratio("blank_ratio").is_none_or(|x| x == 0.0) {
            ("t0", "t0_ratio")
        } else {
            ("blank", "blank_ratio")
        };
        return Some(Why::new(reason).with("ratio", |o| _ = o.opt(ratio(key))));
    }
    let high = ratio("blank_ratio").filter(|x| r.status().is_none() && x * BLANK_RATIO >= 1.0);
    high.map(|x| Why::new("blank").with("ratio", |o| _ = o.num(x)))
}

/// The formula of a row no hypothesis explains, when it is far from the parent.
fn far(r: &Row, parent: Option<&str>) -> Option<Why> {
    if r.change().is_some() || r.status() == Some(ST_PARENT) {
        return None;
    }
    let hit = r.library.filter(|l| !l.analogue).map(|l| &l.formula);
    let formula = hit.or_else(|| r.formula.map(|f| &f.neutral))?;
    let s = share(&counts(parent?)?, &counts(formula)?);
    (s < FORMULA_SHARE).then(|| {
        Why::new("formula_far")
            .with("formula", |o| word(o, formula))
            .with("share", |o| _ = o.num(round(s, 2)))
    })
}

fn alone(r: &Row, parent: Option<&str>) -> Option<Why> {
    if r.status() == Some(ST_ISF) {
        return Some(Why::new("in_source"));
    }
    if let Some(w) = control(r) {
        return Some(w);
    }
    if !r.product() && r.library.is_none() && r.formula.is_none() {
        return Some(Why::new("no_evidence"));
    }
    far(r, parent)
}

/// The order in which rows of the same ion are preferred: the parent, the surest kinship, a library match, the largest area.
fn strength(r: &Row) -> [f64; 4] {
    let yes = |b: bool| f64::from(u8::from(b));
    [
        yes(r.status() == Some(ST_PARENT)),
        num(r.tab, "kinship").unwrap_or(0.0),
        yes(r.library.is_some_and(|l| !l.analogue)),
        num(r.tab, "max_area").unwrap_or(0.0),
    ]
}

/// The library gives the two rows different names: isomers, both worth a look.
fn named_apart(a: &Row, b: &Row) -> bool {
    let own = |r: &Row| r.library.filter(|l| !l.analogue).map(|l| l.name.clone());
    own(a).zip(own(b)).is_some_and(|(x, y)| x != y)
}

/// The reason of each row, in the order of `rows`.
fn reasons(rows: &[Row], t: &Table) -> Vec<Option<Why>> {
    let parent = t.parent_ion.as_deref();
    let mut why: Vec<_> = rows.iter().map(|r| alone(r, parent)).collect();
    let mut order: Vec<usize> = (0..rows.len()).filter(|&i| why[i].is_none()).collect();
    use crate::sortc::SortC;
    order.sortc_by(|&a, &b| {
        let (x, y) = (strength(&rows[a]), strength(&rows[b]));
        y.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Equal)
    });
    // the m/z of the rows that stay, sorted, each with its position
    let mut stay: Vec<(f64, usize)> = Vec::new();
    for i in order {
        let Some(mz) = num(rows[i].tab, "mz") else {
            continue;
        };
        let at = stay.partition_point(|x| x.0 < mz - t.mz_tol_da);
        let near = stay[at..].iter().take_while(|x| x.0 <= mz + t.mz_tol_da);
        match near.map(|x| &rows[x.1]).find(|k| !named_apart(k, &rows[i])) {
            Some(k) => {
                let id = i64::from(k.id);
                why[i] = Some(Why::new("same_ion").with("kept_id", |o| _ = o.int(id)));
            }
            None => stay.insert(stay.partition_point(|x| x.0 < mz), (mz, i)),
        }
    }
    why
}

fn head(o: &mut Out, r: &Row) {
    o.raw("{\"id\":").int(i64::from(r.id));
    o.raw(",\"mz\":").opt(num(r.tab, "mz").map(|x| round(x, 4)));
    o.raw(",\"rt\":").opt(num(r.tab, "rt"));
}

pub(super) fn write(o: &mut Out, rows: &[Row], t: &Table, keep: &[u32]) {
    let why = reasons(rows, t);
    let parent = t.parent_ion.as_deref();
    let out = |i: usize| why[i].as_ref().filter(|_| !keep.contains(&rows[i].id));
    o.raw(",\"shortlist\":{\"considered\":")
        .int(rows.len() as i64);
    o.raw(",\"limits\":{\"mz_tol_da\":").num(t.mz_tol_da);
    o.raw(",\"blank_ratio\":").num(BLANK_RATIO);
    o.raw(",\"formula_share\":").num(FORMULA_SHARE);
    o.raw(",\"parent_ion\":");
    word(o, parent.unwrap_or(""));
    o.raw("},\"kept\":[");
    let mut first = true;
    for (i, r) in rows.iter().enumerate().filter(|(i, _)| out(*i).is_none()) {
        o.raw(if first { "" } else { "," });
        first = false;
        head(o, r);
        o.raw(",\"agreement\":");
        word(o, r.agreement(parent).unwrap_or(""));
        o.raw(",\"formula\":");
        word(o, r.change().map_or("", |c| text(c, "neutral_formula")));
        o.raw(",\"library\":");
        word(o, r.library.map_or("", |l| &l.name));
        o.raw(",\"put_back\":");
        word(o, why[i].as_ref().map_or("", |w| w.reason));
        o.raw("}");
    }
    o.raw("],\"left_out\":[");
    let mut first = true;
    for reason in REASONS {
        let group: Vec<_> = (0..rows.len())
            .filter_map(|i| Some((i, out(i).filter(|w| w.reason == reason)?)))
            .collect();
        if group.is_empty() {
            continue;
        }
        o.raw(if first { "" } else { "," });
        first = false;
        o.raw("{\"reason\":").str(reason);
        o.raw(",\"rows\":[");
        for (n, (i, w)) in group.iter().enumerate() {
            o.raw(if n > 0 { "," } else { "" });
            head(o, &rows[*i]);
            for (k, v) in &w.detail {
                o.raw(",").str(k).raw(":").raw(v);
            }
            o.raw("}");
        }
        o.raw("]}");
    }
    o.raw("]}");
}

//! The ion has a row in the table (or is an ion of the family of one): is it shown, and if not, what took it out. In this order: the row is only a member
//! of another ion group (adduct, isotope, in-source fragment), a rule of the filter of the table hides it, the products steps do not keep it.

use super::{say, Docs, Query, Verdict};
use crate::aligned::Aligned;
use crate::famrecord::role_name;
use crate::filters::{self, Rule};
use crate::norm::{decides, measured};
use crate::samples::Sample;
use crate::tp::{ST_CONTROL, ST_ISF, ST_UNEXPLAINED};
use mzlab_core::json::{parse, Value};

/// A row, or an ion of the family of a row, at the ion of the query.
#[derive(Debug, Clone, Copy)]
pub(super) struct Hit {
    pub row: usize,
    pub main: bool,
    pub role: &'static str,
    pub mz: f64,
    pub rt: f64,
}

fn near(q: &Query, mz: f64, rt: f64) -> bool {
    (mz - q.mz).abs() <= q.tol() && q.rt.is_none_or(|r| (rt - r).abs() <= super::probe::RT_HALF)
}

/// The rows and the family members within the window of the query.
pub(super) fn find(t: &Aligned, q: &Query) -> Vec<Hit> {
    let mut out = Vec::new();
    for r in 0..t.len() {
        if near(q, t.mz[r], t.rt[r]) {
            out.push(Hit {
                row: r,
                main: true,
                role: "M",
                mz: t.mz[r],
                rt: t.rt[r],
            });
            continue;
        }
        for i in t.members(r) {
            let (mz, rt) = (t.member_mz[i], f64::from(t.member_rt[i]));
            if near(q, mz, rt) {
                out.push(Hit {
                    row: r,
                    main: false,
                    role: role_name(t.member_role[i]),
                    mz,
                    rt,
                });
                break;
            }
        }
    }
    out
}

fn strength(t: &Aligned, samples: &[Sample], r: usize) -> f64 {
    (0..t.n_files)
        .filter(|&k| decides(&samples[k]))
        .filter_map(|k| measured(t, r, k))
        .fold(0.0, f64::max)
}

/// The first row of the isotope group of `r` when `r` is one of its other rows.
fn iso_head(t: &Aligned, r: usize) -> Option<usize> {
    let g = *t.iso.group.get(r).filter(|&&g| g != 0)?;
    let head = t.iso.group.iter().position(|&x| x == g)?;
    (head != r).then_some(head)
}

/// The rules of the filter of the run, from the spec its `flt.json` records.
fn rules_of(filter: &Value) -> Option<Vec<Rule>> {
    let spec = parse(filter.get("origin")?.get("spec")?.str()?.as_bytes()).ok()?;
    filters::from_json(spec.get("filter")?).ok()
}

fn kept_by_filter(docs: &Docs, id: u32) -> bool {
    let rows = docs.filter.as_ref().and_then(|f| f.get("rows"));
    rows.is_none_or(|a| a.arr().iter().any(|v| v.f64() == Some(f64::from(id))))
}

/// The first rule of the filter that rejects row `r`, with its number and limit.
fn rejecting(t: &Aligned, samples: &[Sample], docs: &Docs, r: usize) -> Option<Verdict> {
    let rules = rules_of(docs.filter.as_ref()?)?;
    let id = t.id(r);
    rules.iter().find_map(|rule| {
        let verdict = filters::apply(t, samples, std::slice::from_ref(rule)).ok()?;
        (verdict.get(r) != Some(&0)).then(|| say::rule(t, samples, r, id, rule))
    })
}

/// The products steps: a control as strong as the treated files, an in-source fragment, a row no formula explains.
fn not_a_product(t: &Aligned, docs: &Docs, r: usize) -> Option<Verdict> {
    let id = t.id(r);
    match *t.tp.status.get(r)? {
        ST_CONTROL => Some(say::control(id, t.tp.params.ratio)),
        ST_ISF => Some(say::fragment(id)),
        ST_UNEXPLAINED => {
            let best =
                t.tp.fit_candidates
                    .iter()
                    .find(|(row, _)| *row as usize == r)
                    .and_then(|(_, c)| {
                        c.iter()
                            .filter_map(|c| c.ranked.as_ref().map(|k| k.score))
                            .reduce(f64::max)
                    });
            Some(say::unexplained(
                id,
                best,
                crate::tp::SCORE_MIN,
                say::planned(docs, t.mz[r]),
            ))
        }
        _ => None,
    }
}

/// The verdict of the hits: the strongest row that is the ion itself, else the strongest row of which it is a member.
pub(super) fn judge(
    t: &Aligned,
    samples: &[Sample],
    _q: &Query,
    docs: &Docs,
    found: &[Hit],
) -> Verdict {
    let pick = |main: bool| {
        found
            .iter()
            .filter(|h| h.main == main || (main && h.role == "M"))
            .max_by(|a, b| strength(t, samples, a.row).total_cmp(&strength(t, samples, b.row)))
    };
    let Some(h) = pick(true) else {
        let h = pick(false).expect("a hit that is not a row is a member");
        return say::member(
            t.id(h.row),
            h.role,
            (h.mz, h.rt),
            (t.mz[h.row], t.rt[h.row]),
        );
    };
    let (r, id) = (h.row, t.id(h.row));
    if let Some(head) = iso_head(t, r) {
        return say::member(
            t.id(head),
            "isotopologue",
            (t.mz[r], t.rt[r]),
            (t.mz[head], t.rt[head]),
        );
    }
    if !kept_by_filter(docs, id) {
        return rejecting(t, samples, docs, r).unwrap_or_else(|| say::filtered_unknown(id));
    }
    not_a_product(t, docs, r).unwrap_or_else(|| say::present(id))
}

//! The three pillars of `tp.pillars@1` for one row, each `supports`, `against` or `no_data` with the numbers that decided it: the MS2 of the row against
//! the parent's (`vs_parent` of `interp/1`), the side of the parent its RT falls on against the direction of the rules that explain its change of formula
//! (`hypo::Rules`), and its time course against the parent's decay (the cells of `table.kinetic_class`). Nothing here combines the pillars.

use mzlab_core::elements::parse_formula;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{floats, int, opt, text, Obj};

use crate::flow_kinetic_class_cells::Cell;
use crate::hypo::{Counts, Dir, Rules};

pub(crate) const SUPPORTS: &str = "supports";
pub(crate) const AGAINST: &str = "against";
pub(crate) const NO_DATA: &str = "no_data";

/// The thresholds of the three pillars (`--set` parameters of the step).
pub(crate) struct Limits {
    pub(crate) cos_min: f64,
    pub(crate) shared_min: f64,
    pub(crate) rt_margin: f64,
}

fn list_len(v: Option<&Value>, key: &str) -> usize {
    v.and_then(|v| v.get(key)).map_or(0, |a| a.arr().len())
}

/// MS2: supports when the modified cosine reaches `cos_min` or the row shares `shared_min` peaks with the parent (equal, shifted by the change, or a
/// common neutral loss); against when the spectra were compared and neither holds; no data when the row has no MS2 or the parent none to compare with.
pub(crate) fn ms2(row: &Value, l: &Limits) -> Value {
    let vs = row.get("vs_parent").filter(|v| !v.is_null());
    let Some(v) = vs else {
        let scans = row
            .get("ms2")
            .and_then(|m| m.get("scans"))
            .map_or(0, |s| s.arr().len());
        let why = if scans == 0 { "no_ms2" } else { "not_compared" };
        return Obj::new()
            .put("sign", text(NO_DATA))
            .put("reason", text(why))
            .done();
    };
    let cos = v.get("cos_mod").and_then(Value::f64);
    let (equal, shifted, losses) = (
        list_len(vs, "equal"),
        list_len(vs, "shifted"),
        list_len(vs, "losses"),
    );
    let shared = (equal + shifted + losses) as f64;
    let by_cos = cos.is_some_and(|c| c >= l.cos_min);
    let (sign, why) = if by_cos {
        (SUPPORTS, "cosine")
    } else if shared >= l.shared_min {
        (SUPPORTS, "shared_peaks")
    } else {
        (AGAINST, "little_in_common")
    };
    Obj::new()
        .put("sign", text(sign))
        .put("reason", text(why))
        .put("ref", v.get("ref").cloned().unwrap_or(Value::Null))
        .put("cos_mod", opt(cos))
        .put("entropy", opt(v.get("entropy").and_then(Value::f64)))
        .i("equal", equal as i64)
        .i("shifted", shifted as i64)
        .i("losses", losses as i64)
        .done()
}

fn dir_name(d: Dir) -> &'static str {
    match d {
        Dir::MorePolar => "more_polar",
        Dir::LessPolar => "less_polar",
        Dir::Free => "free",
    }
}

/// `a - b` as signed element counts (no zero entries).
fn diff(a: &str, b: &str) -> Option<Counts> {
    let (a, b) = (parse_formula(a).ok()?, parse_formula(b).ok()?);
    let mut d = Counts::new();
    for (e, n) in a {
        *d.entry(e).or_insert(0) += n as i64;
    }
    for (e, n) in b {
        *d.entry(e).or_insert(0) -= n as i64;
    }
    d.retain(|_, n| *n != 0);
    Some(d)
}

fn sum(a: &Counts, b: &Counts) -> Counts {
    let mut d = a.clone();
    for (e, n) in b {
        *d.entry(e.clone()).or_insert(0) += n;
    }
    d.retain(|_, n| *n != 0);
    d
}

/// Two directions as one: a free one gives way to the other, two that disagree are free (`join_dir` of `hypo::sources`).
fn join(a: Dir, b: Dir) -> Dir {
    match (a, b) {
        (x, y) if x == y => x,
        (Dir::Free, y) => y,
        (x, Dir::Free) => x,
        _ => Dir::Free,
    }
}

/// The rules (one, or two in a row) whose change of formula is `delta`, and the direction they give together (`join`): `Free` when all are free or
/// two disagree.
fn expected(rules: &Rules, delta: &Counts) -> (Vec<String>, Option<Dir>) {
    let mut ids = Vec::new();
    let mut dir: Option<Dir> = None;
    let mut take = |id: String, d: Dir| {
        ids.push(id);
        dir = Some(dir.map_or(d, |x| join(x, d)));
    };
    let rs = &rules.rules;
    for r in rs.iter().filter(|r| &r.delta == delta) {
        take(r.id.clone(), r.dir);
    }
    for (i, a) in rs.iter().enumerate() {
        for b in rs[i..].iter().filter(|b| &sum(&a.delta, &b.delta) == delta) {
            let d = join(a.dir, b.dir);
            take(format!("{}+{}", a.id, b.id), d);
        }
    }
    (ids, dir)
}

/// RT: the side of the parent the row elutes on (reversed phase: later = less polar) against the direction of the rules that give its change of
/// formula. No data without a change, without a rule, with a free rule or with a shift within `rt_margin`.
pub(crate) fn rt(
    row: &Value,
    parent: (f64, &str),
    rt_row: f64,
    rules: &Rules,
    l: &Limits,
) -> Value {
    let shift = rt_row - parent.0;
    let ion = row
        .get("change")
        .and_then(|c| c.get("ion_formula"))
        .and_then(Value::str)
        .unwrap_or_default();
    let delta = diff(ion, parent.1);
    let (ids, want) = delta
        .as_ref()
        .map_or((Vec::new(), None), |d| expected(rules, d));
    let seen = Dir::from_delta_logp(shift, l.rt_margin);
    let (sign, why) = match want {
        None => (NO_DATA, "no_rule"),
        Some(Dir::Free) => (NO_DATA, "rule_free"),
        Some(_) if seen == Dir::Free => (NO_DATA, "within_margin"),
        Some(w) if w == seen => (SUPPORTS, "same_side"),
        Some(_) => (AGAINST, "other_side"),
    };
    Obj::new()
        .put("sign", text(sign))
        .put("reason", text(why))
        .n("shift_min", mzlab_core::json::round(shift, 4))
        .put("observed", text(dir_name(seen)))
        .put("expected", want.map_or(Value::Null, |d| text(dir_name(d))))
        .put("rules", Value::Arr(ids.iter().map(|s| text(s)).collect()))
        .done()
}

/// Kinetics: supports when the row rises (bell or rising) while the parent decays, against when the parent decays and the row does not rise
/// (decreasing or background), no data when the parent does not decay or there is no time course. tmax over the parent's t1/2 is shown, never judged.
pub(crate) fn kinetics(cond: Option<&str>, parent: Option<&Cell>, c: Option<&Cell>) -> Value {
    let (Some(name), Some(p), Some(c)) = (cond, parent, c) else {
        return Obj::new()
            .put("sign", text(NO_DATA))
            .put("reason", text("no_time_course"))
            .done();
    };
    if p.class == "unavailable" || c.class == "unavailable" || p.series.0 != c.series.0 {
        return Obj::new()
            .put("sign", text(NO_DATA))
            .put("reason", text("missing_measurements"))
            .done();
    }
    let decays = p.class == "decreasing";
    let rises = c.class == "bell" || c.class == "rising";
    let (sign, why) = match (decays, rises) {
        (false, _) => (NO_DATA, "parent_not_decaying"),
        (true, true) => (SUPPORTS, "rises_as_parent_decays"),
        (true, false) => (AGAINST, "does_not_rise"),
    };
    let half = p.t_half.map(|h| h[0]).filter(|h| h.is_finite());
    let ratio = c.t_max.zip(half).map(|(t, h)| t / h);
    Obj::new()
        .put("sign", text(sign))
        .put("reason", text(why))
        .put("condition", text(name))
        .put("class", text(c.class))
        .put(
            "class_reasons",
            Value::Arr(c.reasons.iter().map(|r| text(r)).collect()),
        )
        .put("parent_class", text(p.class))
        .put("t_max_min", opt(c.t_max))
        .put("parent_t_half_min", opt(half))
        .put(
            "t_max_over_t_half",
            opt(ratio.map(|r| mzlab_core::json::round(r, 3))),
        )
        .put("max_t0", opt(c.ratios[0]))
        .put("times", floats(&c.series.0))
        .put("mean", floats(&c.series.1))
        .put("parent_mean", floats(&p.series.1))
        .done()
}

/// How many of the three pillars say `supports` (shown as a count, never a score).
pub(crate) fn n_supports(pillars: &[&Value]) -> Value {
    int(pillars
        .iter()
        .filter(|p| p.get("sign").and_then(Value::str) == Some(SUPPORTS))
        .count() as i64)
}

pub(crate) fn sign_of(v: &Value) -> &str {
    v.get("sign").and_then(Value::str).unwrap_or(NO_DATA)
}

//! The text of `tp.pillars@1` (`pillars/1`): for every row that `tp.link` interpreted, the three pillars of its link to the parent side by side (MS2 against
//! the parent's, the side of the parent its RT falls on, its time course against the parent's decay), each `supports`, `against` or `no_data` with its
//! numbers (`flow_pillars_judge`). Nothing is combined into a score and no row is removed. Bytes in, text out: `flow run` and the `.wasm` `flowtab`
//! write the same bytes.

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};
use mzlab_core::jsonb::{int, num, opt, text, write, Obj};
use mzlab_core::statref::{RefOpts, FLOOR};

use crate::flow_compare::{level_pseudocount, load, number, param, Loaded};
use crate::flow_kinetic_class::{opts_of, Opts};
use crate::flow_kinetic_class_cells::{cell, columns, conditions, duplicate_names, Cell, Cond};
use crate::flow_pillars_judge::{self as judge, sign_of, Limits, AGAINST, NO_DATA, SUPPORTS};
use crate::hypo::Rules;
use crate::import::strip_mzml;
use crate::interp_read::Rows;
use crate::lcenv::{Lc, Source};
use crate::store::{read_table, Slice};
use crate::tp::NO_PARENT;

pub const SCHEMA: &str = "pillars/1";
/// Defaults of the thresholds (the descriptor reads them from here).
pub const COS_MIN: f64 = 0.5;
pub const SHARED_MIN: f64 = 2.0;
/// The RT margin of `rt.predict`: a shift within it gives no direction.
pub const RT_MARGIN: f64 = 0.2;

const PILLARS: [&str; 3] = ["ms2", "rt", "kinetics"];
const SIGNS: [&str; 3] = [SUPPORTS, AGAINST, NO_DATA];
const RULES_TEXT: &str = "ms2: supports when cos_mod >= cos_min (cosine) or equal + shifted + common losses >= shared_min (shared_peaks), against otherwise (little_in_common), no_data without an MS2 (no_ms2) or a comparison (not_compared); rt: the observed side of the parent read as polarity by the phase (reversed: later than the parent beyond rt_margin = less_polar, earlier = more_polar; hilic: the reverse) against the direction of the rules whose change of formula (one, or two in a row) equals the row's, or, when no rule gives a side, against the change of the predicted logP of its structure (parent_logp, change.logp_pred; expected_from logp): same side supports, other side against, the rules give one direction when the free ones give way and the others agree, no_data with no rule or logP, only free rules or two that disagree (rule_free) or a shift within rt_margin, and always no_data when the phase is other or unknown (phase_not_polarity, phase_unknown); kinetics: in one condition, supports when the parent's class is decreasing and the row's bell or rising, against when the parent decreases and the row does not, no_data when the parent does not decrease or there is no time course; t_max_over_t_half is shown, never judged";

fn bad(detail: &str) -> Error {
    Error::new("err.compare.param").with("detail", detail)
}

fn limits(params: &[(String, Value)]) -> Result<Limits> {
    let l = Limits {
        cos_min: number(params, "cos_min").unwrap_or(COS_MIN),
        shared_min: number(params, "shared_min").unwrap_or(SHARED_MIN),
        rt_margin: number(params, "rt_margin").unwrap_or(RT_MARGIN),
    };
    let ok = (0.0..=1.0).contains(&l.cos_min) && l.shared_min >= 0.0 && l.rt_margin >= 0.0;
    if !ok {
        return Err(bad(
            "cos_min must be between 0 and 1, shared_min and rt_margin >= 0",
        ));
    }
    Ok(l)
}

/// The chromatography of the run: the phase, the column text and the gradient (`t:%B;...`) as the user gave them.
fn lc_of(params: &[(String, Value)]) -> Lc {
    let t = |k: &str| param(params, k).and_then(Value::str).unwrap_or("");
    Lc::resolve(t("phase"), t("column"), t("lc_gradient"))
}

/// The condition of the kinetic pillar: the one named by `condition`, else the first in the order of the injections (logged as a choice).
fn pick<'a>(params: &[(String, Value)], conds: &'a [Cond]) -> Result<Option<&'a Cond>> {
    let want = param(params, "condition")
        .and_then(Value::str)
        .map(str::trim)
        .unwrap_or("");
    if want.is_empty() {
        return Ok(conds.first());
    }
    conds
        .iter()
        .find(|c| c.name == want)
        .map(Some)
        .ok_or_else(|| {
            bad(&format!(
                "no condition named '{want}' among the treated samples"
            ))
        })
}

fn choice(key: &str, value: Value, reason: &str) -> Value {
    Obj::new()
        .put("key", text(key))
        .put("value", value)
        .put("reason", text(reason))
        .done()
}

/// One row of the report: its place, its change, the three pillars and how many support.
fn row_json(id: u32, at: (f64, f64), v: &Value, p: [Value; 3]) -> Value {
    let ns = judge::n_supports(&[&p[0], &p[1], &p[2]]);
    let change = v.get("change").filter(|c| !c.is_null());
    let delta = change.and_then(|c| c.get("delta")).cloned();
    let [ms2, rt, kin] = p;
    Obj::new()
        .i("id", i64::from(id))
        .n("mz", at.0)
        .n("rt_min", at.1)
        .put("delta", delta.unwrap_or(Value::Null))
        .put("hidden", v.get("hidden").cloned().unwrap_or(Value::Null))
        .put("n_supports", ns)
        .put("ms2", ms2)
        .put("rt", rt)
        .put("kinetics", kin)
        .done()
}

/// Rows by the number of pillars that support (0-3) and each pillar by sign.
fn counts_json(rows: &[Value]) -> Value {
    let mut hist = [0i64; 4];
    let mut by = [[0i64; 3]; 3];
    for r in rows {
        let ns = r.get("n_supports").and_then(Value::f64).unwrap_or(0.0) as usize;
        hist[ns.min(3)] += 1;
        for (k, name) in PILLARS.iter().enumerate() {
            let sign = r.get(name).map_or(NO_DATA, sign_of);
            by[k][SIGNS.iter().position(|s| *s == sign).unwrap_or(2)] += 1;
        }
    }
    let sign_counts = |s: [i64; 3]| {
        SIGNS
            .iter()
            .zip(s)
            .fold(Obj::new(), |o, (n, v)| o.put(n, int(v)))
            .done()
    };
    let by_pillar = PILLARS
        .iter()
        .zip(by)
        .fold(Obj::new(), |o, (k, s)| o.put(k, sign_counts(s)))
        .done();
    Obj::new()
        .put(
            "by_supports",
            Value::Arr(hist.iter().map(|&k| int(k)).collect()),
        )
        .put("by_pillar", by_pillar)
        .done()
}

/// The defaults the program took (a value equal to its default counts as taken: a plan run resolves every default into the parameters) and the fixed rules.
fn choices_json(
    params: &[(String, Value)],
    lim: &Limits,
    o: &Opts,
    k: &Kin,
    (lc, own_logp): (&Lc, Option<f64>),
) -> Value {
    let drop0 = RefOpts::default().drop;
    let mut choices = Vec::new();
    for (key, set, v, why) in [
        ("cos_min", lim.cos_min != COS_MIN, num(COS_MIN), "the modified cosine at which the MS2 alone supports the link"),
        ("shared_min", lim.shared_min != SHARED_MIN, num(SHARED_MIN), "peaks shared with the parent (equal, shifted, common losses) at which the MS2 supports the link"),
        ("rt_margin", lim.rt_margin != RT_MARGIN, num(RT_MARGIN), "the RT margin of rt.predict: a shift within it gives no side"),
        ("factor", o.factor != 3.0, num(3.0), "the factor of table.kinetic_class"),
        ("drop", o.drop != drop0, num(drop0), "the fall of a bell of table.kinetic_class"),
        ("floor", o.floor != FLOOR, num(FLOOR), "smallest estimated pseudocount"),
    ] {
        if !set {
            choices.push(choice(key, v, &format!("default; {why}")));
        }
    }
    let named = param(params, "condition")
        .and_then(Value::str)
        .is_some_and(|s| !s.trim().is_empty());
    if let Some(c) = k.cond.as_ref().filter(|_| !named) {
        choices.push(choice(
            "condition",
            text(&c.name),
            "default; the first condition in the order of the injections",
        ));
    }
    if lc.source != Source::Set {
        let why = match lc.source {
            Source::Column => "the column text names it",
            Source::Gradient => "no column text: the gradient rises (reversed) or falls (hilic) in organic",
            _ => "nothing says (no column text, no gradient): the phase is unknown and the RT judges no product. Set reversed or hilic to let it judge",
        };
        choices.push(choice("phase", text(lc.phase.name()), why));
    }
    if let Some(v) = own_logp {
        choices.push(choice(
            "parent_logp",
            num(v),
            "no value typed: the Crippen logP of the structure of the parent, as the rows store it",
        ));
    }
    choices.push(choice(
        "pillar_rules",
        text(RULES_TEXT),
        "fixed rules; the pillars are never combined",
    ));
    choices.extend(k.l.left_out());
    Value::Arr(choices)
}

/// The ion formula of the parent, as the meta block of `interp/1` writes it.
fn parent_ion_of(interp: &Rows) -> String {
    interp
        .meta()
        .get("parent")
        .and_then(|p| p.get("ion_formula"))
        .and_then(Value::str)
        .unwrap_or_default()
        .to_string()
}

/// The logP of the parent that `interp/1` stores in its rows (`parent.logp_pred`), when the parent has a structure that reads.
fn stored_logp(interp: &Rows, tp: &[u8], n: u64) -> Result<Option<f64>> {
    let Some(&id) = interp.ids.first() else {
        return Ok(None);
    };
    let Some(t) = interp.text(&mut Slice(tp), n, id)? else {
        return Ok(None);
    };
    Ok(json::parse(t.as_bytes())?
        .get("parent")
        .and_then(|p| p.get("logp_pred"))
        .and_then(Value::f64))
}

/// What the kinetic pillar reads: the table as numbers, its condition and the pseudocount with its origin.
struct Kin {
    l: Loaded,
    cond: Option<Cond>,
    pc: (f64, &'static str),
}

fn kinetic_inputs(
    params: &[(String, Value)],
    o: &Opts,
    name: &str,
    tp: &[u8],
    samples: Option<&[u8]>,
) -> Result<Kin> {
    let mut l = load(tp, name, &o.quantity, None)?;
    l.note_by_name(samples)?;
    duplicate_names(&l)?;
    let cols = columns(&l, samples)?;
    let mut conds = conditions(&cols);
    let at = pick(params, &conds)?.map(|c| c.name.clone());
    let cond = at
        .and_then(|n| conds.iter().position(|c| c.name == n))
        .map(|k| conds.swap_remove(k));
    let of_role = |role: &str| -> Vec<f64> {
        let at: Vec<usize> = (0..cols.len()).filter(|&i| cols[i].role == role).collect();
        l.matrix
            .iter()
            .flat_map(|r| at.iter().map(move |&i| r[i]))
            .collect()
    };
    let pc = match o.pseudo {
        Some(p) => (p, "given"),
        None => level_pseudocount(tp, params, o.floor, &of_role),
    };
    Ok(Kin { l, cond, pc })
}

/// The parent row: its place, its formula, and its kinetic class and t1/2 in the condition read.
fn parent_json(t: &crate::table::Aligned, pr: usize, ion: &str, c: Option<&Cell>) -> Value {
    Obj::new()
        .i("id", i64::from(t.id(pr)))
        .n("mz", t.tp.parent_ion_mz(t))
        .n("rt_min", t.rt[pr])
        .put("ion_formula", text(ion))
        .put("class", c.map_or(Value::Null, |c| text(c.class)))
        .put("t_half_min", opt(c.and_then(|c| c.t_half.map(|h| h[0]))))
        .done()
}

/// Every value the pillars used.
fn params_json(
    lim: &Limits,
    o: &Opts,
    cond: Option<&str>,
    pc: (f64, &str),
    profile: &str,
    lc: &Lc,
) -> Value {
    Obj::new()
        .n("cos_min", lim.cos_min)
        .n("shared_min", lim.shared_min)
        .n("rt_margin", lim.rt_margin)
        .put("condition", cond.map_or(Value::Null, text))
        .put("quantity", text(&o.quantity))
        .n("factor", o.factor)
        .n("pseudocount", pc.0)
        .put("pseudocount_origin", text(pc.1))
        .n("floor", o.floor)
        .n("drop", o.drop)
        .put("rules_profile", text(profile))
        .put("lc", lc.json())
        .done()
}

/// The `pillars/1` text of `tp` (a `.mzfeat` written by `tp.link`, with the blocks `tp/2` and `interp/1`, named `name`) under `params`; `samples` is the
/// optional `samples/1` of the series (roles and times), `rules` the transformation table (`regole_tp/3`) whose directions the RT pillar reads.
pub fn pillars_text(
    params: &[(String, Value)],
    name: &str,
    tp: &[u8],
    samples: Option<&[u8]>,
    rules: &[u8],
) -> Result<String> {
    let lim = limits(params)?;
    let o = opts_of(params)?;
    let (aligned, _) = read_table(tp)?;
    if aligned.tp.is_empty() || aligned.tp.parent_row == NO_PARENT {
        return Err(Error::new("error.tpNoBlock"));
    }
    let n = tp.len() as u64;
    let interp = Rows::open(&mut Slice(tp), n)?.ok_or_else(|| Error::new("error.rete.noInterp"))?;
    let rules = Rules::parse_for(rules, interp.meta())?;
    let parent_ion = parent_ion_of(&interp);
    let lc = lc_of(params);
    let typed_logp = number(params, "parent_logp");
    let parent_logp = typed_logp.or(stored_logp(&interp, tp, n)?);
    let k = kinetic_inputs(params, &o, name, tp, samples)?;
    let cell_of = |row: usize| {
        k.cond
            .as_ref()
            .map(|c| cell(&k.l.matrix[row], c, k.pc.0, o.factor, o.drop))
    };
    let pr = aligned.tp.parent_row as usize;
    let parent_cell = cell_of(pr);
    let cond_name = k.cond.as_ref().map(|c| c.name.as_str());
    let mut rows = Vec::with_capacity(interp.ids.len());
    for &id in &interp.ids {
        let (Some(row), Some(t)) = (aligned.row_of_id(id), interp.text(&mut Slice(tp), n, id)?)
        else {
            continue;
        };
        let v = json::parse(t.as_bytes())?;
        let c: Option<Cell> = cell_of(row);
        let p = [
            judge::ms2(&v, &lim),
            judge::rt(
                &v,
                (aligned.rt[pr], &parent_ion),
                aligned.rt[row],
                &rules,
                &lim,
                (lc.phase, parent_logp),
            ),
            judge::kinetics(cond_name, parent_cell.as_ref(), c.as_ref()),
        ];
        rows.push(row_json(id, (aligned.mz[row], aligned.rt[row]), &v, p));
    }
    let parent = parent_json(&aligned, pr, &parent_ion, parent_cell.as_ref());
    let params_out = params_json(&lim, &o, cond_name, k.pc, &rules.profile, &lc);
    let table = Obj::new()
        .put("name", text(&strip_mzml(name)))
        .put("sha256", text(&sha256_hex(tp)))
        .i("rows", aligned.len() as i64)
        .i("interpreted", rows.len() as i64)
        .done();
    Ok(write(
        &Obj::new()
            .put("schema", text(SCHEMA))
            .put("table", table)
            .put("parent", parent)
            .put("params", params_out)
            .put(
                "choices",
                choices_json(
                    params,
                    &lim,
                    &o,
                    &k,
                    (&lc, typed_logp.is_none().then_some(parent_logp).flatten()),
                ),
            )
            .put("counts", counts_json(&rows))
            .put("rows", Value::Arr(rows))
            .done(),
    ))
}

//! The text of `table.kinetic_class@1` (`kinetic-class/1`): one class per feature and condition (bell, rising, decreasing, background) and the numbers behind
//! it (Max/T0, Max/blank, treated/dark, tmax, t1/2 with its interval). It reads the shapes of `kinetic::FormBank` (AICc) and the first-order fit of
//! `mzlab_core::kinetics::fit_decay`, and sorts: no row is removed. Bytes in, text out, so `flow run` and the browser module `flowtab` write the same bytes.

use crate::flow_compare::{level_pseudocount, load, number, param, Loaded};
use crate::flow_kinetic_class_cells::{
    cell_with, columns, conditions, duplicate_names, Cell, Cond,
};
use crate::import::strip_mzml;
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::jsonb::{floats, int, num, opt, text, write, Obj};
use mzlab_core::statcmp::fileresp::{self, band_ok, Evidence, BAND};
use mzlab_core::statref::{noise_rule, RefOpts, FLOOR};

pub mod falls;
use falls::{Fall, Falls, Points, N_BOOT};

const CLASSES: [&str; 4] = ["bell", "rising", "decreasing", "background"];
const CLASS_RULES: &str = "first that matches: 1 background: max_treated <= pseudocount (below_pseudocount); 2 background: max_blank < factor (blank_level); 3 present at T0 (T0 level > pseudocount and max_t0 < factor): background if the shape is flat, else decreasing (under 3 points decreasing only if the last mean is at or below drop x the T0 mean, else background); 4 background: treated_dark < factor (dark_level); 5 bell: the treated course peaks inside the series and ends at or below drop x its peak (rise_fall_observed); 6 by shape: rise_fall = bell, formation = rising, decay = decreasing, flat = background (a feature with max_t0 >= factor can only be rise_fall or formation: rises_over_t0); under 3 points rising if max_t0 >= factor, else background";
const ROW_RULE: &str = "the class of the row is the first of bell, rising, decreasing, background among its conditions; a tie takes the larger max_t0, then the first condition";

fn cell_json(name: &str, c: &Cell) -> Value {
    let ci = c.t_half.map_or(Value::Null, |h| floats(&[h[1], h[2]]));
    Obj::new()
        .put("condition", text(name))
        .put("class", text(c.class))
        .put(
            "reasons",
            Value::Arr(c.reasons.iter().map(|r| text(r)).collect()),
        )
        .put("form", c.form.map_or(Value::Null, |f| text(f.0.name())))
        .put("form_gap", c.form.map_or(Value::Null, |f| num(f.1)))
        .n("max_treated", c.max)
        .put("t0_level", opt(c.levels[0]))
        .put("blank_level", opt(c.levels[1]))
        .put("dark_level", opt(c.levels[2]))
        .put("max_t0", opt(c.ratios[0]))
        .put("max_blank", opt(c.ratios[1]))
        .put("treated_dark", opt(c.ratios[2]))
        .put("t_max_min", opt(c.t_max))
        .put("t_half_min", opt(c.t_half.map(|h| h[0])))
        .put("t_half_ci", ci)
        .put("times", floats(&c.series.0))
        .put("mean", floats(&c.series.1))
        .put(
            "n",
            Value::Arr(c.series.2.iter().map(|&k| int(k)).collect()),
        )
        .done()
}

/// The cell that gives the class of the row (`ROW_RULE`).
fn pick(cells: &[Cell]) -> usize {
    let rank = |c: &Cell| CLASSES.iter().position(|k| *k == c.class).unwrap_or(4);
    (1..cells.len()).fold(0, |b, i| {
        let (x, y) = (&cells[i], &cells[b]);
        let better = rank(x) < rank(y)
            || (rank(x) == rank(y) && x.ratios[0].unwrap_or(0.0) > y.ratios[0].unwrap_or(0.0));
        if better {
            i
        } else {
            b
        }
    })
}

/// The reason of the pseudocount choice under the noise rule: how the noise was measured, the numbers, and how many rows change class against the time-0 median rule.
fn noise_reason(per_row: &[f64], note: &str, changed: usize, median_pc: f64) -> String {
    let mut v = per_row.to_vec();
    crate::sortc::by(&mut v, f64::total_cmp);
    let (lo, hi) = (
        v.first().copied().unwrap_or(0.0),
        v.last().copied().unwrap_or(0.0),
    );
    format!(
        "no blank: the noise area of the window of each row ({note}), not below the floor; the value is the median, rows run from {lo:.0} to {hi:.0}; {changed} of {} rows change class against the rule of the time-0 median (pseudocount {median_pc:.0})",
        v.len()
    )
}

fn names_of(l: &Loaded, cols: &[usize]) -> Value {
    Value::Arr(cols.iter().map(|&i| text(&l.names[i])).collect())
}

fn condition_json(l: &Loaded, c: &Cond, counts: [i64; 5]) -> Value {
    let treated: Vec<usize> = c.at.iter().flatten().copied().collect();
    let n = Value::Arr(c.at.iter().map(|x| int(x.len() as i64)).collect());
    let cnt = CLASSES
        .iter()
        .chain((counts[4] > 0).then_some(&"unavailable"))
        .zip(counts)
        .fold(Obj::new(), |o, (k, v)| o.put(k, int(v)))
        .done();
    Obj::new()
        .put("name", text(&c.name))
        .put("times", floats(&c.times))
        .put("n_per_time", n)
        .put("treated", names_of(l, &treated))
        .put("ignored_no_time", names_of(l, &c.no_time))
        .put("t0", names_of(l, &c.t0))
        .put("blank", names_of(l, &c.blank))
        .put("dark", names_of(l, &c.dark))
        .put("counts", cnt)
        .done()
}

fn choice(key: &str, value: Value, reason: &str) -> Value {
    Obj::new()
        .put("key", text(key))
        .put("value", value)
        .put("reason", text(reason))
        .done()
}

pub(crate) struct Opts {
    pub(crate) quantity: String,
    pub(crate) factor: f64,
    pub(crate) floor: f64,
    pub(crate) pseudo: Option<f64>,
    pub(crate) drop: f64,
    pub(crate) band: f64,
}

pub(crate) fn opts_of(params: &[(String, Value)]) -> Result<Opts> {
    let o = Opts {
        quantity: param(params, "quantity")
            .and_then(Value::str)
            .unwrap_or("area")
            .to_string(),
        factor: number(params, "factor").unwrap_or(3.0),
        floor: number(params, "floor").unwrap_or(FLOOR),
        pseudo: number(params, "pseudocount"),
        drop: number(params, "drop").unwrap_or(RefOpts::default().drop),
        band: number(params, "response_band").unwrap_or(BAND),
    };
    let bad = o.quantity != "area" && o.quantity != "height"
        || o.factor.is_nan()
        || o.factor <= 0.0
        || o.floor.is_nan()
        || o.floor < 0.0
        || o.pseudo.is_some_and(|p| p.is_nan() || p < 0.0)
        || !(0.0..=1.0).contains(&o.drop)
        || !band_ok(o.band);
    if bad {
        return Err(Error::new("err.compare.param")
            .with("detail", "quantity must be area or height, the factor > 0, the floor and the pseudocount >= 0, the drop between 0 and 1, the response band above 0 and at most 1"));
    }
    Ok(o)
}

/// Everything the class of every row and condition needs: the options, the table as read, the conditions, the pseudocount and its origin, the cells (row, condition).
pub(crate) struct Classified {
    pub(crate) o: Opts,
    pub(crate) l: Loaded,
    pub(crate) conds: Vec<Cond>,
    pub(crate) pc: (f64, &'static str),
    /// The pseudocount of each row and how it was measured, with the noise rule.
    pub(crate) row_pc: Option<(Vec<f64>, String)>,
    pub(crate) cells: Vec<Vec<Cell>>,
    /// The columns of the series (treated and time-0 files, never a blank or a dark control): the files whose response is measured.
    pub(crate) used: Vec<usize>,
}

pub(crate) fn classify(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    falls: &mut Falls,
) -> Result<Classified> {
    let o = opts_of(params)?;
    let mut l = load(table, name, &o.quantity, None)?;
    l.note_by_name(samples)?;
    duplicate_names(&l)?;
    let cols = columns(&l, samples)?;
    let conds = conditions(&cols);
    if conds.is_empty() {
        return Err(Error::new("err.kinclass.noTreated").with(
            "detail",
            "no column is a treated sample: give a samples file or names with a time",
        ));
    }
    let of_role =
        |role: &str| -> Vec<usize> { (0..cols.len()).filter(|&i| cols[i].role == role).collect() };
    let values = |cs: &[usize]| {
        l.matrix
            .iter()
            .flat_map(|r| cs.iter().map(move |&i| r[i]))
            .collect::<Vec<f64>>()
    };
    let mut pc = match o.pseudo {
        Some(p) => (p, "given"),
        None => level_pseudocount(table, params, o.floor, &|r| values(&of_role(r))),
    };
    let mut row_pc = None;
    if o.pseudo.is_none()
        && let Some((areas, note)) = crate::presence_noise::from_params(params)?
    {
        if areas.len() != l.ids.len() {
            return Err(Error::new("err.compare.param")
                .with("detail", "row_noise does not have one value per row"));
        }
        if let Some((typical, per_row)) = noise_rule(&areas, o.floor) {
            pc = (typical, "noise");
            row_pc = Some((per_row, note));
        }
    }
    let used: Vec<usize> = (0..cols.len())
        .filter(|&i| matches!(cols[i].role.as_str(), "t0" | "sample"))
        .collect();
    let cells = l
        .matrix
        .iter()
        .enumerate()
        .map(|(f, a)| {
            let p = row_pc.as_ref().map_or(pc.0, |r| r.0[f]);
            conds
                .iter()
                .map(|c| cell_with(a, c, p, o.factor, o.drop, falls))
                .collect()
        })
        .collect();
    falls.check()?;
    Ok(Classified {
        o,
        l,
        conds,
        pc,
        row_pc,
        cells,
        used,
    })
}

/// The `kinetic-class/1` text of `table` (named `name`) under `params`; `samples` is an optional `samples/1` document (roles, times and series of the files).
pub fn kinetic_class_text(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<String> {
    text_with(params, name, table, samples, Falls::fit())
}

/// The series whose fall `kinetic_class_text` fits, each once.
pub fn falls_needed(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<Vec<Points>> {
    let mut falls = Falls::list();
    classify(params, name, table, samples, &mut falls)?;
    Ok(falls.listed())
}

/// `kinetic_class_text` from the falls of `falls_needed`, in its order.
pub fn kinetic_class_text_from(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    falls: Vec<Fall>,
) -> Result<String> {
    text_with(params, name, table, samples, Falls::given(falls))
}

fn text_with(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
    mut falls: Falls,
) -> Result<String> {
    let Classified {
        o,
        l,
        conds,
        pc,
        row_pc,
        cells,
        used,
    } = classify(params, name, table, samples, &mut falls)?;
    let mut counts = vec![[0i64; 5]; conds.len()];
    let mut totals = [0i64; 5];
    let mut rows = Vec::with_capacity(cells.len());
    for (f, cells) in cells.iter().enumerate() {
        let at = |c: &Cell| CLASSES.iter().position(|k| *k == c.class).unwrap_or(4);
        cells
            .iter()
            .enumerate()
            .for_each(|(i, c)| counts[i][at(c)] += 1);
        let top = pick(cells);
        totals[at(&cells[top])] += 1;
        rows.push(row_json(&l, f, &conds, cells, top));
    }
    let noise = match &row_pc {
        Some((per_row, note)) => {
            let plain: Vec<(String, Value)> = params
                .iter()
                .filter(|(k, _)| k != "row_noise")
                .cloned()
                .collect();
            // only its classes are read, so its falls are not fitted
            let before = classify(&plain, name, table, samples, &mut Falls::list())?;
            let changed = (0..cells.len())
                .filter(|&f| {
                    cells[f][pick(&cells[f])].class != before.cells[f][pick(&before.cells[f])].class
                })
                .count();
            Some(noise_reason(per_row, note, changed, before.pc.0))
        }
        None => None,
    };
    let ev = fileresp::evidence(&l.matrix, &l.names, &used, o.band);
    Ok(write(&report(
        &o, &l, name, table, pc, &conds, &counts, totals, rows, noise, ev,
    )))
}

/// One row of the report: the class of the row (from its best condition) and the numbers of every condition.
fn row_json(l: &Loaded, f: usize, conds: &[Cond], cells: &[Cell], top: usize) -> Value {
    let c = &cells[top];
    let by: Vec<Value> = conds
        .iter()
        .zip(cells)
        .map(|(k, c)| cell_json(&k.name, c))
        .collect();
    Obj::new()
        .put("id", text(&l.ids[f]))
        .n("mz", l.mz[f])
        .n("rt_min", l.rt[f])
        .put("class", text(c.class))
        .put("condition", text(&conds[top].name))
        .put("max_t0", opt(c.ratios[0]))
        .put("max_blank", opt(c.ratios[1]))
        .put("treated_dark", opt(c.ratios[2]))
        .put("t_max_min", opt(c.t_max))
        .put("t_half_min", opt(c.t_half.map(|h| h[0])))
        .put(
            "t_half_ci",
            c.t_half.map_or(Value::Null, |h| floats(&[h[1], h[2]])),
        )
        .put("by_condition", Value::Arr(by))
        .done()
}

#[allow(clippy::too_many_arguments)]
fn report(
    o: &Opts,
    l: &Loaded,
    name: &str,
    table: &[u8],
    pc: (f64, &str),
    conds: &[Cond],
    counts: &[[i64; 5]],
    totals: [i64; 5],
    rows: Vec<Value>,
    noise: Option<String>,
    ev: Evidence,
) -> Value {
    let params = Obj::new()
        .put("quantity", text(&o.quantity))
        .n("factor", o.factor)
        .n("pseudocount", pc.0)
        .put("pseudocount_origin", text(pc.1))
        .n("floor", o.floor)
        .n("drop", o.drop)
        .n("response_band", o.band)
        .i("n_boot", N_BOOT as i64)
        .done();
    let mut choices = Vec::new();
    for (key, set, v, why) in [
        ("quantity", o.quantity != "area", text("area"), "area unless quantity says height"),
        ("factor", o.factor != 3.0, num(3.0), "the factor of table.compare: the ratio a feature must reach against T0, the blank and the dark control"),
        ("floor", o.floor != FLOOR, num(FLOOR), "smallest estimated pseudocount, in the unit of the quantity"),
        ("drop", o.drop != RefOpts::default().drop, num(RefOpts::default().drop), "the fall of a rise and fall of table.compare: the end at or below this fraction of the peak"),
        ("response_band", o.band != BAND, num(BAND), "a file whose response is under this or over its inverse is named in warnings"),
    ] {
        if !set {
            choices.push(choice(key, v, &format!("default; {why}")));
        }
    }
    choices.push(choice("pseudocount", num(pc.0), match pc.1 {
        "given" => "given with pseudocount",
        "blanks" => "3 x the median of the positive values of the blank columns, not below the floor",
        "reference" if o.pseudo.is_none() => "no positive blank value: 3 x the median of the positive values of the T0 columns, not below the floor; give the .mzidx of the T0 files (--index or the index port) to judge presence against the noise of each row instead",
        "reference" => "no positive blank value: 3 x the median of the positive values of the T0 columns, not below the floor; give the .mzidx of the T0 files (--index or the index port) to judge presence against the noise of each row instead",
        "noise" => noise.as_deref().unwrap_or(""),
        "detected" => "no blank level: the smallest detected value of the T0 and treated columns, not below the floor (a detected peak is not noise); give the .mzidx of the T0 files (--index or the index port) to judge presence against the noise of each row instead",
        _ => "no positive blank or T0 value: the floor",
    }));
    choices.push(choice("level_statistic", text("max"), "default; a control level is the maximum of its columns, as in table.compare; a treated point is the mean of its replicates"));
    choices.push(choice("class_rules", text(CLASS_RULES), "fixed rules; the shape is the AICc best of formation, rise_fall, flat and decay; nothing is removed"));
    choices.push(choice("row_class", text(ROW_RULE), "fixed rule"));
    choices.push(choice("file_response", ev.value, &ev.reason));
    choices.extend(l.left_out());
    let cnt = CLASSES
        .iter()
        .chain((totals[4] > 0).then_some(&"unavailable"))
        .zip(totals)
        .fold(Obj::new(), |o, (k, v)| o.put(k, int(v)))
        .done();
    let conditions = conds
        .iter()
        .zip(counts)
        .map(|(c, k)| condition_json(l, c, *k))
        .collect();
    Obj::new()
        .put("schema", text("kinetic-class/1"))
        .put(
            "table",
            Obj::new()
                .put("name", text(&strip_mzml(name)))
                .put("sha256", text(&sha256_hex(table)))
                .i("rows", l.ids.len() as i64)
                .i("files", l.names.len() as i64)
                .done(),
        )
        .put("params", params)
        .put("choices", Value::Arr(choices))
        .put("warnings", Value::Arr(ev.warnings))
        .put("conditions", Value::Arr(conditions))
        .put("counts", cnt)
        .put("rows", Value::Arr(rows))
        .done()
}

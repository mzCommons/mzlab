//! The JSON of `trend/1` (`flow_trend`): the cells, the rows, the report and the choices it prints.

use super::{Built, Cell, FULL_FOLD, MIN_FIT, MIN_FOLD, WEIGHTS};
use crate::import::strip_mzml;
use mzlab_core::budget::sha256_hex;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{floats, int, num, opt, text, Obj};

pub(super) fn cell_json(name: &str, c: &Cell) -> Value {
    Obj::new()
        .put("condition", text(name))
        .put("direction", text(c.direction))
        .put("log2fc", opt(c.log2fc))
        .put("rho", opt(c.rho))
        .i("n_points", c.times.len() as i64)
        .put("fit", fit_json(c.fit))
        .n("trend", c.trend)
        .put("times", floats(&c.times))
        .put("mean", floats(&c.mean))
        .put("n", Value::Arr(c.n.iter().map(|&k| int(k)).collect()))
        .done()
}

fn fit_json(f: Option<(f64, f64)>) -> Value {
    f.map_or(Value::Null, |(s, r2)| {
        Obj::new().n("slope_log2_per_min", s).n("r2", r2).done()
    })
}

fn choice(key: &str, value: Value, reason: &str) -> Value {
    Obj::new()
        .put("key", text(key))
        .put("value", value)
        .put("reason", text(reason))
        .done()
}

pub(super) fn row_json(b: &Built, f: usize, s: (usize, f64, [f64; 3]), rank: i64) -> Value {
    let (best, score, parts) = s;
    let c = &b.cells[f][best];
    let lv = b.levels.as_ref().and_then(|v| {
        v.iter()
            .find(|(id, _)| *id == b.l.ids[f])
            .map(|x| x.1.as_str())
    });
    let by: Vec<Value> = b
        .series
        .iter()
        .zip(&b.cells[f])
        .map(|(s, c)| cell_json(&s.name, c))
        .collect();
    Obj::new()
        .put("id", text(&b.l.ids[f]))
        .n("mz", b.l.mz[f])
        .n("rt_min", b.l.rt[f])
        .i("rank", rank)
        .n("priority", score)
        .put(
            "parts",
            Obj::new()
                .n("trend", parts[0])
                .n("intensity", parts[1])
                .n("level", parts[2])
                .done(),
        )
        .put("level", lv.map_or(Value::Null, text))
        .put("condition", text(&b.series[best].name))
        .put("direction", text(c.direction))
        .put("log2fc", opt(c.log2fc))
        .put("rho", opt(c.rho))
        .i("n_points", c.times.len() as i64)
        .b("few_points", c.times.len() < b.o.min_fit)
        .put("fit", fit_json(c.fit))
        .put("by_condition", Value::Arr(by))
        .done()
}

pub(super) fn report(b: &Built, name: &str, table: &[u8], rows: Vec<Value>) -> Value {
    let o = &b.o;
    let params = Obj::new()
        .put("quantity", text(&o.quantity))
        .n("min_fold", o.min_fold)
        .i("min_fit", o.min_fit as i64)
        .n("full_fold", o.full_fold)
        .n("w_trend", o.w[0])
        .n("w_intensity", o.w[1])
        .n("w_level", o.w[2])
        .n("pseudocount", b.pc.0)
        .put("pseudocount_origin", text(b.pc.1))
        .n("floor", o.floor)
        .done();
    let mut counts = [0i64; 4];
    for cs in &b.cells {
        let best = super::best_condition(cs);
        counts[["rising", "falling", "flat"]
            .iter()
            .position(|d| *d == cs[best].direction)
            .unwrap_or(3)] += 1;
    }
    let conditions: Vec<Value> = b
        .series
        .iter()
        .map(|s| {
            Obj::new()
                .put("name", text(&s.name))
                .put(
                    "times",
                    floats(&s.points.iter().map(|p| p.0).collect::<Vec<_>>()),
                )
                .put(
                    "columns",
                    Value::Arr(
                        s.points
                            .iter()
                            .map(|p| Value::Arr(p.1.iter().map(|&i| text(&b.l.names[i])).collect()))
                            .collect(),
                    ),
                )
                .done()
        })
        .collect();
    Obj::new()
        .put("schema", text("trend/1"))
        .put(
            "table",
            Obj::new()
                .put("name", text(&strip_mzml(name)))
                .put("sha256", text(&sha256_hex(table)))
                .i("rows", b.l.ids.len() as i64)
                .i("files", b.l.names.len() as i64)
                .done(),
        )
        .put("params", params)
        .put("choices", Value::Arr(choices(b)))
        .put("conditions", Value::Arr(conditions))
        .put("counts", {
            let count = Obj::new()
                .i("rising", counts[0])
                .i("falling", counts[1])
                .i("flat", counts[2]);
            if counts[3] > 0 {
                count.i("unavailable", counts[3])
            } else {
                count
            }
            .done()
        })
        .put("rows", Value::Arr(rows))
        .done()
}

fn choices(b: &Built) -> Vec<Value> {
    let o = &b.o;
    let mut v = Vec::new();
    for (key, given, dflt, why) in [
        ("min_fold", o.min_fold != MIN_FOLD, num(MIN_FOLD), "fold of the last point over the first that makes a direction rising or falling"),
        ("min_fit", o.min_fit as f64 != MIN_FIT, num(MIN_FIT), "points a condition needs for the line of log2(mean + pseudocount) over time; with fewer, fit is null and few_points true"),
        ("full_fold", o.full_fold != FULL_FOLD, num(FULL_FOLD), "fold at which the size of a trend counts in full"),
        ("weights", o.w != WEIGHTS, floats(&WEIGHTS), "w_trend, w_intensity, w_level of the priority"),
    ] {
        if !given {
            v.push(choice(key, dflt, &format!("default; {why}")));
        }
    }
    let pc_why = match b.pc.1 {
        "given" => "given with pseudocount",
        "blanks" => "3 x the median of the positive values of the blank columns, not below the floor",
        "reference" => "no positive blank value: 3 x the median of the positive values of the T0 columns, not below the floor",
        "detected" => "no blank level: the smallest detected value of the T0 and treated columns, not below the floor (a detected peak is not noise)",
        _ => "no positive blank or T0 value: the floor",
    };
    v.push(choice("pseudocount", num(b.pc.0), pc_why));
    v.push(choice("points", text("mean of the replicates at each time; T0 columns are time 0 when no treated column is at 0"), "fixed rule; n gives the replicates of each point"));
    v.push(choice("trend", text("monotonicity x size: |Spearman rho| (1 with two points) x min(1, |log2fc| / log2(full_fold)); the condition with the largest trend is the row's"), "fixed rule"));
    v.push(choice(
        "intensity",
        text("log10(1 + largest mean) / log10(1 + largest mean of the table)"),
        "fixed rule",
    ));
    let lv = if b.levels.is_some() {
        "from annot/1 by id: 1 = 1, 2* = 0.75, 3* = 0.5, 4 = 0.25, 5 or none = 0"
    } else {
        "no annot/1 given: 0 for every row"
    };
    v.push(choice("level", text(lv), "fixed rule"));
    v.push(choice("priority", text("w_trend x trend + w_intensity x intensity + w_level x level; rank 1 = highest, ties in table order; nothing is removed"), "fixed rule"));
    v.extend(b.l.left_out());
    v
}

//! The `competition/1` document: params, units, equations, the rate of every run, the fit of each matrix, the difference and every choice.

use mzlab_core::json::Value;
use mzlab_core::jsonb::{int, num, text, write, Obj};
use mzlab_core::kinetics::probe::chain::{Chain, Table, MATRICES};
use mzlab_core::kinetics::probe::contrast::Maximum;
use mzlab_core::kinetics::probe::curve::Fit;

use super::competition::Set;

fn pair(v: [f64; 2]) -> Value {
    Value::Arr(vec![num(v[0]), num(v[1])])
}

fn units(set: &Set) -> Value {
    let (c, t) = (set.conc_unit, set.time_unit);
    Obj::new()
        .put("concentration", text(c))
        .put("time", text(t))
        .put("rate", text(&format!("{c}/{t}")))
        .put("slope", text(&format!("1/{t}")))
        .put("probe_k", text("1/(M s)"))
        .put("scavenging", text("1/s"))
        .done()
}

fn equations() -> Value {
    Obj::new()
        .put("run", text("area = A exp(-k t); rate = k C0"))
        .put("matrix", text("rate = Rmax C0 / (C0 + K)"))
        .put("scavenging", text("scavenging = probe_k K (K in mol/L)"))
        .put(
            "difference",
            text("difference = scavenging(sample) - scavenging(blank)"),
        )
        .done()
}

/// One matrix from its own runs, under its own maximum.
fn matrix(set: &Set, name: &str, n: usize, fit: &Option<Fit>) -> Value {
    let mut o = Obj::new().put("matrix", text(name)).i("n", n as i64);
    match fit {
        Some(Fit::Saturation {
            rmax,
            k,
            k_interval,
        }) => {
            o = o
                .put("model", text("saturation"))
                .n("rmax", *rmax)
                .n("k", *k)
                .put("k_interval", pair(*k_interval));
            if set.probe_k > 0.0 {
                let factor = set.probe_k * set.to_molar;
                o = o
                    .n("scavenging", factor * k)
                    .put("scavenging_interval", pair(k_interval.map(|v| factor * v)));
            }
        }
        Some(Fit::Slope { slope, interval }) => {
            o = o
                .put("model", text("slope"))
                .n("slope", *slope)
                .put("slope_interval", pair(*interval));
        }
        Some(Fit::Plateau) => o = o.put("model", text("plateau")),
        None => o = o.put("model", text("unresolved")),
    }
    o.done()
}

fn difference(set: &Set, found: &Chain) -> Value {
    let Some(c) = &found.contrast else {
        return Value::Null;
    };
    let shared = c.maximum == Maximum::Shared;
    let mut o = Obj::new()
        .put("maximum", text(if shared { "shared" } else { "separate" }))
        .put("rmax", pair(c.matrices.map(|m| m.rmax)))
        .put("k", pair(c.matrices.map(|m| m.k)));
    if set.probe_k > 0.0 {
        o = o
            .put("scavenging", pair(c.scavenging))
            .n("difference", c.difference)
            .put("interval", pair(c.interval));
    }
    o.done()
}

fn runs(table: &Table, found: &Chain) -> Vec<Value> {
    found
        .runs
        .iter()
        .map(|r| {
            let n = table
                .series
                .iter()
                .find(|s| s.id == r.id)
                .map_or(0, |s| s.times.len());
            Obj::new()
                .put("run", text(&r.id))
                .put("matrix", text(MATRICES[r.matrix]))
                .n("concentration", r.concentration)
                .i("n", n as i64)
                .n("rate", r.rate)
                .n("se", r.se)
                .put("interval", pair(r.interval))
                .done()
        })
        .collect()
}

/// The `warn.*` keys of a result; `present` are the matrices of the table.
fn warnings(table: &Table, found: &Chain, present: &[usize]) -> Vec<String> {
    let unfitted = present
        .iter()
        .any(|&m| !matches!(found.fits[m], Some(Fit::Saturation { .. })));
    [
        ("warn.flow.competition.missing", table.missing > 0),
        ("warn.flow.competition.skipped", !found.skipped.is_empty()),
        ("warn.flow.competition.noK", unfitted),
        (
            "warn.flow.competition.noDifference",
            present.len() == 2 && found.contrast.is_none(),
        ),
    ]
    .iter()
    .filter(|w| w.1)
    .map(|w| w.0.to_string())
    .collect()
}

pub(super) fn document(set: &Set, table: &Table, found: &Chain) -> (String, Vec<String>) {
    let shared = set.maximum == Maximum::Shared;
    let params = Obj::new()
        .put("maximum", text(if shared { "shared" } else { "separate" }))
        .put("conc_unit", text(set.conc_unit))
        .put("time_unit", text(set.time_unit))
        .n("probe_k", set.probe_k)
        .put("probe_source", text(&set.probe_source))
        .put("ion", text(&set.ion))
        .put("seed", int(i64::from(set.seed)))
        .done();
    let present: Vec<usize> = (0..MATRICES.len())
        .filter(|&m| table.series.iter().any(|s| s.matrix == m))
        .collect();
    let matrices = present.iter().map(|&m| {
        let n = found.runs.iter().filter(|r| r.matrix == m).count();
        matrix(set, MATRICES[m], n, &found.fits[m])
    });
    let warnings = warnings(table, found, &present);
    let mut choices = vec![
        "rate of a run: k of the decay fit times the prepared concentration",
        "scatter of the areas, relative to the largest of each run, pooled over all runs",
        "K reported only when the curve is told apart from a straight line and from a plateau (95 %)",
    ];
    if set.probe_k > 0.0 {
        choices.push("probe_k taken as exact");
    }
    if shared {
        choices
            .push("one Rmax for blank and sample in the difference; each matrix fit keeps its own");
    }
    let document = Obj::new()
        .put("format", text("competition/1"))
        .put("params", params)
        .put("units", units(set))
        .put("equations", equations())
        .put("runs", Value::Arr(runs(table, found)))
        .put(
            "skipped",
            Value::Arr(found.skipped.iter().map(|s| text(s)).collect()),
        )
        .i("points_without_area", table.missing as i64)
        .put("matrices", Value::Arr(matrices.collect()))
        .put("difference", difference(set, found))
        .put(
            "choices",
            Value::Arr(choices.iter().map(|s| text(s)).collect()),
        )
        .put(
            "warnings",
            Value::Arr(warnings.iter().map(|s| text(s)).collect()),
        )
        .done();
    let mut json = write(&document);
    json.push('\n');
    (json, warnings)
}

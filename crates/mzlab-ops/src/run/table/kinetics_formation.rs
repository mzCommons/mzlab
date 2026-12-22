//! The opt-in formation-decay fit of `quant.kinetics@1`: a product ion listed in `products` rises from the parent and decays, so it is fitted with
//! the consecutive model `mzlab_core::kinetics::fit_consecutive` instead of a first-order decay. The parent's k1 is taken from the parent's own
//! first-order fit in the same series (`parent`) or given (`k1`). Nothing here runs, and no key is written, when `products` is empty.

use mzlab_core::json::Value;
use mzlab_core::jsonb::{num, text};
use mzlab_core::kinetics::fit_consecutive;
use mzlab_core::stats::wspearman;

use super::kinetics::{data_of, r2_of, unfit, Choice, File, Pt};
use super::kinetics_read::Set;

/// The extra `params` keys: none for the default (first-order only), so the default bytes do not change.
pub(super) fn params_of(set: &Set) -> Vec<(&'static str, Value)> {
    if set.products.is_empty() {
        return Vec::new();
    }
    let ids = set.products.iter().map(|p| text(p)).collect();
    vec![
        ("products", Value::Arr(ids)),
        ("parent", text(&set.parent)),
        ("k1", num(set.k1)),
    ]
}

/// Ids the fit loop must visit: the products and the parent, even when `ids` leaves them out.
pub(super) fn needed(set: &Set) -> Vec<String> {
    let mut v = set.products.clone();
    if set.k1 <= 0.0 && !set.parent.is_empty() {
        v.push(set.parent.clone());
    }
    v
}

fn k_of(fits: &[Value], id: &str, series: &str) -> Option<f64> {
    fits.iter()
        .find(|f| {
            f.get("id").and_then(Value::str) == Some(id)
                && f.get("series").and_then(Value::str) == Some(series)
        })
        .and_then(|f| f.get("k").and_then(Value::f64))
        .filter(|k| *k > 0.0)
}

/// The formation-decay fit of one product and series; `done` holds the first-order fits of the others (the parent's among them).
pub(super) fn formation_json(
    id: &str,
    sr: &str,
    pts: &[&Pt],
    files: &[File],
    set: &Set,
    done: &[Value],
    log: &mut Vec<Choice>,
) -> (Value, Vec<&'static str>) {
    let d = data_of(id, sr, pts, files);
    let head = d.head.put("model", text("formation_decay"));
    if let Some(why) = unfit(&d.times, &d.y) {
        return (head.put("error", text(why)).done(), vec!["notFitted"]);
    }
    let (k1, source) = if set.k1 > 0.0 {
        (Some(set.k1), "given".to_string())
    } else {
        (
            k_of(done, &set.parent, sr),
            format!("parent:{}", set.parent),
        )
    };
    let Some(k1) = k1 else {
        return (
            head.put("error", text("no_parent_k")).done(),
            vec!["notFitted"],
        );
    };
    log.push(Choice(
        "model".into(),
        id.into(),
        "formation_decay".into(),
        format!("{sr}: listed in products; k1 from {source}"),
    ));
    let (f, sse) = fit_consecutive(&d.t, &d.y, k1, set.boot, set.seed);
    let reliable = d.y.len() >= 5;
    let o = head
        .put(
            "times",
            Value::Arr(d.times.iter().map(|v| num(*v)).collect()),
        )
        .n("k1", k1)
        .put("k1_source", text(&source))
        .extend(f)
        .put("r2", r2_of(&d.y, sse))
        .n("spearman_time", wspearman(&d.t, &d.y, None))
        .b("reliable", reliable)
        .done();
    let flags = [
        (!reliable, "fewPoints"),
        (o.get("t_zero").is_some(), "lateStart"),
    ];
    (o, flags.iter().filter(|c| c.0).map(|c| c.1).collect())
}

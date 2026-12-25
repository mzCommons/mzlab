//! The `pair/1` document: the pairs with the mass error, the RT difference and the rule of each, the rows left without a partner, the parameters, the
//! adducts used and every automatic choice, plus the same pairs as CSV (unmatched rows last, rule `unmatched`).

use super::pairs::Matched;
use super::params::Params;
use super::table::Row;
use super::warp::Map;
use mzlab_core::csv_out::csv_cell;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, write, Obj};
use mzlab_core::specwrite::rounded;

fn round(v: f64, d: i32) -> f64 {
    let f = 10f64.powi(d);
    (v * f).round() / f
}

fn row_value(r: &Row) -> Value {
    Obj::new()
        .put("id", text(&r.id))
        .n("mz", round(r.mz, 5))
        .n("rt", round(r.rt, 4))
        .done()
}

fn adducts_value(list: &[super::params::Adduct]) -> Value {
    Value::Arr(
        list.iter()
            .map(|a| {
                Obj::new()
                    .put("name", text(&a.name))
                    .n("k", a.k)
                    .n("shift", round(a.shift, 6))
                    .n("z", a.z)
                    .done()
            })
            .collect(),
    )
}

fn choice(what: &str, detail: Vec<(&str, Value)>) -> Value {
    detail
        .into_iter()
        .fold(Obj::new().put("what", text(what)), |o, (k, v)| o.put(k, v))
        .done()
}

/// The last CSV cell of a line with the map on (the mapped negative RT, or empty); nothing with the map off.
fn tail(map: Option<&Map>, rt: Option<f64>) -> String {
    match (map, rt) {
        (None, _) => String::new(),
        (Some(_), Some(t)) => format!(",{}", rounded(t, 4)),
        (Some(_), None) => ",".to_string(),
    }
}

/// The CSV lines of the rows without a partner (rule `unmatched`).
fn free_lines(pos: &[Row], neg: &[Row], m: &Matched, map: Option<&Map>) -> String {
    let p_end = |rt: Option<f64>| tail(map, rt);
    let mut csv = String::new();
    for &i in &m.pos_free {
        csv += &format!(
            "{},,unmatched,,,,{},,,{}\n",
            csv_cell(&pos[i].id, ','),
            rounded(pos[i].rt, 4),
            p_end(None)
        );
    }
    for &i in &m.neg_free {
        csv += &format!(
            ",{},unmatched,,,,,{},,{}\n",
            csv_cell(&neg[i].id, ','),
            rounded(neg[i].rt, 4),
            p_end(map.map(|w| w.rt[i]))
        );
    }
    csv
}

/// The CSV (pairs, then the rows without a partner) and the pairs as values; with the map on, the mapped negative RT is one more column and key.
fn lines(
    pos: &[Row],
    neg: &[Row],
    m: &Matched,
    map: Option<&Map>,
    p: &Params,
) -> (String, Vec<Value>) {
    let p_end = |rt: Option<f64>| tail(map, rt);
    let mut csv =
        String::from("pos_id,neg_id,rule,neutral_mass,err_da,err_ppm,rt_pos,rt_neg,drt,mutual");
    csv += if map.is_some() {
        ",rt_neg_mapped\n"
    } else {
        "\n"
    };
    let mut pairs = Vec::new();
    for x in &m.pairs {
        let rule = format!(
            "{} / {}",
            p.pos[x.pos_adduct].name, p.neg[x.neg_adduct].name
        );
        let (a, b) = (&pos[x.pos], &neg[x.neg]);
        csv += &format!(
            "{},{},{},{},{},{},{},{},{},{}{}\n",
            csv_cell(&a.id, ','),
            csv_cell(&b.id, ','),
            csv_cell(&rule, ','),
            rounded(x.neutral(), 5),
            rounded(x.err_da(), 5),
            rounded(x.err_ppm(), 2),
            rounded(a.rt, 4),
            rounded(b.rt, 4),
            rounded(x.drt, 4),
            x.mutual,
            p_end(Some(a.rt + x.drt))
        );
        let mut o = Obj::new()
            .put("pos", text(&a.id))
            .put("neg", text(&b.id))
            .put("rule", text(&rule))
            .n("neutral_mass", round(x.neutral(), 5))
            .n("err_da", round(x.err_da(), 5))
            .n("err_ppm", round(x.err_ppm(), 2))
            .n("rt_pos", round(a.rt, 4))
            .n("rt_neg", round(b.rt, 4));
        if map.is_some() {
            o = o.n("rt_neg_mapped", round(a.rt + x.drt, 4));
        }
        pairs.push(
            o.n("drt", round(x.drt, 4))
                .n("dist", round(x.dist, 3))
                .b("mutual", x.mutual)
                .i("pos_partners", x.pos_n as i64)
                .i("neg_partners", x.neg_n as i64)
                .done(),
        );
    }
    csv += &free_lines(pos, neg, m, map);
    (csv, pairs)
}

/// The parameters used, the counts and every automatic choice.
fn head(
    pos: &[Row],
    neg: &[Row],
    m: &Matched,
    map: Option<&Map>,
    p: &Params,
) -> (Value, Value, Vec<Value>) {
    let names = |l: &[super::params::Adduct]| {
        l.iter()
            .map(|a| a.name.clone())
            .collect::<Vec<_>>()
            .join(",")
    };
    let mut params = Obj::new()
        .n("rt_tol", p.rt_tol)
        .n("mass_tol", p.mass_tol)
        .put("mass_unit", text(p.unit_name()))
        .put("pos_adducts", text(&names(&p.pos)))
        .put("neg_adducts", text(&names(&p.neg)));
    // the map keys only when it is on: the bytes of a default run stay as they were
    if p.warp {
        params = params
            .put("rt_warp", text("piecewise"))
            .n("rt_gap", p.rt_gap);
    }
    let params = params.done();
    let counts = Obj::new()
        .i("pos_rows", pos.len() as i64)
        .i("neg_rows", neg.len() as i64)
        .i("pairs", m.pairs.len() as i64)
        .i("mutual", m.pairs.iter().filter(|x| x.mutual).count() as i64)
        .i("pos_unmatched", m.pos_free.len() as i64)
        .i("neg_unmatched", m.neg_free.len() as i64)
        .done();
    let mut choices = vec![
        choice("rule", vec![("text", text("pair when |RT(neg) - RT(pos)| <= rt_tol and |M(neg) - M(pos)| <= mass_tol; M = (mz * z - shift) / k of the adduct"))]),
        choice("adducts", vec![("side", text("pos")), ("list", adducts_value(&p.pos))]),
        choice("adducts", vec![("side", text("neg")), ("list", adducts_value(&p.neg))]),
        choice("mass_error", vec![("basis", text("neutral mass of the pair (mean of the two), ppm or Da as mass_unit")), ("sign", text("negative minus positive"))]),
        choice("mutual", vec![("basis", text("nearest partner of both rows by the mass and RT errors scaled by their tolerances; every other pair within both tolerances is kept"))]),
    ];
    choices.extend(map.map(|w| warp_choice(pos, neg, w)));
    (params, counts, choices)
}

/// `rt_warp` (the map, its nodes and every anchor) or `rt_warp_skipped` (fewer than 3 anchors: the RTs are compared as they are).
fn warp_choice(pos: &[Row], neg: &[Row], w: &Map) -> Value {
    let anchors = Value::Arr(
        w.anchors
            .iter()
            .map(|a| {
                let (r, q) = (&pos[a.pos], &neg[a.neg]);
                Obj::new()
                    .put("pos", text(&r.id))
                    .put("neg", text(&q.id))
                    .n("rt_pos", round(r.rt, 4))
                    .n("rt_neg", round(q.rt, 4))
                    .n("shift", round(r.rt - q.rt, 4))
                    .done()
            })
            .collect(),
    );
    let n = Value::Num(w.anchors.len() as f64);
    let Some(c) = &w.curve else {
        return choice(
            "rt_warp_skipped",
            vec![
                (
                    "basis",
                    text("fewer than 3 anchors: the RT axes are compared as they are"),
                ),
                ("n_anchors", n),
                ("anchors", anchors),
            ],
        );
    };
    let (med, max) = c.size();
    let nodes = Value::Arr(
        c.nodes
            .iter()
            .map(|&(rt, sh)| {
                Obj::new()
                    .n("rt_neg", round(rt, 4))
                    .n("shift", round(sh, 4))
                    .done()
            })
            .collect(),
    );
    choice(
        "rt_warp",
        vec![
            ("basis", text("negative RT mapped onto the positive axis before pairing (rt_tol and drt use the mapped RT): anchors are the ions of the same neutral mass nearest of each other in RT within rt_gap; their shifts cut in up to 8 blocks along RT, the median point of each, the line through them (flat outside)")),
            ("n_anchors", n),
            ("median_shift", Value::Num(round(med, 4))),
            ("max_shift", Value::Num(round(max, 4))),
            ("nodes", nodes),
            ("anchors", anchors),
        ],
    )
}

pub fn document(pos: &[Row], neg: &[Row], m: &Matched, map: Option<&Map>, p: &Params) -> String {
    let (csv, pairs) = lines(pos, neg, m, map, p);
    let (params, counts, choices) = head(pos, neg, m, map, p);
    let free = |rows: &[Row], idx: &[usize]| {
        Value::Arr(idx.iter().map(|&i| row_value(&rows[i])).collect())
    };
    write(
        &Obj::new()
            .put("schema", text(super::SCHEMA))
            .put("params", params)
            .put("counts", counts)
            .put("pairs", Value::Arr(pairs))
            .put(
                "unmatched",
                Obj::new()
                    .put("pos", free(pos, &m.pos_free))
                    .put("neg", free(neg, &m.neg_free))
                    .done(),
            )
            .put("choices", Value::Arr(choices))
            .put("csv", text(&csv))
            .done(),
    )
}

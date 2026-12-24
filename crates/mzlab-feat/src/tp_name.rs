//! The names of the products of a parent, from their m/z, formula and RT: the ones of the Dig table (`legacy::lr::names`) and of the transformation scheme.

use std::collections::BTreeMap;

use crate::sortc::SortC;

/// What the name of a product is made from.
pub struct Named<'a> {
    pub id: i64,
    pub mz: f64,
    /// Empty when unknown.
    pub formula: &'a str,
    pub rt: Option<f64>,
}

/// The name of every product, in the order of `es`. `TP 362`: the ion m/z rounded to an integer. Another formula with the same integer (without a formula,
/// another m/z at 0.01) adds `_` and the digits after the point of its m/z (2, or more when two collide): `TP 362_31`. The same formula with another RT
/// (isomers) adds ` A`, ` B`... in the order of RT.
pub fn names(es: &[Named]) -> Vec<String> {
    let mut out = vec![String::new(); es.len()];
    let mut groups: BTreeMap<i64, BTreeMap<String, Vec<usize>>> = BTreeMap::new();
    for (i, e) in es.iter().enumerate() {
        let key = if e.formula.is_empty() {
            format!("mz{:.2}", e.mz)
        } else {
            e.formula.to_string()
        };
        groups
            .entry((e.mz + 0.5).floor() as i64)
            .or_default()
            .entry(key)
            .or_default()
            .push(i);
    }
    for (nom, byf) in groups {
        name_group(es, nom, &byf, &mut out);
    }
    out
}

/// Names the products of one integer m/z: the formulas of `byf` (key -> indexes of `es`) and their isomers.
fn name_group(es: &[Named], nom: i64, byf: &BTreeMap<String, Vec<usize>>, out: &mut [String]) {
    let min_mz = |v: &Vec<usize>| v.iter().map(|&i| es[i].mz).fold(f64::INFINITY, f64::min);
    let mut keys: Vec<(&String, f64)> = byf.iter().map(|(k, v)| (k, min_mz(v))).collect();
    keys.sortc_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(b.0)));
    let mut n = 2;
    if keys.len() > 1 {
        while n < 6 {
            let mut d: Vec<String> = keys.iter().map(|k| digits(k.1, n)).collect();
            d.sortc();
            d.dedup();
            if d.len() == keys.len() {
                break;
            }
            n += 1;
        }
    }
    for (k, mz) in &keys {
        let base = if keys.len() > 1 {
            format!("TP {nom}_{}", digits(*mz, n))
        } else {
            format!("TP {nom}")
        };
        let mut iso = byf[*k].clone();
        iso.sortc_by(|&a, &b| {
            let (x, y) = (es[a].rt, es[b].rt);
            x.is_none()
                .cmp(&y.is_none())
                .then(x.unwrap_or(0.0).total_cmp(&y.unwrap_or(0.0)))
                .then(es[a].id.cmp(&es[b].id))
        });
        for (j, &i) in iso.iter().enumerate() {
            out[i] = if iso.len() > 1 {
                format!("{base} {}", letters(j))
            } else {
                base.clone()
            };
        }
    }
}

fn letters(i: usize) -> String {
    let (mut s, mut i) = (String::new(), i + 1);
    while i > 0 {
        let r = (i - 1) % 26;
        s.insert(0, (b'A' + r as u8) as char);
        i = (i - 1) / 26;
    }
    s
}

fn digits(mz: f64, n: usize) -> String {
    let s = format!("{mz:.6}");
    s.split('.').nth(1).unwrap_or("").chars().take(n).collect()
}

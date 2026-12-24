//! Words for a transformation product from its formula, its m/z and the rule: the net change against the parent, the readable modification and the
//! name (`TP 362`). The unit-resolution search (`legacy::lr`) and the network of mass differences (`network`) write the same ones.

use crate::sortc::SortC;
use std::collections::BTreeMap;

use mzlab_core::elements::parse_formula;

const MINUS: char = '\u{2212}';
const NONE: &str = "\u{2014}";

fn rank(el: &str) -> (u8, &str) {
    match el {
        "C" => (0, ""),
        "H" => (1, ""),
        _ => (2, el),
    }
}

/// `−C2H3 +O3`: what the neutral formula loses and gains against the parent (C, H, then alphabetical); `—` when equal, empty when unknown.
pub fn net_change(formula: &str, parent: &str) -> String {
    let (Ok(f), Ok(p)) = (parse_formula(formula), parse_formula(parent)) else {
        return String::new();
    };
    if formula.is_empty() || parent.is_empty() {
        return String::new();
    }
    let mut d: BTreeMap<&str, i64> = BTreeMap::new();
    for (e, n) in &f {
        *d.entry(e.as_str()).or_default() += *n as i64;
    }
    for (e, n) in &p {
        *d.entry(e.as_str()).or_default() -= *n as i64;
    }
    let part = |sign: char, pos: bool| -> Option<String> {
        let mut els: Vec<(&str, i64)> = d
            .iter()
            .filter(|(_, n)| if pos { **n > 0 } else { **n < 0 })
            .map(|(e, n)| (*e, n.abs()))
            .collect();
        els.sortc_by(|a, b| rank(a.0).cmp(&rank(b.0)));
        (!els.is_empty()).then(|| {
            let mut s = sign.to_string();
            for (e, n) in els {
                s.push_str(e);
                if n != 1 {
                    s.push_str(&n.to_string());
                }
            }
            s
        })
    };
    let out: Vec<String> = [part(MINUS, false), part('+', true)]
        .into_iter()
        .flatten()
        .collect();
    if out.is_empty() {
        NONE.to_string()
    } else {
        out.join(" ")
    }
}

/// `oxidation_to_carbonyl` -> `Oxidation to carbonyl`; `n_dealkylation` -> `N-dealkylation`; `loss of C4H8 + loss of SO2` -> `Loss of C4H8 and SO2`; the parent gives `—`,
/// an unexpected ion an empty text. The ` @ 13.57 min` of an isomer is not part of the rule.
pub fn modification(name: &str, unexpected: bool) -> String {
    if name == "parent" {
        return NONE.to_string();
    }
    if unexpected || name.is_empty() {
        return String::new();
    }
    let name = match name.rfind(" @ ") {
        Some(i) if name[i + 3..].ends_with(" min") => &name[..i],
        _ => name,
    };
    let steps: Vec<String> = name
        .split(" + ")
        .map(|s| {
            // `n_deisopropylation`: the atom that carries the change
            let s = match s.as_bytes() {
                [a @ (b'n' | b'o' | b's'), b'_', ..] => {
                    format!("{}-{}", a.to_ascii_uppercase() as char, &s[2..])
                }
                _ => s.to_string(),
            };
            s.replace('_', " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|s| !s.is_empty())
        .collect();
    let mut out: Vec<String> = Vec::new();
    for s in steps {
        let loss = |t: &str| t.to_lowercase().starts_with("loss of ");
        match out.last_mut() {
            Some(last) if loss(&s) && loss(last) && !last.contains(" + ") => {
                last.push_str(" and ");
                last.push_str(&s[8..]);
            }
            Some(_) => {
                let acronym = s.chars().take(2).all(|c| c.is_uppercase() || c == '-');
                let mut c = s.chars();
                let t = if acronym {
                    s.clone()
                } else {
                    c.next()
                        .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
                        .unwrap_or_default()
                };
                out.push(t);
            }
            None => out.push(s),
        }
    }
    let txt = out.join(" + ");
    let mut c = txt.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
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

/// What the name of a product comes from.
pub struct Named<'a> {
    pub mz: f64,
    pub formula: &'a str,
    pub rt: Option<f64>,
    pub id: i64,
}

/// Names the ions of one integer m/z: the formulas of `byf` (key -> indexes of `es`) and their isomers.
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

/// The name of every product, in the order of `es`. `TP 362`: the ion m/z rounded to an integer. Another formula with the same integer (without a formula,
/// another m/z at 0.01) adds `_` and the digits after the point of its m/z (2, or more when two collide): `TP 362_31`. The same formula with another RT
/// (isomers) adds ` A`, ` B`... in the order of RT.
pub fn product_names(es: &[Named]) -> Vec<String> {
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

fn digits(mz: f64, n: usize) -> String {
    let s = format!("{mz:.6}");
    s.split('.').nth(1).unwrap_or("").chars().take(n).collect()
}

/// Element order of a label: C, H, N, O, S, then alphabetical.
fn label_rank(e: &str) -> (usize, String) {
    let k = ["C", "H", "N", "O", "S"]
        .iter()
        .position(|x| *x == e)
        .unwrap_or(5);
    (k, e.to_string())
}

/// `+O`, `−2H`, `+O−2H`, `−CH2`: gains first, then losses, with one sign for the elements that share it. A group of one element puts the count in
/// front (`+2O`, `−2H`); a group of several is written as a formula (`−CH2`, `−C2H4`), the way the table of the sites reads the same changes.
pub fn change_label(d: &BTreeMap<String, i64>) -> String {
    let mut items: Vec<(&String, &i64)> = d.iter().collect();
    items.sortc_by_key(|(e, _)| label_rank(e));
    let mut out = String::new();
    for sign in [1i64, -1] {
        let group: Vec<_> = items.iter().filter(|(_, n)| n.signum() == sign).collect();
        if group.is_empty() {
            continue;
        }
        out.push(if sign > 0 { '+' } else { MINUS });
        let alone = group.len() == 1;
        for &&(e, &n) in &group {
            let count = if n.abs() == 1 {
                String::new()
            } else {
                n.abs().to_string()
            };
            if alone {
                out.push_str(&count);
                out.push_str(e);
            } else {
                out.push_str(e);
                out.push_str(&count);
            }
        }
    }
    out
}

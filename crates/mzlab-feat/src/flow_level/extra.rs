//! The evidence of `annot.level@1` beyond the library hits: a standards file of the user (Level 1), the suspects of a `screen/1` (3a from listed fragments found in the MS2),
//! the RT of a query from the MGF, and the Flow parameters that replace the profile thresholds of the same gates. Used by `flow_level` only.

use super::{gate, key, threshold, Assessment, Cand, Evidence};
use crate::lists::csv::{delimiter, split};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

/// The Flow parameters of `annot.level@1` that replace thresholds of the profile (`std_*` and the fragments of a suspect).
#[derive(Clone, Debug)]
pub struct Params {
    pub std_rt_max: f64,
    pub std_score_min: f64,
    pub std_ppm_max: f64,
    pub suspect_fragments_min: f64,
    /// Unit resolution (`resolution=unit`): a library match is a nominal clue and gives no level.
    pub unit: bool,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            std_rt_max: 0.2,
            std_score_min: 0.7,
            std_ppm_max: 5.0,
            suspect_fragments_min: 2.0,
            unit: false,
        }
    }
}

impl Params {
    /// From the resolved parameters of the step, or the object the page sends (the parameters merged with the defaults).
    pub fn from_params(p: &[(String, Value)]) -> Params {
        let d = Params::default();
        let num = |n: &str, v: f64| {
            p.iter()
                .find(|(k, _)| k == n)
                .and_then(|(_, v)| v.f64())
                .filter(|v| v.is_finite())
                .unwrap_or(v)
        };
        Params {
            std_rt_max: num("std_rt_max", d.std_rt_max),
            std_score_min: num("std_score_min", d.std_score_min),
            std_ppm_max: num("std_ppm_max", d.std_ppm_max),
            suspect_fragments_min: num("suspect_fragments_min", d.suspect_fragments_min),
            unit: p
                .iter()
                .any(|(k, v)| k == "resolution" && v.str() == Some("unit")),
        }
    }

    /// The thresholds of the profile (`thresholds` keys) that these parameters replace.
    pub fn overrides(&self) -> [(&'static str, f64); 4] {
        [
            ("std_rt_max", self.std_rt_max),
            ("std_entropy_min", self.std_score_min),
            ("std_ppm_max", self.std_ppm_max),
            ("sospetto_frammenti_min", self.suspect_fragments_min),
        ]
    }
}

/// The best hit of a query on a standard of the user.
#[derive(Clone, Debug, Default)]
pub struct Std {
    pub name: String,
    /// The InChIKey of the standard as its file gives it, never the one of the library hit.
    pub ik: String,
    /// The library hit behind the score, which can be another stereoisomer.
    pub hit_name: String,
    pub hit_ik: String,
    /// Other listed standards with the same connectivity and another key, the nearest RT first; `by_standard` keeps the ones inside the RT gate.
    pub isomers: Vec<Isomer>,
    /// |query RT - standard RT| in minutes; None when the query RT is unknown (the rule did not run).
    pub drt: Option<f64>,
    pub query_rt: Option<f64>,
    pub ent: Option<f64>,
    pub cos: Option<f64>,
    pub dprec: Option<f64>,
    /// The listed RT, precursor m/z and adduct of the standard, echoed in the row.
    pub rt: f64,
    pub mz: Option<f64>,
    pub adduct: String,
}

/// A listed standard that the MS2 cannot tell from the one named.
#[derive(Clone, Debug)]
pub struct Isomer {
    pub name: String,
    pub ik: String,
    pub rt: f64,
}

/// A suspect of `screen/1` with the listed fragments found in the MS2 of the feature.
#[derive(Clone, Debug, Default)]
pub struct Suspect {
    pub name: String,
    pub ik: String,
    pub matched: usize,
    pub fragments: Vec<f64>,
}

/// A row of the standards file.
pub struct Standard {
    pub name: String,
    /// First block of the InChIKey, upper case.
    pub key: String,
    /// The InChIKey as listed, upper case; only the first block when the file has no more.
    pub ik: String,
    pub rt: f64,
    pub mz: Option<f64>,
    pub adduct: String,
}

/// The standards CSV: a header with `name`, `inchikey`, `rt` (min) and optionally `mz` (precursor) and `adduct`; `,`, `;` or tab separated (a decimal comma is read with the last two); rows without a key or an RT are skipped.
pub fn read_standards(bytes: &[u8]) -> Result<Vec<Standard>> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim().is_empty());
    let head = lines.next().unwrap_or("");
    let sep = delimiter(head);
    let cols: Vec<String> = split(head, sep)
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let num = |t: &str| match sep {
        ',' => t.parse::<f64>().ok(),
        _ => t.replace(',', ".").parse().ok(),
    };
    let at = |names: &[&str]| cols.iter().position(|c| names.contains(&c.as_str()));
    let need = |names: &[&str], what: &str| {
        at(names).ok_or_else(|| Error::new("err.flow.level.standards").with("column", what))
    };
    let (n, k, r) = (
        need(&["name"], "name")?,
        need(&["inchikey", "inchi_key"], "inchikey")?,
        need(&["rt", "rt_min", "rt (min)"], "rt")?,
    );
    let (m, a) = (
        at(&["mz", "m/z", "precursor_mz", "precursor"]),
        at(&["adduct"]),
    );
    let mut out = Vec::new();
    for line in lines {
        let f = split(line, sep);
        let cell = |i: usize| f.get(i).map_or("", String::as_str);
        let ik = cell(k).trim().to_uppercase();
        let key: String = ik.chars().take(14).collect();
        let Some(rt) = num(cell(r)).filter(|v| v.is_finite()) else {
            continue;
        };
        if key.len() != 14 {
            continue;
        }
        out.push(Standard {
            name: cell(n).to_string(),
            key,
            ik,
            rt,
            mz: m.and_then(|i| num(cell(i))),
            adduct: a.map(|i| cell(i).to_string()).unwrap_or_default(),
        });
    }
    Ok(out)
}

/// Every query id an MGF names (the same keys as `read_rts`), also of a spectrum that states no RT.
pub fn read_ids(mgf: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(mgf)
        .lines()
        .filter_map(|l| l.trim().split_once('='))
        .filter(|(k, _)| is_id(k))
        .map(|(_, v)| v.trim().to_string())
        .collect()
}

fn is_id(key: &str) -> bool {
    let key = key.trim().to_ascii_uppercase();
    ["SPECTRUMID", "ACCESSION", "FEATURE_ID", "TITLE"].contains(&key.as_str())
}

/// The RT (minutes) of each query id from an MGF: the mean of the scans named by `SPECTRUMID`, `ACCESSION`, `FEATURE_ID` or `TITLE`.
pub fn read_rts(mgf: &[u8]) -> Vec<(String, f64)> {
    let text = String::from_utf8_lossy(mgf);
    let mut acc: Vec<(String, f64, f64)> = Vec::new();
    let (mut ids, mut rt): (Vec<String>, Option<f64>) = (Vec::new(), None);
    for line in text.lines().map(str::trim) {
        if line == "BEGIN IONS" {
            (ids, rt) = (Vec::new(), None);
        } else if line == "END IONS" {
            if let Some(r) = rt {
                for id in ids.drain(..) {
                    match acc.iter_mut().find(|(i, _, _)| *i == id) {
                        Some(a) => (a.1, a.2) = (a.1 + r, a.2 + 1.0),
                        None => acc.push((id, r, 1.0)),
                    }
                }
            }
        } else if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim().to_ascii_uppercase().as_str() {
                k if is_id(k) => ids.push(v.to_string()),
                "RTINSECONDS" => {
                    rt = v
                        .split_whitespace()
                        .next()
                        .and_then(|x| x.parse::<f64>().ok())
                        .map(|s| s / 60.0)
                }
                _ => {}
            }
        }
    }
    acc.into_iter().map(|(i, s, n)| (i, s / n)).collect()
}

/// The standard evidence of a query: its best hit (entropy, else cosine) whose structure is a standard of the user. A compound listed at more than one RT is
/// compared with the row nearest to the RT of the query; ties go to the key of the hit, then to the lowest RT, m/z, adduct, name and key, so the order of the rows
/// never changes the answer. The join is on the connectivity: the MS2 does not tell stereoisomers apart, so the name and the key are both those of the standard.
pub fn std_of(cands: &[Cand], standards: &[Standard], rt: Option<f64>) -> Option<Std> {
    let score = |c: &Cand| c.ent.or(c.cos).unwrap_or(f64::NEG_INFINITY);
    let far = |s: &Standard| rt.map_or(0.0, |r| (r - s.rt).abs());
    let row = |c: &Cand, a: &Standard, b: &Standard| {
        let other = |s: &Standard| !s.ik.eq_ignore_ascii_case(c.ik.trim());
        far(a)
            .total_cmp(&far(b))
            .then(other(a).cmp(&other(b)))
            .then(a.rt.total_cmp(&b.rt))
            .then(
                a.mz.unwrap_or(f64::INFINITY)
                    .total_cmp(&b.mz.unwrap_or(f64::INFINITY)),
            )
            .then_with(|| (&a.adduct, &a.name, &a.ik).cmp(&(&b.adduct, &b.name, &b.ik)))
    };
    cands
        .iter()
        .filter_map(|c| {
            let k = key(c);
            let rows = standards.iter().filter(|s| s.key == k);
            rows.min_by(|a, b| row(c, a, b)).map(|s| (c, s))
        })
        .max_by(|a, b| score(a.0).total_cmp(&score(b.0)))
        .map(|(c, s)| Std {
            name: s.name.clone(),
            ik: s.ik.clone(),
            hit_name: c.name.clone(),
            hit_ik: c.ik.trim().to_string(),
            isomers: isomers_of(s, standards, &far),
            drt: rt.map(|r| (r - s.rt).abs()),
            query_rt: rt,
            ent: c.ent,
            cos: c.cos,
            dprec: c.dprec,
            rt: s.rt,
            mz: s.mz,
            adduct: s.adduct.clone(),
        })
}

/// The other stereoisomers of `s` in the list, one row per key. A row of another precursor m/z with the same adduct is a labelled standard, not an isomer.
fn isomers_of(s: &Standard, all: &[Standard], far: &dyn Fn(&Standard) -> f64) -> Vec<Isomer> {
    // the last letter of a full key is the protonation, not the structure
    let structure = |s: &Standard| s.ik.get(..25).map(str::to_string);
    let Some(own) = structure(s) else {
        return Vec::new();
    };
    let labelled = |o: &Standard| {
        o.adduct == s.adduct && matches!((o.mz, s.mz), (Some(a), Some(b)) if (a - b).abs() > 0.5)
    };
    let mut rows: Vec<&Standard> = all
        .iter()
        .filter(|o| o.key == s.key && structure(o).is_some_and(|k| k != own) && !labelled(o))
        .collect();
    crate::sortc::by(&mut rows, |a, b| {
        far(a)
            .total_cmp(&far(b))
            .then_with(|| (&a.ik, &a.name).cmp(&(&b.ik, &b.name)))
    });
    let mut out: Vec<Isomer> = Vec::new();
    for o in rows {
        if !out.iter().any(|i| i.ik == o.ik) {
            out.push(Isomer {
                name: o.name.clone(),
                ik: o.ik.clone(),
                rt: o.rt,
            });
        }
    }
    out
}

/// The suspects of the `screen/1` documents by feature id: the candidate with the most matched fragments of each feature (the first in the file on a tie).
pub fn suspects_of(docs: &[Value]) -> Vec<(String, Suspect)> {
    let mut out: Vec<(String, Suspect)> = Vec::new();
    for doc in docs {
        for h in doc.get("hits").map(Value::arr).unwrap_or(&[]) {
            let Some(id) = h
                .get("feature")
                .and_then(Value::f64)
                .map(|f| format!("{}", f as i64))
            else {
                continue;
            };
            for c in h.get("candidates").map(Value::arr).unwrap_or(&[]) {
                let n = c
                    .get("fragments_matched")
                    .and_then(Value::f64)
                    .unwrap_or(0.0) as usize;
                let s = |k: &str| c.get(k).and_then(Value::str).unwrap_or("").to_string();
                let cand = Suspect {
                    name: s("name"),
                    ik: s("inchikey"),
                    matched: n,
                    fragments: c
                        .get("fragment_mz")
                        .map(Value::arr)
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(Value::f64)
                        .collect(),
                };
                match out.iter_mut().find(|(i, _)| *i == id) {
                    Some((_, o)) if o.matched >= n => {}
                    Some((_, o)) => *o = cand,
                    None => out.push((id.clone(), cand)),
                }
            }
        }
    }
    out
}

/// Level 1: the gates of the profile `standard` on the matched standard; true when all pass. A standard without an RT did not run: its gates show the missing value.
pub(super) fn by_standard(p: &Value, s: &Std, res: &mut Assessment) -> bool {
    let gates = p.get("standard").map(Value::arr).unwrap_or(&[]);
    let mut named = s.clone();
    let window = threshold(p, "std_rt_max");
    let query = s.query_rt;
    named
        .isomers
        .retain(|i| query.is_some_and(|q| (q - i.rt).abs() <= window));
    res.std = Some(named);
    let vals = |f: &str| match f {
        "drt" => s.drt,
        "ent" => s.ent.or(s.cos),
        "ppm" => s.dprec,
        _ => None,
    };
    res.std_gates = gates.iter().map(|g| gate(p, g, &vals)).collect();
    if s.ent.is_none() {
        // the gate names the score it read
        for g in res.std_gates.iter_mut().filter(|g| g.id == "stdscore") {
            g.id = "stdscore_cos".into();
        }
    }
    let pass = !res.std_gates.is_empty() && res.std_gates.iter().all(|g| g.ok);
    if pass {
        res.level = "1".into();
        res.why = "standard";
    }
    pass
}

/// 3a from a suspect with enough listed fragments found in the MS2; never above 3 and only reached when no library hit gave 2a or 3a.
pub(super) fn by_suspect(p: &Value, e: &Evidence, res: &mut Assessment) -> bool {
    let Some(s) = &e.suspect else {
        return false;
    };
    let min = threshold(p, "sospetto_frammenti_min");
    let min = if min.is_nan() { 2.0 } else { min };
    let yes = s.matched > 0 && s.matched as f64 >= min;
    if yes {
        res.level = "3a".into();
        res.why = "suspect_fragments";
        res.suspect = Some(s.clone());
    }
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standards_file_reads_a_bom_and_semicolons_and_refuses_a_missing_column() {
        let list = read_standards("\u{feff}Name;InChIKey;RT;Adduct\r\nA;RYYVLZVUVIJVGH-UHFFFAOYSA-N;1,5;x\r\nB;short;2\r\n".as_bytes()).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].key.as_str(), list[0].rt, list[0].adduct.as_str()),
            ("RYYVLZVUVIJVGH", 1.5, "x")
        );
        // a name with the separator in quotes does not move the columns after it
        let list = read_standards(b"name,inchikey,rt\n\"2,4-X\",RYYVLZVUVIJVGH-UHFFFAOYSA-N,1.5\n")
            .unwrap();
        assert_eq!((list[0].name.as_str(), list[0].rt), ("2,4-X", 1.5));
        assert!(read_standards(b"name,inchikey\nA,RYYVLZVUVIJVGH-UHFFFAOYSA-N\n").is_err());
    }
}

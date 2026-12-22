//! The spectrum evidence of `table.background` (#6141): the best library hit of the MS2 of a row (`candidates/1` of `table.match`, query = row id) is looked up in the
//! set of known contaminants (`contaminants/1`, the InChIKey14 skeletons of the site's `chiavi.json`). Nothing is removed or hidden; a hit under the cut leaves the
//! level of the mass and shows its numbers, never a verdict.

use super::identity::lower;
use super::{Hit, Params};
use crate::aligned::Aligned;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, round, Out, Value};
use mzlab_core::sortc::SortC;
use std::collections::HashMap;

/// The two files of the spectrum evidence: the `candidates/1` text and the `contaminants/1` text, as they are.
#[derive(Clone, Copy)]
pub struct Ms2<'a> {
    pub hits: &'a [u8],
    pub keys: &'a [u8],
}

impl<'a> Ms2<'a> {
    /// The evidence of a run: both files, or neither (empty = not wired); one without the other is `err.flow.port.missing`, never a silent plain run.
    pub fn of(hits: &'a [u8], keys: &'a [u8]) -> Result<Option<Ms2<'a>>> {
        match (hits.is_empty(), keys.is_empty()) {
            (true, true) => Ok(None),
            (false, false) => Ok(Some(Ms2 { hits, keys })),
            (false, true) => Err(Error::new("err.flow.port.missing").with("port", "keys")),
            (true, false) => Err(Error::new("err.flow.port.missing").with("port", "hits")),
        }
    }
}

/// What the libraries found for the MS2 of a row.
pub struct Evidence {
    /// `matches` | `differs` | `unrated` (the hit is in the set but was not scored by entropy) | `identity` (the hit is not in the set) | `none` (no hit).
    pub state: &'static str,
    pub name: String,
    pub entropy: Option<f64>,
    pub peaks: Option<usize>,
}

impl Evidence {
    pub fn write(&self, o: &mut Out) {
        o.raw(",\"bg_ms2\":").str(self.state);
        o.raw(",\"bg_hit\":").str(&self.name);
        o.raw(",\"bg_entropy\":");
        match self.entropy {
            Some(x) => o.num(round(x, 4)),
            None => o.raw("null"),
        };
        o.raw(",\"bg_peaks\":");
        match self.peaks {
            Some(n) => o.int(n as i64),
            None => o.raw("null"),
        };
    }
}

struct Best {
    name: String,
    key14: String,
    score: f64,
    shared: usize,
}

fn bad(detail: &str) -> Error {
    Error::new("error.badStatInput").with("detail", detail)
}

/// The InChIKey skeletons of a `contaminants/1` file, sorted.
fn keys_of(text: &[u8]) -> Result<Vec<String>> {
    let doc = parse(text).map_err(|_| bad("contaminants"))?;
    if doc.get("format").and_then(Value::str) != Some("contaminants/1") {
        return Err(bad("contaminants"));
    }
    let mut keys: Vec<String> = doc
        .get("entries")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter_map(|e| e.arr().first().and_then(Value::str))
        .filter(|k| k.len() == 14)
        .map(str::to_ascii_uppercase)
        .collect();
    keys.sortc();
    Ok(keys)
}

/// The best hit of each query (highest score, the first of the file on a tie), and whether the file scored them by entropy.
fn best_of(text: &[u8]) -> Result<(HashMap<i64, Best>, bool)> {
    let doc = parse(text).map_err(|_| bad("candidates"))?;
    let alg = doc.get("algorithm").and_then(Value::str).unwrap_or("");
    let mut best: HashMap<i64, Best> = HashMap::new();
    for h in doc.get("hits").ok_or_else(|| bad("candidates"))?.arr() {
        let Some(q) = h
            .get("query")
            .and_then(Value::str)
            .and_then(|q| q.parse::<i64>().ok())
        else {
            continue;
        };
        let score = h.get("score").and_then(Value::f64).unwrap_or(0.0);
        if best.get(&q).is_some_and(|b| b.score >= score) {
            continue;
        }
        let ik = h.get("inchikey").and_then(Value::str).unwrap_or("");
        best.insert(
            q,
            Best {
                name: h.get("name").and_then(Value::str).unwrap_or("").to_string(),
                key14: ik.chars().take(14).collect::<String>().to_ascii_uppercase(),
                score,
                shared: h.get("shared").and_then(Value::f64).unwrap_or(0.0) as usize,
            },
        );
    }
    Ok((best, alg == "spectral_entropy"))
}

/// Adds the spectrum evidence to every row matched by mass: `mass+spectrum` when the best hit is a known contaminant whose spectrum matches.
pub fn apply(t: &Aligned, p: &Params, m: &Ms2, hits: &mut [Hit]) -> Result<()> {
    let keys = keys_of(m.keys)?;
    let (best, entropy) = best_of(m.hits)?;
    for h in hits {
        let Some(b) = best.get(&i64::from(t.id(h.row))) else {
            h.reason
                .push_str("; no library hit for the MS2 of this row");
            h.ms2 = Some(Evidence {
                state: "none",
                name: String::new(),
                entropy: None,
                peaks: None,
            });
            continue;
        };
        let numbers = format!("entropy {:.2}, {} peaks", b.score, b.shared);
        let (state, e, n) = if keys.binary_search(&b.key14).is_err() {
            h.reason.push_str(&format!(
                "; library identity {} ({numbers}) is not in the contaminant set, shown first; the mass also matches {:.1} ppm: {} {}",
                b.name, h.ppm, h.ion.name, h.ion.adduct
            ));
            if entropy && b.score >= p.ms2_entropy && b.shared >= p.ms2_peaks {
                lower(h);
            }
            ("identity", Some(b.score), Some(b.shared))
        } else if !entropy {
            h.reason.push_str(&format!(
                "; library hit {} is in the contaminant set, but the hits were not scored by entropy: no spectrum level",
                b.name
            ));
            ("unrated", None, Some(b.shared))
        } else if b.score >= p.ms2_entropy && b.shared >= p.ms2_peaks {
            h.level = "mass+spectrum";
            h.reason
                .push_str(&format!("; spectrum matches {}: {numbers}", b.name));
            ("matches", Some(b.score), Some(b.shared))
        } else {
            h.reason.push_str(&format!("; spectrum differs: {numbers}"));
            ("differs", Some(b.score), Some(b.shared))
        };
        h.ms2 = Some(Evidence {
            state,
            name: b.name.clone(),
            entropy: e,
            peaks: n,
        });
    }
    Ok(())
}

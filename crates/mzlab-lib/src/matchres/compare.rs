//! Close candidates side by side (LIB-ISOMER-COMPARE): of 2 or 3 compounds the request names, which peaks tell them apart. Isomers with near-equal scores
//! cannot be judged one at a time. Per candidate (its best spectrum) the answer lists the query peaks only it matches and its strong library peaks the
//! query does not have. Only information: no score, order or filter changes.
//!
//! Request key `compare`: the `inchikey14` of 2 or 3 compounds of the answer, as an array or one text separated by `,` or `+`. Answer: `"compare":{"candidates":[{"inchikey14",
//! "only":[query m/z], "absent_mz":[...], "absent_it":[...]}]}`, written before `"query"`. A key that is not in the answer is refused.

use serde_json::Value;

use super::MatchResult;
use crate::frag_tol::FragTol;

/// A library peak counts as strong, and its absence in the query as evidence, from this relative intensity.
pub const STRONG: f64 = 0.1;

/// What one candidate has that the others lack.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    pub inchikey14: String,
    /// Query peaks (m/z) matched by this candidate and by none of the others.
    pub only: Vec<f64>,
    /// Strong peaks of this candidate's spectrum the query does not have (m/z, relative intensity).
    pub absent_mz: Vec<f64>,
    pub absent_it: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compare {
    pub sides: Vec<Side>,
}

/// The compounds asked for: `None` when the request has no `compare`; `Some(Err(()))` when it is not 2 or 3 distinct keys.
pub fn parse(v: &Value) -> Option<Result<Vec<String>, ()>> {
    let c = v.get("compare").filter(|c| !c.is_null())?;
    let keys: Vec<String> = match c {
        Value::String(s) => s.split([',', '+']).map(|k| k.trim().to_string()).collect(),
        Value::Array(a) => a
            .iter()
            .map(|k| k.as_str().unwrap_or("").trim().to_string())
            .collect(),
        _ => return Some(Err(())),
    };
    let distinct = keys
        .iter()
        .enumerate()
        .all(|(i, k)| !k.is_empty() && !keys[..i].contains(k));
    Some(if (2..=3).contains(&keys.len()) && distinct {
        Ok(keys)
    } else {
        Err(())
    })
}

/// Strong reference peaks neither paired nor present within tolerance. A peak
/// explained by a different alternative is not itself evidence against this one.
pub(super) fn absent(s: &super::SpectrumMatch, query: &[f64], frag: FragTol) -> Vec<usize> {
    let mut absent = Vec::new();
    for (i, (&m, &intensity)) in s.library_mz.iter().zip(&s.library_it).enumerate() {
        if intensity < STRONG {
            continue;
        }
        // The cleaned query is sorted. Test both neighbors with the same inclusive
        // subtraction as the comparison report, including at a ppm boundary.
        let at = query.partition_point(|&q| q < m);
        let seen = query[at.saturating_sub(1)..(at + 1).min(query.len())]
            .iter()
            .any(|q| (q - m).abs() <= frag.at(m));
        if !seen && !s.pairs.iter().any(|p| p.library_mz == m) {
            absent.push(i);
        }
    }
    absent
}

/// Fills `res.compare` from the best spectrum of each named compound; `false` when one of them is not in the answer.
pub fn tag(res: &mut MatchResult, keys: &[String], frag: FragTol) -> bool {
    let mut best = Vec::new();
    for k in keys {
        match res
            .compounds
            .iter()
            .find(|c| &c.inchikey14 == k)
            .and_then(|c| c.spectra.first())
        {
            Some(s) => best.push((k, s)),
            None => return false,
        }
    }
    let matched = |s: &super::SpectrumMatch| -> Vec<f64> {
        s.pairs
            .iter()
            .filter(|p| p.kind != super::PairKind::Loss)
            .map(|p| p.query_mz)
            .collect()
    };
    let sets: Vec<Vec<f64>> = best.iter().map(|(_, s)| matched(s)).collect();
    let mut sides = Vec::new();
    for (n, (k, s)) in best.iter().enumerate() {
        let only = sets[n]
            .iter()
            .copied()
            .filter(|m| {
                !sets
                    .iter()
                    .enumerate()
                    .any(|(o, x)| o != n && x.contains(m))
            })
            .collect();
        let (absent_mz, absent_it) = absent(s, &res.query_mz, frag)
            .into_iter()
            .map(|i| (s.library_mz[i], s.library_it[i]))
            .unzip();
        sides.push(Side {
            inchikey14: (*k).clone(),
            only,
            absent_mz,
            absent_it,
        });
    }
    res.compare = Some(Compare { sides });
    true
}

fn list(v: &[f64]) -> String {
    let t: Vec<String> = v.iter().map(|m| format!("{m}")).collect();
    format!("[{}]", t.join(","))
}

/// `,"compare":{...}` written before `"query"`; empty when the request did not ask.
pub fn json(c: &Option<Compare>) -> String {
    let Some(c) = c else { return String::new() };
    let sides: Vec<String> = c
        .sides
        .iter()
        .map(|s| {
            format!(
                "{{\"inchikey14\":{},\"only\":{},\"absent_mz\":{},\"absent_it\":{}}}",
                serde_json::to_string(&s.inchikey14).unwrap_or_else(|_| "\"\"".into()),
                list(&s.only),
                list(&s.absent_mz),
                list(&s.absent_it)
            )
        })
        .collect();
    format!(",\"compare\":{{\"candidates\":[{}]}}", sides.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn two_or_three_distinct_keys_only() {
        assert_eq!(parse(&json!({})), None);
        assert_eq!(
            parse(&json!({"compare": "A,B"})),
            Some(Ok(vec!["A".into(), "B".into()]))
        );
        assert!(parse(&json!({"compare": ["A"]})).unwrap().is_err());
        assert!(parse(&json!({"compare": ["A", "A"]})).unwrap().is_err());
        assert!(parse(&json!({"compare": ["A", "B", "C", "D"]}))
            .unwrap()
            .is_err());
    }
}

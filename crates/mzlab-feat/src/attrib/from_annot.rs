//! The identities of the rows read from the steps that name them: `annot.level@1` (`annot/1`: level, name) and the library hits (`candidates/1`: the other
//! names a query has). The query of both is the row id written as text. An in silico hit is a hypothesis and is never an alternative.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

use super::{Ident, Rival};

/// Most alternatives kept per row: the Overview shows a short list, the hits stay in their own file.
pub(crate) const MAX_ALTERNATIVES: usize = 5;

fn id_of(q: &str) -> Option<u32> {
    q.parse::<u32>().ok().filter(|&n| n >= 1)
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

/// The `rivals` of an `annot/1` row: the best hit of each other compound and the gates it fails.
fn rivals_of(row: &Value) -> Vec<Rival> {
    row.get("rivals")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|v| Rival {
            name: text(v, "name"),
            score: v.get("score").and_then(Value::f64),
            failed: v
                .get("failed")
                .map_or(&[][..], Value::arr)
                .iter()
                .filter_map(|g| g.str().map(String::from))
                .collect(),
            why: text(v, "why"),
        })
        .filter(|v| !v.name.is_empty())
        .take(MAX_ALTERNATIVES)
        .collect()
}

/// The identities of an `annot/1` text, and the alternatives of a `candidates/1` text (`""` for none). A query that is not a row id is skipped.
pub(crate) fn identities_from(annot: &str, hits: &str) -> Result<Vec<(u32, Ident)>> {
    let bad = || Error::new("err.attrib.read");
    let mut out: Vec<(u32, Ident)> = Vec::new();
    if !annot.is_empty() {
        let doc = parse(annot.as_bytes()).map_err(|_| bad())?;
        for r in doc.get("rows").map_or(&[][..], Value::arr) {
            if let Some(id) = id_of(&text(r, "id")) {
                let rivals = rivals_of(r);
                let original = text(r, "name");
                let label = text(r, "common_label");
                let name = if label.is_empty() {
                    original.clone()
                } else {
                    label
                };
                let mut alternatives: Vec<_> = rivals.iter().map(|v| v.name.clone()).collect();
                if original != name && !original.is_empty() {
                    alternatives.retain(|v| v != &original && v != &name);
                    alternatives.insert(0, original);
                }

                out.push((
                    id,
                    Ident {
                        level: text(r, "level"),
                        name,
                        alternatives,
                        rivals,
                        ..Ident::default()
                    },
                ));
            }
        }
    }
    if !hits.is_empty() {
        let doc = parse(hits.as_bytes()).map_err(|_| bad())?;
        for h in doc.get("hits").map_or(&[][..], Value::arr) {
            let (Some(id), name) = (id_of(&text(h, "query")), text(h, "name")) else {
                continue;
            };
            // a prediction of this table's own (`insilico`) is no alternative; one that another program returned (`program`) is, and keeps its source
            let own = text(h, "source") == "insilico" && text(h, "program").is_empty();
            if name.is_empty() || own {
                continue;
            }
            let n = match out.iter().position(|(i, _)| *i == id) {
                Some(n) => n,
                None => {
                    out.push((id, Ident::default()));
                    out.len() - 1
                }
            };
            let x = &mut out[n].1;
            if x.name != name
                && !x.alternatives.contains(&name)
                && x.alternatives.len() < MAX_ALTERNATIVES
            {
                x.alternatives.push(name);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_the_name_and_the_other_hits_of_a_row() {
        let annot = r#"{"format":"annot/1","rows":[{"id":"2","level":"L2a","name":"Alpha","rivals":[{"name":"Beta","score":0.5,"failed":["mass"],"why":"gates"}]},{"id":"x","level":"L5"}]}"#;
        let hits = r#"{"hits":[{"query":"2","name":"Alpha"},{"query":"2","name":"Beta"},{"query":"2","name":"Beta"},{"query":"2","name":"Gamma","source":"insilico"},{"query":"3","name":"Delta"}]}"#;
        let v = identities_from(annot, hits).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].0, v[0].1.level.as_str()), (2, "L2a"));
        assert_eq!(v[0].1.alternatives, vec!["Beta".to_string()]);
        assert_eq!(v[0].1.rivals[0].why, "gates");
        assert_eq!(v[0].1.rivals[0].failed, vec!["mass".to_string()]);
        assert_eq!((v[1].0, v[1].1.name.as_str()), (3, ""));
        assert_eq!(v[1].1.alternatives, vec!["Delta".to_string()]);
    }

    #[test]
    fn summary_retains_the_original_hit_without_a_separate_hits_file() {
        let annot = r#"{"rows":[{"id":"1","name":"PC 16:0/18:1","common_label":"PC 16:0_18:1","rivals":[{"name":"PC 18:1/16:0"}]}]}"#;
        let v = identities_from(annot, "").unwrap();
        assert_eq!(v[0].1.name, "PC 16:0_18:1");
        assert_eq!(v[0].1.alternatives, ["PC 16:0/18:1", "PC 18:1/16:0"]);
    }

    #[test]
    fn a_text_that_is_not_json_is_a_read_error() {
        assert!(identities_from("{", "").is_err());
        assert!(identities_from("", "[").is_err());
    }
}

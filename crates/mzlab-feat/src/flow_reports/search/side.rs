//! One side of a library revision: the compounds each query finds, with keys that outlive a rebuilt library, and the level they give.

use std::collections::BTreeMap;

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::Result;
use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Value};
use mzlab_lib::compound::{key_block, name_key, same, Id};

use super::{list, object, text, word};
use crate::flow_level::{assess, Evidence};

/// The compounds of each query, best first.
pub(super) type Found = BTreeMap<String, Vec<Compound>>;

/// The best hit of one compound on one query.
#[derive(Clone)]
pub(super) struct Compound {
    id: Id,
    key: String,
    name: String,
    score: f64,
    spectrum: String,
    evidence: String,
}

/// A key that stays the same when a library is built again: the structure, else the name, else the record.
pub(super) fn key_of(id: &Id, record: &str) -> String {
    match (id.0.as_str(), id.1.as_str()) {
        ("", "") => format!("record:{record}"),
        ("", name) => format!("name:{name}"),
        (block, _) => block.to_string(),
    }
}

/// What a hit says of its own spectrum: not its place, and not what depends on the other hits.
pub(super) fn evidence_of(hit: &Value) -> String {
    const OTHER: [&str; 9] = [
        "query",
        "score",
        "rival",
        "library_file",
        "also_in",
        "decoy_q",
        "decoy_targets_ge",
        "decoy_ge",
        "best_decoy",
    ];
    let own = hit.entries().iter();
    let own = own.filter(|(k, _)| !OTHER.contains(&k.as_str())).cloned();
    sha256_hex(value_text(&Value::Obj(own.collect())).as_bytes())
}

/// The compounds of each query of a `candidates/1`, best first; a compound named before keeps the key it had in `known`.
pub(super) fn compounds(hits: &str, known: &Found) -> Result<Found> {
    let doc = parse(hits.as_bytes())?;
    let mut out = Found::new();
    for h in list(&doc, "hits") {
        let query = word(h, "query");
        let mine = out.entry(query.to_string()).or_default();
        let id: Id = (key_block(word(h, "inchikey")), name_key(word(h, "name")));
        if mine.iter().any(|c| same(&c.id, &id)) {
            continue;
        }
        let before = of(known, query);
        let old = before.iter().find(|c| same(&c.id, &id));
        let key = old.map_or_else(|| key_of(&id, word(h, "id")), |c| c.key.clone());
        if mine.iter().any(|c| c.key == key) {
            continue;
        }
        mine.push(Compound {
            key,
            name: word(h, "name").to_string(),
            score: h.get("score").and_then(Value::f64).unwrap_or(0.0),
            spectrum: match word(h, "id") {
                "" => word(h, "name").to_string(),
                record => record.to_string(),
            },
            evidence: evidence_of(h),
            id,
        });
    }
    Ok(out)
}

pub(super) fn of<'a>(all: &'a Found, query: &str) -> &'a [Compound] {
    all.get(query).map_or(&[], |q| q)
}

/// The candidates of a row as the report reads them: equal scores share a rank, so the order of a library file never counts.
pub(super) fn candidates(list: &[Compound]) -> Value {
    let rank = |s: f64| 1 + list.iter().filter(|c| c.score > s).count();
    let one = |c: &Compound| {
        object(vec![
            ("key", text(&c.key)),
            ("name", text(&c.name)),
            ("score", Value::Num(c.score)),
            ("rank", Value::Num(rank(c.score) as f64)),
            (
                "spectrum",
                text(if c.spectrum.is_empty() {
                    &c.key
                } else {
                    &c.spectrum
                }),
            ),
            ("evidence", text(&c.evidence)),
        ])
    };
    Value::Arr(list.iter().map(one).collect())
}

/// One side of the comparison: the hits, and the level each query gets with them.
pub(super) struct Side {
    pub(super) hits: Found,
    levels: BTreeMap<String, String>,
}

impl Side {
    pub(super) fn new(hits: &str, annot: &str, known: &Found) -> Result<Side> {
        let doc = parse(annot.as_bytes())?;
        let level = |r: &Value| (word(r, "id").to_string(), word(r, "level").to_string());
        Ok(Side {
            hits: compounds(hits, known)?,
            levels: list(&doc, "rows").iter().map(level).collect(),
        })
    }

    /// The level of a query; one that nothing was found for has the level of no evidence.
    fn level<'a>(&'a self, query: &str, none: &'a str) -> &'a str {
        self.levels.get(query).map_or(none, |l| l)
    }
}

/// Compounds of `before` that the new list cut off are not lost: they are put back from the long list, with their score.
pub(super) fn put_back(before: &Side, after: &mut Side, long: &Found) {
    for (query, old) in &before.hits {
        let Some(new) = after.hits.get_mut(query) else {
            continue;
        };
        for c in of(long, query) {
            let has = |all: &[Compound]| all.iter().any(|x| x.key == c.key);
            if has(old) && !has(new) {
                new.push(c.clone());
            }
        }
    }
}

/// Is a compound of `before` missing from a list of `after` that has others? Only then can the length of the list be the cause.
pub(super) fn lost(before: &Side, after: &Side) -> bool {
    before.hits.iter().any(|(q, old)| {
        let new = of(&after.hits, q);
        !new.is_empty() && old.iter().any(|o| !new.iter().any(|n| n.key == o.key))
    })
}

/// The rows of one side. The side with a `base` to compare with is the new one: it has no review, and a row whose hits or level are others has another evidence.
pub(super) fn rows(
    attrib: &Value,
    side: &Side,
    sources: &BTreeMap<String, String>,
    base: Option<&Side>,
) -> Result<Value> {
    let none = assess(&Evidence::default(), "mzlab")?.level;
    let decisions = attrib
        .get("decisions")
        .map_or(&[][..], |d| list(d, "decisions"));
    let mut out = Vec::new();
    for r in list(attrib, "rows") {
        let (uid, evidence) = (word(r, "row_uid"), word(r, "evidence"));
        let id = r.get("id").and_then(Value::f64).unwrap_or(0.0) as u64;
        let query = id.to_string();
        let mut row = vec![("row_uid", text(uid))];
        if let Some(s) = sources.get(&query) {
            row.push(("source_spectrum", text(s)));
        }
        let found = candidates(of(&side.hits, &query));
        let level = side.level(&query, &none);
        let same = base.is_none_or(|b| {
            candidates(of(&b.hits, &query)) == found && b.level(&query, &none) == level
        });
        let made = || {
            let all = [evidence, level, &value_text(&found)].join("\n");
            sha256_hex(all.as_bytes())
        };
        let now = if same { evidence.to_string() } else { made() };
        row.push(("evidence", text(&now)));
        row.push(("level", text(level)));
        let review = decisions.iter().find(|d| word(d, "row_uid") == uid);
        row.push((
            "review",
            review
                .filter(|_| base.is_none())
                .cloned()
                .unwrap_or(Value::Null),
        ));
        row.push(("candidates", found));
        out.push(object(row));
    }
    Ok(Value::Arr(out))
}

/// A review made on hits that the old library no longer gives with this program is bound to those hits: its evidence is taken away, so it is set aside.
pub(super) fn unbind(rows: &mut Value, attrib: &Value, now: &Side, archived: &Side) {
    let Value::Arr(rows) = rows else { return };
    for (row, r) in rows.iter_mut().zip(list(attrib, "rows")) {
        let query = (r.get("id").and_then(Value::f64).unwrap_or(0.0) as u64).to_string();
        let same = candidates(of(&now.hits, &query)) == candidates(of(&archived.hits, &query))
            && now.level(&query, "") == archived.level(&query, "");
        let Value::Obj(row) = row else { continue };
        for (k, v) in row.iter_mut() {
            if let ("review", false, Value::Obj(d)) = (k.as_str(), same, v) {
                d.retain(|(k, _)| k != "evidence");
            }
        }
    }
}

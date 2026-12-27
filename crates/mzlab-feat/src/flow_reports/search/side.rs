//! One side of a library revision: the compounds each query finds, with keys that outlive a rebuilt library, and the level they give.

use std::collections::BTreeMap;

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::Result;
use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Value};
use mzlab_lib::compound::name_key;

use super::{list, object, text, word};
use crate::flow_level::{assess, Evidence};

/// The compounds of each query, best first.
pub(super) type Found = BTreeMap<String, Vec<Compound>>;

/// Exact structural identity used to keep distinct references separate across library revisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RefId {
    inchikey: String,
    smiles: String,
    name_key: String,
}

/// The best hit of one reference on one query.
#[derive(Clone)]
pub(super) struct Compound {
    id: RefId,
    key: String,
    name: String,
    inchikey: String,
    smiles: String,
    reference: Option<Value>,
    evidence_scope: Option<Value>,
    score: f64,
    spectrum: String,
    evidence: String,
}

/// Returns uppercase bare 14-letter connectivity key or full 27-char InChIKey (`14-10-1`); empty otherwise.
fn valid_inchikey(raw: &str) -> String {
    let s = raw.trim();
    let b = s.as_bytes();
    let alpha = |range: &[u8]| range.iter().all(u8::is_ascii_alphabetic);
    let ok = (b.len() == 14 && alpha(b))
        || (b.len() == 27
            && alpha(&b[..14])
            && b[14] == b'-'
            && alpha(&b[15..25])
            && b[25] == b'-'
            && alpha(&b[26..]));
    if ok {
        s.to_ascii_uppercase()
    } else {
        String::new()
    }
}

fn non_null(v: &Value, k: &str) -> Option<Value> {
    v.get(k).filter(|x| *x != &Value::Null).cloned()
}

fn ref_id_of(hit: &Value) -> RefId {
    let pick = |k: &str| match word(hit, k).trim() {
        "" => hit.get("reference").map_or("", |r| word(r, k).trim()),
        s => s,
    };
    RefId {
        inchikey: valid_inchikey(pick("inchikey")),
        smiles: pick("smiles").to_string(),
        name_key: name_key(word(hit, "name")),
    }
}

fn same_ref(a: &RefId, b: &RefId) -> bool {
    if !a.inchikey.is_empty() || !b.inchikey.is_empty() {
        let same_ik = !a.inchikey.is_empty() && a.inchikey == b.inchikey;
        if !same_ik {
            return false;
        }
        return if a.inchikey.len() == 27 {
            a.smiles.is_empty() || b.smiles.is_empty() || a.smiles == b.smiles
        } else {
            a.smiles == b.smiles
        };
    }
    if !a.smiles.is_empty() || !b.smiles.is_empty() {
        return !a.smiles.is_empty() && a.smiles == b.smiles;
    }
    !a.name_key.is_empty() && a.name_key == b.name_key
}

/// A key that stays the same when a library is built again without collapsing distinct stereoisomers or unkeyed names.
pub(super) fn key_of(id: &RefId, record: &str) -> String {
    if !id.inchikey.is_empty() {
        id.inchikey.clone()
    } else if !id.smiles.is_empty() {
        format!("smiles:{}", id.smiles)
    } else if !id.name_key.is_empty() {
        format!("name:{}", id.name_key)
    } else {
        format!("record:{record}")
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

/// The references of each query of a `candidates/1`, best first; a reference seen before keeps the key it had in `known`.
pub(super) fn compounds(hits: &str, known: &Found) -> Result<Found> {
    let doc = parse(hits.as_bytes())?;
    let mut out = Found::new();
    for h in list(&doc, "hits") {
        let query = word(h, "query");
        let mine = out.entry(query.to_string()).or_default();
        let id = ref_id_of(h);
        if mine.iter().any(|c| same_ref(&c.id, &id)) {
            continue;
        }
        let before = of(known, query);
        let old = before.iter().find(|c| same_ref(&c.id, &id));
        let reserved = |k: &str| {
            mine.iter().any(|c| c.key == k)
                || before.iter().any(|c| c.key == k && !same_ref(&c.id, &id))
        };
        let mut key = old.map_or_else(|| key_of(&id, word(h, "id")), |c| c.key.clone());
        if reserved(&key) {
            let suffix = if !id.smiles.is_empty() {
                id.smiles.as_str()
            } else {
                word(h, "id")
            };
            key = format!("{key}|{suffix}");
            if reserved(&key) {
                key = format!("{key}|{}", word(h, "id"));
            }
            if reserved(&key) {
                continue;
            }
        }
        mine.push(Compound {
            key,
            name: word(h, "name").to_string(),
            inchikey: word(h, "inchikey").trim().to_string(),
            smiles: word(h, "smiles").trim().to_string(),
            reference: non_null(h, "reference"),
            evidence_scope: non_null(h, "evidence_scope"),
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
        let mut fields = vec![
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
        ];
        if !c.inchikey.is_empty() {
            fields.push(("inchikey", text(&c.inchikey)));
        }
        if !c.smiles.is_empty() {
            fields.push(("smiles", text(&c.smiles)));
        }
        if let Some(r) = &c.reference {
            fields.push(("reference", r.clone()));
        }
        if let Some(s) = &c.evidence_scope {
            fields.push(("evidence_scope", s.clone()));
        }
        object(fields)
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

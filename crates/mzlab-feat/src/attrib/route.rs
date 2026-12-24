//! The route of the three halves of `attrib/1` (site, app, CLI): reads the request, applies one decision and answers the document.

use mzlab_core::actor::Actor;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

use super::decide::{Decision, Decisions};
use super::{document, evidence_of, from_annot, keys, returned, Ident};
use crate::aligned::Aligned;
use crate::samples::Sample;
use crate::view::Order;

fn identities(v: &Value) -> Result<Vec<(u32, Ident)>> {
    let bad = || Error::new("err.attrib.read");
    let mut out = Vec::new();
    for e in v.get("identities").map_or(&[][..], Value::arr) {
        let id = e
            .get("id")
            .and_then(Value::f64)
            .filter(|x| *x >= 1.0 && x.fract() == 0.0)
            .ok_or_else(bad)? as u32;
        let s = |k: &str| e.get(k).and_then(Value::str).unwrap_or("").to_string();
        let alternatives = e
            .get("alternatives")
            .map_or(&[][..], Value::arr)
            .iter()
            .filter_map(|a| a.str().map(String::from))
            .collect();
        out.push((
            id,
            Ident {
                level: s("level"),
                name: s("name"),
                alternatives,
                polarity: s("polarity"),
                rivals: Vec::new(),
            },
        ));
    }
    Ok(out)
}

/// The route of the three halves. `req`: `{"op": "build"|"decide"|"clear"|"return", "decisions": <attrib-decisions/1 text, "" for none>, "identities": [{id, level,
/// name, alternatives, polarity}], "active": file index, "order": "table" (default) or "evidence" (`view::Order`), and for `decide`/`clear`: "id", "actor", and for `decide`: "level", "reason", "date"}`. The answer is
/// `attrib/1`, whose `decisions` is the text to keep in the run file. An `id` the table has not is `error.rowNotFound`. `return`: `{"op":"return","files":[TEXT...]}` reads result tables of SIRIUS and GNPS2 and answers `candidates/1` (`returned.rs`).
pub fn route(t: &Aligned, samples: &[Sample], req: &str) -> Result<String> {
    let bad = || Error::new("err.attrib.read");
    let v = parse(req.as_bytes()).map_err(|_| bad())?;
    if v.get("op").and_then(Value::str) == Some("return") {
        // result tables of SIRIUS and GNPS2 in, a `candidates/1` out (its feature ids are the row ids)
        let files: Vec<&str> = v
            .get("files")
            .map_or(&[][..], Value::arr)
            .iter()
            .filter_map(Value::str)
            .collect();
        let mz_ok = |id: i64, m: f64| {
            let r = id as usize - 1;
            let near = |x: f64| (x - m).abs() <= 0.05;
            near(t.mz[r])
                || (t.member_start.len() > r + 1
                    && t.member_mz[t.members(r)].iter().any(|&x| near(x)))
        };
        return returned::candidates_from(&files, t.len(), &mz_ok);
    }
    let mut who = identities(&v)?;
    let s = |k: &str| v.get(k).and_then(Value::str).unwrap_or("");
    // what the identification steps say; an `identities` entry of the request wins for its row
    for (id, x) in from_annot::identities_from(s("annot"), s("hits"))? {
        if !who.iter().any(|(i, _)| *i == id) {
            who.push((id, x));
        }
    }
    let mut dec = Decisions::parse(v.get("decisions").and_then(Value::str).unwrap_or(""))?;
    let active = v
        .get("active")
        .and_then(Value::f64)
        .filter(|x| *x >= 0.0)
        .map_or(0, |x| x as usize);
    let op = v.get("op").and_then(Value::str).unwrap_or("build");
    if matches!(op, "decide" | "clear") {
        let id = v
            .get("id")
            .and_then(Value::f64)
            .filter(|x| *x >= 0.0 && x.fract() == 0.0 && *x <= f64::from(u32::MAX))
            .ok_or_else(bad)? as u32;
        let r = t
            .row_of_id(id)
            .ok_or_else(|| Error::new("error.rowNotFound").with("id", id))?;
        let uids: Vec<String> = samples.iter().map(keys::file_uid).collect();
        let uid = keys::row_uids(t, &uids).0.swap_remove(r);
        let by = match v.get("actor") {
            None => Actor::User,
            Some(a) => a.str().and_then(Actor::parse).ok_or_else(|| {
                Error::new("err.oplog.actor").with("actor", a.str().unwrap_or("?"))
            })?,
        };
        if op == "clear" {
            dec.clear(&uid, by)?;
        } else {
            let me = who
                .iter()
                .find(|(i, _)| *i == id)
                .map(|(_, x)| x.clone())
                .unwrap_or_default();
            let s = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
            let before = dec.of(&uid).map_or(me.level.clone(), |d| d.level.clone());
            dec.set(Decision {
                row_uid: uid,
                evidence: evidence_of(t, r, &me),
                proposed: me.level,
                level: s("level"),
                before,
                reason: s("reason"),
                date: s("date"),
                actor: by,
                peaks: keys::founding_peaks(t, r, &uids),
            })?;
        }
    } else if op != "build" {
        return Err(bad());
    }
    let order = Order::from_value(v.get("order")).ok_or_else(bad)?;
    Ok(document(t, samples, &who, &mut dec, active, order))
}

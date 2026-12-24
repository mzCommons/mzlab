//! The decisions of the chemist on the rows (`attrib-decisions/1`). They are saved in the run file, never in the browser, each tied to a `row_uid` and to
//! the `evidence` the chemist saw. When the evidence of the row changes the decision is dropped and the notice says so; nothing lands on another row.

use mzlab_core::actor::{self, Actor};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

pub const SCHEMA: &str = "attrib-decisions/1";
/// The levels a decision can set (Schymanski scale and "rejected").
pub const LEVELS: [&str; 6] = ["L1", "L2", "L3", "L4", "L5", "rejected"];

/// One decision: `proposed` is the level the engine proposed, `level` the one decided, `before` the level shown before the decision.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub row_uid: String,
    pub evidence: String,
    pub proposed: String,
    pub level: String,
    pub before: String,
    pub reason: String,
    pub date: String,
    pub actor: Actor,
    /// The founding peaks of the row when it was decided (`keys::founding_peaks`); empty for a decision made before they were kept.
    pub peaks: Vec<String>,
}

/// The decisions of a run, in the order they were made (one per row; a new one replaces the old).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decisions(pub Vec<Decision>);

impl Decisions {
    /// Empty text is no decision; `err.attrib.read` for any other text that is not an `attrib-decisions/1`.
    pub fn parse(text: &str) -> Result<Decisions> {
        if text.trim().is_empty() {
            return Ok(Decisions::default());
        }
        let bad = || Error::new("err.attrib.read");
        let v = parse(text.as_bytes()).map_err(|_| bad())?;
        if v.get("schema").and_then(Value::str) != Some(SCHEMA) {
            return Err(bad());
        }
        let mut out = Vec::new();
        for d in v.get("decisions").map_or(&[][..], Value::arr) {
            let s = |k: &str| {
                d.get(k)
                    .and_then(Value::str)
                    .map(String::from)
                    .ok_or_else(bad)
            };
            out.push(Decision {
                row_uid: s("row_uid")?,
                evidence: s("evidence")?,
                proposed: s("proposed")?,
                level: s("level")?,
                before: s("before")?,
                reason: s("reason")?,
                date: s("date")?,
                actor: actor::of(d)?.ok_or_else(bad)?,
                peaks: d
                    .get("peaks")
                    .map_or(&[][..], Value::arr)
                    .iter()
                    .filter_map(|p| p.str().map(String::from))
                    .collect(),
            });
        }
        Ok(Decisions(out))
    }

    /// Only the user changes a decision of the user (`err.flow.review.user_decision`), as in the review of the Flow and in the Banco.
    fn may(&self, row_uid: &str, by: Actor) -> Result<()> {
        match self.of(row_uid) {
            Some(d) if d.actor == Actor::User && by != Actor::User => {
                Err(Error::new("err.flow.review.user_decision"))
            }
            _ => Ok(()),
        }
    }

    /// Records `d`; a row has one decision, the last. The level must be one of `LEVELS` (`err.attrib.level`).
    pub fn set(&mut self, d: Decision) -> Result<()> {
        if !LEVELS.contains(&d.level.as_str()) {
            return Err(Error::new("err.attrib.level").with("level", d.level));
        }
        self.may(&d.row_uid, d.actor)?;
        self.0.retain(|x| x.row_uid != d.row_uid);
        self.0.push(d);
        Ok(())
    }

    /// Takes away the decision of `row_uid`; true when there was one.
    pub fn clear(&mut self, row_uid: &str, by: Actor) -> Result<bool> {
        self.may(row_uid, by)?;
        let n = self.0.len();
        self.0.retain(|x| x.row_uid != row_uid);
        Ok(n != self.0.len())
    }

    pub fn of(&self, row_uid: &str) -> Option<&Decision> {
        self.0.iter().find(|d| d.row_uid == row_uid)
    }

    /// Keeps the decisions whose row exists with the same evidence (`now`: `(row_uid, evidence)` of the table); returns the row keys dropped, in order.
    pub fn reconcile(&mut self, now: &[(String, String)]) -> Vec<String> {
        let mut dropped = Vec::new();
        self.0.retain(|d| {
            let keep = now.iter().any(|(u, e)| *u == d.row_uid && *e == d.evidence);
            if !keep {
                dropped.push(d.row_uid.clone());
            }
            keep
        });
        dropped
    }

    /// The canonical text.
    pub fn to_json(&self) -> String {
        let mut j = Out::default();
        j.raw("{\"decisions\":[");
        for (n, d) in self.0.iter().enumerate() {
            j.raw(if n > 0 { ",{\"actor\":" } else { "{\"actor\":" })
                .str(d.actor.as_str());
            for (k, v) in [
                ("before", &d.before),
                ("date", &d.date),
                ("evidence", &d.evidence),
                ("level", &d.level),
            ] {
                j.raw(",").str(k).raw(":").str(v);
            }
            if !d.peaks.is_empty() {
                j.raw(",\"peaks\":[");
                for (i, p) in d.peaks.iter().enumerate() {
                    j.raw(if i > 0 { "," } else { "" }).str(p);
                }
                j.raw("]");
            }
            for (k, v) in [
                ("proposed", &d.proposed),
                ("reason", &d.reason),
                ("row_uid", &d.row_uid),
            ] {
                j.raw(",").str(k).raw(":").str(v);
            }
            j.raw("}");
        }
        j.raw("],\"schema\":").str(SCHEMA).raw("}");
        j.0
    }
}

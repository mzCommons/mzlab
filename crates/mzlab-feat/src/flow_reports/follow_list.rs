//! The inclusion list of one reviewed MS2 action of the follow-up report, in the columns of mzFinder (`inclusion_row`). One action is one injection
//! with its own cycle capacity, so a list never joins two actions. Only an action the plan recommends has a list, and nothing is sent to an instrument.
use super::{array, bad, field, key, parse, Error, Result, Value, VERSION};
use crate::inclusion_row::{list_row, INCLUSION_HEADER};

/// The CSV of the action `id`. `report` is a `flow-reports/1` with the follow-up report, or the payload of that report alone.
pub fn inclusion(report: &str, id: &str) -> Result<String> {
    let doc = parse(report.as_bytes())?;
    let plan = if doc.get("schema").and_then(Value::str) == Some(VERSION) {
        array(&doc, "nodes")?
            .iter()
            .find(|n| n.get("id").and_then(Value::str) == Some("follow_up"))
            .and_then(|n| n.get("payload"))
            .ok_or_else(|| Error::new("err.flow.followUp.missing"))?
    } else {
        &doc
    };
    let ranked = array(plan, "ranked").map_err(|_| Error::new("err.flow.followUp.missing"))?;
    let Some(action) = ranked.iter().find(|a| key(a, "id").is_ok_and(|k| k == id)) else {
        return Err(Error::new("err.flow.followUp.action").with("action", id));
    };
    if key(action, "action")? != "ms2" {
        return Err(Error::new("err.flow.followUp.ms2").with("action", id));
    }
    let number = |t: &Value, k: &str| field(t, k)?.f64().ok_or_else(bad);
    // A small list, put in order by an insertion: a sort of its own type would weigh more than this whole module in the `.wasm`.
    let mut rows: Vec<(f64, f64, String)> = Vec::new();
    for t in array(action, "targets")? {
        let uid = key(t, "row_uid")?;
        let (mz, start, end) = (
            number(t, "mz")?,
            number(t, "start_min")?,
            number(t, "end_min")?,
        );
        // Without a charge the list says 1, as every other list of mzLab does.
        let charge = t.get("charge").and_then(Value::f64).unwrap_or(1.0) as u32;
        let asked: Vec<_> = array(action, "new_questions")?
            .iter()
            .filter(|q| key(q, "row_uid").is_ok_and(|r| r == uid))
            .map(|q| key(q, "question"))
            .collect::<Result<_>>()?;
        let mut note = format!("follow-up {id}: {}", key(t, "name").unwrap_or(uid));
        if !asked.is_empty() {
            note = format!("{note} ({})", asked.join(", "));
        }
        let row = (start, mz, list_row(mz, charge, start, end, &note));
        let at = rows.iter().position(|r| *r >= row).unwrap_or(rows.len());
        if rows.get(at) != Some(&row) {
            rows.insert(at, row);
        }
    }
    let mut lines = vec![INCLUSION_HEADER.to_string()];
    lines.extend(rows.into_iter().map(|r| r.2));
    Ok(lines.join("\n"))
}

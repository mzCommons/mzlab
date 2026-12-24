//! The picture of the structure of a `feature-decisions/1` (`card::decide`): the parent drawn by `mol draw` (`chem::draw`) with the atoms of the change in
//! orange and the atoms a loss removes in grey, from the `drawing` of `interp/1`; and the accepted structure (`accepted`) drawn bare, with the formula and
//! monoisotopic mass read from its SMILES. Here and not in the page, so the `.wasm` `msngrafo` that draws the page does
//! not carry the layout engine: the site runs it in `molkit`, the app and the CLI natively, and give the page the same document.

use mzlab_core::elements::{fmt, mass};
use mzlab_core::error::Result;
use mzlab_core::json::{round, write_value, Out, Value};

use crate::card::decide;

fn ints(v: Option<&Value>) -> Vec<f64> {
    v.map_or(&[][..], Value::arr)
        .iter()
        .filter_map(Value::f64)
        .collect()
}

fn list(o: &mut Out, atoms: &[f64], color: &str, first: bool) {
    o.raw(if first {
        "{\"atoms\":["
    } else {
        ",{\"atoms\":["
    });
    for (k, a) in atoms.iter().enumerate() {
        o.raw(if k == 0 { "" } else { "," }).num(*a);
    }
    o.raw("],\"color\":").str(color).raw("}");
}

/// The `mol draw` request of a structure: the parent SMILES, SVG without CIP marks, the change highlighted (none for a bracket around the whole parent).
fn request(s: &Value) -> String {
    let w = s.get("drawing");
    let t = |k| w.and_then(|w| w.get(k)).and_then(Value::str);
    let whole = t("mode") == Some("bracket") && t("uncertainty") != Some("zone");
    let atoms = if whole {
        Vec::new()
    } else {
        ints(w.and_then(|w| w.get("atoms")))
    };
    let lost: Vec<f64> = ints(w.and_then(|w| w.get("lost")))
        .into_iter()
        .filter(|a| !atoms.contains(a))
        .collect();
    let mut o = Out::default();
    o.raw("{\"spec\":")
        .str(s.get("smiles").and_then(Value::str).unwrap_or(""))
        .raw(",\"format\":\"svg\",\"cip\":\"off\",\"highlight\":[");
    if !atoms.is_empty() {
        list(&mut o, &atoms, "orange", true);
    }
    if !lost.is_empty() {
        list(&mut o, &lost, "gray", atoms.is_empty());
    }
    o.raw("]}");
    o.0
}

/// The accepted structure as the page reads it: the SMILES, name, actor and origin the document gives (`by` and `from` default to `user`), then what the
/// engine reads from the SMILES: `formula` and `mono_mass` of the neutral molecule and the picture of `mol draw` in `svg`. A SMILES that cannot be read or
/// drawn stays, with null in their place and the key of the refusal in `error`: the choice is the user's and the page is written all the same.
fn accepted(o: &mut Out, a: &Value) {
    let text = |k| a.get(k).and_then(Value::str).unwrap_or("");
    let or_user = |k| {
        if text(k).trim().is_empty() {
            "user"
        } else {
            text(k)
        }
    };
    let formula = mzlab_mol::Mol::from_smiles(text("smiles"))
        .ok()
        .and_then(|m| super::proposal::formula_of(&m));
    o.raw(",\"accepted\":{\"smiles\":").str(text("smiles"));
    o.raw(",\"name\":").str(text("name"));
    o.raw(",\"by\":").str(or_user("by"));
    o.raw(",\"from\":").str(or_user("from"));
    o.raw(",\"formula\":");
    match &formula {
        Some(f) => o.str(&fmt(f)),
        None => o.raw("null"),
    };
    o.raw(",\"mono_mass\":")
        .opt(formula.as_ref().map(|f| round(mass(f), 6)));
    match super::draw::draw_json(&request(a)) {
        Ok(svg) => o.raw(",\"svg\":").str(&svg),
        Err(e) => o.raw(",\"svg\":null,\"error\":").str(e.key),
    };
    o.raw("}");
}

/// The document as the page reads it (`card::page`, `decisions`): checked, written again with its defaults (`by` user, structure `by` `structure.render`)
/// and the picture of its structure in `structure.svg` (any `svg` given is drawn again). Empty text: empty. A structure `mol draw` refuses is
/// `err.card.decisions` (`structure`, with the key of the refusal). `accepted` is written only when the document has one (`accepted` above), so a
/// document without it keeps its bytes.
pub fn drawn(t: &str) -> Result<String> {
    let Some(d) = decide::read(t)? else {
        return Ok(String::new());
    };
    let text = |v: &Value, k| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    let mut o = Out::default();
    o.raw("{\"schema\":")
        .str(decide::SCHEMA)
        .raw(",\"id\":")
        .num(d.get("id").and_then(Value::f64).unwrap_or(0.0));
    o.raw(",\"level\":").str(&text(&d, "level"));
    o.raw(",\"note\":").str(&text(&d, "note"));
    let by = text(&d, "by");
    o.raw(",\"by\":")
        .str(if by.trim().is_empty() { "user" } else { &by })
        .raw(",\"structure\":");
    match d.get("structure").filter(|s| !s.is_null()) {
        None => {
            o.raw("null");
        }
        Some(s) => {
            let svg =
                super::draw::draw_json(&request(s)).map_err(|e| decide::bad("structure", e.key))?;
            let sby = text(s, "by");
            o.raw("{\"smiles\":")
                .str(&text(s, "smiles"))
                .raw(",\"drawing\":");
            write_value(&mut o, s.get("drawing").unwrap_or(&Value::Null));
            o.raw(",\"by\":")
                .str(if sby.trim().is_empty() {
                    "structure.render"
                } else {
                    &sby
                })
                .raw(",\"svg\":")
                .str(&svg)
                .raw("}");
        }
    }
    if let Some(a) = d.get("accepted").filter(|a| !a.is_null()) {
        accepted(&mut o, a);
    }
    o.raw("}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "card_draw_tests.rs"]
mod tests;

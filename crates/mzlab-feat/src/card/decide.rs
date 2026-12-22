//! The user's side of the feature card (`feature-decisions/1`): the identification level and the note the user gave the row, each with its actor, and the
//! drawing of the product on its parent (`drawing` of `interp/1`, proposed by `structure.render`) with its picture (`chem::card_draw`, the `mol draw` engine),
//! and the structure the user accepted (`accepted`: a SMILES, who accepted it and where it came from; never a level). Nothing is decided here: the page writes what the document says and who said it. An empty document leaves the page as it was, byte for byte.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use super::{doc, num, text, H};

pub const SCHEMA: &str = "feature-decisions/1";

/// The levels a user can decide (`LIVELLI.ORDER` of the site, `levels/1`) and «not a TP» (`nottp` of TPDEC), with their names.
const LEVELS: [(&str, &str); 9] = [
    ("1", "Confirmed"),
    ("2a", "Probable (library)"),
    ("2b", "Probable (diagnostic)"),
    ("3a", "Few candidates (isomers)"),
    ("3b", "Generic class"),
    ("4", "Unequivocal formula"),
    ("5", "Exact mass"),
    ("0", "Unannotated"),
    ("nottp", "Not a transformation product"),
];

/// The note is one line of the Identity tab (at most 200 characters there); an actor is a short name.
const NOTE_MAX: usize = 200;
const BY_MAX: usize = 40;
/// An accepted SMILES and its name are as long as the page keeps them (`TPDEC.setStructure`).
const SMILES_MAX: usize = 500;
const NAME_MAX: usize = 100;

pub fn bad(field: &'static str, detail: &str) -> Error {
    Error::new("err.card.decisions")
        .with("field", field)
        .with("detail", detail.to_string())
}

/// The text of `v` under `k` is absent or at most `max` characters; `field` names it in the error.
fn short(v: &Value, k: &str, field: &'static str, max: usize) -> Result<()> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Str(s)) if s.chars().count() <= max => Ok(()),
        Some(Value::Str(_)) => Err(bad(field, "too long")),
        Some(_) => Err(bad(field, "not a text")),
    }
}

/// The picture of `v` goes into the page as it is: only what the allowlist of `safe.rs` lets through.
fn picture(v: &Value, field: &'static str) -> Result<()> {
    short(v, "svg", "svg", 1 << 20)?;
    if text(v, "svg").is_some_and(|x| !super::safe::svg_ok(x)) {
        return Err(bad(field, "not a drawing of mol draw"));
    }
    Ok(())
}

/// The document checked (`None` when the text is empty): schema, row id, a known level, a note and actors of bounded length, and a structure with
/// its parent SMILES and a drawing of a known mode, and an accepted structure with its SMILES.
pub fn read(t: &str) -> Result<Option<Value>> {
    let Some(d) = doc(t).map_err(|_| bad("schema", "not JSON"))? else {
        return Ok(None);
    };
    if text(&d, "schema") != Some(SCHEMA) {
        return Err(bad("schema", text(&d, "schema").unwrap_or("none")));
    }
    if num(&d, "id").is_none() {
        return Err(bad("id", "none"));
    }
    short(&d, "level", "level", 8)?;
    let lv = text(&d, "level").unwrap_or("");
    if !lv.is_empty() && !LEVELS.iter().any(|l| l.0 == lv) {
        return Err(bad("level", lv));
    }
    short(&d, "note", "note", NOTE_MAX)?;
    short(&d, "by", "by", BY_MAX)?;
    if let Some(s) = d.get("structure").filter(|s| !s.is_null()) {
        if text(s, "smiles").is_none_or(|x| x.trim().is_empty()) {
            return Err(bad("structure.smiles", "none"));
        }
        let mode = s.get("drawing").and_then(|w| text(w, "mode")).unwrap_or("");
        if !["structure", "multicenter", "bracket"].contains(&mode) {
            return Err(bad(
                "structure.drawing",
                if mode.is_empty() { "none" } else { mode },
            ));
        }
        short(s, "by", "by", BY_MAX)?;
        picture(s, "structure.svg")?;
    }
    if let Some(a) = d.get("accepted").filter(|a| !a.is_null()) {
        if text(a, "smiles").is_none_or(|x| x.trim().is_empty()) {
            return Err(bad("accepted.smiles", "none"));
        }
        short(a, "smiles", "accepted.smiles", SMILES_MAX)?;
        short(a, "name", "accepted.name", NAME_MAX)?;
        short(a, "by", "accepted.by", BY_MAX)?;
        short(a, "from", "accepted.from", BY_MAX)?;
        short(a, "formula", "accepted.formula", NAME_MAX)?;
        short(a, "error", "accepted.error", NAME_MAX)?;
        picture(a, "accepted.svg")?;
    }
    Ok(Some(d))
}

/// The document of the row with `id` (`None` when empty); another row's is refused, it would put another decision on this page.
pub(super) fn of(t: &str, id: f64) -> Result<Option<Value>> {
    let d = read(t)?;
    if let Some(x) = d.as_ref().and_then(|d| num(d, "id")).filter(|x| *x != id) {
        let mut h = H::default();
        h.t("id ")
            .n(Some(x), 0)
            .t(", the card is of id ")
            .n(Some(id), 0);
        return Err(bad("id", &h.0));
    }
    Ok(d)
}

fn actor(o: &mut H, by: Option<&str>) {
    match by.filter(|b| !b.trim().is_empty()).unwrap_or("user") {
        "user" => o.t("the user"),
        b => o.t("<code>").e(b).t("</code>"),
    };
}

/// Who accepted the structure and where it came from (`from`: `assistant` for a proposal, `user` for the user's own).
fn origin(o: &mut H, a: &Value) {
    o.t("accepted by ");
    actor(o, text(a, "by"));
    o.t(" · origin <code>")
        .e(text(a, "from")
            .filter(|f| !f.trim().is_empty())
            .unwrap_or("user"))
        .t("</code>");
}

/// The header lines: the decided level, the note and the accepted structure, each with who gave it; nothing when the user gave none.
pub(super) fn head(o: &mut H, d: &Value) {
    let by = text(d, "by");
    let lv = text(d, "level").unwrap_or("");
    if let Some((k, name)) = LEVELS.iter().find(|l| l.0 == lv) {
        o.p(false).t("Decided level: ");
        if *k == "nottp" {
            o.t("<b>not a TP</b> · ").t(name);
        } else {
            o.t("<b>L").t(k).t("</b> · ").t(name);
        }
        o.t(" · decided by ");
        actor(o, by);
        o.t("</p>");
    }
    if let Some(n) = text(d, "note").filter(|n| !n.trim().is_empty()) {
        o.p(false).t("Note: ").e(n).t(" · written by ");
        actor(o, by);
        o.t("</p>");
    }
    if let Some(a) = d.get("accepted").filter(|a| !a.is_null()) {
        o.p(false).t("Accepted structure: ");
        if let Some(n) = text(a, "name").filter(|n| !n.trim().is_empty()) {
            o.t("<b>").e(n).t("</b> · ");
        }
        o.t("<code>")
            .e(text(a, "smiles").unwrap_or(""))
            .t("</code> · ");
        origin(o, a);
        o.t("</p>");
    }
}

/// Where the change is, in words, from the mode of the drawing.
fn position(w: Option<&Value>) -> &'static str {
    match (
        w.and_then(|w| text(w, "mode")),
        w.and_then(|w| text(w, "uncertainty")),
    ) {
        (Some("structure"), _) => "position: the marked atom",
        (Some("multicenter"), _) => "position: one atom of the marked ring",
        (_, Some("zone")) => "position: somewhere in the marked zone",
        _ => "position not known: anywhere on the parent",
    }
}

/// The body of the Structure section from the document: the structure the user accepted first, then the drawing of `interp/1`.
pub(super) fn structures(o: &mut H, accepted: Option<&Value>, drawn: Option<&Value>) {
    if let Some(a) = accepted {
        self::accepted(o, a);
    }
    if let Some(s) = drawn {
        structure(o, s);
    }
}

/// The picture of a structure as the engine drew it, or that there is none and the key of the refusal when the document names it.
fn drawing(o: &mut H, s: &Value) {
    match text(s, "svg") {
        Some(svg) => {
            o.t("<div style=\"max-width:360px\">").t(svg).t("</div>");
        }
        None => {
            o.p(true).t("The picture was not drawn");
            if let Some(k) = text(s, "error") {
                o.t(": <code>").e(k).t("</code>");
            }
            o.t(".</p>");
        }
    }
}

/// The accepted structure in the Structure section: its picture, its name with the formula and monoisotopic mass the engine read from the SMILES, and
/// who accepted it. The level is not here: it is the header's, with its own actor.
fn accepted(o: &mut H, a: &Value) {
    drawing(o, a);
    let name = text(a, "name").filter(|n| !n.trim().is_empty());
    let formula = text(a, "formula");
    if name.is_some() || formula.is_some() {
        o.p(false);
        if let Some(n) = name {
            o.t("<b>").e(n).t("</b>");
        }
        if let Some(f) = formula {
            o.t(if name.is_some() { ", " } else { "" }).e(f);
            o.t(", monoisotopic mass ").n(num(a, "mono_mass"), 4);
        }
        o.t("</p>");
    }
    o.p(true).t("Structure ");
    origin(o, a);
    o.t(": <code>")
        .e(text(a, "smiles").unwrap_or(""))
        .t("</code></p>");
}

/// The drawing of `interp/1` in the Structure section: picture, change and position, and who proposed it.
fn structure(o: &mut H, s: &Value) {
    let w = s.get("drawing");
    drawing(o, s);
    o.p(false)
        .e(w.and_then(|w| text(w, "label")).unwrap_or(""))
        .t(" · ")
        .t(position(w))
        .t("</p>");
    o.p(true).t("Proposed by <code>");
    o.e(text(s, "by").unwrap_or("structure.render"))
        .t("</code> (interp/1) on the parent <code>")
        .e(text(s, "smiles").unwrap_or(""));
    o.t("</code>; orange: the atoms of the change, grey: the atoms a loss removes. The fragments rank the positions; they do not prove one.</p>");
}

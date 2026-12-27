//! Lipid labels are hypotheses. Preserve the records separately and report only
//! the common, explicitly supported prefix of the structural evidence.
use mzlab_core::json::{self, Out, Value};
use std::collections::BTreeMap;

const CLASSES: &str = "FA MG DG TG PA PC PE PG PI PS PIP PIP2 PIP3 LPC LPE LPG LPI LPS LPA CL MLCL BMP SM Cer HexCer Hex2Cer LacCer GlcCer GalCer SHexCer CerP SPB SPBP CE WE MGDG DGDG SQDG";

pub(crate) fn class(name: &str) -> Option<&str> {
    let name = name.trim();
    let (head, rest) = name.split_once([' ', '('])?;
    (rest.contains(':')
        && CLASSES
            .split_ascii_whitespace()
            .any(|s| s.eq_ignore_ascii_case(head)))
    .then_some(head)
}

pub(super) fn identity(name: &str, ik: &str) -> Option<String> {
    class(name)?;
    Some(format!(
        "lipid:{}|{}",
        name.trim(),
        ik.trim().to_ascii_uppercase()
    ))
}

pub(super) type Records<'a> = BTreeMap<&'a str, Vec<&'a Value>>;

pub(super) fn records(docs: &[Value]) -> Records<'_> {
    let mut rows = Records::new();
    for h in docs
        .iter()
        .flat_map(|d| d.get("hits").map_or(&[][..], Value::arr))
    {
        let field = |k| h.get(k).and_then(Value::str).unwrap_or("");
        if class(field("name")).is_some()
            && field("source") != "insilico"
            && !(field("algorithm") == "modified_cosine"
                && h.get("precursor_delta")
                    .and_then(Value::f64)
                    .unwrap_or_default()
                    != 0.0)
        {
            rows.entry(field("query")).or_default().push(h);
        }
    }
    rows
}

// Each assertion names its own evidence. Never infer a finer tier from a
// library score, a complete InChIKey or the punctuation of a source label.
const TIERS: [&str; 7] = [
    "class",
    "sum",
    "chains",
    "sn",
    "positions",
    "geometry",
    "configuration",
];

fn composition(body: &str) -> Option<(u32, u32)> {
    let (c, d) = body.split_once(':')?;
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u16>().ok().map(u32::from))
            .flatten()
    };
    Some((number(c)?, number(d)?))
}

// This is a guard on supplied assertions, not a parser for raw library names.
// An unsupported spelling stops the summary at the preceding tier.
fn refines(tier: &str, body: &str, previous: &str) -> bool {
    match tier {
        "sum" => composition(body).is_some(),
        "chains" => {
            let total = body.split('_').try_fold((0u32, 0u32), |(c, d), chain| {
                let (x, y) = composition(chain)?;
                Some((c.checked_add(x)?, d.checked_add(y)?))
            });
            body.contains('_') && total.is_some() && total == composition(previous)
        }
        "sn" => {
            let mut chains = body.split('/').collect::<Vec<_>>();
            let mut expected = previous.split('_').collect::<Vec<_>>();
            crate::sortc::by(&mut chains, |a, b| a.cmp(b));
            crate::sortc::by(&mut expected, |a, b| a.cmp(b));
            chains == expected
        }
        "positions" => {
            let mut unmarked = Vec::new();
            for chain in body.split('/') {
                let base = if let Some((base, tail)) = chain.split_once('(') {
                    let Some(locants) = tail.strip_suffix(')') else {
                        return false;
                    };
                    if !locants
                        .split(',')
                        .all(|v| v.parse::<u16>().is_ok_and(|n| n > 0))
                    {
                        return false;
                    }
                    base
                } else {
                    chain
                };
                unmarked.push(base);
            }
            body.contains('(') && unmarked.join("/") == previous
        }
        "geometry" => body.contains(['E', 'Z']) && body.replace(['E', 'Z'], "") == previous,
        "configuration" => ["[R]", "[S]"]
            .iter()
            .any(|suffix| body.strip_suffix(suffix) == Some(previous)),
        _ => false,
    }
}

fn supported<'a>(h: &'a Value, tier: &str, previous: &str) -> Option<&'a str> {
    let head = class(h.get("name")?.str()?)?;
    let proof = h.get("lipid_support")?.get(tier)?;
    if proof.get("reference")?.str()?.trim().is_empty() {
        return None;
    }
    let label = proof.get("label")?.str()?.trim();
    if tier == "class" {
        return head.eq_ignore_ascii_case(label).then_some(label);
    }
    if !class(label)?.eq_ignore_ascii_case(head) {
        return None;
    }
    let body = label[head.len()..].trim();
    refines(
        tier,
        body,
        previous.get(head.len()..).unwrap_or_default().trim(),
    )
    .then_some(label)
}

pub(super) fn write(out: &mut Out, records: &[&Value], named: bool) {
    let mut common = None;
    let mut previous = "";
    for tier in TIERS {
        let Some(label) = supported(records[0], tier, previous) else {
            break;
        };
        if !records
            .iter()
            .all(|h| supported(h, tier, previous) == Some(label))
        {
            break;
        }
        common = Some((tier, label));
        previous = label;
    }
    if let Some((tier, label)) = common.filter(|_| named) {
        out.raw(",\"name\":")
            .str(label)
            .raw(",\"lipid_resolution\":")
            .str(tier);
    }
    out.raw(",\"lipid_evidence\":[");
    for (i, h) in records.iter().enumerate() {
        if i > 0 {
            out.raw(",");
        }
        json::write_value(out, h);
    }
    out.raw("]");
}

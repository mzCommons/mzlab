//! Conservative overlay in the original parent heavy-atom order. Never use
//! drawing highlights, candidate structures or rounded scores to select a site.

use mzlab_core::json::{Out, Value};

pub(super) fn write(o: &mut Out, doc: Option<&Value>) {
    if let Some((kind, atoms)) = doc.and_then(mapping) {
        o.raw(r#"{"basis":"parent.smiles","kind":"#)
            .str(kind)
            .raw(r#","atoms":"#)
            .indices(&atoms)
            .raw("}");
    } else {
        o.raw("null");
    }
}

fn atoms(v: &Value, size: usize) -> Option<Vec<usize>> {
    let mut seen = std::collections::BTreeSet::new();
    for value in v.get("atoms")?.arr() {
        let i = value.f64()?;
        if i < 0.0 || i >= size as f64 || i.fract() != 0.0 || !seen.insert(i as usize) {
            return None;
        }
    }
    (!seen.is_empty()).then(|| seen.into_iter().collect())
}

// A rounded or fractional observation count cannot justify an overlay.
fn positive_count(value: &Value) -> Option<bool> {
    let count = value.f64()?;
    Some(count >= 1.0 && count.fract() == 0.0)
}

fn mapping(doc: &Value) -> Option<(&str, Vec<usize>)> {
    let site = doc.get("site")?;
    let kind = site.get("confidence")?.str()?;
    if !matches!(kind, "site" | "region") || !positive_count(site.get("informative")?)? {
        return None;
    }
    // Older rows have no graph bound. Keep their evidence but omit the overlay.
    let parent = doc.get("parent")?;
    let smiles = parent.get("smiles")?.str()?;
    let count = parent.get("atom_count")?.f64()?;
    if smiles.trim().is_empty()
        || count < 1.0
        || count.fract() != 0.0
        || count > smiles.len() as f64
    {
        return None;
    }
    let size = count as usize;
    let region = if kind == "region" {
        Some(atoms(site.get("region")?, size)?)
    } else {
        None
    };
    let mut supported = None;
    let mut classified = std::collections::BTreeSet::new();
    for class in site.get("classes")?.arr() {
        let indices = atoms(class, size)?;
        // Symmetry classes partition the candidate atoms. Check excluded
        // classes too, before discarding them, regardless of input order.
        if indices.iter().any(|&i| !classified.insert(i)) {
            return None;
        }
        let status = class.get("status")?.str()?;
        if status == "excluded" {
            continue;
        }
        // A region cannot narrow away another live class. For a precise site
        // require one surviving class, retaining all symmetry equivalents.
        if let Some(zone) = &region {
            if !indices.iter().all(|i| zone.binary_search(i).is_ok()) {
                return None;
            }
        } else if supported.is_some() || status != "supported" {
            return None;
        }
        match status {
            "supported"
                if positive_count(class.get("n_support")?)?
                    && class.get("n_against")?.f64()? == 0.0 =>
            {
                supported = Some(indices)
            }
            "undistinguished" => (),
            _ => return None,
        }
    }
    Some((kind, region.unwrap_or(supported?)))
}

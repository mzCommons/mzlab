//! `spectrum-export-options/1`: what the export dialog offers before a file is written, from the engine's tables so the site, the app and the CLI offer the same:
//! the formats, the adducts a file can name and the MassBank instrument type (`AC$INSTRUMENT_TYPE`) that the analyzers of the mzML suggest (the user can change it).

use super::{ADDUCTS, FORMATS};
use mzlab_core::error::Result;
use mzlab_core::json::{parse, Out, Value};

/// The MassBank instrument type that the source and the analyzers of the mzML suggest; the analyzer part stays empty (the user completes it)
/// when none is known, and a file that names no source is offered `LC-ESI-`.
pub fn instrument_type(analyzers: &[String], source: Option<&str>) -> String {
    let a = analyzers.join(" ").to_lowercase();
    let has = |x: &str| a.contains(x);
    let q = has("quadrupole") || has("q-") || a == "q";
    let mass = if has("orbitrap") || has("fourier") {
        if q {
            "QFT"
        } else {
            "ITFT"
        }
    } else if has("time-of-flight") || has("tof") {
        "QTOF"
    } else if has("ion trap") {
        "IT"
    } else {
        ""
    };
    let front = match source {
        Some("EI") => "GC-EI",
        Some("CI") => "GC-CI",
        Some("APCI") => "LC-APCI",
        Some("APPI") => "LC-APPI",
        Some("MALDI") => "MALDI",
        Some("FAB") => "FAB",
        _ => "LC-ESI",
    };
    format!("{front}-{mass}")
}

/// The document for the analyzers of a file: a JSON list of names (`null` or `[]` when unknown), or `{"analyzers": [...], "source": "EI"}`
/// when the caller knows the ion source the file names.
pub fn options_text(analyzers_json: &str) -> Result<String> {
    let v = parse(analyzers_json.as_bytes())?;
    let source = v.get("source").and_then(Value::str);
    let names: Vec<String> = v
        .get("analyzers")
        .unwrap_or(&v)
        .arr()
        .iter()
        .filter_map(Value::str)
        .map(str::to_string)
        .collect();
    Ok(options_for(&names, source))
}

/// `options_text` for names already read (the CLI reads them from the file).
pub fn options_for(analyzers: &[String], source: Option<&str>) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"spectrum-export-options/1\",\"formats\":");
    o.strs(&FORMATS);
    o.raw(",\"adducts\":");
    o.strs(&ADDUCTS);
    o.raw(",\"analyzers\":");
    o.strs(&analyzers.iter().map(String::as_str).collect::<Vec<_>>());
    o.raw(",\"instrument_type\":")
        .str(&instrument_type(analyzers, source));
    o.raw("}").0.clone()
}

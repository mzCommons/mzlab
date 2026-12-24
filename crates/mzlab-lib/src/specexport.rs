//! `spectrum-export/1`: the files of the spectrum panel (MGF, MSP, MassBank record, SIRIUS `.ms`, AMDIS library) written from one or more spectra given as data. The site (`.wasm`),
//! the app and `mzlab-cli spectrum export` call `export_json`, so the three write the same bytes. The adduct is the one the caller gives; when it gives none the
//! `[M+H]+` / `[M-H]-` of the polarity (`[M+2H]2+` ... for a higher charge) is used and the document says so (`warn.export.adductAssumed`), never silently.

use mzlab_core::error::{Error, Result};
use mzlab_core::formula_any::parse_formula_any;
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::specwrite::proton_ion;

#[path = "specexport/amdis.rs"]
mod amdis;
#[path = "specexport/features.rs"]
mod features;
#[path = "specexport/massbank.rs"]
mod massbank;
#[path = "specexport/options.rs"]
mod options;
#[path = "specexport/text.rs"]
mod text;

pub use options::{instrument_type, options_for, options_text};

/// The formats `export_json` writes.
pub const FORMATS: [&str; 5] = ["mgf", "msp", "massbank", "sirius", "amdis"];
/// The adducts a file can name (the names of the engine's adduct table; `[M-H2O+H]+` is the MassBank spelling of `[M+H-H2O]+`).
pub const ADDUCTS: [&str; 9] = [
    "[M+H]+",
    "[M+Na]+",
    "[M+NH4]+",
    "[M+K]+",
    "[M-H2O+H]+",
    "[M-H]-",
    "[M+Cl]-",
    "[M+HCOO]-",
    "[M+CH3COO]-",
];

/// One spectrum as the caller gives it.
#[derive(Default)]
pub(crate) struct Spec {
    pub peaks: Vec<(f64, f64)>,
    pub prec: Option<f64>,
    pub polarity: i64,
    pub charge: i64,
    pub charge_known: bool,
    pub adduct: Option<String>,
    pub ce: Option<f64>,
    pub nce: bool,
    pub act: String,
    pub rt: Option<f64>,
    pub sid: String,
    pub has_sid: bool,
    pub file: String,
    pub title_extra: String,
    pub name_extra: String,
    pub name: String,
    pub formula: String,
    /// The file is electron ionisation (`mzlab_core::ei`): no protonated molecule is assumed.
    pub ei: bool,
    pub ms1: Vec<(f64, f64)>,
}

/// A notice of the document: a catalogue key and its parameters.
pub(crate) struct Note(pub &'static str, pub Vec<(&'static str, String)>);

/// What a writer gives back: the text (none when the input has errors), the errors, the warnings, the adduct written and where it came from.
pub(crate) struct Written {
    pub text: Option<String>,
    pub errors: Vec<Note>,
    pub warnings: Vec<Note>,
    pub adduct: Option<(String, &'static str)>,
    pub n: usize,
}

fn bad(what: &str) -> Error {
    Error::new("err.export.input").with("what", what)
}

/// A number as JavaScript writes it into a template string (a whole number without a point).
pub(crate) fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn text_of(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Str(s) => Some(s.clone()),
        Value::Num(n) => Some(js_num(*n)),
        _ => None,
    }
}

fn num_of(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::f64).filter(|x| x.is_finite())
}

fn pairs(mz: &Value, it: &Value) -> Vec<(f64, f64)> {
    let f = |v: &Value| v.f64().filter(|x| x.is_finite()).unwrap_or(0.0);
    mz.arr().iter().map(f).zip(it.arr().iter().map(f)).collect()
}

fn peaks_of(v: &Value) -> Result<Vec<(f64, f64)>> {
    if let Some(p) = v.get("peaks") {
        let f = |x: Option<&Value>| {
            x.and_then(Value::f64)
                .filter(|x| x.is_finite())
                .unwrap_or(0.0)
        };
        return Ok(p.arr().iter().map(|r| (f(r.at(0)), f(r.at(1)))).collect());
    }
    match (v.get("mz"), v.get("it")) {
        (Some(m), Some(i)) => Ok(pairs(m, i)),
        _ => Err(bad("mz and it")),
    }
}

fn spec_of(v: &Value) -> Result<Spec> {
    let s = |k: &str| text_of(v.get(k)).unwrap_or_default();
    let ms1 = match v.get("ms1") {
        Some(m) if !m.is_null() => pairs(
            m.get("mz").unwrap_or(&Value::Null),
            m.get("it").unwrap_or(&Value::Null),
        ),
        _ => Vec::new(),
    };
    Ok(Spec {
        peaks: peaks_of(v)?,
        prec: num_of(v.get("prec")),
        polarity: num_of(v.get("polarity")).map_or(1, |p| if p == 0.0 { 1 } else { p as i64 }),
        charge_known: num_of(v.get("charge")).is_some_and(|c| c != 0.),
        charge: num_of(v.get("charge")).map_or(1, |c| if c == 0.0 { 1 } else { (c as i64).abs() }),
        adduct: text_of(v.get("adduct")).filter(|a| !a.trim().is_empty()),
        ce: num_of(v.get("ce")),
        nce: v.get("nce").and_then(Value::bool).unwrap_or(false),
        act: s("act"),
        rt: num_of(v.get("rt")),
        has_sid: text_of(v.get("sid")).is_some(),
        sid: s("sid"),
        file: s("file"),
        title_extra: s("title_extra"),
        name_extra: s("name_extra"),
        name: s("name"),
        formula: s("formula"),
        ei: v.get("ei").and_then(Value::bool).unwrap_or(false),
        ms1,
    })
}

/// The spectra of a document: `{"spectra": [...]}` or one spectrum object.
fn spectra_of(v: &Value) -> Result<Vec<Spec>> {
    match v.get("spectra") {
        Some(a) => a.arr().iter().map(spec_of).collect(),
        None => Ok(vec![spec_of(v)?]),
    }
}

/// The monoisotopic mass of a formula text, or `None` when it cannot be read (or is empty).
pub(crate) fn formula_mass(f: &str) -> Option<f64> {
    let f = f.trim();
    if f.is_empty() {
        return None;
    }
    let m = mzlab_core::elements::mass(&parse_formula_any(f).ok()?);
    (m > 0.0).then_some(m)
}

/// The shift (Da) of an adduct of the engine's table, and its sign; `None` for a name the table does not hold or a multiple or multiply charged one.
pub(crate) fn adduct_shift(name: &str) -> Option<(f64, i8)> {
    let key = if name == "[M-H2O+H]+" {
        "[M+H-H2O]+"
    } else {
        name
    };
    let (k, shift, z) = mzlab_core::adduct_table::ion_terms(key)?;
    (k == 1 && z.abs() == 1).then_some((shift, z.signum()))
}

/// The adduct of a spectrum: the one the caller gave (`user`), else the polarity's default (`assumed`, with its notice).
pub(crate) fn adduct_for(
    s: &Spec,
    default: Option<&str>,
    warn: &mut Vec<Note>,
) -> (String, &'static str) {
    if let Some(a) = s.adduct.as_deref().or(default) {
        return (a.trim().to_string(), "user");
    }
    let a = proton_ion(s.polarity < 0, s.charge.unsigned_abs());
    warn.push(Note(
        "warn.export.adductAssumed",
        vec![
            ("adduct", a.clone()),
            (
                "polarity",
                if s.polarity < 0 {
                    "negative"
                } else {
                    "positive"
                }
                .into(),
            ),
        ],
    ));
    (a, "assumed")
}

fn notes(o: &mut Out, key: &str, list: &[Note]) {
    o.raw(",\"").raw(key).raw("\":[");
    for (i, Note(k, p)) in list.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"key\":")
            .str(k)
            .raw(",\"params\":{");
        for (j, (n, v)) in p.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).str(n).raw(":").str(v);
        }
        o.raw("}}");
    }
    o.raw("]");
}

/// The document: the file text (`null` when `errors` is not empty), the errors that stopped it, the warnings and the adduct written with its source.
/// `spectrum_json` is spectra (`{"spectra": [...]}` or one) or, for `sirius`, a table of features (`{"features": [...]}`, `features.rs`).
pub fn export_text(format: &str, params_json: &str, spectrum_json: &str) -> Result<String> {
    let params = parse(params_json.as_bytes())?;
    let doc = parse(spectrum_json.as_bytes())?;
    let w = match (format, doc.get("features")) {
        ("sirius", Some(f)) => features::sirius(f)?,
        (_, Some(_)) if FORMATS.contains(&format) => {
            return Err(bad(
                "spectra (a table of features is written as sirius only)",
            ))
        }
        _ => by_spectra(format, &params, &spectra_of_doc(format, &doc)?)?,
    };
    document(format, &w)
}

/// The spectra of the document, unless the format is unknown (that error first).
fn spectra_of_doc(format: &str, doc: &Value) -> Result<Vec<Spec>> {
    if !FORMATS.contains(&format) {
        return Err(unknown(format));
    }
    spectra_of(doc)
}

fn unknown(format: &str) -> Error {
    Error::new("err.export.format")
        .with("format", format)
        .with("formats", FORMATS.join(", "))
}

fn by_spectra(format: &str, params: &Value, spectra: &[Spec]) -> Result<Written> {
    let mut result = match format {
        "mgf" => text::mgf(params, spectra),
        "msp" => text::msp(params, spectra),
        "sirius" => text::sirius(params, spectra),
        "amdis" => amdis::amdis(params, spectra),
        "massbank" => massbank::record(params, spectra),
        _ => return Err(unknown(format)),
    };
    if matches!(format, "mgf" | "msp") {
        for s in spectra.iter().filter(|s| s.charge_known) {
            let Some(a) = s
                .adduct
                .as_deref()
                .or_else(|| params.get("adduct").and_then(Value::str))
            else {
                continue;
            };
            let z = if s.polarity < 0 { -s.charge } else { s.charge };
            if crate::spec::adduct_charge(a).is_some_and(|n| i64::from(n) != z) {
                result.warnings.push(Note(
                    "warn.export.chargeMismatch",
                    vec![
                        ("adduct", a.trim().to_string()),
                        ("charge", format!("{z:+}")),
                    ],
                ));
            }
        }
    }
    Ok(result)
}

fn document(format: &str, w: &Written) -> Result<String> {
    let mut o = Out::default();
    o.raw("{\"schema\":\"spectrum-export/1\",\"format\":")
        .str(format)
        .raw(",\"n\":")
        .int(w.n as i64)
        .raw(",\"text\":");
    match &w.text {
        Some(t) => o.str(t),
        None => o.raw("null"),
    };
    o.raw(",\"adduct\":");
    match &w.adduct {
        Some((a, src)) => o
            .raw("{\"value\":")
            .str(a)
            .raw(",\"source\":")
            .str(src)
            .raw("}"),
        None => o.raw("null"),
    };
    notes(&mut o, "errors", &w.errors);
    notes(&mut o, "warnings", &w.warnings);
    Ok(o.raw("}").0.clone())
}

/// `options_text` for the browser, the error as in `export_json`.
pub fn options_json(analyzers_json: &str) -> std::result::Result<String, String> {
    options_text(analyzers_json).map_err(|e| crate::flowmatch::error_json(&e))
}

/// `export_text` for the browser: the error as the `{error_key, params}` text of every `.wasm`.
pub fn export_json(
    format: &str,
    params_json: &str,
    spectrum_json: &str,
) -> std::result::Result<String, String> {
    export_text(format, params_json, spectrum_json).map_err(|e| crate::flowmatch::error_json(&e))
}

pub(crate) fn pstr(p: &Value, k: &str) -> String {
    text_of(p.get(k)).unwrap_or_default()
}

#[cfg(test)]
#[path = "specexport_tests.rs"]
mod tests;

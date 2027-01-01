//! The MassBank 2.x record of `spectrum-export/1`: one high-resolution MS2 spectrum with the compound and record fields the user typed. `check` is the list of what blocks
//! the record and what is doubtful; the exact mass and the adduct shift come from the engine's tables, never from the page. SPLASH is not written (MassBank adds it).

use super::text::{one, pick};
use super::{adduct_shift, formula_mass, js_num, Note, Spec, Written};
use mzlab_core::json::Value;
use mzlab_core::sortc;
use mzlab_core::specwrite::{fixed, intensity_decimals};

/// The licences MassBank accepts for contributed records.
pub const LICENSES: [&str; 5] = ["CC BY", "CC0", "CC BY-SA", "CC BY-NC", "CC BY-NC-SA"];

fn ink(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 27
        && b.iter().enumerate().all(|(i, c)| {
            if i == 14 || i == 25 {
                *c == b'-'
            } else {
                c.is_ascii_uppercase()
            }
        })
}

fn word(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn err(id: &'static str) -> Note {
    Note(id, Vec::new())
}

/// The ion source an instrument type names (`LC-ESI-QTOF`, `GC-EI-QQ`, `MALDI-TOF`...), `None` when it does not read as one.
fn ion_source(itype: &str) -> Option<&str> {
    let rest = itype
        .strip_prefix("LC-")
        .or_else(|| itype.strip_prefix("GC-"))
        .unwrap_or(itype);
    let (source, analyzer) = rest.split_once('-')?;
    let known = ["ESI", "APCI", "APPI", "EI", "CI", "MALDI", "FAB"].contains(&source);
    (known && word(analyzer, 64)).then_some(source)
}

fn ce_text(s: &Spec) -> Option<String> {
    s.ce.map(|c| {
        if s.nce {
            format!("{} % (nominal)", js_num(c))
        } else {
            format!("{} eV", js_num(c))
        }
    })
}

/// What blocks the record (`w.errors`) and what is doubtful (`w.warnings`); the adduct written.
fn check(p: &Value, s: &Spec, w: &mut Written) {
    let g = |k: &str| pick(p, k);
    let (name, smiles, formula, prec_type, license) = (
        g("name"),
        g("smiles"),
        g("formula"),
        g("adduct"),
        super::pstr(p, "license"),
    );
    let mass = formula_mass(&formula);
    let pk: Vec<(f64, f64)> = s.peaks.iter().copied().filter(|x| x.1 > 0.0).collect();
    let e = &mut w.errors;
    if pk.is_empty() {
        e.push(err("err.export.peaks"));
    }
    if !s.prec.is_some_and(|m| m > 0.0) {
        e.push(err("err.export.prec"));
    }
    if name.is_empty() {
        e.push(err("err.export.name"));
    }
    if smiles.is_empty() {
        e.push(err("err.export.smiles"));
    } else if mass.is_none() {
        e.push(err("err.export.smilesBad"));
    }
    if !ink(&g("inchikey")) {
        e.push(err("err.export.inchikey"));
    }
    if g("authors").is_empty() {
        e.push(err("err.export.authors"));
    }
    if !LICENSES.contains(&license.as_str()) {
        e.push(err("err.export.license"));
    }
    if !word(&g("contributor"), 32) {
        e.push(err("err.export.contributor"));
    }
    if !word(&g("id"), 64) {
        e.push(err("err.export.id"));
    }
    if g("instrument").is_empty() {
        e.push(err("err.export.instrument"));
    }
    let itype = g("itype");
    if ion_source(&itype).is_none() {
        e.push(err("err.export.itype"));
    }
    let shift = adduct_shift(&prec_type);
    match shift {
        None => e.push(err("err.export.precType")),
        Some((sh, sign)) => {
            if (sign < 0) != (s.polarity < 0) {
                e.push(err("err.export.polarity"));
            } else if let (Some(m), Some(pr)) = (mass, s.prec.filter(|m| *m > 0.0)) {
                let ppm = (m + sh - pr) / pr * 1e6;
                if ppm.abs() > 10.0 {
                    w.warnings.push(Note(
                        "warn.export.precMismatch",
                        vec![("ppm", fixed(ppm, 1))],
                    ));
                }
            }
        }
    }
    if s.ce.is_none() {
        w.warnings.push(Note("warn.export.noCe", Vec::new()));
    }
    w.adduct = shift.map(|_| (prec_type.clone(), "user"));
}

/// The acquisition, precursor and peak lines of the record: collision energy, activation, time, the precursor and the peaks with their relative intensity.
fn acquisition(
    l: &mut Vec<String>,
    s: &Spec,
    pk: &[(f64, f64)],
    (prec_type, ce, ion): (&str, Option<&str>, &str),
) {
    let top = pk.iter().fold(0.0_f64, |t, x| t.max(x.1));
    if let Some(c) = ce {
        l.push(format!("AC$MASS_SPECTROMETRY: COLLISION_ENERGY {c}"));
    }
    if !s.act.is_empty() {
        l.push(format!(
            "AC$MASS_SPECTROMETRY: FRAGMENTATION_MODE {}",
            s.act.to_uppercase()
        ));
    }
    l.push(format!("AC$MASS_SPECTROMETRY: IONIZATION {ion}"));
    if let Some(rt) = s.rt {
        l.push(format!(
            "AC$CHROMATOGRAPHY: RETENTION_TIME {} min",
            fixed(rt, 3)
        ));
    }
    l.push(format!(
        "MS$FOCUSED_ION: PRECURSOR_M/Z {}",
        fixed(s.prec.unwrap_or(0.0), 4)
    ));
    l.push(format!("MS$FOCUSED_ION: PRECURSOR_TYPE {prec_type}"));
    l.push(format!("PK$NUM_PEAK: {}", pk.len()));
    l.push("PK$PEAK: m/z int. rel.int.".into());
    let d = intensity_decimals(pk.iter().map(|x| x.1));
    for (m, y) in pk {
        let rel = (999.0 * y / top + 0.5).floor().max(1.0);
        l.push(format!("  {} {} {}", fixed(*m, 4), fixed(*y, d), rel));
    }
    l.push("//".into());
}

/// The text of the record of a spectrum that passed `check`.
fn body(p: &Value, s: &Spec) -> String {
    let g = |k: &str| pick(p, k);
    let (name, smiles, formula, prec_type, license) = (
        g("name"),
        g("smiles"),
        g("formula"),
        g("adduct"),
        super::pstr(p, "license"),
    );
    let (mass, itype, date) = (formula_mass(&formula), g("itype"), g("date"));
    let mut pk: Vec<(f64, f64)> = s.peaks.iter().copied().filter(|x| x.1 > 0.0).collect();
    sortc::by(&mut pk, |a, b| a.0.total_cmp(&b.0));
    let ce = ce_text(s);
    let ce_part = ce
        .as_ref()
        .map(|c| format!("; CE: {c}"))
        .unwrap_or_default();
    let acc = format!("MSBNK-{}-{}", g("contributor"), g("id"));
    let file = one(&s.file);
    let comment = match g("comment") {
        c if !c.is_empty() => c,
        _ => format!(
            "Exported from {}{} with mzLab",
            if file.is_empty() {
                "an mzML file"
            } else {
                file.as_str()
            },
            if s.has_sid {
                format!(", scan {}", s.sid)
            } else {
                String::new()
            }
        ),
    };
    let inchi = g("inchi");
    let cls = g("cls");
    let mut l = vec![
        format!("ACCESSION: {acc}"),
        format!("RECORD_TITLE: {name}; {itype}; MS2{ce_part}; {prec_type}"),
        format!("DATE: {date}"),
        format!("AUTHORS: {}", g("authors")),
        format!("LICENSE: {license}"),
        format!("COMMENT: {comment}"),
        format!("CH$NAME: {name}"),
        format!(
            "CH$COMPOUND_CLASS: {}",
            if cls.is_empty() { "N/A" } else { &cls }
        ),
        format!("CH$FORMULA: {formula}"),
        format!("CH$EXACT_MASS: {}", fixed(mass.unwrap_or(0.0), 6)),
        format!("CH$SMILES: {smiles}"),
        format!(
            "CH$IUPAC: {}",
            if inchi.is_empty() { "N/A" } else { &inchi }
        ),
        format!("CH$LINK: INCHIKEY {}", g("inchikey")),
        format!("AC$INSTRUMENT: {}", g("instrument")),
        format!("AC$INSTRUMENT_TYPE: {itype}"),
        "AC$MASS_SPECTROMETRY: MS_TYPE MS2".to_string(),
        format!(
            "AC$MASS_SPECTROMETRY: ION_MODE {}",
            if s.polarity < 0 {
                "NEGATIVE"
            } else {
                "POSITIVE"
            }
        ),
    ];
    let ion = ion_source(&itype).unwrap_or("ESI"); // `check` has refused any other type
    acquisition(&mut l, s, &pk, (&prec_type, ce.as_deref(), ion));
    l.join("\n") + "\n"
}

pub(crate) fn record(p: &Value, spectra: &[Spec]) -> Written {
    let mut w = Written {
        text: None,
        errors: Vec::new(),
        warnings: Vec::new(),
        adduct: None,
        n: 0,
    };
    let [s] = spectra else {
        w.errors.push(err("err.export.one"));
        return w;
    };
    if p.get("lr").and_then(Value::bool).unwrap_or(false) {
        w.errors.push(err("err.export.lr"));
        return w;
    }
    check(p, s, &mut w);
    if w.errors.is_empty() {
        w.text = Some(body(p, s));
        w.n = 1;
    }
    w
}

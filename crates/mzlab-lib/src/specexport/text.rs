//! The MGF, MSP and SIRIUS `.ms` writers of `spectrum-export/1`. Numbers are written with `specwrite::fixed` (the `toFixed` of the pages these files came from).

use super::{adduct_for, js_num, pstr, Note, Spec, Written};
use mzlab_core::json::Value;
use mzlab_core::specwrite::{
    fixed, intensity_decimals, is_multiply_charged, sirius_compound, Ms2Block, SiriusCompound,
    SIRIUS_HEADER,
};

/// Collapses a line break run to one space and trims, so a value never breaks a line of the file.
pub(crate) fn one(s: &str) -> String {
    let mut o = String::new();
    let mut gap = false;
    for c in s.chars() {
        if c == '\r' || c == '\n' {
            gap = true;
        } else {
            if gap {
                o.push(' ');
                gap = false;
            }
            o.push(c);
        }
    }
    if gap {
        o.push(' ');
    }
    o.trim().to_string()
}

fn peak_lines(l: &mut Vec<String>, s: &Spec) {
    let d = intensity_decimals(s.peaks.iter().map(|x| x.1));
    for (m, y) in &s.peaks {
        l.push(format!("{} {}", fixed(*m, 5), fixed(*y, d)));
    }
}

/// The blocks joined by an empty line, a final newline when there is any block.
fn join(blocks: &[String]) -> String {
    if blocks.is_empty() {
        String::new()
    } else {
        blocks.join("\n\n") + "\n"
    }
}

fn ion_mode(s: &Spec) -> &'static str {
    if s.polarity >= 0 {
        "Positive"
    } else {
        "Negative"
    }
}

pub(crate) fn done(
    text: String,
    n: usize,
    warnings: Vec<Note>,
    adduct: Option<(String, &'static str)>,
) -> Written {
    Written {
        text: Some(text),
        errors: Vec::new(),
        warnings,
        adduct,
        n,
    }
}

fn lr(p: &Value) -> bool {
    p.get("lr").and_then(Value::bool).unwrap_or(false)
}

pub(crate) fn mgf(p: &Value, spectra: &[Spec]) -> Written {
    let low = lr(p);
    let default = p
        .get("adduct")
        .and_then(Value::str)
        .filter(|a| !a.trim().is_empty());
    let (mut blocks, mut adduct) = (Vec::new(), None);
    for s in spectra {
        // an unknown time is left out: written as 0 it would be read as a real one
        let at =
            s.rt.map_or(String::new(), |rt| format!(" rt={}", fixed(rt, 4)));
        let mut title = format!("scan={}{at} file={}", s.sid, s.file);
        if !low && !s.title_extra.is_empty() {
            title.push(' ');
            title.push_str(&s.title_extra);
        }
        let mut l = vec!["BEGIN IONS".to_string(), format!("TITLE={title}")];
        if let Some(rt) = s.rt {
            l.push(format!("RTINSECONDS={}", fixed(rt * 60.0, 2)));
        }
        if let Some(m) = s.prec {
            l.push(format!("PEPMASS={}", js_num(m)));
        }
        l.push(format!(
            "CHARGE={}{}",
            s.charge,
            if s.polarity >= 0 { "+" } else { "-" }
        ));
        // mzmine and GNPS take the polarity from this field, not from the sign of the charge
        l.push(format!("IONMODE={}", ion_mode(s)));
        // the adduct is written only when the caller chose it: the format has no field the file needs an assumed one for
        if let Some(a) = s.adduct.as_deref().or(default) {
            l.push(format!("ADDUCT={}", a.trim()));
            adduct = Some((a.trim().to_string(), "user"));
        }
        peak_lines(&mut l, s);
        l.push("END IONS".into());
        blocks.push(l.join("\n"));
    }
    done(join(&blocks), blocks.len(), Vec::new(), adduct)
}

/// The compound fields of an MSP record, by parameter name.
const COMPOUND: [(&str, &str); 3] = [
    ("formula", "FORMULA"),
    ("inchikey", "INCHIKEY"),
    ("smiles", "SMILES"),
];

/// A parameter as one line of text, `None` when it is missing or empty.
pub(crate) fn given(p: &Value, key: &str) -> Option<String> {
    Some(one(&pstr(p, key))).filter(|v| !v.is_empty())
}

pub(crate) fn msp(p: &Value, spectra: &[Spec]) -> Written {
    let low = lr(p);
    let default = p
        .get("adduct")
        .and_then(Value::str)
        .filter(|a| !a.trim().is_empty());
    let (mut blocks, mut warnings, mut adduct) = (Vec::new(), Vec::new(), None);
    for s in spectra {
        let mut name = format!("{}_scan_{}", s.file, s.sid);
        if !low && !s.name_extra.is_empty() {
            name.push('_');
            name.push_str(&s.name_extra);
        }
        // a library is searched by the names of its records: the one given with the parameters comes first
        let mut l = vec![format!("NAME: {}", given(p, "name").unwrap_or(name))];
        for (key, field) in COMPOUND {
            if let Some(v) = given(p, key) {
                l.push(format!("{field}: {v}"));
            }
        }
        if let Some(m) = s.prec {
            l.push(format!("PRECURSORMZ: {}", js_num(m)));
        }
        let mut w = Vec::new();
        // no ion is assumed for a scan with no precursor or of electron ionisation: `[M+H]+` there would be false
        let stated = s.adduct.is_some() || default.is_some();
        let a = (stated || (s.prec.is_some() && !s.ei)).then(|| adduct_for(s, default, &mut w));
        if let Some((name, _)) = &a {
            l.push(format!("PRECURSORTYPE: {name}"));
        }
        if s.ei {
            l.push("IONIZATION: EI".into());
        }
        l.push(format!("IONMODE: {}", ion_mode(s)));
        if let Some(rt) = s.rt {
            l.push(format!("RETENTIONTIME: {}", fixed(rt, 4)));
        }
        if a.as_ref().is_some_and(|x| x.1 == "assumed") {
            l.push("Comment: PRECURSORTYPE assumed from the polarity".into());
        }
        l.push(format!("Num Peaks: {}", s.peaks.len()));
        peak_lines(&mut l, s);
        blocks.push(l.join("\n"));
        if warnings.is_empty() {
            warnings = w;
        }
        adduct = a.or(adduct);
    }
    // the empty line closes the last record: readers such as mzmine keep a record only when they meet it
    let mut text = join(&blocks);
    if !text.is_empty() {
        text.push('\n');
    }
    done(text, blocks.len(), warnings, adduct)
}

/// The notice of the multiply charged ions of a `.ms` file, which `specwrite` writes as comments.
pub(crate) fn charge_note(unread: usize) -> Option<Note> {
    (unread > 0).then(|| Note("warn.export.siriusCharge", vec![("n", unread.to_string())]))
}

pub(crate) fn sirius(p: &Value, spectra: &[Spec]) -> Written {
    let default = p
        .get("adduct")
        .and_then(Value::str)
        .filter(|a| !a.trim().is_empty());
    // a name and a formula given once with the parameters are the default of every spectrum that has none of its own
    let (fallback_name, fallback_formula) = (pstr(p, "name"), pstr(p, "formula"));
    let mut out = format!("{SIRIUS_HEADER}\n");
    let (mut warnings, mut adduct, mut n, mut skipped, mut unread) = (Vec::new(), None, 0, 0, 0);
    for s in spectra {
        let ms2: Vec<(f64, f64)> = s.peaks.iter().copied().filter(|x| x.1 > 0.0).collect();
        let mass = s.prec.unwrap_or(0.0);
        if ms2.is_empty() || mass.is_nan() || mass <= 0.0 {
            skipped += 1;
            continue;
        }
        let ms1: Vec<(f64, f64)> = s.ms1.iter().copied().filter(|x| x.1 > 0.0).collect();
        let mut w = Vec::new();
        let a = adduct_for(s, default, &mut w);
        let name = one(&s.name)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("_");
        let name = if name.is_empty() {
            one(&fallback_name)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("_")
        } else {
            name
        };
        let name = if name.is_empty() {
            "unknown".to_string()
        } else {
            name
        };
        if a.1 == "assumed" {
            out.push_str(&format!(
                "# ionization of {name} assumed from the polarity: {}\n",
                a.0
            ));
            if warnings.is_empty() {
                warnings = w;
            }
        }
        let ce = s.ce.map(js_num);
        let formula = one(if s.formula.is_empty() {
            &fallback_formula
        } else {
            &s.formula
        });
        let block = [Ms2Block {
            collision: ce.as_deref(),
            peaks: &ms2,
        }];
        sirius_compound(
            &mut out,
            &SiriusCompound {
                name: &name,
                mass,
                ion: &a.0,
                formula: (!formula.is_empty()).then_some(formula.as_str()),
                rt_min: s.rt,
                ms1: &ms1,
                ms2: &block,
            },
        );
        unread += usize::from(is_multiply_charged(&a.0));
        adduct = Some(a);
        n += 1;
    }
    warnings.extend(charge_note(unread));
    if skipped > 0 {
        warnings.push(Note(
            "warn.export.skipped",
            vec![("n", skipped.to_string())],
        ));
    }
    done(out, n, warnings, adduct)
}

pub(crate) fn pick(p: &Value, k: &str) -> String {
    one(&pstr(p, k))
}

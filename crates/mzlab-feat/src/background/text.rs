//! `background/1` (`docs/schemi/background-1.json`): the parameters used, the counts and one entry per row that matches a listed ion. A row that matches
//! nothing is not listed (its `id` is absent); every automatic choice is in `choices`.

use super::constant::{MAX_CV, MIN_FILES, MIN_ROWS, MIN_SERIES_CV};
use super::{Hit, Params};
use crate::aligned::Aligned;
use mzlab_core::json::{round, Out};

pub const SCHEMA: &str = "background/1";

/// What the run says about its inputs besides the rows.
pub struct Notes {
    pub has_blank: bool,
    /// There is no blank and the series varies enough to judge the rows constant across the files.
    pub constant: bool,
    /// The run was given the identities of the rows (`annot/1`).
    pub levels: bool,
    /// Table columns the `samples/1` document does not know: they are neither blank nor sample.
    pub unmatched: usize,
    /// Table columns matched by name although the samples give another SHA-256.
    pub by_name: usize,
    /// Chosen lists left out because they are not background lists.
    pub skipped: Vec<String>,
    /// The run was given library hits: the rows carry the spectrum evidence.
    pub ms2: bool,
    /// The run was given MS2 spectra: the rows carry the published fragments seen.
    pub spectra: bool,
}

/// Every automatic choice of the run, in words.
fn choices(p: &Params, unit: bool, table_pol: Option<i8>, notes: &Notes) -> Vec<String> {
    let mut choices = vec![if unit {
        "unit resolution: an m/z hit alone gives no verdict; a blank fold or a series of at least min_series members does"
    } else {
        "high resolution: an m/z hit is a possible background ion; a blank fold below blank_fold or a series of at least min_series members raises it"
    }
    .to_string()];
    choices.push(match (p.polarity, table_pol) {
        (0, None) => "polarity not known: both polarities of the lists are searched".into(),
        (0, Some(s)) => format!("polarity {s:+} read from the table"),
        (s, _) => format!("polarity {s:+} from the parameter"),
    });
    choices.push(if notes.has_blank {
        "blank files found: the blank fold is judged on every matched row that is in the blanks"
            .into()
    } else {
        "no blank files: the blank fold is not judged".into()
    });
    if !notes.has_blank && !unit {
        choices.push(if notes.constant {
            format!("no blank files and a series that varies (median CV of the rows at least {MIN_SERIES_CV} %): a matched row with an area constant across the files (CV at most {MAX_CV} %) counts as one that fails the blank fold")
        } else {
            format!("constant across the files is not judged: it needs {MIN_FILES} sample files, {MIN_ROWS} rows measured in all of them and a median CV of at least {MIN_SERIES_CV} %")
        });
    }
    if notes.unmatched > 0 {
        choices.push(format!(
            "{} table file(s) are not in the samples document: they are neither blank nor sample",
            notes.unmatched
        ));
    }
    if notes.by_name > 0 {
        choices.push(format!(
            "{} table file(s) matched by name: their SHA-256 is not in the samples document (a converted copy, or a file that was replaced)",
            notes.by_name
        ));
    }
    if !notes.skipped.is_empty() {
        choices.push(format!(
            "list(s) {} left out: marked as not background (a residue to look for, not a background ion)",
            notes.skipped.join(", ")
        ));
    }
    if notes.ms2 {
        choices.push(format!(
            "library hits given: a matched row whose best hit is in the contaminant set and has an entropy of at least {} and {} shared peaks is mass+spectrum; a hit under the cut leaves the level and shows its numbers; a hit outside the set is shown as the identity of the row",
            p.ms2_entropy, p.ms2_peaks
        ));
    }
    if notes.spectra {
        choices.push("MS2 spectra given: a row whose ion has published fragments says how many its spectrum shows; they never raise the level, and a spectrum with none of them takes back a series or constant-area level".into());
    }
    choices.push("no row is removed or renamed; a row that matches nothing is not listed".into());
    choices.push(if notes.levels {
        "identities given (annot/1): a named row of level 1 to 3 shows both names; for level 1 or 2 a series or a constant area does not raise the tag".into()
    } else {
        "identities are not consulted".into()
    });
    choices
}

#[allow(clippy::too_many_arguments)]
pub fn to_json(
    t: &Aligned,
    p: &Params,
    unit: bool,
    table_pol: Option<i8>,
    notes: &Notes,
    n_ions: usize,
    hits: &[Hit],
) -> String {
    let mut o = Out(String::new());
    o.raw("{\"schema\":").str(SCHEMA);
    o.raw(",\"params\":{\"ppm\":").num(p.ppm);
    o.raw(",\"da\":").num(p.da);
    o.raw(",\"polarity\":").int(i64::from(p.polarity));
    o.raw(",\"blank_fold\":").num(p.blank_fold);
    o.raw(",\"min_series\":").int(p.min_series as i64);
    if notes.ms2 {
        o.raw(",\"ms2_entropy\":").num(p.ms2_entropy);
        o.raw(",\"ms2_peaks\":").int(p.ms2_peaks as i64);
    }
    o.raw(",\"lists\":[");
    for (k, l) in p.lists.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(l);
    }
    o.raw("]},\"resolution\":")
        .str(if unit { "unit" } else { "high" });
    o.raw(",\"table_polarity\":")
        .int(i64::from(table_pol.unwrap_or(0)));
    o.raw(",\"blank_files\":")
        .raw(if notes.has_blank { "true" } else { "false" });
    o.raw(",\"summary\":{\"rows\":").int(t.len() as i64);
    o.raw(",\"ions\":").int(n_ions as i64);
    o.raw(",\"matched\":").int(hits.len() as i64);
    let levels: &[&str] = if notes.ms2 {
        &["mass", "mass+blank", "mass+series", "mass+spectrum"]
    } else {
        &["mass", "mass+blank", "mass+series"]
    };
    for &level in levels {
        let n = hits.iter().filter(|h| h.level == level).count();
        o.raw(",").str(level).raw(":").int(n as i64);
    }
    o.raw(",\"no_verdict\":")
        .int(hits.iter().filter(|h| h.level.is_empty()).count() as i64);
    o.raw("},\"choices\":[");
    let choices = choices(p, unit, table_pol, notes);
    for (k, c) in choices.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(c);
    }
    o.raw("],\"rows\":[");
    for (k, h) in hits.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        o.raw("{\"id\":").int(i64::from(t.id(h.row)));
        o.raw(",\"mz\":").num(round(t.mz[h.row], 5));
        o.raw(",\"rt\":").num(round(t.rt[h.row], 4));
        o.raw(",\"bg_class\":").str(h.ion.class);
        o.raw(",\"bg_ion\":")
            .str(&format!("{} {}", h.ion.name, h.ion.adduct));
        o.raw(",\"bg_list\":").str(h.ion.list);
        o.raw(",\"bg_ppm\":").num(round(h.ppm, 3));
        o.raw(",\"bg_da\":").num(round(h.da, 5));
        o.raw(",\"bg_level\":").str(h.level);
        o.raw(",\"bg_reason\":").str(&h.reason);
        if h.ion.predicted {
            o.raw(",\"bg_predicted\":true");
        }
        if let Some(i) = &h.identity {
            o.raw(",\"bg_identity\":").str(&i.name);
            o.raw(",\"bg_identity_level\":").str(&i.level);
        }
        if let Some(e) = &h.ms2 {
            e.write(&mut o);
        }
        if let Some(f) = &h.fragments {
            f.write(&mut o);
        }
        o.raw("}");
    }
    o.raw("]}");
    o.0
}

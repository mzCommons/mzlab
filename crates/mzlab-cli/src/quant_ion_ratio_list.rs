//! `mzlab-cli quant ion-ratio --targets`: the ion ratios of a target list (SIM ions, or ions extracted from full scans), whose `compound` column says which
//! ions belong together. The peaks and the judgement are those of `quant targets` (`mzlab_feat::quant_targets`); this writes them as `ion-ratio/1`.

use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_core::ion_judge::TOL_2021_808;
use mzlab_core::json::{round, Out};
use mzlab_feat::legacy::lr::mrm::RATIO_TOL;
use mzlab_feat::quant_targets::IonRatio;

use crate::quant_ion_ratio_cmd::shown;

/// `true`, `false` or `null`.
fn word(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    }
}

/// The comma before every item but the first.
fn sep(k: usize) -> &'static str {
    if k > 0 {
        ","
    } else {
        ""
    }
}

/// `"ions"`, `"ratio_ref"` and `"ratio_tol_eu"`: per qualifier its compound and quantifier, the median of the standards and the band of its intensity.
fn qualifiers(o: &mut Out, all: &[IonRatio], n: usize) {
    o.raw("{\"ions\":[");
    for (k, r) in all[..n].iter().enumerate() {
        o.raw(sep(k)).raw("{\"id\":").str(&r.qualifier.id);
        o.raw(",\"compound\":").str(&r.qualifier.compound);
        o.raw(",\"mz\":").num(r.qualifier.mz);
        o.raw(",\"quantifier\":").str(&r.quantifier.id);
        o.raw(",\"quantifier_mz\":").num(r.quantifier.mz).raw("}");
    }
    // a file without the ratio does not carry the reference: any file that has it gives the one of the list
    let known = |k: usize| {
        let judged = all.iter().skip(k).step_by(n).map(|r| r.judged);
        judged.into_iter().find(|j| j.reference.is_some())
    };
    o.raw("],\"ratio_ref\":{");
    for (k, r) in all[..n].iter().enumerate() {
        let v = known(k).and_then(|j| j.reference).map(|v| round(v, 4));
        o.raw(sep(k)).str(&r.qualifier.id).raw(":").opt(v);
    }
    o.raw("},\"ratio_tol\":").num(RATIO_TOL);
    o.raw(",\"ratio_tol_eu\":{");
    for (k, r) in all[..n].iter().enumerate() {
        let v = known(k).and_then(|j| j.tol);
        o.raw(sep(k)).str(&r.qualifier.id).raw(":").opt(v);
    }
    o.raw("},\"ratio_tol_40\":").num(TOL_2021_808);
}

/// The table of the engine for a list: the qualifiers, then per file the ratios and the three verdicts of each, on the unrounded ratio.
fn table(all: &[IonRatio], names: &[String], standard: &[bool]) -> String {
    let n = all.len() / names.len();
    let mut o = Out::default();
    qualifiers(&mut o, all, n);
    o.raw(",\"rows\":[");
    for (f, name) in names.iter().enumerate() {
        let of_file = &all[f * n..(f + 1) * n];
        o.raw(sep(f)).raw("{\"file\":").str(name);
        let kind = if standard[f] { "standard" } else { "sample" };
        o.raw(",\"type\":").str(kind).raw(",\"ratios\":{");
        for (k, r) in of_file.iter().enumerate() {
            let v = r.judged.ratio.map(|v| round(v, 4));
            o.raw(sep(k)).str(&r.qualifier.id).raw(":").opt(v);
        }
        o.raw("},\"ratio_ok_each\":{");
        for (k, r) in of_file.iter().enumerate() {
            let j = r.judged;
            let fixed = (j.ratio.zip(j.reference)).map(|(v, m)| (v - m).abs() / m <= RATIO_TOL);
            o.raw(sep(k)).str(&r.qualifier.id);
            o.raw(":{\"fixed\":").raw(word(fixed));
            o.raw(",\"eu\":").raw(word(j.pass));
            o.raw(",\"eu40\":").raw(word(j.pass40)).raw("}");
        }
        o.raw("}}");
    }
    o.raw("]}");
    o.0
}

/// The table of the files `paths` for the list `targets`, `None` when no row of the list is an ion of a compound.
pub(crate) fn analyse(
    targets: &str,
    paths: &[String],
    standard: &[bool],
) -> Result<Option<String>> {
    for p in paths {
        if !Path::new(p).exists() {
            return Err(Error::new("err.session.fileNotFound").with("name", p));
        }
        if let Some(n) = crate::sample_select::several(Path::new(p)) {
            let why = format!("{} holds {n} samples: --standards cannot name one of them. Convert it first with file convert, one mzML per sample", shown(paths, p));
            return Err(Error::new("err.cli.usage").with("message", why));
        }
    }
    let run = crate::quant_targets_cmd::ion_ratios(targets, paths, standard.to_vec())?;
    let names: Vec<String> = paths.iter().map(|p| shown(paths, p)).collect();
    Ok(run.map(|out| table(&out.ion_ratios(), &names, standard)))
}

//! The JSON face of the matcher for the `.wasm` of the site: parameters in as JSON, errors out as `{error_key, params}` texts; the same `match_text` the CLI calls.

use super::set::Libs;
use super::{evidence as ev, ion::Ion, match_text_set, rival, scope, Cand, Fdr, MatchJob, Named};
use crate::decoy::quantize;
use crate::evidence_scope::Scope;
use crate::search::Tol;
use crate::spec::Spectrum;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out, Value};

/// The parameters of the step as the object the page sends (the parameters merged with the defaults of the descriptor); anything but an object is no parameter.
pub fn params_of_json(text: &str) -> Result<Vec<(String, Value)>> {
    match mzlab_core::json::parse(text.as_bytes())? {
        Value::Obj(o) => Ok(o),
        _ => Ok(Vec::new()),
    }
}

/// `{"error_key":..,"params":{..}}`, the text every `.wasm` of the site gives an error in.
pub fn error_json(e: &Error) -> String {
    let mut o = Out::default();
    o.raw("{\"error_key\":").str(e.key).raw(",\"params\":{");
    for (i, (k, v)) in e.params.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(k).raw(":").str(v);
    }
    o.raw("}}");
    o.0
}

/// `match_text` for the browser: the parameters as JSON, the error as the JSON of `error_json`. An empty `algorithm` is the default one of the step.
pub fn match_json(
    step: &str,
    algorithm: &str,
    params_json: &str,
    query: Named,
    library: Named,
) -> std::result::Result<String, String> {
    match_json_set(step, algorithm, params_json, query, &[library])
}

/// `match_json` against several libraries (`table.match`).
pub fn match_json_set(
    step: &str,
    algorithm: &str,
    params_json: &str,
    query: Named,
    libraries: &[Named],
) -> std::result::Result<String, String> {
    let params = params_of_json(params_json).map_err(|e| error_json(&e))?;
    let job = MatchJob {
        step,
        algorithm: Some(algorithm).filter(|a| !a.is_empty()),
        params: &params,
    };
    match_text_set(&job, query, libraries).map_err(|e| error_json(&e))
}

/// Serializes one candidate hit to JSON (`candidates/1` schema).
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_cand(
    o: &mut Out,
    libs: &Libs,
    (qid, spectrum, chains): (&str, Option<&Spectrum>, bool),
    (alg, tol): (&str, Tol),
    c: &Cand,
    fdr: Option<&Fdr>,
    rt_delta: Option<f64>,
    ion: Option<&Ion>,
) -> Result<()> {
    let lib = libs.lib(c.lib);
    let m = lib
        .meta(c.index)
        .map_err(|_| Error::new("err.flow.match.library"))?;
    let r = |v: f64| round(v, 6);
    let peaks = lib
        .peaks(c.index)
        .map_err(|_| Error::new("err.flow.match.library"))?
        .0
        .len();
    o.raw("{\"query\":").str(qid);
    // the scans of the query and the ion of the entry, so that a match can be checked on the raw file
    if let Some(s) = spectrum {
        o.raw(",\"spectrum\":{\"ref\":").str(&s.meta.name);
        o.raw(",\"mz\":").num(round(s.prec, 5));
        o.raw(",\"adduct\":").str(&m.adduct).raw("}");
    }
    o.raw(",\"id\":").str(&m.accession);
    o.raw(",\"name\":").str(&m.name);
    o.raw(",\"inchikey\":").str(&m.inchikey);
    o.raw(",\"smiles\":").str(&m.smiles);
    o.raw(",\"formula\":").str(&m.formula);
    o.raw(",\"score\":").num(r(c.score));
    if let Some(t) = &c.terms {
        o.raw(",\"score_terms\":");
        t.write(o);
    }
    o.raw(",\"shared\":").int(c.shared as i64);
    o.raw(",\"library_peaks\":").int(peaks as i64);
    o.raw(",\"explained\":").rounded(&c.explained, 4);
    if let Some(x) = c.explained_share {
        o.raw(",\"explained_share\":").num(round(x, 4));
    }
    if let Some(x) = c.entropy_denoised {
        o.raw(",\"entropy_denoised\":").num(r(x));
    }
    if let Some(x) = c.measured {
        o.raw(",\"score_measured\":").num(r(x));
    }
    if let Some(m) = &c.matched {
        ev::write(o, m);
    }
    if chains {
        o.raw(",\"chains_proven\":true");
    }
    o.raw(",\"mass_ppm\":").num(round(c.mass_ppm, 3));
    o.raw(",\"precursor_delta\":").num(round(c.delta, 4));
    write_tail(o, (libs, alg, &m, c), tol, (rt_delta, ion, fdr));
    o.raw("}");
    Ok(())
}

/// Writes the remaining optional metadata, additive reference/evidence_scope, rival, and decoy FDR fields.
fn write_tail(
    o: &mut Out,
    (libs, alg, m, c): (&Libs, &str, &crate::spec::Meta, &Cand),
    tol: Tol,
    (rt_delta, ion, fdr): (Option<f64>, Option<&Ion>, Option<&Fdr>),
) {
    match &c.delta_formula {
        Some(df) => {
            o.raw(",\"delta_formula\":").str(&df.formula);
            o.raw(",\"delta_formula_err_mda\":")
                .num(round(df.err_mda, 3));
        }
        None => {
            o.raw(",\"delta_formula\":null,\"delta_formula_err_mda\":null");
        }
    }
    if let Some(d) = rt_delta {
        o.raw(",\"rt_delta_min\":").num(round(d, 3));
    }
    o.raw(",\"source\":\"library\",\"algorithm\":").str(alg);
    let kind = libs.lib(c.lib).info().kind;
    scope::write(
        o,
        m,
        Scope::ms2(&m.name, &m.inchikey, c.delta != 0.0, kind, tol),
    );
    // with several libraries: the file of the candidate and the other files that hold the same spectrum
    if libs.many() {
        o.raw(",\"library_file\":").str(libs.name(c.lib));
        o.raw(",\"also_in\":[");
        for (i, n) in libs.also_in(c).iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(n);
        }
        o.raw("]");
    }
    if let Some(i) = ion {
        i.write(o, &m.adduct);
    }
    rival::write(o, &c.rival);
    write_fdr(o, c, fdr);
}

/// Only the best target of the query carries a q-value (the score the decoys were counted on).
fn write_fdr(o: &mut Out, c: &Cand, fdr: Option<&Fdr>) {
    let quoted = |v: f64| round(v, 6);
    if let Some(f) = fdr {
        if f.best.index.is_some() && quantize(c.score) == f.best.target {
            o.raw(",\"decoy_q\":").num(quoted(f.fdr.q_value as f64));
            o.raw(",\"decoy_targets_ge\":")
                .int(f.fdr.n_target_ge as i64);
            o.raw(",\"decoy_ge\":").int(f.fdr.n_decoy_ge as i64);
            o.raw(",\"best_decoy\":").num(quoted(f.best.decoy as f64));
        } else {
            o.raw(",\"decoy_q\":null");
        }
    }
}

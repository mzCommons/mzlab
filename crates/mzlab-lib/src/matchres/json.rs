//! `libmatch/1` as JSON text with a fixed field order (docs/schemi/libmatch-1.json).

mod envelope;
use super::*;
use envelope::envelope_json;
use std::fmt::Write;

impl MatchResult {
    /// The result as `libmatch/1` JSON.
    pub fn to_json(&self) -> String {
        let mut o = String::from("{");
        field(&mut o, "schema");
        text(&mut o, "libmatch/1");
        field(&mut o, "hr");
        o.push_str(if self.hr { "true" } else { "false" });
        field(&mut o, "mask");
        let _ = write!(o, "{}", self.mask);
        field(&mut o, "top_compounds");
        let _ = write!(o, "{}", self.top_compounds);
        libraries_json(&mut o, &self.libraries);
        skipped_json(&mut o, &self.skipped);
        field(&mut o, "compounds");
        o.push('[');
        for (i, c) in self.compounds.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push('{');
            field(&mut o, "inchikey14");
            text(&mut o, &c.inchikey14);
            field(&mut o, "name");
            text(&mut o, &c.name);
            field(&mut o, "formula");
            text(&mut o, &c.formula);
            field(&mut o, "smiles");
            text(&mut o, &c.smiles);
            field(&mut o, "badge");
            text(&mut o, c.badge.as_str());
            field(&mut o, "experimental");
            o.push_str(if c.experimental { "true" } else { "false" });
            field(&mut o, "confidence");
            o.push_str("null");
            o.push_str(&super::contam::json(&c.contaminant));
            field(&mut o, "spectra");
            o.push('[');
            for (j, m) in c.spectra.iter().enumerate() {
                if j > 0 {
                    o.push(',');
                }
                spectrum(&mut o, m);
            }
            o.push(']');
            envelope_json(&mut o, c, self.hr);
            o.push('}');
        }
        o.push(']');
        o.push_str(&super::polymer::json(&self.polymer));
        o.push_str(&super::compare::json(&self.compare));
        o.push_str(&super::flags::json(&self.flags));
        if let Some(i) = &self.isotopes {
            field(&mut o, "isotopes");
            o.push('{');
            int(&mut o, "isolated", i.isolated);
            int(&mut o, "monoisotopic", i.mono);
            flt(&mut o, "joined", i.joined);
            o.push('}');
        }
        field(&mut o, "query");
        o.push('{');
        floats(&mut o, "mz", &self.query_mz);
        floats(&mut o, "it", &self.query_it);
        o.push_str("}}");
        o
    }
}

/// `"libraries":[…]`: the libraries of the search with what each states about itself.
fn libraries_json(o: &mut String, libraries: &[LibRef]) {
    field(o, "libraries");
    o.push('[');
    for (i, l) in libraries.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push('{');
        field(o, "index");
        let _ = write!(o, "{}", l.index);
        field(o, "name");
        text(o, &l.name);
        field(o, "kind");
        text(o, l.kind);
        field(o, "source");
        text(o, &l.source);
        field(o, "version");
        text(o, &l.version);
        field(o, "sha256");
        text(o, &l.sha256);
        field(o, "chrom");
        text(o, &l.chrom);
        field(o, "rt_hint");
        text(o, l.rt_hint);
        o.push('}');
    }
    o.push(']');
}

/// `"skipped":{"libraries":[…],"entries":n}`: what a damaged file made the search leave out.
fn skipped_json(o: &mut String, sk: &Skipped) {
    field(o, "skipped");
    o.push('{');
    field(o, "libraries");
    o.push('[');
    for (i, k) in sk.libraries.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        let _ = write!(o, "{k}");
    }
    o.push(']');
    int(o, "entries", sk.entries);
    o.push('}');
}

fn num(o: &mut String, v: f64) {
    match serde_json::Number::from_f64(v) {
        Some(n) => o.push_str(&n.to_string()),
        None => o.push_str("null"),
    }
}

fn text(o: &mut String, s: &str) {
    o.push_str(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()));
}

fn field(o: &mut String, name: &str) {
    if !(o.ends_with("{") || o.ends_with("[")) {
        o.push(',');
    }
    let _ = write!(o, "\"{name}\":");
}

fn int(o: &mut String, name: &str, v: impl std::fmt::Display) {
    field(o, name);
    let _ = write!(o, "{v}");
}

fn flt(o: &mut String, name: &str, v: f64) {
    field(o, name);
    num(o, v);
}

fn opt(o: &mut String, name: &str, v: Option<f64>) {
    field(o, name);
    match v {
        Some(d) => num(o, d),
        None => o.push_str("null"),
    }
}

fn txt(o: &mut String, name: &str, v: &str) {
    field(o, name);
    text(o, v);
}

fn floats(o: &mut String, name: &str, v: &[f64]) {
    field(o, name);
    o.push('[');
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        num(o, *x);
    }
    o.push(']');
}

fn pairs(o: &mut String, pairs: &[PeakPair]) {
    field(o, "pairs");
    o.push('[');
    for (i, p) in pairs.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push('{');
        flt(o, "query_mz", p.query_mz);
        flt(o, "library_mz", p.library_mz);
        txt(o, "kind", p.kind.as_str());
        opt(o, "frag_df", p.frag_df);
        o.push('}');
    }
    o.push(']');
}

fn fragment_evidence(o: &mut String, e: &FragmentEvidence) {
    field(o, "fragment_evidence");
    o.push('{');
    int(o, "library_polarity", e.library_polarity);
    for (key, indices) in [
        ("supporting_pairs", &e.supporting_pairs),
        ("contradictory_absent", &e.contradictory_absent),
    ] {
        field(o, key);
        o.push('[');
        for (i, index) in indices.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            let _ = write!(o, "{index}");
        }
        o.push(']');
    }
    if !e.chains.is_empty() {
        field(o, "chains");
        o.push('[');
        for (i, c) in e.chains.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push('{');
            txt(o, "chain", &c.chain);
            flt(o, "mz", c.mz);
            let _ = write!(
                o,
                ",\"in_query\":{},\"in_library\":{}",
                c.in_query, c.in_library
            );
            o.push('}');
        }
        o.push(']');
    }
    o.push('}');
}

fn spectrum(o: &mut String, m: &SpectrumMatch) {
    o.push('{');
    int(o, "library", m.lib);
    int(o, "index", m.index);
    txt(o, "accession", &m.accession);
    txt(o, "inchikey", &m.inchikey);
    txt(o, "name", &m.name);
    txt(o, "smiles", &m.smiles);
    field(o, "evidence_scope");
    o.push('{');
    txt(o, "supported_resolution", m.scope.resolution);
    txt(o, "stereochemistry", crate::evidence_scope::STEREO);
    txt(o, "basis", m.scope.basis);
    o.push('}');
    flt(o, "score", m.score);
    if let Some(delta) = m.ccs_delta_pct {
        flt(o, "ccs_delta_pct", delta);
    }
    txt(o, "score_kind", m.score_kind);
    flt(o, "reverse", m.reverse);
    flt(o, "explained", m.explained);
    int(o, "matched", m.matched);
    int(o, "of", m.of);
    int(o, "direct", m.direct);
    int(o, "shifted", m.shifted);
    flt(o, "delta_ppm", m.delta_ppm);
    flt(o, "delta_mz", m.delta_mz);
    txt(o, "delta_formula", &m.delta_formula);
    txt(o, "adduct", &m.adduct);
    for (key, z) in [
        ("query_charge", m.charge.query),
        ("library_charge", m.charge.reference),
    ] {
        if let Some(z) = z {
            int(o, key, z);
        } else {
            opt(o, key, None);
        }
    }
    txt(o, "charge_check", m.charge.status());
    txt(o, "ce", &m.ce);
    txt(o, "instrument", &m.instrument);
    txt(o, "licence", &m.licence);
    int(o, "libraries", m.libs);
    flt(o, "entropy", m.entropy);
    flt(o, "cosine", m.cosine);
    opt(o, "entropy_denoised", m.entropy_denoised);
    if let Some(s) = &m.measured {
        field(o, "measured");
        o.push('{');
        opt(o, "entropy", s.entropy);
        flt(o, "cosine", s.cosine);
        opt(o, "explained", s.explained);
        int(o, "matched", s.shared);
        o.push('}');
    }
    flt(o, "library_prec", m.library_prec);
    floats(o, "library_mz", &m.library_mz);
    floats(o, "library_it", &m.library_it);
    opt(o, "drt", m.drt);
    if let Some(r) = &m.ri {
        field(o, "ri");
        o.push('{');
        opt(o, "library", r.library);
        opt(o, "delta", r.delta);
        flt(o, "spectrum_score", r.spectrum_score);
        o.push('}');
    }
    pairs(o, &m.pairs);
    if let Some(e) = &m.fragment_evidence {
        fragment_evidence(o, e);
    }
    field(o, "specific");
    match m.specific {
        Some(n) => o.push_str(&n.to_string()),
        None => o.push_str("null"),
    }
    o.push('}');
}

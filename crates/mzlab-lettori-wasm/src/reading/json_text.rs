//! The pieces of the JSON texts of the module (`session.rs`, `lib.rs`), written with `mzlab_core::json::Out`: lists of strings, rows of strings, nullable strings, the samples (a trace with its points: `mzlab_lettori::json`).
use mzlab_core::json::Out;
use mzlab_core::mzmlwrite::Header;
use mzlab_core::readers::{ChromatogramEntry, Field, Sample};

/// `[{id,name,scans}]`, shared with the `probe` answer of `lib.rs`.
pub fn samples_json(o: &mut Out, samples: &[Sample]) {
    o.raw("[");
    for (i, c) in samples.iter().enumerate() {
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .int(i64::from(c.id))
            .raw(",\"name\":")
            .str(&c.name)
            .raw(",\"scans\":")
            .int(c.scansioni as i64)
            .raw("}");
    }
    o.raw("]");
}

pub fn opt_str(o: &mut Out, v: Option<&str>) {
    match v {
        Some(t) => o.str(t),
        None => o.raw("null"),
    };
}

/// `["a","b",...]`.
pub fn strs<'a>(o: &mut Out, v: impl IntoIterator<Item = &'a str>) {
    o.raw("[");
    for (i, t) in v.into_iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(t);
    }
    o.raw("]");
}

/// `[[a,b],...]` (each row from `row`, which writes the strings of one tuple).
pub fn rows<T>(o: &mut Out, v: &[T], row: impl Fn(&T) -> Vec<&str>) {
    o.raw("[");
    for (i, t) in v.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        strs(o, row(t));
    }
    o.raw("]");
}

/// `[{name,value,unit,cv}]`.
pub fn fields_json(fields: &[Field]) -> String {
    let mut o = Out::default();
    o.raw("[");
    for (i, f) in fields.iter().enumerate() {
        o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(&f.name)
            .raw(",\"value\":")
            .str(&f.valore)
            .raw(",\"unit\":");
        opt_str(&mut o, f.unita.as_deref());
        o.raw(",\"cv\":");
        opt_str(&mut o, f.cv.as_deref());
        o.raw("}");
    }
    o.raw("]");
    o.0
}

/// `[{id,kind,unit}]`, with `terms` (`ChromTerms::json`) where the file has some.
pub fn chromatograms_json(v: &[ChromatogramEntry]) -> String {
    let mut o = Out::default();
    o.raw("[");
    for (i, x) in v.iter().enumerate() {
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .str(&x.id)
            .raw(",\"kind\":")
            .str(&format!("{:?}", x.tipo))
            .raw(",\"unit\":")
            .str(&x.unita);
        if !x.terms.is_empty() {
            x.terms.json(o.raw(",\"terms\":"));
        }
        o.raw("}");
    }
    o.raw("]");
    o.0
}

/// The `Header` of the mzML as the object the page reads (`Sessions::file_header`).
pub fn header_json(t: &Header) -> String {
    let mut o = Out::default();
    o.raw("{\"run\":").str(&t.run).raw(",\"sources\":");
    strs(&mut o, t.sources.iter().map(String::as_str));
    o.raw(",\"instrument\":");
    param_opt(&mut o, &t.instrument);
    o.raw(",\"components\":");
    rows(&mut o, &t.components, |(a, b, c)| vec![a, b, c]);
    // one component list per instrument configuration, only for a run read by more than one analyzer
    if !t.configs.is_empty() {
        o.raw(",\"configs\":[");
        for (i, c) in t.configs.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" });
            rows(&mut o, c, |(a, b, c)| vec![a, b, c]);
        }
        o.raw("]");
    }
    o.raw(",\"software\":");
    strs(&mut o, [t.software.0.as_str(), t.software.1.as_str()]);
    o.raw(",\"acquired\":");
    opt_str(&mut o, t.acquired.as_deref());
    o.raw(",\"serial\":");
    opt_str(&mut o, t.serial.as_deref());
    o.raw(",\"source_sha1\":");
    strs(&mut o, t.source_sha1.iter().map(String::as_str));
    o.raw(",\"source_cv\":");
    rows(&mut o, &t.source_cv, |(a, b)| vec![a, b]);
    o.raw(",\"sample\":");
    param_opt(&mut o, &t.sample);
    o.raw(",\"run_params\":");
    rows(&mut o, &t.run_params, |(a, b)| vec![a, b]);
    o.raw(",\"content\":");
    rows(&mut o, &t.content, |(a, b)| vec![a, b]);
    o.raw(",\"extra_software\":");
    rows(&mut o, &t.extra_software, |(a, b, c)| vec![a, b, c]);
    o.raw(",\"no_ms1\":")
        .raw(if t.no_ms1 { "true" } else { "false" });
    o.raw(",\"centroided\":")
        .raw(if t.centroided { "true" } else { "false" })
        .raw("}");
    o.0
}

/// `[a,b]` or `null`.
fn param_opt(o: &mut Out, v: &Option<(String, String)>) {
    match v {
        Some((a, b)) => strs(o, [a.as_str(), b.as_str()]),
        None => {
            o.raw("null");
        }
    }
}

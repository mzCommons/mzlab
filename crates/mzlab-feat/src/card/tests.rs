//! The page of a synthetic row: every slot in its order, the empty ones name what fills them, the charts follow the documents given, no clock, and the citation.

use super::page as page_build;
use super::*;

/// `page` with the plain version of the build (an empty display version).
fn page(
    docs: &str,
    traces: &str,
    uv: &str,
    decisions: &str,
    table: &str,
    sha: &str,
) -> Result<String> {
    page_build(docs, traces, uv, decisions, table, sha, "")
}

const SLOTS: &str = r#"{"schema":"feature-slots/1","id":7,"mz":200.1,"rt":5.4,"output":"t.mzfeat","slots":[
{"slot":"structure","state":"na","reason":"no_identity","evidence":null,"source":null,"fill":{"step":"tp.generate","command":null}},
{"slot":"xic","state":"filled","reason":null,"evidence":{"files":2,"detected":1,"filled":0,"targeted":0,"absent":1,"na":0,"rt_lo":5.3,"rt_hi":5.5},"source":{"output":"t.mzfeat","step":"features.align","files":[{"name":"a.mzML","sha256":"aa"}]},"fill":null},
{"slot":"kinetics","state":"empty","reason":null,"evidence":null,"source":null,"fill":{"step":null,"command":"mzlab-cli sample table"}},
{"slot":"ms2","state":"empty","reason":null,"evidence":null,"source":null,"fill":{"step":"features.ms2_link","command":"mzlab-cli spectrum list"}},
{"slot":"isotopes","state":"filled","reason":null,"evidence":{"iso_m1":0.12,"adduct":null,"family_size":null},"source":{"output":"t.mzfeat","step":"features.align","files":[]},"fill":null},
{"slot":"uv","state":"empty","reason":null,"evidence":null,"source":null,"fill":{"step":null,"command":"mzlab-cli table uv"}},
{"slot":"sim","state":"na","reason":"not_a_transition_table","evidence":null,"source":null,"fill":{"step":"chrom.transitions","command":null}}]}"#;
const ROW: &str = r#"{"schema":"row/2","id":7,"rt":5.4,"rt_lo":5.3,"rt_hi":5.5,"quality":{"shape":0.9,"snr":80,"fwhm":9}}"#;
const TRACES: &str = r#"{"schema":"row_traces/2","id":7,"mz":200.1,"ppm":5,"window":{"value":5,"unit":"ppm"},"xic":[{"file":"a.mzML","rt":[5.2,5.4,5.6],"y":[0,100,0]},{"file":"b.mzML","rt":[5.2,5.4,5.6],"y":[0,10,0]}],"polarity":1,"ms1":{"file":"a.mzML","rt":5.4,"mz":[200.1,201.1],"y":[100,12]},"ms2":null}"#;

fn sample(file: &str, kind: &str) -> Sample {
    Sample {
        file: file.into(),
        sha256: "ab".repeat(32),
        kind: kind.into(),
        time_min: None,
        replicate: 1,
        group: String::new(),
        conc: None,
        unit: None,
        order: 1,
        istd: false,
        note: String::new(),
        condition: String::new(),
        reinjection: false,
        sample_id: String::new(),
        series: String::new(),
        blank_kind: None,
    }
}

fn docs_text() -> String {
    docs_with("")
}

fn docs_with(change: &str) -> String {
    let s = [sample("a.mzML", "sample"), sample("b.mzML", "blank")];
    docs(
        SLOTS,
        change,
        ROW,
        "null",
        r#"{"step":"features.align@2","x":1}"#,
        &s,
    )
}

fn page_of(traces: &str) -> String {
    page(&docs_text(), traces, "", "", "t.mzfeat", "cd").unwrap()
}

#[test]
fn the_page_lists_every_slot_in_order_with_what_fills_the_empty_ones() {
    let h = page_of("");
    let at: Vec<usize> = [
        "structure",
        "xic",
        "kinetics",
        "ms2",
        "isotopes",
        "uv",
        "sim",
    ]
    .iter()
    .map(|s| h.find(&format!("data-slot=\"{s}\"")).unwrap())
    .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]));
    assert!(h.contains("Fill it with <code>mzlab-cli table uv</code>."));
    assert!(h.contains(
        "Fill it with step <code>features.ms2_link</code> or <code>mzlab-cli spectrum list</code>."
    ));
    assert!(h.contains("This table holds no identity."));
    assert!(h.contains("the .mzidx of the files were not read"));
    assert!(h.contains(&mzlab_core::cite::text()));
    assert!(h.contains("<code>features.align@2</code>"));
    assert!(h.starts_with("<!DOCTYPE html>") && h.ends_with("</html>\n"));
}

#[test]
fn traces_draw_the_xic_on_one_scale_and_the_blank_thin() {
    let h = page_of(TRACES);
    assert!(h.contains("aria-label=\"XIC of every file on one intensity scale\""));
    assert!(h.contains("stroke-width=\"0.7\"") && !h.contains("stroke-dasharray=\"6 3\""));
    assert!(h.contains("M+1/M 0.120"));
    assert!(h.contains("positive ions, MS1 at 5.40 min"));
    assert_eq!(page_of(TRACES), h);
}

#[test]
fn the_ms2_of_a_co_isolated_ion_says_so() {
    let with = |own: &str| {
        let ms2 = format!("\"ms2\":{{\"file\":\"a.mzML\",\"prec\":200.4,\"own\":{own},\"mz\":[90,120],\"y\":[5,9]}}");
        let (empty, filled) = (
            r#"{"slot":"ms2","state":"empty""#,
            r#"{"slot":"ms2","state":"filled""#,
        );
        let d = docs_text();
        assert!(d.contains(empty));
        let t = TRACES.replace("\"ms2\":null", &ms2);
        page(&d.replace(empty, filled), &t, "", "", "t.mzfeat", "cd").unwrap()
    };
    assert!(with("true").contains("positive ions, precursor 200.4000"));
    assert!(with("false").contains("positive ions, MS2 of a co-isolated ion, m/z 200.4000"));
}

#[test]
fn traces_of_another_row_and_other_documents_are_refused() {
    let other = TRACES.replace("\"id\":7", "\"id\":8");
    assert!(page(&docs_text(), &other, "", "", "", "").is_err());
    assert!(page(SLOTS, "", "", "", "", "").is_err());
}

#[test]
fn step_versions_are_read_once_each_in_order() {
    assert_eq!(
        step_versions(
            r#"{"step":"tp.suspects@1","a":"x@y","b":"features.align@2","c":"tp.suspects@1"}"#
        ),
        vec!["tp.suspects@1", "features.align@2"]
    );
}

/// A `feature-uv/1` of row 7 with a blank: the difference goes below 0, one other row inside the UV peak.
const UV: &str = r#"{"schema":"feature-uv/1","id":7,"rt_ms":5.4,"rt_uv":5.35,"delay":{"min":0.05,"source":"user"},"spectrum":{"nm":[200,250,300],"mau":[1,8,2],"rt0":5.35,"rt1":5.35,"unit":"mAU"},"diff":{"spectrum":{"nm":[200,250,300],"mau":[-0.5,6,1],"rt0":5.35,"rt1":5.35,"unit":"mAU"},"sub":{}},"lambda_max":{"nm":250,"mau":6,"basis":"difference"},"peak":{"rt_uv":5.35,"left":5.3,"right":5.45,"height":8,"snr":40},"coeluting":[{"id":9,"mz":310.2,"rt_ms":5.45}],"warnings":[]}"#;

/// The page less its UV-Vis section.
fn without_uv(h: &str) -> String {
    let a = h.find("<section data-slot=\"uv\"").unwrap();
    let z = a + h[a..].find("</section>").unwrap();
    format!("{}{}", &h[..a], &h[z..])
}

#[test]
fn a_uv_answer_fills_the_uv_slot_and_changes_nothing_else() {
    let h = page(&docs_text(), TRACES, UV, "", "t.mzfeat", "cd").unwrap();
    assert_eq!(without_uv(&h), without_uv(&page_of(TRACES)));
    assert!(h.contains(
        "<section data-slot=\"uv\" data-state=\"filled\"><h2>UV-Vis<span>✓ filled</span>"
    ));
    assert!(h.contains("λ max 250.0 nm · 6.00 mAU · difference against the blank"));
    assert!(h.contains(
        "UV time 5.350 min = MS time 5.400 − delay 0.050 min (given, <code>user</code>)"
    ));
    assert!(h.contains("UV peak 5.30–5.45 min · height 8.00 mAU · S/N 40.0"));
    assert!(h.contains("possible co-elution): #9 m/z 310.2000 at 5.45 min"));
    assert!(h.contains("aria-label=\"UV-Vis spectrum at the apex\""));
    assert!(h.contains("difference against the blank (same time, no shift, no scale)"));
    // the axis starts at the lowest point of the difference
    assert!(h.contains("text-anchor=\"end\">-0.5</text>"));
    assert!(!h.contains("Fill it with <code>mzlab-cli table uv</code>."));
}

#[test]
fn a_uv_answer_of_another_row_or_another_document_is_refused() {
    let key = |uv: &str| page(&docs_text(), "", uv, "", "", "").unwrap_err().key;
    assert_eq!(key(&UV.replace("\"id\":7", "\"id\":8")), "err.card.uv");
    assert_eq!(key(TRACES), "err.card.uv");
    assert_eq!(key("not json"), "err.card.uv");
}

/// A drawn `feature-decisions/1` of row 7 (as `chem::card_draw::drawn` writes it), with a stand-in picture.
const DEC: &str = r#"{"schema":"feature-decisions/1","id":7,"level":"2b","note":"seen <in> MS3","by":"user","structure":{"smiles":"Oc1ccccc1","drawing":{"mode":"multicenter","atoms":[1,2,3,4,5,6],"label":"+O","uncertainty":"zone"},"by":"structure.render","svg":"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"/></svg>\n"}}"#;

#[test]
fn decisions_put_the_level_the_note_and_the_structure_with_their_actors() {
    let h = page(&docs_text(), TRACES, "", DEC, "t.mzfeat", "cd").unwrap();
    assert!(h.contains(
        "<p>Decided level: <b>L2b</b> · Probable (diagnostic) · decided by the user</p>"
    ));
    assert!(h.contains("<p>Note: seen &lt;in&gt; MS3 · written by the user</p>"));
    assert!(h.contains("<section data-slot=\"structure\" data-state=\"filled\">"));
    assert!(h.contains("<div style=\"max-width:360px\"><svg "));
    assert!(h.contains("+O · position: one atom of the marked ring"));
    assert!(h.contains(
        "Proposed by <code>structure.render</code> (interp/1) on the parent <code>Oc1ccccc1</code>"
    ));
    // without the document, or with an empty one: the bytes of before
    assert_eq!(
        page(&docs_text(), TRACES, "", "", "t.mzfeat", "cd").unwrap(),
        page_of(TRACES)
    );
    // level and note only: the Structure slot stays as the table says
    let plain = page(
        &docs_text(),
        "",
        "",
        r#"{"schema":"feature-decisions/1","id":7,"level":"nottp","by":"agent-x"}"#,
        "",
        "",
    )
    .unwrap();
    assert!(plain.contains("Decided level: <b>not a TP</b> · Not a transformation product · decided by <code>agent-x</code>"));
    assert!(
        plain.contains("<section data-slot=\"structure\" data-state=\"na\">")
            && !plain.contains("Note:")
    );
}

/// The accepted structure of row 7 as `chem::card_draw::drawn` writes it, with a stand-in picture.
const ACC: &str = r#""accepted":{"smiles":"Oc1ccc(O)cc1","name":"a <diol>","by":"user","from":"assistant","formula":"C6H6O2","mono_mass":110.036779,"svg":"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><circle r=\"1\"/></svg>\n"}"#;

#[test]
fn the_accepted_structure_is_on_the_page_with_its_actor_and_never_a_level() {
    // alone: no level line, the Structure slot filled by it
    let alone = format!(r#"{{"schema":"feature-decisions/1","id":7,{ACC}}}"#);
    let h = page(&docs_text(), "", "", &alone, "", "").unwrap();
    assert!(h.contains("<p>Accepted structure: <b>a &lt;diol&gt;</b> · <code>Oc1ccc(O)cc1</code> · accepted by the user · origin <code>assistant</code></p></header>"));
    assert!(!h.contains("Decided level") && !h.contains("Proposed by"));
    assert!(h.contains("<section data-slot=\"structure\" data-state=\"filled\">"));
    assert!(h.contains("<circle r=\"1\"/></svg>\n</div><p><b>a &lt;diol&gt;</b>, C6H6O2, monoisotopic mass 110.0368</p><p class=\"m\">Structure accepted by the user · origin <code>assistant</code>: <code>Oc1ccc(O)cc1</code></p></section>"));
    // with the level and the drawing of interp/1: the level keeps its own line and actor, the accepted structure comes first in the slot
    let both = format!("{},{ACC}}}", &DEC[..DEC.len() - 1]);
    let h = page(&docs_text(), TRACES, "", &both, "t.mzfeat", "cd").unwrap();
    assert!(h.contains("<b>L2b</b> · Probable (diagnostic) · decided by the user</p>"));
    let (a, b) = (
        h.find("Structure accepted by").unwrap(),
        h.find("Proposed by <code>structure.render</code>").unwrap(),
    );
    assert!(a < b);
    // the page without `accepted` is the page of before, byte for byte
    let without = page(&docs_text(), TRACES, "", DEC, "t.mzfeat", "cd").unwrap();
    assert!(!without.contains("ccepted"));
    let head = h.find("<p>Accepted structure:").unwrap();
    let end = head + h[head..].find("</p>").unwrap() + 4;
    let sec = h
        .find(
            "<div style=\"max-width:360px\"><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\"",
        )
        .unwrap();
    let stop = a + h[a..].find("</p>").unwrap() + 4;
    assert_eq!(
        [&h[..head], &h[end..sec], &h[stop..]].concat(),
        without,
        "its two pieces taken out leave the page of before"
    );
    // not drawn: the page says why and keeps the SMILES; other actors and origins are written as given
    let undrawn = r#"{"schema":"feature-decisions/1","id":7,"accepted":{"smiles":"C1CC(","name":"","by":"agent-x","from":"","formula":null,"mono_mass":null,"svg":null,"error":"err.mol.smiles"}}"#;
    let h = page(&docs_text(), "", "", undrawn, "", "").unwrap();
    assert!(h.contains("<p class=\"m\">The picture was not drawn: <code>err.mol.smiles</code>.</p><p class=\"m\">Structure accepted by <code>agent-x</code> · origin <code>user</code>: <code>C1CC(</code></p>"));
    let key = |d: String| {
        let e = page(&docs_text(), "", "", &d, "", "").unwrap_err();
        (e.key, e.params[0].1.clone())
    };
    assert_eq!(
        key(alone.replace("<circle", "<script")),
        ("err.card.decisions", "accepted.svg".into())
    );
    assert_eq!(
        key(alone.replace("a <diol>", &"n".repeat(101))),
        ("err.card.decisions", "accepted.name".into())
    );
    assert_eq!(
        key(alone.replace("Oc1ccc(O)cc1", " ")),
        ("err.card.decisions", "accepted.smiles".into())
    );
}

#[test]
fn decisions_of_another_row_or_unsafe_or_unknown_are_refused() {
    let key = |d: &str| {
        let e = page(&docs_text(), "", "", d, "", "").unwrap_err();
        (e.key, e.params[0].1.clone())
    };
    assert_eq!(
        key(&DEC.replace("\"id\":7", "\"id\":8")),
        ("err.card.decisions", "id".into())
    );
    assert_eq!(
        key(&DEC.replace("2b", "9z")),
        ("err.card.decisions", "level".into())
    );
    assert_eq!(
        key(&DEC.replace("<line", "<script")),
        ("err.card.decisions", "structure.svg".into())
    );
    assert_eq!(
        key(&DEC.replace("<line ", "<line onload=")),
        ("err.card.decisions", "structure.svg".into())
    );
    // an event attribute after a newline, a tab or a slash, or with a space before `=`, is one too
    for evil in [
        "<line\\nonload=",
        "<line\\tonclick=",
        "<line/onload=",
        "<line onload =",
    ] {
        assert_eq!(
            key(&DEC.replace("<line ", evil)),
            ("err.card.decisions", "structure.svg".into()),
            "{evil}"
        );
    }
    assert_eq!(
        key(&DEC.replace("multicenter", "star")),
        ("err.card.decisions", "structure.drawing".into())
    );
    assert_eq!(key(UV), ("err.card.decisions", "schema".into()));
    assert_eq!(
        key(&DEC.replace("seen <in> MS3", &"x".repeat(201))),
        ("err.card.decisions", "note".into())
    );
}

#[test]
fn a_dev_build_names_its_commit_in_the_footer_and_the_generator() {
    let (docs, v) = (docs_text(), "9.9.9+abc1234");
    let h = page_build(&docs, "", "", "", "t.mzfeat", "cd", v).unwrap();
    assert!(h.contains(&mzlab_core::cite::text_for(v)));
    assert!(h.contains("content=\"mzLab 9.9.9+abc1234\""));
    // an empty display version is the plain one, the bytes of a release
    assert_eq!(
        page_of(""),
        page(&docs, "", "", "", "t.mzfeat", "cd").unwrap()
    );
}

#[test]
fn only_an_allowlisted_drawing_goes_into_the_page() {
    use super::safe::svg_ok;
    let ok = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\" viewBox=\"0 0 20 20\" font-family=\"Arial, Helvetica, sans-serif\" stroke-linecap=\"round\">\n<title>a &amp; b</title>\n<rect x=\"0\" y=\"0\" width=\"20\" height=\"20\" fill=\"#ffffff\"/>\n<line x1=\"1\" y1=\"1\" x2=\"5\" y2=\"5\" stroke=\"#000000\" stroke-width=\"1.5\"/>\n<polygon points=\"1,1 2,2 3,1\" fill=\"#000\" stroke=\"none\"/>\n<g transform=\"translate(1 2)\"><text x=\"3\" y=\"4\" font-size=\"9\" fill=\"#222\">O<tspan dy=\"2\">H</tspan></text></g>\n</svg>\n";
    assert!(svg_ok(ok));
    // the citation block of `mol draw` passes as written; any other metadata does not
    let cite = mzlab_core::cite::svg_metadata();
    assert!(svg_ok(
        &ok.replace("</title>\n", &format!("</title>\n{cite}"))
    ));
    assert!(!svg_ok(
        &ok.replace("</title>\n", "</title>\n<metadata><x/></metadata>")
    ));
    assert!(!svg_ok(&ok.replace(
        "</title>\n",
        &format!("</title>\n{}", cite.replace("mzLab", "x"))
    )));
    for evil in [
        ok.replace("<rect", "<script"),
        ok.replace("<rect x=\"0\"", "<foreignObject x=\"0\""),
        ok.replace("<rect", "<a href=\"javascript:alert(1)\""),
        ok.replace("<rect", "<rect href=\"javascript:alert(1)\""),
        ok.replace("<rect", "<rect onload=\"x\""),
        ok.replace("<rect", "<rect style=\"fill:red\""),
        ok.replace("<rect", "<style>x{}</style><rect"),
        ok.replace("<rect", "<!-- c --><rect"),
        ok.replace("<rect", "<image href=\"x\" /><rect"),
        ok.replace("#ffffff", "url(#x)"),
        ok.replace("a &amp; b", "&#x3c;script&#x3e;"),
        ok.replace(
            "xmlns=\"http://www.w3.org/2000/svg\"",
            "xmlns=\"http://example.org/\"",
        ),
        ok.replace(
            "</svg>",
            "</svg><svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
        ),
        ok.replace("</g>", ""),
        ok.replace("<rect x=\"0\"", "<rect x='0'"),
    ] {
        assert!(!svg_ok(&evil), "{evil}");
    }
    // the stand-alone page forbids everything except its own style
    let h = page(&docs_text(), "", "", DEC, "", "").unwrap();
    assert!(h.contains("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">"));
}

#[test]
fn a_product_says_its_modification_or_why_it_has_no_formula() {
    let of = |change: &str| page(&docs_with(change), "", "", "", "t.mzfeat", "cd").unwrap();
    let h = of(
        r#","change":{"delta":"+O","neutral_formula":"C8H9NO2","ppm":1.24,"on":{"mz":152.0706,"role":"isf"}}"#,
    );
    assert!(h.contains("<section data-slot=\"structure\" data-state=\"filled\">"));
    assert!(h.contains("<p>Modification +O, C8H9NO2 (1.2 ppm), read on the ion at m/z 152.0706 (in-source fragment)</p></section>"));
    let h = of(
        r#","change":{"delta":"+O","neutral_formula":"C8H9NO2","ppm":1.24,"from":3,"rule":"hydroxylation"}"#,
    );
    assert!(h.contains(
        "(1.2 ppm), through the network from row 3 by the rule hydroxylation</p></section>"
    ));
    let h = of(r#","change":null,"why":{"by":"ms2"}"#);
    assert!(h.contains("data-slot=\"structure\" data-state=\"na\""));
    assert!(h.contains("<p>No formula: linked by its MS2 only</p>"));
    assert!(!page_of("").contains("No formula"));
}

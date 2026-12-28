//! A Level 1 row names the standard of the user with the InChIKey of that same standard, also when the library hit is another stereoisomer, and says
//! that the spectrum and the retention time do not settle the stereochemistry. Invented structures and values only.

use mzlab_core::json::{self, Value};
use mzlab_feat::flow_level::{level_text_with, Inputs, Params};

/// Two stereoisomers: the same first block, another second one.
const R: &str = "QWERTYUIOPASDF-AAAAAAAASA-N";
const S: &str = "QWERTYUIOPASDF-BBBBBBBBSA-N";
const BLOCK: &str = "QWERTYUIOPASDF";

fn hits(rows: &[(&str, &str, f64)]) -> String {
    let h: Vec<String> = rows
        .iter()
        .map(|(name, ik, score)| {
            format!(
                "{{\"query\":\"q1\",\"name\":\"{name}\",\"inchikey\":\"{ik}\",\"algorithm\":\"spectral_entropy\",\"score\":{score},\"shared\":8,\"library_peaks\":12,\"mass_ppm\":1.0,\"explained_share\":0.9}}"
            )
        })
        .collect();
    format!(
        "{{\"format\":\"candidates/1\",\"step\":\"spectra.match@1\",\"hits\":[{}]}}",
        h.join(",")
    )
}

/// The only row, with the query at 5.00 min.
fn row(found: &[(&str, &str, f64)], standards: &str) -> Value {
    let hits = hits(found);
    let mgf = "BEGIN IONS\nFEATURE_ID=q1\nRTINSECONDS=300\n100 10\nEND IONS\n";
    let inputs = Inputs {
        hits: &[hits.as_bytes()],
        standards: Some(standards.as_bytes()),
        spectra: Some(mgf.as_bytes()),
        ..Inputs::default()
    };
    let text = level_text_with(&Params::default(), &inputs).unwrap();
    let doc = json::parse(text.as_bytes()).unwrap();
    doc.get("rows").unwrap().arr()[0].clone()
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}

#[test]
fn the_name_and_the_key_come_from_the_same_standard() {
    let r = row(
        &[("Invented (S)", S, 0.95)],
        &format!("name,inchikey,rt\nInvented (R),{R},5.05\n"),
    );
    assert_eq!((text(&r, "level"), text(&r, "why")), ("1", "standard"));
    assert_eq!((text(&r, "name"), text(&r, "entry")), ("Invented (R)", R));
    assert_eq!(text(r.get("standard").unwrap(), "inchikey"), R);
}

#[test]
fn a_standard_known_by_its_first_block_does_not_take_the_stereo_of_the_library() {
    let r = row(
        &[("Invented (S)", S, 0.95)],
        &format!("name,inchikey,rt\nInvented,{BLOCK},5.05\n"),
    );
    assert_eq!((text(&r, "name"), text(&r, "entry")), ("Invented", BLOCK));
}

/// The library order and the order of the standards must not choose the isomer.
#[test]
fn two_isomers_inside_the_time_window_are_both_named() {
    let found = [("Invented (S)", S, 0.95), ("Invented (R)", R, 0.94)];
    let list = [
        format!("Invented (R),{R},5.05\n"),
        format!("Invented (S),{S},4.90\n"),
    ];
    for order in [[0, 1], [1, 0]] {
        let r = row(
            &found,
            &format!("name,inchikey,rt\n{}{}", list[order[0]], list[order[1]]),
        );
        assert_eq!((text(&r, "name"), text(&r, "entry")), ("Invented (R)", R));
        let other = r.get("standard").unwrap().get("isomers").unwrap().arr();
        assert_eq!(other.len(), 1);
        assert_eq!(
            (text(&other[0], "name"), text(&other[0], "inchikey")),
            ("Invented (S)", S)
        );
    }
}

/// The retention time tells the two apart: no other isomer to name.
#[test]
fn an_isomer_outside_the_time_window_is_not_named() {
    let r = row(
        &[("Invented (S)", S, 0.95)],
        &format!("name,inchikey,rt\nInvented (R),{R},5.05\nInvented (S),{S},7.00\n"),
    );
    assert_eq!(text(&r, "entry"), R);
    assert!(r.get("standard").unwrap().get("isomers").is_none());
}

#[test]
fn the_row_says_that_the_stereochemistry_is_not_confirmed() {
    let r = row(
        &[("Invented (R)", R, 0.95)],
        &format!("name,inchikey,rt\nInvented (R),{R},5.05\n"),
    );
    assert_eq!(text(&r, "level"), "1");
    let scope = r.get("standard").unwrap().get("evidence_scope").unwrap();
    assert_eq!(text(scope, "supported_resolution"), "connectivity");
    assert_eq!(text(scope, "stereochemistry"), "unconfirmed");
}

/// A labelled standard shares the first block too, but its precursor tells it apart.
#[test]
fn a_labelled_standard_is_not_an_isomer() {
    let r = row(
        &[("Invented (R)", R, 0.95)],
        &format!(
            "name,inchikey,rt,mz,adduct\nInvented (R),{R},5.01,200.1,[M+H]+\nInvented-d3,{S},4.98,203.1,[M+H]+\n"
        ),
    );
    assert_eq!(text(&r, "entry"), R);
    assert!(r.get("standard").unwrap().get("isomers").is_none());
}

/// The library hit behind the score stays visible when its key is another one.
#[test]
fn the_library_hit_is_named_only_when_it_is_another_isomer() {
    let list = format!("name,inchikey,rt\nInvented (R),{R},5.05\n");
    let r = row(&[("Invented (S)", S, 0.95)], &list);
    let hit = r.get("standard").unwrap().get("library_hit").unwrap();
    assert_eq!(
        (text(hit, "name"), text(hit, "inchikey")),
        ("Invented (S)", S)
    );
    let r = row(&[("Invented (R)", R, 0.95)], &list);
    assert!(r.get("standard").unwrap().get("library_hit").is_none());
}

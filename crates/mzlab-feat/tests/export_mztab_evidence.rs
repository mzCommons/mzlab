//! What the evidence section of the mzTab-M takes and leaves out, on invented hits: no scan, an analogue, a file that is not of the table, a name no hit has, and
//! hits of another table.

use mzlab_feat::export::Ctx;
use mzlab_feat::export_mztab::{mztab, mztab_evidence_to};
use mzlab_feat::export_mztab_evidence::Files;
use mzlab_feat::flow_level::level_text;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const ANNOT: &str = r#"{"format":"annot/1","rows":[
 {"id":"1","level":"2a","why":"library","name":"Alpha","entry":"AAAAAAAAAAAAAA-AAAAAAAAAA-N"},
 {"id":"2","level":"3a","why":"library","name":"Nobody","entry":""}]}"#;

fn hit(query: u32, mz: f64, name: &str, key: &str, from: &str, delta: f64) -> String {
    format!(
        r#"{{"query":"{query}","spectrum":{{"ref":"{from}","mz":{mz},"adduct":"[M+2H]2+"}},"id":"","name":"{name}","inchikey":"{key}","smiles":"","formula":"C6H6","score":0.9,"mass_ppm":2,"precursor_delta":{delta},"algorithm":"spectral_entropy"}}"#
    )
}

fn hits(list: &[String]) -> String {
    format!(
        r#"{{"format":"candidates/1","libraries":["my, library.msp"],"hits":[{}]}}"#,
        list.join(",")
    )
}

fn series() -> (Aligned, Vec<Sample>) {
    let mut t = Aligned::with_capacity(2, 2);
    for (mz, rt) in [(150.05, 2.0), (250.1, 3.0)] {
        t.mz.push(mz);
        t.rt.push(rt);
        for _ in 0..2 {
            t.area.push(1e5);
            t.height.push(1e4);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    let names = ["a.mzML", "b.mzML"].map(|n| (n.to_string(), "00".repeat(32)));
    (t, propose(&names))
}

fn write(annot: Option<&str>, candidates: &[&str]) -> Result<String, &'static str> {
    let (t, s) = series();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    let candidates: Vec<&[u8]> = candidates.iter().map(|c| c.as_bytes()).collect();
    let files = Files {
        annot: annot.map(str::as_bytes),
        candidates: &candidates,
    };
    let mut out = String::new();
    mztab_evidence_to(&c, false, &files, &mut |p| out.push_str(p)).map_err(|e| e.key)?;
    if annot.is_none() && candidates.is_empty() {
        assert_eq!(out, mztab(&c));
    }
    Ok(out)
}

fn rows<'a>(text: &'a str, tag: &str) -> Vec<Vec<&'a str>> {
    let cells = text.lines().map(|l| l.split('\t').collect::<Vec<_>>());
    cells.filter(|c| c[0] == tag).collect()
}

#[test]
fn only_a_match_with_a_scan_of_the_table_is_written() {
    write(None, &[]).unwrap();
    let key = "AAAAAAAAAAAAAA-AAAAAAAAAA-N";
    let own = "a.mzML:scan=7|b.mzML:scan=9";
    let good = hits(&[
        hit(1, 150.05, "Alpha", key, own, 0.0),
        hit(1, 150.05, "Beta", "", "b.mzML:scan=9", 0.0),
        hit(1, 150.05, "Alpha", key, "b.mzML:scan=9", 0.0),
        hit(1, 150.05, "Analogue", "", own, 14.0157),
        hit(2, 250.1, "Elsewhere", "", "c.mzML:scan=3", 0.0),
        r#"{"query":"2","name":"In silico","score":0.5,"mass_ppm":1}"#.to_string(),
    ]);
    let text = write(Some(ANNOT), &[&good]).unwrap();
    let sme = rows(&text, "SME");
    assert_eq!(sme.len(), 3, "{text}");
    assert_eq!(sme[0][14], "ms_run[1]:scan=7|ms_run[2]:scan=9");
    assert_eq!((sme[0][3], sme[0][12]), ("lib1:Alpha", "2"));
    assert_eq!(sme[2].last(), Some(&"3"), "the rank");
    let (sml, smf) = (rows(&text, "SML"), rows(&text, "SMF"));
    assert_eq!((sml[0][7], sml[0][11]), ("Alpha", "2"));
    assert_eq!((sml[1][7], sml[1][11]), ("null", "4"), "no proof, no name");
    assert_eq!((smf[0][2], smf[0][3]), ("1|2|3", "3"));
    assert_eq!((smf[1][2], smf[1][3]), ("null", "null"));
    let com = rows(&text, "COM");
    assert!(
        com[2][1].ends_with(": 3") && com[3][1].ends_with(": 1"),
        "{com:?}"
    );
    assert!(text.contains("MTD\tdatabase[1]\t[,, \"my, library.msp\", ]\n"));
}

#[test]
fn hits_of_another_table_are_refused() {
    let other = hits(&[hit(1, 199.9, "Alpha", "", "a.mzML:scan=7", 0.0)]);
    let e = write(Some(ANNOT), &[&other]).unwrap_err();
    assert_eq!(e, "err.flow.export.evidence");
}

/// The row of a confirmed standard has its name, also when the library has only the other stereoisomer; the evidence row keeps the library hit.
#[test]
fn a_standard_keeps_its_name_when_the_hit_is_another_stereoisomer() {
    const R: &str = "QWERTYUIOPASDF-AAAAAAAASA-N";
    const S: &str = "QWERTYUIOPASDF-BBBBBBBBSA-N";
    let annot = |why: &str| {
        format!(
            r#"{{"format":"annot/1","rows":[{{"id":"1","level":"1","why":"{why}","name":"Invented (R)","entry":"{R}"}}]}}"#
        )
    };
    let own = "a.mzML:scan=7";
    let other = hit(1, 150.05, "Invented (S)", S, own, 0.0);
    let only = hits(std::slice::from_ref(&other));
    let text = write(Some(&annot("standard")), &[&only]).unwrap();
    let (sml, sme) = (rows(&text, "SML"), rows(&text, "SME"));
    assert_eq!(
        (sml[0][3], sml[0][5], sml[0][7], sml[0][11]),
        ("null", "null", "Invented (R)", "1")
    );
    assert_eq!(sme[0][3], "lib1:Invented (S)");
    // the hit with the key of the standard is preferred
    let both = hits(&[other, hit(1, 150.05, "Invented (R)", R, own, 0.0)]);
    let text = write(Some(&annot("standard")), &[&both]).unwrap();
    assert_eq!(rows(&text, "SML")[0][3], "lib1:Invented (R)");
    // a library name is never moved to another stereoisomer
    let text = write(Some(&annot("library")), &[&only]).unwrap();
    assert_eq!(rows(&text, "SML")[0][7], "null");
}

#[test]
fn shared_key_does_not_promote_a_lipid_to_resolved_positions() {
    let key = "AAAAAAAAAAAAAA-AAAAAAAAAA-N";
    let label = "PC 16:0_18:1";
    let ordered = "PC 16:0/18:1";
    let annot = ANNOT.replace("Alpha", label);
    let candidate = |name| hit(1, 150.05, name, key, "a.mzML:scan=7", 0.0);
    let mut pair = [candidate(ordered), candidate(label)];
    for _ in 0..2 {
        let text = write(Some(&annot), &[&hits(&pair)]).unwrap();
        assert_eq!(rows(&text, "SML")[0][7], label);
        assert_eq!(rows(&text, "SMF")[0][3], "1");
        assert_eq!(rows(&text, "SME").len(), 2);
        pair.reverse();
    }
    let only = hits(&[candidate(ordered)]);
    let text = write(Some(&annot), &[&only]).unwrap();
    assert_eq!(rows(&text, "SML")[0][7], "null");
    // tied candidates: the row takes the shared shorthand, never the name or structure of the one it was given first
    let tied = ANNOT.replace("Alpha", &format!(r#"{ordered}","common_label":"{label}"#));
    let text = write(Some(&tied), &[&only]).unwrap();
    let sml = rows(&text, "SML");
    assert_eq!((sml[0][3], sml[0][5], sml[0][7]), ("null", "null", label));
    assert_eq!(rows(&text, "SME")[0][3], format!("lib1:{ordered}"));
    let repeat = hits(&[candidate(label), candidate("PC 18:1_16:0")]);
    let text = write(Some(&annot), &[&repeat]).unwrap();
    assert_eq!(rows(&text, "SMF")[0][3], "2");
}

#[test]
fn the_level_of_one_match_gives_the_table_the_chains_and_the_evidence_the_hit() {
    let key = "AAAAAAAAAAAAAA-AAAAAAAAAA-N";
    let ordered = "PC 16:0/18:1(9Z)";
    let found = hits(
        &[hit(1, 150.05, ordered, key, "a.mzML:scan=7", 0.0).replace(
            r#""score":0.9"#,
            r#""score":0.98,"shared":8,"library_peaks":30,"chains_proven":true"#,
        )],
    );
    let annot = level_text(&[found.as_bytes()], &[]).unwrap();
    let text = write(Some(&annot), &[&found]).unwrap();
    let summary = rows(&text, "SML");
    assert_eq!(summary[0][7], "PC 16:0_18:1");
    assert!(!summary[0].contains(&ordered) && !summary[0].contains(&key));
    assert!(rows(&text, "SME")[0].contains(&ordered));
    // read back, the row is still named by its chains and the hit is kept as an alternative
    let back = mzlab_feat::import::read_mztab(&text, "x.mztab", 0).unwrap();
    let names: Vec<_> = back.features[0]
        .ann
        .iter()
        .map(|a| a.text("name"))
        .collect();
    assert_eq!(names, ["PC 16:0_18:1", ordered]);
}

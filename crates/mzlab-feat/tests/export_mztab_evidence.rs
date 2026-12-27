//! What the evidence section of the mzTab-M takes and leaves out, on invented hits: no scan, an analogue, a file that is not of the table, a name no hit has, and
//! hits of another table.

use mzlab_feat::export::Ctx;
use mzlab_feat::export_mztab::{mztab, mztab_evidence_to};
use mzlab_feat::export_mztab_evidence::Files;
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
        com[1][1].ends_with(": 3") && com[2][1].ends_with(": 1"),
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

#[test]
fn lipid_summary_and_distinct_evidence_round_trip() {
    let (t, _) = series();
    let names = ["PC 16:0_18:1", "PC 16:0/18:1", "PC 16:0/18:1"];
    let keys = [
        "",
        "AAAAAAAAAAAAAA-BBBBBBBBBB-C",
        "AAAAAAAAAAAAAA-DDDDDDDDDD-E",
    ];
    let records=names.iter().zip(keys).map(|(name,key)|{
        let mut h=hit(1,t.mz[0],name,key,"a.mzML:scan=7",0.0);
        h.pop();
        h.push_str(r#","shared":10,"library_peaks":10,"lipid_support":{"class":{"reference":"synthetic","label":"PC"}}}"#);
        h
    }).collect::<Vec<_>>();
    let library = hits(&records);
    let annot = mzlab_feat::flow_level::level_text(&[library.as_bytes()], &[]).unwrap();
    let text = write(Some(&annot), &[&library]).unwrap();
    let sml = rows(&text, "SML");
    assert!(sml[0].contains(&"PC"));
    assert!(!sml[0].contains(&names[0]));
    assert_eq!(rows(&text, "SME").len(), 3);
    let back = mzlab_feat::import::read_mztab(&text, "panel.mztab", 1).unwrap();
    let ann = &back.features[0].ann;
    assert_eq!(ann.len(), 4);
    assert_eq!(ann[0].text("name"), "PC");
    for (i, a) in ann[1..].iter().enumerate() {
        assert_eq!(a.text("name"), names[i]);
        assert_eq!(a.text("ik"), keys[i]);
    }
}

#[test]
fn perfect_score_and_full_key_do_not_promote_class_support() {
    let (t, _) = series();
    let label = "PC 16:0/18:1";
    let key = "AAAAAAAAAAAAAA-BBBBBBBBBB-C";
    let mut record = hit(1, t.mz[0], label, key, "a.mzML:scan=7", 0.0)
        .replace(r#""id":"""#, r#""id":"synthetic-ref""#)
        .replace(r#""smiles":"""#, r#""smiles":"c1ccccc1""#)
        .replace(r#""score":0.9"#, r#""score":1.0"#);
    record.pop();
    record.push_str(r#","shared":10,"library_peaks":10,"lipid_support":{"class":{"reference":"synthetic","label":"PC"}}}"#);
    let library = hits(&[record]);
    let annot = mzlab_feat::flow_level::level_text(&[library.as_bytes()], &[]).unwrap();
    let text = write(Some(&annot), &[&library]).unwrap();
    let sml = rows(&text, "SML");
    assert_eq!(&sml[0][3..=7], &["null", "null", "null", "null", "PC"]);
    let sme = rows(&text, "SME");
    assert_eq!(&sme[0][3..=5], &["lib1:synthetic-ref", "C6H6", "c1ccccc1"]);
    assert_eq!(sme[0][7], label);
    assert!(sme[0].contains(&key));
}

#[test]
fn repeating_one_scan_preserves_all_evidence_in_either_order() {
    let (t, _) = series();
    let record = |name| {
        let mut h = hit(
            1,
            t.mz[0],
            name,
            "AAAAAAAAAAAAAA-BBBBBBBBBB-C",
            "a.mzML:scan=7",
            0.0,
        );
        h.pop();
        h.push_str(r#","shared":10,"library_peaks":10,"lipid_support":{"class":{"reference":"synthetic","label":"PC"}}}"#);
        h
    };
    let a = record("PC 16:0_18:1");
    let b = record("PC 16:0/18:1");
    let export = |records: &[String]| {
        let library = hits(records);
        let annot = mzlab_feat::flow_level::level_text(&[library.as_bytes()], &[]).unwrap();
        let text = write(Some(&annot), &[&library]).unwrap();
        assert_eq!(rows(&text, "SME").len(), 3);
        assert_eq!(rows(&text, "SML")[0][7], "PC");
        text
    };
    let forward = export(&[a.clone(), a.clone(), b.clone()]);
    let reverse = export(&[b, a.clone(), a]);
    assert_eq!(rows(&forward, "SML"), rows(&reverse, "SML"));
}

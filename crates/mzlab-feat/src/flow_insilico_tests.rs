//! `spectra.insilico` text: the same bytes from a CSV list and from the pieces of a package, only the pieces of the mass window read, a `screen/1` text as the source.

use super::*;
use crate::flow_ms2::json_params;

const MGF: &str = "BEGIN IONS\nTITLE=q0\nPEPMASS=151.0754\nCHARGE=1+\nIONMODE=Positive\n105.0335 1000\n77.0386 400\n123.0441 300\n60.0000 50\nEND IONS\n";
const HEAD: &str = "Identifier,CompoundName,SMILES,MolecularFormula,MonoisotopicMass\n";
const FAR: &str = "Z9,Far away,CCCCCCCC,C8H18,114.14085\n";
const NEAR: &str = "A1,Candidate A,CCOC(=O)c1ccccc1,C9H10O2,150.06808\nA2,\"Candidate, B\",COC(=O)Cc1ccccc1,C9H10O2,150.06808\n";
const CATALOGUE: &str = r#"{"schema":"insilico/1","pieces":[{"file":"000.bin","mass_min":114.14085,"mass_max":114.14085},{"file":"001.bin","mass_min":150.06808,"mass_max":150.06808}]}"#;

fn params(extra: &str) -> Vec<(String, Value)> {
    json_params(&format!(
        "{{\"db_ppm\":5,\"frag_ppm\":10,\"max_bonds\":200,\"top\":5{extra}}}"
    ))
    .unwrap()
}

fn full_csv() -> String {
    format!("{HEAD}{FAR}{NEAR}")
}

fn no_piece(_: &str) -> Result<Vec<u8>> {
    Err(Error::new("err.flow.insilico.piece"))
}

#[test]
fn a_package_gives_the_bytes_of_the_same_csv_and_reads_only_the_window() {
    let (p, spectra) = (params(""), ("q.mgf", MGF.as_bytes()));
    let direct = insilico_text("", &p, spectra, full_csv().as_bytes(), &mut no_piece).unwrap();
    assert!(direct.contains("\"id\":\"A1\""), "{direct}");
    assert_eq!(
        pieces_needed(&p, spectra, CATALOGUE.as_bytes()).unwrap(),
        ["001.bin"]
    );
    let mut asked = Vec::new();
    let mut piece = |f: &str| -> Result<Vec<u8>> {
        asked.push(f.to_string());
        match f {
            "001.bin" => Ok(format!("{HEAD}{NEAR}").into_bytes()),
            _ => panic!("piece {f} is outside the window"),
        }
    };
    let packed = insilico_text("", &p, spectra, CATALOGUE.as_bytes(), &mut piece).unwrap();
    assert_eq!(packed, direct);
    assert_eq!(asked, ["001.bin"], "each piece is read once");
}

#[test]
fn a_wider_window_reads_both_pieces_and_a_missing_piece_is_an_error() {
    let p = params("")
        .into_iter()
        .map(|(k, v)| {
            if k == "db_ppm" {
                (k, Value::Num(300000.0))
            } else {
                (k, v)
            }
        })
        .collect::<Vec<_>>();
    let spectra = ("q.mgf", MGF.as_bytes());
    assert_eq!(
        pieces_needed(&p, spectra, CATALOGUE.as_bytes()).unwrap(),
        ["000.bin", "001.bin"]
    );
    let e = insilico_text("", &p, spectra, CATALOGUE.as_bytes(), &mut no_piece).unwrap_err();
    assert_eq!(e.key, "err.flow.insilico.piece");
}

#[test]
fn the_catalogue_is_checked() {
    assert!(Package::parse(br#"{"schema":"normative/1","pieces":[]}"#).is_err());
    assert!(Package::parse(
        br#"{"schema":"insilico/1","pieces":[{"file":"../x","mass_min":1,"mass_max":2}]}"#
    )
    .is_err());
    assert!(Package::parse(br#"{"schema":"insilico/1","pieces":[]}"#).is_err());
    assert!(is_package(CATALOGUE.as_bytes()) && !is_package(full_csv().as_bytes()));
}

#[test]
fn the_structures_of_a_screen_text_are_the_candidates() {
    let screen = r#"{"format":"screen/1","hits":[{"formula":"C9H10O2","candidates":[
        {"skeleton":"S1","name":"Candidate A","smiles":"CCOC(=O)c1ccccc1","neutral_mass":150.06808},
        {"skeleton":"S1","name":"again","smiles":"CCOC(=O)c1ccccc1","neutral_mass":150.06808},
        {"skeleton":"S2","name":"no structure","smiles":"","neutral_mass":150.06808}]}]}"#;
    let t = insilico_text(
        "",
        &params(""),
        ("q.mgf", MGF.as_bytes()),
        screen.as_bytes(),
        &mut no_piece,
    )
    .unwrap();
    assert!(
        t.contains("\"id\":\"S1\"") && !t.contains("S2") && t.matches("\"query\"").count() == 1,
        "{t}"
    );
    let none = insilico_text(
        "",
        &params(""),
        ("q.mgf", MGF.as_bytes()),
        br#"{"format":"screen/1","hits":[]}"#,
        &mut no_piece,
    )
    .unwrap_err();
    assert_eq!(none.key, "err.flow.insilico.suspects");
}

/// A sodiated precursor: the neutral mass is the precursor minus Na+, so the candidate 150.068 is found with `adduct` or with the spectrum's ADDUCT field and
/// missed by the default; the hit names the ion, and a default run carries no `ion` key (same bytes as before).
#[test]
fn a_sodium_adduct_moves_the_window_and_the_hit_names_the_ion() {
    let na = mzlab_core::elements::adducts()[2].1;
    let prec = format!("{:.4}", 150.06808 + na);
    let mgf = format!(
        "BEGIN IONS\nTITLE=q0\nPEPMASS={prec}\nCHARGE=1+\nIONMODE=Positive\n105.0335 1000\n77.0386 400\n123.0441 300\nEND IONS\n"
    );
    let with_field = mgf.replace("IONMODE=Positive\n", "IONMODE=Positive\nADDUCT=[M+Na]+\n");
    let csv = full_csv();
    let run = |p: &[(String, Value)], m: &str| {
        insilico_text(
            "",
            p,
            ("q.mgf", m.as_bytes()),
            csv.as_bytes(),
            &mut no_piece,
        )
        .unwrap()
    };
    let default = run(&params(""), &mgf);
    assert!(
        !default.contains("\"id\":\"A1\"") && !default.contains("\"ion\""),
        "{default}"
    );
    let asked = run(&params(",\"adduct\":\"[M+Na]+\""), &mgf);
    assert!(
        asked.contains("\"id\":\"A1\"") && asked.contains("\"ion\":\"[M+Na]+\""),
        "{asked}"
    );
    assert_eq!(run(&params(""), &with_field), asked);
    let neg_name = run(&params(",\"adduct\":\"[M+Cl]-\""), &mgf);
    assert_eq!(
        neg_name, default,
        "an ion of the other polarity is not used"
    );
    let p = params(",\"adduct\":\"[M+Na]+\"");
    assert_eq!(
        pieces_needed(&p, ("q.mgf", mgf.as_bytes()), CATALOGUE.as_bytes()).unwrap(),
        ["001.bin"]
    );
}

/// The default is the fragment tree; `fragmenter` is the score of before, and each text names the algorithm that wrote it.
#[test]
fn the_algorithm_of_the_plan_is_run_and_named() {
    let p = params(",\"score_terms\":true");
    let run = |algorithm: &str| {
        let csv = full_csv();
        insilico_text(
            algorithm,
            &p,
            ("q.mgf", MGF.as_bytes()),
            csv.as_bytes(),
            &mut no_piece,
        )
    };
    let (tree, single) = (run("fragment_tree").unwrap(), run("fragmenter").unwrap());
    assert_eq!(run("").unwrap(), tree);
    for (text, id, score) in [
        (&tree, "fragment_tree", "score/fragment_tree"),
        (&single, "fragmenter", "score/fragmenter"),
    ] {
        let v = json::parse(text.as_bytes()).unwrap();
        assert_eq!(v.get("algorithm").and_then(Value::str), Some(id));
        for h in v.get("hits").unwrap().arr() {
            assert_eq!(h.get("algorithm").and_then(Value::str), Some(id));
            let t = h.get("score_terms").unwrap();
            assert_eq!(t.get("formula_ref").and_then(Value::str), Some(score));
        }
        // the ester gives the benzoyl ion with one cut, the phenylacetate does not
        let first = &v.get("hits").unwrap().arr()[0];
        assert_eq!(first.get("id").and_then(Value::str), Some("A1"));
    }
    assert_eq!(run("other").unwrap_err().key, "err.flow.algorithm.unknown");
}

/// The article and patent counts of a list are carried beside the score: they change neither the score nor the order, and a list without them has no such keys.
#[test]
fn the_counts_of_the_list_stay_beside_the_score() {
    let (p, spectra) = (params(""), ("q.mgf", MGF.as_bytes()));
    let mut run =
        |csv: &str| insilico_text("", &p, spectra, csv.as_bytes(), &mut no_piece).unwrap();
    let plain = run(&full_csv());
    let counted = run(
        "Identifier,CompoundName,SMILES,MolecularFormula,MonoisotopicMass,PubMed_Count,Patent_Count\n\
         A1,Candidate A,CCOC(=O)c1ccccc1,C9H10O2,150.06808,0,12\n\
         A2,\"Candidate, B\",COC(=O)Cc1ccccc1,C9H10O2,150.06808,900000,\n",
    );
    assert!(
        !plain.contains("pubmed") && !plain.contains("patents"),
        "{plain}"
    );
    assert!(
        counted.contains(",\"pubmed\":0,\"patents\":12,\"score\":"),
        "{counted}"
    );
    assert!(
        counted.contains(",\"pubmed\":900000,\"score\":"),
        "{counted}"
    );
    let hits = |t: &str| t[t.find("\"hits\"").unwrap()..].to_string();
    let bare = hits(&counted)
        .replace(",\"pubmed\":0,\"patents\":12", "")
        .replace(",\"pubmed\":900000", "");
    assert_eq!(bare, hits(&plain));
}

/// `fragments` names what explains each peak, with either algorithm: as many fragments as explained peaks, and without them the text is the one of before.
#[test]
fn the_fragments_are_named_only_when_asked_and_nothing_else_changes() {
    let csv = full_csv();
    let run = |algorithm: &str, extra: &str| {
        let spectra = ("q.mgf", MGF.as_bytes());
        insilico_text(
            algorithm,
            &params(extra),
            spectra,
            csv.as_bytes(),
            &mut no_piece,
        )
        .unwrap()
    };
    for algorithm in ["fragment_tree", "fragmenter"] {
        let (off, on) = (run(algorithm, ""), run(algorithm, ",\"fragments\":true"));
        assert_eq!(off, run(algorithm, ",\"fragments\":false"));
        let mut bare = on.clone();
        while let Some(a) = bare.find(",\"fragments\":[") {
            let b = a + bare[a..].find(']').unwrap();
            bare.replace_range(a..=b, "");
        }
        assert_eq!(bare, off);
        let v = json::parse(on.as_bytes()).unwrap();
        for h in v.get("hits").unwrap().arr() {
            let list = h.get("fragments").unwrap().arr();
            let explained = h.get("explained").unwrap().arr();
            assert_eq!(list.len(), explained.len());
        }
        // the ethyl ester: benzoyl by loss of ethanol, phenyl by loss of ethyl formate, benzoic acid H+ by loss of ethene
        let first = &v.get("hits").unwrap().arr()[0];
        let text = |f: &Value, k: &str| f.get(k).and_then(Value::str).unwrap().to_string();
        let named: Vec<(String, String)> = first
            .get("fragments")
            .unwrap()
            .arr()
            .iter()
            .map(|f| (text(f, "formula"), text(f, "loss")))
            .collect();
        for want in [("C7H5O", "C2H6O"), ("C6H5", "C3H6O2"), ("C7H7O2", "C2H4")] {
            let want = (want.0.to_string(), want.1.to_string());
            assert!(named.contains(&want), "{algorithm} {want:?} {named:?}");
        }
    }
}

//! BioTransformer by file exchange (`hypo::biot`): the SMILES line written for the parent, the synthetic output file read as imported compounds with their
//! provenance, the rows left out logged with a reason, and `tp.generate` merging the list into the registry (same ion from two sources keeps both).

use std::path::{Path, PathBuf};

use mzlab_feat::hypo::biot::{export_input, list_json, read_csv, read_list};
use mzlab_feat::hypo::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn output() -> Vec<u8> {
    std::fs::read(root().join("tests/dati/biotransformer_output.csv")).unwrap()
}

#[test]
fn the_input_is_the_smiles_of_the_parent_on_one_line() {
    assert_eq!(export_input(" CCO ").unwrap(), "CCO\n");
    for bad in ["", "  ", "C,C", "C\nC", "C C", "C\"C"] {
        assert_eq!(export_input(bad).unwrap_err().key, "error.biot.smiles");
    }
}

/// The columns the tool writes (its public repository and a reader of its output), with invented compounds: no query row, no ID for an unnamed parent, one
/// enzyme per line inside the quotes, a formula left empty.
#[test]
fn the_columns_of_the_tool_are_read_and_the_provenance_stays_on_one_line() {
    let csv = std::fs::read(root().join("tests/dati/biotransformer_columns.csv")).unwrap();
    let p = read_list(&csv).unwrap();
    assert_eq!((p.rows, p.kept.len(), p.skipped.len()), (3, 3, 0));
    let of = |k: usize| {
        let c = &p.kept[k];
        (
            c.name.as_str(),
            c.formula.as_str(),
            c.mass,
            c.provenance.as_str(),
        )
    };
    assert_eq!(
        of(0),
        (
            "BTM00001",
            "C12H17ClN2O4S",
            Some(320.0597),
            "BioTransformer; reaction=Hydroxylation; enzyme=CYP3A4, CYP2C9, CYP2D6; biosystem=HUMAN"
        )
    );
    assert_eq!(
        of(1).3,
        "BioTransformer; reaction=Dehydrogenation; enzyme=Unspecified enzyme; biosystem=ENVMICRO; precursor=BTM00001"
    );
    assert_eq!(
        of(2),
        (
            "BTM00003",
            "",
            Some(127.0189),
            "BioTransformer; reaction=Hydrolysis; biosystem=GUTMICRO"
        )
    );
}

#[test]
fn the_output_gives_compounds_with_provenance_and_logs_what_it_leaves_out() {
    let p = read_csv(&String::from_utf8(output()).unwrap()).unwrap();
    assert_eq!(p.rows, 6);
    // the query row, the row with neither formula nor mass, the formula that is not one
    assert_eq!(
        p.skipped,
        vec![
            (2, "query".to_string()),
            (6, "no_formula_or_mass".to_string()),
            (7, "formula".to_string())
        ]
    );
    assert_eq!(p.kept.len(), 3);
    assert_eq!(p.kept[0].name, "MET0001");
    assert_eq!(p.kept[0].formula, "C12H17ClN2O4S");
    assert_eq!(
        p.kept[0].provenance,
        "BioTransformer; reaction=Hydroxylation; enzyme=CYP3A4; biosystem=Human; precursor=query"
    );
    // a quoted field with the delimiter inside
    assert!(p.kept[2]
        .provenance
        .contains("reaction=Hydroxylation, aromatic"));
    let j = list_json(&p);
    assert!(j.starts_with("{\"format\":\"imported/1\",\"source\":\"biotransformer\",\"rows\":6"));
    // the JSON list and the CSV read to the same compounds
    let back = read_list(j.as_bytes()).unwrap();
    assert_eq!(back.kept.len(), 3);
    assert_eq!(back.skipped, p.skipped);
    assert_eq!(back.kept[1].provenance, p.kept[1].provenance);
    assert_eq!(read_list(&output()).unwrap().kept.len(), 3);
    // the structure of the file is kept and read back as it was
    assert_eq!(p.kept[0].smiles, "CCCCNS(=O)(=O)c1ccc(Cl)c(O)c1");
    assert_eq!(back.kept[0].smiles, p.kept[0].smiles);
    assert!(j.contains("\"smiles\":\"CCCCNS(=O)(=O)c1ccc(Cl)c(O)c1\""));
}

/// A list with no structure writes no `smiles`, so the bytes of every list read before stay as they were.
#[test]
fn a_list_without_structures_keeps_its_bytes() {
    let csv = "ID,Molecular formula,Major Isotope Mass\na,C6H6,78.0470\n";
    let p = read_csv(csv).unwrap();
    assert_eq!(p.kept.len(), 1);
    assert!(p.kept[0].smiles.is_empty());
    assert!(!list_json(&p).contains("smiles"));
}

#[test]
fn a_file_without_formula_or_mass_columns_is_refused() {
    assert_eq!(
        read_csv("ID,SMILES\na,CCO\n").unwrap_err().key,
        "error.biot.columns"
    );
    assert_eq!(read_csv("").unwrap_err().key, "error.biot.empty");
    assert_eq!(
        read_list(b"{\"format\":\"x/1\"}").unwrap_err().key,
        "error.biot.format"
    );
}

#[test]
fn tp_generate_keeps_the_provenance_and_merges_the_same_ion() {
    let rules = Rules::parse(&std::fs::read(root().join("TP_Mine/data/regole_tp_3.json")).unwrap())
        .unwrap();
    let imp = read_list(&output()).unwrap();
    let inp = |imported: &'static [Imported]| Inputs {
        parent: "C12H17ClN2O3S",
        suspects: None,
        families: &[],
        imported,
        fragments: &[],
        groups: None,
    };
    let none = generate(&rules, &inp(&[]), &HypoParams::default()).unwrap();
    let imp: &'static [Imported] = Box::leak(imp.kept.into_boxed_slice());
    let both = generate(&rules, &inp(imp), &HypoParams::default()).unwrap();
    // an imported compound whose ion the rules already give adds a source, not a hypothesis; the dehydrogenation (-H2) is the only new ion or also a rule
    assert!(both.len() >= none.len());
    let text = both.to_json();
    assert!(text.contains("\"provenance\":\"BioTransformer; reaction=Hydroxylation; enzyme=CYP3A4"));
    // the two hydroxylations are one ion and keep both origins
    assert!(text.contains(" | BioTransformer; reaction=Hydroxylation, aromatic"));
    // the structure of an imported compound reaches the registry, beside its origin
    assert!(text.contains("\"smiles\":\"CCCCNS(=O)(=O)c1ccc(Cl)c(O)c1\""));
    // without the list the registry has no provenance and no smiles key: the bytes of every earlier registry are unchanged
    assert!(!none.to_json().contains("provenance"));
    assert!(!none.to_json().contains("smiles"));
    assert_eq!(
        none.to_json(),
        generate(&rules, &inp(&[]), &HypoParams::default())
            .unwrap()
            .to_json()
    );
}

#[test]
fn the_registry_logs_the_rows_a_list_leaves_out() {
    use mzlab_feat::hypo::biot::log_json;
    let p = read_list(&output()).unwrap();
    let log = log_json(std::slice::from_ref(&p));
    assert_eq!(
        log,
        "{\"lists\":1,\"rows\":6,\"kept\":3,\"skipped\":[{\"list\":0,\"line\":2,\"reason\":\"query\"},{\"list\":0,\"line\":6,\"reason\":\"no_formula_or_mass\"},{\"list\":0,\"line\":7,\"reason\":\"formula\"}]}"
    );
}

#[test]
fn a_provenance_that_is_part_of_another_is_still_kept() {
    let rules = Rules::parse(&std::fs::read(root().join("TP_Mine/data/regole_tp_3.json")).unwrap())
        .unwrap();
    let it = |name: &str, prov: &str| Imported {
        name: name.into(),
        formula: "C12H17ClN2O4S".into(),
        mass: None,
        provenance: prov.into(),
        smiles: String::new(),
    };
    let imported: &'static [Imported] = Box::leak(Box::new([
        it("a", "BioTransformer; reaction=Hydroxylation; precursor=12"),
        it("b", "BioTransformer; reaction=Hydroxylation; precursor=1"),
    ]));
    let inp = Inputs {
        parent: "C12H17ClN2O3S",
        suspects: None,
        families: &[],
        imported,
        fragments: &[],
        groups: None,
    };
    let text = generate(&rules, &inp, &HypoParams::default())
        .unwrap()
        .to_json();
    // the second origin is a substring of the first, yet it is another precursor and must not be lost
    assert!(
        text.contains("precursor=12 | BioTransformer; reaction=Hydroxylation; precursor=1\""),
        "{text}"
    );
}

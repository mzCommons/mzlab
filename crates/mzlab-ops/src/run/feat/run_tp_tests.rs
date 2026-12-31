//! The proofs read the imported compounds back from the registry of `tp.generate` (`registry_params`, `imported_of`): a registry made with the synthetic
//! BioTransformer output `tests/dati/biotransformer_output.csv` is accepted under its own parameters and its compounds keep their provenance; a registry
//! no run could make (a rule hypothesis taken out) is still refused.

use super::parts::parent_mz;
use super::*;

const RULES: &[u8] = include_bytes!("../../../../../TP_Mine/data/regole_tp_3.json");
const CSV: &str = include_str!("../../../../../tests/dati/biotransformer_output.csv");
fn parent_rt(table: &[u8], mz: f64, t0: &[usize]) -> Result<f64> {
    let roles = TpRoles {
        t0: t0.to_vec(),
        ..TpRoles::default()
    };
    parent_check::resolve(table, mz, None, &roles, None).map(|c| c.rt)
}
const PARENT: &str = "C12H17ClN2O3S";

fn parent() -> LinkParent<'static> {
    LinkParent {
        formula: PARENT,
        smiles: "",
        structure: "",
        rt: None,
        profile: "",
        mass_unc: None,
    }
}

fn registry(tune: &dyn Fn(&mut HypoParams)) -> String {
    let mut hp = base_params(&Recipe::default());
    tune(&mut hp);
    let list = biot::read_csv(CSV).unwrap();
    generate_text(RULES, PARENT, "", None, &hp, &[list], &[]).unwrap()
}

#[test]
fn a_registry_with_the_imported_list_is_read_back_with_its_compounds() {
    let cases: [&dyn Fn(&mut HypoParams); 4] = [
        &|_| {},
        &|h| h.max_steps = 3,
        &|h| h.generation_log = true,
        &|h| {
            h.formula_filter = true;
            h.filter_steps = 3;
        },
    ];
    for tune in cases {
        let text = registry(tune);
        assert!(text.contains("\"imported\":{\"lists\":1"), "{text}");
        let (_, imported) = registry_params(RULES, &parent(), &text, &Recipe::default())
            .expect("the registry is accepted");
        let names: BTreeSet<&str> = imported.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            BTreeSet::from(["MET0001", "MET0002", "MET0003"]),
            "{imported:?}"
        );
        assert!(imported
            .iter()
            .all(|c| c.provenance.contains("BioTransformer; reaction=")));
    }
}

#[test]
fn a_registry_without_a_list_keeps_no_imported_compound() {
    let mut hp = base_params(&Recipe::default());
    hp.max_steps = 2;
    let text = generate_text(RULES, PARENT, "", None, &hp, &[], &[]).unwrap();
    let (_, imported) = registry_params(RULES, &parent(), &text, &Recipe::default()).unwrap();
    assert!(imported.is_empty());
}

#[test]
fn a_registry_with_a_list_and_a_rule_hypothesis_taken_out_is_refused() {
    let text = registry(&|_| {});
    let v = parse(text.as_bytes()).unwrap();
    // the first hypothesis that is a rule one only
    let id = v.get("hypotheses").unwrap().arr().iter().find(|h| {
        h.get("sources")
            .unwrap()
            .arr()
            .iter()
            .filter_map(Value::str)
            .collect::<Vec<_>>()
            == ["rule"]
    });
    let id = id.unwrap().get("id").unwrap().f64().unwrap() as usize;
    let cut = text.find(&format!("{{\"id\":{id},")).unwrap();
    let end = cut + text[cut..].find("},{").unwrap() + 2;
    let broken = format!("{}{}", &text[..cut], &text[end..]);
    assert!(registry_params(RULES, &parent(), &broken, &Recipe::default()).is_none());
}

#[test]
fn the_imported_block_is_taken_as_written() {
    let text = registry(&|_| {});
    let block = imported_block(&text).unwrap();
    assert!(
        block.starts_with("{\"lists\":1,\"rows\":6,\"kept\":3,"),
        "{block}"
    );
    assert!(block.ends_with("]}"), "{block}");
    assert_eq!(
        imported_block(
            &generate_text(RULES, PARENT, "", None, &HypoParams::default(), &[], &[]).unwrap()
        ),
        None
    );
}

#[test]
fn the_link_reads_the_adduct_from_the_registry_and_looks_for_the_parent_as_that_ion() {
    let hp = HypoParams {
        adduct: known_adduct("[M+Na]+"),
        ..base_params(&Recipe::default())
    };
    let text = generate_text(RULES, PARENT, "", None, &hp, &[], &[]).unwrap();
    assert!(text.contains("\"adduct\":\"[M+Na]+\"") && !text.contains("[M+H]+"));
    let (read, _) = registry_params(RULES, &parent(), &text, &Recipe::default()).unwrap();
    assert_eq!(read.adduct, Some("[M+Na]+"));
    let sodium = parent_mz(&parent(), "[M+Na]+").unwrap() - parent_mz(&parent(), "[M+H]+").unwrap();
    assert!((sodium - 21.98194).abs() < 1e-4, "{sodium}");
}

#[test]
fn an_adduct_left_on_auto_gives_the_registry_of_the_polarity() {
    let of = |name: Option<&str>| {
        let hp = hypo_params(&|n| (n == "adduct").then(|| name.map(|a| Value::Str(a.into())))?);
        generate_text(RULES, PARENT, "", None, &hp, &[], &[]).unwrap()
    };
    assert_eq!(of(Some("auto")), of(None));
    assert_eq!(of(Some("[M+H]+")), of(None));
    assert_ne!(of(Some("[M+NH4]+")), of(None));
}

/// Two rows with the mass of the parent in a series of three files: the parent at 5 min and a small isomer at 9 min. The third file ends at 8 min, so it
/// says nothing about the isomer (`CELL_NA`, area NaN). The time of the parent is the one of the strong row, whatever the length of a file.
#[test]
fn a_file_that_ends_early_does_not_choose_the_parent() {
    use mzlab_feat::table::{Aligned, CELL_DETECTED, CELL_NA};
    let table = |last: (f64, u8)| {
        let t = Aligned {
            n_files: 3,
            mz: vec![300.0, 300.0],
            rt: vec![5.0, 9.0],
            area: vec![9000.0, 8000.0, 7000.0, 30.0, 20.0, last.0],
            height: vec![900.0, 800.0, 700.0, 3.0, 2.0, last.0 as f32],
            apex_rt: vec![
                5.0,
                5.0,
                5.0,
                9.0,
                9.0,
                if last.0.is_nan() { f32::NAN } else { 9.0 },
            ],
            width: vec![0.2; 6],
            state: vec![
                CELL_DETECTED,
                CELL_DETECTED,
                CELL_DETECTED,
                CELL_DETECTED,
                CELL_DETECTED,
                last.1,
            ],
            ..Aligned::default()
        };
        mzlab_feat::store::write_table(&t, &Recipe::default(), &Default::default())
    };
    let whole = parent_rt(&table((10.0, CELL_DETECTED)), 300.0, &[0]).unwrap();
    let early = parent_rt(&table((f64::NAN, CELL_NA)), 300.0, &[0]).unwrap();
    assert_eq!((whole, early), (5.0, 5.0));
}

#[test]
fn a_parent_line_with_subscript_counts_is_a_formula() {
    let p = read_parent("C₁₃H₂₄N₄O₃S\n".as_bytes()).unwrap();
    assert_eq!((p.formula.as_str(), p.smiles.as_str()), ("C13H24N4O3S", ""));
    assert_eq!(read_parent(b"CC(C)O").unwrap().smiles, "CC(C)O");
}

#[test]
fn an_unknown_adduct_of_the_parent_file_is_refused_by_its_name() {
    for name in ["[M+XYZ]+", "bogus", "[M+2H]2+"] {
        let text = format!(r#"{{"formula":"C10H12O2","adduct":"{name}"}}"#);
        let e = read_parent(text.as_bytes()).err().expect("refused");
        assert_eq!(e.key, "err.adduct.unknown");
        assert!(e.params.iter().any(|(_, v)| v == name), "{name}");
    }
    let adduct = |text: &str| read_parent(text.as_bytes()).unwrap().adduct;
    assert_eq!(adduct(r#"{"formula":"C10H12O2","adduct":""}"#), "[M+H]+");
    assert_eq!(adduct(r#"{"formula":"C10H12O2","adduct":null}"#), "[M+H]+");
    assert_eq!(
        adduct(r#"{"formula":"C10H12O2","adduct":" [M+Na]+ "}"#),
        "[M+Na]+"
    );
}

//! The proofs read the imported compounds back from the registry of `tp.generate` (`registry_params`, `imported_of`): a registry made with the synthetic
//! BioTransformer output `tests/dati/biotransformer_output.csv` is accepted under its own parameters and its compounds keep their provenance; a registry
//! no run could make (a rule hypothesis taken out) is still refused.

use super::*;

const RULES: &[u8] = include_bytes!("../../../../../TP_Mine/data/regole_tp_3.json");
const CSV: &str = include_str!("../../../../../tests/dati/biotransformer_output.csv");
const PARENT: &str = "C12H17ClN2O3S";

fn parent() -> LinkParent<'static> {
    LinkParent {
        formula: PARENT,
        smiles: "",
        structure: "",
        rt: None,
        profile: "",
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

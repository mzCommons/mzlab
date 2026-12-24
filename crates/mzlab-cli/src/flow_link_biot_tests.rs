//! `tp.generate` with BioTransformer lists on its `imported` input (the synthetic `tests/dati/biotransformer_output.csv` and a list that names a product of
//! the synthetic identity series), then `tp.link@2` and `tp.filter@2` on its registry: the proofs read the imported compounds back from the registry, so the
//! plan gives the bytes of the calls of the page with the lists, and the row of the product carries the provenance. The hr `.wasm` gives the same bytes
//! (`tests/test_link_biot_wasm.py`). Skipped without python3 and numpy (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::Path;

use mzlab_feat::hypo::biot;
use mzlab_feat::interp::store;
use mzlab_feat::store::Slice;

use super::{by_hand_with, fixture, plan, series, FORMULA};

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
const OUTPUT: &str = include_str!("../../../tests/dati/biotransformer_output.csv");
/// A product of the series that a rule explains too (`+O-5H-N`): its row has a hypothesis of both sources.
pub(crate) const MINE: &str = "Metabolite ID,Molecular formula,Reaction,Enzyme(s),Biosystem,Precursor ID,SMILES\nSYN0001,C22H26N2O5S,Oxidative deamination,CYP3A4,Human,parent,CCCCNS(=O)(=O)c1ccc(cc1)C(=O)Nc1ccc(OC(=O)C2CCC2)cc1\n";

/// The plan of `flow_link_tests::plan` with `tp.generate` on the two lists before `tp.link`, and `tp.filter` after it.
pub(crate) fn plan_with_lists() -> String {
    let base = plan("{}")
        .replace(
            r#"{"name":"hyp.json","type":"transform"}"#,
            r#"{"name":"out.csv","type":"structure"},{"name":"mine.csv","type":"structure"}"#,
        )
        .replace(
            r#""hypotheses":"file:hyp.json""#,
            r#""hypotheses":"gen.hypotheses""#,
        );
    let generate = r#"{"id":"gen","step":"tp.generate@1","in":{"parent":"file:parent.json","imported":["file:out.csv","file:mine.csv"]}},"#;
    let flt = r#",{"id":"flt","step":"tp.filter@2","in":{"tp":"lnk.tp","hypotheses":"gen.hypotheses"}}]}"#;
    let at = base.find(r#"{"id":"lnk""#).unwrap();
    format!(
        "{}{generate}{}{flt}",
        &base[..at],
        base[at..].strip_suffix("]}").unwrap()
    )
}

fn run(dir: &Path) -> Result<(Vec<u8>, String), String> {
    let (done, prov) = crate::flow::run_plan(
        plan_with_lists().as_bytes(),
        dir,
        &dir.join("work"),
        2,
        None,
    )
    .map_err(|e| e.key.to_string())?;
    if !done.skipped.is_empty() || prov.contains("\"error\"") {
        return Err(prov);
    }
    let w = dir.join("work");
    Ok((
        std::fs::read(w.join("lnk.mzfeat")).unwrap(),
        std::fs::read_to_string(w.join("flt.json")).unwrap(),
    ))
}

#[test]
fn the_imported_hypotheses_are_proved_and_keep_their_provenance() {
    let Some(out) = series("biot") else { return };
    let dir = fixture(&out, &format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#), "");
    std::fs::write(dir.join("out.csv"), OUTPUT).unwrap();
    std::fs::write(dir.join("mine.csv"), MINE).unwrap();
    let (got, filtri) = run(&dir).unwrap();
    // the page made the registry with the lists, so its hypotheses hold the compounds as read, not as read back
    let imported: Vec<_> = [OUTPUT, MINE]
        .iter()
        .flat_map(|t| biot::read_csv(t).unwrap().kept)
        .collect();
    assert_eq!(got, by_hand_with(&dir, &|_| {}, RULES, &imported));
    assert!(filtri.starts_with("{\"schema\":\"filtri/1\""), "{filtri}");

    let size = got.len() as u64;
    let (_, ids) = store::read_meta(&mut Slice(&got), size).unwrap().unwrap();
    let rows: Vec<String> = ids
        .iter()
        .filter_map(|&id| store::read_row(&mut Slice(&got), size, id).unwrap())
        .collect();
    let row = rows
        .iter()
        .find(|r| r.contains("\"neutral_formula\":\"C22H26N2O5S\""))
        .expect("the product row is interpreted");
    assert!(
        row.contains("\"source\":\"rule\",\"provenance\":\"BioTransformer; reaction=Oxidative deamination; enzyme=CYP3A4; biosystem=Human; precursor=parent\""),
        "{row}"
    );
    // the structure the list gave for that product travels with it, from the list to the row of the table
    assert!(
        row.contains("\"smiles\":\"CCCCNS(=O)(=O)c1ccc(cc1)C(=O)Nc1ccc(OC(=O)C2CCC2)cc1\""),
        "{row}"
    );
    // and the predicted logP of that structure, the number Drawing gives, right after it
    let smiles = "CCCCNS(=O)(=O)c1ccc(cc1)C(=O)Nc1ccc(OC(=O)C2CCC2)cc1";
    let logp = mzlab_feat::chem::logp_pred::of(smiles).unwrap();
    assert!(
        row.contains(&format!("\"smiles\":\"{smiles}\",\"logp_pred\":{logp}")),
        "{row}"
    );
    // a product with no structure has no logP either
    assert!(
        rows.iter()
            .all(|r| r.contains("\"smiles\":\"") || !r.contains("logp_pred")),
        "a logP without a structure"
    );
    // the structure travels with the provenance: a hypothesis from a rule alone has none
    assert!(
        rows.iter()
            .all(|r| !r.contains("\"smiles\":\"") || r.contains("\"provenance\"")),
        "a row with a structure but no provenance"
    );
    assert!(
        rows.iter()
            .any(|r| r.contains("\"source\":\"rule\"") && !r.contains("\"smiles\":\"")),
        "every product of a rule carries a structure"
    );
    // a second run gives the same bytes
    assert_eq!(run(&dir).unwrap(), (got, filtri));
    let _ = std::fs::remove_dir_all(&out);
}

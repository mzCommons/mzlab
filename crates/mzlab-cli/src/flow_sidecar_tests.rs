//! Structural hypothesis sidecar for a synthetic Flow group.
use std::path::Path;

pub(super) fn check_structure_sidecar(dir: &Path) {
    use crate::flow_link_tests::{fixture, plan};
    assert!(!dir.join("run/out/tp-hypotheses.json").exists());
    // Invented graph with the same neutral formula as the synthetic parent.
    let parent = r#"{"smiles":"CCCCCCOc1ccc(NC(=O)Nc2ccc(S(=O)(=O)NCCC)cc2)cc1","rt":1}"#;
    let work = fixture(dir, parent, "");
    // Supply the known synthetic product through the imported list, keeping the standard score gates.
    std::fs::write(
        work.join("mine.csv"),
        concat!(
            "Metabolite ID,Molecular formula,Reaction,Enzyme(s),Biosystem,Precursor ID,SMILES\n",
            "SYN0001,C23H29N3O7S,Oxidation,Test,Synthetic,parent,",
            "O=CCCCCCOc1ccc(NC(=O)Nc2ccc(S(=O)(=O)NCCC)cc2C(=O)O)cc1\n"
        ),
    )
    .unwrap();
    let plan = plan("{}")
        .replace(r#"{"name":"hyp.json","type":"transform"}"#, r#"{"name":"mine.csv","type":"structure"}"#)
        .replace("file:hyp.json", "gen.hypotheses")
        .replace(r#"{"id":"lnk""#, r#"{"id":"gen","step":"tp.generate@1","in":{"parent":"file:parent.json","imported":["file:mine.csv"]}},{"id":"tpl""#);
    let out = work.join("structure");
    std::fs::create_dir_all(&out).unwrap();
    let (done, prov) = crate::flow::run_plan(plan.as_bytes(), &work, &out, 2, None).unwrap();
    assert!(
        done.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let bytes = std::fs::read(out.join("tp-hypotheses.json")).unwrap();
    let doc = mzlab_core::json::parse(&bytes).unwrap();
    assert_eq!(doc.get("schema").unwrap().str(), Some("tp-hypotheses/1"));
    let table = std::fs::read(out.join("tpl.mzfeat")).unwrap();
    let (t, _) = mzlab_feat::store::read_table(&table).unwrap();
    let rows = doc.get("rows").unwrap();
    let mut assessed = 0;
    for i in 0..t.len() {
        if let Some(h) = rows.get(&t.id(i).to_string()) {
            assert_eq!(t.tp.status[i], mzlab_feat::tp::ST_TP);
            assert!(h.get("tier").is_some());
            assessed += 1;
        }
    }
    assert!(assessed > 0);
    check_cache(&plan, &work, &out, &bytes, &table);
}

fn check_cache(plan: &str, work: &Path, out: &Path, bytes: &[u8], table: &[u8]) {
    let run = || {
        let (done, prov) =
            crate::flow::run_plan_cached(plan.as_bytes(), work, out, 2, None, Some(false)).unwrap();
        assert!(
            done.skipped.is_empty() && !prov.contains("\"error\""),
            "{prov}"
        );
        assert_eq!(std::fs::read(out.join("tpl.mzfeat")).unwrap(), table);
        prov.matches("\"cached\":true").count()
    };
    let path = out.join("tp-hypotheses.json");
    run();
    let warm = run();
    assert!(warm > 1);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(run(), warm - 1);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::write(&path, b"{}").unwrap();
    assert_eq!(run(), warm - 1);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(run(), warm);
    check_formula_only(work, out, &path);
}

fn check_formula_only(work: &Path, out: &Path, path: &Path) {
    use crate::flow_link_tests::{hypotheses, plan, FORMULA};
    std::fs::write(
        work.join("parent.json"),
        format!(r#"{{"formula":"{FORMULA}","rt":1}}"#),
    )
    .unwrap();
    std::fs::write(work.join("hyp.json"), hypotheses()).unwrap();
    let plan = plan("{}").replace(r#""lnk""#, r#""tpl""#);
    for attempt in 0..2 {
        let (done, prov) =
            crate::flow::run_plan_cached(plan.as_bytes(), work, out, 2, None, Some(false)).unwrap();
        assert!(
            done.skipped.is_empty() && !prov.contains("\"error\""),
            "{prov}"
        );
        assert!(!path.exists());
        if attempt == 1 {
            assert!(
                prov.contains("\"cached\":true") && !prov.contains("\"cached\":false"),
                "{prov}"
            );
        }
    }
}

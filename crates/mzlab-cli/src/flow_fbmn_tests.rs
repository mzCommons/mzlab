//! `export.fbmn_bundle@1` in a plan: the three files `flow run` writes are the text of the engine called by hand (and of the page's JSON), and an unwired `groups` port gives the header only.

use std::path::{Path, PathBuf};

use mzlab_feat::flow_fbmn::{bundle, bundle_json};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_fbmn_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    d
}

fn table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(2, 2);
    for (mz, rt) in [(200.1, 1.5), (250.2, 2.5)] {
        t.mz.push(mz);
        t.rt.push(rt);
        for _ in 0..2 {
            t.area.push(1e6);
            t.height.push(1e5);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    write_table(&t, &Recipe::default(), &Origin::default())
}

const MGF: &str = "BEGIN IONS\nTITLE=a.3\nPEPMASS=200.1\nRTINSECONDS=90.000\nSCANS=3\nMSLEVEL=2\nPRECURSOR_INTENSITY=30.0\nFEATURE_ID=1\n100.00000 5.0\nEND IONS\n";
const GROUPS: &str = r#"{"format":"ionnet/1","edges":[{"ID1":1,"ID2":2,"EdgeType":"MS1 correlation","Score":0.9,"Annotation":""}]}"#;

fn plan(groups: bool) -> String {
    let g = if groups {
        r#","groups":"file:g.json""#
    } else {
        ""
    };
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"t.mzfeat","type":"table"}},{{"name":"s.mgf","type":"spectra"}},{{"name":"g.json","type":"report"}}],"steps":[{{"id":"x","step":"export.fbmn_bundle@1","in":{{"table":"file:t.mzfeat","spectra":"file:s.mgf"{g}}}}}]}}"#
    )
}

fn run(d: &Path, groups: bool) -> (String, String, String) {
    let (run, prov) = crate::flow::run_plan_cached(
        plan(groups).as_bytes(),
        d,
        &d.join("work"),
        1,
        None,
        Some(false),
    )
    .unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let w = |n: &str| std::fs::read_to_string(d.join("work").join(n)).unwrap();
    (
        w("x.fbmn.quant.csv"),
        w("x.fbmn.mgf"),
        w("x.fbmn.pairs.csv"),
    )
}

#[test]
fn the_plan_writes_the_three_files_of_the_engine_and_the_page_json_says_the_same() {
    let d = dir("plan");
    let t = table();
    std::fs::write(d.join("t.mzfeat"), &t).unwrap();
    std::fs::write(d.join("s.mgf"), MGF).unwrap();
    std::fs::write(d.join("g.json"), GROUPS).unwrap();
    let by_hand = bundle(&t, MGF.as_bytes(), Some(GROUPS.as_bytes())).unwrap();
    let (q, m, p) = run(&d, true);
    assert_eq!((&q, &m, &p), (&by_hand.quant, &by_hand.mgf, &by_hand.pairs));
    let page = mzlab_core::json::parse(
        bundle_json(&t, MGF.as_bytes(), GROUPS.as_bytes())
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let get = |k: &str| page.get(k).and_then(|v| v.str()).unwrap().to_string();
    assert_eq!((q, m, p), (get("quant"), get("mgf"), get("pairs")));
    // a second run reads the cache and gives the same three files
    assert_eq!(run(&d, true).2, by_hand.pairs);
    let (_, _, none) = run(&d, false);
    assert_eq!(none, "ID1,ID2,EdgeType,Score,Annotation\n");
}

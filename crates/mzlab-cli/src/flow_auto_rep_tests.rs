//! The plan `flow auto --tp` writes when the treated files are replicates: read back as JSON, the replicate parameters of `tpq` are strings that name the files.

use super::tp_tests::{ethanol, f, run};
use mzlab_core::flow::auto::Facts;
use mzlab_core::flow::plan_json;

/// The whole plan as `flow auto --tp` writes it, read back as JSON: the parameters of the replicate rule are strings in it.
fn tpq_step(files: &[&str]) -> Option<mzlab_core::json::Value> {
    let facts: Vec<Facts> = files.iter().map(|n| f(n, "dda", "hr", 1)).collect();
    let a = run(&facts, ethanol());
    let plan = mzlab_core::json::parse(plan_json(&a.groups[0].plan).as_bytes())
        .expect("the plan of flow auto is valid JSON");
    let steps = plan.get("steps")?.arr().to_vec();
    steps
        .iter()
        .find(|s| s.get("id").and_then(|v| v.str()) == Some("tpq"))
        .cloned()
}

#[test]
fn the_plan_with_replicates_is_valid_json_with_the_lists_of_files() {
    for (files, group) in [
        (
            vec!["blank_1.mzML", "s_30min_1.mzML", "s_30min_2.mzML"],
            "s_30min_1.*,s_30min_2.*",
        ),
        (
            vec![
                "blank_1.mzML",
                "dosed_1.mzML",
                "dosed_2.mzML",
                "dosed_3.mzML",
            ],
            "dosed_1.*,dosed_2.*,dosed_3.*",
        ),
    ] {
        let step = tpq_step(&files).expect("tpq");
        let p = step.get("params").expect("params of tpq");
        assert!(p.get("da").is_none());
        let text = |k: &str| p.get(k).and_then(|v| v.str()).map(String::from);
        assert_eq!(
            p.get("replicates").and_then(|v| v.bool()),
            Some(true),
            "{files:?}"
        );
        assert_eq!(
            text("replicate_groups").as_deref(),
            Some(group),
            "{files:?}"
        );
        assert_eq!(
            text("blank_pattern").as_deref(),
            Some("blank_1.*"),
            "{files:?}"
        );
    }
    // one file per point: neither a replicate rule nor a fixed XIC window
    let p = tpq_step(&["blank_1.mzML", "s_30min_1.mzML", "s_60min_1.mzML"]).unwrap();
    assert!(p.get("params").is_none());
}

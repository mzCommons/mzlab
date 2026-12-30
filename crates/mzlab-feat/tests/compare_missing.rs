//! Synthetic partially covered rows. Every file still has a usable peak.
use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_compare::compare_text;
use mzlab_feat::flow_kinetic_class::kinetic_class_text;
use mzlab_feat::flow_trend::trend_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_NA};

fn fixture() -> (Vec<u8>, String) {
    let mut origin = Origin::default();
    let mut samples = Vec::new();
    for (i, time) in [0., 10., 10., 20., 30.].into_iter().enumerate() {
        let name = format!("f{i}.mzML");
        let sha = format!("{i:064x}");
        let mut s = Sample::new(&name, &sha, i as u32 + 1);
        s.sample_id = name.clone();
        s.set_time(Some(time), "min");
        samples.push(s);
        origin.inputs.push((name, sha));
    }
    let mut t = Aligned::with_capacity(samples.len(), 4);
    for r in 0..4 {
        t.mz.push(Default::default());
        t.rt.push(r as f64);
        for i in 0..samples.len() {
            let (state, area) = match (r, i) {
                (0, 0) | (1, 3) => (CELL_NA, 0.),
                (1, 1) | (2, 0) => (CELL_DETECTED, f64::NAN),
                (3, 0) => (CELL_ABSENT, 0.),
                _ => (CELL_DETECTED, 1e5),
            };
            t.state.push(state);
            t.area.push(area);
            t.height.push(1e5);
            t.width.push(0.1);
            t.apex_rt.push(r as f32);
        }
    }
    (
        write_table(&t, &Recipe::default(), &origin),
        to_json(&samples),
    )
}

fn doc(s: String) -> Value {
    parse(s.as_bytes()).unwrap()
}
fn rows(v: &Value) -> &[Value] {
    v.get("rows").unwrap().arr()
}

#[test]
fn a_missing_reference_has_no_class_but_a_covered_absence_can_be_new() {
    let (t, s) = fixture();
    let sm = Some(s.as_bytes());
    let params = [("pseudocount".to_string(), Value::Num(1.0))];
    let cmp = doc(compare_text(&params, "t.mzfeat", &t, sm).unwrap());
    let kin = doc(kinetic_class_text(&params, "t.mzfeat", &t, sm).unwrap());
    let trend = doc(trend_text(&params, "t.mzfeat", &t, sm, None).unwrap());
    let block =
        mzlab_feat::flow_kinetic_cols::kinetic_class_block(&params, "t.mzfeat", &t, sm, None)
            .unwrap();
    assert_eq!(
        doc(block.meta_json())
            .get("counts")
            .unwrap()
            .get("unavailable")
            .unwrap()
            .f64(),
        Some(2.)
    );
    for i in [0, 2] {
        assert_eq!(block.class[i], 4);
        for (d, key) in [(&cmp, "class"), (&kin, "class"), (&trend, "direction")] {
            assert_eq!(
                rows(d)[i].get(key).unwrap().str(),
                Some("unavailable"),
                "{i} {key}"
            );
        }
        assert!(rows(&cmp)[i].get("absent_in_reference").unwrap().is_null());
    }
    assert_eq!(rows(&cmp)[3].get("class").unwrap().str(), Some("candidate"));
    for d in [&kin, &trend] {
        let c = &rows(d)[1].get("by_condition").unwrap().arr()[0];
        for k in ["n", "mean", "times"] {
            assert_eq!(c.get(k).unwrap().arr().len(), 3);
        }
        assert_eq!(c.get("n").unwrap().arr()[1].f64(), Some(1.));
        assert_eq!(c.get("mean").unwrap().arr()[1].f64(), Some(1e5));
        assert_eq!(c.get("times").unwrap().arr()[2].f64(), Some(30.));
    }
}

#[test]
fn invalid_detected_csv_area_is_not_absence() {
    let compare = |area: &str, state: &str| {
        let csv = format!(
            "id,mz,rt,datafile:s_t0:area,datafile:s_t0:feature_state,datafile:s_t30:area,datafile:s_t30:feature_state\n1,{},4,{area},{state},500,DETECTED\n",
            std::f64::consts::PI
        );
        let params = [("pseudocount".to_string(), Value::Num(1.0))];
        compare_text(&params, "synthetic.csv", csv.as_bytes(), None)
    };
    for (area, state, expected) in [
        ("500", "DETECTED", "unchanged"),
        ("", "ABSENT", "candidate"),
    ] {
        let result = doc(compare(area, state).unwrap());
        assert_eq!(rows(&result)[0].get("class").unwrap().str(), Some(expected));
    }
    for area in ["Infinity", "NaN", "-inf", "1e999", ""] {
        assert_eq!(
            compare(area, "detected").unwrap_err().key,
            "err.compare.input"
        );
    }
}

#[test]
fn sparse_import_rejects_invalid_detections_before_comparison() {
    use mzlab_feat::import::{build, InFile};
    let import = |area: &str, state: &str| {
        let file = InFile {
            name: "synthetic.csv".into(),
            sha256: String::new(),
            text: format!(
                "id,mz,rt,datafile:s_t0:area,datafile:s_t0:feature_state,datafile:s_t30:area,datafile:s_t30:feature_state\n1,{},4,{area},{state},500,DETECTED\n",
                std::f64::consts::PI
            ),
        };
        build(&[file], 0, 0)
    };
    for area in ["Infinity", "NaN", "-inf", "1e999", ""] {
        let error = import(area, "DETECTED").err().expect("invalid detection");
        assert_eq!(error.key, "area");
        assert_eq!(error.msg, "invalid detected area at row 1, column 4");
    }
    assert!(import("500", "DETECTED").is_ok());
    assert!(import("", "ABSENT").is_ok());
}

//! `source.step` of `feature-slots/1` is read from the recipe of the `.mzfeat`: a run names a different step for the structure and for the cells, a
//! one-step table names its own step, a transition table names `chrom.transitions`, the links of `features.ms2_link` name it, no recipe names none.
//! Synthetic data only.

use mzlab_core::json::{parse, Value};
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::slots::{slots, slots_with};
use mzlab_feat::table::{Aligned, RowIdent, RowQ, CELL_DETECTED};

/// The text of a run's `Recipe` (not JSON) and the JSON recipe of a one-step table.
const RUN: &str = "mzlab-feat 1\ndetect=Params\nmode=Ion";
const SUSPECTS: &str = "{\"step\":\"tp.suspects@1\",\"polarity\":1,\"rows\":[]}";

/// One row in two timed files, detected in both, with an MS2 in the first, an M+1/M and a hypothesis behind its identity.
fn table() -> Aligned {
    let mut t = Aligned::with_capacity(2, 1);
    t.mz.push(212.5);
    t.rt.push(4.0);
    for k in 0..2 {
        t.area.push(1e5 * (1 + k) as f64);
        t.height.push(1e4);
        t.apex_rt.push(4.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    t.meta.push(&RowQ {
        rt_lo: 3.9,
        rt_hi: 4.1,
        iso_m1: 0.2,
        ms2_file: 0,
        ms2_purity: 0.8,
        ..RowQ::NONE
    });
    t.ident = RowIdent {
        neutral: vec![211.49],
        ion: vec![1],
        src: vec![3],
    };
    t
}

fn samples() -> Vec<Sample> {
    let f: Vec<(String, String)> = ["t10.mzML", "t20.mzML"]
        .iter()
        .map(|n| (n.to_string(), "00".repeat(32)))
        .collect();
    propose(&f)
}

/// `source.step` of each slot, in the order of the view (`None` for a slot that is not filled or a step that is `null`).
fn steps(doc: &str) -> Vec<(String, Option<String>)> {
    let v = parse(doc.as_bytes()).unwrap();
    v.get("slots")
        .unwrap()
        .arr()
        .iter()
        .map(|s| {
            let step = s
                .get("source")
                .and_then(|x| x.get("step"))
                .and_then(Value::str)
                .map(str::to_string);
            (s.get("slot").unwrap().str().unwrap().to_string(), step)
        })
        .collect()
}

fn step(doc: &str, slot: &str) -> Option<String> {
    steps(doc).into_iter().find(|(n, _)| n == slot).unwrap().1
}

#[test]
fn a_run_names_two_different_steps_read_from_its_recipe() {
    let d = slots(&table(), &samples(), 1, "series.mzfeat", RUN).unwrap();
    assert_eq!(step(&d, "structure").as_deref(), Some("tp.generate"));
    for s in ["xic", "kinetics", "isotopes"] {
        assert_eq!(step(&d, s).as_deref(), Some("features.align"), "{s}");
    }
    assert_eq!(step(&d, "ms2").as_deref(), Some("features.ms2_link"));
    let v = parse(d.as_bytes()).unwrap();
    assert_eq!(v.get("output").unwrap().str(), Some("series.mzfeat"));
}

#[test]
fn a_one_step_table_names_its_own_step_but_the_links_name_theirs() {
    let t = table();
    let d = slots(&t, &samples(), 1, "s.mzfeat", SUSPECTS).unwrap();
    for (slot, got) in steps(&d) {
        if !["uv", "sim", "link", "semi"].contains(&slot.as_str()) {
            assert_eq!(got.as_deref(), Some("tp.suspects"), "{slot}");
        }
    }
    let links = concat!(
        "{\"schema\":\"ms2links/1\",\"files\":[{\"file\":\"dda.mzML\",\"sha256\":\"",
        "abababababababababababababababababababababababababababababababab",
        "\",\"kind\":\"dda\",\"ms2_scans\":1,\"linked_scans\":1,\"tol\":6,\"tol_unit\":\"ppm\"}],",
        "\"links\":[{\"row\":1,\"mz\":212.5,\"rt\":4,\"file\":\"dda.mzML\",\"precursor\":212.50001,\"ce\":null,\"polarity\":1,\"apex_rt\":4.01,\"n_scans\":1,",
        "\"scans\":[7],\"dmz\":1e-05,\"drt\":0.01,\"ion\":\"[M+H]+\",\"nominal_mass\":211,\"n_parity\":\"odd\",\"by\":\"auto\"}],\"decisions\":[],\"log\":[]}\n"
    );
    let d = slots_with(&t, &samples(), 1, "s.mzfeat", SUSPECTS, links, "").unwrap();
    assert_eq!(step(&d, "ms2").as_deref(), Some("features.ms2_link"));
    assert_eq!(step(&d, "xic").as_deref(), Some("tp.suspects"));
}

#[test]
fn a_transition_table_names_chrom_transitions() {
    let mut t = table();
    t.q3.push(94.0);
    let d = slots(&t, &samples(), 1, "mrm.mzfeat", RUN).unwrap();
    for s in ["xic", "kinetics", "sim"] {
        assert_eq!(step(&d, s).as_deref(), Some("chrom.transitions"), "{s}");
    }
}

#[test]
fn a_table_without_a_recipe_names_no_step() {
    let d = slots(&table(), &samples(), 1, "", "").unwrap();
    for (slot, got) in steps(&d) {
        assert_eq!(got, None, "{slot}: no step is guessed");
    }
    assert!(d.contains("\"state\":\"filled\""));
}

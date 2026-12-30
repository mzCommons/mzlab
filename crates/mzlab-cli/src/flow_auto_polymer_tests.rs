//! `flow auto` with a polymer as the molecule of the TP option: the chain has no `tp.link` (the polymer is a solid and is not in the files), the plan passes the
//! step check, the parent file carries the cells, and what cannot be searched says why. Invented unit.

use mzlab_core::flow::auto::{compile, Auto, Facts, Options};
use mzlab_core::flow::auto_tp::{parent_json, resolve, Parent, PolymerReq, TpRequest};
use mzlab_core::flow::{auto_json, check, Platform};

fn file(name: &str, acq: &str, res: &str) -> Facts {
    Facts {
        name: name.into(),
        sha256: format!(
            "{:0>64}",
            name.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        ),
        bytes: Some(10),
        kind: "mzml".into(),
        acquisition: acq.into(),
        resolution: res.into(),
        polarity: vec![1],
        lc: "inst".into(),
        mixed: false,
        windows_ok: false,
        samples: 1,
        sample: String::new(),
        container: String::new(),
        lock_mass: String::new(),
        functions: String::new(),
        role: String::new(),
        time_min: None,
        polarity_from: String::new(),
        acquired: String::new(),
    }
}

fn request(n: &str) -> TpRequest {
    TpRequest {
        query: "*CC(Cl)*".into(),
        polymer: Some(PolymerReq {
            n: n.into(),
            ends: "H/OH;H/acid".into(),
            loss: "HCl".into(),
            ..PolymerReq::default()
        }),
        ..TpRequest::default()
    }
}

fn plan(res: &str, acq: &str, tp: TpRequest) -> Auto {
    let files = vec![file("a.mzML", acq, res), file("b.mzML", acq, res)];
    let opts = Options {
        tp: Some(tp),
        ..Options::default()
    };
    compile(&files, &opts, &crate::flow::steps()).unwrap()
}

#[test]
fn the_typed_unit_with_two_open_ends_is_the_polymer_and_the_chain_has_no_parent_to_find() {
    let a = plan("hr", "full", request("3-8"));
    let Some(Parent::Polymer(p)) = &a.tp else {
        panic!("{:?}", a.tp)
    };
    assert_eq!((p.smiles.as_str(), p.n.as_str()), ("*CC(Cl)*", "3-8"));
    let g = &a.groups[0];
    assert!(g.problems.is_empty(), "{:?}", g.problems);
    let ids: Vec<&str> = g.plan.steps.iter().map(|s| s.id.as_str()).collect();
    for id in ["tpg", "tps", "tpu", "tpq", "tpm"] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    // no row of the parent is asked for: nothing that links, judges the parent or draws its decay
    for id in ["tpl", "tpf", "tpn", "tpd", "tpp", "tpk"] {
        assert!(!ids.contains(&id), "{id} in {ids:?}");
    }
    let t = g.tp.as_ref().unwrap();
    assert_eq!((t.status, t.expected_mz, t.missing), ("planned", None, ""));
    assert!(g
        .notes
        .iter()
        .any(|n| n.contains("no signal of it is asked for")));
    assert!(check(&g.plan, &crate::flow::steps(), Platform::Native).is_empty());
}

#[test]
fn the_parent_file_holds_the_cells_and_not_a_formula() {
    let a = plan("hr", "full", request("3-8"));
    let text = parent_json(a.tp.as_ref().unwrap(), "", "chlorination").unwrap();
    assert_eq!(
        text,
        "{\"polymer\":{\"name\":\"\",\"smiles\":\"*CC(Cl)*\",\"n\":\"3-8\",\"ends\":\"H/OH;H/acid\",\"loss\":\"HCl\"},\"profile\":\"chlorination\"}\n"
    );
    let json = auto_json(&a);
    assert!(json.contains("\"state\":\"polymer\""), "{json}");
}

#[test]
fn a_unit_without_lengths_or_lengths_without_a_unit_are_said_not_guessed() {
    let none = plan("hr", "full", request(""));
    assert!(matches!(&none.tp, Some(Parent::Impossible(w)) if w.contains("chain lengths")));
    let mut r = request("3-8");
    r.query = "Polyx".into();
    assert!(matches!(resolve(&r), Parent::Impossible(w) if w.contains("repeat unit")));
    // a name with the unit as a formula
    r.polymer.as_mut().unwrap().unit = "C2H3Cl".into();
    assert!(matches!(resolve(&r), Parent::Polymer(p) if p.name == "Polyx"));
}

#[test]
fn unit_resolution_and_mrm_have_no_chain_and_say_why() {
    for (res, acq, status) in [("lr", "full", "no_parent"), ("lr", "mrm", "not_acquired")] {
        let a = plan(res, acq, request("3-8"));
        assert!(!a.groups.is_empty(), "{res} {acq}: {:?}", a.skipped);
        let t = a.groups[0].tp.as_ref().unwrap();
        assert_eq!(t.status, status);
        assert!(t.steps.is_empty());
        assert!(!a.groups[0].notes.is_empty());
    }
}

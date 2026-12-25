//! Synthetic families with two retention times and a shared fragment.
use super::tests::{case, p, run};
use mzlab_core::json::{parse, Value};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::*;
use mzlab_ops::run::table::find_mass::{search, Query};

#[test]
fn main_and_member_search_share_one_result_per_family() {
    let c = case("mass");
    let t = Aligned {
        n_files: 1,
        mz: vec![500., 600.],
        rt: vec![2., 4.],
        area: vec![100., 200.],
        height: vec![10., 20.],
        apex_rt: vec![2., 4.],
        width: vec![0.1; 2],
        state: vec![CELL_DETECTED; 2],
        member_start: vec![0, 3, 5],
        member_mz: vec![500., 250., 250.001, 600., 250.],
        member_rt: vec![2., 2., 2., 4., 4.],
        member_role: vec![ROLE_M, ROLE_ISF, ROLE_ADDUCT, ROLE_M, ROLE_ISF],
        ..Default::default()
    };
    let b = write_table(
        &t,
        &Recipe::default(),
        &Origin {
            inputs: vec![("a".into(), String::new())],
            ..Default::default()
        },
    );
    let file = p(&c, "mass.mzfeat");
    std::fs::write(&file, &b).unwrap();
    let call = |opts: &[&str]| {
        let args = ["table", "row", file.as_str(), "--json"]
            .into_iter()
            .chain(opts.iter().copied())
            .map(String::from)
            .collect::<Vec<_>>();
        run(&args)
    };
    let (code, out, err) = call(&["--mz", "250"]);
    assert_eq!(code, 0, "{err}");
    let shared = search(
        &mut Slice(&b),
        b.len() as u64,
        Query {
            mz: 250.,
            ppm: 5.,
            rt: None,
        },
    )
    .unwrap();
    assert_eq!(out.trim(), shared);
    assert_eq!(out.matches("\"id\":").count(), 2);
    assert_eq!(out.matches("\"role\":").count(), 3);
    assert!(out.contains("in_source_fragment"));
    let second = call(&["--mz", "250", "--rt", "4"]).1;
    assert!(second.contains("\"id\":2") && !second.contains("\"id\":1"));
    let main = call(&["--mz", "500"]).1;
    assert!(main.contains("\"main_match\":true"));
    assert_eq!(main.matches("\"role\":").count(), 1);
    assert_eq!(
        call(&["--mz", "250", "--ppm", "2"])
            .1
            .matches("\"role\":")
            .count(),
        2
    );
    assert!(call(&["--mz", "750"]).1.contains("\"rows\":[]"));
    for bad in [
        vec!["--mz", "0"],
        vec!["--mz", "250", "--id", "1"],
        vec!["--mz", "250", "--rt", "-1"],
        vec!["--mz", "250", "--ppm", "0"],
    ] {
        assert_eq!(call(&bad).0, 2);
    }
    std::fs::write(&file, b"id,mz,rt,area\n1,500,2,100\n").unwrap();
    assert!(call(&["--mz", "250"]).1.contains("members_unavailable"));
    std::fs::remove_dir_all(c.dir).unwrap();
}

/// A search with no `--ppm` takes the window of the resolution of the table: 0.5 Da at unit resolution, 5 ppm otherwise.
#[test]
fn a_unit_resolution_table_is_searched_within_half_a_dalton() {
    let c = case("mass_unit");
    let t = Aligned {
        n_files: 1,
        mz: vec![300.2],
        rt: vec![2.],
        area: vec![100.],
        height: vec![10.],
        apex_rt: vec![2.],
        width: vec![0.1],
        state: vec![CELL_DETECTED],
        member_start: vec![0, 1],
        member_mz: vec![300.2],
        member_rt: vec![2.],
        member_role: vec![ROLE_M],
        ..Default::default()
    };
    for (recipe, ppm, rows) in [
        (Recipe::lr(0.1, 1e3, 1e4), 0.5 / 300. * 1e6, 1),
        (Recipe::default(), 5., 0),
    ] {
        let file = p(&c, "unit.mzfeat");
        std::fs::write(&file, write_table(&t, &recipe, &Origin::default())).unwrap();
        let args = ["table", "row", file.as_str(), "--mz", "300"].map(String::from);
        let (code, out, err) = run(&args);
        assert_eq!(code, 0, "{err}");
        let v = parse(out.as_bytes()).unwrap();
        let got = v.get("ppm").and_then(Value::f64).unwrap();
        assert!((got - ppm).abs() < 1e-6, "{out}");
        assert_eq!(v.get("rows").unwrap().arr().len(), rows, "{out}");
    }
}

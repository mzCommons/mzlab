//! A repeated final precursor is ambiguous without its parent path.
use crate::extract::tests::{dir, page_routes, run};
use mzlab_core::{json::parse, routes::Query};
use std::fs;

#[test]
fn a_node_selects_the_whole_path_with_the_requested_grouping() {
    let d = dir("node_list");
    let path = d.join("nested.mzML");
    let data = include_str!("../../../tests/golden/ref/msntree_rotta/msn.mzML");
    // Change the first cycle's parent in its filter, isolation, selected ion
    // and both child paths. Keep the next cycle's parent and all children.
    fs::write(&path, data.replacen("305.1", "315.1", 5)).unwrap();
    let file = path.to_str().unwrap();
    let mut routes = page_routes(file);
    for (tol, ce) in [("nom", "1"), ("10ppm", "0"), ("0.01", "1")] {
        let text = routes
            .handle(
                "/api/msn_tree",
                &Query::parse(&format!("tol={tol}&ce={ce}")),
            )
            .unwrap()
            .unwrap();
        let tree = parse(text.as_bytes()).unwrap();
        let mut counts = vec![];
        for n in tree.get("nodes").unwrap().arr() {
            if n.get("level").unwrap().f64() != Some(3.) {
                continue;
            }
            let id = n.get("id").unwrap().str().unwrap();
            let mut args = vec!["spectrum", "list", file, "--node", id];
            if tol != "nom" {
                args.extend(["--precursor-tol", tol]);
            }
            if ce == "0" {
                args.push("--merge-energies");
            }
            let out = run(&args);
            assert_eq!(out.code, 0, "{}", out.stderr);
            let doc = parse(&out.stdout).unwrap();
            let scans = doc.get("scans").unwrap().arr();
            let nums: Vec<_> = scans
                .iter()
                .map(|row| row.get("scan_no").unwrap().f64().unwrap() as usize)
                .collect();
            assert_eq!(nums.len() as f64, n.get("n").unwrap().f64().unwrap());
            counts.push(nums.len());
            assert_eq!(nums, route_numbers(&mut routes, id, tol, ce));
            if nums.contains(&3) {
                assert_eq!(nums, vec![3]);
            }
            let csv = run(&[args.as_slice(), &["--format", "csv", "--ms-level", "3"]].concat());
            assert_eq!(csv.code, 0);
            assert_eq!(
                String::from_utf8(csv.stdout).unwrap().lines().count(),
                nums.len() + 1
            );
            args.extend(["--ms-level", "9"]);
            let absent = run(&args);
            assert_eq!(absent.code, 0);
            assert_eq!(
                parse(&absent.stdout).unwrap().get("n_scans").unwrap().f64(),
                Some(0.)
            );
        }
        counts.sort_unstable();
        assert_eq!(counts, [1, 1, 13, 13]);
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_bad_selector_never_falls_back_to_all_scans() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/golden/ref/msntree_rotta/msn.mzML"
    );
    for (extra, code) in [
        (vec!["--node", "missing"], 5),
        (vec!["--node", "missing", "--ms-level", "9"], 5),
        (vec!["--node", "missing", "--id", "test"], 2),
        (vec!["--node", "  "], 2),
        (vec!["--merge-energies"], 2),
        (vec!["--precursor-tol", "nom"], 2),
        (vec!["--node", "missing", "--precursor-tol", "0ppm"], 2),
    ] {
        let out = run(&[&["spectrum", "list", file][..], &extra].concat());
        assert_eq!(out.code, code, "{extra:?} {}", out.stderr);
    }
}

fn route_numbers(
    routes: &mut mzlab_core::routes::Routes<Vec<u8>>,
    id: &str,
    tol: &str,
    ce: &str,
) -> Vec<usize> {
    let q = crate::spectrum_cmd::query(&[
        ("level", "3".into()),
        ("filt", format!("msn:{id}")),
        ("mtol", tol.into()),
        ("mce", ce.into()),
    ]);
    let answer = routes.handle("/api/scanlist", &q).unwrap().unwrap();
    let route = parse(answer.as_bytes()).unwrap();
    route
        .get("no")
        .unwrap()
        .arr()
        .iter()
        .map(|v| v.f64().unwrap() as usize)
        .collect()
}

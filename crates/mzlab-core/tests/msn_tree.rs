//! The options of the one tree builder (`msntree_build`: tolerance, energies, blocks), `/api/msn_tree` and the filter `msn:<id>` of the other
//! routes on the committed synthetic MSn file (`tests/golden/ref/msntree_rotta`), and the parent of a node without the generation before in
//! `/api/msntree` (the nearest ancestor). Synthetic data only.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use std::path::PathBuf;

use mzlab_core::idxread::Index;
use mzlab_core::msntree::{msn_tree, TreeScan};
use mzlab_core::msntree_build::{blocks, tree_of, Grouping, Tol};
use mzlab_core::routes::{Query, Routes};
use serde_json::Value;

type Step = (f64, String, f64);

fn p(v: &[(f64, f64)]) -> Vec<Step> {
    v.iter()
        .map(|&(m, ce)| (m, "CID".to_string(), ce))
        .collect()
}

#[test]
fn tolerance_energies_and_blocks() {
    let (a, b, c) = (
        p(&[(195.0876, 30.0)]),
        p(&[(195.0880, 35.0)]),
        p(&[(195.2101, 30.0)]),
    );
    let d = p(&[(195.0876, 30.0), (138.0662, 35.0)]);
    let scans: Vec<(u8, Option<&[Step]>)> = vec![
        (1, None),
        (2, Some(&a)),
        (2, Some(&a)),
        (1, None),
        (2, Some(&a)),
        (2, Some(&b)),
        (2, Some(&c)),
        (3, Some(&d)),
        (2, Some(&a)),
    ];
    // the default is that of mzFinder: nominal masses, one energy one node
    let t = tree_of(scans.clone(), &Grouping::default());
    let ids: Vec<&str> = t.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["195@cid30", "195@cid35", "195@cid30>138@cid35"]);
    assert_eq!(t.nodes[0].scans, [1, 2, 4, 6, 8]);
    // within 0.01 Da: 195.0876 and 195.0880 are one precursor, 195.2101 another
    let da = Grouping {
        tol: Tol::Da(0.01),
        energies: true,
    };
    let t = tree_of(scans.clone(), &da);
    let ids: Vec<&str> = t.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "195.0878@cid30",
            "195.0878@cid35",
            "195.2101@cid30",
            "195.0878@cid30>138.0662@cid35"
        ]
    );
    assert_eq!((t.nodes[3].parent, t.nodes[3].skip), (Some(0), 0));
    // 10 ppm (2 mDa at m/z 195) does the same; energies merged: one node per precursor
    let ppm = Grouping {
        tol: Tol::Ppm(10.0),
        energies: false,
    };
    let t = tree_of(scans.clone(), &ppm);
    let ids: Vec<&str> = t.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        ids,
        ["195.0878@cid", "195.2101@cid", "195.0878@cid>138.0662@cid"]
    );
    assert_eq!(t.nodes[0].scans, [1, 2, 4, 5, 8]);
    assert!(t.nodes[0].key[0].2.is_nan());
    // blocks: runs with no scan of another node between them (an MS1 does not break a run)
    let t = tree_of(scans, &Grouping::default());
    assert_eq!(blocks(&t, 9)[0], [(1, 4), (6, 6), (8, 8)]);
}

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/ref/msntree_rotta")
}

fn routes() -> Routes<std::fs::File> {
    let p = golden().join("msn.mzidx");
    let len = std::fs::metadata(&p).unwrap().len();
    Routes::new(Index::open(std::fs::File::open(&p).unwrap(), len).unwrap())
}

fn get(r: &mut Routes<std::fs::File>, path: &str, q: &str) -> Value {
    serde_json::from_str(&r.handle(path, &Query::parse(q)).unwrap().unwrap()).unwrap()
}

#[test]
fn tree_route_and_node_filter() {
    let mut r = routes();
    let t = get(&mut r, "/api/msn_tree", "k=0");
    assert_eq!(t["schema"], "msn-tree/1");
    let nodes = t["nodes"].as_array().unwrap();
    assert!(nodes.len() >= 3, "{t}");
    assert_eq!(t["levels"], serde_json::json!([2, 3]));
    let tree = mzlab_core::msntree_build::tree(&r.idx.scans, &Grouping::default());
    for (n, want) in nodes.iter().zip(&tree.nodes) {
        let (id, level) = (n["id"].as_str().unwrap(), n["level"].as_u64().unwrap());
        assert_eq!(id, want.id);
        assert_eq!(n["n"].as_u64().unwrap() as usize, want.scans.len());
        // a cycled method: one block per scan
        assert_eq!(n["blocks"].as_array().unwrap().len(), want.scans.len());
        let q = format!("k=0&level={level}&filt=msn:{id}");
        let list = get(&mut r, "/api/scanlist", &q);
        let sids: Vec<usize> = list["sid"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        assert_eq!(
            sids, want.scans,
            "{id}: the scans of the filter are the scans of the node"
        );
        // the TIC of the node: one point per scan of the node, the TIC of the level at those scans
        let tic = get(&mut r, "/api/chrom", &format!("{q}&kind=tic"));
        let all = get(&mut r, "/api/chrom", &format!("k=0&level={level}&kind=tic"));
        let (rt, y) = (tic["rt"].as_array().unwrap(), tic["y"].as_array().unwrap());
        assert_eq!(rt.len(), want.scans.len());
        let at = |t: &Value| {
            all["rt"]
                .as_array()
                .unwrap()
                .iter()
                .position(|v| v == t)
                .unwrap()
        };
        let sum: f64 = y.iter().map(|v| v.as_f64().unwrap()).sum();
        let want_sum: f64 = rt.iter().map(|t| all["y"][at(t)].as_f64().unwrap()).sum();
        assert!(
            (sum - want_sum).abs() <= 1e-9 * want_sum.max(1.0),
            "{id}: {sum} against {want_sum}"
        );
        let near = get(
            &mut r,
            "/api/nearest_scan",
            &format!("k=0&level={level}&rt=0&filter=msn:{id}"),
        );
        assert_eq!(
            near["sid"].as_u64().unwrap() as usize,
            want.scans[0],
            "{id}: {near}"
        );
    }
    // energies merged: the ids lose the energy; an unknown node and a bad tolerance are keyed errors
    let merged = get(&mut r, "/api/msn_tree", "k=0&tol=0.01&ce=0");
    assert!(merged["nodes"][0]["ce"].is_null(), "{merged}");
    let err = |r: &mut Routes<std::fs::File>, q: &str| {
        r.handle("/api/scanlist", &Query::parse(q)).unwrap_err().key
    };
    assert_eq!(err(&mut r, "k=0&level=2&filt=msn:999@cid1"), "err.msn.node");
    assert_eq!(
        err(&mut r, "k=0&level=2&filt=msn:305@cid35&mtol=abc"),
        "err.msn.tol"
    );
    // without `msn:` the routes answer as before
    let plain = get(&mut r, "/api/scanlist", "k=0&level=2");
    assert_eq!(
        plain["n"].as_u64().unwrap() as usize,
        r.idx.scans.iter().filter(|s| s.level == 2).count()
    );
}

#[test]
fn msntree_hangs_a_lone_node_from_the_nearest_ancestor() {
    let paths = [
        (1u8, vec![]),
        (2, p(&[(195.0, 30.0)])),
        (4, p(&[(195.0, 30.0), (156.0, 30.0), (138.0, 35.0)])),
        (3, p(&[(195.0, 30.0), (138.0, 35.0)])),
    ];
    let scans: Vec<TreeScan> = paths
        .iter()
        .enumerate()
        .flat_map(|(i, (level, path))| {
            (0..3).map(move |k| TreeScan {
                index: i * 3 + k,
                level: *level,
                polarity: 1,
                path: path.clone(),
            })
        })
        .collect();
    let read = |_| {
        Ok((
            vec![110.0, 138.06, 156.07, 195.09],
            vec![10.0, 50.0, 30.0, 100.0],
        ))
    };
    let t: Value = serde_json::from_str(&msn_tree(&scans, read, None, 5.0).unwrap()).unwrap();
    let parents: Vec<&Value> = t["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["parent"])
        .collect();
    // 195 > 156 > 138 has no 195 > 156: its parent is 195 (node 0), not the MS1
    assert_eq!(parents, [&Value::Null, &Value::from(0), &Value::from(0)]);
}

#[test]
fn nodes_carry_the_mean_tic_per_scan() {
    let mut r = routes();
    let t = get(&mut r, "/api/msn_tree", "k=0");
    let tree = mzlab_core::msntree_build::tree(&r.idx.scans, &Grouping::default());
    for (n, want) in t["nodes"].as_array().unwrap().iter().zip(&tree.nodes) {
        let mean =
            want.scans.iter().map(|&i| r.idx.scans[i].tic).sum::<f64>() / want.scans.len() as f64;
        assert!(
            (n["tic"].as_f64().unwrap() - mean).abs() <= 0.05,
            "{}: {} vs {mean}",
            want.id,
            n["tic"]
        );
    }
}

/// The index of an mzML text.
fn index_of(text: String) -> Index<Vec<u8>> {
    let mut data = text.into_bytes();
    let size = data.len() as u64;
    let p = mzlab_core::upload::prepare(&mut data, size, "x.mzML").unwrap();
    let (b, _) = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &data, 64 << 20).unwrap();
    let size = b.len() as u64;
    Index::open(b, size).unwrap()
}

/// The same scans with no filter path (every maker but Thermo) and all the precursors listed: the same tree. With only the last precursor listed
/// the MS3 scans are counted as left out, no stage is made up.
#[test]
fn the_precursors_listed_give_the_tree_of_the_filters() {
    let text = std::fs::read_to_string(golden().join("msn.mzML")).unwrap();
    let no_filter = text.replace("@cid", "#cid");
    let first = no_filter
        .split("<precursorList count=\"1\">")
        .nth(1)
        .unwrap();
    let first = &first[..first.find("</precursorList>").unwrap()];
    let listed: Vec<String> = no_filter
        .split_inclusive("</spectrum>")
        .map(|s| match s.contains("name=\"ms level\" value=\"3\"") {
            true => s.replace(
                "<precursorList count=\"1\">",
                &format!("<precursorList count=\"2\">{first}"),
            ),
            false => s.to_string(),
        })
        .collect();
    let tree =
        |t: String| mzlab_core::msntree_build::tree(&index_of(t).scans, &Grouping::default());
    let ids = |t: &mzlab_core::msntree_build::Tree| -> Vec<_> {
        t.nodes
            .iter()
            .map(|n| (n.id.clone(), n.scans.clone()))
            .collect()
    };
    let want = tree(text);
    let got = tree(listed.concat());
    assert_eq!(ids(&got), ids(&want));
    assert_eq!((want.nodes.len(), want.discarded, got.discarded), (3, 0, 0));
    let gap = tree(no_filter);
    assert_eq!((gap.nodes.len(), gap.discarded), (1, 28), "the MS2 alone");
}

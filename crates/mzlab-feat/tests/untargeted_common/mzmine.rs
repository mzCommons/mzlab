//! Shared: the reference tables of mzmine 3.9.0 and 4.10 (`tests/data/untargeted/`), the synthetic files they come from and the comparison with them.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::untargeted::join::{Row, Rows};
use mzlab_feat::untargeted::resolve::Chrom;
use mzlab_feat::untargeted::Feature;

/// One row of a CSV by column name.
pub type Record = BTreeMap<String, String>;

pub fn csv(set: &str, name: &str) -> Vec<Record> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/untargeted")
        .join(set)
        .join(name);
    let text = std::fs::read_to_string(p).unwrap();
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    lines
        .map(|l| {
            head.iter()
                .map(|h| h.to_string())
                .zip(l.split(',').map(str::to_string))
                .collect()
        })
        .collect()
}

pub fn num(r: &Record, k: &str) -> f64 {
    r[k].parse().unwrap()
}

/// `Some(())` when the 4.10 gold data are there; otherwise says why the test is skipped.
pub fn need_gold(test: &str) -> Option<()> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/untargeted/mzmine410"
    );
    if std::path::Path::new(dir).exists() {
        return Some(());
    }
    eprintln!("SKIP {test}: tests/data/untargeted/mzmine410 is missing (the 4.10 gold data need an mzmine account: tools/bench/oro_mzmine410.py)");
    None
}

/// The mzML of the gold run, or `None` when python3 or numpy are missing.
pub fn generate() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("untargeted_oro");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/bench/oro_mzmine.py"))
        .arg("--generate")
        .arg(&dir)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    ok.then_some(dir)
}

pub fn index_of(path: &Path) -> Index<Vec<u8>> {
    let mzml = std::fs::read(path).unwrap();
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

pub fn synthetic() -> Option<Vec<Index<Vec<u8>>>> {
    // one folder per call: the tests run in parallel and each removes its own
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "mzlab_untargeted_pipe_{}_{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::SeqCst)
    ));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/bench/oro_mzmine.py"))
        .arg("--generate")
        .arg(&dir)
        .current_dir(&root)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 or numpy missing"
        );
        eprintln!("SKIP untargeted_pipeline: python3/numpy not available");
        return None;
    }
    let ixs = (1..=4)
        .map(|i| index_of(&dir.join(format!("oro_{i}.mzML"))))
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    Some(ixs)
}

/// The rows of `aligned.csv` with the cells that the join left (a detected feature with the numbers of the CSV).
pub fn rows_of(recs: &[Record], files: &[String]) -> (Vec<String>, Rows) {
    let mut ids: Vec<String> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    for r in recs {
        let at = ids.iter().position(|i| *i == r["row"]).unwrap_or_else(|| {
            ids.push(r["row"].clone());
            rows.push(Row {
                mz: num(r, "mz"),
                rt: num(r, "rt"),
                cells: vec![None; files.len()],
            });
            ids.len() - 1
        });
        let k = files.iter().position(|f| *f == r["file"]).unwrap();
        rows[at].cells[k] = Some(Feature {
            mz: num(r, "mz_file"),
            rt: num(r, "rt_file"),
            height: num(r, "height"),
            area: num(r, "area"),
            ..Feature::default()
        });
    }
    (
        ids,
        Rows {
            n_files: files.len(),
            rows,
        },
    )
}

/// Compares the cells filled by Rust with those that `gapfilled.csv` adds to `aligned.csv`; returns the number of cells filled.
pub fn check_cells(
    rows: &Rows,
    ids: &[String],
    files: &[String],
    before: &[Vec<bool>],
    gold: &[Record],
    n: usize,
) {
    // gold: the cells of gapfilled.csv that are not in aligned.csv
    let mut want: BTreeMap<(String, String), &Record> = BTreeMap::new();
    for r in gold {
        let k = files.iter().position(|f| *f == r["file"]).unwrap();
        let at = ids.iter().position(|i| *i == r["row"]).unwrap();
        if !before[at][k] {
            assert_eq!(r["state"], "ESTIMATED");
            want.insert((r["row"].clone(), r["file"].clone()), r);
        }
    }
    assert!(
        want.len() >= 3,
        "the gold data has too few gaps: {}",
        want.len()
    );
    let (mut agree, mut spurious) = (0usize, 0usize);
    for (at, row) in rows.rows.iter().enumerate() {
        for (k, c) in row.cells.iter().enumerate() {
            let Some(f) = c.as_ref().filter(|f| f.filled) else {
                continue;
            };
            match want.get(&(ids[at].clone(), files[k].clone())) {
                Some(g) => {
                    let ok = (f.area - num(g, "area")).abs() <= 6e-4 * num(g, "area")
                        && (f.height - num(g, "height")).abs() <= 6e-4 * num(g, "height")
                        && (f.rt - num(g, "rt_file")).abs() <= 1e-4
                        && (f.mz - num(g, "mz_file")).abs() <= 2e-5;
                    assert!(ok, "row {} file {}: {f:?} against {g:?}", ids[at], files[k]);
                    agree += 1;
                }
                None => spurious += 1,
            }
        }
    }
    assert_eq!(n, agree + spurious);
    assert_eq!(spurious, 0, "cells filled that mzmine leaves empty");
    assert!(
        agree as f64 >= 0.99 * want.len() as f64,
        "cells filled like mzmine: {agree} of {}",
        want.len()
    );
}

/// Groups expected from `isotopes.csv`: per file, the ids of each principal and its isotopologues, with the charge.
pub fn expected(set: &str) -> BTreeMap<String, Vec<(BTreeSet<String>, i64)>> {
    let rows = csv(set, "isotopes.csv");
    let mut out: BTreeMap<String, Vec<(BTreeSet<String>, i64)>> = BTreeMap::new();
    for r in rows.iter().filter(|r| r["role"] == "principal") {
        let mut ids: BTreeSet<String> = rows
            .iter()
            .filter(|x| x["file"] == r["file"] && x["principal"] == r["id"])
            .map(|x| x["id"].clone())
            .collect();
        ids.insert(r["id"].clone());
        out.entry(r["file"].clone())
            .or_default()
            .push((ids, r["charge"].parse().unwrap()));
    }
    out
}

/// The ions of `aligned.csv` as an `Aligned` table (one cell per file).
pub fn aligned(set: &str) -> (Aligned, Vec<Record>) {
    let rows = csv(set, "aligned.csv");
    let n = rows.iter().map(|r| num(r, "row") as usize).max().unwrap();
    let files: Vec<String> = rows
        .iter()
        .map(|r| r["file"].clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut t = Aligned::with_capacity(files.len(), n);
    t.n_files = files.len();
    for i in 1..=n {
        let mine: Vec<&Record> = rows
            .iter()
            .filter(|r| num(r, "row") as usize == i)
            .collect();
        t.mz.push(num(mine[0], "mz"));
        t.rt.push(num(mine[0], "rt"));
        for f in &files {
            let c = mine.iter().find(|r| &r["file"] == f);
            t.area.push(c.map_or(0.0, |r| num(r, "area")));
            t.height.push(c.map_or(0.0, |r| num(r, "height") as f32));
            t.apex_rt
                .push(c.map_or(f32::NAN, |r| num(r, "rt_file") as f32));
            t.width.push(0.1);
            t.state.push(if c.is_some() {
                CELL_DETECTED
            } else {
                mzlab_feat::table::CELL_ABSENT
            });
        }
    }
    (t, rows)
}

/// (file, adap id) -> chromatogram on the whole run.
pub fn chromatograms(set: &str, n: usize) -> BTreeMap<(String, String), Chrom> {
    let mut out: BTreeMap<(String, String), Chrom> = BTreeMap::new();
    for r in csv(set, "adap_scansioni.csv") {
        let c = out
            .entry((r["file"].clone(), r["id"].clone()))
            .or_insert_with(|| Chrom {
                mz: vec![0.0; n],
                y: vec![0.0; n],
            });
        let i = num(&r, "scan") as usize;
        c.mz[i] = num(&r, "mz");
        c.y[i] = num(&r, "intensity");
    }
    out
}

pub fn close_to_gold(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1.2e-3 * b.abs()
}

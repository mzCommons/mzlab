//! Files outside the kinetics (`qc`, `pool`): the table has them as columns, but the interpretation of the series must not read them. What they say
//! of a row is written apart, under `qc`, only when the run has such a file. Same synthetic series as `interp_synthetic.rs` (invented molecules);
//! skipped without python3 and numpy (`MZLAB_GOLDEN_STRICT=1` fails instead).
#![cfg(feature = "interp")]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_feat::famalign::align_families;
use mzlab_feat::family::{analyse_families, FamParams};
use mzlab_feat::interp::{run::run_to, store, Apart};
use mzlab_feat::pipeline::{analyse, Steps};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::Aligned;
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};
use mzlab_feat::trace::Params;

const PARENT: &str = r#"{"neutral":"C22H31N3O4S"}"#;
const REGISTRY: &str = r#"{"format":"hypotheses/3","hypotheses":[{"id":1,"label":"x","formula":"C25H31N3O4S","mz":470.210804,"level":3,"sources":["rule"]}]}"#;

fn series(name: &str) -> Option<PathBuf> {
    let out = std::env::temp_dir().join(format!("mzlab_feat_{name}_{}", std::process::id()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/feat_synthetic.py"))
        .arg(&out)
        .args(["--only", "identita"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 or numpy missing"
        );
        eprintln!("skipped: python3/numpy not available");
    }
    ok.then_some(out)
}

/// The table of `n` columns, every one the same synthetic file, with a block `tp/2` made by hand; returns it with the row of the product.
fn table_of(
    open: &dyn Fn(usize) -> Index<std::fs::File>,
    n: usize,
    shift: f64,
) -> (Aligned, usize) {
    let mut ix = open(0);
    let (mut f, links) = analyse(&mut ix, &Params::default(), &Steps::default()).unwrap();
    analyse_families(
        &mut ix,
        &mut f,
        &links,
        &Params::default(),
        &FamParams::default(),
    )
    .unwrap();
    let all = vec![&f; n];
    let mut t = align_families(&all, &Recipe::default().align).unwrap();
    let near = |mz: f64| {
        (0..t.len())
            .min_by(|&a, &b| (t.mz[a] - mz).abs().total_cmp(&(t.mz[b] - mz).abs()))
            .unwrap()
    };
    let (parent, product) = (near(434.2108), near(470.2108));
    t.tp = TpBlock {
        status: vec![ST_TP; t.len()],
        notes: vec![0; t.len()],
        via: vec![0; t.len()],
        kinship: vec![0; t.len()],
        parent_row: parent as u32,
        ..TpBlock::default()
    };
    t.tp.status[parent] = ST_PARENT;
    t.mz[product] += shift;
    (t, product)
}

/// The block `interp/1` of the product, the table of `n` files and the `qc` files given.
fn row_of(
    open: &dyn Fn(usize) -> Index<std::fs::File>,
    n: usize,
    qc: &[usize],
    shift: f64,
) -> Value {
    let (t, product) = table_of(open, n, shift);
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let mut sink = Vec::new();
    run_to(
        &mut Slice(&bytes),
        bytes.len() as u64,
        PARENT,
        REGISTRY,
        1,
        &mut |k| Ok(open(k)),
        &mut Vec::<Index<std::fs::File>>::new(),
        Apart { infusion: &[], qc },
        &mut sink,
    )
    .unwrap();
    let text = store::read_row(&mut Slice(&sink), sink.len() as u64, t.id(product)).unwrap();
    parse(text.expect("the product is interpreted").as_bytes()).unwrap()
}

fn len(v: &Value, key: &str) -> usize {
    v.get(key).map_or(0, |a| a.arr().len())
}

#[test]
fn a_qc_file_is_read_apart_and_leaves_the_series_as_it_was() {
    let Some(out) = series("interp_qc") else {
        return;
    };
    let open = |_: usize| {
        let f = std::fs::File::open(out.join("identita.mzidx")).unwrap();
        let size = f.metadata().unwrap().len();
        Index::open(f, size).unwrap()
    };
    let alone = row_of(&open, 1, &[], 0.0);
    let with = row_of(&open, 2, &[1], 0.0);
    let scans = |r: &Value| len(r.get("ms2").unwrap(), "scans");
    assert!(scans(&alone) > 0, "the series has MS2 of the product");
    // the second file is no part of the series: the MS2 of the row are those of the first file, the comparison with the parent too
    assert_eq!(scans(&with), scans(&alone));
    assert_eq!(with.get("vs_parent"), alone.get("vs_parent"));
    assert_eq!(with.get("change"), alone.get("change"));
    // without a qc file no key is written, so the bytes of such a run do not change
    assert!(alone.get("qc").is_none());
    // the qc file says what it holds: a peak of the row, its own MS2 scans and their comparison with the parent
    let qc = with.get("qc").expect("the evidence of the qc file");
    let f = &qc.get("files").unwrap().arr()[0];
    assert_eq!(f.get("file").and_then(|v| v.f64()), Some(1.0));
    assert_eq!(f.get("peak").and_then(|v| v.bool()), Some(true));
    assert_eq!(
        f.get("scans").and_then(|v| v.f64()).map(|n| n as usize),
        Some(scans(&alone))
    );
    assert!(qc.get("vs_parent").is_some_and(|v| v.get("ref").is_some()));
    // the same two files with none declared apart: the second one doubles the scans, which is what the roles are there to prevent
    let leaked = row_of(&open, 2, &[], 0.0);
    assert_eq!(scans(&leaked), 2 * scans(&alone));
    // control: the same row with its m/z moved by 10: no scan of the series and none of the qc file, so the evidence follows the mass and not the time
    let moved = row_of(&open, 2, &[1], 10.0);
    assert_eq!(scans(&moved), 0);
    let qc = moved
        .get("qc")
        .expect("the file is read, and says it holds nothing");
    assert_eq!(
        qc.get("files").unwrap().arr()[0]
            .get("scans")
            .and_then(|v| v.f64()),
        Some(0.0)
    );
    let _ = std::fs::remove_dir_all(&out);
}

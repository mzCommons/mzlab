//! The contaminant columns of the inclusion list: a synthetic table with two blanks and two samples holds a contaminant (present in the blanks at a level
//! close to the samples), a clean ion (absent from the blanks) and a blank-only ion; products outside the table are `unknown`; no row is ever removed.

use mzlab_feat::contaminant::{Check, DEFAULT_FOLD};
use mzlab_feat::export_inclusion_tp::{inclusion_csv_of, BlankArgs};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::samples::{propose, to_json};
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const NAMES: [&str; 4] = ["blank_1.mzML", "blank_2.mzML", "s_1.mzML", "s_2.mzML"];

/// Rows (m/z, RT, areas of the four files): a contaminant (sample 2x the blank), a clean ion, a blank-only ion, a strong ion over a weak blank.
fn bytes() -> (Vec<u8>, Vec<u8>) {
    let rows: [(f64, f64, [f64; 4]); 4] = [
        (317.1642, 6.0, [5e5, 5e5, 1e6, 9e5]),
        (333.1591, 2.0, [0.0, 0.0, 5e6, 4e6]),
        (400.0, 3.0, [1e5, 1e5, 0.0, 0.0]),
        (500.0, 4.0, [1e5, 1e5, 9e6, 8e6]),
    ];
    let mut t = Aligned::with_capacity(4, rows.len());
    for (mz, rt, areas) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let files: Vec<(String, String)> = NAMES
        .iter()
        .map(|n| (n.to_string(), "00".repeat(32)))
        .collect();
    let origin = Origin {
        inputs: files.clone(),
        ..Origin::default()
    };
    (
        write_table(&t, &Recipe::default(), &origin),
        to_json(&propose(&files)).into_bytes(),
    )
}

const PRODUCTS: &[u8] = br#"[{"formula":"C13H24N4O3S","rt":6.0},{"formula":"C13H24N4O4S","rt":2.0},{"formula":"C10H12N2O","rt":9.0}]"#;

fn list(fold: f64, tol: f64) -> String {
    let (table, samples) = bytes();
    let args = BlankArgs {
        table: &table,
        samples: &samples,
        fold,
        tol,
    };
    inclusion_csv_of(PRODUCTS, Some("[M+H]+"), 0.5, Some(args)).unwrap()
}

#[test]
fn the_contaminant_is_flagged_with_its_evidence_and_nothing_is_removed() {
    let csv = list(DEFAULT_FOLD, 0.0);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(
        lines[0],
        "m/z,charge,RT_start_min,RT_end_min,note,contaminant,blank_fold,blank_value,rule"
    );
    assert_eq!(lines.len(), 4, "one row per product, none removed");
    // by RT start: clean ion, contaminant, unknown
    assert!(
        lines[1].contains(",no,,0.0,\"row 2 not in blanks;"),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].contains(",yes,2.0,500000.0,\"row 1; blank_fold<3 mean blank area +-10 ppm\""),
        "{}",
        lines[2]
    );
    assert!(
        lines[3].contains(",unknown,,0.0,\"no table row;"),
        "{}",
        lines[3]
    );
}

#[test]
fn the_threshold_and_the_tolerance_are_parameters() {
    // fold 2 is met by the contaminant (2.0 >= 2): no longer flagged
    assert!(list(2.0, 0.0).lines().nth(2).unwrap().contains(",no,2.0,"));
    // a tolerance in Da (negative) matches the same rows
    assert!(list(DEFAULT_FOLD, -0.01)
        .lines()
        .nth(2)
        .unwrap()
        .contains("+-0.01 Da"));
    // 0.0001 ppm misses the table m/z by rounding: the ion becomes unknown
    assert!(list(DEFAULT_FOLD, 0.0001)
        .lines()
        .nth(2)
        .unwrap()
        .contains(",unknown,"));
}

#[test]
fn a_blank_only_ion_has_fold_zero_and_without_a_table_the_list_is_the_plain_one() {
    let (table, samples) = bytes();
    let c = Check::new(&table, &samples, DEFAULT_FOLD, 0.0).unwrap();
    let e = c.judge(400.0, 2.5, 3.5);
    assert_eq!((e.flag, e.fold), ("yes", Some(0.0)));
    let plain = inclusion_csv_of(PRODUCTS, Some("[M+H]+"), 0.5, None).unwrap();
    assert_eq!(
        plain.lines().next().unwrap(),
        "m/z,charge,RT_start_min,RT_end_min,note"
    );
    assert_eq!(plain.lines().count(), 4);
    assert!(Check::new(&table, &samples[..samples.len() - 10], DEFAULT_FOLD, 0.0).is_err());
}

/// A `.mzfeat` without the engine version (`crate`, the start of `recipe` and its hash), so that a release does not make the committed file old:
/// the rest of the meta and the bytes of the columns.
fn unversioned(table: &[u8]) -> (serde_json::Value, &[u8]) {
    let n = u64::from_le_bytes(table[8..16].try_into().unwrap()) as usize;
    let mut meta: serde_json::Value = serde_json::from_slice(&table[16..16 + n]).unwrap();
    let version = meta["crate"].as_str().unwrap().to_string();
    let recipe = meta["recipe"].as_str().unwrap();
    let rest = recipe.strip_prefix(&format!("crate={version} ")).unwrap();
    meta["recipe"] = rest.into();
    let m = meta.as_object_mut().unwrap();
    assert!(m.remove("crate").is_some() && m.remove("recipe_hash").is_some());
    (meta, &table[(16 + n).next_multiple_of(64)..])
}

/// The files the parity test of the site, the app and the CLI reads (`tests/test_inclusion_blank_wasm.py`): the table, its samples, the products and the
/// list the engine writes. `MZLAB_UPDATE_INCLUSION=1` rewrites them.
#[test]
fn the_committed_files_are_what_the_engine_writes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/inclusion");
    let (table, samples) = bytes();
    let csv = list(DEFAULT_FOLD, 0.0);
    if std::env::var_os("MZLAB_UPDATE_INCLUSION").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("table.mzfeat"), &table).unwrap();
        std::fs::write(dir.join("samples.json"), &samples).unwrap();
        std::fs::write(dir.join("products.json"), PRODUCTS).unwrap();
        std::fs::write(dir.join("list.csv"), &csv).unwrap();
    }
    let read =
        |n: &str| std::fs::read(dir.join(n)).expect("MZLAB_UPDATE_INCLUSION=1 writes the files");
    assert_eq!(unversioned(&read("table.mzfeat")), unversioned(&table));
    assert_eq!(read("list.csv"), csv.as_bytes());
    let args = BlankArgs {
        table: &read("table.mzfeat"),
        samples: &read("samples.json"),
        fold: DEFAULT_FOLD,
        tol: 0.0,
    };
    assert_eq!(
        inclusion_csv_of(&read("products.json"), Some("[M+H]+"), 0.5, Some(args)).unwrap(),
        csv
    );
}

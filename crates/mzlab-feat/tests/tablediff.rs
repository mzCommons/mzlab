//! `table diff` (`tablediff/1`): two synthetic tables of the same five files (one blank, four samples) holding one case of each class, with a recipe
//! value changed; the committed tables and outputs are the shared golden of the engine, the CLI (`table diff`), the app (`feat/table (kind=diff)`) and the
//! `table` `.wasm` (`tests/test_tablediff_wasm.py`). `MZLAB_UPDATE_TABLEDIFF=1 cargo test -p mzlab-feat --test tablediff` rewrites them.
mod version_free;
use version_free::version_free;

use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::tablediff::table_diff;

const FILES: usize = 5;
const UP: [f64; FILES] = [1e4, 1e6, 2e6, 4e6, 8e6];
const NAMES: [&str; FILES] = ["blank.mzML", "s1.mzML", "s2.mzML", "s3.mzML", "s4.mzML"];

fn table(rows: &[(f64, f64, [f64; FILES])]) -> Aligned {
    let mut t = Aligned::with_capacity(FILES, rows.len());
    for &(mz, rt, a) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for v in a {
            t.area.push(v);
            t.height.push((v / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    t
}

fn file(t: &Aligned, recipe: &Recipe, last: &str) -> Vec<u8> {
    let o = Origin {
        inputs: NAMES
            .iter()
            .enumerate()
            .map(|(k, n)| {
                (
                    n.to_string(),
                    if k + 1 == FILES {
                        last.to_string()
                    } else {
                        format!("{k}").repeat(64)
                    },
                )
            })
            .collect(),
        ..Origin::default()
    };
    write_table(t, recipe, &o)
}

fn x(f: f64) -> [f64; FILES] {
    UP.map(|v| v * f)
}

/// A: kept, moved, lost, split, merged (2), regrouped (2), blank_changed; B: the same molecules after a parameter change, and one gained.
fn tables(last_b: &str) -> (Vec<u8>, Vec<u8>) {
    let a = [
        (200.1000, 3.0, UP),
        (250.2000, 4.0, UP),
        (300.3000, 5.0, UP),
        (400.4000, 7.0, x(2.0)),
        (450.4500, 8.0, UP),
        (450.4502, 8.12, UP),
        (500.5000, 9.0, UP),
        (500.5001, 9.14, UP),
        (550.5500, 10.0, UP),
    ];
    let b = [
        (200.1004, 3.02, x(1.1)),
        (250.2000, 4.25, UP),
        (350.3500, 6.0, UP),
        (400.4000, 6.95, UP),
        (400.4005, 7.06, UP),
        (450.4501, 8.06, x(2.0)),
        (500.5000, 9.05, UP),
        (500.5002, 9.22, UP),
        (550.5500, 10.0, [5e5, 1e6, 1e6, 1e6, 1e6]),
    ];
    let mut rb = Recipe::default();
    rb.align.ion.ppm = 8.0;
    (
        file(&table(&a), &Recipe::default(), &"9".repeat(64)),
        file(&table(&b), &rb, last_b),
    )
}

/// `samples/1` of the five files: the first a blank, the others samples.
fn samples() -> String {
    let files: Vec<(String, String)> = NAMES
        .iter()
        .map(|n| (n.to_string(), String::new()))
        .collect();
    let mut s = mzlab_feat::samples::propose(&files);
    for (k, x) in s.iter_mut().enumerate() {
        x.kind = if k == 0 { "blank" } else { "sample" }.into();
    }
    mzlab_feat::samples::to_json(&s)
}

fn diff(
    a: &[u8],
    b: &[u8],
    params: &str,
    samples: &str,
    csv: bool,
) -> mzlab_core::error::Result<String> {
    table_diff(
        (&mut a.to_vec(), a.len() as u64),
        (&mut b.to_vec(), b.len() as u64),
        params,
        samples.as_bytes(),
        csv,
    )
}

#[test]
fn each_class_is_found_and_every_row_is_in_one_class() {
    let (a, b) = tables(&"9".repeat(64));
    let doc = diff(&a, &b, "", &samples(), false).unwrap();
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    let n = |path: &[&str]| {
        path.iter()
            .fold(&v, |x, k| x.get(k).unwrap())
            .f64()
            .unwrap() as usize
    };
    for (class, groups, ra, rb) in [
        ("kept", 1, 1, 1),
        ("moved", 1, 1, 1),
        ("gained", 1, 0, 1),
        ("lost", 1, 1, 0),
        ("split", 1, 1, 2),
        ("merged", 1, 2, 1),
        ("regrouped", 1, 2, 2),
        ("blank_changed", 1, 1, 1),
    ] {
        assert_eq!(n(&["counts", class]), groups, "{class}: {doc}");
        assert_eq!(
            (n(&["rows", "a", class]), n(&["rows", "b", class])),
            (ra, rb),
            "{class}"
        );
    }
    let sum = |side: &str| {
        [
            "kept",
            "moved",
            "gained",
            "lost",
            "split",
            "merged",
            "regrouped",
            "blank_changed",
        ]
        .iter()
        .map(|c| n(&["rows", side, c]))
        .sum::<usize>()
    };
    assert_eq!((sum("a"), sum("b")), (n(&["a", "rows"]), n(&["b", "rows"])));
    assert!(
        doc.contains(r#"{"name":"align.ion.ppm","a":"5.0","b":"8.0"}"#),
        "{doc}"
    );
    assert!(
        doc.contains(r#""area_change":{"pairs":2,"median_pct":"#),
        "{doc}"
    );
    // without samples the blank pair is plain kept
    let plain = diff(&a, &b, "", "", false).unwrap();
    assert!(
        plain.contains(r#""counts":{"kept":2,"#) && plain.contains("blank_changed not looked at"),
        "{plain}"
    );
    // wide tolerances fold the moved pair into kept
    let wide = diff(&a, &b, r#"{"rt_tol":0.3}"#, "", false).unwrap();
    assert!(
        wide.contains(r#""moved":0"#) && wide.contains(r#""written":["rt_tol"]"#),
        "{wide}"
    );
}

#[test]
fn tables_of_other_files_are_refused_unless_allowed() {
    let (a, b) = tables(&"8".repeat(64));
    let e = diff(&a, &b, "", "", false).unwrap_err();
    assert_eq!(e.key, "err.tablediff.files");
    assert!(e.params.contains(&("shared", "4".to_string())));
    let ok = diff(&a, &b, r#"{"allow_other_files":1}"#, "", false).unwrap();
    assert!(
        ok.contains(r#""same_files":false"#) && ok.contains("compared anyway"),
        "{ok}"
    );
    let cut = diff(&a[..40], &b, "", "", false).unwrap_err();
    assert_eq!(cut.key, "err.tablediff.table");
    // the message says why in words, never with the key of the read error
    assert!(cut
        .params
        .contains(&("detail", "damaged, or not a .mzfeat table".to_string())));
}

#[test]
fn the_golden_text_is_the_engine_text() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/tablediff");
    let (a, b) = tables(&"9".repeat(64));
    let doc = diff(&a, &b, "", &samples(), false).unwrap();
    let csv = diff(&a, &b, r#"{"list_kept":1}"#, &samples(), true).unwrap();
    if std::env::var_os("MZLAB_UPDATE_TABLEDIFF").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.mzfeat"), version_free(&a)).unwrap();
        std::fs::write(dir.join("b.mzfeat"), version_free(&b)).unwrap();
        std::fs::write(dir.join("samples.json"), samples()).unwrap();
        std::fs::write(dir.join("tablediff.json"), &doc).unwrap();
        std::fs::write(dir.join("tablediff.csv"), &csv).unwrap();
    }
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    assert_eq!(
        read("a.mzfeat"),
        version_free(&a),
        "the committed tables are those of this test"
    );
    assert_eq!(read("b.mzfeat"), version_free(&b));
    assert_eq!(read("samples.json"), samples().as_bytes());
    assert_eq!(
        doc.as_bytes(),
        read("tablediff.json"),
        "MZLAB_UPDATE_TABLEDIFF=1 rewrites it"
    );
    assert_eq!(csv.as_bytes(), read("tablediff.csv"));
}

#[test]
fn invalid_coordinates_are_refused() {
    let bad = file(
        &table(&[(200.0, f64::NAN, UP)]),
        &Recipe::default(),
        &"9".repeat(64),
    );
    let err = diff(&bad, &bad, "", "", false).unwrap_err();
    assert_eq!(err.key, "err.tablediff.table");
}

#[test]
fn hashed_sample_roles_ignore_dark_areas() {
    let inputs: Vec<_> = (0..FILES)
        .map(|k| (format!("renamed{k}.mzML"), format!("{k}").repeat(64)))
        .collect();
    let mut roles = mzlab_feat::samples::propose(&inputs);
    for (s, kind) in roles
        .iter_mut()
        .zip(["blank", "sample", "dark", "dark", "dark"])
    {
        s.kind = kind.into();
    }
    let make = |blank| {
        file(
            &table(&[(200.0, 5.0, [blank, 100.0, 1000.0, 1000.0, 1000.0])]),
            &Recipe::default(),
            &"4".repeat(64),
        )
    };
    let doc = diff(
        &make(10.0),
        &make(40.0),
        "",
        &mzlab_feat::samples::to_json(&roles),
        false,
    )
    .unwrap();
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    assert_eq!(
        v.get("counts").unwrap().get("blank_changed").unwrap().f64(),
        Some(1.0)
    );
}

#[test]
fn keep_valid_rows_and_report_exclusions() {
    let a = file(
        &table(&[(200.0, f64::NAN, UP), (250.0, 5.0, UP)]),
        &Recipe::default(),
        &"9".repeat(64),
    );
    let b = file(
        &table(&[(250.0, 5.0, UP)]),
        &Recipe::default(),
        &"9".repeat(64),
    );
    let doc = diff(&a, &b, "", "", false).unwrap();
    assert!(doc.contains("invalid coordinates: A=1, B=0"));
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    let counts = v.get("counts").unwrap();
    assert_eq!(counts.get("kept").unwrap().f64(), Some(1.0));
    assert_eq!(counts.get("lost").unwrap().f64(), Some(0.0));
    assert!(diff(&b, &a, "", "", true)
        .unwrap()
        .contains("invalid coordinates: A=0 B=1"));
}

#[test]
fn damaged_valued_cells_do_not_imply_a_change_in_area() {
    use mzlab_feat::table::{CELL_ABSENT, CELL_NA};
    let mut t = table(&[(200.0, 5.0, UP)]);
    let encode = |t: &Aligned| file(t, &Recipe::default(), &"9".repeat(64));
    let b = encode(&t);
    t.area[1] = f64::NAN;
    t.area[2] = f64::INFINITY;
    t.area[3] = f64::NAN;
    t.state[2] = CELL_ABSENT;
    t.state[3] = CELL_NA;
    let a = encode(&t);
    let doc = diff(&a, &b, r#"{"list_kept":1}"#, "", false).unwrap();
    assert!(doc.contains("non-finite areas: A=1, B=0"));
    assert!(doc.contains(r#""area_pct":null"#));
    assert!(doc.contains(r#""pairs":0"#));
    let csv = diff(&b, &a, "", "", true).unwrap();
    assert!(csv.contains("non-finite areas: A=0 B=1"));
    assert!(csv.trim_end().ends_with(','));
}

#[test]
fn same_hashes_with_swapped_filenames_preserve_roles() {
    let a = table(&[(200.0, 5.0, [100.0, 1000.0, 1000.0, 1000.0, 1000.0])]);
    let mut o = Origin {
        inputs: NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| (n.to_string(), i.to_string().repeat(64)))
            .collect(),
        ..Origin::default()
    };
    let mut roles = mzlab_feat::samples::propose(&o.inputs);
    for (i, s) in roles.iter_mut().enumerate() {
        s.kind = if i == 0 { "blank" } else { "sample" }.into();
    }
    let before = write_table(&a, &Recipe::default(), &o);
    o.inputs[0].0 = NAMES[1].into();
    o.inputs[1].0 = NAMES[0].into();
    let after = write_table(&a, &Recipe::default(), &o);
    let doc = diff(
        &before,
        &after,
        "",
        &mzlab_feat::samples::to_json(&roles),
        false,
    )
    .unwrap();
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    assert_eq!(
        v.get("counts").unwrap().get("kept").unwrap().f64(),
        Some(1.0)
    );
}

#[test]
fn widened_many_to_many_links_remain_ambiguous() {
    let make = |rt| {
        file(
            &table(&vec![(200.0, rt, UP); 256]),
            &Recipe::default(),
            &"4".repeat(64),
        )
    };
    let doc = diff(&make(5.0), &make(5.2), "", "", false).unwrap();
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    let counts = v.get("counts").unwrap();
    assert_eq!(counts.get("moved").unwrap().f64(), Some(0.0));
    assert_eq!(counts.get("lost").unwrap().f64(), Some(256.0));
    assert_eq!(counts.get("gained").unwrap().f64(), Some(256.0));
}

#[test]
fn unmeasured_is_not_a_drop_in_area_but_absence_is() {
    use mzlab_feat::table::{CELL_ABSENT, CELL_NA};
    let encode = |t: &Aligned| file(t, &Recipe::default(), &"9".repeat(64));
    let mut t = table(&[(200.0, 5.0, [100.0, 200.0, 0.0, 0.0, 0.0])]);
    let full = encode(&t);
    t.area[0] = f64::NAN;
    t.state[0] = CELL_NA;
    let partial = encode(&t);
    for (a, b) in [(&full, &partial), (&partial, &full)] {
        let doc = diff(a, b, r#"{"list_kept":1}"#, "", false).unwrap();
        assert!(doc.contains(r#""area_change":{"pairs":0,"median_pct":null}"#));
        assert!(doc.contains(r#""area_pct":null"#));
        assert!(doc.contains("unmeasured cells"));
        assert!(diff(a, b, "", "", true).unwrap().trim_end().ends_with(','));
    }
    t.state[0] = CELL_ABSENT;
    let doc = diff(&full, &encode(&t), "", "", false).unwrap();
    assert!(doc.contains(r#""area_change":{"pairs":1,"median_pct":-33.33}"#));
}

#[test]
fn incomplete_identities_do_not_prove_the_same_files() {
    let t = table(&[(200.0, 5.0, [100.0; 5])]);
    for inputs in [
        vec![("only-one".into(), String::new())],
        vec![(String::new(), String::new()); 5],
    ] {
        let o = Origin {
            inputs,
            ..Origin::default()
        };
        let bytes = write_table(&t, &Recipe::default(), &o);
        assert_eq!(
            diff(&bytes, &bytes, "", "", false).unwrap_err().key,
            "err.tablediff.files"
        );
        let doc = diff(&bytes, &bytes, r#"{"allow_other_files":1}"#, "", false).unwrap();
        assert!(doc.contains(r#""same_files":false"#));
    }
}

/// The tables of centroid copies take the blank from the samples of the files before them (`Origin::originals`, #7113), and stay tables of the same files.
#[test]
fn the_samples_of_the_originals_give_the_blank_of_a_table_of_copies() {
    let (a, b) = tables(&"9".repeat(64));
    let original = |k: usize| format!("{:064x}", k + 700);
    let of_copies = |bytes: &[u8]| {
        let (t, meta) = mzlab_feat::store::read_table(bytes).unwrap();
        let mut o = mzlab_feat::store::origin_from_meta(&meta);
        o.originals = (0..FILES).map(original).collect();
        write_table(&t, &Recipe::default(), &o)
    };
    let mut s = mzlab_feat::samples::from_json(samples().as_bytes()).unwrap();
    for (k, x) in s.iter_mut().enumerate() {
        x.sha256 = original(k);
    }
    let doc = mzlab_feat::samples::to_json(&s);
    let used = |a: &[u8], b: &[u8]| {
        !diff(a, b, "", &doc, false)
            .unwrap()
            .contains("blank_changed not looked at")
    };
    assert!(used(&of_copies(&a), &of_copies(&b)));
    assert!(
        !used(&a, &b),
        "an older table says nothing of its originals"
    );
}

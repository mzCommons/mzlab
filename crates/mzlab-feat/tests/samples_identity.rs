//! The role of a table column comes from the file with its SHA-256: exchanged names never turn a blank into a sample (#6748). Every value is invented.
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::blank_fold::{by_name, roles, BlankCheck};
use mzlab_feat::flow_compare::compare_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

fn sha(c: &str) -> String {
    c.repeat(64)
}

fn doc(rows: &[(&str, &str, &str)]) -> Vec<u8> {
    let all: Vec<Sample> = rows
        .iter()
        .enumerate()
        .map(|(i, (file, sha, kind))| {
            let mut s = Sample::new(file, sha, i as u32 + 1);
            s.kind = kind.to_string();
            s
        })
        .collect();
    to_json(&all).into_bytes()
}

fn inputs() -> Vec<(String, String)> {
    vec![("A.mzML".into(), sha("a")), ("B.mzML".into(), sha("b"))]
}

/// One row: 1000 in the file `a`, 10 in the file `b`.
fn table() -> Aligned {
    let mut t = Aligned::with_capacity(2, 1);
    t.mz.push(300.0);
    t.rt.push(5.0);
    for v in [1000.0, 10.0] {
        t.area.push(v);
        t.height.push(v as f32);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    t
}

#[test]
fn the_hash_decides_when_the_names_were_exchanged() {
    let (a, b) = (sha("a"), sha("b"));
    for rows in [
        [("A.mzML", &*b, "blank"), ("B.mzML", &*a, "sample")],
        [("B.mzML", &*a, "sample"), ("A.mzML", &*b, "blank")],
        // plain renames
        [("old1.mzML", &*b, "blank"), ("old2.mzML", &*a, "sample")],
    ] {
        let (blank, sample, unknown) = roles(&doc(&rows), &inputs()).unwrap();
        assert_eq!((&blank[..], &sample[..], unknown), (&[1][..], &[0][..], 0));
        let t = table();
        assert_eq!(
            BlankCheck::new(blank, sample).fold(&t, 0),
            Some((100.0, 10.0))
        );
    }
}

#[test]
fn the_name_decides_only_without_a_hash() {
    let (blank, sample, _) = roles(
        &doc(&[("A.mzML", "", "sample"), ("B.mzML", "", "blank")]),
        &inputs(),
    )
    .unwrap();
    assert_eq!((blank, sample), (vec![1], vec![0]));
    // a converted copy keeps the name and has its own hash: matched by name, and counted
    let copies = doc(&[
        ("A.mzML", &sha("c"), "sample"),
        ("B.mzML", &sha("d"), "blank"),
    ]);
    let (blank, sample, _) = roles(&copies, &inputs()).unwrap();
    assert_eq!((blank, sample), (vec![1], vec![0]));
    assert_eq!(by_name(&copies, &inputs()).unwrap(), 2);
    let own = doc(&[("A.mzML", &sha("a"), "sample"), ("B.mzML", "", "blank")]);
    assert_eq!(by_name(&own, &inputs()).unwrap(), 0);
    // the row with the name is of the file of another column
    let e = roles(
        &doc(&[
            ("A.mzML", &sha("c"), "sample"),
            ("B.mzML", &sha("a"), "blank"),
        ]),
        &inputs(),
    )
    .unwrap_err();
    assert_eq!(e.key, "error.badSamples");
    assert!(e.params.iter().any(|(k, v)| *k == "file" && v == "B.mzML"));
}

#[test]
fn samples_that_share_a_container_are_not_guessed() {
    let a = sha("a");
    let two = [("run · 1", &*a, "blank"), ("run · 2", &*a, "sample")];
    let named = [("run · 2".to_string(), a.clone())];
    let (blank, sample, _) = roles(&doc(&two), &named).unwrap();
    assert_eq!((blank.len(), sample.len()), (0, 1));
    let e = roles(&doc(&two), &[("run".to_string(), a.clone())]).unwrap_err();
    assert_eq!(e.key, "error.badSamples");
}

#[test]
fn the_internal_standard_flag_follows_the_hash() {
    let flags = |a: &str, b: &str| {
        let mut all = [Sample::new("A.mzML", a, 1), Sample::new("B.mzML", b, 2)];
        all[0].istd = true;
        mzlab_feat::massacc::istd_flags(Some(to_json(&all).as_bytes()), &inputs())
    };
    assert_eq!(flags(&sha("b"), &sha("a")).unwrap(), [false, true]);
    assert_eq!(flags("", "").unwrap(), [true, false]);
    let e = flags(&sha("c"), &sha("a")).unwrap_err();
    assert_eq!(e.key, "error.badSamples");
}

#[test]
fn the_comparison_reads_the_role_of_the_same_file() {
    let origin = Origin {
        inputs: inputs(),
        ..Origin::default()
    };
    let bytes = write_table(&table(), &Recipe::default(), &origin);
    let run = |rows: &[(&str, &str, &str)]| compare_text(&[], "t.mzfeat", &bytes, Some(&doc(rows)));
    let (a, b, c) = (sha("a"), sha("b"), sha("c"));
    let right = run(&[("A.mzML", &a, "t0"), ("B.mzML", &b, "sample")]).unwrap();
    let swapped = run(&[("A.mzML", &b, "sample"), ("B.mzML", &a, "t0")]).unwrap();
    assert_eq!(swapped, right);
    let by_name = run(&[("A.mzML", "", "t0"), ("B.mzML", "", "sample")]).unwrap();
    assert_eq!(by_name, right);
    // the raw file of a converted one has its own SHA-256
    let raw = run(&[("A.raw", &c, "t0"), ("B.raw", &c, "sample")]).unwrap();
    assert_eq!(raw, right);
    // a converted copy: the same roles, and the choice is said
    let copy = run(&[("A.mzML", &a, "t0"), ("B.mzML", &c, "sample")]).unwrap();
    assert!(copy.contains("files_by_name") && !right.contains("files_by_name"));
    let e = run(&[("A.mzML", &c, "t0"), ("B.mzML", &a, "sample")]).unwrap_err();
    assert_eq!(e.key, "err.compare.input");
    assert!(e.params.iter().any(|(_, v)| v.contains("B.mzML")));
}

/// The row `A.raw` has the bytes of the second column: without its extension it fits the first one too, and both were a blank.
#[test]
fn a_name_without_its_extension_never_takes_the_row_of_another_column() {
    use mzlab_feat::samples::{row_of, samples_of, Doubt};
    let pick = |hash: &str| {
        let all = samples_of(&doc(&[("A.raw", hash, "blank")])).unwrap();
        [0, 1].map(|k| {
            let row = row_of(&all, &inputs(), k, |s| {
                s.file.split('.').next() == inputs()[k].0.split('.').next()
            });
            row.map(|s| s.map(|s| s.kind.clone()))
        })
    };
    let blank = || Ok(Some("blank".to_string()));
    assert_eq!(pick(&sha("b")), [Err(Doubt::Exchanged), blank()]);
    // the original of a converted copy: other bytes, no other column has them
    assert_eq!(pick(&sha("c")), [blank(), Ok(None)]);
}

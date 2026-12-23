//! `file index --threads N`: the index of a Thermo `.raw` (the synthetic one of the readers' tests, invented numbers) is the same bytes whatever the
//! threads that decode its scans (`mzidx_par`); a count that is not a whole number of at least 1 is a usage error (exit 2).

use crate::execute;

fn run(args: &[&str]) -> crate::Outcome {
    execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// The bytes of the entry `file index` writes into `cache`.
fn entry(out: &[u8], cache: &std::path::Path) -> Vec<u8> {
    let doc = mzlab_core::json::parse(out).unwrap();
    let key = doc.get("files").unwrap().arr()[0]
        .get("key")
        .unwrap()
        .str()
        .unwrap()
        .to_string();
    std::fs::read(cache.join(key)).unwrap()
}

#[test]
fn the_index_is_the_same_bytes_with_any_threads() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("x.raw");
    std::fs::write(
        &f,
        crate::raw_cmd::log::tests::thermo::Raw::tsq(63, 300).bytes(),
    )
    .unwrap();
    let f = f.display().to_string();
    let mut first: Option<Vec<u8>> = None;
    for n in ["1", "4", "5", "10"] {
        let cache = d.path().join(format!("c{n}"));
        let o = run(&[
            "file",
            "index",
            &f,
            "--threads",
            n,
            "--cache",
            &cache.display().to_string(),
        ]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let b = entry(&o.stdout, &cache);
        match &first {
            None => first = Some(b),
            Some(a) => assert!(*a == b, "--threads {n}: other index bytes"),
        }
    }
    // A following MCP call in the same process restores automatic decoding.
    let o = run(&[
        "file",
        "index",
        &f,
        "--cache",
        &d.path().display().to_string(),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    assert_eq!(
        mzlab_core::mzidx_par::decoders(),
        mzlab_core::mzidx_par::decoders_for(cores)
    );
}

#[test]
fn threads_that_are_not_a_count_are_a_usage_error() {
    for n in ["0", "x", "-2"] {
        let out = run(&["file", "index", "a.mzML", "--threads", n, "--cache", "c"]);
        assert_eq!(out.code, 2, "{n}");
        assert_eq!(out.error.unwrap().key, "err.cli.indexThreads");
        assert!(out.stderr.contains("--threads needs"));
    }
}

#[test]
fn batch_one_bad_file_indexes_remaining_and_single_keeps_exit_4() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("cache");
    std::fs::create_dir(&cache).unwrap();
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/MRM-Sample-0min.mzML");
    let g1 = d.path().join("a_good.mzML");
    let bad = d.path().join("b_bad.mzML");
    let g2 = d.path().join("c_good.mzML");
    std::fs::copy(&src, &g1).unwrap();
    std::fs::write(&bad, b"NOT MZML").unwrap();
    // Slightly modify comment so g2 has its own SHA-256 cache entry.
    let mut b2 = std::fs::read(&src).unwrap();
    b2.extend_from_slice(b"<!-- second -->");
    std::fs::write(&g2, b2).unwrap();
    let (cs, g1s, bs, g2s) = (
        cache.display().to_string(),
        g1.display().to_string(),
        bad.display().to_string(),
        g2.display().to_string(),
    );

    let single = run(&["file", "index", &bs, "--cache", &cs]);
    assert_eq!(single.code, 4, "{}", single.stderr);

    let batch = run(&["file", "index", &g1s, &bs, &g2s, "--cache", &cs]);
    assert_eq!(batch.code, 1, "{}", batch.stderr);
    let doc = String::from_utf8_lossy(&batch.stdout);
    assert!(
        doc.contains("a_good.mzML") && doc.contains("c_good.mzML"),
        "{doc}"
    );
    assert!(
        doc.contains("b_bad.mzML") && doc.contains("err.file.notMzml"),
        "{doc}"
    );
    assert!(
        batch.stderr.contains("1 of 3 failed (2 indexed)"),
        "{}",
        batch.stderr
    );
    let idx_count = std::fs::read_dir(&cache)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "mzidx"))
        .count();
    assert_eq!(idx_count, 2, "both good files must be indexed");
    let report_path = d.path().join("idx_report.json");
    let rs = report_path.display().to_string();
    let bo = run(&[
        "file", "index", &g1s, &bs, &g2s, "--cache", &cs, "--out", &rs,
    ]);
    assert_eq!(bo.code, 1, "{}", bo.stderr);
    let written = std::fs::read_to_string(&report_path).unwrap();
    assert!(
        written.contains("a_good.mzML")
            && written.contains("c_good.mzML")
            && written.contains("b_bad.mzML"),
        "{written}"
    );
    // A cache path that is a file cannot be written: stop at once with exit 6.
    let bad_cache = bad.display().to_string();
    let fatal = run(&["file", "index", &g1s, &g2s, "--cache", &bad_cache]);
    assert_eq!(fatal.code, 6, "{}", fatal.stderr);
}

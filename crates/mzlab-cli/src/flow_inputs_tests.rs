//! The inputs read on several threads (`flow_inputs`): hashes in plan order, and the first input that fails in plan order is the one reported,
//! as when the files were read one at a time.

use mzlab_core::budget::sha256_hex;
use mzlab_core::flow::{FileInput, Plan};

use super::{fill_inputs, map_par};

fn files(tag: &str, n: usize) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_flow_inputs_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for k in 0..n {
        std::fs::write(
            d.join(format!("f{k}.txt")),
            format!("file {k} ").repeat(k + 1),
        )
        .unwrap();
    }
    d
}

fn plan(names: &[&str]) -> Plan {
    let inputs = names.iter().map(|n| FileInput {
        name: n.to_string(),
        ..FileInput::default()
    });
    Plan {
        inputs: inputs.collect(),
        ..Plan::default()
    }
}

#[test]
fn results_keep_the_order_of_the_items() {
    let items: Vec<u64> = (0..200).collect();
    assert_eq!(
        map_par(&items, |x| x * 3),
        (0..200).map(|x| x * 3).collect::<Vec<_>>()
    );
    assert!(map_par(&Vec::<u8>::new(), |x| *x).is_empty());
}

#[test]
fn one_item_is_read_in_place_without_a_thread() {
    // the path of WASI (`flow.wasm`), where spawning a thread fails: the caller's own thread does the work
    let me = std::thread::current().id();
    assert_eq!(
        map_par(&[7u8], |x| (*x, std::thread::current().id())),
        [(7, me)]
    );
}

#[test]
fn every_input_gets_the_hash_of_its_own_file() {
    let d = files("hash", 7);
    let names: Vec<String> = (0..7).map(|k| format!("f{k}.txt")).collect();
    let mut p = plan(&names.iter().map(String::as_str).collect::<Vec<_>>());
    p.inputs[2].ty = Some("mzml".into()); // not an mzML: no facets, as before
    fill_inputs(&mut p, |n| d.join(n)).unwrap();
    for (k, f) in p.inputs.iter().enumerate() {
        let body = std::fs::read(d.join(&names[k])).unwrap();
        assert_eq!(
            (f.sha256.as_str(), f.bytes),
            (sha256_hex(&body).as_str(), Some(body.len() as u64))
        );
    }
    assert!(p.inputs[2].observed.resolution.is_empty() && p.inputs[2].observed.polarity.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_first_input_that_fails_in_plan_order_is_reported() {
    let d = files("fail", 5);
    // f1 names a wrong hash, f3 is missing: f1 comes first
    let mut p = plan(&["f0.txt", "f1.txt", "f2.txt", "missing.txt", "f4.txt"]);
    p.inputs[1].sha256 = "0".repeat(64);
    let e = fill_inputs(&mut p, |n| d.join(n)).unwrap_err();
    assert_eq!(e.key, "err.flow.input.sha");
    assert!(e.to_string().contains("f1.txt"), "{e}");
    // the missing file first: its read error is the one reported
    let mut p = plan(&["f0.txt", "missing.txt", "f1.txt"]);
    p.inputs[2].sha256 = "0".repeat(64);
    let e = fill_inputs(&mut p, |n| d.join(n)).unwrap_err();
    assert_ne!(e.key, "err.flow.input.sha");
    assert!(e.to_string().contains("missing.txt"), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

/// The site and the app complete a downloaded library, the CLI reads it as it is: the plan of one must run with the file of the other.
#[test]
fn a_library_without_its_index_is_the_complete_library_to_a_plan() {
    use mzlab_core::budget::sha256_hex;
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    let d = files("slim_library", 1);
    let text = b"Name: Alpha\nPrecursorMZ: 251.5\nPrecursor_type: [M+H]+\nIon_mode: Positive\nNum Peaks: 2\n71.25\t40\n133.5\t100\n\n";
    let spectra = crate::flow_match::read_spectra(("lib.msp", text)).unwrap();
    let build = |slim| {
        let opts = BuildOpts {
            slim,
            ..BuildOpts::default()
        };
        build_in_memory(&spectra, opts).unwrap().0
    };
    let (full, slim) = (build(false), build(true));
    assert_ne!(full, slim);
    std::fs::write(d.join("lib.mzlib"), &slim).unwrap();
    // no hash, the complete file (plans of the site), the file itself (plans of earlier versions)
    for named in [String::new(), sha256_hex(&full), sha256_hex(&slim)] {
        let mut p = plan(&["f0.txt", "lib.mzlib"]);
        p.inputs[1].sha256 = named;
        fill_inputs(&mut p, |n| d.join(n)).unwrap();
        assert_eq!(p.inputs[1].sha256, sha256_hex(&full));
        assert_eq!(p.inputs[1].bytes, Some(full.len() as u64));
    }
    let mut p = plan(&["lib.mzlib"]);
    p.inputs[0].sha256 = "0".repeat(64);
    let e = fill_inputs(&mut p, |n| d.join(n)).unwrap_err();
    assert_eq!(e.key, "err.flow.input.sha");
    let _ = std::fs::remove_dir_all(&d);
}

fn one_step(names: &[&str], step: &str) -> Plan {
    let mut p = plan(names);
    p.steps = vec![mzlab_core::flow::Instance {
        id: "s".into(),
        step: step.into(),
        version: 1,
        algorithm: None,
        preset: None,
        label: None,
        ins: Vec::new(),
        params: Vec::new(),
        user: Vec::new(),
    }];
    p
}

#[test]
fn a_plan_that_converts_takes_the_sha1_of_its_inputs_in_the_same_read() {
    let d = files("sha1_convert", 2);
    let mut p = one_step(&["f0.txt", "f1.txt"], "convert.mzml");
    fill_inputs(&mut p, |n| d.join(n)).unwrap();
    for n in ["f0.txt", "f1.txt"] {
        let path = d.join(n);
        let (_, sha256, sha1) =
            mzlab_core::hashio::hash_read(&mut std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(crate::flow_set::known_sha1(&path), Some(sha1), "{n}");
        assert_eq!(crate::flow_set::known_sha(&path), Some(sha256), "{n}");
    }
    // a later plan that does not convert keeps the SHA-1 already taken of the same file
    let mut q = one_step(&["f0.txt"], "features.table");
    fill_inputs(&mut q, |n| d.join(n)).unwrap();
    assert!(crate::flow_set::known_sha1(&d.join("f0.txt")).is_some());
}

#[test]
fn a_plan_that_writes_no_mzml_takes_the_sha256_alone() {
    let d = files("sha1_table", 2);
    for step in ["features.detect", "index.mzidx", "import.raw"] {
        let mut p = one_step(&["f0.txt", "f1.txt"], step);
        fill_inputs(&mut p, |n| d.join(n)).unwrap();
        for (k, f) in p.inputs.iter().enumerate() {
            let path = d.join(&f.name);
            assert_eq!(
                f.sha256,
                sha256_hex(&std::fs::read(&path).unwrap()),
                "{step} {k}"
            );
            assert_eq!(crate::flow_set::known_sha(&path).as_ref(), Some(&f.sha256));
            assert_eq!(crate::flow_set::known_sha1(&path), None, "{step} {k}");
        }
    }
    assert!(crate::flow_set::wants_sha1(&one_step(
        &[],
        "spectra.msn_graph"
    )));
}

/// How many times `fill_inputs` reads a member whole for `n` samples (`NAME@ID`) of one two-member dataset.
fn member_reads(tag: &str, n: usize) -> usize {
    let d = std::env::temp_dir().join(format!("mzlab_flow_dedup_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("set.wiff"), b"wiff bytes".repeat(50)).unwrap();
    std::fs::write(d.join("set.wiff.scan"), b"scan bytes".repeat(50)).unwrap();
    let names: Vec<String> = (1..=n).map(|k| format!("set.wiff@{k}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut p = plan(&refs);
    fill_inputs(&mut p, |_| d.join("set.wiff")).unwrap();
    let count = crate::flow_set::READS
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.starts_with(&d))
        .count();
    std::fs::remove_dir_all(&d).ok();
    count
}

#[test]
fn a_dataset_is_read_once_whatever_its_sample_count() {
    let (two, eight) = (member_reads("two", 2), member_reads("eight", 8));
    assert_eq!(two, eight);
    assert_eq!(eight, 2, "each member once");
}

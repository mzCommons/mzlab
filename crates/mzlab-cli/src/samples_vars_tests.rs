//! `sample vars --read`: the instrument and the folder of real files are variables of the answer; the keys are the ones the page groups by.

use crate::execute;

fn run(args: &[&str]) -> (u8, serde_json::Value, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let v = serde_json::from_slice(&o.stdout).unwrap_or(serde_json::Value::Null);
    (o.code, v, o.stderr)
}

fn groups(v: &serde_json::Value, id: &str) -> Vec<(String, Vec<u64>)> {
    let all = v["variables"].as_array().unwrap();
    let var = all.iter().find(|x| x["id"] == id);
    var.map_or(Vec::new(), |x| {
        let of = |x: &serde_json::Value| {
            let files = x["files"].as_array().unwrap();
            let files = files.iter().map(|i| i.as_u64().unwrap()).collect();
            (x["label"].as_str().unwrap().to_string(), files)
        };
        x["values"].as_array().unwrap().iter().map(of).collect()
    })
}

#[test]
fn read_tells_the_instrument_and_the_folder() {
    let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let tmp = tempfile::tempdir().unwrap();
    let put = |dir: &str, name: &str, src: &str| {
        let d = tmp.path().join(dir);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(ex.join(src), d.join(name)).unwrap();
        d.join(name).to_string_lossy().into_owned()
    };
    let a = put("one/pos", "a.mzML", "FullScan-0min.mzML");
    let b = put("two/pos", "b.mzML", "FullScan-10min.mzML");
    let c = put("two/neg", "c.mzML", "HRMS-0min.mzML");
    let (code, v, err) = run(&["sample", "vars", &a, &b, &c, "--read"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["files"][0]["name"], "a.mzML");
    assert_eq!(
        groups(&v, "folder"),
        [
            ("neg".to_string(), vec![2]),
            ("one/pos".to_string(), vec![0]),
            ("two/pos".to_string(), vec![1])
        ]
    );
    // the same word as `file items`
    let (_, items, _) = run(&["file", "items", &a, "--no-points"]);
    let word = items["items"][0]["info"]["instrument"].as_str().unwrap();
    assert!(!word.is_empty());
    let inst = groups(&v, "instrument");
    assert_eq!(inst[0], (word.to_string(), vec![0, 1]));
    assert_eq!(inst.len(), 2, "{inst:?}");
    // the whole path is never in the answer, and without --read the files are not opened
    assert!(!v.to_string().contains(&*tmp.path().to_string_lossy()));
    let (_, plain, _) = run(&["sample", "vars", "a.mzML", "b.mzML"]);
    assert!(groups(&plain, "instrument").is_empty());
    let (code, _, err) = run(&["sample", "vars", "absent.mzML", "--read"]);
    assert_ne!(code, 0);
    assert!(err.contains("absent.mzML"), "{err}");
}

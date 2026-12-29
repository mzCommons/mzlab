//! `spectra.centroid@1` on a file that is already centroids: the steps that follow read the input itself, no second copy is written, and the record and the
//! cache say what they said with the copy.

use std::path::Path;

use crate::tests::mzml as centroid_mzml;

fn plan(rest: &str) -> String {
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"s.mzML","type":"raw"}}],"steps":[
        {{"id":"c","step":"spectra.centroid@1","in":{{"source":["file:s.mzML"]}}}}{rest}]}}"#
    )
}

fn run(d: &Path, plan: &str) -> String {
    let out = crate::flow::run_plan_cached(plan.as_bytes(), d, &d.join("w"), 1, None, Some(false));
    out.unwrap().1
}

/// How many jobs came from the cache.
fn cached(prov: &str) -> usize {
    prov.matches("\"cached\":true").count()
}

#[test]
fn a_file_of_centroids_is_read_where_it_is_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let bytes = centroid_mzml(10.0);
    let (input, copy) = (d.join("s.mzML"), d.join("w/c-s.mzML"));
    std::fs::create_dir_all(d.join("w")).unwrap();
    std::fs::write(&input, &bytes).unwrap();
    // left by an earlier run of another file: not the output of this one
    std::fs::write(&copy, b"old").unwrap();

    let chain = plan(r#",{"id":"i","step":"index.mzidx@1","in":{"source":["c.mzml"]}}"#);
    let first = run(d, &chain);
    assert!(!copy.exists(), "no second copy");
    assert!(d.join("w/i-s.mzidx").exists());
    assert!(first.contains("\"via\":\"passthrough\""), "{first}");
    assert!(first.contains("\"label\":\"c-s.mzML\""), "{first}");

    // both steps come from the cache with no copy to look at
    let again = run(d, &chain);
    assert_eq!((cached(&first), cached(&again)), (0, 2), "{again}");
    assert!(!copy.exists());

    // nobody reads the step now: its file is the result asked for, and it is a copy, not another name of the original
    let alone = run(d, &plan(""));
    assert_eq!(cached(&alone), 0, "{alone}");
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    std::fs::write(&copy, b"edited").unwrap();
    assert_eq!(std::fs::read(&input).unwrap(), bytes);
}

#[cfg(unix)]
#[test]
fn an_input_that_links_to_the_name_of_the_output_keeps_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let bytes = centroid_mzml(10.0);
    std::fs::write(d.join("c-s.mzML"), &bytes).unwrap();
    std::os::unix::fs::symlink(d.join("c-s.mzML"), d.join("s.mzML")).unwrap();
    let chain = plan(r#",{"id":"i","step":"index.mzidx@1","in":{"source":["c.mzml"]}}"#);
    crate::flow::run_plan(chain.as_bytes(), d, d, 1, None).unwrap();
    assert_eq!(std::fs::read(d.join("s.mzML")).unwrap(), bytes);
}

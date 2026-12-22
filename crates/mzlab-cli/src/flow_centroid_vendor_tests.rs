//! `spectra.centroid` on a `.wiff` of low resolution (`tools/wiff_grande.py`): its profile scans hold a few ion counts and no continuous trace, which the automatic
//! spectrum type of `file convert` calls centroids. The step must not: it reduces every scan the reader gives as profile, as the page does.

use std::path::Path;

use mzlab_core::mzml;

/// The points of every scan of the first mzML in `d` whose name starts with `start`.
fn scans(d: &Path, start: &str) -> Vec<(Vec<f64>, Vec<f32>)> {
    let f = std::fs::read_dir(d)
        .unwrap()
        .map(|f| f.unwrap().path())
        .find(|p| {
            let n = p.file_name().unwrap().to_string_lossy().into_owned();
            n.starts_with(start) && n.ends_with(".mzML")
        })
        .unwrap();
    let run = mzml::read(std::fs::read(f).unwrap().as_slice()).unwrap();
    run.spectra
        .into_iter()
        .map(|s| (s.mz, s.intensity))
        .collect()
}

#[test]
fn the_sparse_profile_scans_of_a_wiff_are_centroided_and_not_passed_through() {
    let d = std::env::temp_dir().join(format!("mzlab_flow_cen_wiff_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    if !crate::convert_fixtures::wiff(&d, "w", 1) {
        return;
    }
    let plan = |params: &str| {
        format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"w.wiff","type":"raw"}}],"steps":[
            {{"id":"c","step":"spectra.centroid@1","in":{{"source":"file:w.wiff"}},"params":{params}}}]}}"#
        )
    };
    let run = |params: &str, work: &str| {
        std::fs::create_dir_all(d.join(work)).unwrap();
        crate::flow::run_plan(plan(params).as_bytes(), &d, &d.join(work), 1, None).unwrap()
    };
    let (_, prov) = run("{}", "flow");
    assert!(
        prov.contains("\"via\": \"centroided\"") || prov.contains("\"via\":\"centroided\""),
        "{prov}"
    );
    let convert = |peaks: &str| {
        let o = crate::execute(
            &[
                "file",
                "convert",
                d.join("w.wiff").to_str().unwrap(),
                "--out",
                d.join(peaks).to_str().unwrap(),
                "--peaks",
                peaks,
            ]
            .map(String::from),
        );
        assert_eq!(o.code, 0, "{}", o.stderr);
        scans(&d.join(peaks), "w")
    };
    let (made, raw) = (scans(&d.join("flow"), "c"), convert("file"));
    assert_eq!(
        made,
        convert("mzlab"),
        "the centroids of `file convert --peaks mzlab`"
    );
    let points = |v: &[(Vec<f64>, Vec<f32>)]| v.iter().map(|s| s.0.len()).sum::<usize>();
    assert_eq!(made.len(), raw.len());
    assert!(
        points(&made) < points(&raw),
        "{} of {}",
        points(&made),
        points(&raw)
    );
    assert!(!d.join("flow/source.mzML").exists());
    // the width asked reaches the vendor file too
    let (_, prov) = run(r#"{"fwhm":0.4}"#, "wide");
    assert!(
        prov.contains("\"fwhm_basis\": \"given\"") || prov.contains("\"fwhm_basis\":\"given\""),
        "{prov}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

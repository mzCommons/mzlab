//! `spectrum match` FILE with no tolerances on a unit-resolution file.

use mzlab_core::json::parse;

use crate::extract::tests::run;
use crate::spectrum_cmd::compare_tests::mzml;
use crate::spectrum_cmd::match_tests::{library, IT, MZ};

const SET: &str = "tol=0.5,tol_unit=da,frag_da=0.5";

#[test]
fn without_tolerances_a_unit_resolution_file_is_searched_as_the_site_does() {
    // the peaks of the scan are 0.2 Da from those of the library: nothing matches within 10 ppm
    let peaks: Vec<(f64, f32)> = MZ
        .iter()
        .zip(IT)
        .map(|(m, i)| (m + 0.2, i as f32))
        .collect();
    let (d, file) = mzml("match_unit", "q.mzML", &[(1.0, 200.2, 25.0, peaks)]);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    let lib = d.join("alpha.mzlib").to_string_lossy().into_owned();
    let found = |extra: &[&str]| {
        let mut args = vec!["spectrum", "match", &file, "--rt", "1", "--lib", &lib];
        args.extend_from_slice(extra);
        let o = run(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let n = parse(&o.stdout)
            .unwrap()
            .get("compounds")
            .unwrap()
            .arr()
            .len();
        (n, o.stderr)
    };
    let (n, said) = found(&[]);
    assert_eq!(n, 1, "{said}");
    assert!(
        said.contains("precursor 0.5 Da, fragments 0.5 Da"),
        "{said}"
    );
    // what is named is kept
    let (n, said) = found(&["--set", "tol=10"]);
    assert_eq!(n, 0, "{said}");
    assert!(
        said.contains("fragments 0.5 Da") && !said.contains("precursor"),
        "{said}"
    );
    let (n, said) = found(&["--set", SET]);
    assert_eq!(n, 1, "{said}");
    assert!(!said.contains("tolerances from"), "{said}");
}

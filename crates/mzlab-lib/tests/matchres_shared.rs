//! An identity candidate that shares no peak with the query, or scores under `MIN_SCORE`, only matches the precursor mass: `min_shared` (default 1) leaves it out,
//! 0 keeps it.
#[path = "shared/spectra.rs"]
mod spectra;

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::frag_tol::FragTol;
use mzlab_lib::libset::LibSet;
use mzlab_lib::matchres::{match_query, MatchParams};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::search::{Query, Tol, MIN_SCORE};
use spectra::sp;

#[test]
fn a_precursor_only_match_is_not_a_candidate_unless_asked() {
    // one shared peak of 2 % among strong ones that the query lacks
    let mut faint = sp(
        "Faint",
        "CCCCCCCCCCCCCC-CCCCCCCCCC-N",
        &[60.1, 75.7, 95.9, 140.4],
    );
    faint.it[0] = 2.0;
    let spectra = [
        faint,
        sp("Same", "AAAAAAAAAAAAAA-AAAAAAAAAA-N", &[60.1, 80.2, 100.3]),
        sp(
            "Mass only",
            "BBBBBBBBBBBBBB-BBBBBBBBBB-N",
            &[70.7, 90.9, 130.4],
        ),
    ];
    let (bytes, _) = build_in_memory(&spectra, BuildOpts::default()).unwrap();
    let set = LibSet::new(vec![Library::open(bytes, CACHE_BYTES).unwrap()]).unwrap();
    let q = Query::new(200.1, 1, &[60.1, 80.2, 100.3], &[100.0, 100.0, 100.0]).unwrap();
    let mut p = MatchParams::new(Tol::Ppm(10.0), FragTol::from(0.01), 1);
    p.analogs = false;
    let r = match_query(&set, &q, &p).unwrap();
    let names: Vec<&str> = r.compounds.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Same"]);
    p.min_shared = 0;
    let r = match_query(&set, &q, &p).unwrap();
    assert_eq!(r.compounds.len(), 3);
    let faint = &r.compounds[1].spectra[0];
    assert_eq!((r.compounds[1].name.as_str(), faint.matched), ("Faint", 1));
    assert!(faint.score > 0.0 && faint.entropy.max(faint.cosine) < MIN_SCORE);
}

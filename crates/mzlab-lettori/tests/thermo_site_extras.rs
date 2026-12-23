#![cfg(feature = "thermo")]
//! What the mzML says of a scan besides its points is the same from the scan the site hands over (`scan_data`: no filter text) and from the whole one
//! the app and the command line read, on every file of the synthetic set.
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_core::transport::encode_extra;

#[test]
fn the_extras_do_not_depend_on_how_the_scan_was_read() {
    let mut two_analyzers = 0;
    for f in mzlab_rawsynth::set::files() {
        let set = FileSet {
            members: vec![Member {
                name: f.name.into(),
                dim: f.bytes.len() as u64,
                data: Box::new(f.bytes),
                sha1: None,
            }],
        };
        let mut l = mzlab_lettori::open(set, &Limits::sito()).expect("opens");
        for k in 0..l.index(0).expect("index").len() {
            let whole = l.scan(0, k).expect("scan");
            let light = l.scan_data(0, k).expect("points");
            let (a, b) = (l.scan_extra(0, k, &whole), l.scan_extra(0, k, &light));
            assert_eq!(encode_extra(&a), encode_extra(&b), "{} scan {k}", f.name);
            two_analyzers += usize::from(a.ic > 1);
        }
    }
    assert!(two_analyzers > 0, "a run read by two analyzers");
}

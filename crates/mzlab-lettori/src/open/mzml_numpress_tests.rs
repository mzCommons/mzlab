//! The closing tag at the end of an mzML tells a whole file from one cut short (whose TIC is rebuilt from the index).
use super::*;

#[test]
fn a_file_is_whole_when_its_root_closes() {
    let check = |s: &str| {
        let mut b = s.as_bytes().to_vec();
        let n = b.len() as u64;
        !cut_mzml(&mut b, n).unwrap()
    };
    assert!(check("<indexedmzML><mzML></mzML></indexedmzML>"));
    assert!(check(&format!("<mzML>{}</mzML>", " ".repeat(200))));
    // a hand-written example of the PSI ends with a comment
    assert!(check("<mzML></mzML>\n<!-- changes: 1 > 0 -->\n"));
    assert!(!check("<indexedmzML><mzML><run>"));
    assert!(!check("<indexedmzML><mzML></mzML><indexList>"));
    assert!(!check("<mzML></mzM"));
}

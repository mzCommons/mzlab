//! A spectrum header may state a total ion current of zero, which is not the same as stating none: a copy of the file keeps the difference.

use mzlab_core::mzml::{parse_whole, Item};

#[test]
fn a_stated_zero_total_reaches_the_copy_of_a_file() {
    for (stated, want) in [
        (None, None),
        (Some("0"), Some(0.0)),
        (Some("45"), Some(45.0)),
    ] {
        let term = stated.map_or(String::new(), |v| {
            format!(r#"<cvParam accession="MS:1000285" name="total ion current" value="{v}"/>"#)
        });
        let text = format!(
            r#"<mzML><run><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="0"><cvParam accession="MS:1000511" value="1"/>{term}</spectrum></spectrumList></run></mzML>"#
        );
        let mut got = None;
        parse_whole(text.as_bytes(), |item| {
            if let Item::Header(h) = item {
                got = Some(h.extra.tic);
            }
        })
        .unwrap();
        assert_eq!(got, Some(want), "{stated:?}");
    }
}

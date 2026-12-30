//! The total ion current of a scan is one value in `spectrum list`, `spectrum header`, the MSn tree and the TIC preview: stated, summed or unknown.

use mzlab_core::json::parse;
use mzlab_core::routes::Query;

use crate::extract::tests::{dir, page_routes, run};

fn text(o: crate::Outcome) -> String {
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

/// One scan of two peaks (10 and 20) whose header states `tic`, or no total at all.
fn one_scan(name: &str, tic: Option<&str>) -> (std::path::PathBuf, String) {
    let d = dir(name);
    let tic = tic.map_or(String::new(), |v| {
        format!(r#"<cvParam accession="MS:1000285" name="total ion current" value="{v}"/>"#)
    });
    let array = |term: &str, data: &str| {
        format!(
            r#"<binaryDataArray encodedLength="12"><cvParam accession="MS:1000521"/><cvParam accession="MS:1000576"/><cvParam accession="{term}"/><binary>{data}</binary></binaryDataArray>"#
        )
    };
    let text = format!(
        r#"<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r"><spectrumList count="1"><spectrum index="0" id="scan=1" defaultArrayLength="2"><cvParam accession="MS:1000511" value="1"/><cvParam accession="MS:1000127" value=""/>{tic}<scanList count="1"><scan><cvParam accession="MS:1000016" value="2"/></scan></scanList><binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum></spectrumList></run></mzML>"#,
        array("MS:1000514", "AADIQgAA8EI="),
        array("MS:1000515", "AAAgQQAAoEE="),
    );
    let f = d.join("one.mzML");
    std::fs::write(&f, text).unwrap();
    (d, f.to_string_lossy().into_owned())
}

#[test]
fn the_header_and_the_list_give_the_same_total() {
    for (name, stated, want, summed) in [
        ("tic_missing", None, 30.0, true),
        ("tic_stated", Some("45"), 45.0, false),
        ("tic_zero", Some("0"), 0.0, false),
    ] {
        let (d, f) = one_scan(name, stated);
        // twice: the second read uses the index the first one left
        for _ in 0..2 {
            let list = text(run(&["spectrum", "list", &f, "--json"]));
            let head = text(run(&["spectrum", "header", &f, "--scan", "1", "--json"]));
            let list = parse(list.trim().as_bytes()).unwrap();
            let row = list.get("scans").unwrap().arr()[0]
                .get("tic")
                .unwrap()
                .f64();
            let head = parse(head.trim().as_bytes()).unwrap();
            assert_eq!(row, Some(want), "{name}");
            assert_eq!(head.get("tic").unwrap().f64(), Some(want), "{name}");
            assert_eq!(head.get("tic_summed").is_some(), summed, "{name}");
        }
        let tree = page_routes(&f)
            .handle("/api/msn_tree", &Query::parse(""))
            .unwrap()
            .unwrap();
        let tree = parse(tree.as_bytes()).unwrap();
        assert_eq!(
            tree.get("ms1").unwrap().get("tic").unwrap().f64(),
            Some(want),
            "{name}"
        );
        // the file does not state it: the preview, which reads no peak, says `null`
        let info = text(run(&["raw", "info", &f, "--tic", "--json"]));
        let info = parse(info.trim().as_bytes()).unwrap();
        let first = info.get("files").unwrap().arr()[0]
            .get("tic")
            .unwrap()
            .arr()[0]
            .f64();
        assert_eq!(first, (!summed).then_some(want), "{name}");
        let _ = std::fs::remove_dir_all(d);
    }
}

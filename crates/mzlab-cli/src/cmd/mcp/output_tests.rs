use super::*;
use mzlab_core::budget::sha256_hex;
use mzlab_core::json::parse;

#[test]
fn every_share_identifies_the_full_stream() {
    let mut bytes = b"synthetic row\n".repeat(TABLES_CAP / 14 + 1);
    bytes.push(b'x');
    let expected = sha256_hex(&bytes);
    for share in [Share::None, Share::Summary, Share::Tables] {
        let result = read(bytes.as_slice(), share, 2).unwrap();
        let doc = parse(result.as_bytes()).unwrap();
        assert_eq!(doc.get("bytes").unwrap().f64(), Some(bytes.len() as f64));
        assert_eq!(doc.get("sha256").unwrap().str(), Some(expected.as_str()));
        assert!(doc.get("truncated").is_some());
        assert_eq!(result.contains("synthetic"), share != Share::None);
        assert_eq!(doc.get("preview").is_some(), share == Share::Tables);
        if share == Share::Summary {
            assert_eq!(doc.get("head").unwrap().arr().len(), 3);
        }
    }
}

#[test]
fn size_boundary_and_escaped_preview() {
    let mut bytes = vec![b'a'; TABLES_CAP];
    let full = read(bytes.as_slice(), Share::Tables, 10).unwrap();
    assert_eq!(full.as_bytes(), bytes);
    bytes.push(b'x');
    for row in bytes.chunks_mut(301) {
        row.fill(1);
        row[0] = b'\n';
    }
    let summary = read(bytes.as_slice(), Share::Summary, 200).unwrap();
    assert!(summary.len() <= SUMMARY_CAP);
    assert!(parse(summary.as_bytes())
        .unwrap()
        .get("truncated")
        .is_some());
}

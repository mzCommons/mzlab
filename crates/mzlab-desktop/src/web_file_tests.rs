use super::*;

/// zstd of `aaaa...` (4096 times), made with the program: `head -c 4096 /dev/zero | tr '\0' a | zstd -19 -c --single-thread --stream-size=4096`
const LETTERS: &[u8] = include_bytes!("../tests/data/letters.zst");

fn pack(index: &str, body: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(index.as_bytes());
    out.extend(body);
    out
}

fn open(bytes: &[u8]) -> Result<WebFile> {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join(NAME);
    std::fs::write(&f, bytes).unwrap();
    WebFile::open(&f)
}

fn good() -> Vec<u8> {
    let n = LETTERS.len();
    let mut body = LETTERS.to_vec();
    body.extend(b"plain");
    pack(
        &format!(r#"[["/index.html",0,{n},4096],["/static/a.js",{n},5,5]]"#),
        &body,
    )
}

#[test]
fn the_files_come_back() {
    let w = open(&good()).unwrap();
    assert_eq!(w.get("/index.html").unwrap(), vec![b'a'; 4096]);
    assert_eq!(w.get("/static/a.js").unwrap(), b"plain");
    assert!(w.get("/static/b.js").is_none());
    assert_eq!(w.names().count(), 2);
}

#[test]
fn a_damaged_file_is_refused_when_it_opens() {
    let g = good();
    let huge = [MAGIC, &u64::MAX.to_le_bytes(), b"[]"].concat();
    for b in [
        &b""[..],
        b"PK\x03\x04",
        &g[..12],
        &g[..40],
        &g[..g.len() - 1],
        &[&g[..], b"x"].concat(),
        &huge,
        &pack(r#"[["/a",1,1,1]]"#, b"xy"),
        &pack(r#"[["/a",0,2,1]]"#, b"xy"),
        &pack("{}", b""),
    ] {
        assert!(open(b).is_err(), "{} bytes", b.len());
    }
}

#[test]
fn a_part_that_does_not_unpack_is_missing_not_wrong() {
    let mut b = LETTERS.to_vec();
    b[0] ^= 1;
    let n = b.len();
    let w = open(&pack(&format!(r#"[["/a",0,{n},4096]]"#), &b)).unwrap();
    assert!(w.get("/a").is_none());
    let w = open(&pack(&format!(r#"[["/a",0,{n},4097]]"#), LETTERS)).unwrap();
    assert!(w.get("/a").is_none());
}

#[test]
fn the_place_in_a_bundle() {
    assert_eq!(
        beside(Path::new("/Applications/mzLab.app/Contents/MacOS/mzlab")).unwrap(),
        Path::new("/Applications/mzLab.app/Contents/Resources/web.pack")
    );
}

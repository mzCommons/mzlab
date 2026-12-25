use super::*;

/// The page of `tests/data/web`, packed by `web_file.py` (`python3 tests/test_app_web_file.py` writes it).
const PACK: &[u8] = include_bytes!("../tests/data/web.pack");

fn source(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/web")).join(name))
        .unwrap()
}

fn pack(index: &str, body: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend((index.len() as u64).to_le_bytes());
    out.extend(index.as_bytes());
    out.extend(body);
    out
}

fn read(bytes: &[u8]) -> Result<WebFile> {
    WebFile::read(Box::new(bytes.to_vec()))
}

#[test]
fn the_files_come_back() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join(NAME);
    std::fs::write(&f, PACK).unwrap();
    for w in [read(PACK).unwrap(), WebFile::open(&f).unwrap()] {
        for n in [
            "index.html",
            "static/dot.png",
            "static/empty.txt",
            "static/steps.mzML",
            "static/words.mzML",
        ] {
            assert!(w.get(&format!("/{n}")).unwrap() == source(n), "{n}");
        }
        assert!(w.get("/static/b.js").is_none());
        assert_eq!(w.names().count(), 5);
    }
}

#[test]
fn a_damaged_file_is_refused_when_it_opens() {
    let huge = [MAGIC, &u64::MAX.to_le_bytes(), b"[]"].concat();
    for b in [
        &b""[..],
        b"PK\x03\x04",
        &PACK[..12],
        &PACK[..40],
        &PACK[..PACK.len() - 1],
        &[PACK, b"x"].concat(),
        &huge,
        &pack(r#"[["/a",1,1,1,0]]"#, b"xy"),
        &pack(r#"[["/a",0,2,1,0]]"#, b"xy"),
        &pack(r#"[["/a",0,2,2,4]]"#, b"xy"),
        &pack("{}", b""),
    ] {
        assert!(read(b).is_err(), "{} bytes", b.len());
    }
}

#[test]
fn a_part_that_does_not_unpack_is_missing_not_wrong() {
    for form in 1..4 {
        let w = read(&pack(&format!(r#"[["/a",0,5,4096,{form}]]"#), b"plain")).unwrap();
        assert!(w.get("/a").is_none(), "form {form}");
    }
    // the unpacked form of an mzML cut anywhere, or with one array too many
    let good = [
        &2u32.to_le_bytes()[..],
        &3u32.to_le_bytes(),
        &0u32.to_le_bytes(),
        b"abc<x><binary></binary><binary></binary>",
    ]
    .concat();
    assert!(mzml(&good, 0, false).unwrap().starts_with(b"<x><binary>eJ"));
    (0..good.len() - 1).for_each(|n| assert!(mzml(&good[..n], 0, false).is_none(), "{n} bytes"));
    assert!(mzml(&[&good[..], HOLE].concat(), 0, false).is_none());
    assert!(mzml(&u32::MAX.to_le_bytes(), 0, true).is_none());
}

#[test]
fn the_place_in_a_bundle() {
    assert_eq!(
        beside(Path::new("/Applications/mzLab.app/Contents/MacOS/mzlab")).unwrap(),
        Path::new("/Applications/mzLab.app/Contents/Resources/web.pack")
    );
}

//! The extensions of the files a run is read from, and the name of the run without them. One list for the labels, the sample tables, the order of the runs and the
//! areas; `RUN_EXT` of `ordine.js` is the same list for the page (`tests/test_ordine.py`).

/// Raw, converted and indexed files, lower case: `T5`, `T5.mzML`, `T5.mzML.gz` and `T5.lcd` name one run.
pub const EXT: [&str; 20] = [
    "mzidx", "mzml", "mzxml", "mzdata", "mzmlb", "mz5", "mzpeak", "mzfeatf", "mgf", "raw", "wiff",
    "wiff2", "dam", "d", "cdf", "nc", "lcd", "qgd", "uimf", "gz",
];

/// The file a path names, with either separator.
#[inline(never)]
pub fn base(path: &str) -> &str {
    let at = path.bytes().rposition(|b| b == b'/' || b == b'\\');
    path.get(at.map_or(0, |i| i + 1)..).unwrap_or(path)
}

/// The name without its last extension, when that is one of `EXT`: the dot of `std_0.5ppm` and of `S1.5` stays.
#[inline(never)]
pub fn cut(name: &str) -> Option<&str> {
    let (head, ext) = name.rsplit_once('.')?;
    let known = EXT.iter().any(|e| e.eq_ignore_ascii_case(ext));
    (known && !head.is_empty()).then_some(head)
}

/// The name without folders and without the extension of the file itself: `T5.wiff.mzML` is `T5.wiff` (another file of the folder may be `T5.raw.mzML`), and a `.gz` goes
/// with the extension it covers.
pub fn label(path: &str) -> &str {
    let base = base(path);
    let head = cut(base).unwrap_or(base);
    match base.as_bytes()[head.len()..].eq_ignore_ascii_case(b".gz") {
        true => cut(head).unwrap_or(head),
        false => head,
    }
}

/// The name without folders and without any of `EXT`.
pub fn stem(path: &str) -> &str {
    let mut s = base(path);
    while let Some(head) = cut(s) {
        s = head;
    }
    s
}

/// Is it the name of a file that holds a run? Not an index, a feature table, a method, or a `.wiff2` alone, which is encrypted.
pub fn is_run(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((head, e)) if e.eq_ignore_ascii_case("gz") => is_run(head),
        Some((_, e)) => {
            let other = ["mzidx", "mzfeatf", "dam", "wiff2"];
            cut(name).is_some() && !other.iter().any(|o| o.eq_ignore_ascii_case(e))
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_run, label, stem};

    #[test]
    fn every_format_gives_the_name_of_the_run() {
        for e in super::EXT {
            assert_eq!(stem(&format!("lab/x y/S1.5.{e}")), "S1.5");
            assert_eq!(stem(&format!("S1.{}.mzML.mzidx", e.to_uppercase())), "S1");
        }
        assert_eq!(stem("std_0.5ppm"), "std_0.5ppm");
        assert_eq!(stem("C:\\a\\run.mzML.gz"), "run");
        assert_eq!(stem(".raw"), ".raw");
        assert_eq!(label("a/T5.wiff.mzML"), "T5.wiff");
        assert_eq!(label("T5.mzXML.GZ"), "T5");
        assert_eq!(label("T5.lcd"), "T5");
        assert!(["a.lcd", "a.mzML.gz", "a.d"].into_iter().all(is_run));
        assert!(!["a.mzidx", "a.tar.gz", "a", "a.csv", ".raw"]
            .into_iter()
            .any(is_run));
    }
}

//! A whole mzXML, mzML or CDF under the name of another format (public archives keep some as `.raw`) opens by its content: the member takes the name the format goes by, and the
//! reader that knows it then finds it. On the page `openFormats` of `upload-helpers.js` does the same before the module is chosen.

use mzlab_core::readers::{FileSet, ReaderEntry};

/// The ends of a name that already says how the file is read: the same ones as on the page.
const NOT_LOOKED_AT: [&str; 4] = ["mzml", "gz", "zip", "scan"];

/// The reader for the only file of `fs`, renamed after what it holds; `None` (and the name as it was) when its start is of no open format or no reader takes it.
pub(crate) fn by_content(fs: &mut FileSet) -> Option<&'static ReaderEntry> {
    let [only] = fs.members.as_slice() else {
        return None;
    };
    let given = only.name.clone();
    let end = given.rsplit('.').next().unwrap_or("");
    if NOT_LOOKED_AT.iter().any(|e| end.eq_ignore_ascii_case(e)) {
        return None;
    }
    let kind = crate::open_kind(&fs.testa(0, 4096))?;
    let base = given.rfind(['/', '\\']).map_or(0, |i| i + 1);
    let stem = given[base..]
        .rfind('.')
        .filter(|&i| i > 0)
        .map_or(given.len(), |i| base + i);
    fs.members[0].name = format!("{}.{}", &given[..stem], kind);
    // the plain mzML has no reader of its own here (the engine reads it): the one of an mzML called `.xml` takes any
    let plain = (kind == "mzML").then_some(&crate::open::mzml_xml::ENTRY);
    let found = crate::riconosci(fs).or(plain);
    if found.is_none() {
        fs.members[0].name = given;
    }
    found
}

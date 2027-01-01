//! The file name of an index: the name of the mzML, unless that is so long that the suffixes of the index files (`.mzidx.<n>.sp.part`) would pass
//! the 255 bytes a file system allows. Then it is the start of the name and a hash, and `<stem>.name` beside the index holds the whole name.

use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::path::Path;

/// The longest name used as it is: 255 bytes less room for the longest suffix of an index file.
const LONGEST: usize = 223;
/// Bytes of the name a short stem starts with.
const START: usize = 150;

/// The stem of the index files of `name` in the folder `dir`.
pub(super) fn stem<'a>(dir: &Path, name: &'a str) -> Cow<'a, str> {
    if name.len() <= LONGEST {
        return Cow::Borrowed(name);
    }
    let mut cut = START;
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    let hash: String = Sha256::digest(name.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let stem = format!("{}~{hash}", &name[..cut]);
    let beside = dir.join(format!("{stem}.name"));
    if !beside.exists() {
        // if this write fails the list shows the stem: the index itself is still built and read
        let _ = std::fs::write(beside, name);
    }
    Cow::Owned(stem)
}

/// The name of the mzML of the index files named `stem`.
pub(super) fn full(dir: &Path, stem: &str) -> String {
    let beside = (stem.len() > START && stem.contains('~'))
        .then(|| std::fs::read_to_string(dir.join(format!("{stem}.name"))).ok())
        .flatten();
    beside.unwrap_or_else(|| stem.to_string())
}

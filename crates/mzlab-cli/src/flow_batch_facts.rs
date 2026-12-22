//! Facts of one file and of one library for `flow batch`: the same reading of `file info` that `flow auto` does (kept apart so the two
//! commands do not share a file while both change; merge them once `flow auto` settles).

use std::path::Path;

use mzlab_core::flow::auto::{Facts, Library};

use crate::Outcome;

/// One value of `file info` of a file, as the facts the compiler needs.
pub(super) fn facts_of(path: &Path) -> Result<Facts, Outcome> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let o = crate::file_info_cmd::run(vec![path.to_string_lossy().into_owned()]);
    if o.code != 0 {
        return Err(o);
    }
    let kind = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mzml"))
    {
        "mzml"
    } else {
        "raw"
    };
    let mut f = mzlab_core::flow::facts_of_info(&name, kind, None, &o.stdout)
        .map_err(|e| Outcome::fail_error(&e))?;
    // the hash the runner checks: a lone file hashes as its bytes, a dataset of several members (a `.d` folder, a `.wiff` with its scans) as the list of its members
    if let Ok((bytes, sha)) = crate::flow_set::digest_for(path, false) {
        (f.bytes, f.sha256) = (Some(bytes), sha);
    }
    Ok(f)
}

pub(super) fn library_of(path: &Path) -> Result<Library, Outcome> {
    let sha = std::fs::File::open(path)
        .and_then(mzlab_core::budget::sha256_hex_read)
        .map_err(|e| Outcome::fail(&format!("{}: {e}", path.display())))?;
    Ok(Library {
        name: path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        sha256: sha,
        bytes: std::fs::metadata(path).ok().map(|m| m.len()),
    })
}

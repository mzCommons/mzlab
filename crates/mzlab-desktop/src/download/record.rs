//! The last step of an install: the library and its record (`.mzlab/<file>.pkg.json`) change together. The record is written beside first, so a full disk stops
//! the install while the old pair is still whole; the two steps after it only rename. The page does the same (`CARTELLA_PAIR` in libreria-cartella.js).

use super::{DlError, Package, META};
use crate::libraries::Folder;

fn text(pkg: &Package, sha256: &str, size: u64, mtime: i64) -> String {
    let (pos, neg) = match pkg.polarity {
        1 => (pkg.spectra, 0),
        -1 => (0, pkg.spectra),
        _ => (0, 0),
    };
    serde_json::json!({
        "id": pkg.id, "version": pkg.version, "sha256": sha256, "size": size, "mtime": mtime,
        "info": {"n": pkg.spectra, "pos": pos, "neg": neg, "dropped": 0, "peaks": pkg.peaks, "date": mtime}
    })
    .to_string()
}

/// `new_rel` (verified, `sha256`) takes the place of the installed library of `pkg`.
pub(super) fn swap(
    folder: &Folder,
    pkg: &Package,
    new_rel: &str,
    sha256: &str,
) -> Result<(), DlError> {
    let file = format!("{}.mzlib", pkg.id);
    let side = format!("{META}/{file}.pkg.json");
    let staged = format!("{side}.new");
    let clean = |e: mzlab_core::Error, names: &[&str]| {
        for n in names {
            let _ = folder.remove(n);
        }
        DlError::io(e.key)
    };
    let part = format!("{staged}.part");
    // a rename keeps the date, so the record can name it before the swap
    let st = folder.stat(new_rel).map_err(|e| clean(e, &[new_rel]))?;
    let json = text(pkg, sha256, st.size, st.mtime);
    let put = |rel: &str| folder.put(rel, 0, json.len() as u64, json.as_bytes());
    put(&staged).map_err(|e| clean(e, &[&staged, &part, new_rel]))?;
    folder
        .rename(new_rel, &file)
        .map_err(|e| clean(e, &[&staged]))?;
    if folder.rename(&staged, &side).is_err() {
        // the old record would call the new file damaged
        let _ = folder.remove(&side);
        let _ = folder.remove(&staged);
        put(&side).map_err(|e| DlError::io(e.key))?;
    }
    Ok(())
}

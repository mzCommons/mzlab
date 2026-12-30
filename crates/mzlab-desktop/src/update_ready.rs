//! The pages that wait for the next start (`web.ready/`, written by `stage`) and the rule for pages and program that change together: downloaded
//! pages stay with a new program only if they are newer than its own and complete with it, so one restart brings both.

use super::*;

pub(super) const DIR: &str = "web.ready";

/// Was `m` made after `than`? No answer (a copy that says no time) counts as no.
fn newer(m: &Manifest, than: &Manifest) -> bool {
    matches!((m.built, than.built), (Some(a), Some(b)) if a > b)
}

/// The page as published: `patch_index` taken back.
pub(super) fn unpatched(html: &str) -> String {
    html.replacen(CSP_EXTRA, "", 1)
        .replacen(SHIM_TAG, "", 1)
        .replacen(TITLEBAR_CSS, "", 1)
}

/// May this program show the folder `web`? It is newer than the pages `embedded` in the program, accepts this version (`native`), its page was
/// adapted as this program does it, and every file it does not hold is the same in the program (`apply` leaves out what did not change).
pub(super) fn fits(web: &Path, native: &str, embedded: &Manifest) -> bool {
    let Some(m) = folder_manifest(web) else {
        return false;
    };
    let same = |rel: &str, e: &Entry| {
        embedded
            .files
            .get(rel)
            .is_some_and(|x| x.sha256 == e.sha256)
    };
    newer(&m, embedded)
        && native_ok(native, &m.desktop_min)
        && m.files
            .iter()
            .filter(|(rel, _)| !replaced_by_native(rel) && rel.as_str() != MANIFEST)
            .all(|(rel, e)| match rel.as_str() {
                "index.html" if web.join(rel).is_file() => fs::read_to_string(web.join(rel))
                    .is_ok_and(|h| sha256_hex(unpatched(&h).as_bytes()) == e.sha256),
                _ => web.join(rel).is_file() || same(rel, e),
            })
}

/// Shows the pages that waited for this start, if they still go with this program and are newer than the ones it shows; else they are dropped.
pub(super) fn promote(data: &Path, native: &str, embedded: &[u8]) {
    let ready = data.join(DIR);
    if !ready.is_dir() {
        return;
    }
    let good = parse_manifest(embedded).ok().and_then(|own| {
        let shown = folder_manifest(&data.join("web")).unwrap_or_else(|| own.clone());
        let m = folder_manifest(&ready)?;
        (newer(&m, &shown) && fits(&ready, native, &own) && validate_web(&ready))
            .then_some((shown.version, m.version))
    });
    if let Some((from, to)) = good
        && applying::show(data, &ready, &from, &to).is_ok()
    {
        // checked just now: `recover` need not hash it again
        stamp::store(data, &data.join("web"), native);
    }
    drop_ready(data);
}

/// Forgets the waiting pages.
pub(super) fn drop_ready(data: &Path) {
    let _ = fs::remove_dir_all(data.join(DIR));
}

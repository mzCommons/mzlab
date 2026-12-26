//! Notice of a newer desktop release: asks GitHub for the latest published release of the project and compares its tag with the
//! version of this binary. The request carries nothing of the user (no cookies, no identifiers) and any failure is just «no news».
//! Opt-in second notice: a build of main (pre-release `app-prebuilt`) whose commit differs from the one this binary was built from.

use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

/// Public API: the latest release that is neither a draft nor a prerelease.
pub const API: &str = "https://api.github.com/repos/mzCommons/mzlab/releases/latest";
/// The same after the move to the mzCommons organization (the old one answers with a redirect that is not followed).
pub const API_NEW: &str = "https://api.github.com/repos/mzCommons/mzlab/releases/latest";
/// Page where the installers of the latest release are found.
pub const PAGE: &str = "https://github.com/mzCommons/mzlab/releases/latest";

#[derive(Deserialize)]
struct Latest {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// `v1.2.3` or `1.2.3` → `[1, 2, 3]`; anything else (suffix such as `-rc1`, missing or non-numeric part) → `None`.
pub fn parse_version(s: &str) -> Option<[u64; 3]> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut it = s.split('.');
    let mut out = [0u64; 3];
    for slot in out.iter_mut() {
        let part = it.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    if it.next().is_some() {
        return None;
    }
    Some(out)
}

/// The version to announce: the tag of the release if it is a stable one and strictly newer than `current`.
pub fn newer_tag(body: &[u8], current: &str) -> Option<String> {
    let r: Latest = serde_json::from_slice(body).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    let tag = parse_version(&r.tag_name)?;
    let cur = parse_version(current)?;
    (tag > cur).then(|| r.tag_name.trim().trim_start_matches(['v', 'V']).to_string())
}

/// One short request (5 s in all, no redirects, 256 KB at most); `None` on any error.
pub fn fetch_latest(url: &str) -> Option<Vec<u8>> {
    fetch(url, 0)
}

/// The same request; a release asset is served through a redirect to GitHub's file host, so the build check allows a few.
fn fetch(url: &str, redirects: u32) -> Option<Vec<u8>> {
    let agent = mzlab_cli::network::agent(url)
        .redirects(redirects)
        .timeout(Duration::from_secs(5))
        .user_agent("mzlab-desktop")
        .build();
    let resp = agent
        .get(url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    if resp.status() != 200 {
        return None;
    }
    let mut body = Vec::new();
    resp.into_reader()
        .take(256 << 10)
        .read_to_end(&mut body)
        .ok()?;
    Some(body)
}

/// JSON for the page: `{"status":"newer","version":"X","url":PAGE}` or `{"status":"none"}`.
pub fn check(url: &str, current: &str) -> String {
    check_any(&[url], current)
}

/// `check` over several addresses: the first that answers with a release decides.
pub fn check_any(urls: &[&str], current: &str) -> String {
    match urls
        .iter()
        .find_map(|u| fetch_latest(u))
        .and_then(|b| newer_tag(&b, current))
    {
        Some(v) => serde_json::json!({ "status": "newer", "version": v, "url": PAGE }).to_string(),
        None => r#"{"status":"none"}"#.to_string(),
    }
}

/// Tiny asset that app-main.yml attaches to `app-prebuilt` (name fixed in `tools/note_app_main.py`): `{"commit", "date"}`.
pub const BUILD_API: &str =
    "https://github.com/mzCommons/mzlab/releases/download/app-prebuilt/mzLab-latest-build.json";
/// Page of the rolling pre-release with the installers of the newest main.
pub const BUILD_PAGE: &str = "https://github.com/mzCommons/mzlab/releases/tag/app-prebuilt";

#[derive(Deserialize)]
struct Build {
    commit: String,
    date: String,
}

fn full_commit(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The commit this binary was built from: `GITHUB_SHA` at compile time (CI); a local build has none and never announces.
pub fn binary_commit() -> Option<&'static str> {
    option_env!("GITHUB_SHA").filter(|c| full_commit(c))
}

/// The version this binary prints for citation: `X.Y.Z` for a release build (`MZLAB_RELEASE` set when `release.yml` compiles it), else `X.Y.Z+<7 hex commit>`.
pub fn build() -> String {
    mzlab_core::cite::build_version(binary_commit(), option_env!("MZLAB_RELEASE").is_some())
}

/// `(commit, date)` of the published build when it is a valid commit different from `current` (the build of main is always the newest)
/// and its date is `YYYY-MM-DD`; anything else is no news.
pub fn newer_build(body: &[u8], current: Option<&str>) -> Option<(String, String)> {
    let b: Build = serde_json::from_slice(body).ok()?;
    let cur = current.filter(|c| full_commit(c))?;
    let date_ok = b.date.len() == 10
        && b.date.bytes().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    (full_commit(&b.commit) && b.commit != cur && date_ok).then_some((b.commit, b.date))
}

/// JSON for the page: `{"status":"newer","commit":12 hex,"date","url":BUILD_PAGE}` or `{"status":"none"}`.
pub fn check_build(url: &str, current: Option<&str>) -> String {
    match current.filter(|c| full_commit(c)).and_then(|_| fetch(url, 3)).and_then(|b| newer_build(&b, current)) {
        Some((c, d)) => serde_json::json!({ "status": "newer", "commit": &c[..12], "date": d, "url": BUILD_PAGE }).to_string(),
        None => r#"{"status":"none"}"#.to_string(),
    }
}

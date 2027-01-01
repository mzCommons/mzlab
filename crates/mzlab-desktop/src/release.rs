//! Notice of a newer desktop release: asks GitHub for the latest published release of the project and compares its tag with the
//! version of this binary. The request carries nothing of the user (no cookies, no identifiers) and a failed check can be retried.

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

enum Notice {
    Current,
    Newer(String),
}

/// The version to announce: the tag of the release if it is a stable one and strictly newer than `current`.
pub fn newer_tag(body: &[u8], current: &str) -> Option<String> {
    match compare(body, current)? {
        Notice::Current => None,
        Notice::Newer(tag) => Some(tag),
    }
}

// Only a stable release can establish that the installed version is current.
fn compare(body: &[u8], current: &str) -> Option<Notice> {
    let r: Latest = serde_json::from_slice(body).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    let tag = parse_version(&r.tag_name)?;
    let cur = parse_version(current)?;
    Some(if tag > cur {
        Notice::Newer(r.tag_name.trim().trim_start_matches(['v', 'V']).to_string())
    } else {
        Notice::Current
    })
}

/// One short request (5 s in all, no redirects, 256 KB at most); `None` on any error.
pub fn fetch_latest(url: &str) -> Option<Vec<u8>> {
    let agent = mzlab_cli::network::agent(url)
        .redirects(0)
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

/// Single-address notification check. Stay silent on failure.
pub fn check(url: &str, current: &str) -> String {
    notice(&[url], current, "none")
}

/// The desktop distinguishes an unavailable check from a confirmed current version.
pub fn check_any(urls: &[&str], current: &str) -> String {
    notice(urls, current, "error")
}

fn notice(urls: &[&str], current: &str, unavailable: &str) -> String {
    let result = urls
        .iter()
        .find_map(|u| compare(&fetch_latest(u)?, current));
    match result {
        Some(Notice::Newer(v)) => {
            serde_json::json!({ "status": "newer", "version": v, "url": PAGE })
        }
        Some(Notice::Current) => serde_json::json!({ "status": "none" }),
        None => serde_json::json!({ "status": unavailable }),
    }
    .to_string()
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

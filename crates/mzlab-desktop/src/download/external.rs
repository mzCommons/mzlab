//! Libraries from external sources: one plain GET over HTTPS from a host of the allow-list, checked with the size and the SHA-256 the catalog knows.

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::{DlError, External, Progress, META};
use crate::libraries::Folder;

/// Hosts the external downloads may use (and follow redirects to): the sources named in the catalog and where they keep their files.
pub const ALLOWED_HOSTS: [&str; 7] = [
    "external.gnps2.org",
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
    "zenodo.org",
    "freeesta.github.io",
    "mzcommons.github.io",
];

#[derive(Debug, Clone)]
pub struct Policy {
    pub hosts: Vec<String>,
    pub https_only: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            hosts: ALLOWED_HOSTS.iter().map(|s| s.to_string()).collect(),
            https_only: true,
        }
    }
}

fn host_of(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |x| x.1); // no credentials in an address
    Some((scheme, host.split(':').next()?))
}

impl Policy {
    pub fn allows(&self, url: &str) -> bool {
        match host_of(url) {
            Some((scheme, host)) => {
                (scheme == "https" || (!self.https_only && scheme == "http"))
                    && self.hosts.iter().any(|h| h == host)
                    && !url.contains('@')
            }
            None => false,
        }
    }
}

/// The answer of `url`, the redirects followed by hand: each hop is checked against the allow-list.
fn request(url: &str, policy: &Policy) -> Result<ureq::Response, DlError> {
    let mut url = url.to_string();
    let agent = mzlab_cli::network::agent(&url)
        .redirects(0)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent("mzlab-desktop")
        .build();
    let mut resp = None;
    for _ in 0..6 {
        if !policy.allows(&url) {
            return Err(DlError::new("lib.dl.err.host", url));
        }
        let r = agent.get(&url).call().map_err(|e| match e {
            ureq::Error::Status(code, _) => DlError::new("lib.dl.err.http", code.to_string()),
            ureq::Error::Transport(t) => DlError::new("lib.dl.err.offline", t.to_string()),
        })?;
        if (300..400).contains(&r.status()) {
            url = r
                .header("location")
                .map(str::to_string)
                .ok_or_else(|| DlError::new("lib.dl.err.http", r.status().to_string()))?;
            continue;
        }
        resp = Some(r);
        break;
    }
    let resp = resp.ok_or_else(|| DlError::new("lib.dl.err.http", "too many redirects"))?;
    if resp.status() != 200 {
        return Err(DlError::new("lib.dl.err.http", resp.status().to_string()));
    }
    Ok(resp)
}

/// Writes the body into `part`; `on` gets the bytes so far, at most every 150 ms. Returns the SHA-256 and the size.
fn receive(
    resp: ureq::Response,
    part: &Path,
    cancel: &AtomicBool,
    on: &mut dyn FnMut(u64),
) -> Result<(String, u64), DlError> {
    let mut out = fs::File::create(part).map_err(DlError::io)?;
    let mut rd = resp.into_reader();
    let (mut h, mut got, mut buf) = (Sha256::new(), 0u64, vec![0u8; 64 << 10]);
    let mut last = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(out);
            let _ = fs::remove_file(part);
            return Err(DlError::new("lib.dl.err.cancelled", ""));
        }
        let n = rd
            .read(&mut buf)
            .map_err(|e| DlError::new("lib.dl.err.offline", e.to_string()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(DlError::io)?;
        got += n as u64;
        if last.elapsed() >= Duration::from_millis(150) {
            last = std::time::Instant::now();
            on(got);
        }
    }
    drop(out);
    let sha = h
        .finalize()
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect::<String>();
    Ok((sha, got))
}

/// Downloads an external file to `<id>.<format>` of the folder (the page then indexes it like any file of the folder). Redirects are followed by hand, each hop
/// checked against the allow-list; the SHA-256 and the size are checked when the catalog knows them.
pub fn download_external(
    folder: &Folder,
    ext: &External,
    policy: &Policy,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<String, DlError> {
    let name = format!(
        "{}.{}",
        ext.id,
        if ext.format.is_empty() {
            "dat"
        } else {
            &ext.format
        }
    );
    let resp = request(&ext.url, policy)?;
    let total = resp
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .or(ext.size)
        .unwrap_or(0);
    let part_rel = format!("{META}/{name}.part");
    let part = folder.resolve(&part_rel).map_err(|e| DlError::io(e.key))?;
    if let Some(parent) = part.parent() {
        fs::create_dir_all(parent).map_err(DlError::io)?;
    }
    let say = |bytes: u64, total: u64, progress: &mut dyn FnMut(Progress)| {
        progress(Progress {
            id: ext.id.clone(),
            bytes,
            total,
            ..Default::default()
        })
    };
    let (sha, got) = receive(resp, &part, cancel, &mut |got| say(got, total, progress))?;
    if ext.sha256.as_ref().is_some_and(|want| *want != sha) || ext.size.is_some_and(|d| d != got) {
        let _ = fs::remove_file(&part);
        return Err(DlError::new("lib.dl.err.hash", name));
    }
    say(got, got, progress);
    folder
        .rename(&part_rel, &name)
        .map_err(|e| DlError::io(e.key))?;
    Ok(sha)
}

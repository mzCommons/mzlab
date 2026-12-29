//! The published site over HTTPS as a `Source` of `update.rs` (split off to keep that file small).

use super::{safe_rel, Source, UpdateError, SITES};
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Connections kept open for reuse: at least the download threads of `update.rs`.
const POOL: usize = 16;

/// The published site over HTTPS: no redirects (the host cannot change), time limits, size limit.
pub struct Http {
    agent: ureq::Agent,
    /// The same with a shorter limit for a silent line, for `get_from`: the download goes on from where it was.
    lines: ureq::Agent,
    waits: Vec<u64>,
    bases: Vec<String>,
    /// Index in `bases` of the site that answered last: after a move the dead one is asked once, not for every file.
    live: AtomicUsize,
}

impl Http {
    pub fn new() -> Self {
        Self::with_bases(&SITES).with_waits(&[500, 1500, 4000, 8000])
    }
    pub fn with_base(base: &str) -> Self {
        Self::with_bases(&[base])
    }
    pub fn with_bases(bases: &[&str]) -> Self {
        let agent = |silent| {
            mzlab_cli::network::agent(bases[0])
                .redirects(0)
                .timeout_connect(Duration::from_secs(10))
                .timeout_read(Duration::from_secs(silent))
                // ureq keeps ONE idle connection per host by default: with parallel downloads the others were
                // closed after each file and every file paid a new TCP+TLS handshake (the slow "file 265 of 705")
                .max_idle_connections(POOL)
                .max_idle_connections_per_host(POOL)
                .user_agent("mzlab-desktop")
                .build()
        };
        Http {
            agent: agent(60),
            lines: agent(20),
            waits: Vec::new(),
            bases: bases.iter().map(|b| b.to_string()).collect(),
            live: AtomicUsize::new(0),
        }
    }
    /// The waits of `Source::waits`.
    pub fn with_waits(mut self, ms: &[u64]) -> Self {
        self.waits = ms.to_vec();
        self
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

/// A version fit for a query string: letters, digits, `.`, `-`, `_` only (it comes from the downloaded manifest).
fn plain_token(v: &str) -> bool {
    !v.is_empty()
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
}

/// `base + rel`, plus `?v=<version>` when the version is a plain token; any other version gives the plain URL.
pub(super) fn versioned_url(base: &str, rel: &str, version: &str) -> String {
    if plain_token(version) {
        format!("{base}{rel}?v={version}")
    } else {
        format!("{base}{rel}")
    }
}

/// Limit of a response with no declared size (manifest, catalogs).
const MAX_BODY: u64 = 600 << 20;

impl Source for Http {
    fn get(&self, rel: &str) -> Result<Vec<u8>, UpdateError> {
        self.fetch(rel, None, MAX_BODY)
    }
    fn get_versioned(&self, rel: &str, version: &str) -> Result<Vec<u8>, UpdateError> {
        self.fetch(rel, Some(version), MAX_BODY)
    }
    fn get_capped(
        &self,
        rel: &str,
        version: Option<&str>,
        max: u64,
    ) -> Result<Vec<u8>, UpdateError> {
        self.fetch(rel, version, max.min(MAX_BODY))
    }
    fn get_from(
        &self,
        rel: &str,
        at: u64,
        max: u64,
        on: &mut dyn FnMut(u64, &[u8]) -> bool,
    ) -> Result<(), UpdateError> {
        safe_rel(rel)?;
        let first = self.live.load(Ordering::Relaxed).min(self.bases.len() - 1);
        let mut lost: Option<UpdateError> = None;
        for k in 0..self.bases.len() {
            let i = (first + k) % self.bases.len();
            let mut came = false;
            let r = self.stream(&self.bases[i], rel, at, max, &mut |o, b| {
                came = true;
                on(o, b)
            });
            match r {
                Ok(()) => {
                    self.live.store(i, Ordering::Relaxed);
                    return Ok(());
                }
                Err(e) if came => return Err(e),
                // no answer from one site weighs more than «not found» from the other: that one can be asked again
                Err(e)
                    if lost
                        .as_ref()
                        .is_none_or(|l| l.key != "update.error.offline") =>
                {
                    lost = Some(e)
                }
                Err(_) => {}
            }
        }
        Err(lost.expect("at least one site"))
    }
    fn waits(&self) -> &[u64] {
        &self.waits
    }
    fn retry_differs(&self, version: &str) -> bool {
        plain_token(version)
    }
}

impl Http {
    fn fetch(&self, rel: &str, version: Option<&str>, max: u64) -> Result<Vec<u8>, UpdateError> {
        safe_rel(rel)?;
        let first = self.live.load(Ordering::Relaxed).min(self.bases.len() - 1);
        let mut last = None;
        for k in 0..self.bases.len() {
            let i = (first + k) % self.bases.len();
            match self.fetch_from(&self.bases[i], rel, version, max) {
                Ok(b) => {
                    self.live.store(i, Ordering::Relaxed);
                    return Ok(b);
                }
                // a site that answers with an error status (404 before the move, the notice page after it) gives way to the next one
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("at least one site"))
    }

    fn stream(
        &self,
        base: &str,
        rel: &str,
        at: u64,
        max: u64,
        on: &mut dyn FnMut(u64, &[u8]) -> bool,
    ) -> Result<(), UpdateError> {
        let offline = |e: String| UpdateError::new("update.error.offline", e);
        let mut req = self.lines.get(&format!("{base}{rel}"));
        if at > 0 {
            req = req.set("Range", &format!("bytes={at}-"));
        }
        let resp = req.call().map_err(|e| match e {
            ureq::Error::Status(code, _) => UpdateError::new("update.error.http", code.to_string()),
            ureq::Error::Transport(t) => offline(t.to_string()),
        })?;
        let mut off = match resp.status() {
            200 => 0,
            206 if resp
                .header("content-range")
                .is_some_and(|r| r.starts_with(&format!("bytes {at}-"))) =>
            {
                at
            }
            s => return Err(UpdateError::new("update.error.http", s.to_string())),
        };
        let mut body = resp.into_reader().take(max.saturating_sub(off));
        let mut buf = vec![0u8; 64 << 10];
        loop {
            let n = body.read(&mut buf).map_err(|e| offline(e.to_string()))?;
            if n == 0 || !on(off, &buf[..n]) {
                return Ok(());
            }
            off += n as u64;
        }
    }

    fn fetch_from(
        &self,
        base: &str,
        rel: &str,
        version: Option<&str>,
        max: u64,
    ) -> Result<Vec<u8>, UpdateError> {
        let url = match version {
            Some(v) => versioned_url(base, rel, v),
            None => format!("{base}{rel}"),
        };
        // the pages are text: a fourth of the bytes
        let req = self.agent.get(&url).set("Accept-Encoding", "gzip");
        let resp = req.call().map_err(|e| match e {
            ureq::Error::Status(code, _) => UpdateError::new("update.error.http", code.to_string()),
            ureq::Error::Transport(t) => UpdateError::new("update.error.offline", t.to_string()),
        })?;
        if resp.status() != 200 {
            return Err(UpdateError::new(
                "update.error.http",
                resp.status().to_string(),
            )); // with no redirects a 3xx comes back as a response
        }
        let zipped = resp
            .header("content-encoding")
            .is_some_and(|e| e.eq_ignore_ascii_case("gzip"));
        let mut body = Vec::new();
        let raw = resp.into_reader();
        let mut plain: Box<dyn Read> = if zipped {
            Box::new(flate2::read::GzDecoder::new(raw))
        } else {
            Box::new(raw)
        };
        // `max` counts the opened bytes
        plain
            .by_ref()
            .take(max)
            .read_to_end(&mut body)
            .map_err(|e| UpdateError::new("update.error.offline", e.to_string()))?;
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::versioned_url;

    #[test]
    fn a_plain_version_is_a_query_and_anything_else_is_not() {
        let u = |v| versioned_url("https://h/", "static/a.js", v);
        assert_eq!(
            u("57d8ccbb.1_x-y"),
            "https://h/static/a.js?v=57d8ccbb.1_x-y"
        );
        for bad in ["", "a#b", "a&b=c", "a/b", "a\r\nb", "a b", "é"] {
            assert_eq!(u(bad), "https://h/static/a.js", "{bad:?}");
        }
    }
}

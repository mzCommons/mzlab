//! The one way out to the network of the CLI and of the app (all but the update of the program itself, whose library does the same): the proxy of the
//! environment or of the system, and the certificates of the system beside the ones compiled in, since many universities and companies sign HTTPS again.
//! Proxy scripts (PAC, WPAD) are not read. The computer itself is always reached directly.
#![cfg(not(target_family = "wasm"))]

use std::sync::{Arc, OnceLock};

/// A client for `url` (`https://` alone: any host). Redirects, time limits and the host checks stay with the caller.
pub fn agent(url: &str) -> ureq::AgentBuilder {
    let b = ureq::AgentBuilder::new().tls_config(tls());
    static SYSTEM: OnceLock<Settings> = OnceLock::new();
    let env = Settings::from_env(url.starts_with("http://"), |k| std::env::var(k).ok());
    let found = match &env {
        Some(s) => s.proxy_for(url),
        None => SYSTEM.get_or_init(system).proxy_for(url),
    };
    match found.and_then(|p| ureq::Proxy::new(p).ok()) {
        Some(p) => b.proxy(p),
        None => b,
    }
}

/// `SSL_CERT_FILE` stands for the certificates of the system when it is set (rustls-native-certs).
fn tls() -> Arc<rustls::ClientConfig> {
    static TLS: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    TLS.get_or_init(|| {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        // one that cannot be read is skipped: the others still count
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        // `ring` is the only backend compiled in (ureq and the updater), so `builder()` picks it; rustls deprecates it for its lack of post-quantum keys
        #[allow(deprecated)]
        let cfg = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Arc::new(cfg)
    })
    .clone()
}

/// A proxy and the hosts that are reached without it.
#[derive(Debug, Default, PartialEq)]
struct Settings {
    proxy: Option<String>,
    direct: Vec<String>,
}

fn list(s: &str, by: &[char]) -> Vec<String> {
    s.split(by)
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect()
}

impl Settings {
    /// None when no variable names a proxy; an empty one switches the proxy of the system off. `HTTP_PROXY` in capitals is not read: a web server sets it from a request.
    fn from_env(plain: bool, get: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let names: &[&str] = if plain {
            &["http_proxy", "ALL_PROXY", "all_proxy"]
        } else {
            &["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
        };
        let proxy = names.iter().find_map(|n| get(n))?;
        let direct = get("NO_PROXY")
            .or_else(|| get("no_proxy"))
            .unwrap_or_default();
        Some(Settings {
            proxy: Some(proxy).filter(|p| !p.trim().is_empty()),
            direct: list(&direct, &[',']),
        })
    }

    /// The settings of Windows: `server` is one address for all, or `http=…;https=…`; `direct` holds patterns and `<local>`.
    #[cfg(any(windows, test))]
    fn from_windows(server: &str, direct: &str) -> Self {
        let proxy = if server.contains('=') {
            server
                .split(';')
                .find_map(|p| p.trim().strip_prefix("https="))
        } else {
            Some(server.trim())
        };
        Settings {
            proxy: proxy.filter(|p| !p.is_empty()).map(str::to_string),
            direct: list(direct, &[';', ',']),
        }
    }

    /// The answer of `scutil --proxy`.
    #[cfg(any(target_os = "macos", test))]
    fn from_mac(text: &str) -> Self {
        let mut s = Settings::default();
        let (mut on, mut host, mut port) = (false, "", "443");
        let mut hosts = false;
        for l in text.lines() {
            let Some((k, v)) = l.split_once(" : ") else {
                hosts = false; // the closing bracket of a list
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "HTTPSEnable" => on = v == "1",
                "HTTPSProxy" => host = v,
                "HTTPSPort" => port = v,
                "ExceptionsList" => hosts = true,
                "ExcludeSimpleHostnames" if v == "1" => s.direct.push("<local>".into()),
                _ if hosts => s.direct.push(v.to_ascii_lowercase()),
                _ => {}
            }
        }
        if on && !host.is_empty() {
            s.proxy = Some(format!("{host}:{port}"));
        }
        s
    }

    fn proxy_for(&self, url: &str) -> Option<&str> {
        let proxy = self.proxy.as_deref()?;
        let host = host(url);
        let own = host == "localhost" || host == "[::1]" || host.starts_with("127.");
        (!own && !self.direct.iter().any(|d| covers(d, &host))).then_some(proxy)
    }
}

/// Whether `rule` (`example.org`, `.example.org`, `*.example.org`, `10.0.*`, `*`, `<local>`) names `host`.
fn covers(rule: &str, host: &str) -> bool {
    if rule == "<local>" {
        return !host.is_empty() && !host.contains('.');
    }
    if let Some(start) = rule.strip_suffix('*') {
        return host.starts_with(start);
    }
    let rule = rule.split(':').next().unwrap_or(rule);
    let name = rule.trim_start_matches('*').trim_start_matches('.');
    !name.is_empty()
        && host
            .strip_suffix(name)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let at = rest.split(['/', '?', '#']).next().unwrap_or("");
    let at = at.rsplit('@').next().unwrap_or("");
    let end = match at.find(']') {
        Some(i) => i + 1,
        None => at.find(':').unwrap_or(at.len()),
    };
    at[..end].to_ascii_lowercase()
}

#[cfg(windows)]
fn system() -> Settings {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let Ok(k) = windows_registry::CURRENT_USER.open(KEY) else {
        return Settings::default();
    };
    if k.get_u32("ProxyEnable").unwrap_or(0) == 0 {
        return Settings::default();
    }
    let text = |n| k.get_string(n).unwrap_or_default();
    Settings::from_windows(&text("ProxyServer"), &text("ProxyOverride"))
}

#[cfg(target_os = "macos")]
fn system() -> Settings {
    std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .map(|o| Settings::from_mac(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Linux: the desktops hand their proxy to the programs in the environment.
#[cfg(not(any(windows, target_os = "macos")))]
fn system() -> Settings {
    Settings::default()
}

#[cfg(test)]
#[path = "network_tests.rs"]
mod tests;

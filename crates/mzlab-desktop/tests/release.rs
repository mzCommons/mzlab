//! Notice of a newer release (`src/release.rs`): comparisons and the requests against a local HTTP server.

use mzlab_desktop::release::{check, newer_tag, parse_version, PAGE};
use std::io::Read;
use std::io::Write;
use std::net::TcpListener;

fn rel(tag: &str, draft: bool, pre: bool) -> Vec<u8> {
    format!(r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{pre},"name":"x"}}"#).into_bytes()
}

#[test]
fn versions_parse_strictly() {
    assert_eq!(parse_version("v1.2.3"), Some([1, 2, 3]));
    assert_eq!(parse_version("1.10.0"), Some([1, 10, 0]));
    for bad in [
        "",
        "1.2",
        "1.2.3.4",
        "1.2.x",
        "v1.2.3-rc1",
        "1..3",
        "latest",
    ] {
        assert_eq!(parse_version(bad), None, "{bad}");
    }
}

#[test]
fn only_a_newer_stable_release_is_announced() {
    assert_eq!(
        newer_tag(&rel("v1.0.1", false, false), "1.0.0").as_deref(),
        Some("1.0.1")
    );
    assert_eq!(
        newer_tag(&rel("v1.10.0", false, false), "1.9.9").as_deref(),
        Some("1.10.0")
    );
    assert_eq!(newer_tag(&rel("v1.0.0", false, false), "1.0.0"), None);
    assert_eq!(newer_tag(&rel("v0.9.0", false, false), "1.0.0"), None);
    assert_eq!(newer_tag(&rel("v2.0.0", true, false), "1.0.0"), None);
    assert_eq!(newer_tag(&rel("v2.0.0", false, true), "1.0.0"), None);
    assert_eq!(newer_tag(&rel("v2.0.0-rc1", false, false), "1.0.0"), None);
    assert_eq!(newer_tag(b"not json", "1.0.0"), None);
    assert_eq!(newer_tag(&rel("v2.0.0", false, false), "dev"), None);
}

fn serve_once(response: &'static str) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = l.accept() {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let _ = s.write_all(response.as_bytes());
        }
    });
    url
}

#[test]
fn check_reports_newer_and_stays_silent_on_errors() {
    let body = r#"{"tag_name":"v3.0.0","draft":false,"prerelease":false}"#;
    let ok: &'static str = Box::leak(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_boxed_str(),
    );
    let v: serde_json::Value = serde_json::from_str(&check(&serve_once(ok), "1.0.0")).unwrap();
    assert_eq!(v["status"], "newer");
    assert_eq!(v["version"], "3.0.0");
    assert_eq!(v["url"], PAGE);
    let err =
        serve_once("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    assert_eq!(check(&err, "1.0.0"), r#"{"status":"none"}"#);
    assert_eq!(
        check("http://127.0.0.1:1/", "1.0.0"),
        r#"{"status":"none"}"#
    );
}

fn check_responses(responses: &[&'static str]) -> serde_json::Value {
    let urls: Vec<_> = responses.iter().map(|r| serve_once(r)).collect();
    let urls: Vec<_> = urls.iter().map(String::as_str).collect();
    serde_json::from_str(&mzlab_desktop::release::check_any(&urls, "1.0.0")).unwrap()
}

#[test]
fn desktop_reports_unavailable_when_no_endpoint_answers_with_a_release() {
    let down = "HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\n\r\n";
    let bad = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nnot json";
    assert_eq!(check_responses(&[down, down])["status"], "error");
    assert_eq!(check_responses(&[down, bad])["status"], "error");
    assert_eq!(
        mzlab_desktop::release::check_any(&["http://127.0.0.1:1/"], "1.0.0"),
        r#"{"status":"error"}"#
    );
}

#[test]
fn desktop_uses_the_first_valid_stable_release() {
    let bad = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nnot json";
    let invalid = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"tag_name\":\"unknown\"}";
    let current = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"tag_name\":\"v1.0.0\"}";
    let newer = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"tag_name\":\"v1.1.0\"}";
    let result = check_responses(&[bad, invalid, newer]);
    assert_eq!(result["status"], "newer");
    assert_eq!(result["version"], "1.1.0");
    assert_eq!(check_responses(&[bad, current])["status"], "none");
}

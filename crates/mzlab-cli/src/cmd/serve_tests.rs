use super::serve::{resolve, serve};
use crate::execute;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};

fn site() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("index.html"), "<html>site</html>").unwrap();
    std::fs::write(d.path().join("m.wasm"), [0, 97, 115, 109]).unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    d
}

fn get(port: u16, req: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn a_path_stays_inside_the_folder() {
    let d = site();
    let root = d.path().canonicalize().unwrap();
    assert!(resolve(&root, "/").unwrap().ends_with("index.html"));
    assert!(resolve(&root, "/m.wasm?x=1").is_some());
    for bad in ["/../x", "/%2e%2e/x", "/sub", "/nope", "/a\\b", "/%00"] {
        assert!(resolve(&root, bad).is_none(), "{bad}");
    }
}

#[test]
fn it_serves_wasm_and_refuses_other_hosts_and_methods() {
    let d = site();
    let root = d.path().canonicalize().unwrap();
    let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    let stop = AtomicBool::new(false);
    std::thread::scope(|sc| {
        sc.spawn(|| serve(l, &root, &stop));
        let ok = get(
            port,
            &format!("GET /m.wasm HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        );
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(ok.contains("Content-Type: application/wasm"));
        let host = get(port, "GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n");
        assert!(host.starts_with("HTTP/1.1 421"), "{host}");
        let post = get(
            port,
            &format!("POST / HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
        );
        assert!(post.starts_with("HTTP/1.1 405"), "{post}");
        let miss = get(
            port,
            &format!("GET /x HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        );
        assert!(miss.starts_with("HTTP/1.1 404"), "{miss}");
        stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", port));
    });
}

#[test]
fn connections_that_send_nothing_do_not_hold_the_others() {
    let d = site();
    let root = d.path().canonicalize().unwrap();
    let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    let stop = AtomicBool::new(false);
    std::thread::scope(|sc| {
        sc.spawn(|| serve(l, &root, &stop));
        let idle: Vec<_> = (0..20)
            .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
            .collect();
        let t = std::time::Instant::now();
        let ok = get(
            port,
            &format!("GET /m.wasm HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        );
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        // one at a time, the idle ones held it for 5 s each
        assert!(t.elapsed().as_secs() < 4, "{:?}", t.elapsed());
        drop(idle);
        stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", port));
    });
}

#[test]
fn check_reports_without_opening_a_port_and_a_bad_folder_is_exit_4() {
    let d = site();
    let p = d.path().display().to_string();
    let o = execute(&["serve".into(), p, "--check".into(), "--json".into()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schema"], "serve/1");
    assert_eq!(v["listening"], false);
    assert_eq!(v["files"], 2);
    let none = execute(&["serve".into(), "/nonexistent/site".into(), "--check".into()]);
    assert_eq!(none.code, 4, "{}", none.stderr);
    let empty = tempfile::tempdir().unwrap();
    let o = execute(&["serve".into(), empty.path().display().to_string()]);
    assert_eq!(o.code, 4, "{}", o.stderr);
    assert_eq!(execute(&["serve".into()]).code, 2);
    assert_eq!(
        execute(&["serve".into(), "--port".into(), "x".into()]).code,
        2
    );
}

#[test]
fn help_is_its_own_text_and_the_catalog_lists_it_but_mcp_does_not() {
    let o = execute(&["serve".into(), "--help".into()]);
    assert_eq!(o.code, 0);
    assert!(String::from_utf8_lossy(&o.stdout).contains("127.0.0.1 only"));
    let c = execute(&["commands".into(), "--json".into()]);
    let c: serde_json::Value = serde_json::from_slice(&c.stdout).unwrap();
    let rows = c["commands"].as_array().unwrap();
    let line = |r: &serde_json::Value| r["synopsis"].as_str().unwrap_or("").to_string();
    assert!(rows.iter().any(|r| line(r).starts_with("serve ")));
    // a call would never answer: the command runs until it is stopped
    let t = execute(&["mcp".into(), "--list-tools".into(), "--json".into()]);
    assert!(!String::from_utf8_lossy(&t.stdout).contains("mzlab-cli serve"));
}

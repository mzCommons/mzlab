//! The delivery to SIRIUS against a small fake service on the loopback address: the refusals name what is missing, the body holds the spectra of the `.ms`, and no
//! route that starts a computation is ever called. The spectra are invented.

use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

const MS: &str = "# mzLab export for SIRIUS 6 (.ms). Spectra only; nothing here is an identification.\n\n>compound feature_7\n>parentmass 251.1\n>ionization [M+H]+\n>rt 312s\n>ms1\n251.1 1000\n252.1 140\n>collision 35\n110.5 100\n93.25 20\n>collision 50\n93.25 80\n\n# multiply charged: a note\n# >compound feature_8\n# >parentmass 300.5\n\n>compound feature_9\n>parentmass 199.5\n>ionization [M-H]-\n>ms2\n\n>compound feature_10\n>parentmass 199.5\n>ionization [M-H]-\n>ms2\n80.5 10\n";

pub(in super::super) type Seen = Arc<Mutex<Vec<(String, String)>>>;

/// A service that answers from `answers` (`"GET /api/info"` to a status and a body; 404 when absent) and keeps what it was asked.
pub(in super::super) fn fake(
    answers: &'static [(&'static str, u16, &'static str)],
) -> (Service, Seen) {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let seen: Seen = Arc::default();
    let kept = seen.clone();
    std::thread::spawn(move || {
        for s in door.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut len = 0;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if let Some(n) = h.to_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
                if h.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let asked = first.trim().trim_end_matches(" HTTP/1.1").to_string();
            let found = answers.iter().find(|a| a.0 == asked);
            let (code, text) = found.map_or((404, "{}"), |a| (a.1, a.2));
            kept.lock()
                .unwrap()
                .push((asked, String::from_utf8(body).unwrap()));
            write!(
                s,
                "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
            .unwrap();
        }
    });
    (Service::find(Some(port), None).unwrap(), seen)
}

pub(in super::super) const INFO: (&str, u16, &str) =
    ("GET /api/info", 200, r#"{"siriusVersion":"6.5.4"}"#);
pub(in super::super) const IN: (&str, u16, &str) = ("GET /api/account/isLoggedIn", 200, "true");
const MADE: &str = r#"[{"alignedFeatureId":"11","externalFeatureId":"feature_7"},{"alignedFeatureId":"12","externalFeatureId":"feature_10"}]"#;

pub(in super::super) fn asked(seen: &Seen) -> Vec<String> {
    seen.lock().unwrap().iter().map(|x| x.0.clone()).collect()
}

#[test]
fn the_compounds_of_a_ms_text_are_read_and_the_unreadable_ones_named() {
    let c = compounds(MS).unwrap();
    assert_eq!(c.skipped, ["feature_8", "feature_9"]);
    let [a, b] = c.ready.as_slice() else {
        panic!("{:?}", c.ready)
    };
    assert_eq!(
        (a.name.as_str(), a.mz, a.rt_s),
        ("feature_7", 251.1, Some(312.0))
    );
    assert_eq!(a.ms1, [(251.1, 1000.0), (252.1, 140.0)]);
    assert_eq!(a.ms2.len(), 2);
    assert_eq!(a.ms2[0].collision.as_deref(), Some("35"));
    assert_eq!((b.ion.as_str(), b.ms2[0].peaks.len()), ("[M-H]-", 1));
    assert_eq!(
        compounds("# only a note\n").unwrap_err().key,
        "err.sirius.empty"
    );
    let e = compounds(">compound a\n>ms2\nx y\n").unwrap_err();
    assert_eq!(e.key, "err.sirius.ms");
}

#[test]
fn the_body_is_a_feature_import_with_the_row_as_external_id() {
    let v = parse(body(&compounds(MS).unwrap().ready).as_bytes()).unwrap();
    let f = &v.arr()[0];
    assert_eq!(f.get("externalFeatureId").unwrap().str(), Some("feature_7"));
    assert_eq!(f.get("charge").unwrap().f64(), Some(1.0));
    assert_eq!(f.get("rtApexSeconds").unwrap().f64(), Some(312.0));
    assert_eq!(
        f.get("detectedAdducts").unwrap().arr()[0].str(),
        Some("[M+H]+")
    );
    let ms2 = f.get("ms2Spectra").unwrap().arr();
    assert_eq!(ms2.len(), 2);
    assert_eq!(ms2[1].get("collisionEnergy").unwrap().str(), Some("50"));
    let peak = &ms2[0].get("peaks").unwrap().arr()[1];
    assert_eq!(peak.get("mz").unwrap().f64(), Some(93.25));
    let neg = &v.arr()[1];
    assert_eq!(neg.get("charge").unwrap().f64(), Some(-1.0));
    assert!(neg.get("mergedMs1").is_none());
}

#[test]
fn what_is_missing_is_named() {
    let none = std::env::temp_dir().join("mzlab-no-such-port-file");
    let e = Service::find(None, Some(&none)).err().unwrap();
    assert_eq!(e.key, "err.sirius.closed");
    // a port file left by a SIRIUS that was closed: nobody answers
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let e = Service::find(Some(port), None)
        .unwrap()
        .ready()
        .unwrap_err();
    assert_eq!(e.key, "err.sirius.closed");
    let key = |s: Service| s.ready().unwrap_err().key;
    assert_eq!(
        key(fake(&[("GET /api/info", 200, "{}")]).0),
        "err.sirius.other"
    );
    let out = ("GET /api/account/isLoggedIn", 200, "false");
    let out: &'static [_] = Box::leak(Box::new([INFO, out]));
    assert_eq!(key(fake(out).0), "err.sirius.login");
    let no_api = r#"{"activeSubscriptionId":"b","subscriptions":[{"sid":"a","allowedFeatures":{"api":true}},{"sid":"b","allowedFeatures":{"api":false}}]}"#;
    let no_api: &'static [_] = Box::leak(Box::new([INFO, IN, ("GET /api/account/", 200, no_api)]));
    assert_eq!(key(fake(no_api).0), "err.sirius.api");
    let shut: &'static [_] = Box::leak(Box::new([INFO, IN, ("GET /api/projects", 401, "")]));
    let (s, _) = fake(shut);
    let e = s.send(compounds(MS).unwrap(), None, false).unwrap_err();
    assert_eq!(e.key, "err.sirius.api");
}

#[test]
fn the_only_open_project_gets_the_features_and_nothing_is_computed() {
    let answers: &'static [_] = Box::leak(Box::new([
        INFO,
        IN,
        ("GET /api/projects", 200, r#"[{"projectId":"mine"}]"#),
        ("POST /api/projects/mine/aligned-features", 200, MADE),
    ]));
    let (s, seen) = fake(answers);
    let sent = s.send(compounds(MS).unwrap(), None, true).unwrap();
    assert_eq!(
        sent.json(),
        r#"{"schema":"sirius-send/1","sirius":"6.5.4","project":"mine","features":[{"name":"feature_7","feature_id":"11"},{"name":"feature_10","feature_id":"12"}],"skipped":["feature_8","feature_9"]}"#
    );
    assert_eq!(
        asked(&seen),
        [
            "GET /api/info",
            "GET /api/account/isLoggedIn",
            "GET /api/account/",
            "GET /api/projects",
            "POST /api/projects/mine/aligned-features",
            "POST /api/projects/mine/gui"
        ]
    );
    let posted = seen.lock().unwrap()[4].1.clone();
    assert_eq!(posted, body(&compounds(MS).unwrap().ready));
}

#[test]
fn a_project_that_is_not_there_is_made_and_a_short_answer_is_an_error() {
    let answers: &'static [_] = Box::leak(Box::new([
        INFO,
        IN,
        ("GET /api/projects", 200, "[]"),
        ("POST /api/projects/mzLab", 200, "{}"),
        ("POST /api/projects/mzLab/aligned-features", 200, "[{}]"),
    ]));
    let (s, seen) = fake(answers);
    let e = s.send(compounds(MS).unwrap(), None, false).unwrap_err();
    assert_eq!(e.key, "err.sirius.count");
    let asked = asked(&seen);
    assert_eq!(
        asked[4..6],
        ["PUT /api/projects/mzLab", "POST /api/projects/mzLab"]
    );
    let e = s
        .send(compounds(MS).unwrap(), Some("../x"), false)
        .unwrap_err();
    assert_eq!(e.key, "err.sirius.project");
}

#[test]
fn a_dry_run_counts_the_peaks_and_contacts_nobody() {
    let file = std::env::temp_dir().join(format!("mzlab_sirius_{}.ms", std::process::id()));
    std::fs::write(&file, MS).unwrap();
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let f = file.to_str().unwrap();
    let o = run(&["sirius", "send", f, "--dry-run"]);
    let v = parse(&o.stdout).unwrap();
    assert_eq!((o.code, v.get("dry_run").unwrap().bool()), (0, Some(true)));
    assert_eq!(
        v.get("features").unwrap().arr()[0]
            .get("ms2_peaks")
            .unwrap()
            .f64(),
        Some(3.0)
    );
    assert!(!String::from_utf8(o.stdout).unwrap().contains("93.25"));
    assert_eq!(run(&["sirius", "send", f, "--name", "a b"]).code, 2);
    assert_eq!(run(&["sirius", "send"]).code, 2);
    assert_eq!(run(&["sirius", "send", "/nonexistent/x.ms"]).code, 4);
    // the options of `send` are refused by `status`, which would not read them
    for extra in [&["--name", "p"][..], &["--dry-run"]] {
        let o = run(&[&["sirius", "status"][..], extra].concat());
        assert_eq!(o.code, 2);
        assert!(o.stderr.contains("sirius send"), "{}", o.stderr);
    }
    std::fs::remove_file(&file).unwrap();
}

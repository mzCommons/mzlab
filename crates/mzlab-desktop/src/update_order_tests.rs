//! Tests of `update.rs`: the web part never goes back to an older one (`older`, `Manifest::built`).
use super::*;

#[test]
fn an_older_web_part_is_no_update_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let page: (&str, &[u8]) = ("index.html", INDEX.as_bytes());
    let at = |version: &str, built: Option<u64>, body: &[u8]| Manifest {
        built,
        ..manifest(version, "0.1.0", &[page, ("static/a.js", body)])
    };
    let now = at("now", Some(2000), b"now");
    let shown = |data: &Path| fs::read(data.join("web/static/a.js")).ok();
    // served again: a web part made before this one, or one from before the field
    for old in [
        at("old", Some(1999), b"old"),
        at("older still", None, b"old"),
    ] {
        assert_eq!(
            check(&now, &old, "0.1.0"),
            Check::Uptodate {
                version: "now".into()
            }
        );
        let e = apply(
            data,
            &now,
            &old,
            "0.1.0",
            &mem(&[page, ("static/a.js", b"old")]),
            |_| {},
        )
        .unwrap_err();
        assert_eq!(e.key, "update.error.manifest");
        assert!(shown(data).is_none() && !data.join("web.next").exists());
    }
    // the same moment and a later one are updates, and so is anything over a copy that says no time
    for (from, to) in [
        (now.clone(), at("again", Some(2000), b"new")),
        (now, at("next", Some(2001), b"next")),
        (
            at("before the field", None, b"x"),
            at("first", Some(1), b"first"),
        ),
    ] {
        let body = to.files["static/a.js"].size;
        assert!(
            matches!(check(&from, &to, "0.1.0"), Check::Available { bytes, .. } if bytes == body)
        );
    }
}

#[test]
fn the_time_of_the_web_part_is_read_and_kept_on_the_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let mut remote = manifest("b", "0.1.0", &[("index.html", INDEX.as_bytes())]);
    let plain = serde_json::to_string(&remote).unwrap();
    assert!(!plain.contains("built") && parse_manifest(plain.as_bytes()).unwrap().built.is_none());
    remote.built = Some(1_800_000_000);
    let remote = parse_manifest(&serde_json::to_vec(&remote).unwrap()).unwrap();
    let local = manifest("a", "0.1.0", &[]);
    apply(
        data,
        &local,
        &remote,
        "0.1.0",
        &mem(&[("index.html", INDEX.as_bytes())]),
        |_| {},
    )
    .unwrap();
    assert_eq!(
        local_manifest(data, b"{}").unwrap().built,
        Some(1_800_000_000)
    );
}

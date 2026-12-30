//! Tests of `update_ready.rs`: the pages wait for the next start, and pages and program that change together need one start.
use super::ready::{fits, unpatched, DIR};
use super::*;

const PAGE: (&str, &[u8]) = ("index.html", INDEX.as_bytes());

fn at(version: &str, built: u64, files: &[(&str, &[u8])]) -> Manifest {
    Manifest {
        built: Some(built),
        ..manifest(version, "0.1.0", files)
    }
}

fn bytes(m: &Manifest) -> Vec<u8> {
    serde_json::to_vec(m).unwrap()
}

/// What the window gets for `static/a.js`, or `None` where the page in the program answers.
fn shown(data: &Path) -> Option<Vec<u8>> {
    serve_override(&data.join("web"), "/static/a.js").map(|x| x.0)
}

fn staged(data: &Path, from: &Manifest, to: &Manifest, files: &[(&str, &[u8])]) {
    stage(data, from, to, "0.1.0", &mem(files), |_| {}).unwrap();
}

#[test]
fn new_pages_wait_for_the_next_start_and_the_ones_in_use_do_not_change() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let own = at("own", 10, &[PAGE, ("static/a.js", b"own")]);
    recover_for(data, "0.1.0", &bytes(&own));
    let files: [(&str, &[u8]); 2] = [PAGE, ("static/a.js", b"new")];
    let new = at("new", 20, &files);
    staged(data, &own, &new, &files);
    assert!(shown(data).is_none() && trial::pending(data).is_none());
    // asked again: nothing is downloaded twice
    assert_eq!(
        stage(data, &own, &new, "0.1.0", &mem(&[]), |_| {}).unwrap(),
        0
    );
    recover_for(data, "0.1.0", &bytes(&own));
    assert_eq!(shown(data).unwrap(), b"new");
    assert_eq!(trial::pending(data).unwrap().starts, 1);
    assert!(!data.join(DIR).exists());
    // a second one over the first keeps the first for a return
    trial::confirm(data);
    let next: [(&str, &[u8]); 2] = [PAGE, ("static/a.js", b"next")];
    staged(data, &new, &at("next", 30, &next), &next);
    recover_for(data, "0.1.0", &bytes(&own));
    assert_eq!(shown(data).unwrap(), b"next");
    assert_eq!(trial::previous(data).unwrap().version, "new");
}

#[test]
fn a_new_program_and_newer_pages_need_one_start() {
    let v1 = at(
        "v1",
        10,
        &[PAGE, ("static/a.js", b"1"), ("static/b.js", b"b")],
    );
    let v2 = at(
        "v2",
        20,
        &[PAGE, ("static/a.js", b"2"), ("static/b.js", b"b")],
    );
    let files: [(&str, &[u8]); 3] = [PAGE, ("static/a.js", b"3"), ("static/b.js", b"b")];
    let site = at("site", 30, &files);
    // the pages waited, or were already in use
    for in_use in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        recover_for(data, "0.1.0", &bytes(&v1));
        staged(data, &v1, &site, &files);
        if in_use {
            recover_for(data, "0.1.0", &bytes(&v1));
            trial::confirm(data);
        }
        recover_for(data, "0.2.0", &bytes(&v2));
        assert_eq!(shown(data).unwrap(), b"3", "in use {in_use}");
        let local = local_manifest(data, &bytes(&v2)).unwrap();
        assert!(matches!(
            check(&local, &site, "0.2.0"),
            Check::Uptodate { .. }
        ));
        // tried again with this program; a failure shows its own page, never one from before it
        assert!(trial::pending(data).is_some());
        trial::roll_back(data, "failed").unwrap();
        assert!(shown(data).is_none() && !data.join("web").exists());
    }
}

#[test]
fn pages_that_do_not_go_with_the_new_program_are_set_aside() {
    let v1 = at(
        "v1",
        10,
        &[PAGE, ("static/a.js", b"1"), ("static/b.js", b"b")],
    );
    let files: [(&str, &[u8]); 3] = [PAGE, ("static/a.js", b"3"), ("static/b.js", b"b")];
    let site = at("site", 30, &files);
    let v2 = |built, b: &[u8]| {
        at(
            "v2",
            built,
            &[PAGE, ("static/a.js", b"2"), ("static/b.js", b)],
        )
    };
    for (name, own) in [
        ("older than the page of the program", v2(40, b"b")),
        ("made at the same time", v2(30, b"b")),
        (
            "a file it leaves to the program is another one there",
            v2(20, b"changed"),
        ),
    ] {
        for in_use in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let data = tmp.path();
            recover_for(data, "0.1.0", &bytes(&v1));
            staged(data, &v1, &site, &files);
            if in_use {
                recover_for(data, "0.1.0", &bytes(&v1));
            }
            recover_for(data, "0.2.0", &bytes(&own));
            assert!(shown(data).is_none(), "{name}, in use {in_use}");
            assert!(trial::pending(data).is_none() && trial::previous(data).is_none());
            assert!(!data.join(DIR).exists());
        }
    }
}

#[test]
fn a_page_adapted_in_another_way_or_damaged_is_not_shown() {
    let own = at("own", 10, &[PAGE]);
    let html = format!("{INDEX}<p>new</p>");
    let files: [(&str, &[u8]); 1] = [("index.html", html.as_bytes())];
    let site = at("site", 30, &files);
    for (name, damage) in [
        (
            "patched otherwise",
            "<script src=\"static/old-shim.js\"></script>",
        ),
        ("cut", ""),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        recover_for(data, "0.1.0", &bytes(&own));
        staged(data, &own, &site, &files);
        let page = data.join(DIR).join("index.html");
        let text = fs::read_to_string(&page).unwrap();
        assert!(
            fits(&data.join(DIR), "0.1.0", &own),
            "as downloaded it fits"
        );
        fs::write(
            &page,
            if damage.is_empty() {
                String::new()
            } else {
                text + damage
            },
        )
        .unwrap();
        folder::write_check(&data.join(DIR)).unwrap();
        recover_for(data, "0.1.0", &bytes(&own));
        assert!(!data.join("web").exists(), "{name}");
    }
}

#[test]
fn the_previous_program_put_back_shows_its_own_page() {
    let v1 = at("v1", 10, &[PAGE, ("static/a.js", b"1")]);
    let v2 = at("v2", 20, &[PAGE, ("static/a.js", b"2")]);
    let files: [(&str, &[u8]); 2] = [PAGE, ("static/a.js", b"3")];
    let site = at("site", 30, &files);
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    recover_for(data, "0.1.0", &bytes(&v1));
    staged(data, &v1, &site, &files);
    recover_for(data, "0.2.0", &bytes(&v2));
    assert_eq!(shown(data).unwrap(), b"3");
    let next: [(&str, &[u8]); 2] = [PAGE, ("static/a.js", b"4")];
    staged(data, &site, &at("next", 40, &next), &next);
    recover_for(data, "0.1.0", &bytes(&v1));
    assert!(shown(data).is_none() && !data.join(DIR).exists());
}

#[test]
fn the_page_of_an_update_is_the_page_prepare_py_writes() {
    let py = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/prepare.py")).unwrap();
    let put = py
        .lines()
        .filter(|l| l.contains("html.replace("))
        .collect::<String>();
    let html = patch_index(&format!("{INDEX}{APP_CSS}")).unwrap();
    let parts = |tag: &str| {
        put.split(tag)
            .skip(1)
            .filter_map(|x| x.split('"').next())
            .map(|f| format!("{tag}{f}\""))
            .collect::<Vec<_>>()
    };
    let all = [
        parts("<script src=\""),
        parts("<link rel=\"stylesheet\" href=\""),
    ]
    .concat();
    assert!(all.len() >= 4, "{all:?}");
    for t in all {
        assert!(html.contains(&t), "{t} is not in the page of an update");
    }
    assert_eq!(unpatched(&html), format!("{INDEX}{APP_CSS}"));
}

#[test]
fn the_packages_of_the_libraries_do_not_come_with_the_pages() {
    let list = "static/librerie/catalogo.json";
    let m = at(
        "m",
        1,
        &[(list, b"{}"), ("static/librerie/x/zstd/000.bin", b"big")],
    );
    assert_eq!(diff(&at("own", 0, &[]), &m), [list]);
}

#[test]
fn a_page_saved_by_an_older_app_without_the_menu_script_does_not_stay_with_a_new_program() {
    let tmp = tempfile::tempdir().unwrap();
    let web = tmp.path().join("web");
    fs::create_dir_all(web.join("static")).unwrap();
    let new = at("new", 20, &[PAGE]);
    fs::write(web.join(MANIFEST), bytes(&new)).unwrap();
    let own = at("own", 10, &[PAGE]);
    let patched = patch_index(INDEX).unwrap();
    fs::write(web.join("index.html"), &patched).unwrap();
    assert!(fits(&web, "0.1.0", &own));
    // the same page as an older app wrote it, with the shim alone: the program shows its own page instead, and the menu is back
    let old = patched.replacen("<script src=\"static/desktop-menu.js\"></script>\n", "", 1);
    assert_ne!(old, patched);
    fs::write(web.join("index.html"), old).unwrap();
    assert!(!fits(&web, "0.1.0", &own));
}

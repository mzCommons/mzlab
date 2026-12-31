//! Tests of the menu table and of the Windows/Linux key list.

use super::*;
use std::collections::HashSet;

#[test]
fn ids_and_keys_are_unique() {
    let all = items();
    let ids: HashSet<_> = all.iter().map(|i| i.id).collect();
    assert_eq!(ids.len(), all.len(), "an id is used twice");
    let keys: Vec<_> = all.iter().filter_map(|i| i.accel).collect();
    let set: HashSet<_> = keys.iter().collect();
    assert_eq!(set.len(), keys.len(), "a key is used twice");
}

/// The views have the order and the numbers of the buttons in the header.
#[test]
fn the_views_are_one_two_three() {
    let keys: Vec<_> = items()
        .iter()
        .filter(|i| ["view.data", "view.flow", "view.draw"].contains(&i.id))
        .map(|i| (i.id, i.accel.unwrap_or("")))
        .collect();
    assert_eq!(
        keys,
        [
            ("view.data", "CmdOrCtrl+1"),
            ("view.flow", "CmdOrCtrl+2"),
            ("view.draw", "CmdOrCtrl+3")
        ]
    );
}

/// `cmd.<id>` is a command of the page: the one list of the toolbar and Search has it, so the menu cannot drift from them.
#[test]
fn every_command_entry_is_a_command_of_the_page() {
    // each file by its whole path: a folder here would make every web change run the Rust tests (tools/ci_inputs.py)
    let js: String = [
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../mzlab/web/barra.js"),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../mzlab/web/search-commands.js"
        ),
    ]
    .iter()
    .map(|f| std::fs::read_to_string(f).expect(f))
    .collect();
    let mut n = 0;
    for i in items() {
        if let Some(id) = i.id.strip_prefix("cmd.") {
            n += 1;
            assert!(
                js.contains(&format!("    {{ id: \"{id}\", ")),
                "no command {id} in the page"
            );
        }
    }
    assert!(n > 20, "{n}");
}

/// Every item the page must answer has its line in the shim, and the shim has no line that the menu never sends.
#[test]
fn page_items_match_the_shim() {
    let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/shim/desktop-menu.js"))
        .expect("shim/desktop-menu.js");
    let in_shim: HashSet<String> = js
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"")) // a table line: `"file.open": ...`
        .filter_map(|l| l.split_once("\":").map(|(id, _)| id.to_string()))
        .collect();
    let page: HashSet<String> = items()
        .iter()
        .filter(|i| i.run == Run::Page && !i.id.starts_with("cmd.")) // those run by their command
        .map(|i| i.id.to_string())
        .collect();
    assert_eq!(page, in_shim);
}

#[test]
fn every_key_of_the_mac_menu_has_one_here_or_a_reason() {
    let here: HashSet<_> = keys(Os::Windows).into_iter().map(|k| k.id).collect();
    for i in items().into_iter().filter(|i| i.accel.is_some()) {
        let known = here.contains(i.id)
            || PAGE_OWNS.contains(&i.id)
            || NO_KEY_HERE
                .iter()
                .any(|(id, why)| *id == i.id && !why.is_empty());
        assert!(
            known,
            "{} has a key on macOS and none here, with no reason",
            i.id
        );
    }
}

#[test]
fn combos_are_unique_and_follow_the_table() {
    for os in [Os::Windows, Os::Linux] {
        let ks = keys(os);
        let set: HashSet<_> = ks.iter().map(|k| k.combo.clone()).collect();
        assert_eq!(set.len(), ks.len(), "a combination is used twice");
    }
    let k = keys(Os::Windows);
    assert!(k.iter().any(|k| k.id == "view.data" && k.combo == "Ctrl+1"));
    assert!(k
        .iter()
        .any(|k| k.id == "app.settings" && k.combo == "Ctrl+,"));
    assert!(k.iter().all(|k| k.id != "std.quit"), "Ctrl+Q is Linux only");
    assert!(keys(Os::Linux).iter().any(|k| k.id == "std.quit"));
}

/// The page keeps its own keys: none of the combinations here is one of azioni-tasti.js, and the two items it owns are really its keys.
#[test]
fn page_keys_are_left_alone() {
    let js = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mzlab/web/azioni-tasti.js"
    ))
    .expect("azioni-tasti.js");
    assert!(
        js.contains("key: \"o\", mod: true") && js.contains("key: \"e\", mod: true"),
        "the page no longer owns Ctrl+O / Ctrl+E"
    );
    let page_mod_keys: Vec<String> = js
        .match_indices("mod: true")
        .filter_map(|(at, _)| {
            js[..at].rfind("key: \"").map(|k| {
                js[k + 6..]
                    .chars()
                    .next()
                    .map(|_| js[k + 6..].split('"').next().unwrap_or("").to_string())
            })
        })
        .flatten()
        .collect();
    for k in keys(Os::Linux) {
        let last = k.combo.rsplit('+').next().unwrap_or("").to_lowercase();
        if k.combo.starts_with("Ctrl+") && !k.combo.contains("Shift") {
            assert!(
                !page_mod_keys.contains(&last),
                "{} clashes with a key of the page",
                k.combo
            );
        }
    }
}

/// The same list is the answer the e2e gives its fake `menu_keys`: one truth for both sides.
#[test]
fn the_key_list_is_the_one_the_shim_test_reads() {
    let want = serde_json::to_string_pretty(&keys(Os::Linux)).unwrap() + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/menu_keys.json");
    if std::env::var_os("MZLAB_WRITE_GOLDEN").is_some() {
        std::fs::write(path, &want).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n"),
        want,
        "run with MZLAB_WRITE_GOLDEN=1 to rewrite it"
    );
}

/// The macOS list of the shortcuts help: the e2e gives it to its fake `help_keys`.
#[test]
fn the_mac_key_list_is_the_one_the_help_test_reads() {
    let want = serde_json::to_string_pretty(&help_keys(Os::Mac)).unwrap() + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/help_keys_mac.json");
    if std::env::var_os("MZLAB_WRITE_GOLDEN").is_some() {
        std::fs::write(path, &want).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n"),
        want,
        "run with MZLAB_WRITE_GOLDEN=1 to rewrite it"
    );
}

/// macOS keeps Cmd, the others Ctrl; every key of every system has its name in the help (`scorc.app.<id>`).
#[test]
fn every_help_key_has_its_modifier_and_its_name() {
    let lang = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mzlab/web/lang/en/update-chip.js"
    ))
    .unwrap();
    for os in [Os::Mac, Os::Windows, Os::Linux] {
        for k in help_keys(os) {
            let mac = os == Os::Mac;
            assert_eq!(
                k.combo.contains("Cmd"),
                mac && k.combo != "F11",
                "{:?} {}",
                os,
                k.combo
            );
            assert!(mac || !k.combo.contains("Cmd"), "{:?} {}", os, k.combo);
            assert!(
                lang.contains(&format!("\"scorc.app.{}\"", k.id)),
                "no help name for {}",
                k.id
            );
        }
    }
    assert!(keys(Os::Mac)
        .iter()
        .any(|k| k.id == "std.quit" && k.combo == "Cmd+Q"));
    assert!(!keys(Os::Windows).iter().any(|k| k.id == "std.quit"));
}

#[test]
fn the_zoom_items_walk_the_saved_steps() {
    let level = |from: f64, id: &str| crate::zoom_level::next(from, zoom_action(id).unwrap());
    assert_eq!(level(1.1, "view.zoom.in"), 1.25);
    assert_eq!(level(1.25, "view.zoom.out"), 1.1);
    assert_eq!(level(1.25, "view.zoom.reset"), 1.0);
    for i in items() {
        assert_eq!(
            zoom_action(i.id).is_some(),
            i.id.starts_with("view.zoom."),
            "{}",
            i.id
        );
    }
}

/// The help shows the three zoom keys with the modifier of the system, and the key lists the shim binds do not repeat them.
#[test]
fn the_help_lists_the_zoom_keys() {
    for (os, m) in [(Os::Mac, "Cmd"), (Os::Windows, "Ctrl"), (Os::Linux, "Ctrl")] {
        let h = help_keys(os);
        for (id, k) in [
            ("view.zoom.in", "="),
            ("view.zoom.out", "-"),
            ("view.zoom.reset", "0"),
        ] {
            assert!(
                h.iter()
                    .any(|x| x.id == id && x.combo == format!("{m}+{k}")),
                "{os:?} {id}"
            );
            assert!(
                !keys(os).iter().any(|x| x.id == id),
                "{os:?} {id} bound twice"
            );
        }
    }
}

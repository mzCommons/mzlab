use super::*;

fn info(pos: u32, neg: u32, tech: Option<Tech>) -> LibInfo {
    LibInfo {
        pos,
        neg,
        tech,
        version: "2026.1".into(),
        sha256: "ab".into(),
        ..LibInfo::default()
    }
}

#[test]
fn the_polarity_and_the_technique_decide_and_the_names_order() {
    let (b, a, ei, both, none) = (
        info(0, 9, Some(Tech::LcMsms)),
        info(7, 0, Some(Tech::LcMsms)),
        info(5, 5, Some(Tech::GcEi)),
        info(3, 3, Some(Tech::LcMsms)),
        info(0, 0, None),
    );
    let offers = [
        Offer {
            name: "z-both.mzlib",
            info: &both,
        },
        Offer {
            name: "b-neg.mzlib",
            info: &b,
        },
        Offer {
            name: "a-pos.mzlib",
            info: &a,
        },
        Offer {
            name: "ei.mzlib",
            info: &ei,
        },
        Offer {
            name: "m-unstated.mzlib",
            info: &none,
        },
    ];
    let names = |m| {
        choose(&offers, m)
            .iter()
            .map(|&i| offers[i].name)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(Mode::Pos),
        ["a-pos.mzlib", "m-unstated.mzlib", "z-both.mzlib"]
    );
    assert_eq!(
        names(Mode::Neg),
        ["b-neg.mzlib", "m-unstated.mzlib", "z-both.mzlib"]
    );
}

#[test]
fn an_empty_choice_is_the_no_library_state() {
    let t = info(0, 4, Some(Tech::LcMsms));
    let offers = [Offer {
        name: "n.mzlib",
        info: &t,
    }];
    let picked = choose(&offers, Mode::Pos);
    assert!(picked.is_empty());
    let j = to_json(&offers, &picked, Mode::Pos);
    assert_eq!(
        j,
        r#"{"schema":"installed-libs/1","mode":"pos","none":true,"libraries":[]}"#
    );
    let j = to_json(&offers, &choose(&offers, Mode::Neg), Mode::Neg);
    assert_eq!(
        j,
        r#"{"schema":"installed-libs/1","mode":"neg","none":false,"libraries":[{"name":"n.mzlib","version":"2026.1","sha256":"ab"}]}"#
    );
}

#[test]
fn the_page_choice_keeps_the_ids_and_refuses_a_wrong_mode() {
    let offers = r#"[{"id":"x2","name":"b.mzlib","version":"1","sha256":"s","tech":"lc_msms","pos":3,"neg":0},{"id":"x1","name":"a.mzlib","version":"2","sha256":"t","tech":"lc_msms","pos":1,"neg":1},{"id":"x3","name":"c.mzlib","tech":"gc_ei","pos":9,"neg":0}]"#;
    let j = choose_json(offers, "esi+").unwrap();
    assert_eq!(
        j,
        r#"{"schema":"installed-libs/1","mode":"pos","none":false,"libraries":[{"id":"x1","name":"a.mzlib","version":"2","sha256":"t"},{"id":"x2","name":"b.mzlib","version":"1","sha256":"s"}]}"#
    );
    assert!(choose_json("[]", "neg").unwrap().contains("\"none\":true"));
    assert!(choose_json(offers, "up").is_err());
}

#[test]
fn at_most_sixteen_libraries_are_searched() {
    let t = info(1, 0, Some(Tech::LcMsms));
    let names: Vec<String> = (0..20).map(|k| format!("l{k:02}.mzlib")).collect();
    let offers: Vec<Offer> = names.iter().map(|n| Offer { name: n, info: &t }).collect();
    assert_eq!(choose(&offers, Mode::Pos).len(), MAX_LIBS);
}

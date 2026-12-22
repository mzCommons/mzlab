use super::*;
use crate::manifest::Item;

fn item(name: &str, tech: Option<Tech>, pos: u32, neg: u32) -> Item {
    Item {
        name: name.into(),
        tech: tech.map_or("", |t| t.as_str()).into(),
        pos,
        neg,
        ..Item::default()
    }
}

fn names(items: &[Item], mode: Mode) -> Vec<&str> {
    let refs: Vec<&Item> = items.iter().collect();
    let k = choose_items(&refs, mode);
    assert!(k.left_out.is_empty());
    k.picked.iter().map(|&i| items[i].name.as_str()).collect()
}

/// The page's offers of the same libraries, and the names it gets back.
fn page(items: &[Item], mode: &str) -> (Vec<String>, Vec<String>) {
    let rows: Vec<String> = items
        .iter()
        .map(|l| {
            format!(
                r#"{{"id":"x","name":"{}","tech":"{}","pos":{},"neg":{}}}"#,
                l.name, l.tech, l.pos, l.neg
            )
        })
        .collect();
    let doc = choose_json(&format!("[{}]", rows.join(",")), mode).unwrap();
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    let list = |k: &str| v.get(k).map_or(Vec::new(), |l| l.arr().to_vec());
    (
        list("libraries")
            .iter()
            .map(|l| l.get("name").unwrap().str().unwrap().to_string())
            .collect(),
        list("left_out")
            .iter()
            .map(|l| l.str().unwrap().to_string())
            .collect(),
    )
}

#[test]
fn the_polarity_and_the_technique_decide_and_the_names_order() {
    let ms = Some(Tech::LcMsms);
    let items = [
        item("z-both.mzlib", ms, 3, 3),
        item("b-neg.mzlib", ms, 0, 9),
        item("a-pos.mzlib", ms, 7, 0),
        item("ei.mzlib", Some(Tech::GcEi), 5, 5),
        item("m-unstated.mzlib", None, 0, 0),
    ];
    let (pos, neg) = (
        ["a-pos.mzlib", "m-unstated.mzlib", "z-both.mzlib"],
        ["b-neg.mzlib", "m-unstated.mzlib", "z-both.mzlib"],
    );
    assert_eq!(names(&items, Mode::Pos), pos);
    assert_eq!(names(&items, Mode::Neg), neg);
    assert_eq!(page(&items, "pos").0, pos);
    assert_eq!(page(&items, "neg").0, neg);
}

#[test]
fn the_folder_of_a_file_does_not_change_the_order() {
    let items = [
        item("1/zeta.mzlib", None, 1, 0),
        item("2/alpha.mzlib", None, 1, 0),
        item("C:\\libs\\beta.mzlib", None, 1, 0),
    ];
    assert_eq!(
        names(&items, Mode::Pos),
        ["2/alpha.mzlib", "C:\\libs\\beta.mzlib", "1/zeta.mzlib"]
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
    assert_eq!(
        choose_json("[]", "neg").unwrap(),
        r#"{"schema":"installed-libs/1","mode":"neg","none":true,"libraries":[]}"#
    );
    assert!(choose_json(offers, "up").is_err());
}

#[test]
fn at_most_sixteen_libraries_are_searched_and_the_others_are_named() {
    let items: Vec<Item> = (0..18)
        .rev()
        .map(|k| item(&format!("l{k:02}.mzlib"), None, 1, 0))
        .collect();
    let refs: Vec<&Item> = items.iter().collect();
    let k = choose_items(&refs, Mode::Pos);
    assert_eq!(k.picked.len(), MAX_LIBS);
    let out: Vec<&str> = k.left_out.iter().map(|&i| items[i].name.as_str()).collect();
    assert_eq!(out, ["l16.mzlib", "l17.mzlib"]);
    let (searched, left) = page(&items, "pos");
    assert_eq!(
        (searched.len(), left),
        (MAX_LIBS, vec!["l16.mzlib".into(), "l17.mzlib".into()])
    );
}

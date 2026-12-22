//! User tags in the view: the `tag` rule (has / has not), the `tags` key of the view spec (round trip, same digest without tags), and the last `tags` column of the
//! exports, written only when the view holds tags.

use mzlab_feat::export::{csv_full, csv_semicolon, Ctx};
use mzlab_feat::filters::Rule;
use mzlab_feat::norm::Method;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::tags::Tags;
use mzlab_feat::view;

fn table() -> Aligned {
    let mut t = Aligned::with_capacity(2, 3);
    for (mz, rt) in [(200.0, 5.0), (250.0, 6.0), (300.0, 7.0)] {
        t.mz.push(mz);
        t.rt.push(rt);
        for a in [1e6, 2e6] {
            t.area.push(a);
            t.height.push(1e5);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    t
}

fn samples() -> Vec<Sample> {
    let f: Vec<(String, String)> = ["s1.mzML", "s2.mzML"]
        .iter()
        .map(|n| (n.to_string(), "00".repeat(32)))
        .collect();
    propose(&f)
}

fn tags() -> Tags {
    let v = mzlab_core::json::parse(br#"{"1":["check"],"3":["IS","check"]}"#).unwrap();
    Tags::from_value(&v).unwrap()
}

fn with_tags(rules: &[Rule]) -> view::View {
    view::build_tagged(
        &table(),
        &samples(),
        &Method::None,
        rules,
        (Default::default(), tags()),
    )
    .unwrap()
}

#[test]
fn the_tag_rule_keeps_or_drops_the_rows_that_have_the_word() {
    let has = with_tags(&[Rule::Tag("check".into(), true)]);
    assert_eq!(has.rows, [0, 2]);
    let not = with_tags(&[Rule::Tag("check".into(), false)]);
    assert_eq!(not.rows, [1]);
    assert_eq!(with_tags(&[Rule::Tag("IS".into(), true)]).rows, [2]);
    assert_eq!(
        with_tags(&[Rule::Tag("nothing".into(), true)]).rows,
        Vec::<u32>::new()
    );
}

#[test]
fn the_spec_carries_the_tags_and_reads_them_back() {
    let v = with_tags(&[Rule::Tag("check".into(), true)]);
    let spec = v.spec_json();
    assert!(
        spec.contains(r#""tags":{"1":["check"],"3":["IS","check"]}"#),
        "{spec}"
    );
    assert!(
        spec.contains(r#"{"rule":"tag","word":"check","has":true}"#),
        "{spec}"
    );
    let back = view::from_spec(&table(), &samples(), spec.as_bytes()).unwrap();
    assert_eq!(
        (back.rows.clone(), back.digest(&table())),
        (v.rows.clone(), v.digest(&table()))
    );
    // a view with no tags writes no `tags` key: the digest of every existing view stays the same
    let plain = view::build(&table(), &samples(), &Method::None, &[]).unwrap();
    assert!(!plain.spec_json().contains("tags"));
    // a bad word or a bad id is refused
    let bad = spec.replace("\"IS\"", "\"I S\"");
    assert_eq!(
        view::from_spec(&table(), &samples(), bad.as_bytes())
            .unwrap_err()
            .key,
        "err.tags.word"
    );
    let bad = spec.replace("\"3\":[", "\"x\":[");
    assert_eq!(
        view::from_spec(&table(), &samples(), bad.as_bytes())
            .unwrap_err()
            .key,
        "error.badView"
    );
}

#[test]
fn exports_get_a_last_tags_column_only_with_tags() {
    let (t, s) = (table(), samples());
    let tagged = with_tags(&[]);
    let plain = view::build(&t, &s, &Method::None, &[]).unwrap();
    let ctx = |v| Ctx {
        table: &t,
        samples: &s,
        view: Some(v),
        table_sha256: "ab",
        polarity: 1,
    };
    let (a, b) = (
        csv_full(&ctx(&tagged), false),
        csv_full(&ctx(&plain), false),
    );
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    assert!(a[0].ends_with(",tags") && !b[0].contains("tags"));
    assert!(
        a[1].ends_with(",check") && a[2].ends_with(',') && a[3].ends_with(",IS;check"),
        "{a:?}"
    );
    for (x, y) in a.iter().zip(&b).skip(1) {
        assert!(x.starts_with(&format!("{y},")), "{x}");
    }
    // two tags hold the separator of this file: one quoted cell, not two
    let sheet = csv_semicolon(&ctx(&tagged));
    assert!(
        sheet.lines().next().unwrap().ends_with(";tags")
            && sheet.lines().nth(3).unwrap().ends_with(";\"IS;check\""),
        "{sheet}"
    );
    assert!(!csv_semicolon(&ctx(&plain)).contains("tags"));
}

#[test]
fn the_route_edits_a_document_and_checks_the_row() {
    let t = table();
    let req = |doc: &str, rest: &str| {
        format!(
            r#"{{"doc":{},{rest}}}"#,
            mzlab_core::json::Out::default().str(doc).0
        )
    };
    let a = mzlab_feat::tags::route(
        &t,
        &req("", r#""op":"add","id":2,"word":"check","actor":"agent""#),
    )
    .unwrap();
    assert_eq!(
        a,
        r#"{"log":[{"actor":"agent","id":2,"op":"add","word":"check"}],"schema":"tags/1","tags":{"2":["check"]}}"#
    );
    // a second add is a no-op and the same text comes back; list gives the same; undo empties
    assert_eq!(
        mzlab_feat::tags::route(&t, &req(&a, r#""op":"add","id":2,"word":"check""#)).unwrap(),
        a
    );
    assert_eq!(
        mzlab_feat::tags::route(&t, &req(&a, r#""op":"list""#)).unwrap(),
        a
    );
    let u = mzlab_feat::tags::route(&t, &req(&a, r#""op":"undo""#)).unwrap();
    assert_eq!(u, r#"{"log":[],"schema":"tags/1","tags":{}}"#);
    for (rest, key) in [
        (r#""op":"add","id":99,"word":"x""#, "error.rowNotFound"),
        (r#""op":"add","id":1,"word":"a b""#, "err.tags.word"),
        (
            r#""op":"add","id":1,"word":"x","actor":"robot""#,
            "err.oplog.actor",
        ),
        (r#""op":"zap""#, "err.tags.read"),
    ] {
        assert_eq!(
            mzlab_feat::tags::route(&t, &req("", rest)).unwrap_err().key,
            key,
            "{rest}"
        );
    }
}

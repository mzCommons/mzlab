use mzlab_core::json::parse;

use super::*;
use crate::tools::value;

fn v(s: &str) -> Value {
    parse(s.as_bytes()).unwrap()
}

fn json(v: &Value) -> String {
    let mut o = mzlab_core::json::Out::default();
    value(&mut o, v);
    o.0
}

fn names() -> Names {
    Names::new(&v(
        r#"{"files":["Quillfeather-7.mzML","Quillfeather-7-b.mzML","blank.raw","Quill_20260102.mzML.gz","Quill.wiff"],
        "inputs":["Quillfeather-7.mzML","quill list.csv","metadata","Quill.wiff@2"],"samples":["Patient Quill","A","12"],
        "params":[{"ref":"quillfeather*, *blank*,t0*"},{"any":"*7-b,zz*","n":3}]}"#,
    ))
}

#[test]
fn every_form_of_a_name_becomes_its_alias_and_comes_back() {
    for (real, alias) in [
        ("file:Quillfeather-7.mzML", "file:f1"),
        ("Quillfeather-7", "f1_stem"),
        ("Quillfeather-7-b.mzML and Quillfeather-7", "f2 and f1_stem"),
        ("Quill_20260102.mzML.gz", "f4"),
        ("Quill.wiff@2:3=lock", "f5@2:3=lock"),
        ("(quill list.csv)", "(in1)"),
        ("Patient Quill, 12", "sample1, 12"),
        ("quillfeather*, t0*, *blank*", "pattern1, t0*, *blank*"),
        (
            "blank.raw is a blank of the metadata",
            "f3 is a blank of the metadata",
        ),
    ] {
        let mut n = names();
        assert_eq!(n.hide_text(real), alias);
        assert_eq!(n.show_text(alias), real);
    }
    let mut n = names();
    assert_eq!(
        n.hide_text("QUILLFEATHER-7.MZML, xQuillfeather-7x"),
        "f1, xQuillfeather-7x"
    );
    // the form with the long digits masked, as `inspection/1` shows it
    assert_eq!(n.hide_text("Quill_########.mzML.gz"), "f4");
}

#[test]
fn a_folder_of_this_computer_is_an_alias_that_comes_back() {
    for (real, alias) in [
        ("/data/quill/my study/Quillfeather-7.mzML", "dir1/f1"),
        (
            "cannot read \"/data/quill/out put\" now",
            "cannot read \"dir1\" now",
        ),
        (r"D:\Work\quill\runs\Quill.wiff", r"dir1\f5"),
        (r"\\host\share\x.raw", "dir1"),
        ("file:~/quill/x", "file:dir1"),
        ("file:///srv/quill/x", "file://dir1"),
    ] {
        let mut n = names();
        assert_eq!(n.hide_text(real), alias, "{real}");
        assert_eq!(n.show_text(alias), real);
    }
    let mut n = names();
    assert_eq!(n.hide_text("/a/x"), "dir1");
    n.update(&v("{}"));
    assert_eq!(
        (n.hide_text("/b/y"), n.hide_text("/a/x")),
        ("dir2".to_string(), "dir1".to_string())
    );
    for same in [
        "https://mzlab.example/a/b",
        "mg/L, m/z and L0/L1/L2",
        "1 / 2 / 3",
        "a//b",
        "[M+H]+/[M+Na]+",
    ] {
        assert_eq!(n.hide_text(same), same);
    }
}

/// Another file opens before the others and one closes: every alias already given stays, and the new file takes the one the page gives it.
#[test]
fn an_alias_never_changes_in_a_conversation() {
    let mut n = Names::new(&v(
        r#"{"files":[{"name":"Quill-b.mzML","alias":"f1"}],"inputs":["quill list.csv","Quill-a.mzML"]}"#,
    ));
    let text = "Quill-b.mzML, quill list.csv, Quill-a.mzML";
    let before = n.hide_text(text);
    assert_eq!(before, "f1, in1, in2");
    n.update(&v(
        r#"{"files":[{"name":"Quill-a.mzML","alias":"f2"}],"inputs":["quill other.csv"]}"#,
    ));
    assert_eq!(n.hide_text(text), before);
    assert_eq!(n.hide_text("quill other.csv"), "in3");
    // the file that was an input is known by both
    assert_eq!(
        n.show_text("in2 f2 f2_stem"),
        "Quill-a.mzML Quill-a.mzML Quill-a"
    );
}

/// The words of mzLab itself (the steps the assistant reads) are not taken for paths or names.
#[test]
fn the_descriptors_of_the_steps_do_not_change() {
    let text = include_str!("../../../docs/schemi/steps-1.json");
    let mut n = names();
    for line in text.lines() {
        assert_eq!(n.hide_text(line), line);
    }
}

#[test]
fn hide_reaches_keys_and_nested_values() {
    let doc = v(r#"{"Quillfeather-7.mzML":{"a":["Patient Quill",1.5,null,true]},"alias":"f1"}"#);
    assert_eq!(
        json(&names().hide(&doc)),
        r#"{"f1":{"a":["sample1",1.5,null,true]},"alias":"f1"}"#
    );
}

#[test]
fn only_the_arguments_that_hold_a_name_come_back() {
    let n = names();
    let plan = r#"{"plan":{"format":"mzflow/2","inputs":[{"name":"f1","sha256":"","type":"mzml"}],"steps":[{"id":"f1","step":"table.compare@1","in":{"table":"f1","index":["file:f1","f2"]},"params":{"ref":"f1_stem","n":2}}]},"note":"f2 is new"}"#;
    let real = r#"{"plan":{"format":"mzflow/2","inputs":[{"name":"Quillfeather-7.mzML","sha256":"","type":"mzml"}],"steps":[{"id":"f1","step":"table.compare@1","in":{"table":"f1","index":["file:Quillfeather-7.mzML","f2"]},"params":{"ref":"Quillfeather-7","n":2}}]},"note":"Quillfeather-7-b.mzML is new"}"#;
    assert_eq!(json(&n.show_args("flow_propose_plan", &v(plan))), real);
    assert_eq!(
        json(&n.show_args(
            "flow_set_param",
            &v(r#"{"instance":"f1","name":"ref","value":"f1_stem"}"#)
        )),
        r#"{"instance":"f1","name":"ref","value":"Quillfeather-7"}"#
    );
    assert_eq!(
        json(&n.show_args(
            "ask_user",
            &v(r#"{"questions":[{"id":"q","text":"Is f1 a blank?"}]}"#)
        )),
        r#"{"questions":[{"id":"q","text":"Is Quillfeather-7.mzML a blank?"}]}"#
    );
    for (tool, args) in [
        ("data_inspect", r#"{"files":["f1"]}"#),
        ("chart_make", r#"{"spec":{"view":"tic:f1"}}"#),
        ("flow_check", r#"{"plan":7}"#),
    ] {
        assert_eq!(json(&n.show_args(tool, &v(args))), args);
    }
}

/// mzLab reads groups, series and conditions in the names of the files: they are names too. A label that no file name holds was typed by the user.
#[test]
fn a_group_read_from_the_file_names_is_an_alias() {
    let page = r#"{"files":["QF_Quillan-uv_T10.mzML","TW_Quillan-uv_T10.mzML","blank_T0.mzML"],
        "rows":[{"file":"QF_Quillan-uv_T10.mzML","sample_id":"QF_Quillan-uv","group":"QF-Quillan-uv","series":"Quillan-uv","matrix":"QF","batch":"day one",
            "extra":{"lamp":"quillan","dose":3,"site":"river"}},{"group":"blank","series":"T0","extra":{}}],
        "params":[{"condition":"Quillan-uv","blank":"blank","ref":"quillan","mode":"quill"}]}"#;
    let mut n = Names::new(&v(page));
    let text = "QF-Quillan-uv, Quillan-uv, quillan; day one, river, blank, T0, quill";
    let hidden = n.hide_text(text);
    assert_eq!(
        hidden,
        "group1, group2, group3; day one, river, blank, T0, quill"
    );
    assert_eq!(n.show_text(&hidden), text);
    n.update(&v(
        r#"{"rows":[{"group":"QF-Quillan-uv"},{"group":"UV Quillan"}]}"#,
    ));
    assert_eq!(n.hide_text(text), hidden);
    assert_eq!(n.hide_text("UV Quillan"), "group4");
}

//! An external table as a run folder: rows in the order of the ids with their external id, cell states, names, roles of MS-DIAL, and a loss report that
//! counts what the readers leave out. Invented values.

use mzlab_core::error::Error;
use mzlab_core::flow::build_agent;
use mzlab_core::json::{parse, Value};

use super::{run_folder, Imported};
use crate::aligned::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};
use crate::store::read_table;

const FULL: &str = "id,mz,rt,datafile:B_blank.mzML:feature_state,datafile:B_blank.mzML:area,datafile:A.mzML:feature_state,datafile:A.mzML:area,datafile:A.mzML:height,note
77,300.5,2.0,ESTIMATED,40,DETECTED,900,12,x
12,200.25,3.5,UNKNOWN,0,DETECTED,500,7,y
9,200.25,1.5,DETECTED,30,UNKNOWN,,0,z
,150.1,1.0,DETECTED,30,DETECTED,30,1,
";
const DIAL: &str = "\t\t\tClass\tctrl\ttreated\tNA
\t\t\tFile type\tBlank\tSample\tNA
\t\t\tInjection order\t4\t2\tNA
\t\t\t\t\t\tAverage
Alignment ID\tAverage Rt(min)\tAverage Mz\tMetabolite name\tS1\tS2\ttreated
0\t5.2\t184.1\tAlpha\t0\t25\t25
1\t6.0\t150.5\tUnknown\t10\t20\t20
";

fn import(files: &[(&str, &str)], polarity: &str) -> Result<Imported, Error> {
    let files: Vec<(&str, &[u8])> = files.iter().map(|f| (f.0, f.1.as_bytes())).collect();
    run_folder(&files, polarity, &build_agent("test", None))
}

fn file<'a>(got: &'a Imported, name: &str) -> &'a [u8] {
    let found = got.files.iter().find(|f| f.0 == name);
    &found
        .unwrap_or_else(|| panic!("{name} is not in the folder"))
        .1
}

fn json(got: &Imported, name: &str) -> Value {
    parse(file(got, name)).unwrap()
}

fn table(got: &Imported) -> Aligned {
    read_table(file(got, "import.mzfeat")).unwrap().0
}

fn texts(v: &Value, list: &str, key: &str) -> Vec<String> {
    let all = v.get(list).unwrap().arr().iter();
    all.map(|r| r.get(key).and_then(Value::str).unwrap().to_string())
        .collect()
}

/// `(count, kept)` of a loss, `None` when the report does not name it.
fn loss(report: &str, code: &str) -> Option<(f64, bool)> {
    let v = parse(report.as_bytes()).unwrap();
    let all = v.get("loss").unwrap().arr();
    let l = all
        .iter()
        .find(|l| l.get("code").and_then(Value::str) == Some(code))?;
    Some((l.get("count")?.f64()?, l.get("kept")?.bool()?))
}

#[test]
fn the_rows_take_the_order_of_the_ids_and_keep_the_external_one() {
    let got = import(&[("t.csv", FULL)], "positive").unwrap();
    let t = table(&got);
    assert_eq!(
        (t.mz.as_slice(), t.rt.as_slice()),
        (&[200.25, 200.25, 300.5][..], &[1.5, 3.5, 2.0][..])
    );
    assert_eq!(
        texts(&json(&got, "import.json"), "rows", "external_id"),
        ["9", "12", "77"]
    );
    assert_eq!(
        t.state,
        [
            CELL_DETECTED,
            CELL_ABSENT,
            CELL_ABSENT,
            CELL_DETECTED,
            CELL_FILLED,
            CELL_DETECTED
        ]
    );
    assert_eq!(t.area, [30.0, 0.0, 0.0, 500.0, 40.0, 900.0]);
    // a value the table does not give is empty, never made up
    assert!(t.height[0].is_nan() && t.apex_rt[0].is_nan() && t.width[0].is_nan());
    assert_eq!(
        texts(&json(&got, "samples.json"), "samples", "kind"),
        ["blank", "sample"]
    );
}

#[test]
fn the_report_counts_what_is_lost() {
    let got = import(&[("t.csv", FULL), ("odd.txt", "no table here")], "").unwrap();
    let is = |code| loss(&got.report, code);
    assert_eq!(is("files"), Some((1.0, false)));
    assert_eq!(is("columns"), Some((2.0, false)), "height and note");
    assert_eq!(is("lines"), Some((1.0, false)));
    assert_eq!(is("raw_files"), Some((2.0, false)));
    assert_eq!(is("no_area"), Some((2.0, false)));
    assert_eq!(is("cell_state"), None, "the table says it");
    assert_eq!(is("polarity"), Some((1.0, false)));
    assert_eq!(is("warnings"), None, "the polarity is said once");
    // the saved document holds the report shown before
    let open = got.report.trim_end().trim_end_matches('}');
    assert!(file(&got, "import.json").starts_with(open.as_bytes()));
    assert!(!got.files.iter().any(|f| f.0 == "import.identities.json"));
}

#[test]
fn ms_dial_gives_the_roles_the_order_and_the_names() {
    let got = import(&[("a.txt", DIAL)], "negative").unwrap();
    let s = json(&got, "samples.json");
    assert_eq!(
        texts(&s, "samples", "file"),
        ["S2", "S1"],
        "by injection order"
    );
    assert_eq!(texts(&s, "samples", "kind"), ["sample", "blank"]);
    assert_eq!(texts(&s, "samples", "group"), ["treated", "ctrl"]);
    let who = json(&got, "import.identities.json");
    let names: Vec<_> = who
        .arr()
        .iter()
        .map(|r| r.get("name").and_then(Value::str))
        .collect();
    assert_eq!(names, [Some(""), Some("Alpha")]);
    assert_eq!(
        who.arr()[0].get("polarity").and_then(Value::str),
        Some("negative")
    );
    assert_eq!(
        who.arr()[1].get("level").and_then(Value::str),
        Some(""),
        "no mzLab level"
    );
    assert_eq!(
        loss(&got.report, "columns"),
        Some((1.0, false)),
        "the class average"
    );
    assert_eq!(loss(&got.report, "cell_state"), Some((3.0, false)));
}

#[test]
fn the_order_of_the_files_does_not_change_a_byte() {
    let edges = "ID1,ID2,EdgeType,Score,Annotation\n9,12,Cosine,0.8,\n";
    let (a, b) = (("t.csv", FULL), ("e.csv", edges));
    let (x, y) = (import(&[a, b], "").unwrap(), import(&[b, a], "").unwrap());
    assert_eq!((&x.files, &x.report), (&y.files, &y.report));
    assert_eq!(loss(&x.report, "edges"), Some((1.0, true)));
    assert_eq!(import(&[a, a], "").err().unwrap().key, "err.pack.duplicate");
}

#[test]
fn files_without_rows_or_areas_are_refused() {
    for text in [
        "id,mz,rt\n1,200.1,3\n",
        "id,mz,rt,datafile:A:area\n",
        "hello",
    ] {
        let e = import(&[("t.csv", text)], "").err().unwrap();
        assert_eq!(e.key, "err.run.input", "{text}");
    }
}

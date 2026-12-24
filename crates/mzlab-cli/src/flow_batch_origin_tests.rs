//! Who gave each value of a run (`origin` of prov/1 and run-report/2): an automatic plan with one `--set` has that parameter as the person's and the values the
//! plan builder wrote as the plan's.

use mzlab_core::json::{parse, Value};

use super::{batch, dir, series};

/// `step.parameter` of every value of the record given by `who`.
fn given(prov: &Value, who: &str) -> Vec<String> {
    let Some(Value::Obj(acts)) = prov.get("activity") else {
        panic!("no activity");
    };
    let mut out = Vec::new();
    for (id, a) in acts {
        let Some(Value::Obj(o)) = a.get("origin") else {
            continue;
        };
        let mine = o.iter().filter(|(_, v)| v.str() == Some(who));
        out.extend(mine.map(|(k, _)| format!("{id}.{k}")));
    }
    out
}

#[test]
fn one_set_on_an_automatic_plan_is_the_only_value_of_the_user() {
    let root = dir("origin");
    let read = |out: &str, name: &str| {
        let text = std::fs::read(root.join(out).join("g1/run").join(name)).unwrap();
        parse(&text).unwrap()
    };
    let run = |out: &str, sets: &[&str]| assert_eq!(batch(&root, &series(), out, sets).0, 0);
    run("auto", &[]);
    let auto = read("auto", "prov.json");
    assert_eq!(given(&auto, "user"), Vec::<String>::new());
    let plan = given(&auto, "plan");
    assert!(!plan.is_empty() && !given(&auto, "default").is_empty());

    run("set", &["--set", "det.area_from=xic"]);
    let set = read("set", "prov.json");
    assert_eq!(given(&set, "user"), ["det.area_from"]);
    let others = |v: Vec<String>| -> Vec<String> {
        v.into_iter().filter(|k| k != "det.area_from").collect()
    };
    assert_eq!(others(given(&set, "plan")), others(plan));

    // the report says the same, and a measured value has a proof and no origin
    let report = read("set", "report.json");
    let steps = report.get("steps").unwrap().arr();
    let mut user = Vec::new();
    for s in steps {
        let id = s.get("name").or(s.get("id")).and_then(Value::str).unwrap();
        for p in s.get("params").map_or(&[][..], Value::arr) {
            let origin = p.get("origin").and_then(Value::str);
            let measured = p.get("state").and_then(Value::str) == Some("estimated");
            assert_eq!(origin.is_none(), measured, "{id}: {p:?}");
            if origin == Some("user") {
                user.push(format!("{id}.{}", p.get("name").unwrap().str().unwrap()));
            }
        }
    }
    assert_eq!(user, ["det.area_from"]);
    let _ = std::fs::remove_dir_all(&root);
}

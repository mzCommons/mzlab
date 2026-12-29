//! `mzlab-cli msn graph --loss-groups`: the key `loss_groups` is opt-in, leaves the other bytes of the graph alone and says why it has no report when the
//! ion names no adduct. Synthetic infusion of `/api/msntree`.

use std::path::PathBuf;

use crate::execute;

fn run(formula: &str, extra: &[&str]) -> String {
    let f = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/ref/msntree_rotta/msn.mzML");
    let mut a = vec![
        "msn".to_string(),
        "graph".to_string(),
        f.to_str().unwrap().to_string(),
        "--formula".into(),
        formula.into(),
    ];
    a.extend(extra.iter().map(|s| s.to_string()));
    let o = execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn the_key_is_opt_in_and_keeps_the_view_last() {
    let base = run("C14H14N3O5+H", &[]);
    assert!(!base.contains("loss_groups"));
    let t = run("C14H14N3O5+H", &["--loss-groups"]);
    let (prefix, view) = base.trim_end().split_once(",\"view\":").unwrap();
    assert!(t.starts_with(prefix));
    assert!(t.trim_end().ends_with(&format!(",\"view\":{view}")));
    let v = mzlab_core::json::parse(t.as_bytes()).unwrap();
    let set = v.get("loss_groups").unwrap();
    assert_eq!(set.get("schema").unwrap().str(), Some("gas-loss-set/1"));
    assert_eq!(set.get("adduct").unwrap().str(), Some("[M+H]+"));
    let items = set.get("items").unwrap().arr();
    assert!(!items.is_empty());
    assert!(items.iter().any(|i| i.get("via").is_some()));
    for i in items {
        let r = i.get("report").unwrap();
        assert_eq!(r.get("schema").unwrap().str(), Some("gas-loss/1"));
        assert!(r.get("caveats").unwrap().arr().len() >= 3);
    }
    assert_eq!(t, run("C14H14N3O5+H", &["--loss-groups"]));
}

#[test]
fn an_ion_with_no_named_adduct_gets_a_reason_and_no_report() {
    let t = run("C14H15N3O5+", &["--loss-groups"]);
    let v = mzlab_core::json::parse(t.as_bytes()).unwrap();
    let set = v.get("loss_groups").unwrap();
    assert_eq!(set.get("skipped").unwrap().str(), Some("no_adduct"));
    assert!(set.get("items").unwrap().arr().is_empty());
}

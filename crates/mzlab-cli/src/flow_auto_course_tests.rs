//! The switches of the result table (`trd`, `pls`) in a run on a molecule: they read the rows `tp.link` adds too.

use super::{compile, ethanol, hr_series, Options, TpRequest};

/// The trend and the check of the values read the table the page shows, with the rows `tp.link` adds.
#[test]
fn the_switches_of_the_table_read_the_products_too() {
    let opts = |tp: Option<TpRequest>| Options {
        preset: "auto".into(),
        sets: vec!["trd.min_fold=2".into(), "pls.width_max=30".into()],
        tp,
        ..Options::default()
    };
    let table = |tp: Option<TpRequest>| {
        let a = compile(&hr_series(), &opts(tp), &crate::flow::steps()).unwrap();
        assert!(a.groups[0].problems.is_empty());
        ["trd", "pls"].map(|id| {
            let s = a.groups[0].plan.steps.iter().find(|s| s.id == id);
            let ins = &s.unwrap().ins;
            format!("{:?}", ins.iter().find(|(p, _)| p == "table").unwrap().1)
        })
    };
    assert!(table(None).iter().all(|t| t.contains("gap")));
    assert!(table(Some(ethanol())).iter().all(|t| t.contains("tpl")));
}

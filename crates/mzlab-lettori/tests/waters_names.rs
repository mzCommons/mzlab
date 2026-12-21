#![cfg(feature = "waters")]
//! The filter of a Waters scan carries the experiment as MassLynx names it (`function 1 MS`, `MSe`, `MS/MS`), read by `mzlab_core::scanname`;
//! a function the labels of `_extern.inf` do not tell keeps the plain `function N`.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;
use mzlab_core::scanname;

fn filters(extern_inf: Option<&str>) -> Vec<String> {
    let mut f = folder_file();
    if let Some(t) = extern_inf {
        f.push(("_extern.inf".into(), t.as_bytes().to_vec()));
    }
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    l.index(0)
        .unwrap()
        .iter()
        .map(|s| s.filtro.clone())
        .collect()
}

#[test]
fn a_labelled_function_puts_its_experiment_in_the_filter() {
    for (label, want) in [
        ("TOF MS", "function 1 MS"),
        ("TOF PARENT", "function 1 MSe"),
        ("DAUGHTER", "function 1 MS/MS"),
    ] {
        let t = format!("Function Parameters - Function 1 - {label}\r\nPolarity\t\t\tES+\r\n");
        let f = filters(Some(&t));
        assert!(f.iter().all(|x| x == want), "{label}: {f:?}");
        assert_eq!(scanname::from_filter(&f[0]).as_deref(), Some(&want[11..]));
    }
}

#[test]
fn a_function_with_no_label_keeps_the_plain_filter_and_no_name() {
    let f = filters(None);
    assert!(f.iter().all(|x| x == "function 1"), "{f:?}");
    assert_eq!(scanname::from_filter(&f[0]), None);
}

#[test]
fn a_tof_ms_function_that_says_msms_is_level_2_with_its_set_mass() {
    let level = |mode: &str| {
        let t = format!(
            "Function Parameters - Function 1 - TOF MS FUNCTION\r\n{mode}Set Mass\t\t\t652.4000\r\n"
        );
        let mut f = folder_file();
        f.push(("_extern.inf".into(), t.into_bytes()));
        let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
            .unwrap_or_else(|e| panic!("{}", e.key));
        let s = l.index(0).unwrap()[0].clone();
        (s.livello, s.filtro, s.precursore)
    };
    let (ms2, filter, precursor) = level("MSMSMode\t\t\tMSMS\r\n");
    assert_eq!((ms2, filter.as_str()), (2, "function 1 MS/MS"));
    assert_eq!(precursor, Some(652.4));
    let (ms1, filter, precursor) = level("");
    assert_eq!((ms1, filter.as_str()), (1, "function 1 MS"));
    assert_eq!(precursor, None);
}

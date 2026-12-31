use super::*;

fn chosen(others: &[f64], given: bool) -> Chosen {
    Chosen {
        rt: 5.0,
        others: others.to_vec(),
        given,
        raw: None,
        mass: None,
    }
}

#[test]
fn a_single_candidate_leaves_the_document_as_it_was() {
    assert!(of(&chosen(&[], false), &[1, 2], |_| unreachable!())
        .unwrap()
        .is_none());
    let doc = "{\"schema\":\"tp-pairing/1\",\"pairing\":[]}".to_string();
    assert_eq!(attach(doc.clone(), None), doc);
}

#[test]
fn a_calibration_uncertainty_adds_the_mass_errors_to_the_record() {
    use super::super::parent_check::Mass;
    let c = Chosen {
        mass: Some(Mass {
            unc: 1.5,
            from: "calibration",
            ppm: -0.0004,
            others: vec![4.0004, -2.5],
        }),
        ..chosen(&[9.2, 11.0], false)
    };
    // a single candidate is said too when a calibration uncertainty decided the window
    let alone = Chosen {
        others: vec![],
        mass: Some(Mass {
            unc: 3.0,
            from: "given",
            ppm: 1.25,
            others: vec![],
        }),
        ..chosen(&[], true)
    };
    assert_eq!(
        of(&alone, &[1], |_| unreachable!()).unwrap().unwrap(),
        "{\"rt\":5,\"by\":\"given\",\"unc_ppm\":3,\"unc_from\":\"given\",\"ppm\":1.25,\"products\":1,\"differs\":false,\"alternatives\":[]}"
    );
    let doc = of(&c, &[1], |_| Ok(vec![1])).unwrap().unwrap();
    assert_eq!(
        doc,
        "{\"rt\":5,\"by\":\"area\",\"unc_ppm\":1.5,\"unc_from\":\"calibration\",\"ppm\":0,\"products\":1,\"differs\":false,\"alternatives\":[{\"rt\":9.2,\"ppm\":4,\"products\":1,\"differs\":false},{\"rt\":11,\"ppm\":-2.5,\"products\":1,\"differs\":false}]}"
    );
}

#[test]
fn the_choice_names_the_times_and_says_if_the_products_change() {
    let same = of(&chosen(&[9.2], false), &[1, 2], |_| Ok(vec![1, 2]))
        .unwrap()
        .unwrap();
    assert_eq!(
        same,
        "{\"rt\":5,\"by\":\"area\",\"products\":2,\"differs\":false,\"alternatives\":[{\"rt\":9.2,\"products\":2,\"differs\":false}]}"
    );
    let other = of(&chosen(&[9.2, 11.0, 12.5], true), &[1, 2], |rt| {
        Ok(if rt < 10.0 { vec![1, 3, 4] } else { vec![1, 2] })
    })
    .unwrap()
    .unwrap();
    assert!(other.starts_with("{\"rt\":5,\"by\":\"given\",\"products\":2,\"differs\":true,"));
    assert!(other.contains("{\"rt\":9.2,\"products\":3,\"differs\":true}"));
    assert!(other.contains("{\"rt\":11,\"products\":2,\"differs\":false}"));
    let raw = Chosen {
        raw: Some(5.6),
        ..chosen(&[], true)
    };
    assert_eq!(
        of(&raw, &[1], |_| unreachable!()).unwrap().unwrap(),
        "{\"rt\":5,\"by\":\"raw\",\"raw_rt\":5.6,\"products\":1,\"differs\":false,\"alternatives\":[]}"
    );
    // only the first two alternatives are worked out
    assert!(other.contains("{\"rt\":12.5,\"products\":null,\"differs\":null}"));
    let doc = attach(
        "{\"schema\":\"tp-pairing/1\",\"pairing\":[]}".into(),
        Some(&same),
    );
    assert!(doc.ends_with(&format!(",\"parent_choice\":{same}}}")));
}

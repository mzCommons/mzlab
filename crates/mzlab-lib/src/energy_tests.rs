use super::*;

#[test]
fn the_texts_of_the_public_sources() {
    for t in [
        "20",
        "40.0 NCE",
        "35  (nominal)",
        "90 % (nominal)",
        "30(NCE)",
        "CE20",
        "-35V",
        "65 eV FT-MS II",
        "40 HCD",
        "30.0, 30.0",
    ] {
        assert_eq!(energies_of(t), Energies::One, "{t}");
    }
    for t in [
        "20.0, 45.0, 60.0",
        "20.0,15.0,60.0",
        "15,30,45 (NCE)",
        "-10, -35, -60V",
        "30-50 eV",
        "20 / 40",
        "NCE_20_30_40",
        "Ramp 5-60 V",
        "Ramped",
        "30 V (ramped)",
        "35% (nominal) with stepped collision energies 20% and 50%",
        "40V ± 15V CES",
    ] {
        assert_eq!(energies_of(t), Energies::Several, "{t}");
    }
    for t in [
        "",
        "  ",
        "SORI CID",
        "scaled by m/z",
        "15, 30, 45 or 60 (nominal)",
    ] {
        assert_eq!(energies_of(t), Energies::Unstated, "{t}");
    }
}

#[test]
fn counts_go_to_the_catalogue_and_back() {
    let mut c = EnergyCounts::default();
    for t in ["10", "20", "10, 20", ""] {
        c.add(t);
    }
    let v = c.to_value();
    assert_eq!(v, json!({"one": 2, "several": 1, "unstated": 1}));
    assert_eq!(EnergyCounts::from_value(Some(&v)), Some(c));
    assert_eq!(EnergyCounts::from_value(Some(&json!({"one": 2}))), None);
    assert_eq!(EnergyCounts::from_value(None), None);
}

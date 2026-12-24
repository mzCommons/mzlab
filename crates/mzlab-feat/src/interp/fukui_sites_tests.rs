//! Tests of `fukui_sites`: the classes of sites of a run (`sites/1`) beside the f(-) of the parent (`reatt/1`). Invented values on a textbook molecule.

use super::{fukui_sites_csv, fukui_sites_json, join, COLUMNS};

/// A `reatt/1` of six heavy atoms: the first class of ring carbons is the most reactive, the ethyl carbons the least.
const REATT: &str = r#"{"format":"reatt","method":"GFN2-xTB","solvent":"water","atoms":[
 {"heavy_index":0,"f_minus":0.0900},{"heavy_index":1,"f_minus":0.0880},
 {"heavy_index":2,"f_minus":0.0400},{"heavy_index":3,"f_minus":0.0380},
 {"heavy_index":4,"f_minus":0.0100},{"heavy_index":5,"f_minus":0.0050}]}"#;

fn sites(rows: &str) -> String {
    format!("{{\"schema\":\"sites/1\",\"parent\":\"CCc1ccc(O)cc1\",\"rows\":[{rows}]}}")
}

fn class(kind: &str, status: &str, atoms: &str) -> String {
    format!("{{\"id\":0,\"kind\":\"{kind}\",\"status\":\"{status}\",\"atoms\":{atoms},\"group\":null,\"n_support\":1,\"n_against\":0,\"support\":0.5}}")
}

fn row(id: u32, transform: &str, confidence: &str, classes: &str) -> String {
    format!(
        "{{\"id\":{id},\"recomputed\":false,\"site\":{{\"transform\":\"{transform}\",\"confidence\":\"{confidence}\",\"classes\":[{classes}]}}}}"
    )
}

#[test]
fn the_classes_of_a_row_are_ranked_by_their_mean_reactivity() {
    let s = sites(&row(
        7,
        "+O",
        "region",
        &format!(
            "{},{}",
            class("aromatic_oh", "supported", "[0,1]"),
            class("aliphatic_oh", "undistinguished", "[4,5]")
        ),
    ));
    let (parent, method, rows) = join(&s, REATT).unwrap();
    assert_eq!(parent, "CCc1ccc(O)cc1");
    assert_eq!(method, "GFN2-xTB, implicit water");
    assert_eq!(rows.len(), 1);
    let c = &rows[0].classes;
    assert_eq!((c[0].mean, c[0].rank), (0.089, 1), "the ring carbons lead");
    assert_eq!(
        (c[1].mean, c[1].rank),
        (0.0075, 2),
        "the ethyl carbons follow"
    );
    assert_eq!(c[0].ranks, 2);
    assert_eq!(c[0].values, vec![0.09, 0.088]);
}

#[test]
fn two_classes_within_the_tie_share_one_rank() {
    let s = sites(&row(
        1,
        "+O",
        "uncertain",
        &format!(
            "{},{}",
            class("aromatic_oh", "supported", "[0]"),
            class("aromatic_oh", "supported", "[1]")
        ),
    ));
    let (_, _, rows) = join(&s, REATT).unwrap();
    let c = &rows[0].classes;
    assert_eq!(
        (c[0].rank, c[1].rank, c[0].ranks),
        (1, 1, 1),
        "0.0020 apart"
    );
}

#[test]
fn a_halogenation_carries_its_caveat_and_another_change_has_no_prediction() {
    let s = sites(&row(
        2,
        "+Cl-H",
        "region",
        &class("aromatic_cl", "supported", "[0,1]"),
    ));
    let (_, _, rows) = join(&s, REATT).unwrap();
    assert!(
        rows[0].classes[0].caveat.is_some(),
        "the halogenation warns"
    );

    let s = sites(&row(
        3,
        "-CH2",
        "region",
        &class("dealkylation", "supported", "[4]"),
    ));
    let (_, _, rows) = join(&s, REATT).unwrap();
    assert!(
        rows.is_empty(),
        "a change that is not an electrophilic attack has no prior"
    );
}

#[test]
fn a_row_without_a_site_and_a_class_without_atoms_are_left_out() {
    let s = sites(&format!(
        "{{\"id\":4,\"recomputed\":false,\"site\":null}},{}",
        row(5, "+O", "region", &class("aromatic_oh", "supported", "[]"))
    ));
    let (_, _, rows) = join(&s, REATT).unwrap();
    assert!(rows.is_empty());
}

#[test]
fn an_atom_outside_the_parent_and_a_wrong_schema_are_refused() {
    let s = sites(&row(
        6,
        "+O",
        "region",
        &class("aromatic_oh", "supported", "[9]"),
    ));
    assert!(fukui_sites_json(&s, REATT).is_err(), "atom 9 has no value");
    let s = s.replace("sites/1", "sites/2");
    assert!(fukui_sites_json(&s, REATT).is_err(), "another schema");
    let s = sites(&row(
        6,
        "+O",
        "region",
        &class("aromatic_oh", "supported", "[0]"),
    ));
    assert!(
        fukui_sites_json(&s, "{}").is_err(),
        "the reactivity is not a reatt/1"
    );
}

#[test]
fn the_table_has_one_line_per_class_and_the_same_numbers_as_the_json() {
    let s = sites(&row(
        7,
        "+O",
        "region",
        &format!(
            "{},{}",
            class("aromatic_oh", "supported", "[0,1]"),
            class("aliphatic_oh", "undistinguished", "[4,5]")
        ),
    ));
    let j = fukui_sites_json(&s, REATT).unwrap();
    assert!(
        j.contains("\"kind\":\"prediction\""),
        "the whole table is a prediction"
    );
    assert!(j.contains("\"f_minus_mean_pred\":0.089"), "{j}");
    let csv = fukui_sites_csv(&s, REATT).unwrap();
    let lines: Vec<&str> = csv.trim_end().split('\n').collect();
    assert_eq!(lines[0], format!("{},method", COLUMNS.join(",")));
    assert_eq!(lines.len(), 3, "a header and the two classes");
    assert!(
        lines[1].starts_with("7,'+O,region,aromatic_oh,supported,0 1,0.089,1,2,,"),
        "the change is guarded against a spreadsheet: {}",
        lines[1]
    );
    assert!(
        lines[1].ends_with("GFN2-xTB, implicit water\"") || lines[1].contains("\"GFN2-xTB"),
        "{}",
        lines[1]
    );
}

//! The result sheets of a workbook on a hand-written `tptab/1`: the codes of the block as words, the areas of every time, and the two sheets
//! that are not written at all when the run found no product.

use super::*;

/// A parent that decays, one product that peaks in the middle and one still rising at the last time.
const PRODUCTS: &str = r#"{"schema":"tptab/1","parent":1,"times":[0,10,30],"controls":{"t0":1,"blank":0},
 "rows":[{"row":0,"id":7,"mz":291.0812,"rt":4.211,"status":0,"kinship":3,"via":9,"notes":0,"n_det":3,
          "max_area":5120.5,"max_height":610.25,"tmax":10,
          "tmax_over_half_life":{"series":[],"n":1,"n_still_rising":0,"median":0.8123,"min":0.8123,"max":0.8123,"at_least":[]},
          "in_t0":false,"in_blank":false,"t0_ratio":0,"blank_ratio":0,
          "change":{"delta":"+O","neutral_formula":"C14H14N2O4","ion_formula":"C14H15N2O4","ppm":-0.41,"source":"rule"},
          "series":[0,5120.5,2010.75],"fit_candidates":[]},
         {"row":1,"id":2,"mz":275.0863,"rt":5.004,"status":4,"kinship":0,"via":2,"notes":0,"n_det":3,
          "max_area":90400,"max_height":11020,"tmax":0,"tmax_over_half_life":null,
          "in_t0":true,"in_blank":false,"t0_ratio":1.21,"blank_ratio":0,
          "series":[90400,41000,9100],"fit_candidates":[]},
         {"row":2,"id":9,"mz":307.0761,"rt":3.110,"status":3,"kinship":2,"via":16,"notes":0,"n_det":2,
          "max_area":880.125,"max_height":140.5,"tmax":30,
          "tmax_over_half_life":{"series":[],"n":1,"n_still_rising":1,"median":2.4,"min":2.4,"max":2.4,"at_least":["median","min","max"]},
          "in_t0":false,"in_blank":true,"t0_ratio":0,"blank_ratio":3.5,
          "change":{"delta":"+2O","neutral_formula":"C14H14N2O5","ion_formula":"C14H15N2O5","ppm":0.22,"source":"rule"},
          "series":[0,120.5,880.125],"fit_candidates":[]}]}"#;

fn sheets() -> Vec<Sheet> {
    result_sheets(Some(PRODUCTS.as_bytes())).unwrap()
}

fn cell(s: &Sheet, row: usize, col: usize) -> String {
    match &s.rows[row][col] {
        Cell::Empty => String::new(),
        Cell::Num(x) => format!("{x}"),
        Cell::Word(t) | Cell::Text(t) => t.clone(),
    }
}

#[test]
fn a_run_with_no_products_has_no_result_sheet() {
    assert!(result_sheets(None).unwrap().is_empty());
    let empty =
        r#"{"schema":"tptab/1","parent":0,"times":[],"controls":{"t0":0,"blank":0},"rows":[]}"#;
    assert!(result_sheets(Some(empty.as_bytes())).unwrap().is_empty());
}

#[test]
fn the_two_sheets_are_the_products_and_their_areas() {
    let s = sheets();
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].name, "Products");
    assert_eq!(s[1].name, "Kinetics (areas)");
    // one header row and one row per feature of the record, in its order
    assert_eq!(s[0].rows.len(), 4);
    assert_eq!(cell(&s[0], 0, 0), "feature");
    assert_eq!(cell(&s[0], 1, 0), "7");
    assert_eq!(cell(&s[0], 2, 0), "2");
    assert_eq!(cell(&s[0], 3, 0), "9");
}

#[test]
fn the_codes_of_the_block_are_written_as_words() {
    let s = sheets();
    let head: Vec<String> = (0..HEAD.len()).map(|c| cell(&s[0], 0, c)).collect();
    let at = |name: &str| head.iter().position(|h| h == name).expect(name);
    let (st, kin, via) = (
        at("status"),
        at("kinship with the parent"),
        at("explained by"),
    );
    assert_eq!(cell(&s[0], 1, st), "product");
    assert_eq!(cell(&s[0], 2, st), "parent");
    assert_eq!(cell(&s[0], 3, st), "formed, not explained");
    assert_eq!(cell(&s[0], 1, kin), "probable");
    assert_eq!(cell(&s[0], 2, kin), "none");
    // via 9 is the rule and the MS2 together, 2 the cleavage, 16 the network of the mass differences
    assert_eq!(cell(&s[0], 1, via), "rule, MS2");
    assert_eq!(cell(&s[0], 2, via), "cleavage");
    assert_eq!(cell(&s[0], 3, via), "network");
}

#[test]
fn a_row_still_rising_says_so_and_the_parent_has_no_time_of_the_maximum() {
    let s = sheets();
    let head: Vec<String> = (0..HEAD.len()).map(|c| cell(&s[0], 0, c)).collect();
    let over = head
        .iter()
        .position(|h| h == "time of the maximum / parent half-life")
        .unwrap();
    assert_eq!(cell(&s[0], 1, over), "0.812");
    assert_eq!(cell(&s[0], 1, over + 1), "no");
    assert_eq!(cell(&s[0], 3, over + 1), "yes");
    // the parent has no half-life of its own: the two cells stay empty, never a 0
    assert_eq!(cell(&s[0], 2, over), "");
    assert_eq!(cell(&s[0], 2, over + 1), "");
}

#[test]
fn the_change_of_a_row_without_one_leaves_its_cells_empty() {
    let s = sheets();
    assert_eq!(cell(&s[0], 1, 3), "+O");
    assert_eq!(cell(&s[0], 1, 4), "C14H14N2O4");
    assert_eq!(cell(&s[0], 1, 6), "-0.41");
    for c in 3..7 {
        assert_eq!(cell(&s[0], 2, c), "", "column {c} of the parent");
    }
}

#[test]
fn the_areas_have_one_column_per_time_of_the_run() {
    let s = sheets();
    let k = &s[1];
    assert_eq!(k.rows.len(), 4);
    assert_eq!(cell(k, 0, 2), "t = 0 min");
    assert_eq!(cell(k, 0, 4), "t = 30 min");
    assert_eq!(cell(k, 1, 1), "+O");
    assert_eq!(cell(k, 1, 3), "5120.5");
    assert_eq!(cell(k, 2, 2), "90400");
    assert_eq!(cell(k, 3, 4), "880.1");
}

#[test]
fn two_series_and_replicates_have_a_title_each_and_small_areas_keep_their_figures() {
    let two = r#"{"schema":"tptab/1","parent":1,"times":[5,5,5,30],"time_series":["TiO2","UV","UV","UV"],"controls":{"t0":1,"blank":0},
      "rows":[{"row":0,"id":7,"mz":291.0812,"rt":4.211,"status":0,"max_area":0.0123456,"max_height":0.004,"series":[0.0123456,0.0021,0,5120.5]}]}"#;
    let s = result_sheets(Some(two.as_bytes())).unwrap();
    let line = |r: usize| -> Vec<String> { (2..6).map(|c| cell(&s[1], r, c)).collect() };
    assert_eq!(
        line(0),
        [
            "t = 5 min, TiO2",
            "t = 5 min, UV, replicate 1",
            "t = 5 min, UV, replicate 2",
            "t = 30 min, UV"
        ]
    );
    assert_eq!(line(1), ["0.0123456", "0.0021", "0", "5120.5"]);
    assert_eq!(cell(&s[0], 1, 11), "0.0123456");
    assert_eq!(cell(&s[0], 1, 12), "0.004");
}

#[test]
fn the_time_0_of_each_series_comes_before_the_treated_times() {
    let doc = r#"{"schema":"tptab/1","parent":2,"times":[5,5],"time_series":["A","B"],"t0_series":["A","B"],"controls":{"t0":2,"blank":0},
      "rows":[{"row":0,"id":2,"mz":275.0863,"rt":5.004,"status":4,"max_area":80000,"max_height":9000,"series":[80000,60000],"t0_areas":[90400,90100]}]}"#;
    let s = result_sheets(Some(doc.as_bytes())).unwrap();
    let line = |r: usize| -> Vec<String> { (2..6).map(|c| cell(&s[1], r, c)).collect() };
    let heads = [
        "t = 0 min, A",
        "t = 0 min, B",
        "t = 5 min, A",
        "t = 5 min, B",
    ];
    assert_eq!(line(0), heads);
    assert_eq!(line(1), ["90400", "90100", "80000", "60000"]);
    assert_eq!(s[1].rows[0].len(), 6);
}

#[test]
fn a_file_that_did_not_measure_the_row_leaves_an_empty_cell() {
    let doc = r#"{"schema":"tptab/1","parent":2,"times":[5,10],"controls":{"t0":1,"blank":1},
      "rows":[{"row":0,"id":4,"mz":301.1234,"rt":9.5,"status":0,"max_area":700,"max_height":90,"in_t0":null,"in_blank":false,"series":[700,null],"t0_areas":[null]}]}"#;
    let s = result_sheets(Some(doc.as_bytes())).unwrap();
    let line: Vec<String> = (2..5).map(|c| cell(&s[1], 1, c)).collect();
    assert_eq!(line, ["", "700", ""]);
    assert_eq!(
        [cell(&s[0], 1, 16), cell(&s[0], 1, 17)],
        ["not measured", "no"]
    );
}

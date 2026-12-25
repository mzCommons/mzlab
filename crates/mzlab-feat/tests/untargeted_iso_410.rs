//! Isotope grouping after the grouper of mzmine 4.10 (`untargeted::isotopes`). Parity with `isotopes.csv` of the synthetic data (the grouper run on the
//! resolved features of each file): the same groups with the same charge; the same groups again when the rows are the ions of `aligned.csv`. Then the cases
//! made by hand: z = 2 recognised, z = 1 wins on equal rows, `monotonic` stops the search below the start row, tolerances, the representative.

#[path = "untargeted_common/mzmine.rs"]
mod mzmine;

use mzmine::{aligned, csv, expected, need_gold, num, Record};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::untargeted::isotopes::{group, group_items, IsoParams, Item};

#[test]
fn the_groups_of_each_file_are_those_of_mzmine() {
    let Some(()) = need_gold("the_groups_of_each_file_are_those_of_mzmine") else {
        return;
    };
    let rows = csv("mzmine410", "isotopes.csv");
    let want = expected("mzmine410");
    let (mut total, mut same, mut extra) = (0, 0, 0);
    for (file, groups) in &want {
        let mine: Vec<&Record> = rows.iter().filter(|r| &r["file"] == file).collect();
        let items: Vec<Item> = mine
            .iter()
            .map(|r| Item {
                mz: num(r, "mz"),
                rt: num(r, "rt"),
                height: num(r, "height"),
            })
            .collect();
        let got = group_items(&items, &IsoParams::default());
        let got: Vec<(BTreeSet<String>, i64)> = got
            .groups
            .iter()
            .map(|g| {
                (
                    g.members.iter().map(|&i| mine[i]["id"].clone()).collect(),
                    i64::from(g.charge),
                )
            })
            .collect();
        total += groups.len();
        same += groups.iter().filter(|g| got.contains(g)).count();
        extra += got.iter().filter(|g| !groups.contains(g)).count();
    }
    assert_eq!(total, 8, "two groups in each of the four files");
    assert!(
        same as f64 / total as f64 >= 0.99,
        "{same} of {total} groups equal"
    );
    assert_eq!(extra, 0, "no group that mzmine does not have");
}

#[test]
fn the_ions_of_the_aligned_list_group_the_same_way() {
    let Some(()) = need_gold("the_ions_of_the_aligned_list_group_the_same_way") else {
        return;
    };
    let (t, rows) = aligned("mzmine410");
    let got = group(&t, &IsoParams::default());
    // the row of a feature of a file: found by the m/z and RT of the file as aligned.csv prints them
    let row_of = |file: &str, mz: f64, rt: f64| {
        rows.iter()
            .find(|r| {
                r["file"] == file
                    && (num(r, "mz_file") - mz).abs() < 2e-5
                    && (num(r, "rt_file") - rt).abs() < 1e-3
            })
            .map(|r| num(r, "row") as usize - 1)
    };
    let iso = csv("mzmine410", "isotopes.csv");
    // the group of a principal ion is the union over the files of the rows of its isotopologues (an isotopologue missing in one file is there in another)
    let mut by_principal: BTreeMap<usize, (BTreeSet<usize>, i64)> = BTreeMap::new();
    for r in iso.iter().filter(|r| r["role"] == "principal") {
        let main = row_of(&r["file"], num(r, "mz"), num(r, "rt")).expect("row of the principal");
        let e = by_principal
            .entry(main)
            .or_insert_with(|| (BTreeSet::new(), r["charge"].parse().unwrap()));
        for x in iso
            .iter()
            .filter(|x| x["file"] == r["file"] && (x["id"] == r["id"] || x["principal"] == r["id"]))
        {
            e.0.insert(row_of(&x["file"], num(x, "mz"), num(x, "rt")).expect("row of the feature"));
        }
    }
    let want: BTreeSet<(BTreeSet<usize>, i64)> = by_principal.into_values().collect();
    let have: BTreeSet<(BTreeSet<usize>, i64)> = got
        .groups
        .iter()
        .map(|g| (g.members.iter().copied().collect(), i64::from(g.charge)))
        .collect();
    assert_eq!(want.len(), 2, "z = 1 and z = 2");
    assert_eq!(have, want);
}

//! Gap filler of mzmine 4.10 rewritten in Rust (`untargeted::gapfill`): the cells that `gapfilled.csv` fills and `aligned.csv` leaves empty are the
//! cells that the Rust filler fills from the `.mzidx` of the four synthetic files, with the same m/z, RT, height and area. The mzML files are not in
//! the repository: `tools/bench/oro_mzmine.py --generate` writes them (python3 with numpy; the test is skipped without). The gold CSV keeps four significant
//! digits, so the areas agree within 6e-4 relative (half of the last digit), not within 1e-6.

#[path = "untargeted_common/mzmine.rs"]
mod mzmine;

use mzmine::{check_cells, csv, index_of, need_gold, num, rows_of, Record};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::untargeted::gapfill::{fill, GapParams};
use mzlab_feat::untargeted::join::{Row, Rows};
use mzlab_feat::untargeted::table::to_aligned;
use mzlab_feat::untargeted::Feature;

#[test]
fn fills_the_cells_like_mzmine() {
    let Some(()) = need_gold("fills_the_cells_like_mzmine") else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("mzlab_untargeted_gap_{}", std::process::id()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/bench/oro_mzmine.py"))
        .arg("--generate")
        .arg(&dir)
        .current_dir(&root)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 or numpy missing"
        );
        eprintln!("SKIP untargeted_gapfill: python3/numpy not available");
        return;
    }
    let files: Vec<String> = (1..=4).map(|i| format!("oro_{i}")).collect();
    let (ids, mut rows) = rows_of(&csv("mzmine410", "aligned.csv"), &files);
    let before: Vec<Vec<bool>> = rows
        .rows
        .iter()
        .map(|r| r.cells.iter().map(Option::is_some).collect())
        .collect();
    let mut ixs: Vec<_> = files
        .iter()
        .map(|f| index_of(&dir.join(format!("{f}.mzML"))))
        .collect();
    // The mass detector of the batch keeps the peaks from 1e4 up; the scans are the positive MS1 ones.
    let p = GapParams {
        noise: 1e4,
        polarity: Some(1),
        ..GapParams::default()
    };
    let n = fill(&mut rows, &mut ixs, &p).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let gold: Vec<Record> = csv("mzmine410", "gapfilled.csv");
    check_cells(&rows, &ids, &files, &before, &gold, n);
    // the row RT is the mean again after the filling (row 2: 1.4975 in the gold file)
    for g in gold.iter().filter(|r| r["row"] == "2") {
        let at = ids.iter().position(|i| *i == g["row"]).unwrap();
        assert!((rows.rows[at].rt - num(g, "rt")).abs() <= 1e-4);
    }
    // the table: filled cells are `CELL_FILLED`, areas are in counts x seconds
    let t = to_aligned(&rows, &files);
    let filled = t
        .state
        .iter()
        .filter(|&&s| s == mzlab_feat::table::CELL_FILLED)
        .count();
    assert_eq!(filled, n);
    assert_eq!(t.len(), rows.rows.len());
}

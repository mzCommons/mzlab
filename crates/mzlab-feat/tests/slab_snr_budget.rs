//! The memory estimate of an alignment counts the S/N of the cells when `cell_snr` is on (4 bytes a cell, on top of the 21 of the others).

use mzlab_feat::recipe::Recipe;
use mzlab_feat::slabs::stima;

#[test]
fn the_estimate_counts_the_snr_vector_of_the_table() {
    // 100 000 rows in each of 200 files: the table of the cells alone grows by 4 bytes a cell
    let rows = vec![100_000usize; 200];
    let plain = Recipe::default();
    let mut snr = Recipe::default();
    snr.align.ion.cell_snr = true;
    let big = 64usize << 30;
    let (a, b) = (stima(&rows, &plain, big), stima(&rows, &snr, big));
    assert_eq!(a.via, b.via);
    // the guess of the table: 1.5 x the widest file x (files x bytes a cell + the row)
    let extra = 100_000 * 3 / 2 * 200 * 4;
    assert_eq!(b.bytes - a.bytes, extra);
    assert!(extra >= 120_000_000);
}

//! Rows of a real ion-counting full scan (`mzlab/web/esempi/FullScan-5min.mzML`, flufenacet on TiO2) with the measured levels: the documented products are rows,
//! and the same spectra in random order, where no chromatographic peak can exist, give next to none.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series::analyse_file;
use mzlab_feat::table::FileFeatures;

fn demo() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mzlab/web/esempi/FullScan-5min.mzML"
    ))
    .unwrap()
}

fn rows(mzml: Vec<u8>) -> FileFeatures {
    let size = mzml.len() as u64;
    let p = prepare(&mut mzml.clone(), size, "demo.mzML").unwrap();
    let idx = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let open = || Index::open(idx.clone(), idx.len() as u64).unwrap();
    let r = Recipe::for_index_measured_in(&mut open(), Some(1)).unwrap();
    analyse_file(&mut open(), &r).unwrap()
}

const TIME: &str = "name=\"scan start time\" value=\"";

/// The value of the scan start time in a spectrum, as written.
fn time(s: &str) -> &str {
    let a = s.find(TIME).unwrap() + TIME.len();
    &s[a..a + s[a..].find('"').unwrap()]
}

/// The file with the peaks of its scans in random order: each place keeps its time.
fn shuffled(text: &str) -> String {
    let a = text.find("<spectrum ").unwrap();
    let b = text.find("</spectrumList>").unwrap();
    let blocks: Vec<&str> = text[a..b]
        .split_inclusive("</spectrum>")
        .filter(|s| s.contains("<spectrum "))
        .collect();
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    let mut seed = 7u64;
    for i in (1..order.len()).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        order.swap(i, (seed >> 33) as usize % (i + 1));
    }
    let start = text.find("<mzML").unwrap();
    let mut out = text[start..a].to_string();
    for (place, from) in blocks.iter().zip(order) {
        let old = format!("{TIME}{}\"", time(blocks[from]));
        let new = format!("{TIME}{}\"", time(place));
        out.push_str(&blocks[from].replacen(&old, &new, 1));
    }
    out + "</spectrumList></run></mzML>"
}

#[test]
fn the_documented_products_are_rows_and_shuffled_spectra_give_almost_none() {
    let text = demo();
    let real = rows(text.clone().into_bytes());
    for (mz, rt) in [(362.3, 13.02), (378.3, 13.57), (396.3, 13.41)] {
        assert!(
            (0..real.len())
                .any(|i| (real.mz[i] - mz).abs() < 0.3 && (f64::from(real.rt[i]) - rt).abs() < 0.1),
            "no row at {mz}, {rt} min"
        );
    }
    let noise = rows(shuffled(&text).into_bytes());
    println!("rows {}, shuffled {}", real.len(), noise.len());
    assert!((60..=320).contains(&real.len()), "{} rows", real.len());
    assert!(noise.len() <= 20, "{} rows without a peak", noise.len());
}

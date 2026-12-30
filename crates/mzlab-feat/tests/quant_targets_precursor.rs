//! `quant.targets` with a `precursor` column: a product ion is read only in the MS2 scans that selected that precursor (PRM), so two
//! precursors that give the same product stay apart.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{run, Outcome};

/// One MS2 scan of the product 85.0 per precursor in turn, every 0.01 min: 300 peaks at 2 min, 310 at 3 min, ten times lower.
fn file() -> Vec<u8> {
    let b64 = |v: f64| {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut n = 0u128;
        for b in v.to_le_bytes() {
            n = n << 8 | u128::from(b);
        }
        // 8 bytes = 64 bits, padded to 66: eleven characters and one `=`.
        let n = n << 2;
        let s: String = (0..11)
            .rev()
            .map(|i| T[(n >> (6 * i) & 63) as usize] as char)
            .collect();
        s + "="
    };
    let array = |acc: &str, v: f64| {
        format!(
            r#"<binaryDataArray encodedLength="12"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{acc}" name=""/><binary>{}</binary></binaryDataArray>"#,
            b64(v)
        )
    };
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.ms.info/ms/mzml"><run id="r"><spectrumList count="1000">"#,
    );
    for i in 0..1000 {
        let rt = i as f64 * 0.005;
        let (precursor, apex, height) = if i % 2 == 0 {
            (300.0, 2.0, 10000.0)
        } else {
            (310.0, 3.0, 1000.0)
        };
        let y = 5.0 + (i * 7 % 5) as f64 + height * (-(rt - apex) * (rt - apex) / 0.02_f64).exp();
        x += &format!(
            r#"<spectrum index="{i}" id="scan={}" defaultArrayLength="1"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="2"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/><scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><precursorList count="1"><precursor><selectedIonList count="1"><selectedIon><cvParam cvRef="MS" accession="MS:1000744" name="selected ion m/z" value="{precursor}"/></selectedIon></selectedIonList><activation><cvParam cvRef="MS" accession="MS:1000422" name="HCD"/></activation></precursor></precursorList><binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum>"#,
            i + 1,
            array("MS:1000514", 85.0),
            array("MS:1000515", y)
        );
    }
    x += "</spectrumList></run></mzML>";
    x.into_bytes()
}

fn go(targets: &str) -> Outcome {
    let mzml = file();
    let mut open = |_| {
        let mut src = mzml.clone();
        let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
        let bytes = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
        let n = bytes.len() as u64;
        Ok(Index::open(bytes, n).unwrap())
    };
    run(&mut open, &["x.mzML".to_string()], targets.as_bytes(), &[]).unwrap()
}

/// `column` of the row of target `id`.
fn cell(o: &Outcome, id: &str, column: &str) -> String {
    let mut lines = o.csv.lines();
    let k = lines
        .next()
        .unwrap()
        .split(',')
        .position(|c| c == column)
        .unwrap();
    let row = lines.find(|l| l.split(',').nth(1) == Some(id)).unwrap();
    row.split(',').nth(k).unwrap().to_string()
}

#[test]
fn each_product_ion_is_read_in_the_scans_of_its_precursor() {
    let o = go("id,mz,rt_min,rt_max,precursor\na,85.0,1,4,300\nb,85.0,1,4,310\nc,85.0,1,4,400\n");
    let num = |id: &str, c: &str| cell(&o, id, c).parse::<f64>().unwrap();
    assert!((num("a", "rt") - 2.0).abs() < 0.02, "{}", o.csv);
    assert!((num("b", "rt") - 3.0).abs() < 0.02, "{}", o.csv);
    assert_eq!(cell(&o, "a", "peaks_in_window"), "1");
    assert_eq!(cell(&o, "b", "peaks_in_window"), "1");
    let ratio = num("a", "area") / num("b", "area");
    assert!((ratio - 10.0).abs() < 0.3, "{ratio}");
    // Nothing selected 400: not measured, never the scans of another precursor.
    assert_eq!(cell(&o, "c", "area"), "", "{}", o.csv);
    assert_eq!(cell(&o, "c", "state"), "na", "{}", o.csv);
}

#[test]
fn a_precursor_that_is_no_positive_number_is_refused() {
    let names = ["x.mzML".to_string()];
    for bad in ["0", "-5", "abc"] {
        let list = format!("id,mz,rt_min,rt_max,precursor\na,85.0,1,4,{bad}\n");
        let mut open = |_| -> mzlab_core::error::Result<Index<Vec<u8>>> { unreachable!() };
        let e = run(&mut open, &names, list.as_bytes(), &[]).err().unwrap();
        assert!(format!("{e:?}").contains("bad_precursor"), "{e:?}");
    }
}

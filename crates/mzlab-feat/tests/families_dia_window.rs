//! An invented run where an unrelated ion elutes exactly with a larger one and shows up in its MS2 (#9603): in a wide (DIA) window it keeps its own
//! family, in a narrow one the MS2 proves an in-source fragment. The water loss and the sodium adduct of the larger ion stay with it in both.

#[path = "untargeted_common/synth.rs"]
mod synth;

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::family::{analyse_families, FamParams};
use mzlab_feat::pipeline::{analyse, Steps};
use mzlab_feat::table::*;
use mzlab_feat::trace::Params;

/// Unrelated ion, water loss, [M+H]+ and [M+Na]+ (ascending m/z) with their heights.
const IONS: [(f64, f64); 4] = [
    (217.1100, 5e6),
    (413.2394, 8e6),
    (431.2500, 3e7),
    (453.2319, 5e6),
];

fn spectrum(i: usize, level: u8, rt: f64, window: f64, mz: &[f64], y: &[f64]) -> String {
    let precursor = if level == 2 {
        let half = window / 2.0;
        format!(
            r#"<precursorList count="1"><precursor><isolationWindow><cvParam cvRef="MS" accession="MS:1000827" name="isolation window target m/z" value="431.25"/><cvParam cvRef="MS" accession="MS:1000828" name="isolation window lower offset" value="{half}"/><cvParam cvRef="MS" accession="MS:1000829" name="isolation window upper offset" value="{half}"/></isolationWindow><selectedIonList count="1"><selectedIon><cvParam cvRef="MS" accession="MS:1000744" name="selected ion m/z" value="431.25"/></selectedIon></selectedIonList><activation><cvParam cvRef="MS" accession="MS:1000422" name="beam-type collision-induced dissociation"/></activation></precursor></precursorList>"#
        )
    } else {
        String::new()
    };
    format!(
        r#"<spectrum index="{i}" id="scan={}" defaultArrayLength="{}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="{level}"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/><scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>{precursor}<binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum>"#,
        i + 1,
        mz.len(),
        synth::array("MS:1000514", mz),
        synth::array("MS:1000515", y)
    )
}

/// 200 cycles of one MS1 and one MS2 of `window` m/z around the [M+H]+, all ions with the same peak shape.
fn run(window: f64) -> mzlab_core::idxread::Index<Vec<u8>> {
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.ms.info/ms/mzml"><run id="r"><spectrumList count="400">"#,
    );
    for k in 0..200 {
        let shape = libm::exp(-0.5 * ((k as f64 - 100.0) / 4.0).powi(2));
        let rt = k as f64 * synth::DT_S / 60.0;
        let (mz, y): (Vec<f64>, Vec<f64>) = IONS
            .iter()
            .map(|&(mz, h)| (mz, h * shape))
            .filter(|p| p.1 >= 1e3)
            .unzip();
        x += &spectrum(2 * k, 1, rt, window, &mz, &y);
        x += &spectrum(
            2 * k + 1,
            2,
            rt + synth::DT_S / 120.0,
            window,
            &[IONS[0].0, IONS[1].0],
            &[4e5 * shape + 10.0, 9e5 * shape + 10.0],
        );
    }
    x += "</spectrumList></run></mzML>";
    let text = x.into_bytes();
    let mut src = text.clone();
    let p = prepare(&mut src, text.len() as u64, "x.mzML").unwrap();
    synth::open(build_mzml_to_vec(&p.table, &text, 64 << 20).unwrap().0)
}

/// Family and role of the four ions.
fn families(window: f64) -> ([u32; 4], [u8; 4]) {
    let mut ix = run(window);
    let p = Params::default();
    let (mut f, links) = analyse(&mut ix, &p, &Steps::default()).unwrap();
    analyse_families(&mut ix, &mut f, &links, &p, &FamParams::default()).unwrap();
    let rows = IONS.map(|(mz, _)| {
        (0..f.len())
            .find(|&i| (f.mz[i] - mz).abs() < 0.002)
            .unwrap_or_else(|| panic!("no row at {mz}"))
    });
    (rows.map(|i| f.family_id[i]), rows.map(|i| f.role[i]))
}

#[test]
fn a_wide_window_does_not_fold_an_unrelated_ion() {
    let (family, role) = families(20.0);
    assert_eq!(role, [ROLE_M, ROLE_ISF, ROLE_M, ROLE_ADDUCT]);
    assert_ne!(family[0], family[2]);
    assert_eq!([family[1], family[3]], [family[2], family[2]]);
}

#[test]
fn a_narrow_window_proves_the_fragment() {
    let (family, role) = families(1.0);
    assert_eq!(role, [ROLE_ISF, ROLE_ISF, ROLE_M, ROLE_ADDUCT]);
    assert_eq!(family, [family[2]; 4]);
}

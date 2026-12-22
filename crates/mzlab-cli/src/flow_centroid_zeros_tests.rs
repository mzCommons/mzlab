//! `spectra.centroid@1` on a scan saved without its zeros and converted first: the conversion must not call its points centroids.

use super::*;

/// A full scan every 0.06 Da of whole counts with its zeros left out: single counts over the range, a few of them neighbours, and one ion at 300.
fn without_zeros(n: usize) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let bin = |k: usize| 280.02 + 0.06 * k as f64;
        let count = |k: usize| {
            let ion = 40.0 * (-0.5 * ((bin(k) - 300.0) / 0.3).powi(2)).exp();
            // splitmix64: no pattern between neighbouring bins
            let mut h = (i * 3000 + k + 1) as u64;
            for m in [
                0x9E37_79B9_7F4A_7C15,
                0xBF58_476D_1CE4_E5B9,
                0x94D0_49BB_1331_11EB,
            ] {
                h = (h ^ (h >> 30)).wrapping_mul(m);
            }
            let chance = (h >> 40) % 100;
            ion.round() as usize + usize::from(chance < 12)
        };
        let kept: Vec<usize> = (0..3000).filter(|&k| count(k) > 0).collect();
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.5 + 0.05 * i as f64,
            polarity: 1,
            profile: true,
            filter: "+ p ESI Q3MS [280.000-460.000]".into(),
            mz: kept.iter().map(|&k| bin(k)).collect(),
            intensity: kept.iter().map(|&k| 20.0 * count(k) as f32).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn a_profile_without_its_zeros_is_centroided_after_a_conversion_too() {
    use mzlab_core::mzmlwrite::Options;
    use mzlab_core::readers_mzml::Peaks;
    use mzlab_core::spectrum_type::SpectrumType;
    let text = without_zeros(12);
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut z, &text).unwrap();
    let d = dir(
        "zeros",
        &[("p.mzML", text), ("p.mzML.gz", z.finish().unwrap())],
    );
    // converted as `file convert` does with its defaults: the scans stay profile, so the step finds the same centres as in the first file
    let how = (Peaks::File, Options::default(), SpectrumType::Auto);
    let (from, to) = (d.join("p.mzML.gz"), d.join("z.mzML"));
    crate::flow_base::write_mzml_with(&from, None, &to, how, &mut |_, _| {}, &None).unwrap();
    let of = |name: &str, work: &str| {
        let (_, files) = features_of(&d, name, work);
        let cen = files.iter().find(|f| f.starts_with("cen-")).unwrap();
        centres(&std::fs::read(d.join(work).join(cen)).unwrap())
    };
    assert_eq!(of("p.mzML", "first"), of("z.mzML", "converted"));
    let _ = std::fs::remove_dir_all(&d);
}

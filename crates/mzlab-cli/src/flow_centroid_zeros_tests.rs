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

/// The table of a centroided series keeps the names of the files, the SHA-256 of their centroid copies and, beside it, the one of the files: their samples match
/// by it and no file is said to be taken by name (#7113).
#[test]
fn the_samples_of_a_profile_series_fit_the_table_made_after_the_step() {
    use mzlab_core::budget::sha256_hex;
    use mzlab_core::samples::{to_json, Sample};
    use mzlab_feat::blank_fold::{by_name, roles};
    use mzlab_feat::samples::inputs_in;
    use mzlab_feat::store::{origin_from_meta, read_table, Origin};
    let files = [
        ("a.mzML", profile(14, &PEAKS)),
        ("b.mzML", profile(14, &PEAKS[..2])),
    ];
    let d = dir("roles", &files);
    let text = r#"{"format":"mzflow/2","inputs":[{"name":"a.mzML","type":"raw"},{"name":"b.mzML","type":"raw"}],"steps":[
        {"id":"cen","step":"spectra.centroid@1","in":{"source":["file:a.mzML","file:b.mzML"]}},
        {"id":"idx","step":"index.mzidx@1","in":{"source":["cen.mzml"]}},
        {"id":"det","step":"features.detect@1","in":{"index":["idx.index"]}},
        {"id":"ali","step":"features.align@1","in":{"peaks":["det.peaks"]}}]}"#;
    let origin = || -> Origin {
        run(&d, text, "w");
        let table = std::fs::read(d.join("w/ali.mzfeat")).unwrap();
        origin_from_meta(&read_table(&table).unwrap().1)
    };
    let made = origin();
    let samples = |shas: [String; 2]| {
        let mut all: Vec<Sample> = (0..2)
            .map(|i| Sample::new(files[i].0, &shas[i], i as u32 + 1))
            .collect();
        all[0].kind = "blank".into();
        all[1].kind = "sample".into();
        to_json(&all)
    };
    let shas = [sha256_hex(&files[0].1), sha256_hex(&files[1].1)];
    for (i, sha) in shas.iter().enumerate() {
        assert_eq!(made.inputs[i].0, files[i].0);
        assert_ne!(&made.inputs[i].1, sha, "the hash of the copy");
        assert_eq!(made.original(i), Some(sha.as_str()));
    }
    let doc = samples(shas.clone());
    let inputs = inputs_in(made.clone(), doc.as_bytes());
    let (blank, sample, unknown) = roles(doc.as_bytes(), &inputs).unwrap();
    assert_eq!((blank, sample, unknown), (vec![0], vec![1], 0));
    assert_eq!(by_name(doc.as_bytes(), &inputs).unwrap(), 0);

    // the first file is replaced by one that gives the same centroids: the run in the same folder takes nothing of the old original from its cache
    let mut other = files[0].1.clone();
    other.push(b'\n');
    std::fs::write(d.join("a.mzML"), &other).unwrap();
    let again = origin();
    assert_eq!(again.inputs, made.inputs, "the same copies");
    assert_eq!(again.original(0), Some(sha256_hex(&other).as_str()));
    assert_eq!(again.original(1), made.original(1));
    // the samples written before still hold the old file: it is named
    let inputs = inputs_in(again, doc.as_bytes());
    assert_eq!(by_name(doc.as_bytes(), &inputs).unwrap(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

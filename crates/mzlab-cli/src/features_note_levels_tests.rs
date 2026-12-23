//! The hint of `features` for a file whose noise is far under the constant levels (`level_hint`), on both sides of the limit.

use super::*;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};

/// A high-resolution mzML of 40 centroid MS1 scans: 60 noise points around `noise` counts, spread over the mass range, and one ion that elutes.
fn mzml_high(noise: f64) -> Vec<u8> {
    let mut w =
        MzmlWriter::with_options(Vec::new(), &Header::default(), Options::default()).unwrap();
    w.open_spectra(40).unwrap();
    for i in 0..40usize {
        let h = 900.0 * noise * (-0.5 * ((i as f64 - 20.0) / 4.0).powi(2)).exp();
        let mut points: Vec<(f64, f32)> = (0..60)
            .map(|k| {
                let r = ((i * 60 + k) * 7919 % 1000) as f64 / 1000.0;
                let y = noise * 10f64.powf(0.2 * (r - 0.5));
                (110.0137 + 13.1 * k as f64 + r, y as f32)
            })
            .collect();
        points.push((321.1234, (h + noise) as f32));
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.5 + 0.02 * i as f64,
            polarity: 1,
            filter: "FTMS + p ESI Full ms [100.0000-1000.0000]".into(),
            mz: points.iter().map(|p| p.0).collect(),
            intensity: points.iter().map(|p| p.1).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn a_file_far_under_the_constant_levels_gets_the_levels_of_its_noise() {
    let dir = tempfile::tempdir().unwrap();
    // the hint for the recipe `params`, and the rows of the table made with it
    let of = |noise: f64, params: &str| {
        let (f, idx) = (dir.path().join("a.mzML"), dir.path().join("a.mzidx"));
        std::fs::write(&f, mzml_high(noise)).unwrap();
        crate::build_index_of(&f, "", &idx, mzlab_core::budget_auto::native_index_budget())
            .unwrap();
        let mut index = crate::open(&idx).unwrap();
        let mut recipe = Recipe::for_index(&mut index).unwrap();
        let mut args = vec!["features".to_string(), f.display().to_string()];
        if !params.is_empty() {
            let v = mzlab_core::json::parse(params.as_bytes()).unwrap();
            let n = |k: &str| v.get(k).and_then(Value::f64).unwrap();
            (recipe.detect.floor, recipe.detect.min_height) = (n("floor"), n("min_height"));
            let p = dir.path().join("p.json");
            std::fs::write(&p, params).unwrap();
            args.extend(["--params".to_string(), p.display().to_string()]);
        }
        let note = note_of(&recipe, &mut index);
        let o = crate::execute(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let rows = String::from_utf8(o.stdout).unwrap().lines().count() - 1;
        (level_hint(&recipe, "a.mzML", &note, &mut index), rows)
    };
    let (hint, rows) = of(20.0, "");
    let hint = hint.expect("hint");
    assert_eq!(rows, 0, "{hint}");
    // the levels it gives are the ones that find the ion, and with them it is silent
    let given = &hint[hint.find('{').unwrap()..=hint.find('}').unwrap()];
    assert_eq!(of(20.0, given), (None, 1), "{given}");
    assert_eq!(of(5000.0, ""), (None, 1));
}

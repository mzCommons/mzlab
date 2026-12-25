//! Shared: the index of a unit-resolution full scan with Gaussian peaks at invented masses.

#[path = "lcg.rs"]
mod lcg;

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;

use lcg::Lcg;

/// `file` with `noise` random peaks per scan (the signature tests count rows, so they take none).
pub fn file_with(
    comps: &[(f64, f64, f64, f64)],
    seed: u64,
    jit: f64,
    inoise: f64,
    noise: usize,
) -> Vec<u8> {
    let mut rng = Lcg(seed);
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "n".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 270;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let mut peaks: Vec<(f64, f32)> = (0..noise)
            .map(|_| {
                (
                    60.0 + 340.0 * rng.next(),
                    (1.5e3 * (0.8 * rng.normal()).exp()) as f32,
                )
            })
            .collect();
        for &(m, c, s, a) in comps {
            let v = a * (-0.5 * ((rt - c) / s).powi(2)).exp() * (1.0 + inoise * rng.normal());
            if v > 50.0 {
                peaks.push((m + 0.3 + jit * rng.normal(), v as f32));
            }
        }
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "+ p ESI Q1MS [50.000-400.000]".into(),
            precursor: None,
            mz: peaks.iter().map(|p| p.0).collect(),
            intensity: peaks.iter().map(|p| p.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let size = mzml.len() as u64;
    let mut src = mzml.clone();
    let p = prepare(&mut src, size, "n.mzML").unwrap();
    build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0
}

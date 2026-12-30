//! Shared: library spectra with invented peaks.
#![allow(dead_code)]

use mzlab_lib::spec::{Meta, Spectrum};

pub fn spec(name: &str, mz: Vec<f64>) -> Spectrum {
    let it = (0..mz.len()).map(|i| 100.0 + 50.0 * i as f64).collect();
    Spectrum {
        prec: 300.2,
        pol: 1,
        mz,
        it,
        meta: Meta {
            name: name.into(),
            inchikey: format!("{name:A<14}-BBBBBBBBBB-N"),
            accession: format!("ACC-{name}"),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
        isolation: None,
    }
}

pub fn sp(name: &str, key: &str, mz: &[f64]) -> Spectrum {
    Spectrum {
        prec: 200.1,
        pol: 1,
        mz: mz.to_vec(),
        it: vec![100.0; mz.len()],
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            accession: format!("ACC-{name}"),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
        isolation: None,
    }
}

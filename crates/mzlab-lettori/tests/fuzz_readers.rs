//! The entry points of the fuzz targets of the readers modules (`tests/fuzz/ingressi_lettori.rs`) in the ordinary tests: every family's entry returns on empty, short, pseudo-random and
//! truncated inputs (the coverage-guided search is `.github/workflows/fuzz.yml`).
#![cfg(feature = "tutte")]

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common;
mod common_axima;
mod common_baf;
mod common_element;
mod common_exchange;
mod common_fastflight;
mod common_flex;
mod common_ftms;
mod common_iarc;
mod common_ims;
mod common_imzml;
mod common_iontof;
mod common_isodat;
mod common_jcamp;
mod common_leco;
mod common_peak_text;
mod common_rare;
mod common_seeds;
mod common_sqlite;
mod common_t2d;
mod common_thermo_multi_uv;
mod common_traces;
mod common_uep;
mod common_uimf;
mod common_waters;
mod common_xms;
mod common_yep;
#[path = "../../../tests/fuzz/ingressi_lettori.rs"]
#[allow(dead_code)]
mod ingressi_lettori;

use common::*;
use mzlab_core::numpress::Np;

fn random(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// A fuzz entry: its name and the function it runs on the bytes.
type Entry = (&'static str, fn(&[u8]) -> Option<usize>);

fn entries() -> Vec<Entry> {
    vec![
        ("aperti", ingressi_lettori::lettori_aperti),
        ("andi", ingressi_lettori::lettori_andi),
        ("thermo", ingressi_lettori::lettori_thermo),
        ("agilent", ingressi_lettori::lettori_agilent),
        ("sciex", ingressi_lettori::lettori_sciex),
        ("waters", ingressi_lettori::lettori_waters),
        ("shimadzu", ingressi_lettori::lettori_shimadzu),
        ("bruker", ingressi_lettori::lettori_bruker),
        ("brukerbaf", ingressi_lettori::lettori_brukerbaf),
        ("brukerflex", ingressi_lettori::lettori_brukerflex),
        ("brukeryep", ingressi_lettori::lettori_brukeryep),
        ("uimf", ingressi_lettori::lettori_uimf),
        ("imzml", ingressi_lettori::lettori_imzml),
        ("t2d", ingressi_lettori::lettori_t2d),
        ("isodat", ingressi_lettori::lettori_isodat),
        ("element", ingressi_lettori::lettori_element),
        ("xms", ingressi_lettori::lettori_xms),
        ("leco", ingressi_lettori::lettori_leco),
        ("uep", ingressi_lettori::lettori_uep),
        ("iontof", ingressi_lettori::lettori_iontof),
        ("rare", ingressi_lettori::lettori_rare),
        ("traces", ingressi_lettori::lettori_traces),
        ("jcamp", ingressi_lettori::lettori_jcamp),
        ("fastflight", ingressi_lettori::lettori_fastflight),
        ("axima", ingressi_lettori::lettori_axima),
        ("brukerftms", ingressi_lettori::lettori_brukerftms),
        ("exchange", ingressi_lettori::lettori_exchange),
        ("hdf5", ingressi_lettori::lettori_hdf5),
        ("mzpeak", ingressi_lettori::lettori_mzpeak),
    ]
}

#[test]
fn every_target_returns_on_arbitrary_bytes() {
    for (name, f) in entries() {
        f(&[]);
        f(&[0]);
        for seed in 1..6 {
            for n in [3, 17, 4096] {
                f(&random(n, seed * 7919 + n as u64));
            }
        }
        // a header-like start: the readers get past `riconosci` and into their own parsing
        let mut head = b"<mzML><spectrum>".to_vec();
        head.extend(random(512, 99));
        f(&head);
        eprintln!("fuzz entry {name}: ok");
    }
}

#[test]
fn a_real_numpress_mzml_and_its_truncations_return() {
    let scan = scans();
    let file = mzml_di(
        &scan,
        Cod::Np {
            intensities: Np::Slof,
            zlib: false,
        },
        None,
    );
    for quarters in 1..4 {
        ingressi_lettori::lettori_aperti(&file[..file.len() * quarters / 4]);
    }
    ingressi_lettori::lettori_aperti(&file);
}

/// A seed that no reader opens would leave its target at the door of the parser.
#[test]
fn every_seed_opens_with_its_data() {
    let entries = entries();
    let mut closed = Vec::new();
    for (family, name, b) in common_seeds::all() {
        let f = entries.iter().find(|e| e.0 == family).unwrap().1;
        let read = f(&b);
        eprintln!("{family} {name}: {} bytes, read {read:?}", b.len());
        // an instrument method opens without data
        let least = usize::from(!name.ends_with(".meth"));
        if read.is_none_or(|n| n < least) {
            closed.push(format!("{family} {name}: {read:?}"));
        }
    }
    assert!(closed.is_empty(), "{closed:#?}");
}

// the stored crashes of the coverage-guided runs (`tests/fuzz/regressioni/lettori_<family>/*`) return too
#[test]
fn saved_crashes_no_longer_crash() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fuzz/regressioni");
    for (name, f) in entries() {
        let Ok(dir) = std::fs::read_dir(root.join(format!("lettori_{name}"))) else {
            continue;
        };
        for e in dir.flatten() {
            if let Ok(b) = std::fs::read(e.path()) {
                f(&b);
            }
        }
    }
}

#![cfg(feature = "shimadzu")]
//! Hostile Shimadzu files: synthetic containers (and, when the data repository is there, one real file per family) cut at many points, with bytes flipped and with 32-bit words set to
//! 0xFFFFFFFF (counts, sizes and offsets) give an error with a key or a reading, never a panic, and what is read never panics either. No data of the laboratory is copied: the mutations are
//! made in memory.
mod common;

use common::shimadzu::*;
use common::shimadzu_ittof::lcd_ittof;
use common::shimadzu_pda::pda;
use common::shimadzu_profile::lcd2020_profiles;
use common::shimadzu_qtof::*;
use mzlab_core::readers::{FileSet, Limits, Member};
#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

fn file_set(byte: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "x.lcd".into(),
            dim: byte.len() as u64,
            data: Box::new(byte),
            sha1: None,
        }],
    }
}

fn real() -> Vec<Vec<u8>> {
    let Some(d) = dati_percorsi::path("dati/formati/shimadzu").filter(|p| p.is_dir()) else {
        eprintln!("SKIP robustezza_shimadzu: no data repository, synthetic seeds only");
        return Vec::new();
    };
    let mut v = Vec::new();
    for sub in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let mut fs: Vec<_> = std::fs::read_dir(sub.path())
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        fs.sort_by_key(|f| f.path());
        // the smallest file of each folder keeps the test quick
        if let Some(b) = fs
            .iter()
            .filter(|f| {
                f.metadata()
                    .is_ok_and(|m| m.is_file() && m.len() < 1_000_000)
            })
            .filter_map(|f| std::fs::read(f.path()).ok())
            .next()
        {
            v.push(b);
        }
    }
    v
}

fn seeds() -> Vec<Vec<u8>> {
    let mut v = vec![
        qgd(6),
        qgd_mrm(4),
        lcd2020(3),
        lcd2020_profiles(5, 0.0),
        lcd2020_with(2, pda(4)),
        lcd_tlm(4),
        lcd_qtof_run(Run {
            cycles: 2,
            corrected: true,
            ..RUN
        }),
        lcd_qtof_run(Run {
            cycles: 2,
            profile: false,
            ..RUN
        }),
        lcd_ittof(2),
        lcd_pda_only(),
    ];
    v.extend(real());
    v
}

fn everything(byte: Vec<u8>) {
    let Ok(mut l) = mzlab_lettori::open(file_set(byte), &Limits::sito()) else {
        return;
    };
    let Ok(ix) = l.index(0).map(<[_]>::to_vec) else {
        return;
    };
    for k in [0, ix.len() / 2, ix.len().saturating_sub(1)] {
        if k < ix.len() {
            let _ = l.scan(0, k);
            let _ = l.scan_header(0, k);
        }
    }
    if let Ok(v) = l.chromatograms(0) {
        for c in v.iter().take(4) {
            let _ = l.chromatogram(0, &c.id);
        }
    }
    let _ = l.dad_data(0);
    let _ = l.method(0);
    let _ = l.mzml_header(0);
}

fn next(x: &mut u64) -> usize {
    *x = x
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*x >> 20) as usize
}

#[test]
fn truncated_flipped_and_saturated_files_do_not_panic() {
    for s in seeds() {
        let n = s.len();
        for k in 0..40 {
            everything(s[..n * k / 40].to_vec());
        }
        let mut x: u64 = 0x2545_F491_4F6C_DD1D;
        for r in 0..60 {
            let mut m = s.clone();
            for _ in 0..8 {
                let i = next(&mut x) % m.len();
                if r % 2 == 0 {
                    m[i] ^= 0xFF;
                } else {
                    let i = (i / 4 * 4).min(m.len().saturating_sub(4));
                    m[i..i + 4].copy_from_slice(&[0xFF; 4]);
                }
            }
            everything(m);
        }
    }
}

#[test]
fn every_refusal_has_a_key() {
    for s in seeds() {
        for cut in [0, 7, 511, 512, 1024, s.len() / 3] {
            if let Err(e) =
                mzlab_lettori::open(file_set(s[..cut.min(s.len())].to_vec()), &Limits::sito())
            {
                assert!(e.key.starts_with("err."), "{}", e.key);
            }
        }
    }
}

#[test]
fn a_table_over_the_limit_is_refused_with_a_key() {
    let l = Limits {
        entries: 4,
        ..Limits::sito()
    };
    for b in [qgd(6), lcd2020(3), lcd_tlm(8)] {
        let e = mzlab_lettori::open_bare(file_set(b), &l)
            .err()
            .expect("over the limit");
        assert!(
            e.key.starts_with("err.") || e.key.starts_with("error."),
            "{}",
            e.key
        );
    }
}

#[test]
fn a_cut_empty_or_foreign_container_says_what_it_is() {
    let key = |b: Vec<u8>| {
        mzlab_lettori::open(file_set(b), &Limits::sito())
            .err()
            .map(|e| (e.key, e.params))
    };
    for s in seeds() {
        assert_eq!(key(Vec::new()).unwrap().0, "err.file.empty");
        assert_eq!(key(s[..7].to_vec()).unwrap().0, "err.file.notThisFormat");
        // the OLE2 header is there, the directory is not: the copy is told as cut, never «not accepted»; a header that
        // says how long the file must be gives the cut-short notice with that size, a shorter one the Shimadzu refusal
        for cut in [8, 511, 600] {
            let (k, p) = key(s[..cut].to_vec()).unwrap();
            if mzlab_core::ole::Ole::header_cut(&s[..cut]).is_some() {
                assert_eq!(k, "err.file.cutShort", "cut at {cut}");
                assert!(p.iter().any(|(n, _)| *n == "needed"), "{p:?}");
            } else {
                assert_eq!(k, "err.file.shimadzu", "cut at {cut}");
                assert!(
                    p.iter()
                        .any(|(n, v)| *n == "detail" && v.contains("cut short")),
                    "{p:?}"
                );
            }
        }
    }
    // an OLE2 container of another program's storages, named .lcd
    let (k, p) = key(common::ole::ole(&[("Altro/Flusso", vec![1; 64])])).unwrap();
    assert_eq!(k, "err.file.shimadzu");
    assert!(p.iter().any(|(_, v)| v.contains("Altro")), "{p:?}");
}

//! Ambiguous matrix lengths and CR-LF words in LECO files.
//! Compare the nominal masses in a standalone PEG and the same run inside an SMP.
#![cfg(feature = "leco")]

mod common_leco;
use common_leco::{peg, Peg};
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TEXT_COPY};

fn open(name: &str, bytes: Vec<u8>) -> Box<dyn Reader> {
    let file = Member {
        name: name.to_owned(),
        dim: bytes.len() as u64,
        data: Box::new(bytes),
        sha1: None,
    };
    mzlab_lettori::open(
        FileSet {
            members: vec![file],
        },
        &Limits::sito(),
    )
    .unwrap()
}

#[test]
fn the_nearest_scan_count_wins_even_when_four_status_bytes_fit() {
    let run = Peg {
        masses: 5,
        spectra: 7,
        status: 14,
        ..peg()
    };
    for (name, bytes) in [("run.peg", run.bytes()), ("run.smp", run.smp())] {
        let mut reader = open(name, bytes);
        let rows = reader.index(0).unwrap();
        assert_eq!(rows.len(), run.spectra);
        for (k, row) in rows.iter().enumerate() {
            assert_eq!(
                row.tic,
                (0..run.masses).map(|m| run.counts(m, k)).sum::<f64>()
            );
        }
    }
}

#[test]
fn cr_lf_matrix_words_survive_binary_and_text_copies() {
    let run = peg();
    for (name, mut bytes) in [("run.peg", run.bytes()), ("run.smp", run.smp())] {
        let base = bytes.windows(4).position(|w| w == run.magic).unwrap();
        let data =
            base + u32::from_le_bytes(bytes[base + 12..base + 16].try_into().unwrap()) as usize + 4;
        let end =
            base + u32::from_le_bytes(bytes[base + 16..base + 20].try_into().unwrap()) as usize;
        bytes[data..end].fill(0);
        bytes[data..data + 16].copy_from_slice(&b"\r\n".repeat(8));
        assert_eq!(bytes.iter().filter(|&&x| x == b'\n').count(), 8);
        let copy = bytes
            .iter()
            .flat_map(|&x| [b'\r', x].into_iter().skip(usize::from(x != b'\n')))
            .collect();
        for (input, cause) in [(bytes, ""), (copy, TEXT_COPY)] {
            let mut reader = open(name, input);
            assert_eq!(reader.losses(0).unwrap().cause, cause);
            for (k, row) in reader.index(0).unwrap().iter().enumerate() {
                assert_eq!(row.tic, if k < 8 { 2573.0 } else { 0.0 });
            }
        }
    }
}

#[test]
fn text_mode_copy_restores_the_profile_index() {
    let run = common_leco::profiles();
    let mut bytes = run.bytes();
    // Place line feeds in unused header bytes before the table and index.
    bytes[200 + 192..200 + 200].fill(b'\n');
    let copy = bytes
        .iter()
        .flat_map(|&x| [b'\r', x].into_iter().skip(usize::from(x != b'\n')))
        .collect();
    let mut reader = open("run.smp", copy);
    assert_eq!(reader.losses(0).unwrap().cause, TEXT_COPY);
    assert_eq!(reader.index(0).unwrap().len(), run.spectra);
    assert!(reader.scan_profile(0, 0).unwrap().is_some());
}

#[test]
fn peg_checks_the_scan_table_while_the_sums_are_still_live() {
    let run = Peg {
        masses: 1,
        spectra: 8192,
        ..peg()
    };
    let byte = (run.spectra * size_of::<mzlab_core::readers::ScanEntry>()) as u64;
    for (name, bytes) in [("run.peg", run.bytes()), ("run.smp", run.smp())] {
        assert!((bytes.len() as u64) < byte);
        assert_eq!(
            open(name, bytes.clone()).index(0).unwrap().len(),
            run.spectra
        );
        let attempt = |byte| {
            let file = Member {
                name: name.into(),
                dim: bytes.len() as u64,
                data: Box::new(bytes.clone()),
                sha1: None,
            };
            mzlab_lettori::open(
                FileSet {
                    members: vec![file],
                },
                &Limits {
                    byte,
                    ..Limits::sito()
                },
            )
        };
        // One cached word per scan, both strings and the still-live sums.
        let peak = byte + (run.spectra * (2 + 48 + size_of::<(f64, f64)>())) as u64;
        for limit in [byte, peak - 1] {
            assert_eq!(
                attempt(limit).err().expect("reject before indexing").key,
                "error.memoryBudget"
            );
        }
        assert_eq!(attempt(peak).unwrap().index(0).unwrap().len(), run.spectra);
    }
}

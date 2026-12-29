//! `spectra.ms2` with `dia_pseudo` on an MSe run of a Waters instrument with a lock mass, made here with invented values: the reference scans take no part,
//! and the edges of the table say which peak of the RT range is the feature.

use mzlab_feat::flow_ms2::{ms2_text, ms2_text_of, Data, Ms2Params};
use mzlab_feat::store::{write_table_like, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED, ROLE_ISF, ROLE_ISOTOPE, ROLE_M};

const CYCLES: usize = 240;
/// One reference scan every this many cycles.
const EVERY: usize = 20;
const REFERENCE: f64 = 455.1234;
/// `(precursor, apex in seconds, sigma, fragments)`: the first two have the same m/z and elute close to each other.
const PRECS: [(f64, f64, f64, [f64; 2]); 3] = [
    (210.0111, 60.0, 2.0, [91.0222, 120.0333]),
    (210.0111, 70.0, 2.0, [77.0444, 135.0555]),
    (330.0666, 140.0, 12.0, [105.0777, 180.0888]),
];

fn base64(values: &[f64]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        for k in 0..4 {
            let at = (n >> (18 - 6 * k) & 63) as usize;
            out.push(if k > c.len() { '=' } else { A[at] as char });
        }
    }
    out
}

fn cv(accession: &str, value: impl std::fmt::Display) -> String {
    format!("<cvParam cvRef=\"MS\" accession=\"MS:{accession}\" name=\"x\" value=\"{value}\"/>")
}

/// How a function is written: its level, energy and whether it declares the isolation window.
#[derive(Clone, Copy)]
struct As {
    level: u8,
    energy: f64,
    window: bool,
}

const MSE: As = As {
    level: 2,
    energy: 30.0,
    window: true,
};

fn spectrum(index: usize, (f, scan): (u8, usize), sec: f64, w: As, peaks: &[(f64, f64)]) -> String {
    let array = |acc: &str, v: Vec<f64>| {
        let text = base64(&v);
        format!(
            "<binaryDataArray encodedLength=\"{}\">{}{}{}<binary>{text}</binary></binaryDataArray>",
            text.len(),
            cv("1000523", ""),
            cv("1000576", ""),
            cv(acc, ""),
        )
    };
    let isolation = if w.window {
        let terms = cv("1000827", 400) + &cv("1000828", 350) + &cv("1000829", 350);
        format!("<isolationWindow>{terms}</isolationWindow>")
    } else {
        String::new()
    };
    let precursor = if w.level == 2 {
        let energy = cv("1000045", w.energy);
        format!("<precursorList count=\"1\"><precursor>{isolation}<activation>{energy}</activation></precursor></precursorList>")
    } else {
        String::new()
    };
    let head = cv("1000511", w.level) + &cv("1000130", "") + &cv("1000127", "");
    let limits = cv("1000501", 50) + &cv("1000500", 750);
    let time = format!("<cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/>", sec / 60.0);
    format!(
        "<spectrum index=\"{index}\" id=\"function={f} process=0 scan={scan}\" defaultArrayLength=\"{}\">{head}<scanList count=\"1\"><scan>{time}<scanWindowList count=\"1\"><scanWindow>{limits}</scanWindow></scanWindowList></scan></scanList>{precursor}<binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></spectrum>\n",
        peaks.len(),
        array("1000514", peaks.iter().map(|p| p.0).collect()),
        array("1000515", peaks.iter().map(|p| p.1).collect()),
    )
}

/// The run: function 1 the survey, function 2 the high energy, function 3 the reference written as `lock` says (`None`: the same run without it).
/// `late` moves every peak by that many seconds.
fn mse(lock: Option<As>, window: bool, late: f64) -> Vec<u8> {
    let gauss =
        |t: f64, p: &(f64, f64, f64, [f64; 2])| (-0.5 * ((t - p.1 - late) / p.2).powi(2)).exp();
    let survey = As { level: 1, ..MSE };
    let high = As { window, ..MSE };
    let mut out: Vec<String> = Vec::new();
    for c in 0..CYCLES {
        let t = c as f64;
        let mut ms1: Vec<(f64, f64)> = vec![(60.5, 900.0)];
        ms1.push((210.0111, 1e6 * (gauss(t, &PRECS[0]) + gauss(t, &PRECS[1]))));
        ms1.push((330.0666, 1e6 * gauss(t, &PRECS[2])));
        out.push(spectrum(out.len(), (1, c + 1), t, survey, &ms1));
        let mut ms2: Vec<(f64, f64)> = vec![(60.5, 900.0)];
        for p in &PRECS {
            ms2.extend(p.3.iter().map(|f| (*f, 4e5 * gauss(t + 0.4, p))));
        }
        ms2.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.push(spectrum(out.len(), (2, c + 1), t + 0.4, high, &ms2));
        if let Some(w) = lock.filter(|_| c % EVERY == 0) {
            let peaks = [(60.5, 100.0), (REFERENCE, 5e5)];
            let scan = c / EVERY + 1;
            out.push(spectrum(out.len(), (3, scan), t + 0.7, w, &peaks));
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><run id=\"r\"><spectrumList count=\"{}\">\n{}</spectrumList></run></mzML>",
        out.len(),
        out.concat()
    )
    .into_bytes()
}

fn params() -> Ms2Params {
    Ms2Params {
        dia_pseudo: true,
        ..Ms2Params::from_params(&[])
    }
}

/// The MGF without its `SCANS` lines: the place of a scan in the file changes when others are taken out.
fn mgf(file: &[u8], table: &str) -> String {
    let text = ms2_text(&params(), &[("run.mzML", file)], Some(table.as_bytes())).unwrap();
    text.lines()
        .filter(|l| !l.starts_with("SCANS="))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn fragments(mgf: &str, id: &str) -> Vec<String> {
    let title = format!("TITLE=run.{id}.pseudo\n");
    let Some(record) = mgf.split("BEGIN IONS\n").find(|r| r.starts_with(&title)) else {
        return Vec::new();
    };
    record
        .lines()
        .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
        .map(|l| l.split(' ').next().unwrap().to_string())
        .collect()
}

fn wanted(k: usize) -> Vec<String> {
    PRECS[k].3.iter().map(|f| format!("{f:.5}")).collect()
}

const PLAIN: &str = "id,mz,rt\na,210.0111,1.0\nb,210.0111,1.1667\nc,330.0666,2.3333\n";
const EDGES: &str = "id,mz,rt,rt_range:min,rt_range:max\na,210.0111,1.0,0.94,1.06\nb,210.0111,1.1667,1.107,1.227\nc,330.0666,2.3333,1.8,2.9\n";

#[test]
fn the_reference_scans_take_no_part() {
    let ways = [
        ("MS1", As { level: 1, ..MSE }, true),
        ("MS2", As { energy: 6.0, ..MSE }, true),
        (
            "MS2 with no window",
            As {
                energy: 6.0,
                window: false,
                ..MSE
            },
            false,
        ),
    ];
    for (name, lock, window) in ways {
        for table in [PLAIN, EDGES] {
            let clean = mgf(&mse(None, window, 0.0), table);
            assert_eq!(fragments(&clean, "c"), wanted(2), "{name}: {clean}");
            assert_eq!(mgf(&mse(Some(lock), window, 0.0), table), clean, "{name}");
        }
    }
}

/// The scans do disturb the spectra when the file does not prove a lock mass, so the test above can fail: here the energy breaks ions.
#[test]
fn a_sparse_function_that_is_no_lock_mass_stays_in() {
    let sparse = Some(MSE);
    assert_ne!(
        mgf(&mse(sparse, true, 0.0), EDGES),
        mgf(&mse(None, true, 0.0), EDGES)
    );
}

#[test]
fn the_edges_of_the_table_say_which_peak_is_the_feature() {
    let file = mse(Some(As { level: 1, ..MSE }), true, 0.0);
    // 10 s apart: RT ± 0.2 min holds both peaks of the pair, and no fragment follows the sum of the two
    let plain = mgf(&file, PLAIN);
    assert_ne!(fragments(&plain, "a"), wanted(0), "{plain}");
    let edges = mgf(&file, EDGES);
    for (k, id) in ["a", "b", "c"].iter().enumerate() {
        assert_eq!(fragments(&edges, id), wanted(k), "{id}: {edges}");
    }
    // a row with no edges keeps RT ± `rt_tol`
    let blank = "id,mz,rt,rt_range:min,rt_range:max\na,210.0111,1.0,,\nb,210.0111,1.1667,,\nc,330.0666,2.3333,,\n";
    assert_eq!(mgf(&file, blank), plain);
}

/// The edges are those of the aligned run: a file that elutes 4 s later has the same fragments, at its own apex.
#[test]
fn the_range_follows_a_peak_that_elutes_later() {
    let table = "id,mz,rt,rt_range:min,rt_range:max\na,210.0111,1.0,0.95,1.05\n";
    let late = mgf(&mse(None, true, 4.0), table);
    assert_eq!(fragments(&late, "a"), wanted(0), "{late}");
    assert!(late.contains("RTINSECONDS=64.4"), "{late}");
}

#[test]
fn bytes_and_blocks_give_the_same_text() {
    let file = mse(Some(As { level: 1, ..MSE }), true, 0.0);
    let table = Some(EDGES.as_bytes());
    let bytes = ms2_text(&params(), &[("run.mzML", &file)], table).unwrap();
    let (mut reader, n) = (file.clone(), file.len() as u64);
    let mut blocks = [("run.mzML", Data::Blocks(&mut reader, n))];
    assert_eq!(ms2_text_of(&params(), &mut blocks, table).unwrap(), bytes);
}

/// A row that stands for a compound, named by the fragment it makes in the source: the molecular ion has a spectrum of its own, named after the row.
#[test]
fn the_other_ions_of_a_row_have_their_spectra() {
    let t = Aligned {
        n_files: 1,
        mz: vec![210.0111],
        rt: vec![140.0 / 60.0],
        area: vec![1e6],
        height: vec![1e5],
        apex_rt: vec![140.0 / 60.0],
        width: vec![0.4],
        state: vec![CELL_DETECTED],
        member_start: vec![0, 4],
        member_mz: vec![210.0111, 330.0666, 331.0699, 105.0777],
        member_rt: vec![140.0 / 60.0; 4],
        member_role: vec![ROLE_ISF, ROLE_M, ROLE_ISOTOPE, ROLE_ISF],
        ..Aligned::default()
    };
    let bytes = write_table_like(&t, "{}", &Origin::default());
    let file = mse(None, true, 0.0);
    let text = ms2_text(&params(), &[("run.mzML", &file)], Some(&bytes)).unwrap();
    assert_eq!(
        fragments(&text, "1@330.0666:M:210.0111"),
        wanted(2),
        "{text}"
    );
    for no in ["@331.0699", "@105.0777"] {
        assert!(!text.contains(no), "{text}");
    }
    assert!(text.contains("SPECTRUMID=1@330.0666:M:210.0111\nPEPMASS=330.06660\n"));
    // the range of the scan goes with every spectrum
    assert_eq!(
        text.matches("SCAN_WINDOW=50.0000 750.0000\n").count(),
        text.matches("BEGIN IONS").count()
    );
}

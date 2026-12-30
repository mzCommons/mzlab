//! What a spreadsheet or another program makes of the cells of the table exports: a file name or a tag that looks like a formula, two tags in the `;`
//! file, the charge of a multiply charged row and intensities below one count.

use mzlab_core::json::parse;
use mzlab_feat::export::{csv_full, csv_semicolon, Ctx};
use mzlab_feat::export_ms::{mgf, sirius, Ms2};
use mzlab_feat::filters_blank::Labels;
use mzlab_feat::norm::Method;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, RowQ, CELL_DETECTED, NO_FILE};
use mzlab_feat::tags::Tags;
use mzlab_feat::view;

fn table() -> Aligned {
    let mut t = Aligned::with_capacity(1, 2);
    for (mz, charge) in [(250.1, 0), (400.2, 2)] {
        t.mz.push(mz);
        t.rt.push(5.0);
        t.area.push(1000.0);
        t.height.push(100.0);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
        t.meta.push(&RowQ {
            rt_lo: 4.9,
            rt_hi: 5.1,
            charge,
            q_shape: 1.0,
            q_snr: 10.0,
            q_fwhm: 5.0,
            qreason: 0,
            iso_m1: f32::NAN,
            ms2_file: NO_FILE,
            ms2_purity: -1.0,
        });
    }
    t
}

fn samples() -> Vec<Sample> {
    propose(&[("=N,1.mzML".to_string(), "00".repeat(32))])
}

#[test]
fn names_and_tags_never_run_as_formulas_or_shift_a_row() {
    let (t, s) = (table(), samples());
    let tags = Tags::from_value(&parse(br#"{"1":["=A1","check"],"2":["IS"]}"#).unwrap()).unwrap();
    let v = view::build_tagged(&t, &s, &Method::None, &[], (Labels::default(), tags)).unwrap();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: Some(&v),
        table_sha256: "ab",
        polarity: 1,
    };
    let semi = csv_semicolon(&c);
    let lines: Vec<&str> = semi.lines().collect();
    assert_eq!(
        lines[0],
        "id;mz;rt;rt_range:min;rt_range:max;charge;'=N,1 area;'=N,1 state;tags"
    );
    assert!(lines[1].ends_with(";\"'=A1;check\""), "{}", lines[1]);
    assert!(lines[2].ends_with(";IS"));
    assert!(csv_full(&c, false)
        .lines()
        .nth(1)
        .unwrap()
        .ends_with(",'=A1;check"));
}

#[test]
fn the_ms2_files_carry_the_charge_of_the_row_and_weak_intensities() {
    let (t, s) = (table(), samples());
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: -1,
    };
    let one = || {
        Some(Ms2 {
            window: None,
            mz: vec![100.0, 150.5],
            it: vec![1.0, 0.04],
            files: 1,
            charge: 0,
            from: vec![],
        })
    };
    let sp = vec![one(), one()];
    let m = mgf(&c, &sp);
    assert!(
        m.contains("PEPMASS=250.1000\nSCANS=1\nRTINSECONDS=300.00\nCHARGE=1-\n"),
        "{m}"
    );
    assert!(
        m.contains("PEPMASS=400.2000\nSCANS=2\nRTINSECONDS=300.00\nCHARGE=2-\n"),
        "{m}"
    );
    assert!(m.contains("100 1\n150.5 0.04\n"), "{m}");
    let ms = sirius(&c, &sp);
    assert!(
        ms.contains(">ionization [M-H]-\n") && ms.contains(">ionization [M-2H]2-\n"),
        "{ms}"
    );
    assert!(ms.contains("150.5 0.04\n"), "{ms}");
}

/// The scan of a row with no isotopes says the charge; the isotopes of a row win over what its scan says.
#[test]
fn a_row_of_unknown_charge_takes_the_one_its_ms2_declares() {
    let (t, s) = (table(), samples());
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    let said = |charge| {
        Some(Ms2 {
            window: None,
            mz: vec![100.0, 150.5],
            it: vec![1.0, 2.0],
            files: 1,
            charge,
            from: vec![],
        })
    };
    let sp = vec![said(3), said(1)];
    let m = mgf(&c, &sp);
    assert!(
        m.contains("SCANS=1\nRTINSECONDS=300.00\nCHARGE=3+\n"),
        "{m}"
    );
    assert!(
        m.contains("SCANS=2\nRTINSECONDS=300.00\nCHARGE=2+\n"),
        "{m}"
    );
    let ms = sirius(&c, &sp);
    assert!(ms.contains("[M+3H]3+") && ms.contains("[M+2H]2+"), "{ms}");
}

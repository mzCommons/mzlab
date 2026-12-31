//! One MGF gives the same precursor, charge, time and polarity in every reader of one (#10248). Invented numbers only.

use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_feat::attributio::readers::ms2::read_feature_spectra;
use mzlab_feat::attributio::review::propose::read_mgf_blocks;
use mzlab_feat::import::read_mgf;
use mzlab_lib::parse::{parse_all, Format};

/// (precursor, charge, minutes, polarity, number of peaks).
type Said = (f64, i32, f64, i32, usize);

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

fn run(data: &[u8]) -> Said {
    let fs = FileSet {
        members: vec![Member {
            name: "a.mgf".into(),
            dim: data.len() as u64,
            data: Box::new(data.to_vec()),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(fs, &Limits::sito()).unwrap();
    let e = l.index(0).unwrap()[0].clone();
    let s = l.scan(0, 0).unwrap();
    let n = s.mz.len();
    let z = l.scan_extra(0, 0, &s);
    let z = z.precursors.first().and_then(|p| p.charge).unwrap_or(0);
    (e.precursore.unwrap(), z, e.rt, e.polarita.into(), n)
}

fn check(data: &[u8], want: Said, what: &str) {
    let got = run(data);
    assert!(
        near(got.0, want.0) && near(got.2, want.2),
        "{what}: {got:?}"
    );
    assert_eq!((got.1, got.3, got.4), (want.1, want.3, want.4), "{what}");

    let (lib, _) = parse_all(Format::Mgf, data);
    let s = &lib[0];
    assert!(near(s.prec, want.0), "library, {what}: {}", s.prec);
    assert_eq!(i32::from(s.meta.charge), want.1 * want.3, "library, {what}");
    assert!(near(s.rt.unwrap().into(), want.2), "library, {what}");
    assert_eq!(i32::from(s.pol), want.3, "library, {what}");

    let text = mzlab_core::csv_safe::decoded(data);
    let table = read_mgf(&text);
    let (id, s) = &table.spectra[0];
    assert_eq!((id.as_str(), s.pol, s.mz.len()), ("7", want.3, want.4));
    assert!(near(s.prec.unwrap(), want.0), "table, {what}");

    let s = &read_feature_spectra(data)[&7];
    assert!(near(s.precursor, want.0), "review, {what}");
    assert_eq!(s.mz.len(), want.4, "review, {what}");
    let b = &read_mgf_blocks(data, None)[&7];
    assert!(near(b.prec, want.0) && near(b.rt, want.2), "review, {what}");
    assert_eq!(b.mz.len(), want.4, "review, {what}");
}

#[test]
fn every_reader_says_the_same_of_one_spectrum() {
    let peaks = "101.25 10\n150.5 20\n";
    for (what, head) in [
        (
            "usual keys",
            "PEPMASS=250.5\nCHARGE=2+\nRTINSECONDS=90\nMSLEVEL=2\nIONMODE=Positive\n",
        ),
        (
            "ProteinLynx",
            "PEPMASS=250.5 1000\nCHARGE=2.0+\nRTINSECONDS=90\n",
        ),
        (
            "cleaned",
            "PRECURSOR_MZ=250.5\nCHARGE=2+\nRTINSECONDS=90\nMS_LEVEL=2\nION_MODE=positive\n",
        ),
        (
            "MS-DIAL",
            "PEPMASS=250.5\nCHARGE=2+\nRTINMINUTES=1.5\nION=[M+2H]2+\n",
        ),
        (
            "decimal comma",
            "PEPMASS=250,5\nCHARGE=2+\nRTINSECONDS=90,0\n",
        ),
    ] {
        let text = format!("BEGIN IONS\nFEATURE_ID=7\n{head}{peaks}END IONS\n");
        let want = (250.5, 2, 1.5, 1, 2);
        check(text.as_bytes(), want, what);
        for big in [false, true] {
            let bytes = |u: u16| {
                if big {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                }
            };
            let wide = std::iter::once(0xFEFF).chain(text.encode_utf16());
            let wide: Vec<u8> = wide.flat_map(bytes).collect();
            check(&wide, want, &format!("{what}, UTF-16"));
        }
        // cut in the last number: that peak is not read, the rest is
        let cut = &text[..text.find("0.5 20\n").unwrap() + 5];
        check(
            cut.as_bytes(),
            (250.5, 2, 1.5, 1, 1),
            &format!("{what}, cut"),
        );
    }
}

#[test]
fn a_cut_table_file_says_so() {
    let whole = "BEGIN IONS\nFEATURE_ID=7\nPEPMASS=250.5\n101.25 10\nEND IONS\n";
    assert_eq!(read_mgf(whole).partial, 0);
    assert_eq!(read_mgf(&whole[..whole.len() - 12]).partial, 1);
}

//! Files of chromatograms without mass spectra (Empower, Chromeleon, HyStar): the traces with their names and units, the matrix of a diode array, and what is
//! left of a cut or damaged one. Every value is invented.
#![cfg(feature = "tutte")]

use common_traces::*;
use mzlab_core::error::Result;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common;
mod common_traces;
mod common_yep;

fn open_all(files: &[(&str, &[u8])]) -> Result<Box<dyn Reader>> {
    let member = |(name, b): &(&str, &[u8])| Member {
        name: name.to_string(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    };
    let members = files.iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito())
}

fn open(name: &str, b: &[u8]) -> Result<Box<dyn Reader>> {
    open_all(&[(name, b)])
}

/// The names, kinds and units of the traces.
fn listed(r: &mut dyn Reader, c: usize) -> Vec<(String, ChromKind, String)> {
    let all = r.chromatograms(c).unwrap().into_iter();
    all.map(|t| (t.id, t.tipo, t.unita)).collect()
}

fn is(found: &[(String, ChromKind, String)], said: &[(&str, ChromKind, &str)]) {
    let found: Vec<_> = (found.iter())
        .map(|t| (t.0.as_str(), t.1, t.2.as_str()))
        .collect();
    assert_eq!(found, said);
}

fn points(r: &mut dyn Reader, c: usize, id: &str) -> (Vec<f64>, Vec<f64>) {
    let t = r.chromatogram(c, id).unwrap();
    (t.time, t.intensity)
}

fn lost(r: &mut dyn Reader, c: usize) -> usize {
    r.losses(c).unwrap().detectors
}

#[test]
fn the_trace_of_an_arw() {
    let mut r = open("folder/run 1.arw", &arw()).unwrap();
    assert_eq!(r.samples()[0].name, "run 1");
    is(
        &listed(&mut *r, 0),
        &[("2998 Ch1 280nm@4.8nm", ChromKind::Analog, "")],
    );
    let of = points(&mut *r, 0, "2998 Ch1 280nm@4.8nm");
    assert_eq!(of, (vec![0.0, 0.5, 1.0], vec![0.001, 0.25, -0.002]));
    assert_eq!((lost(&mut *r, 0), r.index(0).unwrap().len()), (0, 0));
    let method = r.method(0).unwrap();
    assert!(
        method.contains("Invented 1") && method.contains("Set A"),
        "{method}"
    );
    assert!(r.chromatogram(0, "another").is_err() && r.method(1).is_err());
    assert!(r.scan(0, 0).is_err());
}

#[test]
fn an_arw_of_another_shape_is_the_same_trace() {
    let text = String::from_utf8(arw()).unwrap();
    let whole = points(
        &mut *open("a.arw", &arw()).unwrap(),
        0,
        "2998 Ch1 280nm@4.8nm",
    );
    // the lines of Windows, a decimal comma, the names one per line, no names
    let rows = "0\t0.001\n0.5\t0.25\n1\t-0.002\n";
    for (b, id) in [
        (text.replace('\r', "\r\n"), "2998 Ch1 280nm@4.8nm"),
        (rows.replace('.', ","), "Detector"),
        (
            format!("\"SampleName\"\t\"a\"\n\"Channel\"\t\"UV\"\n{rows}"),
            "UV",
        ),
        (rows.to_string(), "Detector"),
    ] {
        let mut r = open("a.arw", b.as_bytes()).unwrap();
        assert_eq!(points(&mut *r, 0, id), whole, "{b}");
        assert_eq!(lost(&mut *r, 0), 0);
    }
}

#[test]
fn the_matrix_of_an_arw_is_in_mau() {
    let mut r = open("a.arw", &arw_matrix()).unwrap();
    is(&listed(&mut *r, 0), &[("DAD TWC", ChromKind::Pda, "mAU")]);
    let d = r.dad_data(0).unwrap().unwrap();
    assert_eq!(d.wavelengths_nm, [210.5, 250.0, 300.25]);
    assert_eq!(d.time_min, [0.0, 0.5]);
    assert_eq!(d.matrix_mau, [1.0, 2.0, 3.0, 500.0, 250.0, 125.0]);
    assert!(r.method(0).unwrap().contains("Scale to µV"));
}

#[test]
fn a_damaged_arw_keeps_the_lines_that_read() {
    let (trace, matrix) = (arw(), arw_matrix());
    // the last number may lack its digits
    let mut r = open("a.arw", &trace[..trace.len() - 2]).unwrap();
    assert_eq!(
        r.chromatogram(0, "2998 Ch1 280nm@4.8nm").unwrap().time,
        [0.0, 0.5]
    );
    assert_eq!(lost(&mut *r, 0), 1);
    let bad = String::from_utf8(trace)
        .unwrap()
        .replace("0.5\t0.25", "0.5\t#");
    let mut r = open("a.arw", bad.as_bytes()).unwrap();
    assert_eq!(
        r.chromatogram(0, "2998 Ch1 280nm@4.8nm").unwrap().time,
        [0.0, 1.0]
    );
    assert_eq!(lost(&mut *r, 0), 1);
    let mut r = open("a.arw", &matrix[..matrix.len() - 3]).unwrap();
    assert_eq!(r.dad_data(0).unwrap().unwrap().time_min, [0.0]);
    assert_eq!(lost(&mut *r, 0), 1);
    // no trace at all; a photo, which has the same extension
    assert_eq!(
        open("a.arw", b"some text\r").err().unwrap().key,
        "err.file.traces"
    );
    let photo = open("a.arw", b"II*\0\x08\0\0\0").err().unwrap();
    assert_eq!(photo.key, "err.file.notAccepted");
}

#[test]
fn each_injection_of_a_cmbx_is_a_sample() {
    let mut r = open("a.cmbx", &cmbx()).unwrap();
    let names: Vec<_> = r.samples().iter().map(|s| s.name.clone()).collect();
    assert_eq!(
        names,
        ["Sample A", "Sample B"],
        "in the order of their times"
    );
    let pressure = ("Pump_Pressure", ChromKind::Pressure, "pascal");
    let uv = ("UV_VIS_1", ChromKind::Pda, "mAU");
    is(&listed(&mut *r, 0), &[uv, pressure]);
    let of = points(&mut *r, 0, "UV_VIS_1");
    assert_eq!(of, (vec![0.0, 0.5, 1.0], vec![0.5, 1.5, -0.25]));
    let (time, bar) = points(&mut *r, 0, "Pump_Pressure");
    assert_eq!(time, [0.0, 1.0 / 120.0, 2.0 / 120.0, 0.025]);
    let bar: Vec<f64> = bar.iter().map(|p| (p / 1e3).round() / 100.0).collect();
    assert_eq!(bar, [100.0, 100.5, 99.5, 99.5]);
    assert_eq!(lost(&mut *r, 0), 0);
    let method = r.method(0).unwrap();
    for said in [
        "Invented sequence",
        "LC_1",
        "RA1",
        "Method A",
        "2024-01-02T11:00",
    ] {
        assert!(method.contains(said), "{said}: {method}");
    }
    // the name of the computer stays out; the field of spectra is told as not read
    assert!(!method.contains("PC-NAME"));
    is(&listed(&mut *r, 1), &[uv]);
    assert_eq!(points(&mut *r, 1, "UV_VIS_1").1, [3.0, 4.0]);
    assert_eq!(lost(&mut *r, 1), 1);
    assert!(r.method(1).unwrap().contains("3DFIELD (SpectraField)"));
    assert_eq!(points(&mut *r, 0, "UV_VIS_1"), of, "the first one again");
}

#[test]
fn a_cut_cmbx_keeps_the_channels_before_the_cut() {
    let b = cmbx();
    let at = |name: &[u8]| b.windows(name.len()).position(|w| w == name).unwrap();
    // without the list of the files; then inside the second section of the UV channel
    let mut r = open("a.cmbx", &b[..at(b"PK\x01\x02")]).unwrap();
    assert_eq!((listed(&mut *r, 0).len(), lost(&mut *r, 0)), (2, 0));
    let next = at(b"3_101112003.raw") - 30;
    let mut r = open("a.cmbx", &b[..next - 6]).unwrap();
    assert_eq!(points(&mut *r, 0, "UV_VIS_1").0, [0.0, 0.5]);
    assert_eq!((lost(&mut *r, 0), lost(&mut *r, 1)), (1, 2));
    assert!(listed(&mut *r, 1).is_empty());
    assert!(open("a.cmbx", &b[..40]).is_err() && open("a.cmbx", b"not a zip").is_err());
}

const LC: [(&str, ChromKind, &str); 5] = [
    ("UV 254 nm", ChromKind::Pda, "mAU"),
    ("Pump pressure", ChromKind::Pressure, "pascal"),
    ("Flow", ChromKind::Analog, "mL/min"),
    ("%A", ChromKind::Analog, "%"),
    ("%B", ChromKind::Analog, "%"),
];

#[test]
fn the_files_of_hystar_without_the_mass_data() {
    let total = ("DAD TWC", ChromKind::Pda, "mAU");
    let mut r = open_all(&[("a.d/a.unt", &unt(0.3)), ("a.d/a.u2", &u2())]).unwrap();
    assert_eq!(r.samples()[0].name, "a");
    let mut all = LC.to_vec();
    all.push(total);
    is(&listed(&mut *r, 0), &all);
    let of = points(&mut *r, 0, "UV 254 nm");
    assert_eq!(of, (vec![0.0, 0.5, 1.0], vec![1.5, 20.0, -2.5]));
    let of = points(&mut *r, 0, "Pump pressure");
    assert_eq!(of, (vec![0.25, 0.75], vec![1.0e7, 1.1e7]));
    let d = r.dad_data(0).unwrap().unwrap();
    assert_eq!(d.wavelengths_nm, U2_NM.map(f64::from));
    assert_eq!(d.time_min, [1.0, 2.0, 3.0]);
    assert_eq!(d.matrix_mau, U2_ROWS.concat());
    assert_eq!(lost(&mut *r, 0), 0);
    assert!(r.method(0).unwrap().contains("Invented detector"));
    // each alone
    is(&listed(&mut *open("b.unt", &unt(0.3)).unwrap(), 0), &LC);
    is(&listed(&mut *open("b.u2", &u2()).unwrap(), 0), &[total]);
}

#[test]
fn they_go_with_the_mass_data_of_their_run() {
    let mut files = common_yep::members("a.d", common_yep::file(&common_yep::run()));
    files.push(("a.d/a_1.unt".into(), unt(0.3)));
    files.push(("a.d/a_1.u2".into(), u2_empty()));
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
    let mut r = open_all(&files).unwrap();
    assert_eq!(r.index(0).unwrap().len(), 5);
    let all = listed(&mut *r, 0);
    is(&all[all.len() - LC.len()..], &LC);
    // a run without a diode array has no matrix, and lost nothing
    assert!(r.dad_data(0).unwrap().is_none());
    assert_eq!(lost(&mut *r, 0), 0);
}

#[test]
fn the_program_of_the_pump_says_the_unit_of_its_flow() {
    for (flow, unit) in [(0.3, "mL/min"), (300.0, "µL/min"), (7.0, "")] {
        let mut r = open("b.unt", &unt(flow)).unwrap();
        assert_eq!(listed(&mut *r, 0)[2].2, unit, "{flow}");
    }
}

#[test]
fn cut_files_of_hystar_keep_what_they_have() {
    let (b, m) = (unt(0.3), u2());
    let mut r = open("b.unt", &b[..b.len() - 60]).unwrap();
    is(&listed(&mut *r, 0), &LC[..4]);
    assert_eq!(lost(&mut *r, 0), 1);
    // bytes gone in the middle: the block they were in is lost, the others stay
    let mut gone = b.clone();
    let uv = UNT_HEAD + 2 * 48 + 52;
    gone.drain(uv..uv + 4);
    let mut r = open("b.unt", &gone).unwrap();
    is(&listed(&mut *r, 0), &LC[1..]);
    assert!(lost(&mut *r, 0) > 0);
    let mut r = open("b.u2", &m[..m.len() - 1]).unwrap();
    assert_eq!(r.dad_data(0).unwrap().unwrap().time_min, [1.0, 2.0]);
    assert_eq!(lost(&mut *r, 0), 1);
    // no point at all
    for (name, b) in [("b.unt", unt_head()), ("b.u2", u2_empty())] {
        assert_eq!(open(name, &b).err().unwrap().key, "err.file.brukerDamaged");
    }
}

/// The traces of the invented injection of OpenLab.
const DX: [(&str, ChromKind, &str); 5] = [
    ("DAD TWC", ChromKind::Pda, "mAU"),
    ("DAD1A: Sig=250,4  Ref=off", ChromKind::Pda, "mAU"),
    ("PMP1A: Pressure", ChromKind::Pressure, "pascal"),
    ("PMP1C: Solvent C", ChromKind::Analog, "%"),
    ("PMP1D: Solvent D", ChromKind::Analog, "%"),
];

#[test]
fn an_injection_of_openlab() {
    let mut r = open("folder/Run 1.dx", &dx::run(&[])).unwrap();
    assert_eq!(r.samples()[0].name, "Run 1");
    // two traces of the same points are two traces
    is(&listed(&mut *r, 0), &DX);
    let bar = points(&mut *r, 0, "PMP1A: Pressure");
    assert_eq!(bar, (vec![0.0, 0.5], vec![1e7, 1.05e7]));
    let uv = r.dad_data(0).unwrap().unwrap();
    assert_eq!(
        (uv.time_min, uv.wavelengths_nm),
        (vec![0.5, 1.5], vec![210.0, 212.0])
    );
    assert_eq!((lost(&mut *r, 0), r.index(0).unwrap().len()), (0, 0));
    let method = r.method(0).unwrap();
    assert!(
        method.contains("Invented sample") && !method.contains("ChannelName"),
        "{method}"
    );
}

#[test]
fn an_injection_of_openlab_with_spectra_beside_it() {
    let [scan, peak, profile] = agilent_synth::lc::two_cycles();
    let xsd = agilent_synth::lc::xsd("DataDependentScanParamType");
    let zip = dx::run(&[("MSData/MSScan.xsd", xsd)]);
    let files: [(&str, &[u8]); 4] = [
        ("Run 1.dx", &zip),
        ("run 1.MSScan.bin", &scan),
        ("Run 1.MSPeak.bin", &peak),
        ("Run 1.MSProfile.bin", &profile),
    ];
    let mut r = open_all(&files).unwrap();
    assert_eq!(
        (r.samples().len(), r.samples()[0].name.as_str()),
        (1, "Run 1")
    );
    // the visits of the MRM are traces, the profile scans are scans
    assert_eq!(r.index(0).unwrap().len(), 2);
    let all = listed(&mut *r, 0);
    assert!(all.iter().any(|t| t.0 == DX[1].0) && all.iter().any(|t| t.1 == ChromKind::Srm));
    assert_eq!(lost(&mut *r, 0), 0);
    // the `.dx` alone: the traces, and what is not beside it is told
    for beside in 1..=2 {
        let mut r = open_all(&files[..beside]).unwrap();
        assert_eq!(r.index(0).unwrap().len(), 0);
        is(&listed(&mut *r, 0), &DX);
        assert_eq!(r.losses(0).unwrap().cause, "warn.file.memberMissing");
    }
}

#[test]
fn a_cut_injection_of_openlab_keeps_what_it_has() {
    let whole = dx::run(&[]);
    // in what the program says of the run, in the list of the zip, in the third file
    for (cut, traces, gone) in [
        (whole.len() - 1_300, 4, 2),
        (whole.len() - 10, 5, 0),
        (0x3000, 1, 2),
    ] {
        let mut r = open("a.dx", &whole[..cut]).unwrap();
        assert_eq!(listed(&mut *r, 0).len(), traces, "{cut} of {}", whole.len());
        assert_eq!(lost(&mut *r, 0), gone, "{cut} of {}", whole.len());
    }
    assert!(open("a.dx", &whole[..100]).is_err());
}

#[test]
fn a_text_of_the_same_extension_is_refused() {
    let e = open("a.dx", b"##TITLE=Invented\n##JCAMP-DX=4.24\n")
        .err()
        .unwrap();
    assert_eq!(e.key, "err.file.notAccepted");
}

#[test]
fn the_detectors_of_clarity() {
    let whole = prm::prm();
    let mut r = open("run.prm", &whole).unwrap();
    let all = [
        ("UV 254", ChromKind::Pda, "mAU"),
        ("FLD", ChromKind::Analog, "mV"),
        ("Pressure", ChromKind::Pressure, "pascal"),
        ("DAD TWC", ChromKind::Pda, "mAU"),
    ];
    is(&listed(&mut *r, 0), &all);
    let of = points(&mut *r, 0, "UV 254");
    assert_eq!(
        of,
        (vec![0.0, 1.0 / 120.0, 2.0 / 120.0], vec![0.5, 12.0, -0.25])
    );
    let of = points(&mut *r, 0, "Pressure");
    assert_eq!(of, (vec![0.0, 1.0], vec![1e7, 1.1e7]));
    let dad = r.dad_data(0).unwrap().unwrap();
    assert_eq!(dad.wavelengths_nm, [200.0, 250.0, 300.0]);
    assert_eq!(lost(&mut *r, 0), 0);
    let s = r.method(0).unwrap();
    let said = format!("{s:?}");
    assert!(
        said.contains("Invented LC") && said.contains("2024-01-02T18:00:00"),
        "{said}"
    );

    // cut after the first detector: it opens, and the rest is counted
    let fld = whole.windows(8).rposition(|w| w == b"RAWData6").unwrap();
    let mut r = open("run.prm", &whole[..fld]).unwrap();
    is(&listed(&mut *r, 0), &all[..1]);
    assert!(lost(&mut *r, 0) > 0);
    assert!(open("run.prm", &whole[..0x120]).is_err());
}

#[test]
fn a_run_of_ezchrom_and_its_export() {
    let whole = ezchrom::dat(56);
    let mut r = open("run.dat", &whole).unwrap();
    let all = [
        ("UV 254 nm", ChromKind::Pda, "mAU"),
        ("Pump", ChromKind::Pressure, "pascal"),
    ];
    is(&listed(&mut *r, 0), &all);
    let uv = points(&mut *r, 0, "UV 254 nm");
    assert_eq!(uv.0, [0.0, 0.5 / 60.0, 1.0 / 60.0, 1.5 / 60.0]);
    assert!((uv.1[1] - 2.0).abs() < 1e-6 && (uv.1[2] + 1.0).abs() < 1e-6);
    let pump = points(&mut *r, 0, "Pump");
    assert_eq!(pump, (vec![0.0, 1.0 / 60.0], vec![1.5e7, 1.51e7]));
    assert_eq!(lost(&mut *r, 0), 0);
    let said = format!("{:?}", r.method(0).unwrap());
    assert!(
        said.contains("2024-01-02T18:00:00") && said.contains("invented.met"),
        "{said}"
    );
    // the spectra of a diode array are not read: they are counted
    assert_eq!(
        lost(&mut *open("run.dat", &ezchrom::dat(4096)).unwrap(), 0),
        1
    );
    // an OLE container of another program
    let other = common::ole::ole(&[("Other", vec![1; 64])]);
    assert!(open("run.dat", &other).is_err());

    let text = ezchrom::asc();
    let mut r = open("run.dat.asc", &text).unwrap();
    assert_eq!(r.samples()[0].name, "run");
    is(
        &listed(&mut *r, 0),
        &[
            ("Channel 1", ChromKind::Pda, "mAU"),
            ("Channel 2", ChromKind::Pressure, "pascal"),
        ],
    );
    assert_eq!(
        points(&mut *r, 0, "Channel 1"),
        (uv.0, vec![0.0, 2.0, -1.0, 0.5])
    );
    assert_eq!(
        (points(&mut *r, 0, "Channel 2"), lost(&mut *r, 0)),
        (pump, 0)
    );
    // cut in the last trace: the number at the end may lack digits, so it goes
    let mut r = open("run.dat.asc", &text[..text.len() - 3]).unwrap();
    assert_eq!(points(&mut *r, 0, "Channel 2").1, [1.5e7]);
    assert_eq!(lost(&mut *r, 0), 1);
}

#[test]
fn the_curves_of_unicorn() {
    let whole = unicorn::res();
    let mut r = open("run.res", &whole).unwrap();
    let uv = ("UV", ChromKind::Pda, "mAU");
    let volume = ("Volume", ChromKind::Analog, "ml");
    let cond = ("Cond", ChromKind::Analog, "mS/cm");
    is(&listed(&mut *r, 0), &[uv, cond, volume]);
    assert_eq!(
        points(&mut *r, 0, "UV"),
        (vec![0.0, 0.1, 0.2], vec![0.0, 15.0, -2.0])
    );
    assert_eq!(points(&mut *r, 0, "Volume").1, [0.0, 0.1, 0.2]);
    assert_eq!(lost(&mut *r, 0), 0);
    let said = format!("{:?}", r.method(0).unwrap());
    for t in ["2024-01-02T18:00:00", "A1, 0.100 min, 0.100 ml", "Nobody"] {
        assert!(said.contains(t), "{t}: {said}");
    }
    // cut in the first curve: two points of it are left
    let first = 686 + 344 * 5 + 6 + 78 * 3;
    let mut r = open("run.res", &whole[..first + 16]).unwrap();
    is(&listed(&mut *r, 0), &[uv, volume]);
    assert_eq!((points(&mut *r, 0, "UV").0.len(), lost(&mut *r, 0)), (2, 2));
}

#[test]
fn the_zip_unicorn_exports() {
    let whole = unicorn::export();
    let mut r = open("run.Result", &whole).unwrap();
    assert_eq!(r.samples()[0].name, "run");
    is(
        &listed(&mut *r, 0),
        &[
            ("UV 1_280", ChromKind::Pda, "mAU"),
            ("Conc B & wash", ChromKind::Analog, "%"),
            ("Volume", ChromKind::Analog, "ml"),
        ],
    );
    assert_eq!(
        points(&mut *r, 0, "UV 1_280"),
        (vec![0.0, 0.5, 1.0], vec![0.5, 10.0, -1.0])
    );
    // a curve against the volume has the times those volumes passed at
    assert_eq!(
        points(&mut *r, 0, "Conc B & wash"),
        (vec![0.0, 0.5], vec![0.0, 50.0])
    );
    assert_eq!(lost(&mut *r, 0), 0);
    let said = format!("{:?}", r.method(0).unwrap());
    assert!(
        said.contains("2024-01-02T18:00:00") && said.contains("1.A.1, 0.500 min"),
        "{said}"
    );
    // cut before the last curve
    let last = whole
        .windows(14)
        .position(|w| w == b"Chrom.1_2_True")
        .unwrap();
    // the name is in the XML first
    let last = last
        + 14
        + whole[last + 14..]
            .windows(14)
            .position(|w| w == b"Chrom.1_2_True")
            .unwrap_or(0);
    let mut r = open("run.Result", &whole[..last]).unwrap();
    assert_eq!(listed(&mut *r, 0)[0].0, "UV 1_280");
    assert!(lost(&mut *r, 0) > 0);
}

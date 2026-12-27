//! The readers of rare instruments (docs/agenti/rare.md) on invented files: every spectrum and trace, the cut files, the files of other programs with the same ending.
#![cfg(feature = "rare")]

mod common_rare;
#[path = "shared/reader_text.rs"]
mod reader_text;

use common_rare as rare;
use mzlab_core::error::Result;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use reader_text::mzml;

fn read(name: &str, b: Vec<u8>) -> Result<Box<dyn Reader>> {
    read_all(vec![(name, b)])
}

fn read_all(files: Vec<(&str, Vec<u8>)>) -> Result<Box<dyn Reader>> {
    let member = |(name, b): (&str, Vec<u8>)| Member {
        name: format!("lab/{name}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let members = files.into_iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito())
}

/// The points above zero of spectrum `k`, masses to 1e-6.
fn peaks(l: &mut dyn Reader, k: usize) -> Vec<(f64, f64)> {
    let s = l.scan(0, k).unwrap();
    let round = |v: f64| (v * 1e6).round() / 1e6;
    let list = s.mz.iter().zip(&s.intensity).filter(|p| *p.1 > 0.0);
    list.map(|(m, y)| (round(*m), f64::from(*y))).collect()
}

/// The spectra the file should have and does not.
fn lost(l: &mut dyn Reader) -> usize {
    let x = l.losses(0).unwrap();
    x.declared - x.read
}

fn tics(l: &mut dyn Reader) -> Vec<f64> {
    l.index(0).unwrap().iter().map(|e| e.tic).collect()
}

fn seconds(l: &mut dyn Reader) -> Vec<f64> {
    let ix = l.index(0).unwrap();
    ix.iter().map(|e| (e.rt * 6e4).round() / 1e3).collect()
}

/// The first two lines of the header of spectrum `k`: the pixel.
fn pixel(l: &mut dyn Reader, k: usize) -> [String; 2] {
    let h = l.scan_header(0, k).unwrap();
    [h[0].valore.clone(), h[1].valore.clone()]
}

#[test]
fn the_ions_of_an_atom_probe_are_a_histogram() {
    for (name, record) in [("a.epos", 44), ("a.pos", 16)] {
        let mut l = read(name, rare::ions(record)).unwrap();
        assert_eq!(l.format().id(), "atomprobe");
        assert_eq!(l.index(0).unwrap().len(), 1);
        // the ion without a mass is not counted, 14.003 and 14.006 are in one bin
        assert_eq!(
            peaks(&mut *l, 0),
            [(14.005, 2.0), (27.975, 1.0), (28.395, 1.0)]
        );
        let mut cut = rare::ions(record);
        cut.truncate(record * 4 + 3);
        let mut l = read(name, cut).unwrap();
        assert_eq!(lost(&mut *l), 1);
    }
}

#[test]
fn the_hits_of_an_atom_probe_give_the_mass_spectrum_of_their_file() {
    for closed in [true, false] {
        let mut l = read("a.RHIT", rare::rhit(closed)).unwrap();
        assert_eq!(l.format().id(), "leap-rhit");
        assert_eq!(peaks(&mut *l, 0), [(13.75, 3.0), (14.25, 2.0)]);
    }
    // cut before the end of the spectrum: there is nothing else to show
    let whole = rare::rhit(false);
    let e = read("a.rhit", whole[..whole.len() - 9].to_vec())
        .err()
        .unwrap();
    assert_eq!(e.key, "err.file.exchangeDamaged");
}

#[test]
fn a_mibi_row_is_a_spectrum_with_its_pixels() {
    let mut l = read("a.bin", rare::mibi()).unwrap();
    assert_eq!(l.format().id(), "mibi");
    assert_eq!(
        (tics(&mut *l), seconds(&mut *l)),
        (vec![3.0, 3.0], vec![0.0, 0.004])
    );
    // time in microseconds = the root of m/z
    assert_eq!(peaks(&mut *l, 0), [(4.0, 2.0), (9.0, 1.0)]);
    assert_eq!(peaks(&mut *l, 1), [(4.0, 2.0), (16.0, 1.0)]);
    assert_eq!(pixel(&mut *l, 1), ["1", "2"]);
}

#[test]
fn a_pixel_of_a_cytometer_is_a_spectrum_of_its_channels() {
    let mut l = read("a.mcd", rare::mcd()).unwrap();
    assert_eq!(l.format().id(), "imc-mcd");
    // the region that was never measured is not a sample
    let names: Vec<_> = l.samples().iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["a.mcd R & 1"]);
    assert_eq!(tics(&mut *l), [3.0, 5.5, 3.0]);
    assert_eq!(peaks(&mut *l, 0), [(171.0, 2.0), (191.0, 1.0)]);
    assert_eq!(pixel(&mut *l, 1), ["2", "1"]);
    assert_eq!(pixel(&mut *l, 2), ["1", "2"]);
    assert_eq!(seconds(&mut *l), [0.0, 0.005, 0.01]);
    let text = mzml(&mut *l);
    assert!(text.contains("IMS:1000050 position x"), "{text}");
}

#[test]
fn both_byte_orders_of_a_nanosims_image_give_the_same_planes() {
    for big in [false, true] {
        let mut l = read("a.im", rare::im(big)).unwrap();
        assert_eq!(l.format().id(), "cameca");
        assert_eq!(tics(&mut *l), [11.0, 30.0, 301.0]);
        assert_eq!(peaks(&mut *l, 1), [(12.0, 10.0), (26.003, 20.0)]);
        // the images have no time
        assert!(!l.chromatograms(0).unwrap().iter().any(|c| c.id == "TIC"));
        let h = l.mzml_header(0).unwrap().unwrap();
        assert_eq!(h.acquired.as_deref(), Some("2020-01-02T03:04:00"));
        let mut cut = rare::im(big);
        cut.truncate(cut.len() - 3);
        let mut l = read("a.im", cut).unwrap();
        assert_eq!(tics(&mut *l), [11.0, 30.0]);
        assert_eq!(lost(&mut *l), 1);
    }
}

#[test]
fn a_quadstar_range_leaves_out_what_is_over_the_scale() {
    let mut l = read("a.sac", rare::sac()).unwrap();
    assert_eq!(l.format().id(), "quadstar");
    assert_eq!(seconds(&mut *l), [0.5, 30.5]);
    let s = l.scan(0, 0).unwrap();
    assert_eq!(s.mz, [27.5, 28.0, 28.5, 29.0, 29.5, 30.0]);
    assert_eq!(l.scan(0, 1).unwrap().mz.len(), 5);
    let mut cut = rare::sac();
    cut.truncate(cut.len() - 1);
    let mut l = read("a.sac", cut).unwrap();
    assert_eq!((l.index(0).unwrap().len(), lost(&mut *l)), (1, 1));
}

#[test]
fn a_shrimp_spot_is_a_sample_of_traces() {
    let mut l = read("a.op", rare::op()).unwrap();
    assert_eq!(l.format().id(), "shrimp");
    let names: Vec<_> = l.samples().iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["a.op A-1.1", "a.op B-2.1"]);
    let ids: Vec<_> = (l.chromatograms(1).unwrap().into_iter())
        .map(|c| c.id)
        .collect();
    assert_eq!(ids.len(), 4, "{ids:?}");
    let t = l.chromatogram(1, &ids[0]).unwrap();
    assert_eq!(
        (t.time, t.intensity),
        (vec![1.5 / 60.0, 31.5 / 60.0], vec![140.0, 120.0])
    );
    let beam = l.chromatogram(0, &ids[3]).unwrap();
    assert_eq!(beam.intensity, [5200.0, 5300.0]);

    let mut l = read("a.xml", rare::prawn()).unwrap();
    let list = l.chromatograms(0).unwrap();
    assert_eq!(list[0].id, "SIM SIC Q1=203.97 name=204Pb");
    let of = |l: &mut dyn Reader, k: usize| l.chromatogram(0, &list[k].id).unwrap().intensity;
    assert_eq!(of(&mut *l, 0), [3.0, 4.0]);
    assert_eq!(of(&mut *l, 1), [1010.0, 1010.0]);
    assert_eq!(of(&mut *l, 2), [101.0, 121.0]);
}

/// A spot that breaks off keeps the traces before the break and says how many are not whole.
#[test]
fn a_cut_shrimp_file_says_what_is_missing() {
    let whole = rare::op();
    let mut l = read("a.op", whole[..whole.len() - 12].to_vec()).unwrap();
    assert_eq!(l.losses(0).unwrap().traces, 0);
    assert_eq!(l.losses(1).unwrap().traces, 1);
    let whole = String::from_utf8(rare::prawn()).unwrap();
    let at = whole.find("<scan number=\"2\"").unwrap();
    let mut l = read("a.xml", whole.as_bytes()[..at].to_vec()).unwrap();
    assert_eq!(l.losses(0).unwrap().traces, 4);
}

#[test]
fn a_file_of_another_program_with_the_same_ending_is_not_taken() {
    let text = b"position list\n1 2 3\n".repeat(40);
    for name in [
        "a.bin", "a.pos", "a.im", "a.sac", "a.op", "a.xml", "a.mcd", "a.epos", "a.rhit",
    ] {
        let e = read(name, text.clone()).err().unwrap();
        assert!(e.key.starts_with("err.file."), "{name}: {}", e.key);
    }
    // only the text at the end says what an .mcd is
    let e = read("a.mcd", text).err().unwrap();
    assert_eq!(e.key, "err.file.exchangeDamaged");
    assert!(e.params.iter().any(|p| p.0 == "name"), "{e:?}");
}

#[test]
fn a_nu_folder_is_one_run_over_its_files() {
    let mut files = rare::nu();
    files.reverse();
    let mut l = read_all(files.clone()).unwrap();
    assert_eq!(l.format().id(), "nu-tof");
    assert_eq!(l.samples()[0].name, "lab");
    assert_eq!(lost(&mut *l), 0);
    assert_eq!(tics(&mut *l), [1005.5, 2.0, 7.0]);
    // 100 acquisitions of 30 us each
    assert_eq!(seconds(&mut *l), [0.003, 0.006, 0.009]);
    // samples of 0.5 ns: 4100 + 100 and 4100 + 300 ns
    assert_eq!(peaks(&mut *l, 0), [(22.09, 5.0), (24.01, 1000.5)]);
    assert_eq!(peaks(&mut *l, 2), [(22.09, 7.0)]);
    let text = mzml(&mut *l);
    assert_eq!(text.matches("<sourceFile ").count(), 4);
    // the packed file is missing, the other breaks off
    files.retain(|f| f.0 != "2.integ");
    let data = files.iter_mut().find(|f| f.0 == "1.integ").unwrap();
    data.1.pop();
    let mut l = read_all(files).unwrap();
    assert_eq!((tics(&mut *l), lost(&mut *l)), (vec![1005.5], 2));
}

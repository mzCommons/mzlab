//! The reader of `Analysis.yep` (docs/agenti/bruker-yep.md) on runs made in the test: profiles, lines, the stages of isolation, damaged and unfinished files.
//! Invented numbers only.
#![cfg(feature = "brukeryep")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_yep;

use common_yep::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED};
use reader_text::mzml;

fn fileset(yep: Vec<u8>) -> FileSet {
    let member = |(name, b): (String, Vec<u8>)| Member {
        name,
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    FileSet {
        members: members("lab/trap.d", yep).into_iter().map(member).collect(),
    }
}

fn open(yep: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open(fileset(yep), &Limits::desktop()).unwrap()
}

fn refused(yep: Vec<u8>) -> String {
    let e = mzlab_lettori::open(fileset(yep), &Limits::desktop());
    e.err().unwrap().key.to_string()
}

#[test]
fn every_spectrum_with_its_level_polarity_and_points() {
    let mut l = open(file(&run()));
    assert_eq!(l.format().id(), "bruker-yep");
    assert_eq!(l.samples()[0].name, "lab/trap.d");
    let ix = l.index(0).unwrap().to_vec();
    let of = |k: usize| (ix[k].livello, ix[k].polarita, ix[k].filtro.as_str());
    assert_eq!(of(0), (1, 1, "ITMS MS"));
    assert_eq!(of(1), (2, 1, "ITMS d MS2 250.5000"));
    assert_eq!(of(2), (2, -1, "ITMS MS2 222.2500"));
    assert_eq!(of(3), (3, 1, "ITMS d MS3 150.2500"));
    assert_eq!((ix[0].id.as_str(), ix[4].id.as_str()), ("scan=1", "scan=5"));
    assert!((ix[2].rt - 3.0 / 60.0).abs() < 1e-12);
    // from the points, not from the header of the block
    assert_eq!((ix[0].tic, ix[0].base_peak), (1712.0, Some(900.0)));

    // the zeros beside the peaks close them, the rest of an empty stretch is not given
    let s = l.scan(0, 0).unwrap();
    assert!(s.profile);
    assert_eq!(
        s.mz,
        [100.0, 100.1, 199.7, 199.8, 199.9, 200.0, 200.1, 200.2, 299.9, 300.0]
    );
    assert_eq!(
        s.intensity,
        [7.0, 0.0, 0.0, 20.0, 400.0, 900.0, 380.0, 0.0, 0.0, 5.0]
    );
    let s = l.scan(0, 4).unwrap();
    assert!(!s.profile);
    assert_eq!(
        (s.mz, s.intensity),
        (vec![120.5, 200.25], vec![30.0, 800.0])
    );

    let h = l.scan_header(0, 0).unwrap();
    let field = |n: &str| {
        let f = h.iter().find(|x| x.name == n).unwrap();
        (f.valore.as_str(), f.unita.as_deref())
    };
    assert_eq!(field("Dry Temp"), ("325.5", Some("\u{b0}C")));
    assert_eq!(field("Mass Range Mode"), ("Ultra Scan", None));
    let t = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(t.intensity, [1712.0, 830.0]);
}

#[test]
fn the_mzml_says_what_the_file_says() {
    let t = mzml(open(file(&run())).as_mut());
    for want in [
        "accession=\"MS:1000697\" name=\"Bruker Daltonics HCT Series\" value=\"\"",
        "name=\"instrument model\" value=\"HCT invented\"",
        "name=\"instrument serial number\" value=\"HCT_00042\"",
        "accession=\"MS:1000567\" name=\"Bruker/Agilent YEP format\"",
        "accession=\"MS:1000771\" name=\"Bruker/Agilent YEP nativeID format\"",
        "accession=\"MS:1000082\" name=\"quadrupole ion trap\"",
        "version=\"9.8.7\"",
        "startTimeStamp=\"2031-02-03T04:05:06Z\"",
        "name=\"scan window upper limit\" value=\"300\"",
        "name=\"charge state\" value=\"2\"",
        "name=\"isolation window lower offset\" value=\"1.5\"",
    ] {
        assert!(t.contains(want), "{want}");
    }
    assert_eq!(t.matches("name=\"profile spectrum\"").count(), 4);
    assert_eq!(t.matches("name=\"centroid spectrum\"").count(), 1);
    // MS2, MS2, and the two stages of the MS3
    assert_eq!(t.matches("<precursor>").count(), 4);
    assert_eq!(
        t.matches("name=\"collision-induced dissociation\"").count(),
        4
    );
}

#[test]
fn the_series_is_told_by_the_serial_number() {
    let of = |device: [&str; 2]| mzml(open(file_of(device, &[Scan::ms(1)])).as_mut());
    let t = of(["Rainforest invented", "HCTrf_00001"]);
    assert!(t.contains("accession=\"MS:1001545\" name=\"Bruker Daltonics amaZon series\""));
    let t = of(["esquire invented", "esquire_00001"]);
    assert!(t.contains("accession=\"MS:1001533\" name=\"Bruker Daltonics esquire series\""));
    let t = of(["", "A-1"]);
    assert!(t.contains("accession=\"MS:1000122\" name=\"Bruker Daltonics instrument model\""));
}

#[test]
fn the_dissociation_is_given_only_when_the_file_says_it() {
    let fixed = |more: &[(&'static str, f64)]| {
        let mut v = vec![("rIsolMass101R", 222.25), ("rIsolWidth101R", 3.0)];
        v.extend(more);
        mzml(open(file(&[Scan::of(1, &[222.25], &v)])).as_mut())
    };
    let cid = "collision-induced dissociation";
    assert!(fixed(&[("iOnFrag101R", 1.0)]).contains(cid));
    // isolated and not fragmented; a source of reagent ions that may transfer electrons
    assert!(!fixed(&[("iOnFrag101R", 0.0)]).contains(cid));
    assert!(!fixed(&[("iOnFrag101R", 1.0), ("iEtdSourceOn", 1.0)]).contains(cid));
}

#[test]
fn the_method_marks_who_and_where() {
    let doc = open(file(&run())).method(0).unwrap();
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["sample"]["name"], "caf\u{e9} 1");
    assert_eq!(v["operator"]["user"], "someone");
    let f = v["fields"].as_array().unwrap();
    for name in ["source path", "operator", "organization"] {
        let x = f.iter().find(|x| x["key"] == name).unwrap();
        assert_eq!(x["identity"], true, "{name}");
    }
    let x = f.iter().find(|x| x["key"] == "rDryTemp").unwrap();
    assert_eq!(x["value"], "325.5");
}

/// Where the block of a kind, a spectrum and a part starts.
fn at(b: &[u8], kind: u32, spectrum: u32, part: u32) -> usize {
    let word = |p: usize| u32::from_le_bytes(b[p..p + 4].try_into().unwrap());
    (0..b.len() - 48)
        .find(|&p| {
            b[p..].starts_with(&[0xFA, 0x0B, 0xDB, 0xDB])
                && (word(p + 12), word(p + 36), word(p + 40)) == (kind, spectrum, part)
        })
        .unwrap()
}

#[test]
fn a_damaged_spectrum_is_counted_and_the_others_are_read() {
    let mut b = file(&run());
    let p = at(&b, 0x13B, 2, 2010);
    b[p + 60] ^= 0xFF;
    b[p + 61] ^= 0xFF;
    via_session::loses_the_same(|| open(b.clone()));
    let mut l = open(b);
    let ids: Vec<_> = l.index(0).unwrap().iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids, ["scan=1", "scan=3", "scan=4", "scan=5"]);
    let loss = l.losses(0).unwrap();
    assert_eq!(
        (loss.declared, loss.read, loss.cause),
        (5, 4, SPECTRUM_DAMAGED)
    );
}

#[test]
fn a_run_cut_short_gives_what_it_has() {
    let b = file(&run());
    // in the middle of the profile of the fourth, and before the table that closes a finished run
    for (end, read) in [(at(&b, 0x13B, 4, 2010) + 70, 4), (at(&b, 0x13D, 0, 0), 5)] {
        let mut l = open(b[..end].to_vec());
        assert_eq!(l.index(0).unwrap().len(), read);
        // no count of the run is left: partial, with no number of missing spectra made up
        let lost = l.losses(0).unwrap();
        assert_eq!(
            (lost.cause, lost.declared, lost.read),
            ("warn.file.cutUnknown", read, read)
        );
        assert!(lost.partial() && l.missing(0) == 0);
    }
    assert_eq!(
        refused(b[..at(&b, 0x13B, 1, 2000)].to_vec()),
        "err.file.brukerDamaged"
    );
    assert_eq!(refused(vec![0; 400]), "err.file.brukerDamaged");
}

#[test]
fn steps_that_leave_the_grid_are_refused() {
    let bad = |f: &dyn Fn(&mut Scan)| {
        let mut s = Scan::ms(1);
        f(&mut s);
        refused(file(&[s]))
    };
    let key = "err.file.brukerDamaged";
    assert_eq!(bad(&|s| s.profile = vec![(3005, 9)]), key);
    assert_eq!(bad(&|s| s.profile = vec![(1500, 9), (1200, 9)]), key);
    assert_eq!(bad(&|s| s.unit = 0), key);
    assert_eq!(bad(&|s| s.precursors = vec![f32::NAN]), key);
}

#[test]
fn an_overwritten_start_still_gives_the_spectra_and_says_so() {
    let mut b = file(&run());
    b[..10].fill(0);
    let mut l = open(b.clone());
    assert_eq!(l.index(0).unwrap().len(), 5);
    let loss = l.losses(0).unwrap();
    assert!(loss.partial());
    assert_eq!(loss.cause, "warn.bruker.startDamaged");
    via_session::loses_the_same(|| open(b.clone()));
}

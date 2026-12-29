//! The reader of imzML (docs/agenti/imzml.md) on images made in the test: continuous and processed, every number type, zlib, cut `.ibd`, halves that do not go together.
#![cfg(feature = "aperti")]

mod common_imzml;
#[path = "shared/reader_text.rs"]
mod reader_text;

use common_imzml::{Image, Num};
use mzlab_core::error::Error;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use reader_text::mzml;

fn open(files: &[(&str, &[u8])]) -> Result<Box<dyn Reader>, Error> {
    let members = files
        .iter()
        .map(|(name, b)| Member {
            name: (*name).into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        })
        .collect();
    mzlab_lettori::open(FileSet { members }, &Limits::sito())
}

fn pair(i: &Image) -> Box<dyn Reader> {
    let (x, b) = i.bytes();
    open(&[("slide.imzML", &x), ("slide.ibd", &b)]).unwrap_or_else(|e| panic!("{e}"))
}

fn same(i: &Image, what: &str) {
    let mut l = pair(i);
    assert_eq!(l.format().id(), "imzml", "{what}");
    assert_eq!(l.samples()[0].scansioni, i.points.len(), "{what}");
    for k in 0..i.points.len() {
        let s = l.scan(0, k).unwrap_or_else(|e| panic!("{what} {k}: {e}"));
        let it: Vec<f64> = s.intensity.iter().map(|v| f64::from(*v)).collect();
        assert_eq!((s.mz, it), (i.mz_of(k), i.intensity_of(k)), "{what} {k}");
        assert_eq!((s.level, s.polarity), (1, 1), "{what} {k}");
    }
}

#[test]
fn continuous_and_processed_give_every_pixel_its_spectrum() {
    for zlib in [false, true] {
        for groups in [false, true] {
            for base in [Image::continuous(), Image::processed()] {
                let i = Image {
                    zlib,
                    groups,
                    ..base
                };
                let what = format!("continuous {} zlib {zlib} groups {groups}", i.continuous);
                same(&i, &what);
            }
        }
    }
}

#[test]
fn every_number_type_is_read() {
    use Num::*;
    for intensity in [F32, F64, I32, I64, I8, I16, OldI32] {
        for mz in [F32, F64] {
            let i = Image {
                mz,
                intensity,
                ..Image::processed()
            };
            same(&i, &format!("{:?}", (mz as u8, intensity as u8)));
        }
    }
}

#[test]
fn the_members_can_come_in_any_order_and_case() {
    let (x, b) = Image::continuous().bytes();
    let mut l = open(&[("dir/slide.IBD", &b), ("dir/slide.imzml", &x)]).unwrap();
    assert_eq!(l.scan(0, 1).unwrap().mz.len(), 7);
}

#[test]
fn the_mzml_written_holds_the_arrays_and_no_reference_to_the_ibd() {
    let i = Image::processed();
    let out = mzml(&mut *pair(&i));
    assert_eq!(out.matches("<spectrum ").count(), 6);
    assert!(!out.contains("IMS:1000102"));
    // the place of each pixel stays with its spectrum
    assert!(
        out.contains("IMS:1000050"),
        "{}",
        &out[..out.len().min(4000)]
    );
}

/// RAW2IMZML writes the UUID as `MS:1000080`: the pair is still checked, and neither this nor the terms of the `.ibd` go into the mzML, which would break its rules.
#[test]
fn the_terms_of_the_ibd_stay_out_of_the_mzml_written() {
    let (x, b) = Image::processed().bytes();
    let x = String::from_utf8(x).unwrap();
    let odd = x.replace(
        "cvRef=\"IMS\" accession=\"IMS:1000080\"",
        "cvRef=\"MS\" accession=\"MS:1000080\"",
    );
    assert_ne!(x, odd);
    for x in [x, odd] {
        let mut l = open(&[("slide.imzML", x.as_bytes()), ("slide.ibd", &b)]).unwrap();
        let out = mzml(&mut *l);
        let content = &out[out.find("<fileContent>").unwrap()..out.find("</fileContent>").unwrap()];
        assert!(
            content.contains("MS:1000579")
                && !content.contains(":1000080")
                && !content.contains("IMS:"),
            "{content}"
        );
        let mut other = b.clone();
        other[0] ^= 1;
        let e = open(&[("slide.imzML", x.as_bytes()), ("slide.ibd", &other)])
            .err()
            .unwrap();
        assert_eq!(e.key, "err.file.imzmlOther");
    }
}

#[test]
fn an_mz_repeated_in_a_row_is_data() {
    let (x, mut b) = Image::processed().bytes();
    // the third pixel: after the UUID and two pixels of 5 and 3 points of 12 bytes, nine m/z of 8 bytes; the values 2 to 7 become the first
    let at = 16 + (5 + 3) * 12;
    let first = b[at..at + 8].to_vec();
    b[at + 8..at + 56].copy_from_slice(&first.repeat(6));
    let mut l = open(&[("s.imzML", &x), ("s.ibd", &b)]).unwrap();
    let s = l.scan(0, 2).unwrap();
    assert_eq!(s.mz.len(), 9);
    assert!(s.mz[..7].iter().all(|v| *v == s.mz[0]));
}

#[test]
fn a_cut_ibd_gives_the_pixels_it_holds_and_counts_the_others() {
    let i = Image::continuous();
    let (x, b) = i.bytes();
    // 16 of the UUID, 7 m/z, then 7 intensities a pixel: three whole pixels and a part of the fourth
    let mut l = open(&[("s.imzML", &x), ("s.ibd", &b[..16 + 28 * 4 + 9])]).unwrap();
    assert_eq!(l.samples()[0].scansioni, 3);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.declared, lost.read), (6, 3), "{lost:?}");
    assert_eq!(l.scan(0, 2).unwrap().mz.len(), 7);
}

/// A copy of the right length whose end is zeros: a pixel with no m/z but zero did not arrive. In a continuous file the m/z are at the start, and a pixel of
/// zeros is an empty one.
#[test]
fn an_ibd_whose_end_is_blank_counts_the_pixels_without_masses() {
    let i = Image::processed();
    let (x, whole) = i.bytes();
    let n = i.points.len();
    let mut b = whole.clone();
    let from = b.len() / 2;
    b[from..].fill(0);
    let mut l = open(&[("s.imzML", &x), ("s.ibd", &b)]).unwrap();
    let lost = l.losses(0).unwrap();
    assert!(
        lost.declared == n && lost.read < n && lost.read > 0,
        "{lost:?}"
    );
    for k in 0..lost.read {
        assert_eq!(l.scan(0, k).unwrap().mz, i.mz_of(k), "{k}");
    }
    assert!(!pair(&i).losses(0).unwrap().partial());
    let i = Image::continuous();
    let (x, mut b) = i.bytes();
    let from = b.len() - 28;
    b[from..].fill(0);
    let mut l = open(&[("s.imzML", &x), ("s.ibd", &b)]).unwrap();
    assert!(!l.losses(0).unwrap().partial());
}

/// The XML gives every array more values than it has: each ends where the next one starts, and the last pixel is not lost.
#[test]
fn an_array_longer_than_its_room_ends_where_the_next_starts() {
    for base in [Image::continuous(), Image::processed()] {
        for groups in [false, true] {
            let i = Image {
                too_long: 4,
                groups,
                points: vec![7; 6],
                ..base.clone()
            };
            same(&i, &format!("continuous {} groups {groups}", i.continuous));
            let mut l = pair(&i);
            assert!(!l.losses(0).unwrap().partial());
            let out = mzml(&mut *l);
            let note = "name=\"array length corrected\" value=\"7 values, the file says 11\"";
            assert_eq!(out.matches(note).count(), 6, "{}", &out[..3000]);
            // cut inside the last pixel: that one is missing, the others stay
            let (x, b) = i.bytes();
            let mut l = open(&[("s.imzML", &x), ("s.ibd", &b[..b.len() - 6])]).unwrap();
            let lost = l.losses(0).unwrap();
            assert_eq!((lost.declared, lost.read), (6, 5), "{lost:?}");
            assert_eq!(l.scan(0, 4).unwrap().mz, i.mz_of(4));
        }
    }
    assert!(!mzml(&mut *pair(&Image::processed())).contains("length corrected"));
}

#[test]
fn the_ibd_of_another_image_is_refused() {
    let (x, mut b) = Image::continuous().bytes();
    b[3] ^= 1;
    let e = open(&[("s.imzML", &x), ("s.ibd", &b)]).err().unwrap();
    assert_eq!(e.key, "err.file.imzmlOther");
    // the first bytes in the order of a Windows GUID are the same identifier
    b[3] ^= 1;
    b[..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    assert!(open(&[("s.imzML", &x), ("s.ibd", &b)]).is_ok());
}

#[test]
fn a_half_alone_names_the_pair() {
    let (x, b) = Image::continuous().bytes();
    for (name, bytes) in [("s.imzML", &x), ("s.ibd", &b)] {
        let e = open(&[(name, bytes)]).err().unwrap();
        assert_eq!(e.key, "err.file.imzmlPair", "{name}");
        assert!(e.to_string().contains(name), "{e}");
    }
}

/// The size of a pixel goes into the mzML written, in micrometres: a unit is read, a length alone is a square, an area alone is told by the size of the image.
#[test]
fn the_size_of_a_pixel_stays_in_the_mzml_written() {
    let (x, b) = Image::processed().bytes();
    let x = String::from_utf8(x).unwrap();
    let term = |acc: &str, value: &str, unit: &str| {
        format!(
            "<cvParam cvRef=\"IMS\" accession=\"IMS:{acc}\" name=\"n\" value=\"{value}\"{unit}/>"
        )
    };
    let mm = " unitCvRef=\"UO\" unitAccession=\"UO:0000016\" unitName=\"millimeter\"";
    let whole = term("1000042", "3", "") + &term("1000044", "120", "");
    let (px, py) = ("1000046", "1000047");
    for (terms, want) in [
        (
            term(px, "50", "") + &term(py, "1.25e+02", ""),
            Some(["50", "125"]),
        ),
        (
            term(px, "0.05", mm) + &term(py, "0.125", mm),
            Some(["50", "125"]),
        ),
        (term(px, "40", ""), Some(["40", "40"])),
        (whole.clone() + &term(px, "40", ""), Some(["40", "40"])),
        (whole + &term(px, "1600", ""), Some(["40", "40"])),
        (term(px, "0", "") + &term(py, "50", ""), None),
        (String::new(), None),
    ] {
        let list = format!("<scanSettingsList count=\"1\"><scanSettings id=\"s\">{terms}</scanSettings></scanSettingsList><run ");
        let file = x.replace("<run ", &list);
        let mut l = open(&[("s.imzML", file.as_bytes()), ("s.ibd", &b)]).unwrap();
        let out = mzml(&mut *l);
        let one = |n: &str| {
            let from = out.find(&format!("name=\"{n}\" value=\""))? + n.len() + 15;
            out[from..].split('"').next()
        };
        let seen = one("pixel size x (um)").zip(one("pixel size y (um)"));
        assert_eq!(seen.map(|(x, y)| [x, y]), want, "{terms}");
    }
}

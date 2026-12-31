#![cfg(feature = "shimadzu")]
//! The detectors of a Shimadzu run, alone (`.gcd`, an `.lcd` with no masses) or beside its masses. Every value is invented.
mod common;

use common::ole::ole;
use common::shimadzu::lcd2020_with;
use common::shimadzu_lss::{gcd, lcd, signals};
use common::shimadzu_pda::stream;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::readers::{Limits, Reader};

fn open(name: &str, b: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open(common::file_set(name, b), &Limits::sito()).unwrap()
}

fn traces(r: &mut dyn Reader) -> Vec<Chromatogram> {
    let all = r.chromatograms(0).unwrap().into_iter();
    all.map(|t| r.chromatogram(0, &t.id).unwrap()).collect()
}

/// Times in ms and values to the third digit.
fn points(t: &Chromatogram) -> (Vec<f64>, Vec<f64>) {
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    let time = t.time.iter().map(|m| round(m * 60_000.0));
    (
        time.collect(),
        t.intensity.iter().map(|y| round(*y)).collect(),
    )
}

#[test]
fn a_gas_chromatograph_alone() {
    let mut r = open("a.gcd", gcd());
    let all = traces(&mut *r);
    assert_eq!((all.len(), all[0].id.as_str()), (1, "FID1"));
    assert_eq!(
        (all[0].kind, all[0].unit.as_str()),
        (ChromKind::Analog, "uV")
    );
    let (time, y) = points(&all[0]);
    assert_eq!((time, y), (vec![40.0, 80.0, 120.0], vec![1.5, 20.25, -3.0]));
    assert!(r.dad_data(0).unwrap().is_none());
    assert_eq!(
        (r.losses(0).unwrap().detectors, r.index(0).unwrap().len()),
        (0, 0)
    );
}

#[test]
fn the_detectors_of_an_lc_with_and_without_masses() {
    let with = lcd2020_with(2, [signals(), common::shimadzu_pda::pda(3)].concat());
    for (b, spectra) in [(lcd(), 0), (with, 4)] {
        let mut r = open("a.lcd", b);
        assert_eq!(r.index(0).unwrap().len(), spectra);
        let all: Vec<_> = traces(&mut *r)
            .into_iter()
            .filter(|t| t.id != "TIC")
            .collect();
        let ids: Vec<_> = all.iter().map(|t| t.id.as_str()).collect();
        // the channel without data is not a trace
        assert_eq!(
            ids[1..],
            ["Detector A 254nm", "Pump A Pressure", "Oven Temperature"]
        );
        assert_eq!(r.dad_data(0).unwrap().unwrap().time_min.len(), 3);
        let of = |k: usize| (all[k].kind, all[k].unit.as_str(), points(&all[k]));
        let uv = (
            vec![500.0, 1000.0, 1500.0, 2000.0],
            vec![1.0, 250.0, -0.5, 0.0],
        );
        assert_eq!(of(1), (ChromKind::Pda, "mAU", uv));
        let bar = (vec![1000.0, 2000.0, 3000.0], vec![1.0e7, 1.01e7, 9.9e6]);
        assert_eq!(of(2), (ChromKind::Pressure, "pascal", bar));
        let oven = (vec![3000.0, 4000.0], vec![40.0, 40.1]);
        assert_eq!(of(3), (ChromKind::Analog, "°C", oven));
        assert_eq!(r.losses(0).unwrap().detectors, 0);
    }
}

#[test]
fn a_cut_signal_gives_what_it_has_and_is_counted() {
    let mut s = signals();
    let b = stream(&mut s, "Chromatogram Ch1");
    b.truncate(b.len() - 3);
    stream(&mut s, "StatusLog Ch1").truncate(9);
    let mut r = open("a.lcd", ole(&s));
    let all = traces(&mut *r);
    assert_eq!(all.last().unwrap().id, "Oven Temperature");
    assert!(all.iter().all(|t| t.id != "Pump A Pressure"));
    assert_eq!(r.losses(0).unwrap().detectors, 2);
}

/// The names are in the code page of the computer in `2D Data Item` and whole in its UTF-16 copy.
#[test]
fn names_come_from_the_utf16_list() {
    let mut s = signals();
    let list = String::from_utf8(s[0].1.clone()).unwrap();
    let wide = list.replace("Oven Temperature", "\u{67f1}\u{6e29}");
    let wide = wide.encode_utf16().flat_map(u16::to_le_bytes).collect();
    s.push(("LSS Raw Data/2D Data Item U", wide));
    let mut r = open("a.lcd", ole(&s));
    assert_eq!(traces(&mut *r).last().unwrap().id, "\u{67f1}\u{6e29}");
}

/// A cut copy of the list hides no channel: the other one is read, and the file says so.
#[test]
fn a_cut_utf16_list_hides_no_channel() {
    let ids = |b| -> Vec<String> {
        let mut r = open("a.lcd", b);
        traces(&mut *r).into_iter().map(|t| t.id).collect()
    };
    let mut s = signals();
    let whole = ids(ole(&s));
    let list = String::from_utf8(s[0].1.clone()).unwrap();
    let wide: Vec<u8> = list.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let first = list.find("</DII>").unwrap() + "</DII>".len();
    let cut = wide[..2 * list[..first].encode_utf16().count() + 40].to_vec();
    s.push(("LSS Raw Data/2D Data Item U", cut));
    assert_eq!(ids(ole(&s)), whole);
    let method = open("a.lcd", ole(&s)).method(0).unwrap();
    assert!(method.contains("lists of channels"), "{method}");
}

/// Older files write `<DII>` with no attribute and names in the code page of the computer only.
#[test]
fn channels_of_older_lists_are_read() {
    let mut s = signals();
    let mut list = String::from_utf8(s[0].1.clone()).unwrap();
    for n in 0..20 {
        list = list.replace(&format!("<DII ID=\"{n}\">"), "<DII>");
    }
    let mut bytes = list.into_bytes();
    let at = bytes
        .windows(16)
        .position(|w| w == b"Oven Temperature")
        .unwrap();
    bytes[at..at + 16].copy_from_slice(&[0x83; 16]);
    s[0].1 = bytes;
    let mut r = open("a.lcd", ole(&s));
    let ids: Vec<String> = traces(&mut *r).into_iter().map(|t| t.id).collect();
    assert!(ids.iter().any(|i| i == "channel 2"), "{ids:?}");
    assert!(ids.iter().all(|i| !i.contains('\u{fffd}')), "{ids:?}");
}

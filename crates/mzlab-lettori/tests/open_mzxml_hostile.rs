//! The module `aperti` against hostile mzXML files, and (with the private data repository, `MZLAB_DATI`) the mzXML files of msconvert against the mzML of the same raw file; the real-data
//! tests are skipped without it.
#![cfg(feature = "mzxml")]

mod common;

use common::mzxml::*;
use common::{b64, file_set, zlib};
use mzlab_core::readers::Limits;
use std::path::PathBuf;

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

fn text(o: Opz) -> String {
    String::from_utf8(mzxml(&run(), o)).unwrap()
}

#[test]
fn index_offsets_do_not_count_scans_come_from_the_pass() {
    let good = text(FLAT);
    for damage in [
        ("<offset id=\"1\">", "<offset id=\"1\">9"),
        ("<offset id=\"5\">", "<offset id=\"5\">99999"),
    ] {
        let b = good.replacen(damage.0, damage.1, 1);
        let mut l = open_mzxml(b.into_bytes());
        assert_eq!(l.samples()[0].scansioni, 5);
        assert_eq!(l.scan(0, 4).unwrap().mz.len(), 10);
    }
    let outside = good.replacen("<indexOffset>", "<indexOffset>9999999", 1);
    assert_eq!(open_mzxml(outside.into_bytes()).samples()[0].scansioni, 5);
}

#[test]
fn a_huge_peaks_count_is_an_error_without_allocating() {
    let b = text(FLAT).replacen("peaksCount=\"30\"", "peaksCount=\"4000000000\"", 1);
    assert_eq!(mzxml_error(b.into_bytes()), "error.memoryBudget");
}

#[test]
fn a_wrong_peaks_count_never_hides_points() {
    let plain = Opz {
        zlib: false,
        ..FLAT
    };
    let points = |o: Opz, count: &str| {
        let b = text(o).replacen("peaksCount=\"30\"", count, 1);
        open_mzxml(b.into_bytes())
            .scan(0, 0)
            .map(|s| s.mz.len())
            .map_err(|e| e.key)
    };
    for o in [plain, FLAT] {
        assert_eq!(points(o, "peaksCount=\"4\""), Ok(30));
        assert_eq!(points(o, ""), Ok(30));
    }
    // fewer pairs than declared: a cut text, unless the bytes are proven whole by their checksum
    assert_eq!(points(plain, "peaksCount=\"31\""), Err("err.file.xml"));
    assert_eq!(points(FLAT, "peaksCount=\"31\""), Ok(30));
}

/// The text of the first `<peaks>` of `b` replaced by what `f` makes of it.
fn with_peaks(b: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let tag = b.find("<peaks").unwrap();
    let a = tag + b[tag..].find('>').unwrap() + 1;
    let end = a + b[a..].find("</peaks>").unwrap();
    format!("{}{}{}", &b[..a], f(&b[a..end]), &b[end..]).into_bytes()
}

#[test]
fn an_empty_scan_written_as_a_pair_of_zeros_has_no_points() {
    let b = text(Opz {
        zlib: false,
        ..FLAT
    })
    .replacen("peaksCount=\"30\"", "peaksCount=\"0\"", 1);
    let zeros = with_peaks(&b, |_| b64(&[0; 16]));
    assert_eq!(open_mzxml(zeros).scan(0, 0).unwrap().mz.len(), 0);
}

#[test]
fn peaks_in_any_valid_wrapping_are_read_the_same() {
    let b = text(FLAT);
    let want = open_mzxml(b.clone().into_bytes()).scan(0, 0).unwrap();
    let half = |t: &str, m: &str| format!("{}{m}{}", &t[..8], &t[8..]);
    for (what, bytes) in [
        ("CDATA", with_peaks(&b, |t| format!("<![CDATA[{t}]]>"))),
        (
            "a comment",
            with_peaks(&b, |t| half(t, "<!-- <scan num=\"9\"> -->")),
        ),
        (
            "no padding",
            with_peaks(&b, |t| t.trim().trim_end_matches('=').to_string()),
        ),
        ("new lines", with_peaks(&b, |t| half(t, "\r\n  "))),
    ] {
        let mut l = open_mzxml(bytes);
        let s = l.scan(0, 0).unwrap();
        assert_eq!((&s.mz, &s.intensity), (&want.mz, &want.intensity), "{what}");
        assert_eq!(l.missing(0), 0, "{what}");
    }
}

#[test]
fn every_form_of_a_duration_is_a_retention_time() {
    let b = text(FLAT);
    let a = b.find("retentionTime=\"").unwrap() + 15;
    let end = a + b[a..].find('"').unwrap();
    let rt = |v: &str| {
        let b = format!("{}{v}{}", &b[..a], &b[end..]);
        open_mzxml(b.into_bytes()).index(0).unwrap()[0].rt
    };
    for (v, want) in [
        ("PT90S", 1.5),
        ("PT1M30S", 1.5),
        ("PT1H0M30.0S", 60.5),
        ("P0Y0M0DT0H1M30.0S", 1.5),
        ("P1DT0S", 1440.0),
        ("90", 1.5),
        ("-PT6S", -0.1),
    ] {
        assert!((rt(v) - want).abs() < 1e-9, "{v}: {}", rt(v));
    }
}

#[test]
fn a_broken_scan_is_an_error_of_that_scan_and_the_others_stay() {
    let b = text(FLAT);
    let n = open_mzxml(b.clone().into_bytes()).index(0).unwrap().len();
    let first = b.find("<scan").unwrap();
    let put = |anchor: &str, by: &str| {
        let at = first + b[first..].find(anchor).unwrap();
        format!("{}{by}{}", &b[..at], &b[at + anchor.len()..]).into_bytes()
    };
    for (what, bytes) in [
        ("lost quote", put("msLevel=\"", "msLevel=")),
        ("level", put("msLevel=\"1", "msLevel=\"1x")),
        ("time", put("retentionTime=\"PT", "retentionTime=\"PX")),
        ("cut tag", put(" peaksCount=\"30\"", " peaksC<peaks")),
        ("no end of the peaks", put("</peaks>", "")),
        ("no peaks", put("<peaks ", "<peakks ")),
    ] {
        let mut l = open_mzxml(bytes);
        assert_eq!(l.index(0).unwrap().len(), n, "{what}");
        assert!(l.chromatogram(0, "TIC").is_ok(), "{what}");
        let e = l.scan(0, 0).unwrap_err();
        assert!(e.key.starts_with("err.file."), "{what}: {}", e.key);
        assert!((1..n).all(|k| l.scan(0, k).is_ok()), "{what}");
    }
    // a scan whose own tag is lost never lends its peaks to the one before it
    let second = first + 5 + b[first + 5..].find("<scan").unwrap();
    let lost = format!("{}<sc#n{}", &b[..second], &b[second + 5..]);
    let mut l = open_mzxml(lost.into_bytes());
    assert_eq!(l.index(0).unwrap().len(), n - 1);
    assert!(l.scan(0, 0).is_err());
    assert!(l.missing(0) > 0);
}

#[test]
fn a_scan_that_does_not_decode_leaves_the_chromatograms() {
    // the file says no TIC: it is summed from the peaks, and one scan has none
    let b = text(FLAT)
        .replace(" totIonCurrent=", " total=")
        .replace(" basePeakIntensity=", " base=");
    let whole = open_mzxml(b.clone().into_bytes())
        .chromatogram(0, "TIC")
        .unwrap();
    assert!(whole.intensity[0] > 0.0);
    let bad = with_peaks(&b, |t| format!("!{t}"));
    let t = open_mzxml(bad).chromatogram(0, "TIC").unwrap();
    assert_eq!(t.intensity[0], 0.0);
    assert_eq!(t.intensity[1..], whole.intensity[1..]);
}

#[test]
fn a_zlib_inflating_past_the_declared_size_is_an_error() {
    let b = text(FLAT);
    let da = b.find("compressedLen=\"").unwrap();
    let a = da + b[da..].find('>').unwrap() + 1;
    let fine = a + b[a..].find("</peaks>").unwrap();
    let with = |peaks: &str| format!("{}{}{}", &b[..a], peaks, &b[fine..]);
    let bomb = with(&b64(&zlib(&vec![0u8; 8 << 20])));
    let count = bomb.find("peaksCount=\"").unwrap();
    let end = count + bomb[count + 12..].find('"').unwrap() + 13;
    // a scan that declares no points, or says nothing, still inflates no further than its fixed limit: the size, not damage
    for declared in ["peaksCount=\"0\"", ""] {
        let b = format!("{}{}{}", &bomb[..count], declared, &bomb[end..]);
        assert_eq!(
            mzxml_error(b.into_bytes()),
            "error.fixedLimit",
            "{declared:?}"
        );
    }
    assert_eq!(mzxml_error(bomb.into_bytes()), "error.fixedLimit");
    let mut broken = zlib(&vec![7u8; 4096]);
    broken.truncate(broken.len() / 2);
    assert_eq!(
        mzxml_error(with(&b64(&broken)).into_bytes()),
        "err.file.zlib"
    );
}

#[test]
fn broken_base64_unknown_precision_and_truncated_data_are_keyed_errors() {
    let b = text(Opz {
        zlib: false,
        index: false,
        ..FLAT
    });
    let da = b.find("compressedLen=\"0\">").unwrap() + 18;
    let route = format!("{}!!!{}", &b[..da], &b[da + 3..]);
    assert_eq!(mzxml_error(route.into_bytes()), "err.file.base64");
    let odd = b.replacen("precision=\"64\"", "precision=\"16\"", 1);
    assert_eq!(mzxml_error(odd.into_bytes()), "err.file.xml");
    let order = b.replacen("contentType=\"m/z-int\"", "contentType=\"int-m/z\"", 1);
    assert_eq!(mzxml_error(order.into_bytes()), "err.file.xml");
    // truncated in the middle of the peaks: an error or a short scan, never a panic
    let cut = b[..da + 100].to_string();
    let r = mzxml_error(cut.into_bytes());
    assert!(r == "ok" || r.starts_with("err."), "{r}");
}

/// MSConvert writes a scan with no peaks as one empty tag that still says `zlib`: a sound scan, unlike a text that is gone from a scan with peaks.
#[test]
fn an_empty_tag_is_a_scan_without_peaks_and_an_error_where_peaks_are_declared() {
    let mut scans = run();
    scans[2].mz.clear();
    scans[2].it.clear();
    let whole = String::from_utf8(mzxml(&scans, FLAT)).unwrap();
    let with_empty_tag = |k: usize| {
        let at = whole.match_indices("<peaks ").nth(k).unwrap().0;
        let end = at + whole[at..].find("</peaks>").unwrap() + "</peaks>".len();
        let tag = "<peaks xsi:nil=\"true\" compressionType=\"zlib\" compressedLen=\"0\" precision=\"64\" byteOrder=\"network\" contentType=\"m/z-int\" />";
        format!("{}{tag}{}", &whole[..at], &whole[end..]).into_bytes()
    };
    let mut l = open_mzxml(with_empty_tag(2));
    assert_eq!(l.scan(0, 2).unwrap().mz.len(), 0);
    assert!(!l.losses(0).unwrap().partial());
    assert!(open_mzxml(with_empty_tag(1)).scan(0, 1).is_err());
}

#[test]
fn deep_nesting_is_a_keyed_error() {
    let mut b = String::from(HEADER);
    for k in 0..400 {
        b += &format!(
            "<scan num=\"{}\" msLevel=\"1\" retentionTime=\"PT1S\">",
            k + 1
        );
    }
    b += &"</scan>".repeat(400);
    b += "</msRun></mzXML>";
    assert_eq!(mzxml_error(b.into_bytes()), "err.dam.unreadable");
}

#[test]
fn without_scans_or_with_another_xml_does_not_open() {
    let empty = format!("{}</msRun></mzXML>", HEAD_WITHOUT_SCAN());
    // whole with nothing in it: an MRM run, not a copy to make again; the same file cut is one
    assert_eq!(
        mzxml_error(empty.clone().into_bytes()),
        "err.file.mzxmlNoScans"
    );
    let cut = empty.replace("</mzXML>", "");
    assert_eq!(mzxml_error(cut.into_bytes()), "err.file.xml");
    // named .mzXML but not one: a cut or damaged copy, said with its name and size; an empty one is told apart
    let r = mzlab_lettori::open(file_set("x.mzXML", b"<altro/>".to_vec()), &Limits::sito());
    let e = r.err().unwrap();
    assert_eq!((e.key, e.params.len()), ("err.file.notThisFormat", 3));
    let r = mzlab_lettori::open(file_set("x.mzXML", Vec::new()), &Limits::sito());
    assert_eq!(r.err().map(|e| e.key), Some("err.file.empty"));
}

#[allow(non_snake_case)]
fn HEAD_WITHOUT_SCAN() -> &'static str {
    HEADER
}

#[test]
fn no_file_length_panics_the_reader() {
    let b = mzxml(&run(), Opz { a64: false, ..FLAT });
    for n in (0..b.len()).step_by(97) {
        let _ = mzxml_error(b[..n].to_vec());
    }
}

/// A run of `n` MS1 scans whose `scanCount` says `dichiarate` (`None`: no attribute).
fn long(n: u32, declared: Option<u32>, o: Opz) -> Vec<u8> {
    let v: Vec<Sc> = (1..=n)
        .map(|k| sc(k, 1, 6.0 + k as f64, 30, None))
        .collect();
    let count = declared.map_or(String::new(), |d| format!("scanCount=\"{d}\" "));
    let t = String::from_utf8(mzxml(&v, o)).unwrap();
    t.replacen("scanCount=\"5\" ", &count, 1).into_bytes()
}

/// The scans a damaged copy still gives: each is the same as in the whole file, and with `mancanti` they make up the run.
fn intact_part(whole: &[u8], broken: Vec<u8>, n: usize) -> usize {
    let mut everything = open_mzxml(whole.to_vec());
    let mut l = open_mzxml(broken);
    let rows = l.index(0).unwrap().to_vec();
    assert!(rows.len() < n, "a damaged copy reads fewer scans");
    for (k, r) in rows.iter().enumerate() {
        let j = everything
            .index(0)
            .unwrap()
            .iter()
            .position(|v| v.id == r.id)
            .unwrap();
        let (a, b) = (l.scan(0, k).unwrap(), everything.scan(0, j).unwrap());
        assert_eq!((a.mz, a.intensity), (b.mz, b.intensity), "scan {}", r.id);
    }
    let m = l.missing(0);
    assert!(m > 0, "the scans a damaged copy lacks are counted");
    rows.len() + m
}

#[test]
fn a_cut_or_zeroed_copy_says_how_many_scans_are_missing() {
    let n = 40;
    for o in [
        FLAT,
        Opz {
            index: false,
            zlib: false,
            ..FLAT
        },
    ] {
        let b = long(n, Some(n), o);
        assert_eq!(
            open_mzxml(b.clone()).missing(0),
            0,
            "the whole file lacks nothing"
        );
        for f in [0.5, 0.1] {
            let cut = b[..(b.len() as f64 * f) as usize].to_vec();
            assert_eq!(intact_part(&b, cut, n as usize), n as usize, "cut at {f}");
        }
        // a block of zeros: `scanCount` (or the index after the run) still says how many
        let mut z = b.clone();
        let l = z.len();
        z[l / 3..l / 2].fill(0);
        assert_eq!(intact_part(&b, z, n as usize), n as usize, "zeros");
    }
    // nothing declared: the scan the cut falls in is left out and counted
    let b = long(
        n,
        None,
        Opz {
            index: false,
            ..FLAT
        },
    );
    let da = String::from_utf8_lossy(&b).rfind("<peaks").unwrap();
    assert_eq!(
        intact_part(&b, b[..da + 40].to_vec(), n as usize),
        n as usize
    );
}

// ---- real files (private data repository) ----

/// The pairs (mzXML, mzML of the same raw file) of `dati/formati/aperti/mzXML/`.
fn pairs() -> Vec<(PathBuf, PathBuf)> {
    let Some(d) = dati_percorsi::path("dati/formati/aperti/mzXML") else {
        eprintln!("SKIP open_mzxml: no data repository (MZLAB_DATI)");
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("mzxml"))
        {
            let m = ["mzML", "mzml"]
                .iter()
                .map(|x| p.with_extension(x))
                .find(|m| m.exists());
            out.extend(m.map(|m| (p.clone(), m)));
        }
    }
    out
}

fn mzml_spectra(m: &PathBuf) -> Vec<mzlab_core::mzml::Spectrum> {
    let mut v = Vec::new();
    let f = std::fs::File::open(m).unwrap();
    mzlab_core::mzml::parse(std::io::BufReader::new(f), |it| {
        if let mzlab_core::mzml::Item::Spectrum(s) = it {
            v.push(s);
        }
    })
    .unwrap();
    v
}

/// The mzXML of msconvert and its mzML: the same scans, m/z within 1e-6, intensities within 1e-6 (relative), the same RT, level, precursor and polarity.
#[test]
fn every_real_mzxml_says_what_its_mzml_says() {
    for (x, m) in pairs() {
        let name = x.file_name().unwrap().to_string_lossy().into_owned();
        let mut l = open_mzxml(std::fs::read(&x).unwrap());
        let reference = mzml_spectra(&m);
        assert_eq!(l.samples()[0].scansioni, reference.len(), "{name}");
        for (k, r) in reference.iter().enumerate() {
            let s = l.scan(0, k).unwrap();
            assert_eq!(
                (s.level, s.polarity),
                (r.level, r.polarity),
                "{name} scan {k}"
            );
            assert!(
                (s.rt - r.rt).abs() < 1e-4,
                "{name} scan {k} rt {} {}",
                s.rt,
                r.rt
            );
            assert_eq!(
                s.precursor.is_some(),
                r.precursor.is_some(),
                "{name} scan {k}"
            );
            if let (Some(a), Some(b)) = (s.precursor, r.precursor) {
                assert!((a - b).abs() < 1e-4, "{name} scan {k} precursor");
            }
            assert_eq!(s.mz.len(), r.mz.len(), "{name} scan {k}");
            for i in 0..s.mz.len() {
                assert!(
                    (s.mz[i] - r.mz[i]).abs() <= 1e-6 * r.mz[i].max(1.0),
                    "{name} scan {k} mz {i}"
                );
                let (a, b) = (s.intensity_f64(i), r.intensity_f64(i));
                assert!(
                    (a - b).abs() <= 1e-6 * b.abs().max(1.0),
                    "{name} scan {k} int {i}"
                );
            }
        }
    }
}

/// Every real mzXML of the data repository (no mzML beside it): scans counted, peaks sorted and finite, the header read.
#[test]
fn real_mzxmls_open_and_the_counts_match() {
    let Some(d) = dati_percorsi::path("dati/formati/aperti/mzXML") else {
        eprintln!("SKIP open_mzxml: no data repository (MZLAB_DATI)");
        return;
    };
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if !p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("mzxml"))
        {
            continue;
        }
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let mut l = open_mzxml(std::fs::read(&p).unwrap());
        let n = l.samples()[0].scansioni;
        assert!(n > 0, "{name}");
        let expected = [("PXD070375", 1096), ("PXD005665", 5344)];
        if let Some((_, v)) = expected.iter().find(|(k, _)| name.starts_with(k)) {
            assert_eq!(n, *v, "{name}");
        }
        let tic: Vec<f64> = l.index(0).unwrap().iter().map(|v| v.tic).collect();
        for k in (0..n).step_by((n / 20).max(1)) {
            let s = l.scan(0, k).unwrap();
            assert!(s.mz.windows(2).all(|w| w[0] <= w[1]), "{name} scan {k}");
            assert!(
                (0..s.mz.len()).all(|i| s.intensity_f64(i).is_finite() && s.mz[i] > 0.0),
                "{name} scan {k}"
            );
            assert!(tic[k].is_finite() && tic[k] >= 0.0, "{name} scan {k} tic");
        }
        assert!(l.method(0).unwrap().contains("\"mzxml\""), "{name}");
    }
}

#[test]
fn a_peaks_attribute_it_cannot_read_is_named_in_the_error() {
    let b = text(Opz {
        zlib: false,
        index: false,
        ..FLAT
    });
    let odd = b.replacen("precision=\"64\"", "precision=\"16\"", 1);
    let mut l = mzlab_lettori::open(
        file_set("campione.mzXML", odd.into_bytes()),
        &Limits::sito(),
    )
    .unwrap();
    let e = l.scan(0, 0).err().unwrap();
    let d = e.params.iter().find(|(k, _)| *k == "detail").unwrap();
    assert_eq!(d.1, "unsupported <peaks> precision");
}

//! Extra per-peak arrays of an mzML (charge `MS:1000516`, signal-to-noise `MS:1000517`, a named non-standard array `MS:1000786`): the reader delivers them
//! as `Item::Extra` before their spectrum, only when they have one value per peak. Files built here.

use mzlab_core::mzml::{self, Item};

fn b64(vals: &[f64]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn array(acc: &str, name: &str, vals: &[f64]) -> String {
    format!("<binaryDataArray encodedLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{name}\"/><binary>{}</binary></binaryDataArray>", vals.len() * 12, b64(vals))
}

/// A spectrum with 3 peaks; `scan_cv` goes in its `<scan>`, `extra` after the m/z and intensity arrays.
fn spectrum(i: usize, rt: f64, scan_cv: &str, extra: &str) -> String {
    format!(
        "<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"3\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/><cvParam cvRef=\"MS\" accession=\"MS:1000285\" name=\"total ion current\" value=\"30\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{rt}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/>{scan_cv}</scan></scanList><binaryDataArrayList count=\"3\">{}{}{extra}</binaryDataArrayList></spectrum>",
        i + 1,
        array("MS:1000514", "m/z array", &[100.0, 200.0, 300.0]),
        array("MS:1000515", "intensity array", &[10.0, 20.0, 30.0]),
    )
}

fn mzml(spectra: &[String]) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><cvList count=\"1\"><cv id=\"MS\" fullName=\"PSI-MS\" version=\"4.1.0\" URI=\"x\"/></cvList><run id=\"r\"><spectrumList count=\"{}\" defaultDataProcessingRef=\"d\">{}</spectrumList></run></mzML>",
        spectra.len(),
        spectra.concat()
    )
    .into_bytes()
}

fn named(name: &str, vals: &[f64]) -> String {
    array("MS:1000786", "non-standard data array", vals).replace(
        "name=\"non-standard data array\"/>",
        &format!("name=\"non-standard data array\" value=\"{name}\"/>"),
    )
}

fn extras(arrays: &str) -> Vec<mzml::Extra> {
    let bytes = mzml(&[spectrum(0, 1.0, "", arrays)]);
    let mut out = Vec::new();
    mzml::parse(&bytes[..], |it| {
        if let Item::Extra(e) = it {
            out.push(e);
        }
    })
    .unwrap();
    out
}

#[test]
fn charge_snr_and_a_named_array_are_kept_with_their_names() {
    let a = format!(
        "{}{}{}",
        array("MS:1000516", "charge array", &[1.0, 2.0, 3.0]),
        array("MS:1000517", "signal to noise array", &[5.5, 6.5, 7.5]),
        named("flags", &[0.0, 1.0, 0.0])
    );
    let e = extras(&a);
    assert_eq!(e.len(), 3);
    assert_eq!(
        (e[0].cv.as_str(), e[0].name.as_str()),
        ("MS:1000516", "charge array")
    );
    assert_eq!(e[0].values, [1.0, 2.0, 3.0]);
    assert_eq!(e[1].values, [5.5, 6.5, 7.5]);
    assert_eq!(
        (e[2].cv.as_str(), e[2].name.as_str()),
        ("MS:1000786", "flags")
    );
}

#[test]
fn an_array_with_the_wrong_number_of_values_is_left_out() {
    let e = extras(&array("MS:1000517", "signal to noise array", &[1.0, 2.0]));
    assert!(e.is_empty());
}

#[test]
fn a_file_without_extra_arrays_gives_none() {
    assert!(extras("").is_empty());
}

#[test]
fn a_non_finite_extra_value_drops_its_peak_everywhere() {
    let bytes = mzml(&[spectrum(
        0,
        1.0,
        "",
        &array("MS:1000517", "signal to noise array", &[1.0, f64::NAN, 3.0]),
    )]);
    let (mut peaks, mut e) = (0, Vec::new());
    mzml::parse(&bytes[..], |it| match it {
        Item::Spectrum(s) => peaks = s.mz.len(),
        Item::Extra(x) => e.push(x),
        _ => {}
    })
    .unwrap();
    assert_eq!(peaks, 2);
    assert_eq!(e[0].values, [1.0, 3.0]);
}

#[test]
fn only_the_first_sixteen_extra_arrays_of_a_spectrum_are_kept() {
    let many: String = (0..20)
        .map(|i| named(&format!("n{i}"), &[1.0, 2.0, 3.0]))
        .collect();
    assert_eq!(extras(&many).len(), 16);
}

#[test]
fn short_arrays_do_not_use_up_the_slots_of_a_matching_one() {
    let mut a: String = (0..20)
        .map(|i| named(&format!("s{i}"), &[1.0, 2.0]))
        .collect();
    a.push_str(&array("MS:1000516", "charge array", &[1.0, 2.0, 3.0]));
    assert_eq!(extras(&a).len(), 1);
}

#[test]
fn an_extra_term_before_the_mz_term_does_not_change_the_primary_role() {
    let sp = spectrum(0, 1.0, "", "").replacen(
        "<cvParam cvRef=\"MS\" accession=\"MS:1000514\"",
        "<cvParam cvRef=\"MS\" accession=\"MS:1000516\" name=\"charge array\"/><cvParam cvRef=\"MS\" accession=\"MS:1000514\"",
        1,
    );
    let bytes = mzml(&[sp]);
    let mut peaks = 0;
    mzml::parse(&bytes[..], |it| {
        if let Item::Spectrum(s) = it {
            peaks = s.mz.len();
        }
    })
    .unwrap();
    assert_eq!(peaks, 3);
}

#[test]
fn an_extra_array_without_a_number_type_is_left_out() {
    let a = array("MS:1000516", "charge array", &[1.0, 2.0, 3.0]).replace(
        "<cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/>",
        "",
    );
    assert!(extras(&a).is_empty());
}

#[test]
fn the_writer_puts_the_extra_arrays_back_and_the_reader_finds_them() {
    use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
    let src = mzml(&[spectrum(
        0,
        1.0,
        "",
        &format!(
            "{}{}",
            array("MS:1000516", "charge array", &[1.0, 2.0, 3.0]),
            named("a<b", &[0.5, 0.25, 0.125])
        ),
    )]);
    let (mut spec, mut arrays) = (None, Vec::new());
    mzml::parse(&src[..], |it| match it {
        Item::Spectrum(s) => spec = Some(s),
        Item::Extra(e) => arrays.push(e),
        _ => {}
    })
    .unwrap();
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(1).unwrap();
    // an array of the wrong length is not written
    arrays.push(mzml::Extra {
        index: 0,
        cv: "MS:1000517".into(),
        name: "signal to noise array".into(),
        values: vec![1.0],
    });
    w.spectrum_with(
        spec.as_ref().unwrap(),
        &SpectrumExtra {
            arrays: arrays.clone(),
            ..SpectrumExtra::default()
        },
    )
    .unwrap();
    w.close_spectra().unwrap();
    let out = w.finish().unwrap();
    let text = String::from_utf8(out.clone()).unwrap();
    assert!(text.contains("<binaryDataArrayList count=\"4\">"));
    let mut back = Vec::new();
    mzml::parse(&out[..], |it| {
        if let Item::Extra(e) = it {
            back.push(e);
        }
    })
    .unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(
        (back[0].cv.as_str(), back[0].values.clone()),
        ("MS:1000516", vec![1.0, 2.0, 3.0])
    );
    assert_eq!(
        (back[1].name.as_str(), back[1].values.clone()),
        ("a<b", vec![0.5, 0.25, 0.125])
    );
    // the charges are 32-bit integers, as other programs write them; the named array keeps its floats
    let types: Vec<bool> = text
        .split("<binaryDataArray ")
        .skip(3)
        .map(|a| a.contains("MS:1000519") && !a.contains("MS:1000523"))
        .collect();
    assert_eq!(types, [true, false]);
}

/// Charges go as 32-bit integers, negative and zero too; an array one of whose values would change stays in floats, so nothing is lost.
#[test]
fn charges_are_integers_only_when_every_value_is_one() {
    use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
    for (values, integer) in [
        (vec![1.0, 0.0, -2.0], true),
        (vec![1.0, 2.5, 3.0], false),
        (vec![1.0, 5e9, 3.0], false),
    ] {
        let sp = mzlab_core::mzml::Spectrum {
            index: 0,
            id: "scan=1".into(),
            level: 1,
            polarity: 1,
            mz: vec![100.0, 200.0, 300.0],
            intensity: vec![1.0, 2.0, 3.0],
            ..Default::default()
        };
        let extra = SpectrumExtra {
            arrays: vec![mzml::Extra {
                index: 0,
                cv: "MS:1000516".into(),
                name: "charge array".into(),
                values: values.clone(),
            }],
            ..SpectrumExtra::default()
        };
        let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
        w.open_spectra(1).unwrap();
        w.spectrum_with(&sp, &extra).unwrap();
        w.close_spectra().unwrap();
        let out = w.finish().unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert_eq!(text.contains("MS:1000519"), integer, "{values:?}");
        let mut back = Vec::new();
        mzml::parse(&out[..], |it| {
            if let Item::Extra(e) = it {
                back.push(e.values);
            }
        })
        .unwrap();
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(back.len(), 1);
        assert_eq!(bits(&back[0]), bits(&values));
    }
}

use super::*;
use crate::mzmlwrite::{Encoding, Options, SpectrumExtra};

fn added() -> Spectrum {
    Spectrum {
        id: "frame=1".into(),
        level: 1,
        mz: vec![100.5, 200.25],
        intensity: vec![30.0, 5.0],
        ..Spectrum::default()
    }
}

fn frame() -> Frame {
    Frame {
        mz: vec![100.5, 100.5, 200.25],
        intensity: vec![10.0, 20.0, 5.0],
        mobility: vec![1.25, 1.5, 0.75],
    }
}

fn written(sp: &Spectrum, frame: Frame) -> String {
    let extra = SpectrumExtra {
        frame: Some(frame),
        ..SpectrumExtra::default()
    };
    let mut s = String::new();
    Encoding::new(Options::default())
        .spettro(0, sp, &extra, &mut s)
        .unwrap();
    s
}

#[test]
fn the_mzml_holds_the_points_of_the_frame_and_their_mobility() {
    let text = written(&added(), frame());
    assert!(text.contains("defaultArrayLength=\"3\""), "{text}");
    assert!(text.contains("<binaryDataArrayList count=\"3\">"));
    assert!(text.contains("accession=\"MS:1003008\" name=\"raw inverse reduced ion mobility array\" value=\"\" unitCvRef=\"MS\" unitAccession=\"MS:1002814\" unitName=\"volt-second per square centimeter\""));
    // the totals are those of the spectrum the engine shows: the base peak is an m/z, not one step of the ramp
    assert!(text.contains("name=\"base peak intensity\" value=\"30\""));
    assert!(text.contains("name=\"total ion current\" value=\"35\""));
    let mut seen = (0, None);
    crate::mzml::parse_one(text.as_bytes(), |it| match it {
        crate::mzml::Item::Spectrum(s) => seen.0 = s.mz.len(),
        crate::mzml::Item::Mobility(m) => seen.1 = m.values.map(|v| (v, m.unit)),
        _ => {}
    })
    .unwrap();
    assert_eq!(seen, (3, Some((vec![1.25, 1.5, 0.75], "k0"))));
}

#[test]
fn a_frame_that_is_not_the_one_of_the_spectrum_is_not_written() {
    let mut filtered = added();
    filtered.mz.pop();
    filtered.intensity.pop();
    let mut scaled = added();
    scaled.intensity[0] = 29.0;
    let mut short = frame();
    short.mobility.pop();
    for (sp, f) in [(filtered, frame()), (scaled, frame()), (added(), short)] {
        let text = written(&sp, f);
        assert!(text.contains(&format!("defaultArrayLength=\"{}\"", sp.mz.len())));
        assert!(!text.contains("MS:1003008"));
    }
}

#[test]
fn wide_intensities_are_compared_at_full_width() {
    let big = 16_777_217.0;
    let sp = Spectrum {
        mz: vec![100.0],
        intensity: vec![big as f32],
        wide: Some(vec![big]),
        ..Spectrum::default()
    };
    let f = Frame {
        mz: vec![100.0, 100.0],
        intensity: vec![16_777_216.0, 1.0],
        mobility: vec![1.0, 0.9],
    };
    assert!(f.belongs(&sp));
}

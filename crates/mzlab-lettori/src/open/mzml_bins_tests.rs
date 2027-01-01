//! Drift bins of one frame read as one scan. Invented values.
use super::*;

fn spectrum(k: usize, level: u8, time: &str, drift: Option<&str>, target: Option<&str>) -> String {
    let cv = |a: &str, v: &str| format!("<cvParam accession=\"{a}\" value=\"{v}\"/>");
    let drift = drift.map_or(String::new(), |d| cv("MS:1002476", d));
    let window = target.map_or(String::new(), |t| cv("MS:1000827", t));
    format!(
        "<spectrum index=\"{k}\" id=\"function=1 process=0 scan={}\">{}{}{drift}{window}<binaryDataArrayList/></spectrum>\n",
        k + 1,
        cv("MS:1000511", &level.to_string()),
        cv("MS:1000016", time),
    )
}

#[test]
fn two_bins_of_one_frame_are_told_in_the_head() {
    let bins = spectrum(0, 1, "1.5", Some("2.0"), None) + &spectrum(1, 1, "1.5", Some("2.2"), None);
    assert!(in_head(&bins));
    // one scan per time, a level each, two precursors of one frame: none of them is split
    let times =
        spectrum(0, 1, "1.5", Some("2.0"), None) + &spectrum(5, 1, "1.6", Some("2.2"), None);
    let levels =
        spectrum(0, 1, "1.5", Some("2.0"), None) + &spectrum(5, 2, "1.5", Some("2.2"), None);
    let ions = spectrum(0, 2, "1.5", Some("2.0"), Some("300"))
        + &spectrum(5, 2, "1.5", Some("2.2"), Some("400"));
    for text in [times, levels, ions] {
        assert!(!in_head(&text), "{text}");
    }
    // without a drift time only the next spectrum of a Waters block is a part of the scan
    let block = spectrum(0, 1, "1.5", None, None) + &spectrum(1, 1, "1.5", None, None);
    assert!(in_head(&block));
    assert!(!in_head(&block.replace(
        "function=1 process=0 scan=2",
        "function=2 process=0 scan=2"
    )));
    // an unfinished spectrum does not count
    assert!(!in_head(&bins[..bins.len() - 20]));
}

#[test]
fn the_bins_of_a_scan_add_up_and_keep_their_drift() {
    let of = |mz: &[f64], y: &[f32]| Spectrum {
        mz: mz.to_vec(),
        intensity: y.to_vec(),
        ..Default::default()
    };
    let mut points = Points::default();
    points.add(&of(&[100.0, 300.0], &[1.0, 2.0]), Some((2.0, "ms")));
    points.add(&of(&[], &[]), Some((2.1, "ms")));
    points.add(&of(&[200.0, 300.0], &[4.0, 8.0]), Some((2.2, "ms")));
    let mut s = Spectrum::default();
    let frame = points.into_scan(&mut s).unwrap();
    assert_eq!(s.mz, [100.0, 200.0, 300.0]);
    assert_eq!(s.intensity, [1.0, 4.0, 10.0]);
    assert_eq!(frame.mz, [100.0, 200.0, 300.0, 300.0]);
    assert_eq!(frame.mobility.wide(), [2.0, 2.2, 2.0, 2.2]);
}

#[test]
fn the_head_is_read_in_any_order_of_the_attributes() {
    let bins = spectrum(0, 1, "1.5", Some("2.0"), None) + &spectrum(1, 1, "1.5", Some("2.2"), None);
    let value_first = |t: &str| {
        t.split("<cvParam ")
            .map(|p| match p.split_once("\" value=\"") {
                Some((acc, rest)) if acc.starts_with("accession=\"") => {
                    let (v, after) = rest.split_once('"').unwrap();
                    format!("value=\"{v}\" {acc}\"{after}")
                }
                _ => p.to_string(),
            })
            .collect::<Vec<_>>()
            .join("<cvParam ")
    };
    let first = value_first(&bins);
    assert!(first.contains("value=\"1.5\" accession=\"MS:1000016\""));
    for text in [
        first.clone(),
        first.replace('"', "'"),
        first.replace("=\"", " = \""),
        bins.replace(" value=", "\n\tvalue =\n"),
    ] {
        assert!(in_head(&text), "{text}");
    }
    // and a time of its own is seen in any order too
    let times =
        spectrum(0, 1, "1.5", Some("2.0"), None) + &spectrum(5, 1, "1.6", Some("2.2"), None);
    assert!(!in_head(&value_first(&times)));
}

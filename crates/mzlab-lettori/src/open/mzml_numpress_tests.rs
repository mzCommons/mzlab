//! The closing tag at the end of an mzML tells a whole file from one cut short (whose TIC is rebuilt from the index).
use super::*;

#[test]
fn a_file_is_whole_when_its_root_closes() {
    let check = |s: &str| {
        let mut b = s.as_bytes().to_vec();
        let n = b.len() as u64;
        !cut_mzml(&mut b, n).unwrap()
    };
    assert!(check("<indexedmzML><mzML></mzML></indexedmzML>"));
    assert!(check(&format!("<mzML>{}</mzML>", " ".repeat(200))));
    // a hand-written example of the PSI ends with a comment
    assert!(check("<mzML></mzML>\n<!-- changes: 1 > 0 -->\n"));
    assert!(!check("<indexedmzML><mzML><run>"));
    assert!(!check("<indexedmzML><mzML></mzML><indexList>"));
    assert!(!check("<mzML></mzM"));
}

/// msconvert states the energy of most makers in the terms alone: the channels and the mzML written from this reader take it from the id.
#[test]
fn a_transition_keeps_the_energy_its_terms_state() {
    let array = |term: &str| {
        format!("<binaryDataArray encodedLength=\"12\"><cvParam accession=\"MS:1000523\"/><cvParam accession=\"MS:1000576\"/><cvParam accession=\"{term}\"/><binary>AAAAAAAA8D8=</binary></binaryDataArray>")
    };
    let text = format!(
        "<mzML><run id=\"r\"><chromatogramList count=\"1\"><chromatogram index=\"0\" id=\"SRM SIC 300.1,150.2\" defaultArrayLength=\"1\"><cvParam accession=\"MS:1001473\"/><precursor><activation><cvParam accession=\"MS:1000045\" name=\"collision energy\" value=\"25\"/></activation></precursor><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram></chromatogramList></run></mzML>",
        array("MS:1000595"),
        array("MS:1000515")
    );
    let n = text.len() as u64;
    let data = Box::new(text.into_bytes());
    let mut r = open_data("r.mzML".into(), data, n, &Limits::default(), None).unwrap();
    let id = r.chromatograms(0).unwrap()[0].id.clone();
    assert_eq!(mzlab_core::mzmlhead::srm_id(&id).2, Some(25.0));
    let t = r.chromatogram(0, &id).unwrap();
    assert_eq!(
        (t.q1, t.q3, t.intensity),
        (Some(300.1), Some(150.2), vec![1.0])
    );
}

/// One spectrum per drift bin: the bins of a frame and window are one scan, and the MS2 bins outside every window are not scans of their own.
#[test]
fn the_drift_bins_of_a_frame_are_one_scan() {
    let array = |term: &str, b64: &str| {
        format!("<binaryDataArray encodedLength=\"12\"><cvParam accession=\"MS:1000523\"/><cvParam accession=\"MS:1000576\"/><cvParam accession=\"{term}\"/><binary>{b64}</binary></binaryDataArray>")
    };
    let arrays = array("MS:1000514", "AAAAAAAAWUA=") + &array("MS:1000515", "AAAAAAAA8D8=");
    let cv = |a: &str, v: &str| format!("<cvParam accession=\"{a}\" value=\"{v}\"/>");
    let spectrum = |k: usize, level: &str, time: &str, window: Option<&str>| {
        let precursor = window.map_or(String::new(), |w| {
            format!(
                "<precursorList count=\"1\"><precursor><isolationWindow>{}{}{}</isolationWindow></precursor></precursorList>",
                cv("MS:1000827", w),
                cv("MS:1000828", "1.5"),
                cv("MS:1000829", "1.5")
            )
        });
        format!(
            "<spectrum index=\"{k}\" id=\"frame=1 scan={}\" defaultArrayLength=\"1\">{}{}<scanList count=\"1\"><scan>{}{}</scan></scanList>{precursor}<binaryDataArrayList count=\"2\">{arrays}</binaryDataArrayList></spectrum>",
            k + 1,
            cv("MS:1000511", level),
            cv("MS:1000285", "60"),
            cv("MS:1000016", time),
            cv("MS:1002476", &format!("{}", 2 + k)),
        )
    };
    let spectra = [
        ("1", "1.5", None),
        ("1", "1.5", None),
        ("2", "1.6", None),
        ("2", "1.6", Some("300")),
        ("2", "1.6", Some("300")),
        ("2", "1.6", None),
        ("2", "1.6", Some("400")),
    ];
    let list: String = spectra
        .iter()
        .enumerate()
        .map(|(k, &(level, time, window))| spectrum(k, level, time, window))
        .collect();
    let text =
        format!("<mzML><run id=\"r\"><spectrumList count=\"7\">{list}</spectrumList></run></mzML>");
    assert!(mzml_bins::in_head(&text));
    let n = text.len() as u64;
    let data = Box::new(text.into_bytes());
    let mut r = open_data("r.mzML".into(), data, n, &Limits::default(), None).unwrap();
    let index = r.index(0).unwrap();
    let got: Vec<_> = index
        .iter()
        .map(|e| (e.livello, e.precursore, e.tic))
        .collect();
    assert_eq!(
        got,
        [
            (1, None, 60.0),
            (2, Some(300.0), 60.0),
            (2, Some(400.0), 60.0)
        ]
    );
    let sums: Vec<_> = (0..3).map(|k| r.scan(0, k).unwrap().intensity).collect();
    assert_eq!(sums, [vec![2.0], vec![2.0], vec![1.0]]);
}

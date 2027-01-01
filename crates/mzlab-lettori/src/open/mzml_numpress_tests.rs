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

/// A one-point spectrum of a drift bin. `first_id` writes the id before the index.
fn bin(
    k: usize,
    id: &str,
    terms: &str,
    window: Option<(f64, f64)>,
    y: &str,
    first_id: bool,
) -> String {
    let array = |term: &str, b64: &str| {
        format!("<binaryDataArray encodedLength=\"12\"><cvParam accession=\"MS:1000523\"/><cvParam accession=\"MS:1000576\"/><cvParam accession=\"{term}\"/><binary>{b64}</binary></binaryDataArray>")
    };
    let precursor = window.map_or(String::new(), |(target, half)| {
        format!("<precursorList count=\"1\"><precursor><isolationWindow><cvParam accession=\"MS:1000827\" value=\"{target}\"/><cvParam accession=\"MS:1000828\" value=\"{half}\"/><cvParam accession=\"MS:1000829\" value=\"{half}\"/></isolationWindow></precursor></precursorList>")
    });
    let head = if first_id {
        format!("id=\"{id}\"\n index=\"{k}\"")
    } else {
        format!("index=\"{k}\" id=\"{id}\"")
    };
    let arrays = array("MS:1000514", "AAAAAAAAWUA=") + &array("MS:1000515", y);
    format!("<spectrum {head} defaultArrayLength=\"1\">{terms}<cvParam accession=\"MS:1000016\" value=\"1.5\"/>{precursor}<binaryDataArrayList count=\"2\">{arrays}</binaryDataArrayList></spectrum>")
}

fn opened(spectra: &[String]) -> (String, Box<dyn mzlab_core::readers::Reader>) {
    let text = format!(
        "<mzML><run id=\"r\"><spectrumList count=\"{}\">{}</spectrumList></run></mzML>",
        spectra.len(),
        spectra.concat()
    );
    let n = text.len() as u64;
    let data = Box::new(text.clone().into_bytes());
    let r = open_data("r.mzML".into(), data, n, &Limits::default(), None).unwrap();
    (text, r)
}

const SEVEN: &str = "AAAAAAAAHEA=";
const EIGHT: &str = "AAAAAAAAIEA=";
const MS1: &str = "<cvParam accession=\"MS:1000511\" value=\"1\"/>";

/// Bins that state their own TIC give the scan their sum, also when two of them are equal; bins that all state the total of the frame give that total.
#[test]
fn the_tic_of_the_bins_is_that_of_the_scan() {
    for (stated, y, want) in [
        (["", ""], [SEVEN, EIGHT], 15.0),
        (["7", "8"], [SEVEN, EIGHT], 15.0),
        (["7", "7"], [SEVEN, SEVEN], 14.0),
        (["15", "15"], [SEVEN, EIGHT], 15.0),
        (["0", "8"], ["AAAAAAAAAAA=", EIGHT], 8.0),
    ] {
        let spectra: Vec<String> = (0..2)
            .map(|k| {
                let total = Some(stated[k])
                    .filter(|t| !t.is_empty())
                    .map_or(String::new(), |t| {
                        format!("<cvParam accession=\"MS:1000285\" value=\"{t}\"/>")
                    });
                let terms = format!(
                    "{MS1}{total}<cvParam accession=\"MS:1002476\" value=\"{}\"/>",
                    k + 1
                );
                bin(k, &format!("scan={}", k + 1), &terms, None, y[k], false)
            })
            .collect();
        let (_, mut r) = opened(&spectra);
        let tic = r.index(0).unwrap()[0].tic;
        assert_eq!(tic, want, "{stated:?}");
        let header = r.scan_header(0, 0).unwrap();
        assert!(!header.iter().any(|f| f.cv.as_deref() == Some("MS:1002476")));
    }
}

/// A Waters block without drift times: its bins are told whatever the order of the attributes, and also when the head is cut inside the second one.
#[test]
fn a_waters_block_is_told_in_any_attribute_order_and_across_a_cut() {
    for first_id in [false, true] {
        let spectra: Vec<String> = (0..2)
            .map(|k| {
                let id = format!("function=1 process=0 scan={}", k + 1);
                bin(k, &id, MS1, None, SEVEN, first_id)
            })
            .collect();
        let (text, mut r) = opened(&spectra);
        assert_eq!(r.index(0).unwrap().len(), 1);
        assert!(mzml_bins::in_head(&text), "{text}");
        let second = text.rfind("<spectrum ").unwrap();
        for cut in [second, second + 40] {
            assert!(mzml_bins::may_open_a_frame(&text[..cut]), "{cut}");
        }
        let arrays = second + text[second..].find("<binaryDataArrayList").unwrap();
        assert!(mzml_bins::in_head(&text[..arrays + 40]));
    }
}

/// A narrow window is not one with a wide window of the same low end, and the bins without a window of the other polarity are kept.
#[test]
fn windows_and_polarities_stay_apart() {
    let ms2 = |pole: &str| {
        format!("<cvParam accession=\"MS:1000511\" value=\"2\"/><cvParam accession=\"{pole}\"/><cvParam accession=\"MS:1002476\" value=\"1\"/>")
    };
    let (plus, minus) = (ms2("MS:1000130"), ms2("MS:1000129"));
    // 299..301 and 299..319
    let spectra: Vec<String> = [(300.0, 1.0), (300.0, 1.0), (309.0, 10.0), (309.0, 10.0)]
        .iter()
        .enumerate()
        .map(|(k, &w)| bin(k, &format!("scan={}", k + 1), &plus, Some(w), SEVEN, false))
        .collect();
    assert_eq!(opened(&spectra).1.index(0).unwrap().len(), 2);
    let spectra = [
        bin(0, "scan=1", &plus, Some((300.0, 1.0)), SEVEN, false),
        bin(1, "scan=2", &plus, Some((300.0, 1.0)), SEVEN, false),
        bin(2, "scan=3", &minus, None, SEVEN, false),
        bin(3, "scan=4", &minus, None, SEVEN, false),
    ];
    assert_eq!(opened(&spectra).1.index(0).unwrap().len(), 2);
}

/// A Waters mzML behind this reader (numpress, gzip) names its lock mass as the plain one does: its scans are no scans of the sample (#10751).
#[test]
fn the_lock_mass_of_a_waters_run_is_told_as_in_a_plain_file() {
    let array = |term: &str, v: [f64; 2]| {
        format!("<binaryDataArray encodedLength=\"24\"><cvParam accession=\"MS:1000523\"/><cvParam accession=\"MS:1000576\"/><cvParam accession=\"{term}\"/><binary>{}</binary></binaryDataArray>", mzlab_core::numpress::plain_base64(&v))
    };
    let mut spectra = String::new();
    let mut add = |function: usize, scan: usize, rt: f64, top: f64| {
        spectra += &format!("<spectrum index=\"{}\" id=\"function={function} process=0 scan={scan}\" defaultArrayLength=\"2\"><cvParam accession=\"MS:1000511\" value=\"1\"/><scanList count=\"1\"><scan><cvParam accession=\"MS:1000016\" value=\"{rt}\" unitAccession=\"UO:0000031\"/></scan></scanList><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></spectrum>\n",
            spectra.matches("</spectrum>").count(),
            array("MS:1000514", [100.0 + scan as f64, top]),
            array("MS:1000515", [1.0, 50.0]));
    };
    // 12 reference scans beside 130 of the sample, whose tallest ion moves
    for k in 0..130 {
        add(1, k + 1, k as f64 * 0.1, 300.0 + k as f64);
        if k % 11 == 0 {
            add(2, k / 11 + 1, k as f64 * 0.1 + 0.05, 500.0);
        }
    }
    let mut text = format!(
        "<mzML><run id=\"r\"><spectrumList count=\"142\">\n{spectra}</spectrumList></run></mzML>"
    )
    .into_bytes();
    let n = text.len() as u64;
    let plain = mzlab_core::scantable::read(&mut text, n).unwrap();
    let mut r = open_data("r.mzML".into(), Box::new(text), n, &Limits::default(), None).unwrap();
    let read = mzlab_core::mzidx_reader::righe(&mut *r, 0).unwrap();
    let names = |t: &mzlab_core::scantable::Table| {
        let one = |r: &Row| (r.kind, r.filter.to_string());
        t.rows.iter().map(one).collect::<Vec<_>>()
    };
    assert_eq!(read.rows.iter().filter(|r| r.kind.is_some()).count(), 12);
    assert_eq!(names(&read), names(&plain));
}

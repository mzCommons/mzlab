//! An mzML written as mzPeak and read back by the reader of the module `aperti`: every value comes back, whatever the compression of the mzML.
//! The archives are checked with other readers too: the validator of the format runs in the CI (docs/agenti/readers-mzpeak.md).
#![cfg(all(feature = "mzpeak", feature = "mzpeak-write"))]

mod common;
#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

use common::{array, file_set, mzml_di, scans, written_mzml, Cod, Family};
use mzlab_core::error::Result;
use mzlab_core::numpress::Np;
use mzlab_core::readers::{Limits, Reader};
use mzlab_lettori::mzpeak_write::{write, Summary, VERSION};
use sha1::Sha1;
use sha2::{Digest, Sha512};

fn packed(xml: &[u8]) -> Result<(Vec<u8>, Summary)> {
    let mut out = Vec::new();
    let (mut src, size) = (xml.to_vec(), xml.len() as u64);
    let sum = write(&mut src, size, "run.mzML", &mut out, &mut |_| {})?;
    assert_eq!(sum.bytes, out.len() as u64);
    Ok((out, sum))
}

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open(file_set("run.mzpeak", b), &Limits::sito()).unwrap()
}

/// The members of the archive: name and bytes. They are stored, never deflated, so any program can map their Parquet pages.
fn members(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let list = mzlab_core::zipread::list(&mut b.to_vec(), b.len() as u64).unwrap();
    let one = |e: &mzlab_core::zipread::Entry| {
        assert_eq!((e.method, e.csize), (0, e.size), "{}", e.name);
        // the local header: 30 bytes, then the lengths of the name and of the extra field at 26 and 28
        let h = e.offset as usize;
        let len = |k: usize| u16::from_le_bytes([b[h + k], b[h + k + 1]]) as usize;
        let from = h + 30 + len(26) + len(28);
        (e.name.clone(), b[from..from + e.size as usize].to_vec())
    };
    list.iter().map(one).collect()
}

fn cv(acc: &str, name: &str, value: &str) -> String {
    format!("<cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{name}\" value=\"{value}\"/>")
}

fn arrays(list: &[String]) -> String {
    let n = list.len();
    format!(
        "<binaryDataArrayList count=\"{n}\">{}</binaryDataArrayList>",
        list.concat()
    )
}

/// A run with what a triple quadrupole, a diode array and ion mobility write: an MS3 spectrum with two precursors, points that are not in order, one array
/// more than m/z and intensity, a UV spectrum, a transition with its collision energy and a pressure trace in seconds.
fn rich() -> String {
    let head = common::HEADER.replace("</referenceableParamGroupList>", "<referenceableParamGroup id=\"pos\"><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive\"/></referenceableParamGroup></referenceableParamGroupList>");
    let time = |t: f64, unit: &str| {
        format!("<scanList count=\"1\"><cvParam cvRef=\"MS\" accession=\"MS:1000795\" name=\"no combination\"/><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{t}\" unitCvRef=\"UO\" unitAccession=\"{unit}\" unitName=\"u\"/>{}</scan></scanList>", cv("MS:1000512", "filter string", "ITMS + c"))
    };
    let (mz, it) = (Family::Mz, Family::Intensita);
    let plain = Cod::Nudo;
    let precursor = |mz: f64, term: &str| {
        format!("<precursor><isolationWindow>{}{}{}</isolationWindow><selectedIonList count=\"1\"><selectedIon>{}{}</selectedIon></selectedIonList><activation>{term}</activation></precursor>",
            cv("MS:1000827", "isolation window target m/z", &mz.to_string()), cv("MS:1000828", "isolation window lower offset", "0.75"),
            cv("MS:1000829", "isolation window upper offset", "1.25"), cv("MS:1000744", "selected ion m/z", &mz.to_string()), cv("MS:1000041", "charge state", "2"))
    };
    let mobility = array(&[0.9, 0.7, 0.8], plain, mz).replace(
        "MS:1000514\" name=\"m/z array\"",
        "MS:1003006\" name=\"mean inverse reduced ion mobility array\" unitCvRef=\"MS\" unitAccession=\"MS:1002814\" unitName=\"u\"",
    );
    let wave = array(&[210.0, 254.0, 280.0], plain, mz).replace(
        "MS:1000514\" name=\"m/z array",
        "MS:1000617\" name=\"wavelength array",
    );
    let trace = |id: &str, kind: &str, more: &str, y: &str| {
        let t = array(&[6.0, 12.0, 18.0], plain, Family::Tempo).replace("UO:0000031", "UO:0000010");
        format!("<chromatogram index=\"0\" id=\"{id}\" defaultArrayLength=\"3\">{kind}{more}{}</chromatogram>", arrays(&[t, y.to_string()]))
    };
    let y = array(&[1.0, 5.0, 2.0], plain, it);
    let bar = y.replace("name=\"intensity array\"", "name=\"intensity array\" unitCvRef=\"UO\" unitAccession=\"UO:0000110\" unitName=\"pascal\"");
    let window = |mz: &str| {
        format!(
            "<isolationWindow>{}</isolationWindow>",
            cv("MS:1000827", "isolation window target m/z", mz)
        )
    };
    let transition = format!(
        "<precursor>{}<activation>{}{}</activation></precursor><product>{}</product>",
        window("301.5"),
        cv("MS:1000133", "CID", ""),
        cv("MS:1000045", "collision energy", "21.5"),
        window("152.25")
    );
    let spectra = [
        format!("<spectrum index=\"0\" id=\"scan=1\" defaultArrayLength=\"3\"><referenceableParamGroupRef ref=\"pos\"/>{}{}{}{}</spectrum>",
            cv("MS:1000511", "ms level", "1"), cv("MS:1000128", "profile spectrum", ""), time(0.5, "UO:0000031"),
            arrays(&[array(&[300.0, 100.0, 200.0], plain, mz), array(&[3.0, 1.0, 2.0], plain, it), mobility])),
        format!("<spectrum index=\"1\" id=\"scan=2\" defaultArrayLength=\"2\">{}{}{}{}<precursorList count=\"2\">{}{}</precursorList>{}</spectrum>",
            cv("MS:1000511", "ms level", "3"), cv("MS:1000129", "negative scan", ""), cv("MS:1000127", "centroid mass spectrum", ""), time(36.0, "UO:0000010"),
            precursor(401.5, &(cv("MS:1000422", "beam-type CID", "") + &cv("MS:1000045", "collision energy", "30"))),
            precursor(250.25, &cv("MS:1000133", "CID", "")),
            arrays(&[array(&[55.5, 77.25], plain, mz), array(&[10.0, 20.0], plain, it)])),
        format!("<spectrum index=\"2\" id=\"uv=1\" defaultArrayLength=\"3\">{}{}{}</spectrum>",
            cv("MS:1000804", "electromagnetic radiation spectrum", ""), time(0.7, "UO:0000031"),
            arrays(&[wave, array(&[0.1, 0.4, 0.2], plain, it)])),
    ];
    let traces = trace("SRM 1", &cv("MS:1001473", "SRM", ""), &transition, &y)
        + &trace(
            "Pump",
            &cv("MS:1003019", "pressure chromatogram", ""),
            "",
            &bar,
        );
    format!("{head}<spectrumList count=\"3\">{}</spectrumList><chromatogramList count=\"2\">{traces}</chromatogramList></run></mzML></indexedmzML>", spectra.concat())
}

#[test]
fn every_scan_comes_back_and_the_compression_of_the_mzml_changes_nothing() {
    let want = scans();
    let (first, sum) = packed(&mzml_di(&want, Cod::Piano, None)).unwrap();
    assert_eq!((sum.spectra, sum.chromatograms), (6, 1));
    let mut l = open(first);
    assert_eq!(l.samples()[0].scansioni, want.len());
    for (k, w) in want.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        let y: Vec<f32> = w.intensities.iter().map(|v| *v as f32).collect();
        assert_eq!((s.mz, s.intensity, s.level), (w.mz.clone(), y, w.level));
        assert!((s.rt - w.rt_min).abs() < 1e-9 && s.polarity == 1 && !s.profile);
        assert_eq!(s.precursor, w.precursor.map(|p| p as _));
    }
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.time, want.iter().map(|w| w.rt_min).collect::<Vec<_>>());
    // the same values give the same tables: only the SHA-1 of the mzML is another
    let tables = |cod| {
        let xml = mzml_di(&want, cod, None);
        let sha: String = Sha1::digest(&xml)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut list = members(&packed(&xml).unwrap().0);
        assert_eq!(list.pop().unwrap().0, "mzpeak_index.json");
        for (_, b) in &mut list {
            while let Some(i) = b.windows(40).position(|w| w == sha.as_bytes()) {
                b[i..i + 40].fill(b'0');
            }
        }
        list
    };
    let same = tables(Cod::Piano);
    assert!(tables(Cod::Nudo) == same && tables(Cod::Zstd) == same);
    let np = Cod::Np {
        intensities: Np::Slof,
        zlib: true,
    };
    let mut l = open(packed(&mzml_di(&want, np, None)).unwrap().0);
    let s = l.scan(0, 5).unwrap();
    assert!(s
        .mz
        .iter()
        .zip(&want[5].mz)
        .all(|(a, b)| (a - b).abs() < 1e-6));
}

#[test]
fn precursors_transitions_uv_and_other_arrays_come_back() {
    let (b, sum) = packed(rich().as_bytes()).unwrap();
    assert_eq!(
        (sum.spectra, sum.wavelength_spectra, sum.chromatograms),
        (2, 1, 2)
    );
    let mut l = open(b);
    let s = l.scan(0, 0).unwrap();
    assert_eq!(
        (s.mz, s.intensity),
        (vec![100.0, 200.0, 300.0], vec![1.0, 2.0, 3.0])
    );
    let s = l.scan(0, 1).unwrap();
    assert_eq!((s.level, s.polarity, s.profile), (3, -1, false));
    assert!(
        (s.rt - 0.6).abs() < 1e-12,
        "seconds become minutes: {}",
        s.rt
    );
    let t = l.chromatogram(0, "Pump").unwrap();
    assert!((t.time[2] - 0.3).abs() < 1e-12 && t.intensity[1] == 5.0);
    let xml = String::from_utf8(written_mzml(&mut l)).unwrap();
    // the pressure has its own column in the file: the trace in the other unit keeps its values
    let traces = mzlab_core::mzml::read(xml.as_bytes())
        .unwrap()
        .chromatograms;
    let srm = traces
        .iter()
        .find(|c| c.id.starts_with("SRM 1"))
        .unwrap_or_else(|| panic!("{:?}", traces.iter().map(|c| &c.id).collect::<Vec<_>>()));
    assert_eq!(srm.intensity, [1.0, 5.0, 2.0]);
    for (what, times) in [
        ("name=\"selected ion m/z\" value=\"401.5\"", 1),
        ("name=\"selected ion m/z\" value=\"250.25\"", 1),
        ("name=\"isolation window upper offset\" value=\"1.25\"", 2),
        ("name=\"charge state\" value=\"2\"", 2),
        ("accession=\"MS:1000422\"", 1),
        ("name=\"isolation window target m/z\" value=\"301.5\"", 1),
        ("name=\"isolation window target m/z\" value=\"152.25\"", 1),
        ("accession=\"MS:1003006\"", 1),
        ("ITMS + c", 2),
    ] {
        assert!(xml.matches(what).count() >= times, "{what}: {xml}");
    }
}

/// The value at `path` in the JSON `v`.
fn at<'a>(v: &'a serde_json::Value, path: &str) -> &'a serde_json::Value {
    v.pointer(path).unwrap_or_else(|| panic!("no {path}"))
}

#[test]
fn the_index_names_every_member_with_its_hash_and_says_the_version() {
    let (b, _) = packed(rich().as_bytes()).unwrap();
    let files = members(&b);
    let (name, index) = files.last().unwrap();
    assert_eq!(name, "mzpeak_index.json");
    let v: serde_json::Value = serde_json::from_slice(index).unwrap();
    assert_eq!(at(&v, "/metadata/version"), VERSION);
    let list = at(&v, "/files").as_array().unwrap();
    assert_eq!(list.len(), files.len() - 1);
    for (f, (name, bytes)) in list.iter().zip(&files) {
        assert_eq!(f["name"], *name);
        let sha: String = Sha512::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(f["checksum"], sha, "{name}");
        assert!(
            bytes.starts_with(b"PAR1") && bytes.ends_with(b"PAR1"),
            "{name}"
        );
    }
    // the steps are counted from 1, with this conversion as the last one
    let steps = at(&v, "/metadata/data_processing_method_list/0/methods");
    let last = steps.as_array().unwrap().last().unwrap();
    assert_eq!(last["order"], steps.as_array().unwrap().len());
    assert_eq!(last["parameters"][1]["name"], "conversion to mzPeak");
    // the terms have the names of the vocabulary, not those of the file
    let text = String::from_utf8_lossy(index);
    assert!(text.contains("Thermo RAW format") && !text.contains("centroid mass spectrum"));
}

#[test]
fn a_file_that_cannot_be_written_whole_is_an_error() {
    let good = String::from_utf8(mzml_di(&scans(), Cod::Piano, None)).unwrap();
    let key = |s: String| packed(s.as_bytes()).expect_err("an error").key;
    assert_eq!(key(good[..good.len() / 2].into()), "err.file.xml");
    assert_eq!(key("<html></html>".into()), "err.file.xml");
    let draft = good.replacen("<scanList", "<spectrumDescription/><scanList", 1);
    assert_eq!(key(draft), "err.file.mzpeakDraft");
    let short = good.replacen("defaultArrayLength=\"40\"", "defaultArrayLength=\"41\"", 1);
    assert_eq!(key(short), "err.file.mzmlLengths");
    let coded = mzml_di(&scans(), Cod::ZstdTerm("MS:1003783"), None);
    assert_eq!(packed(&coded).unwrap_err().key, "err.file.mzmlCompression");
}

/// The official example of the format, from its mzML.
#[test]
fn the_official_mzml_comes_back_point_by_point() {
    let dir = std::env::var_os("MZPEAK_EXAMPLES")
        .map(std::path::PathBuf::from)
        .or_else(|| dati_percorsi::path("dati/formati/aperti/mzPeak_ufficiali_psi"));
    let Some(dir) = dir else {
        eprintln!("SKIP mzpeak_write: no official examples (MZLAB_DATI or MZPEAK_EXAMPLES)");
        return;
    };
    let xml = std::fs::read(dir.join("small.mzML")).unwrap();
    let want = mzlab_core::mzml::read(&xml[..]).unwrap();
    let mut l = open(packed(&xml).unwrap().0);
    assert_eq!(l.samples()[0].scansioni, want.spectra.len());
    for (k, w) in want.spectra.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        assert!(s.mz == w.mz && s.intensity == w.intensity, "scan {k}");
        assert_eq!((s.level, s.precursor, s.rt), (w.level, w.precursor, w.rt));
    }
}

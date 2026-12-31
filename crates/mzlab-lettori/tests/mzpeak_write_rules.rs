//! What the validator of the format asks of an archive (docs/agenti/readers-mzpeak.md) and an mzML may not say: the stages before an MS3, ids that are
//! not repeated, a start time with its offset from UTC, a term for each step and program, the mzML itself among the source files.
#![cfg(all(feature = "mzpeak", feature = "mzpeak-write"))]

mod common;

use base64::Engine as _;
use common::{array, file_set, written_mzml, Cod, Family};
use mzlab_core::readers::{Limits, Reader};
use mzlab_lettori::mzpeak_write::write;
use serde_json::Value;
use sha1::{Digest, Sha1};

fn packed(xml: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut src = xml.as_bytes().to_vec();
    let size = src.len() as u64;
    write(&mut src, size, "run.mzML", &mut out, &mut |_| {}).unwrap();
    out
}

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open(file_set("run.mzpeak", b), &Limits::sito()).unwrap()
}

/// The metadata of `mzpeak_index.json`, the last member of the archive.
fn metadata(b: &[u8]) -> Value {
    let from = b.windows(9).rposition(|w| w == b"{\"files\":").unwrap();
    let text = &b[from..];
    let mut v = serde_json::Deserializer::from_slice(text).into_iter::<Value>();
    v.next().unwrap().unwrap()["metadata"].take()
}

fn cv(acc: &str, value: &str) -> String {
    format!("<cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"x\" value=\"{value}\"/>")
}

/// Spectrum `k` of level `level` whose precursors are `up`: the scan they come from (0: not said) and their m/z.
fn scan(k: usize, level: usize, up: &[(usize, f64)]) -> String {
    let one = |(from, mz): &(usize, f64)| {
        let from = match from {
            0 => String::new(),
            n => format!(" spectrumRef=\"scan={n}\""),
        };
        let ion = cv("MS:1000744", &mz.to_string());
        format!("<precursor{from}><isolationWindow>{}</isolationWindow><selectedIonList count=\"1\"><selectedIon>{ion}</selectedIon></selectedIonList><activation>{}</activation></precursor>",
            cv("MS:1000827", &mz.to_string()), cv("MS:1000133", ""))
    };
    let list = match up {
        [] => String::new(),
        up => format!(
            "<precursorList count=\"{}\">{}</precursorList>",
            up.len(),
            up.iter().map(one).collect::<String>()
        ),
    };
    let (mz, y) = (
        array(&[80.5, 90.25], Cod::Nudo, Family::Mz),
        array(&[2.0, 3.0], Cod::Nudo, Family::Intensita),
    );
    format!("<spectrum index=\"{}\" id=\"scan={k}\" defaultArrayLength=\"2\">{}{}{list}<binaryDataArrayList count=\"2\">{mz}{y}</binaryDataArrayList></spectrum>",
        k - 1, cv("MS:1000511", &level.to_string()), cv("MS:1000127", ""))
}

/// `spectra` in a file that says as little as an mzML can.
fn file(start: &str, spectra: &[String]) -> String {
    let step = |id: &str, software: &str, term: &str| {
        format!("<dataProcessing id=\"{id}\"><processingMethod order=\"0\" softwareRef=\"{software}\">{term}</processingMethod></dataProcessing>")
    };
    format!(
        "<mzML version=\"1.1.0\"><fileDescription><fileContent/></fileDescription>\
<softwareList count=\"2\"><software id=\"Acquire\" version=\"1\"/><software id=\"mine\" version=\"2\">{}</software></softwareList>\
<instrumentConfigurationList count=\"1\"><instrumentConfiguration id=\"IC1\"/></instrumentConfigurationList>\
<dataProcessingList count=\"2\">{}{}</dataProcessingList>\
<run id=\"r\" defaultInstrumentConfigurationRef=\"IC1\"{start}><spectrumList count=\"{}\" defaultDataProcessingRef=\"dp\">{}</spectrumList></run></mzML>\n",
        cv("MS:1000799", ""),
        step("dp", "Acquire", "<userParam name=\"filter\" value=\"on\"/>"),
        step("dp", "mine", &cv("MS:1000035", "")),
        spectra.len(),
        spectra.concat()
    )
}

/// The `spectrumRef` and the target m/z of each precursor of `scan=k` in the mzML `xml`.
fn stages(xml: &str, k: usize) -> Vec<(String, f64)> {
    let from = xml.find(&format!("id=\"scan={k}\"")).unwrap();
    let to = from + xml[from..].find("</spectrum>").unwrap();
    let of = |p: &str| {
        let value = |key: &str| {
            let at = p.find(key).map(|i| i + key.len())?;
            Some(p[at..].split('"').next().unwrap().to_string())
        };
        let mz = value("name=\"isolation window target m/z\" value=\"").unwrap();
        let head = p.split('>').next().unwrap();
        let from = head.split("scan=").nth(1).map(|s| s.replace('"', ""));
        (from.unwrap_or_default(), mz.parse().unwrap())
    };
    let parts = xml[from..to].split("<precursor").skip(1);
    parts.filter(|p| !p.starts_with("List")).map(of).collect()
}

#[test]
fn the_stages_before_an_ms3_are_under_it_too_and_only_once() {
    let runs = [
        scan(1, 1, &[]),
        scan(2, 2, &[(1, 500.5)]),
        scan(3, 3, &[(2, 300.25)]),
        scan(4, 4, &[(3, 200.75)]),
        // this one lists its stages itself
        scan(5, 3, &[(1, 500.5), (2, 300.25)]),
        // its parent does not say where it comes from
        scan(6, 2, &[(0, 410.5)]),
        scan(7, 3, &[(6, 210.5)]),
        // a parent that comes later is not followed
        scan(8, 2, &[(9, 600.5)]),
        scan(9, 3, &[(8, 220.5)]),
    ];
    let mut l = open(packed(&file("", &runs)));
    let precursors: Vec<_> = (0..9).map(|k| l.scan(0, k).unwrap().precursor).collect();
    let direct = [
        None,
        Some(500.5),
        Some(300.25),
        Some(200.75),
        Some(300.25),
        Some(410.5),
        Some(210.5),
        Some(600.5),
        Some(220.5),
    ];
    assert_eq!(precursors, direct);
    let xml = String::from_utf8(written_mzml(&mut l)).unwrap();
    let at = |from: &str, mz: f64| (from.to_string(), mz);
    let (first, second) = (at("1", 500.5), at("2", 300.25));
    assert_eq!(stages(&xml, 2), std::slice::from_ref(&first));
    assert_eq!(stages(&xml, 3), [first.clone(), second.clone()]);
    assert_eq!(
        stages(&xml, 4),
        [first.clone(), second.clone(), at("3", 200.75)]
    );
    assert_eq!(stages(&xml, 5), [first, second]);
    assert_eq!(stages(&xml, 7), [at("", 410.5), at("6", 210.5)]);
    assert_eq!(stages(&xml, 9), [at("9", 600.5), at("8", 220.5)]);
    // written again, nothing is added
    let again = open(packed(&xml));
    let again = String::from_utf8(written_mzml(&mut { again })).unwrap();
    assert!((1..10).all(|k| stages(&again, k) == stages(&xml, k)));
}

#[test]
fn what_the_mzml_does_not_say_has_the_term_that_the_format_wants() {
    let xml = file("", &[scan(1, 1, &[]), scan(2, 2, &[(1, 500.5)])]);
    let m = metadata(&packed(&xml));
    let terms = |v: &Value| -> Vec<(String, String)> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let list = v.as_array().unwrap().iter();
        list.map(|p| (text(&p["accession"]), text(&p["value"])))
            .collect()
    };
    let term = |acc: &str, value: &str| (acc.to_string(), value.to_string());
    let d = &m["file_description"];
    let types = [term("MS:1000579", ""), term("MS:1000580", "")];
    assert_eq!(terms(&d["contents"]), types);
    let mzml = &d["source_files"][0];
    assert_eq!(
        (&mzml["name"], &m["run"]["default_source_file_id"]),
        (&Value::from("run.mzML"), &mzml["id"])
    );
    let sha = Sha1::digest(xml.as_bytes());
    let sha: String = sha.iter().map(|b| format!("{b:02x}")).collect();
    let named = [term("MS:1000584", ""), term("MS:1000569", &sha)];
    assert_eq!(terms(&mzml["parameters"]), named);
    let programs = m["software_list"].as_array().unwrap();
    let names: Vec<_> = programs.iter().map(|s| terms(&s["parameters"])).collect();
    assert_eq!(
        names,
        ["Acquire", "mine", "mzLab", "unknown"].map(|n| vec![term("MS:1000799", n)])
    );
    let model = &m["instrument_configuration_list"][0]["parameters"];
    assert_eq!(terms(model), [term("MS:1000031", "")]);
    // two processings of one name: the first keeps it, and the spectra refer to it
    let list = m["data_processing_method_list"].as_array().unwrap();
    assert_eq!(
        (&list[0]["id"], &list[1]["id"]),
        (&"dp".into(), &"dp_".into())
    );
    assert_eq!(m["run"]["default_data_processing_id"], "dp");
    let did = |i: usize, k: usize| terms(&list[i]["methods"][k]["parameters"]);
    assert_eq!(did(0, 0), [term("", "on"), term("MS:1000543", "")]);
    assert_eq!(did(1, 0), [term("MS:1000035", "")]);
    assert_eq!(did(1, 1)[0], term("MS:1000530", ""));
}

#[test]
fn a_start_time_without_its_offset_is_kept_and_comes_back() {
    let one = [scan(1, 1, &[])];
    for (time, whole) in [
        ("2024-03-05T10:11:12Z", true),
        ("2024-03-05T10:11:12.5+01:00", true),
        ("2024-03-05T10:11:12", false),
        ("2024-03-05T10:11:12.25", false),
        ("2024-03-05", false),
    ] {
        let start = format!(" startTimeStamp=\"{time}\"");
        let b = packed(&file(&start, &one));
        let m = metadata(&b);
        let run = &m["run"];
        let want = if whole { time.into() } else { Value::Null };
        assert_eq!(run["start_time"], want, "{time}");
        let kept = run["parameters"].as_array().unwrap();
        assert_eq!(kept.len(), usize::from(!whole), "{time}");
        let xml = String::from_utf8(written_mzml(&mut open(b))).unwrap();
        assert!(xml.contains(&start), "{time}: {xml}");
        assert!(!xml.contains("name=\"startTimeStamp\""), "{time}");
    }
}

/// An array of names (`null-terminated ASCII string`) has no number type: it goes with its spectrum as bytes and the file is written.
#[test]
fn an_array_of_texts_does_not_refuse_the_file() {
    // "a\0b\0", one name for each point
    let names = format!("<binaryDataArray arrayLength=\"2\" encodedLength=\"8\">{}{}{}<binary>YQBiAA==</binary></binaryDataArray>",
        cv("MS:1001479", ""), cv("MS:1000576", ""), cv("MS:1000786", "names"));
    let spectrum = scan(1, 1, &[]).replace(
        "</binaryDataArrayList>",
        &format!("{names}</binaryDataArrayList>"),
    );
    let b = packed(&file("", &[spectrum]));
    let mut l = open(b);
    assert_eq!(l.scan(0, 0).unwrap().mz, [80.5, 90.25]);
}

#[test]
fn a_named_array_keeps_its_name() {
    let named_one = |name: &str, v: &[f64]| {
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        let text = base64::engine::general_purpose::STANDARD.encode(bytes);
        let terms = [
            cv("MS:1000523", ""),
            cv("MS:1000576", ""),
            cv("MS:1000786", name),
        ];
        format!(
            "<binaryDataArray encodedLength=\"{}\">{}<binary>{text}</binary></binaryDataArray>",
            text.len(),
            terms.concat()
        )
    };
    let named = named_one("alpha", &[1.0, 2.0]) + &named_one("beta", &[3.0, 4.0]);
    let spectrum = scan(1, 1, &[]).replace(
        "</binaryDataArrayList>",
        &(named + "</binaryDataArrayList>"),
    );
    let mut l = open(packed(&file("", &[spectrum])));
    let xml = String::from_utf8(written_mzml(&mut l)).unwrap();
    for name in ["alpha", "beta"] {
        let want =
            format!("accession=\"MS:1000786\" name=\"non-standard data array\" value=\"{name}\"");
        assert!(xml.contains(&want), "{name}");
    }
}

//! `mzml_rewrite`: a file with every fault the rewrite mends, cut at every byte, changed at every byte. Every number is invented.
#![cfg(any(feature = "mzpeak-write", feature = "tutte"))]
#![allow(clippy::unwrap_used)]

use mzlab_core::mzml_validate::{validate, Report};
use mzlab_lettori::mzml_rewrite::{write, Summary};

const ARRAYS: &str = r#"<binaryDataArrayList count="2"><binaryDataArray encodedLength="12"><cvParam cvRef="MS" accession="MS:1000521" name="32-bit float" value=""/><cvParam cvRef="MS" accession="MS:1000576" name="no compression" value=""/><cvParam cvRef="MS" accession="MS:1000514" name="m/z array" value="" unitCvRef="MS" unitAccession="MS:1000040" unitName="m/z"/><binary>AADIQgAASEM=</binary></binaryDataArray><binaryDataArray encodedLength="12"><cvParam cvRef="MS" accession="MS:1000521" name="32-bit float" value=""/><cvParam cvRef="MS" accession="MS:1000576" name="no compression" value=""/><cvParam cvRef="MS" accession="MS:1000515" name="intensity array" value="" unitCvRef="MS" unitAccession="MS:1000131" unitName="number of detector counts"/><binary>AAAgQQAApEE=</binary></binaryDataArray></binaryDataArrayList>"#;

fn spectrum(index: usize, id: &str) -> String {
    format!(
        r#"      <spectrum index="{index}" id="{id}" defaultArrayLength="2"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/><cvParam cvRef="MS" accession="MS:1000579" name="MS1 spectrum" value=""/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum" value=""/><userParam name="note" value="a > b"/><scanList count="1"><cvParam cvRef="MS" accession="MS:1000795" name="no combination" value=""/><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{index}.5" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>{ARRAYS}</spectrum>
"#
    )
}

fn chromatogram(id: &str) -> String {
    let arrays = ARRAYS
        .replace(r#"MS:1000514" name="m/z array" value="" unitCvRef="MS" unitAccession="MS:1000040" unitName="m/z""#, r#"MS:1000595" name="time array" value="" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute""#);
    format!(
        r#"      <chromatogram index="0" id="{id}" defaultArrayLength="2"><cvParam cvRef="MS" accession="MS:1000235" name="total ion current chromatogram" value=""/>{arrays}</chromatogram>
"#
    )
}

const HEAD: &str = r#"<?xml version="1.0" encoding="ISO-8859-1"?>
<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0" id="x">
  <cvList count="2"><cv id="MS" fullName="Proteomics Standards Initiative Mass Spectrometry Ontology" version="2.26.0" URI="u"/><cv id="UO" fullName="Unit Ontology" version="1" URI="u"/></cvList>
  <fileDescription><fileContent><cvParam cvRef="MS" accession="MS:1000579" name="MS1 spectrum" value=""/></fileContent></fileDescription>
  <softwareList count="1"><software id="maker" version="1"><cvParam cvRef="MS" accession="MS:1000799" name="custom unreleased software tool" value="w"/></software></softwareList>
  <instrumentConfigurationList count="2"><instrumentConfiguration id="IC1"><cvParam cvRef="MS" accession="MS:1000031" name="instrument model" value=""/></instrumentConfiguration><instrumentConfiguration id="IC2"><cvParam cvRef="MS" accession="MS:1000031" name="instrument model" value=""/></instrumentConfiguration></instrumentConfigurationList>
  <dataProcessingList count="1"><dataProcessing id="dp"><processingMethod order="3" softwareRef="maker"><cvParam cvRef="MS" accession="MS:1000544" name="Conversion to mzML" value=""/></processingMethod></dataProcessing></dataProcessingList>
  <run id="r" defaultInstrumentConfigurationRef="IC1">
"#;
const TAIL: &str = "  </run>\n</mzML>\n";

fn lists(spectra: &[String], traces: &[String]) -> String {
    format!(
        "    <spectrumList count=\"{}\" defaultDataProcessingRef=\"dp\">\n{}    </spectrumList>\n    <chromatogramList count=\"{}\" defaultDataProcessingRef=\"dp\">\n{}    </chromatogramList>\n",
        spectra.len(),
        spectra.concat(),
        traces.len(),
        traces.concat()
    )
}

/// Three spectra and two traces with nothing wrong.
fn sound() -> String {
    let s = [
        spectrum(0, "scan=1"),
        spectrum(1, "scan=2"),
        spectrum(2, "scan=3"),
    ];
    let t = [
        chromatogram("TIC"),
        chromatogram("b").replace("index=\"0\"", "index=\"1\""),
    ];
    format!("{HEAD}{}{TAIL}", lists(&s, &t))
}

fn rewrite(xml: &[u8]) -> Result<(String, Summary), String> {
    let mut out = Vec::new();
    let s = write(&mut xml.to_vec(), xml.len() as u64, &mut out, &mut |_| {});
    let s = s.map_err(|e| e.to_string())?;
    assert_eq!(s.bytes, out.len() as u64);
    Ok((String::from_utf8(out).unwrap(), s))
}

fn check(xml: &str) -> Report {
    validate(xml.as_bytes()).unwrap()
}

#[test]
fn a_sound_file_keeps_every_element_and_gets_an_index() {
    let xml = sound();
    let (out, s) = rewrite(xml.as_bytes()).unwrap();
    let r = check(&out);
    assert!(r.indexed && r.is_valid(), "{:?}", r.problems);
    assert_eq!((s.spectra, s.chromatograms), (3, 2));
    assert_eq!(
        (s.lost, s.cut, s.counts, s.ids, s.terms),
        (0, false, 0, 0, 0)
    );
    // everything but the header lines of the record is the text of the file
    let run = xml.find("  <run ").unwrap();
    let end = xml.find("</mzML>").unwrap();
    assert!(out.contains(&xml[run..end]));
    assert!(out.contains("<instrumentConfigurationList count=\"2\">"));
    assert!(out.contains("<processingMethod order=\"4\" softwareRef=\"mzlab-rewrite\">"));
    assert!(out.contains("<softwareList count=\"2\">"));
}

#[test]
fn a_file_written_by_the_rewrite_comes_out_the_same() {
    let (once, _) = rewrite(sound().as_bytes()).unwrap();
    assert_eq!(rewrite(once.as_bytes()).unwrap().0, once);
    // another version adds its own record
    let old = once.replace(mzlab_core::version(), "0.1");
    let (new, _) = rewrite(old.as_bytes()).unwrap();
    assert!(new.contains("order=\"5\" softwareRef=\"mzlab-rewrite-2\""));
    assert!(check(&new).is_valid());
}

#[test]
fn the_wrong_index_counts_ids_and_names_are_mended() {
    let (good, _) = rewrite(sound().as_bytes()).unwrap();
    let bad = good
        .replace("<spectrumList count=\"3\"", "<spectrumList count=\"7\"")
        .replace("id=\"scan=2\"", "id=\"scan=1\"")
        .replace("<spectrum index=\"2\"", "<spectrum index=\"9\"")
        .replace(
            "name=\"centroid spectrum\"",
            "name=\"centroid mass spectrum\"",
        )
        .replace("name=\"MS1 spectrum\"", "name=\"ms1 Spectrum\"");
    assert!(!check(&bad).is_valid());
    let (out, s) = rewrite(bad.as_bytes()).unwrap();
    let r = check(&out);
    assert!(
        r.is_valid() && r.warnings() == check(&good).warnings(),
        "{:?}",
        r.problems
    );
    assert_eq!((s.lost, s.counts, s.ids, s.terms), (0, 1, 1, 7));
    assert!(
        out.contains("id=\"scan=1 (2)\"") && out.contains("<spectrum index=\"2\" id=\"scan=3\"")
    );
}

#[test]
fn a_name_that_was_never_the_one_of_the_term_stays() {
    let bad = sound().replace("name=\"ms level\"", "name=\"collision energy\"");
    let (out, s) = rewrite(bad.as_bytes()).unwrap();
    assert!(out.contains("name=\"collision energy\"") && s.terms == 0);
}

#[test]
fn prefixes_encodings_and_unescaped_characters_are_mended() {
    let want = rewrite(sound().replace("a > b", "\u{b5}&lt;&amp;x").as_bytes())
        .unwrap()
        .0;
    let odd = sound().replace("a > b", "\u{b5}<&x");
    // a Latin byte, whatever the label says
    let latin: Vec<u8> = odd.chars().map(|c| c as u8).collect();
    assert_eq!(rewrite(&latin).unwrap().0, want);
    let label = odd.replace("ISO-8859-1", "utf-8");
    let latin: Vec<u8> = label.chars().map(|c| c as u8).collect();
    assert_eq!(rewrite(&latin).unwrap().0, want);
    let mut wide = vec![0xFF, 0xFE];
    wide.extend(odd.encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(rewrite(&wide).unwrap().0, want);
    let mut prefixed = String::new();
    for (i, part) in odd.split('<').enumerate() {
        prefixed += match (i, part.chars().next()) {
            (0, _) => "",
            (_, Some('/')) => "</p:",
            (_, Some('a'..='z')) => "<p:",
            _ => "<",
        };
        prefixed += part.strip_prefix('/').unwrap_or(part);
    }
    let prefixed = prefixed.replace(" xmlns=", " xmlns:p=");
    assert_eq!(rewrite(prefixed.as_bytes()).unwrap().0, want);
}

#[test]
fn a_draft_and_a_file_with_nothing_whole_are_refused() {
    let draft = sound().replace("scanList", "acquisitionList");
    assert!(rewrite(draft.as_bytes())
        .unwrap_err()
        .starts_with("err.file.mzmlDraft"));
    let xml = sound();
    let cut = &xml[..xml.find("</spectrum>").unwrap()];
    assert!(rewrite(cut.as_bytes())
        .unwrap_err()
        .starts_with("err.file.xml"));
    assert!(rewrite(b"").is_err());
    assert!(rewrite(b"<mzXML></mzXML>").is_err());
}

/// The whole elements of `xml` that ends at `at`.
fn whole(xml: &str, end: &str) -> u64 {
    xml.matches(end).count() as u64
}

#[test]
fn a_file_cut_at_any_byte_keeps_every_whole_element() {
    let xml = sound();
    let first = xml.find("</spectrum>").unwrap() + 11;
    let last = xml.find("</mzML>").unwrap() + 7;
    for at in first..last {
        let part = &xml[..at];
        let (out, s) = rewrite(part.as_bytes()).unwrap();
        let r = check(&out);
        assert!(
            r.indexed && r.is_valid(),
            "cut at {at}: {:?}\n{out}",
            r.problems
        );
        assert!(s.cut, "cut at {at}");
        assert_eq!(s.spectra, whole(part, "</spectrum>"), "cut at {at}");
        assert_eq!(
            s.chromatograms,
            whole(part, "</chromatogram>"),
            "cut at {at}"
        );
        assert!(
            s.spectra == 3 || s.lost >= 3 - s.spectra,
            "cut at {at}: {s:?}"
        );
    }
}

/// One byte becomes another, a stretch becomes zeros, a stretch is gone: what comes out is an mzML with a right index, and what was not hit is there.
#[test]
fn damage_at_any_place_takes_only_what_it_hits() {
    let xml = sound();
    let run = xml.find("<spectrumList").unwrap();
    let end = xml.find("  </run>").unwrap();
    let structure = [
        "xml",
        "index.offset",
        "index.checksum",
        "index.list",
        "count",
        "duplicateId",
    ];
    // one hit in 13 of each kind, so every kind falls on every part of the elements in seconds
    for at in run..end {
        for (k, (gone, new)) in [
            (1, &b"<"[..]),
            (1, b"\0"),
            (1, b"\""),
            (1, b">"),
            (40, b""),
            (300, b"\0\0\0"),
        ]
        .into_iter()
        .enumerate()
        .filter(|(k, _)| (at + k) % 13 == 0)
        {
            let mut b = xml.clone().into_bytes();
            let to = (at + gone).min(b.len());
            b.splice(at..to, new.iter().copied());
            let what = format!("case {k} at {at}");
            let (out, s) = rewrite(&b).unwrap_or_else(|e| panic!("{what}: {e}"));
            let r = check(&out);
            let bad: Vec<_> = r
                .problems
                .iter()
                .filter(|p| structure.contains(&p.code) || p.code.starts_with("index"))
                .collect();
            assert!(r.indexed && bad.is_empty(), "{what}: {bad:?}\n{out}");
            // one hit of up to 300 bytes touches two neighbours at most
            assert!(s.spectra + s.chromatograms >= 3, "{what}: {s:?}");
            assert_eq!(rewrite(out.as_bytes()).unwrap().0, out, "{what}");
        }
    }
}

/// The second spectrum of the sound file with `from` changed into `to` once.
fn second_changed(from: &str, to: &str) -> String {
    let xml = sound();
    let at = xml.find("id=\"scan=2\"").unwrap();
    format!("{}{}", &xml[..at], xml[at..].replacen(from, to, 1))
}

#[test]
fn a_spectrum_whose_arrays_cannot_be_read_is_left_out() {
    // base64 that is not, m/z or intensity of another length than its partner, a zlib stream that is none
    let bad = [
        second_changed("AADIQgAASEM=", "AADI!?AASEM="),
        second_changed("AADIQgAASEM=", "AADIQg=="),
        second_changed("AAAgQQAApEE=", "AAAgQQAApEEAAAAA"),
        second_changed(
            "accession=\"MS:1000576\" name=\"no compression\"",
            "accession=\"MS:1000574\" name=\"zlib compression\"",
        ),
    ];
    for (i, xml) in bad.iter().enumerate() {
        let (out, s) = rewrite(xml.as_bytes()).unwrap();
        assert_eq!((s.spectra, s.chromatograms, s.lost), (2, 2, 1), "case {i}");
        assert!(
            !out.contains("scan=2") && out.contains("scan=3"),
            "case {i}"
        );
        assert!(
            check(&out).is_valid(),
            "case {i}: {:?}",
            check(&out).problems
        );
    }
}

#[test]
fn what_cannot_be_checked_and_what_only_looks_odd_stays() {
    // a compression this build does not know, a line end written as a reference, a CDATA section, a comment in the data
    let kept = [
        second_changed(
            "accession=\"MS:1000576\" name=\"no compression\"",
            "accession=\"MS:1009999\" name=\"a compression of tomorrow\"",
        ),
        second_changed("AADIQgAASEM=", "AADIQgAA&#10;SEM="),
        second_changed("AADIQgAASEM=", "<![CDATA[AADIQgAASEM=]]>"),
        second_changed("AADIQgAASEM=", "AADIQgAA<!-- half -->SEM="),
        // both arrays hold two values where the spectrum says three: a slip of the writer
        second_changed("defaultArrayLength=\"2\"", "defaultArrayLength=\"3\""),
    ];
    for (i, xml) in kept.iter().enumerate() {
        let (_, s) = rewrite(xml.as_bytes()).unwrap();
        assert_eq!((s.spectra, s.lost), (3, 0), "case {i}");
    }
}

#[test]
fn the_compression_of_a_group_is_known_and_an_emptied_chromatogram_list_goes() {
    let group = r#"<referenceableParamGroupList count="1"><referenceableParamGroup id="z"><cvParam cvRef="MS" accession="MS:1000574" name="zlib compression" value=""/></referenceableParamGroup></referenceableParamGroupList>
  <softwareList "#;
    // every chromatogram says zlib through the group, and holds plain numbers
    let xml = sound().replace("<softwareList ", group);
    let at = xml.find("<chromatogramList").unwrap();
    let traces = xml[at..].replace(
        r#"<cvParam cvRef="MS" accession="MS:1000576" name="no compression" value=""/>"#,
        r#"<referenceableParamGroupRef ref="z"/>"#,
    );
    let (out, s) = rewrite(format!("{}{traces}", &xml[..at]).as_bytes()).unwrap();
    assert_eq!((s.spectra, s.chromatograms, s.lost), (3, 0, 2));
    assert!(!out.contains("chromatogramList") && out.contains("</spectrumList>"));
    assert!(check(&out).is_valid(), "{:?}", check(&out).problems);
}

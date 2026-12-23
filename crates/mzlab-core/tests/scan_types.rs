//! The scan types that are not a plain full or product-ion scan (precursor ion, constant neutral loss/gain, EPI) are read from the CV term of
//! the spectrum or from the Thermo filter, written in the index as a 21st column, and shown as `acq` and as parts of a mixed file. Files built here.

use mzlab_core::idxread::{Index, Scan};
use mzlab_core::iteminfo::{facts_from, file_parts, item_info, part_label, Meta};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::upload::prepare;

fn b64(vals: &[f64]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// One spectrum: `extra` is the cvParam of its type (or empty), `filter` the Thermo filter string (or empty).
fn spectrum(i: usize, level: u8, rt: f64, extra: &str, filter: &str, prec: Option<f64>) -> String {
    let filt = if filter.is_empty() {
        String::new()
    } else {
        format!("<cvParam cvRef=\"MS\" accession=\"MS:1000512\" name=\"filter string\" value=\"{filter}\"/>")
    };
    let pre = prec.map_or(String::new(), |p| {
        format!("<precursorList count=\"1\"><precursor><isolationWindow><cvParam cvRef=\"MS\" accession=\"MS:1000827\" name=\"isolation window target m/z\" value=\"{p}\"/><cvParam cvRef=\"MS\" accession=\"MS:1000828\" name=\"isolation window lower offset\" value=\"0.5\"/><cvParam cvRef=\"MS\" accession=\"MS:1000829\" name=\"isolation window upper offset\" value=\"0.5\"/></isolationWindow><selectedIonList count=\"1\"><selectedIon><cvParam cvRef=\"MS\" accession=\"MS:1000744\" name=\"selected ion m/z\" value=\"{p}\"/></selectedIon></selectedIonList><activation><cvParam cvRef=\"MS\" accession=\"MS:1000133\" name=\"collision-induced dissociation\"/><cvParam cvRef=\"MS\" accession=\"MS:1000045\" name=\"collision energy\" value=\"25\"/></activation></precursor></precursorList>")
    });
    format!(
        "<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"2\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"{level}\"/><cvParam cvRef=\"MS\" accession=\"MS:1000130\" name=\"positive scan\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\"/>{extra}<cvParam cvRef=\"MS\" accession=\"MS:1000285\" name=\"total ion current\" value=\"30\"/><scanList count=\"1\"><scan>{filt}<cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{rt}\" unitCvRef=\"UO\" unitAccession=\"UO:0000031\" unitName=\"minute\"/></scan></scanList>{pre}<binaryDataArrayList count=\"2\"><binaryDataArray encodedLength=\"24\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"MS:1000514\" name=\"m/z array\"/><binary>{}</binary></binaryDataArray><binaryDataArray encodedLength=\"24\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\"/><cvParam cvRef=\"MS\" accession=\"MS:1000515\" name=\"intensity array\"/><binary>{}</binary></binaryDataArray></binaryDataArrayList></spectrum>",
        i + 1,
        b64(&[100.0, 200.0]),
        b64(&[10.0, 20.0])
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

fn index_of(bytes: Vec<u8>) -> (Index<Vec<u8>>, Vec<u8>) {
    let mut src = bytes.clone();
    let p = prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let (idx, _) = build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap();
    let len = idx.len() as u64;
    (Index::open(idx, len).unwrap(), bytes)
}

fn kinds(scans: &[Scan]) -> Vec<Option<&str>> {
    scans.iter().map(|s| s.kind_name()).collect()
}

fn acq_of(bytes: Vec<u8>) -> String {
    let (mut idx, raw) = index_of(bytes);
    let end = idx.scans.last().map_or(0, |s| s.end);
    let size = raw.len() as u64;
    let mut mz = Mzml::new(raw, size);
    let facts = facts_from(&mut mz, end, 0, false).unwrap();
    let meta = Meta {
        file: "t.mzML".into(),
        label: "t".into(),
        ..Meta::default()
    };
    let info = item_info(&mut idx, &facts, &meta, None).unwrap();
    let a = info.find("\"acq\":[").unwrap() + 7;
    info[a..a + info[a..].find(']').unwrap()].to_string()
}

const PREC: &str =
    "<cvParam cvRef=\"MS\" accession=\"MS:1000341\" name=\"precursor ion spectrum\"/>";
const NL: &str =
    "<cvParam cvRef=\"MS\" accession=\"MS:1000326\" name=\"constant neutral loss spectrum\"/>";
const NG: &str =
    "<cvParam cvRef=\"MS\" accession=\"MS:1000325\" name=\"constant neutral gain spectrum\"/>";
const EPI: &str =
    "<cvParam cvRef=\"MS\" accession=\"MS:1000789\" name=\"enhanced multiply charged spectrum\"/>";

#[test]
fn each_type_is_read_from_the_term() {
    let sp = vec![
        spectrum(0, 2, 1.0, PREC, "", Some(150.0)),
        spectrum(1, 2, 2.0, NL, "", Some(150.0)),
        spectrum(2, 2, 3.0, NG, "", Some(150.0)),
        spectrum(3, 2, 4.0, EPI, "", Some(150.0)),
        spectrum(4, 2, 5.0, "", "", Some(150.0)),
    ];
    let (idx, _) = index_of(mzml(&sp));
    assert_eq!(
        kinds(&idx.scans),
        vec![Some("PREC"), Some("NL"), Some("NG"), Some("EMC"), None]
    );
}

#[test]
fn sciex_enhanced_modes_have_their_own_type() {
    let term = |acc: &str| format!("<cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"x\"/>");
    let sp = vec![
        spectrum(0, 2, 1.0, &term("MS:1000789"), "", Some(150.0)),
        spectrum(1, 2, 2.0, &term("MS:1000790"), "", Some(150.0)),
        spectrum(2, 2, 3.0, &term("MS:1000791"), "", Some(150.0)),
    ];
    let (idx, _) = index_of(mzml(&sp));
    assert_eq!(
        kinds(&idx.scans),
        vec![Some("EMC"), Some("TDF"), Some("ER")]
    );
}

/// An enhanced resolution scan is at level 1 in the files of SCIEX: it keeps its type there and has a channel of its own, so a trace through the survey
/// never takes its points; the other types stay an MS1 scan with no type.
#[test]
fn an_enhanced_resolution_scan_at_level_1_is_apart_from_the_survey() {
    let term = |acc: &str| format!("<cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"x\"/>");
    let sp = vec![
        spectrum(0, 1, 1.0, "", "", None),
        spectrum(1, 1, 2.0, &term("MS:1000791"), "", None),
        spectrum(2, 1, 3.0, &term("MS:1000789"), "", None),
    ];
    let (idx, _) = index_of(mzml(&sp));
    assert_eq!(kinds(&idx.scans), vec![None, Some("ER"), None]);
    let narrow: Vec<bool> = idx.scans.iter().map(Scan::is_narrow).collect();
    assert_eq!(narrow, [false, true, false]);
    let keys: Vec<String> = idx.scans.iter().map(Scan::key).collect();
    assert_eq!(keys, ["ms1", "ms1 er", "ms1"]);
}

#[test]
fn ms3_spectrum_with_two_precursors_is_level_3_with_the_parent_stage() {
    let prec = |mz: f64, r: &str| {
        format!("<precursor spectrumRef=\"{r}\"><selectedIonList count=\"1\"><selectedIon><cvParam cvRef=\"MS\" accession=\"MS:1000744\" name=\"selected ion m/z\" value=\"{mz}\"/></selectedIon></selectedIonList></precursor>")
    };
    let two = format!(
        "<precursorList count=\"2\">{}{}</precursorList><binaryDataArrayList",
        prec(500.0, "scan=1"),
        prec(300.0, "scan=2")
    );
    let ms3 = spectrum(2, 3, 1.0, "", "", None).replace("<binaryDataArrayList", &two);
    let sp = vec![
        spectrum(0, 1, 1.0, "", "", None),
        spectrum(1, 2, 1.0, "", "", Some(500.0)),
        ms3,
    ];
    let (idx, _) = index_of(mzml(&sp));
    assert_eq!(idx.scans[2].level, 3);
    assert_eq!(idx.scans[2].precursor, Some(300.0));
}

#[test]
fn thermo_filter_tokens_give_the_type() {
    let sp = vec![
        spectrum(
            0,
            2,
            1.0,
            "",
            "ITMS + c ESI pr Full ms2 150.00@cid35.00",
            Some(150.0),
        ),
        spectrum(
            1,
            2,
            2.0,
            "",
            "TQMS + c ESI cnl Full ms2 150.00@cid35.00",
            Some(150.0),
        ),
        spectrum(
            2,
            2,
            3.0,
            "",
            "ITMS + c ESI Full ms2 150.00@cid35.00 [50.00-200.00]",
            Some(150.0),
        ),
    ];
    let (idx, _) = index_of(mzml(&sp));
    assert_eq!(kinds(&idx.scans), vec![Some("PREC"), Some("NL"), None]);
}

#[test]
fn acq_lists_the_types_over_ms2() {
    for (term, want) in [(PREC, "PREC"), (NL, "NL"), (NG, "NG"), (EPI, "EMC")] {
        let sp: Vec<String> = (0..4)
            .map(|i| spectrum(i, 2, 1.0 + i as f64, term, "", Some(150.0 + i as f64)))
            .collect();
        assert_eq!(acq_of(mzml(&sp)), format!("\"{want}\""), "{want}");
    }
    // a file without any type is classified as before
    let sp: Vec<String> = (0..4)
        .map(|i| spectrum(i, 2, 1.0 + i as f64, "", "", Some(150.0 + i as f64)))
        .collect();
    assert_eq!(acq_of(mzml(&sp)), "\"MS2\"");
}

#[test]
fn a_mixed_file_splits_by_type() {
    let sp = vec![
        spectrum(0, 1, 1.0, "", "", None),
        spectrum(1, 2, 1.1, "", "", Some(150.0)),
        spectrum(2, 2, 1.2, PREC, "", Some(150.0)),
    ];
    let (idx, _) = index_of(mzml(&sp));
    let parts = file_parts(&idx.scans, false);
    let tags: Vec<&str> = parts.iter().map(|p| p.tag.as_str()).collect();
    assert_eq!(tags, vec!["MS1", "MS2", "PREC"]);
    let names: Vec<String> = parts.iter().map(|p| part_label(p, &idx.scans)).collect();
    assert_eq!(names, vec!["Full Scan", "DDA", "Precursor ion"]);
    assert!(mzlab_core::iteminfo::matches(
        &idx.scans[2],
        Some(&parts[2])
    ));
    assert!(!mzlab_core::iteminfo::matches(
        &idx.scans[1],
        Some(&parts[2])
    ));
    assert!(!mzlab_core::iteminfo::matches(
        &idx.scans[2],
        Some(&parts[1])
    ));
}

#[test]
fn an_index_without_types_keeps_20_columns() {
    let sp = vec![
        spectrum(0, 1, 1.0, "", "", None),
        spectrum(1, 2, 1.1, "", "", Some(150.0)),
    ];
    let bytes = mzml(&sp);
    let mut src = bytes.clone();
    let p = prepare(&mut src, bytes.len() as u64, "t.mzML").unwrap();
    let rows = String::from_utf8(p.table.scans_json.clone()).unwrap();
    assert!(!rows.contains("\"PREC\"") && rows.matches("\"scan=").count() == 2);
    let v: serde_json::Value = serde_json::from_str(&rows).unwrap();
    assert!(v
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r.as_array().unwrap().len() == 20));
}

/// Two neutral-loss experiments of one collision energy are two items, each with its loss, whether the file keeps the loss as a userParam (mzLab)
/// or as the selected ion (msconvert); the loss is never a precursor.
#[test]
fn neutral_loss_experiments_are_told_apart_by_their_loss() {
    let own =
        |l: f64| format!("{NL}<userParam name=\"constant neutral loss (Da)\" value=\"{l}\"/>");
    let ours: Vec<String> = (0..4)
        .map(|i| spectrum(i, 2, 1.0 + i as f64, &own([98.0, 44.5][i % 2]), "", None))
        .collect();
    let other: Vec<String> = (0..4)
        .map(|i| spectrum(i, 2, 1.0 + i as f64, NL, "", Some([98.0, 44.5][i % 2])))
        .collect();
    for sp in [ours, other] {
        let (mut idx, bytes) = index_of(mzml(&sp));
        assert!(idx
            .scans
            .iter()
            .all(|s| s.precursor.is_none() && s.iso.is_none()));
        assert!(idx.scans.iter().all(|s| s.ion(-1.0) == -1.0));
        let parts = file_parts(&idx.scans, false);
        let tags: Vec<&str> = parts.iter().map(|p| p.tag.as_str()).collect();
        assert_eq!(tags, ["NL 44.5", "NL 98"]);
        let names: Vec<String> = parts.iter().map(|p| part_label(p, &idx.scans)).collect();
        assert_eq!(names, ["Neutral loss 44.5", "Neutral loss 98"]);
        let n = |p| {
            idx.scans
                .iter()
                .filter(|s| mzlab_core::iteminfo::matches(s, Some(p)))
                .count()
        };
        assert_eq!((n(&parts[0]), n(&parts[1])), (2, 2));
        let end = idx.scans.last().map_or(0, |s| s.end);
        let size = bytes.len() as u64;
        let facts = facts_from(&mut Mzml::new(bytes, size), end, 0, false).unwrap();
        let whole = item_info(&mut idx, &facts, &Meta::default(), None).unwrap();
        for l in ["44.5", "98"] {
            assert!(
                whole.contains(&format!("{{\"prec\":null,\"shift\":{l},")),
                "{whole}"
            );
        }
        let info = item_info(&mut idx, &facts, &Meta::default(), Some(&parts[1])).unwrap();
        assert!(
            info.contains("\"precursors\":[]") && info.contains("\"shift\":98"),
            "{info}"
        );
    }
}

/// One loss next to another kind of scan: the plain tag (the one saved projects have), the loss in the name.
#[test]
fn a_single_loss_keeps_the_plain_tag() {
    let sp = vec![
        spectrum(0, 1, 1.0, "", "", None),
        spectrum(1, 2, 1.1, NL, "", Some(98.0)),
    ];
    let (idx, _) = index_of(mzml(&sp));
    let parts = file_parts(&idx.scans, false);
    assert_eq!(parts[1].tag, "NL");
    assert_eq!(part_label(&parts[1], &idx.scans), "Neutral loss 98");
}

/// `file#tag` of a file with several experiments at one level answers with the scans of that experiment alone; the experiments that own their level read the whole section.
#[test]
fn an_experiment_answers_with_its_own_scans() {
    let mut sp = vec![spectrum(0, 1, 0.5, "", "", None)];
    for i in 0..4 {
        let rt = 1.0 + i as f64;
        sp.push(spectrum(4 * i + 1, 2, rt, PREC, "", Some(150.0)));
        sp.push(spectrum(4 * i + 2, 2, rt + 0.1, NL, "", Some(44.0)));
        sp.push(spectrum(4 * i + 3, 2, rt + 0.2, NL, "", Some(98.0)));
        sp.push(spectrum(4 * i + 4, 2, rt + 0.3, "", "", Some(300.0)));
    }
    let (idx, bytes) = index_of(mzml(&sp));
    let tags: Vec<String> = file_parts(&idx.scans, false)
        .into_iter()
        .map(|p| p.tag)
        .collect();
    assert_eq!(tags, ["MS1", "MS2", "PREC", "NL 44", "NL 98"]);
    let ask = |r: &mut Routes<Vec<u8>>, path: &str, q: &str| {
        r.handle(path, &Query::parse(q)).unwrap().unwrap()
    };
    for (n, tag) in ["MS2", "PREC", "NL 44", "NL_98"].into_iter().enumerate() {
        let first = [4, 1, 2, 3][n];
        let mut r = Routes::new(index_of(bytes.clone()).0);
        let whole = r.idx.section_of(2, None).unwrap();
        r.idx.keep_part(tag);
        // the arrays of the file are those of every experiment: their sums do not name the scans of one
        let view = r.idx.section_of(2, None).unwrap();
        assert!(r.idx.whole_sums(whole).is_some() && r.idx.whole_sums(view).is_none());
        let list = ask(&mut r, "/api/scanlist", "level=2");
        let sid: Vec<String> = (0..4).map(|i| (first + 4 * i).to_string()).collect();
        assert!(
            list.contains(&format!("\"n\":4,\"sid\":[{}]", sid.join(","))),
            "{tag}: {list}"
        );
        let trace = ask(&mut r, "/api/chrom", "kind=tic&level=2");
        assert_eq!(
            trace.split("\"y\"").next().unwrap().matches(',').count(),
            4,
            "{tag}: {trace}"
        );
        assert_eq!(r.xic_raw(100.0, 0.5, 2).unwrap().1, [10.0; 4], "{tag}");
        let mut out = vec![0.0; 2 * r.xic_len(2)];
        assert_eq!(
            (r.xic_into(100.0, 0.5, 2, &mut out).unwrap(), out.len()),
            (4, 8),
            "{tag}"
        );
        let near = ask(&mut r, "/api/nearest_scan", "rt=3.14&level=2");
        assert!(
            near.contains(&format!("\"sid\":{}", first + 8)),
            "{tag}: {near}"
        );
        let mean = ask(&mut r, "/api/spectrum", "rt0=0&rt1=9&level=2&precursor=");
        assert!(
            mean.contains("\"scans\":4") && mean.contains("\"n\":4"),
            "{tag}: {mean}"
        );
        assert!(ask(&mut r, "/api/filters", "").contains("\"n\":4"), "{tag}");
        // the survey is not of this experiment, and stays readable
        assert!(
            ask(&mut r, "/api/scanlist", "level=1").contains("\"n\":1"),
            "{tag}"
        );
        // another reader of the same file (the slots of one file share its table) keeps the experiment
        assert_eq!(Routes::new(r.idx.over(Vec::new())).xic_len(2), 4, "{tag}");
    }
    for tag in ["", "MS1", "MRM", "NL 12"] {
        let mut r = Routes::new(index_of(bytes.clone()).0);
        r.idx.keep_part(tag);
        assert_eq!(r.xic_len(2), 16, "{tag}: every scan");
    }
}

/// A fixed loss, or the fixed product of a precursor-ion scan, is no precursor of a fragment.
#[test]
fn the_transitions_leave_the_fixed_ion_scans_out() {
    let sp = vec![
        spectrum(0, 2, 1.0, PREC, "", Some(150.0)),
        spectrum(1, 2, 1.1, NL, "", Some(98.0)),
        spectrum(2, 2, 1.2, "", "", Some(300.0)),
    ];
    let mut r = Routes::new(index_of(mzml(&sp)).0);
    let t = r.ms2_transitions(2).unwrap();
    assert!(
        t.contains("\"q1\":300") && !t.contains("\"q1\":150") && !t.contains("\"q1\":98"),
        "{t}"
    );
}

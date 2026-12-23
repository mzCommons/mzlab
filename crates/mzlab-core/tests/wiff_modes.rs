//! The matrix of the scan modes of a QTRAP against the synthetic pairs of `tools/wiff_modes.py`: what the `.wiff` reader does today with each mode, exactly
//! (read with level / precursor / CV type / TIC and BPC, or refused with `err.file.wiffScanType`, `code` C and `experiment` 1), never a panic. Whoever adds
//! a mode changes its entry in `modi.json`. Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::readers::{self, FileSet, Limits, Member};
use mzlab_core::wiff::{container, Wiff};
use serde_json::Value;

fn generate() -> Option<(PathBuf, Value)> {
    // one folder per call: the tests of this file run in parallel threads of one process and would write the same files
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let out = std::env::temp_dir().join(format!(
        "mzlab_wiff_modi_{}_{}",
        std::process::id(),
        CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_modes.py");
    let ok = Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_modes: python3 not available");
        return None;
    }
    let dir = out.join("modi");
    let json = serde_json::from_slice(&std::fs::read(dir.join("modi.json")).unwrap()).unwrap();
    Some((dir, json))
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// The cause of a refusal as one text: the keys of the readers module (`wiffScanType`, `wiffPeriods`, `wiffNeeds2`) spelled as the reference writes them, else `detail`.
fn detail(e: &mzlab_core::error::Error) -> String {
    let p = |n: &str| {
        e.params
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    match e.key {
        "err.file.wiffScanType" => format!(
            "scan type code {} (experiment {})",
            p("code"),
            p("experiment")
        ),
        "err.file.wiffPeriods" => format!("periods={}", p("periods")),
        "err.file.wiffNeeds2" => "wiff2".into(),
        k => {
            assert_eq!(k, "err.file.wiff");
            p("detail")
        }
    }
}

fn set(dir: &Path, name: &str) -> FileSet {
    let member = |file: String| {
        let bytes = std::fs::read(dir.join(&file)).unwrap();
        Member {
            name: file,
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }
    };
    FileSet {
        members: vec![
            member(format!("{name}.wiff")),
            member(format!("{name}.wiff.scan")),
        ],
    }
}

fn check(dir: &Path, tag: &str, sample: &Value) {
    let n = sample["n"].as_u64().unwrap() as u32;
    let want = &sample["oggi"];
    let ole = container(std::fs::read(dir.join(format!("{tag}.wiff"))).unwrap(), tag).unwrap();
    let mut scan = std::fs::read(dir.join(format!("{tag}.wiff.scan"))).unwrap();
    let got = Wiff::open(&ole, tag, Some(scan.len() as u64), n)
        .and_then(|w| w.run(&mut scan).map(|r| (w.polarity, r)));
    if want["esito"] == "rifiuto" {
        let err = got.err().unwrap_or_else(|| panic!("{tag}: read"));
        assert_eq!(detail(&err), want["detail"].as_str().unwrap(), "{tag}");
        return;
    }
    let (polarity, run) = got.unwrap_or_else(|e| panic!("{tag}: {}", e.key));
    assert_eq!(polarity, 1, "{tag}: polarity");
    // TIC and BPC as ProteoWizard lists them: a BPC for MRM, full scan, enhanced product-ion, precursor-ion and neutral-loss, a TIC only for MS3, none for the product ion (6) and SIM
    let traces: Vec<&str> = run
        .chromatograms
        .iter()
        .map(|c| c.id.as_str())
        .filter(|id| *id == "TIC" || *id == "BPC")
        .collect();
    let want_traces: Vec<&str> = want["tracce"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert_eq!(traces, want_traces, "{tag}: TIC and BPC");
    if let Some(b) = run.chromatograms.iter().find(|c| c.id == "BPC") {
        let bpc = nums(&want["bpc"]);
        assert_eq!(b.intensity.len(), bpc.len(), "{tag}: BPC points");
        assert!(
            (0..bpc.len()).all(|k| close(b.intensity[k], bpc[k])),
            "{tag}: BPC {:?} vs {bpc:?}",
            b.intensity
        );
    }
    assert_eq!(
        run.spectra.len() as u64,
        want["spettri"].as_u64().unwrap(),
        "{tag}: spectra"
    );
    if want["spettri"] == 0 {
        let tic = run.chromatograms.iter().filter(|c| c.id == "TIC").count();
        assert_eq!(tic, 1, "{tag}: TIC");
        assert_eq!(
            run.chromatograms.len() as u64,
            want["cromatogrammi"].as_u64().unwrap(),
            "{tag}: chromatograms"
        );
        return;
    }
    let (mz, it) = (nums(&want["mz"]), nums(&want["intensita"]));
    for (k, s) in run.spectra.iter().enumerate() {
        assert_eq!(
            s.id,
            format!("sample={n} period=1 cycle={} experiment=1", k + 1)
        );
        assert_eq!(s.level as u64, want["livello"].as_u64().unwrap(), "{tag}");
        assert_eq!(s.precursor, want["precursore"].as_f64(), "{tag}");
        if k == 0 {
            assert_eq!(s.mz.len(), mz.len(), "{tag}: points");
            assert!(
                (0..mz.len()).all(|j| close(s.mz[j], mz[j]) && close(s.intensity_f64(j), it[j])),
                "{tag}: values"
            );
        }
    }
}

/// The CV type of the spectra in the mzML: only precursor-ion and neutral-loss scans have one today.
fn check_cv(dir: &Path, tag: &str, cv: Option<&str>) {
    let mut l = readers::open(set(dir, tag), &Limits::sito()).unwrap();
    let xml = String::from_utf8(
        mzlab_core::readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap(),
    )
    .unwrap();
    for term in ["MS:1000341", "MS:1000326"] {
        assert_eq!(xml.contains(term), cv == Some(term), "{tag}: {term}");
    }
}

#[test]
fn every_mode_is_read_or_refused_exactly_as_the_matrix_says() {
    let Some((dir, modi)) = generate() else {
        return;
    };
    let modi = modi.as_object().unwrap();
    assert_eq!(modi.len(), 14);
    let mut read = Vec::new();
    for (tag, m) in modi {
        for sample in m["campioni"].as_array().unwrap() {
            check(&dir, tag, sample);
        }
        let today = &m["campioni"][0]["oggi"];
        if today["esito"] == "letto" {
            read.push(tag.as_str());
            if today["spettri"] != 0 {
                check_cv(&dir, tag, today["tipo"].as_str());
            }
        }
    }
    // the readable modes are the confirmed codes and the two SIM modes (read like a dense MRM block, not yet seen in a real file)
    let confirmed: Vec<&str> = modi
        .iter()
        .filter(|(_, m)| m["codice_confermato"] == true || m["futuro"]["sim"] == true)
        .map(|(s, _)| s.as_str())
        .collect();
    assert_eq!(confirmed, read);
    assert_eq!(
        read,
        ["EMS", "EPI", "ER", "MRM", "MS3", "NL", "PI", "PREC", "Q1", "Q1MI", "Q3MI"]
    );
}

/// The refused modes are refused through the registry too (the page's path), with the same detail.
#[test]
fn the_registry_refuses_the_same_modes_with_the_same_detail() {
    let Some((dir, modi)) = generate() else {
        return;
    };
    for (tag, m) in modi.as_object().unwrap() {
        let today = &m["campioni"][0]["oggi"];
        if today["esito"] == "rifiuto" {
            let err = readers::open(set(&dir, tag), &Limits::sito())
                .err()
                .unwrap_or_else(|| panic!("{tag}: opened"));
            assert_eq!(detail(&err), today["detail"].as_str().unwrap(), "{tag}");
        }
    }
}

/// The mzML of sample `c` (0-based) of the pair `name`, with the file name replaced so two pairs compare.
fn mzml(dir: &Path, name: &str, c: usize) -> String {
    let mut l = readers::open(set(dir, name), &Limits::sito()).unwrap();
    let xml = String::from_utf8(
        mzlab_core::readers_mzml::write(&mut *l, c, Vec::new(), &mut |_, _| {}).unwrap(),
    )
    .unwrap()
    .replace(name, "X");
    // the checksums differ: the two files differ in the scan-type code
    let mut parts: Vec<&str> = xml.split("name=\"SHA-1\" value=\"").collect();
    for p in parts.iter_mut().skip(1) {
        *p = &p[p.find('"').unwrap()..];
    }
    // the method document and the userParam of every spectrum name the experiment type of each file (Q1, EMS): the scans are what must match
    let mut xml = parts.concat();
    let tag = format!(
        "<userParam name=\"{}\" value=\"",
        mzlab_core::wiff::modes::SCAN_TYPE_PARAM
    );
    while let Some(a) = xml.find(&tag) {
        let b = a + xml[a..].find("/>").unwrap() + 2;
        xml.replace_range(a..b, "");
    }
    let key = format!("name=\"{}\"", mzlab_core::method::USERPARAM);
    match xml.find(&key) {
        Some(a) => {
            let a = xml[..a].rfind("<userParam").unwrap();
            let b = a + xml[a..].find("/>").unwrap() + 2;
            format!("{}{}", &xml[..a], &xml[b..])
        }
        None => xml,
    }
}

/// Q1 (code 0) is read as an EMS level-1 profile scan, also by the samples that take their method from Method1 (a batch run with one method).
#[test]
fn q1_reads_like_ems_and_the_method_one_fallback_serves_every_sample() {
    let Some((dir, modi)) = generate() else {
        return;
    };
    assert_eq!(modi["Q1"]["campioni"].as_array().unwrap().len(), 3);
    for sample in modi["Q1"]["campioni"].as_array().unwrap() {
        check(&dir, "Q1", sample);
    }
    let ole = container(std::fs::read(dir.join("Q1.wiff")).unwrap(), "Q1").unwrap();
    let mut scan = std::fs::read(dir.join("Q1.wiff.scan")).unwrap();
    for n in 1..=3 {
        let w = Wiff::open(&ole, "Q1", Some(scan.len() as u64), n).unwrap();
        assert_eq!(w.experiments.len(), 1, "sample {n}");
        assert_eq!(w.experiments[0].code, Some(0), "sample {n}");
        assert!(
            !w.variant(),
            "sample {n}: a 3200 QTRAP Q1 scan is not a variant"
        );
        let run = w.run(&mut scan).unwrap();
        assert!(run.spectra.iter().all(|s| s.level == 1 && s.profile));
    }
    // same content as EMS apart from the sample ids: header, spectra and TIC
    let (q1, ems) = (mzml(&dir, "Q1", 0), mzml(&dir, "EMS", 0));
    assert_eq!(q1, ems);
    assert_eq!(mzml(&dir, "Q1", 2).matches("<spectrum ").count(), 4);
    assert!(mzml(&dir, "Q1", 2).contains("sample=3 period=1 cycle=4 experiment=1"));
}

/// Q1MI and Q3MI (codes 1 and 3) give a TIC and one SIM chromatogram per ion, never an SRM one, through the registry too.
#[test]
fn sim_modes_give_one_sim_chromatogram_per_ion() {
    let Some((dir, modi)) = generate() else {
        return;
    };
    for tag in ["Q1MI", "Q3MI"] {
        let ions = modi[tag]["futuro"]["ioni"].as_array().unwrap().len();
        let mut l = readers::open(set(&dir, tag), &Limits::sito()).unwrap();
        let list = l.chromatograms(0).unwrap();
        let sim: Vec<_> = list
            .iter()
            .filter(|v| v.tipo == mzlab_core::mzml::ChromKind::Sic)
            .collect();
        assert_eq!(sim.len(), ions, "{tag}");
        assert!(list
            .iter()
            .all(|v| v.tipo != mzlab_core::mzml::ChromKind::Srm));
        assert!(sim[0]
            .id
            .starts_with("SIM SIC sample=1 period=1 experiment=1 transition=0"));
        assert!(sim[0].id.ends_with(" polarity=positive"), "{}", sim[0].id);
    }
}

/// Product-ion (PI, code 6) and EPI (code 11) scans are both MS2 scans of their precursor: the same routes answer them (channel, spectrum, scan list),
/// and only the experiment the scan table names tells them apart in the channels (as EMS and Q1 at level 1).
#[test]
fn pi_and_epi_are_both_ms2_and_only_their_experiment_tells_them_apart() {
    use mzlab_core::channels::Famiglia;
    use mzlab_core::idxread::Index;
    use mzlab_core::routes::{Query, Routes};
    let Some((dir, modi)) = generate() else {
        return;
    };
    for (name, level) in [("PI", 2), ("EPI", 2), ("EMS", 1), ("Q1", 1)] {
        let mut l = readers::open(set(&dir, name), &Limits::sito()).unwrap();
        let xml = mzlab_core::readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
        let tag = format!(
            "<userParam name=\"{}\" value=\"{name}\"/>",
            mzlab_core::wiff::modes::SCAN_TYPE_PARAM
        );
        let n = String::from_utf8_lossy(&xml).matches("<spectrum ").count();
        assert_eq!(
            String::from_utf8_lossy(&xml).matches(tag.as_str()).count(),
            n,
            "{name}: one scan type per spectrum"
        );
        let mut src = xml.clone();
        let p = mzlab_core::upload::prepare(&mut src, xml.len() as u64, "x.mzML").unwrap();
        let (idx, _) = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &xml, 64 << 20).unwrap();
        let len = idx.len() as u64;
        let idx = Index::open(idx, len).unwrap();
        assert!(
            idx.scans.iter().all(|s| s.scan_type() == Some(name)
                && s.kind_name().is_none()
                && s.level == level),
            "{name}: scan table"
        );
        let mut r = Routes::new(idx);
        let ch = r.canali();
        let ms: Vec<_> = ch.v.iter().filter(|c| c.famiglia == Famiglia::Ms).collect();
        assert_eq!(ms.len(), 1, "{name}: one channel");
        assert_eq!(
            (ms[0].sigla, ms[0].livello),
            (Some(name), level),
            "{name}: channel"
        );
        if level == 2 {
            let prec = modi[name]["campioni"][0]["oggi"]["precursore"]
                .as_f64()
                .unwrap();
            for route in ["/api/spectrum", "/api/scanlist"] {
                let q = format!("k=0&rt0=0&rt1=60&level=2&precursor={prec}");
                let got = r.handle(route, &Query::parse(&q)).unwrap();
                assert!(
                    got.is_some_and(|t| !t.is_empty()),
                    "{name}: {route} unanswered"
                );
            }
        }
    }
}

/// A neutral-loss scan selects no precursor and has no isolation window; its loss (Da) is kept as a userParam. A precursor-ion scan has
/// no precursor either: the m/z Q3 stays on is its product window, and the energy of its method is a userParam.
#[test]
fn neutral_loss_has_no_precursor_no_window_and_keeps_its_loss() {
    let Some((dir, _)) = generate() else {
        return;
    };
    let nl = mzml(&dir, "NL", 0);
    assert!(!nl.contains("<precursorList"), "NL: precursorList");
    assert!(!nl.contains("isolation window"), "NL: window");
    assert!(!nl.contains("selected ion m/z"), "NL: selected ion");
    let loss = format!(
        "name=\"{}\" value=\"217.3\"",
        mzlab_core::wiff::modes::LOSS_PARAM
    );
    assert!(nl.contains(&loss), "NL: loss kept");
    let pis = mzml(&dir, "PREC", 0);
    assert!(!pis.contains("<precursorList"), "PIS: precursorList");
    assert!(pis.contains("<productList count=\"1\">"), "PIS: list");
    assert!(
        pis.contains("name=\"isolation window target m/z\" value=\"184\""),
        "PIS: product"
    );
    // the activation belongs to a precursor: a product-ion scan has it
    let pi = mzml(&dir, "PI", 0);
    assert!(pi.contains("MS:1000422") && !pi.contains("MS:1000133"));
}

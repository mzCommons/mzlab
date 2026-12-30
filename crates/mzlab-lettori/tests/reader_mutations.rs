//! Structured mutations of valid synthetic files, one base per reader: cuts at every structural boundary, flipped bytes, numbers swapped for hostile ones (NaN, inf,
//! negative, huge), duplicated and removed elements. Every mutant is read end to end (index, every scan, headers, chromatograms, method, the mzML writer) on a thread with a
//! deadline: a panic, a hang or a non-finite number in the output is a finding. Deterministic seeds; `MZLAB_MUTAZIONI=N` multiplies the random rounds for a longer search.
#![cfg(feature = "tutte")]

mod common;
mod common_element;
mod common_exchange;
mod common_iarc;
mod common_imzml;
mod common_iontof;
mod common_isodat;
mod common_jcamp;
mod common_leco;
mod common_peak_text;
mod common_rare;
mod common_sqlite;
mod common_t2d;
mod common_traces;
mod common_uep;
mod common_waters;
mod common_xms;
#[path = "shared/mutants.rs"]
mod mutants;

use common::andi::{andi_chromatogram, andi_ms, FLAT_RUN};
use common::mzxml::{mzxml, run, FLAT};
use common::*;
use mutants::*;

#[test]
fn mzml_numpress_mutated() {
    let np = mzml_di(
        &scans(),
        Cod::Np {
            intensities: mzlab_core::numpress::Np::Pic,
            zlib: true,
        },
        None,
    );
    require_none(explore("mzml-np", vec![("x.mzML".into(), np)], 0, true));
}

#[test]
fn mzxml_mutated() {
    require_none(explore(
        "mzxml",
        vec![("x.mzXML".into(), mzxml(&run(), FLAT))],
        0,
        true,
    ));
}

#[test]
fn mzml_gz_mutated() {
    let gz = gz(&mzml_di(&scans(), Cod::Piano, None));
    require_none(explore("mzml-gz", vec![("x.mzML.gz".into(), gz)], 0, false));
}

#[test]
fn andi_mutated() {
    require_none(explore(
        "andi-ms",
        vec![("x.cdf".into(), andi_ms(&FLAT_RUN))],
        0,
        false,
    ));
    require_none(explore(
        "andi-cromato",
        vec![("x.cdf".into(), andi_chromatogram(40))],
        0,
        false,
    ));
}

#[test]
fn imzml_mutated() {
    for i in [
        common_imzml::Image::continuous(),
        common_imzml::Image::processed(),
    ] {
        let (x, b) = i.bytes();
        let both = vec![("x.imzML".to_string(), x), ("x.ibd".to_string(), b)];
        require_none(explore("imzml", both.clone(), 0, true));
        require_none(explore("imzml ibd", both, 1, false));
    }
}

#[test]
fn runs_of_one_file_mutated() {
    let hdf5 = |f: &str| std::fs::read(format!("tests/data/hdf5/{f}")).unwrap();
    let mut files = common_exchange::files();
    files.extend(common_jcamp::files());
    files.extend(common_peak_text::files());
    files.extend([common_isodat::all(), common_traces::files()].concat());
    files.extend([
        ("x.t2d", common_t2d::ms().bytes()),
        ("x.t2d", common_t2d::msms().bytes()),
        ("x.xms", common_xms::mrm().bytes()),
        ("x.xms", common_xms::full().bytes()),
        ("x.xms", common_xms::kinds().bytes()),
        (
            "x.uep",
            common_uep::package(&[common_uep::pair().remove(0)], common_uep::Ending::Index),
        ),
        ("x.peg", common_leco::old().bytes()),
        ("x.smp", common_leco::peg().smp()),
        ("x.smp", common_leco::profiles().bytes()),
        ("x.sms", common_xms::sms::run()),
        ("x.dat", common_element::run().bytes()),
        ("x.mbi", hdf5("synth.mbi")),
        ("x.mbi", hdf5("synth_plain.mbi")),
        ("x.h5", hdf5("synth.h5")),
        ("x.h5", hdf5("synth_areas.h5")),
        ("x.iarc", common_iarc::run()),
        ("fid.gcd", common::shimadzu_lss::gcd()),
    ]);
    files.extend(common_iontof::all());
    files.extend(common_rare::all());
    for (name, b) in files {
        require_none(explore(name, vec![(name.into(), b)], 0, false));
    }
}

#[test]
fn nu_mutated() {
    for k in 0..common_rare::nu().len() {
        let files = common_rare::nu();
        let files = files.into_iter().map(|(n, b)| (format!("line/{n}"), b));
        require_none(explore("nu", files.collect(), k, false));
    }
}

#[test]
fn shimadzu_mutated() {
    for (name, b) in [
        ("x.qgd", common::shimadzu::qgd(8)),
        ("x.lcd", common::shimadzu::lcd2020(8)),
    ] {
        require_none(explore(name, vec![(name.into(), b)], 0, false));
    }
}

#[test]
fn thermo_mutated() {
    let raw = common::thermo::Raw::tsq(63, 6).bytes();
    require_none(explore("thermo", vec![("x.raw".into(), raw)], 0, false));
}

#[test]
fn mzxml_nested_32_mutated() {
    let o = common::mzxml::Opz {
        a64: false,
        zlib: false,
        index: false,
        nested: true,
        attributes: false,
    };
    let b = mzxml(&common::mzxml::nest(&run()), o);
    require_none(explore(
        "mzxml-annidato",
        vec![("x.mzXML".into(), b)],
        0,
        true,
    ));
}

#[test]
fn mzml_gz_multimember_mutated() {
    let flat = mzml_di(&scans(), Cod::Piano, None);
    let meta = flat.len() / 2;
    let mut b = gz(&flat[..meta]);
    b.extend(gz(&flat[meta..]));
    require_none(explore("mzml-gz2", vec![("x.mzML.gz".into(), b)], 0, false));
}

#[test]
fn waters_mutated() {
    let mut file = common_waters::folder_file();
    // the analog traces: a `_CHROMS.INF` of two records and their traces (the second one cut below its 128-byte head)
    let mut inf = vec![0u8; 128];
    for n in ["Pressure A", "Pressure B"] {
        let mut r = vec![0u8; 85];
        let t = format!("{n}\0$CC$,1.0,0,0,100,psi");
        r[4..4 + t.len()].copy_from_slice(t.as_bytes());
        inf.extend(r);
    }
    let mut dat = vec![0u8; 128];
    for i in 0..5 {
        dat.extend((i as f32 * 0.5).to_le_bytes());
        dat.extend((100.0f32 + i as f32).to_le_bytes());
    }
    file.push(("_CHROMS.INF".into(), inf));
    file.push(("_CHRO001.DAT".into(), dat));
    file.push(("_CHRO002.DAT".into(), vec![0u8; 60]));
    for q in 0..file.len() {
        let e = format!("waters {}", file[q].0);
        require_none(explore(
            &e,
            file.clone(),
            q,
            file[q].0.ends_with(".TXT") || file[q].0.ends_with(".INF"),
        ));
    }
}

/// The layout file of an Agilent folder: the mutants reach `Layout::from_xsd_ext` (chained types, odd names).
#[test]
fn agilent_xsd_mutated() {
    let xsd = "<xs:complexType name=\"ScanRecordType\"><xs:element name=\"ScanID\" type=\"xs:int\"/>\
<xs:element name=\"Inner\" type=\"InnerType\"/><xs:element name=\"SpectrumOffset\" type=\"xs:long\"/></xs:complexType>\
<xs:complexType name=\"InnerType\"><xs:element name=\"A\" type=\"xs:double\"/><xs:element name=\"B\" type=\"xs:float\"/></xs:complexType>";
    let f = vec![
        (
            "x.D/AcqData/MSScan.xsd".to_string(),
            xsd.as_bytes().to_vec(),
        ),
        ("x.D/AcqData/MSScan.bin".to_string(), vec![0u8; 256]),
    ];
    require_none(explore("agilent xsd", f, 0, true));
}

#[test]
fn bruker_mutated() {
    let f = vec![
        (
            "x.d/analysis.tdf".to_string(),
            common_sqlite::minimal_tdf(3),
        ),
        ("x.d/analysis.tdf_bin".to_string(), common_sqlite::block2()),
    ];
    require_none(explore("bruker tdf", f.clone(), 0, false));
    require_none(explore("bruker bin", f, 1, false));
}

/// The site's own path for a plain mzML (scan table, `.mzidx`, chromatograms, parser): no panic, no hang, no NaN or infinite number passed on.
fn engine_mzml(b: &[u8]) -> Result<(), String> {
    let mut src = b.to_vec();
    let Ok(p) = mzlab_core::upload::prepare(&mut src, b.len() as u64, "x.mzML") else {
        return Ok(());
    };
    if let Some(r) = p
        .table
        .rt
        .iter()
        .chain(&p.table.tic)
        .find(|r| !r.is_finite())
    {
        return Err(format!("scan table RT/TIC {r}"));
    }
    let _ = mzlab_core::mzidx::build_mzml_to_vec(&p.table, b, 64 << 20);
    let mut m = mzlab_core::mzmlhead::Mzml::new(b.to_vec(), b.len() as u64);
    let _ = m.metadata();
    if let Ok(v) = m.chromatograms(0) {
        for c in &v {
            let Ok((t, y)) = m.chromatogram(c) else {
                continue;
            };
            if t.iter().chain(&y).any(|x| !x.is_finite()) {
                return Err(format!("chromatogram {} not finite", c.id));
            }
        }
    }
    let mut bad = None;
    let _ = mzlab_core::mzml::parse(std::io::Cursor::new(b), |it| {
        if let mzlab_core::mzml::Item::Spectrum(s) = it {
            let outside = !s.rt.is_finite()
                || s.mz.iter().any(|x| !x.is_finite())
                || s.intensity.iter().any(|x| !x.is_finite());
            if bad.is_none() && outside {
                bad = Some(format!("parse: spectrum {} not finite", s.index));
            }
        }
    });
    bad.map_or(Ok(()), Err)
}

#[test]
fn mutated_engine_mzml() {
    let flat = mzml_di(&scans(), Cod::Nudo, None);
    let mut case = Case(0x9E37_79B9_7F4A_7C15 ^ 0x6d6f746f7265);
    let mut found = Vec::new();
    for (name, m) in text_mutants(&flat, &mut case, rounds()) {
        if let Some(e) = watch(&format!("engine {name}"), move || engine_mzml(&m)) {
            found.push(e);
        }
    }
    require_none(found);
}

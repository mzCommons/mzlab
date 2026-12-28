//! A synthetic run of every reader, one member cut short or with its end left blank (an interrupted copy, a disk that reserved the space first): the reader refuses it,
//! says that something is missing, or gives all of the whole run. The silent cases found so far are in `KNOWN`, each with its reason: a new one fails, and so does an
//! entry that no longer happens. The runs are invented: they say how a reader fails, never that a format is understood.
#![cfg(feature = "tutte")]

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common;
mod common_axima;
mod common_baf;
mod common_element;
mod common_exchange;
mod common_fastflight;
mod common_flex;
mod common_ftms;
mod common_ims;
mod common_imzml;
mod common_iontof;
mod common_isodat;
mod common_jcamp;
mod common_leco;
mod common_peak_text;
mod common_rare;
mod common_seeds;
mod common_sqlite;
mod common_t2d;
mod common_thermo_multi_uv;
mod common_traces;
mod common_uep;
mod common_uimf;
mod common_waters;
mod common_xms;
mod common_yep;
#[path = "../../../fuzz/ingressi_lettori.rs"]
#[allow(dead_code)]
mod ingressi_lettori;

use mzlab_core::readers::{report, FileSet, Limits, Member, Reader};
use std::collections::{BTreeMap, BTreeSet};

/// The files of a run: name and bytes.
type Run = Vec<(String, Vec<u8>)>;

/// Places tried in each member, per damage.
const PLACES: usize = 48;

/// Damage that says nothing, by family, member and damage. `NO_COUNT`: the format holds no count and no end mark, so a shorter file is a whole one.
const NO_COUNT: &str = "nothing in the format says how much there was";
const OPEN: &str = "to fix (READER-SILENT-DAMAGE, #9130)";
/// A branch that is not merged yet stops this one: listed or gone, the test passes. The line goes when the branch is in.
const IN_WORK: &str = "SHORT-COPY-REST, #8839";
#[rustfmt::skip]
const KNOWN: &[(&str, &str, &str, &str)] = &[
    ("agilent", "IMSFrame.bin", "blank", OPEN),
    ("agilent", "MSD1.MS", "blank", OPEN),
    ("agilent", "MSMassCal.bin", "blank", OPEN),
    ("agilent", "MSMassCal.bin", "cut", OPEN),
    ("agilent", "MSPeak.bin", "blank", OPEN),
    ("agilent", "MSProfile.bin", "blank", OPEN),
    ("agilent", "MSScan.bin", "blank", OPEN),
    ("agilent", "data.ms", "blank", OPEN),
    ("agilent", "dataSim.ms", "blank", OPEN),
    ("andi", "cdf", "blank", OPEN),
    ("axima", "cal", "blank", OPEN),
    ("bruker", "analysis.tdf_bin", "blank", OPEN),
    ("bruker", "analysis.tsf_bin", "blank", OPEN),
    ("brukerflex", "fid", "blank", OPEN),
    ("brukerftms", "apexAcquisition.method", "blank", OPEN),
    ("brukerftms", "apexAcquisition.method", "cut", OPEN),
    ("brukerftms", "scan.xml", "blank", OPEN),
    ("brukerftms", "scan.xml", "cut", OPEN),
    ("brukerftms", "ser", "blank", OPEN),
    ("exchange", "dta", "cut", NO_COUNT),
    ("exchange", "mea", "blank", OPEN),
    ("exchange", "mgf", "cut", NO_COUNT),
    ("exchange", "ms1", "cut", NO_COUNT),
    ("exchange", "ms2", "cut", NO_COUNT),
    ("exchange", "pkl", "cut", NO_COUNT),
    ("exchange", "spc", "blank", OPEN),
    ("exchange", "txt", "cut", NO_COUNT),
    ("exchange", "xy", "cut", NO_COUNT),
    ("fastflight", "fft", "blank", OPEN),
    ("fastflight", "mzcal", "cut", OPEN),
    ("imzml", "ibd", "blank", OPEN),
    ("iontof", "ita", "blank", OPEN),
    ("iontof", "ita", "cut", OPEN),
    ("iontof", "itm", "blank", OPEN),
    ("iontof", "itm", "cut", OPEN),
    ("iontof", "itmx", "blank", OPEN),
    ("iontof", "itmx", "cut", OPEN),
    ("jcamp", "jdx", "blank", OPEN),
    ("jcamp", "jdx", "cut", OPEN),
    ("leco", "peg", "blank", OPEN),
    ("leco", "smp", "blank", OPEN),
    ("rare", "bin", "blank", OPEN),
    ("rare", "epos", "blank", OPEN),
    ("rare", "im", "blank", OPEN),
    ("rare", "mcd", "blank", OPEN),
    ("rare", "mcd", "cut", OPEN),
    ("rare", "op", "cut", OPEN),
    ("rare", "pos", "blank", OPEN),
    ("rare", "pos", "cut", NO_COUNT),
    ("rare", "sac", "blank", OPEN),
    ("rare", "xml", "blank", OPEN),
    ("rare", "xml", "cut", OPEN),
    ("shimadzu", "lcd", "blank", OPEN),
    ("shimadzu", "lcd", "cut", IN_WORK),
    ("shimadzu", "qgd", "blank", OPEN),
    ("thermo", "raw", "blank", OPEN),
    ("traces", "arw", "cut", NO_COUNT),
    ("traces", "ch", "blank", OPEN),
    ("traces", "gcd", "blank", OPEN),
    ("traces", "res", "blank", OPEN),
    ("waters", "_CHRO001.DAT", "blank", OPEN),
    ("waters", "_CHRO001.DAT", "cut", OPEN),
    ("waters", "_CHROMS.INF", "blank", OPEN),
    ("waters", "_FUNC001.IDX", "blank", OPEN),
    ("waters", "_FUNC002.DAT", "blank", OPEN),
    ("waters", "_FUNC002.IDX", "blank", OPEN),
    ("waters", "_FUNCTNS.INF", "blank", OPEN),
    ("waters", "_HEADER.TXT", "cut", OPEN),
    ("xms", "xms", "blank", OPEN),
];

/// What a reader gave: the points of every scan and trace by name, and whether it said that something is missing.
#[derive(Default, PartialEq)]
struct Given {
    scans: BTreeMap<String, (Vec<u64>, Vec<u32>)>,
    traces: BTreeMap<String, Vec<(u64, u64)>>,
    told: bool,
    /// The notes of the method document, which the page and the read report show.
    notes: BTreeSet<String>,
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// One sample of an open run; `None` when a part of it answers with an error, which is a way to tell.
fn sample(l: &mut dyn Reader, c: usize, g: &mut Given) -> Option<()> {
    for k in 0..l.index(c).ok()?.len() {
        let s = l.scan(c, k).ok()?;
        let y = s.intensity.iter().map(|x| x.to_bits()).collect();
        g.scans
            .insert(format!("{c} {k} {}", s.id), (bits(&s.mz), y));
    }
    for v in l.chromatograms(c).ok()? {
        let t = l.chromatogram(c, &v.id).ok()?;
        let points = bits(&t.time).into_iter().zip(bits(&t.intensity)).collect();
        g.traces.insert(format!("{c} {}", v.id), points);
    }
    let lost = l.losses(c).ok()?;
    g.told |= l.refused(c).is_some() || l.missing(c) > 0 || lost.partial();
    g.told |= !report::of_reader(l, c, &lost).contains("\"complete\":true");
    let doc = l.method(c).ok()?;
    let doc = mzlab_core::json::parse(doc.as_bytes()).ok()?;
    let notes = doc.get("warnings").map_or(&[][..], |w| w.arr());
    g.notes.extend(notes.iter().map(|n| format!("{n:?}")));
    Some(())
}

fn read(run: &Run) -> Option<Given> {
    let members = run.iter().map(|(name, b)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    });
    let set = FileSet {
        members: members.collect(),
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).ok()?;
    let mut g = Given::default();
    for c in 0..l.samples().len() {
        if sample(&mut *l, c, &mut g).is_none() {
            g.told = true;
        }
    }
    Some(g)
}

/// The names of the files in a seed of a family with a folder; empty for a family of one file.
fn folder(family: &str) -> &'static [&'static str] {
    use ingressi_lettori as names;
    match family {
        "agilent" => names::AGILENT,
        "axima" => names::AXIMA,
        "bruker" => names::BRUKER,
        "brukerbaf" => names::BRUKER_BAF,
        "brukerflex" => names::BRUKER_FLEX,
        "brukerftms" => names::BRUKER_FTMS,
        "brukeryep" => names::BRUKER_YEP,
        "fastflight" => names::FASTFLIGHT,
        "imzml" => names::IMZML,
        "sciex" => names::SCIEX,
        "waters" => names::WATERS,
        _ => &[],
    }
}

/// The files that `ingressi_lettori::pack` put in a seed: for each one the number of its name, its length (u32 LE) and its bytes.
fn unpack(names: &[&str], mut b: &[u8]) -> Run {
    let mut run = Run::new();
    while let Some((&[k, a, c, d, e], rest)) = b.split_first_chunk::<5>() {
        let (body, rest) = rest.split_at(u32::from_le_bytes([a, c, d, e]) as usize);
        run.push((names[usize::from(k)].to_string(), body.to_vec()));
        b = rest;
    }
    run
}

/// The files that a seed of `common_seeds` stands for: those of its folder, or the one file under the first ending that opens it.
fn files(family: &str, name: &str, b: &[u8]) -> Run {
    let names = folder(family);
    if !names.is_empty() {
        return unpack(names, b);
    }
    let own = name.split_once('.').map_or("", |(_, end)| end);
    let endings = [own, "raw", "h5", "mbi", "mz5", "mzMLb", "itm", "dx", "txt"];
    endings
        .into_iter()
        .map(|end| vec![(format!("x.{end}"), b.to_vec())])
        .find(|run| read(run).is_some())
        .unwrap_or_else(|| panic!("{family} {name}: no ending opens it"))
}

fn runs() -> Vec<(&'static str, Run)> {
    let mut v: Vec<(&str, Run)> = common_seeds::all()
        .into_iter()
        // a method has no data to lose
        .filter(|(_, name, _)| !name.ends_with(".meth"))
        .map(|(family, name, b)| (family, files(family, name, &b)))
        .collect();
    let thermo = mzlab_rawsynth::set::files().into_iter();
    v.extend(thermo.map(|f| ("thermo", vec![("x.raw".to_string(), f.bytes)])));
    v
}

/// The end of the name of a member that the damages of `KNOWN` are listed under: its ending, or the whole name in a folder.
fn label(name: &str) -> &str {
    let file = name.rsplit('/').next().unwrap_or(name);
    file.strip_prefix("x.").unwrap_or(file)
}

/// The damages of `run` that give other data and say nothing: (member, damage), with the first place of each.
fn silent(run: &Run) -> BTreeMap<(String, &'static str), String> {
    let whole = read(run).expect("the whole run opens");
    let mut found = BTreeMap::new();
    for q in 0..run.len() {
        let len = run[q].1.len();
        for at in (0..PLACES).map(|k| len * k / PLACES + k % 4) {
            for damage in ["cut", "blank"] {
                let mut copy = run.clone();
                match damage {
                    "cut" => copy[q].1.truncate(at),
                    _ => copy[q].1.iter_mut().skip(at).for_each(|b| *b = 0),
                }
                let Some(g) = (copy != *run).then(|| read(&copy)).flatten() else {
                    continue;
                };
                if !g.told
                    && g.notes.is_subset(&whole.notes)
                    && (g.scans != whole.scans || g.traces != whole.traces)
                {
                    let key = (label(&run[q].0).to_string(), damage);
                    found
                        .entry(key)
                        .or_insert_with(|| format!("at {at} of {len}"));
                }
            }
        }
    }
    found
}

#[test]
fn a_damaged_run_is_told_or_known() {
    let jobs = std::sync::Mutex::new(runs());
    let found = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some((family, run)) = jobs.lock().unwrap().pop() else {
                    break;
                };
                for ((member, damage), place) in silent(&run) {
                    let key = (family.to_string(), member, damage.to_string());
                    found.lock().unwrap().entry(key).or_insert(place);
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let known: BTreeSet<_> = KNOWN
        .iter()
        .map(|(f, m, d, _)| (f.to_string(), m.to_string(), d.to_string()))
        .collect();
    let new: Vec<_> = found.iter().filter(|(k, _)| !known.contains(*k)).collect();
    let gone: Vec<_> = KNOWN
        .iter()
        .filter(|(f, m, d, why)| {
            let key = (f.to_string(), m.to_string(), d.to_string());
            *why != IN_WORK && !found.contains_key(&key)
        })
        .collect();
    assert!(new.is_empty(), "silent, not in KNOWN: {new:#?}");
    assert!(
        gone.is_empty(),
        "no longer silent, take out of KNOWN: {gone:#?}"
    );
}

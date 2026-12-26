//! The readers of the vendor files, one module `.wasm` per family of formats (docs/agenti/readers-module.md): the engine (`mzlab-wasm`) carries none of this crate.
//! The readers of a family sit in `src/<family>/` behind the Cargo feature of the same name and implement `mzlab_core::readers::Lettore`; variants of the readers that live
//! in `mzlab-core` sit behind its `estesi` feature, which this crate turns on and the engine leaves off.
use mzlab_core::error::{Error, Result};
use mzlab_core::readers::{self, Fiducia, FileSet, Limits, Reader, ReaderEntry};

#[cfg(any(feature = "andi", feature = "tutte"))]
pub mod andi;
#[cfg(any(
    feature = "bruker",
    feature = "brukerbaf",
    feature = "uimf",
    feature = "tutte"
))]
pub mod bruker;
#[cfg(any(feature = "brukerbaf", feature = "tutte"))]
pub mod brukerbaf;
#[cfg(any(feature = "brukerflex", feature = "tutte"))]
pub mod brukerflex;
#[cfg(any(feature = "brukeryep", feature = "tutte"))]
pub mod brukeryep;
#[cfg(any(feature = "misc", feature = "rare", feature = "tutte"))]
pub mod exchange;
pub mod folder;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
pub mod hdf5;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
pub mod mbi;
#[cfg(any(feature = "mzpeak", feature = "tutte"))]
pub mod mzpeak;
#[cfg(any(feature = "mzpeak-write", feature = "tutte"))]
pub mod mzpeak_write;
pub use mzlab_core::readers_finite as finite;
#[cfg(any(feature = "iontof", feature = "tutte"))]
pub mod iontof;
#[cfg(any(feature = "jcamp", feature = "tutte"))]
pub mod jcamp;
pub mod json;
pub mod not_carried;
#[cfg(any(
    feature = "aperti",
    feature = "hdf5",
    feature = "mzpeak",
    feature = "mzxml",
    feature = "tutte"
))]
pub mod open;
#[cfg(any(
    feature = "aperti",
    feature = "hdf5",
    feature = "mzpeak",
    feature = "mzxml",
    feature = "shimadzu",
    feature = "tutte"
))]
pub mod order;
pub mod pair;
#[cfg(any(feature = "rare", feature = "tutte"))]
pub mod rare;
#[cfg(feature = "tutte")]
mod renamed;
#[cfg(any(feature = "shimadzu", feature = "tutte"))]
pub mod shimadzu;
pub mod srm;
#[cfg(any(feature = "t2d", feature = "tutte"))]
pub mod t2d;
mod textcopy;
#[cfg(any(
    feature = "hdf5",
    feature = "uimf",
    feature = "iontof",
    feature = "rare",
    feature = "tutte"
))]
mod tof_frames;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
pub mod tofwerk;
#[cfg(any(feature = "uimf", feature = "tutte"))]
pub mod uimf;
#[cfg(any(feature = "waters", feature = "tutte"))]
pub mod waters;
#[cfg(any(feature = "xms", feature = "tutte"))]
pub mod xms;
#[cfg(any(
    feature = "aperti",
    feature = "hdf5",
    feature = "mzpeak",
    feature = "mzxml",
    feature = "mzpeak-write",
    feature = "zstd",
    feature = "tutte"
))]
pub mod zstd_hook;

#[cfg(any(feature = "aperti", feature = "mzpeak-write", feature = "tutte"))]
mod zstd_array;

// The readers of each family, one `static` per `ReaderEntry` of the registry; a family without readers yet is born with its own package.
#[cfg(any(feature = "aperti", feature = "tutte"))]
static ENTRY_MZML_NUMPRESS: ReaderEntry = open::mzml_numpress::ENTRY;
#[cfg(any(feature = "mzxml", feature = "tutte"))]
static ENTRY_MZDATA: ReaderEntry = open::mzdata::ENTRY;
#[cfg(any(feature = "aperti", feature = "tutte"))]
static ENTRY_MZML_XML: ReaderEntry = open::mzml_xml::ENTRY;
#[cfg(any(feature = "mzxml", feature = "tutte"))]
static ENTRY_MZXML: ReaderEntry = open::mzxml::ENTRY;
#[cfg(any(feature = "aperti", feature = "tutte"))]
static ENTRY_MZML_GZ: ReaderEntry = open::mzml_gz::ENTRY;
#[cfg(any(feature = "aperti", feature = "tutte"))]
static ENTRY_MZML_ENC: ReaderEntry = open::mzml_enc::ENTRY;
// the page gunzips an mzXML.gz itself (OPFS): only the app and the CLI carry this voice, so the module `aperti` keeps its size
#[cfg(feature = "tutte")]
static ENTRY_MZXML_GZ: ReaderEntry = open::mzml_gz::ENTRY_MZXML;
#[cfg(all(feature = "wrapped", not(target_arch = "wasm32")))]
static ENTRY_MZML_WRAPPED: ReaderEntry = open::mzml_wrapped::ENTRY;
#[cfg(any(feature = "aperti", feature = "tutte"))]
static ENTRY_IMZML: ReaderEntry = open::imzml::ENTRY;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
static ENTRY_MZMLB: ReaderEntry = hdf5::mzmlb::ENTRY;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
static ENTRY_MZ5: ReaderEntry = hdf5::mz5::ENTRY;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
static ENTRY_MBI: ReaderEntry = mbi::reader::ENTRY;
#[cfg(any(feature = "hdf5", feature = "tutte"))]
static ENTRY_TOFWERK: ReaderEntry = tofwerk::reader::ENTRY;
#[cfg(any(feature = "iontof", feature = "tutte"))]
static ENTRY_IONTOF: ReaderEntry = iontof::reader::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_ATOMPROBE: ReaderEntry = rare::atomprobe::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_MIBI: ReaderEntry = rare::mibi::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_HYPERION: ReaderEntry = rare::hyperion::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_NU: ReaderEntry = rare::nu::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_CAMECA: ReaderEntry = rare::cameca::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_QUADSTAR: ReaderEntry = rare::quadstar::ENTRY;
#[cfg(any(feature = "rare", feature = "tutte"))]
static ENTRY_SHRIMP: ReaderEntry = rare::shrimp::ENTRY;
#[cfg(any(feature = "mzpeak", feature = "tutte"))]
static ENTRY_MZPEAK: ReaderEntry = mzpeak::ENTRY;
#[cfg(any(feature = "andi", feature = "tutte"))]
static ENTRY_ANDI: ReaderEntry = andi::ms::ENTRY;
#[cfg(any(feature = "jcamp", feature = "tutte"))]
static ENTRY_JCAMP: ReaderEntry = jcamp::reader::ENTRY;
#[cfg(any(feature = "agilent", feature = "tutte"))]
static ENTRY_AGILENT: ReaderEntry = mzlab_core::agilent::reader::ENTRY;
#[cfg(any(feature = "sciex", feature = "tutte"))]
static ENTRY_SCIEX: ReaderEntry = mzlab_core::wiff::reader::ENTRY;
#[cfg(any(feature = "shimadzu", feature = "tutte"))]
static ENTRY_SHIMADZU: ReaderEntry = shimadzu::ENTRY;
#[cfg(any(feature = "thermo", feature = "tutte"))]
static ENTRY_THERMO: ReaderEntry = mzlab_core::rawreader::ENTRY;
#[cfg(any(feature = "thermo", feature = "tutte"))]
static ENTRY_THERMO_METH: ReaderEntry = mzlab_core::methreader::ENTRY;
#[cfg(any(feature = "bruker", feature = "tutte"))]
static ENTRY_BRUKER_TDF: ReaderEntry = bruker::tdf::ENTRY;
#[cfg(any(feature = "bruker", feature = "tutte"))]
static ENTRY_BRUKER_TSF: ReaderEntry = bruker::tdf::ENTRY_TSF;
#[cfg(any(feature = "brukerbaf", feature = "tutte"))]
static ENTRY_BRUKER_BAF: ReaderEntry = brukerbaf::reader::ENTRY;
#[cfg(any(feature = "brukerflex", feature = "tutte"))]
static ENTRY_BRUKER_FLEX: ReaderEntry = brukerflex::reader::ENTRY;
#[cfg(any(feature = "t2d", feature = "tutte"))]
static ENTRY_T2D: ReaderEntry = t2d::reader::ENTRY;
#[cfg(any(feature = "xms", feature = "tutte"))]
static ENTRY_XMS: ReaderEntry = xms::reader::ENTRY;
#[cfg(any(feature = "uimf", feature = "tutte"))]
static ENTRY_UIMF: ReaderEntry = uimf::reader::ENTRY;
#[cfg(any(feature = "brukeryep", feature = "tutte"))]
static ENTRY_BRUKER_YEP: ReaderEntry = brukeryep::reader::ENTRY;
#[cfg(any(feature = "waters", feature = "tutte"))]
static ENTRY_WATERS: ReaderEntry = waters::ENTRY;

/// The name of the family this build serves (`"tutte"` for the desktop app and for tests).
pub fn famiglia() -> &'static str {
    if cfg!(feature = "tutte") {
        "tutte"
    } else if cfg!(feature = "agilent") {
        "agilent"
    } else if cfg!(feature = "sciex") {
        "sciex"
    } else if cfg!(feature = "thermo") {
        "thermo"
    } else if cfg!(feature = "aperti") {
        "aperti"
    } else if cfg!(feature = "misc") {
        "misc"
    } else if cfg!(feature = "mzxml") {
        "mzxml"
    } else if cfg!(feature = "andi") {
        "andi"
    } else if cfg!(feature = "hdf5") {
        "hdf5"
    } else if cfg!(feature = "mzpeak") {
        "mzpeak"
    } else if cfg!(feature = "waters") {
        "waters"
    } else if cfg!(feature = "shimadzu") {
        "shimadzu"
    } else if cfg!(feature = "bruker") {
        "bruker"
    } else if cfg!(feature = "brukerflex") {
        "brukerflex"
    } else if cfg!(feature = "brukerbaf") {
        "brukerbaf"
    } else if cfg!(feature = "uimf") {
        "uimf"
    } else if cfg!(feature = "brukeryep") {
        "brukeryep"
    } else {
        ""
    }
}

/// The formats of the families that are on: `agilent` and `sciex` repeat the ones of the engine's registry (and serve their variants), `thermo` is the only home of the `.raw` reader of the web engine (the desktop app has it in the core with the default features).
pub fn registry() -> Vec<&'static ReaderEntry> {
    let entries: &[Option<&'static ReaderEntry>] = &[
        #[cfg(any(feature = "aperti", feature = "tutte"))]
        Some(&ENTRY_MZML_NUMPRESS),
        #[cfg(any(feature = "mzxml", feature = "tutte"))]
        Some(&ENTRY_MZXML),
        #[cfg(any(feature = "mzxml", feature = "tutte"))]
        Some(&ENTRY_MZDATA),
        #[cfg(any(feature = "aperti", feature = "tutte"))]
        Some(&ENTRY_MZML_XML),
        #[cfg(any(feature = "aperti", feature = "tutte"))]
        Some(&ENTRY_MZML_GZ),
        #[cfg(any(feature = "aperti", feature = "tutte"))]
        Some(&ENTRY_MZML_ENC),
        #[cfg(feature = "tutte")]
        Some(&ENTRY_MZXML_GZ),
        #[cfg(all(feature = "wrapped", not(target_arch = "wasm32")))]
        Some(&ENTRY_MZML_WRAPPED),
        #[cfg(any(feature = "aperti", feature = "tutte"))]
        Some(&ENTRY_IMZML),
        #[cfg(any(feature = "hdf5", feature = "tutte"))]
        Some(&ENTRY_MZMLB),
        #[cfg(any(feature = "hdf5", feature = "tutte"))]
        Some(&ENTRY_MZ5),
        #[cfg(any(feature = "hdf5", feature = "tutte"))]
        Some(&ENTRY_MBI),
        #[cfg(any(feature = "hdf5", feature = "tutte"))]
        Some(&ENTRY_TOFWERK),
        #[cfg(any(feature = "iontof", feature = "tutte"))]
        Some(&ENTRY_IONTOF),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_ATOMPROBE),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_MIBI),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_HYPERION),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_NU),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_CAMECA),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_QUADSTAR),
        #[cfg(any(feature = "rare", feature = "tutte"))]
        Some(&ENTRY_SHRIMP),
        #[cfg(any(feature = "mzpeak", feature = "tutte"))]
        Some(&ENTRY_MZPEAK),
        #[cfg(any(feature = "andi", feature = "tutte"))]
        Some(&ENTRY_ANDI),
        #[cfg(any(feature = "jcamp", feature = "tutte"))]
        Some(&ENTRY_JCAMP),
        #[cfg(any(feature = "agilent", feature = "tutte"))]
        Some(&ENTRY_AGILENT),
        #[cfg(any(feature = "sciex", feature = "tutte"))]
        Some(&ENTRY_SCIEX),
        #[cfg(any(feature = "shimadzu", feature = "tutte"))]
        Some(&ENTRY_SHIMADZU),
        #[cfg(any(feature = "thermo", feature = "tutte"))]
        Some(&ENTRY_THERMO),
        #[cfg(any(feature = "thermo", feature = "tutte"))]
        Some(&ENTRY_THERMO_METH),
        #[cfg(any(feature = "bruker", feature = "tutte"))]
        Some(&ENTRY_BRUKER_TDF),
        #[cfg(any(feature = "bruker", feature = "tutte"))]
        Some(&ENTRY_BRUKER_TSF),
        #[cfg(any(feature = "brukerbaf", feature = "tutte"))]
        Some(&ENTRY_BRUKER_BAF),
        #[cfg(any(feature = "brukerflex", feature = "tutte"))]
        Some(&ENTRY_BRUKER_FLEX),
        #[cfg(any(feature = "uimf", feature = "tutte"))]
        Some(&ENTRY_UIMF),
        #[cfg(any(feature = "t2d", feature = "tutte"))]
        Some(&ENTRY_T2D),
        #[cfg(any(feature = "xms", feature = "tutte"))]
        Some(&ENTRY_XMS),
        #[cfg(any(feature = "brukeryep", feature = "tutte"))]
        Some(&ENTRY_BRUKER_YEP),
        #[cfg(any(feature = "waters", feature = "tutte"))]
        Some(&ENTRY_WATERS),
    ];
    entries.iter().flatten().copied().collect()
}

/// The reader of `registro` that is surest of `fs` (the first among equals; like `readers::riconosci_in`, which takes a slice and not this list).
pub fn riconosci(fs: &mut FileSet) -> Option<&'static ReaderEntry> {
    let mut best: Option<(Fiducia, &'static ReaderEntry)> = None;
    for v in registry()
        .into_iter()
        .filter(|v| v.contratto == readers::CONTRATTO)
    {
        let f = (v.riconosci)(fs);
        if f > Fiducia::No && best.is_none_or(|(b, _)| f > b) {
            best = Some((f, v));
        }
    }
    best.map(|(_, v)| v)
}

/// Opens `fs` with the reader that recognises it, as it is (the sessions of the modules: the engine decides itself what it does with SRM scans), except
/// a Thermo `.raw` (a TSQ keeps its SRM transitions only as scans) and the formats only this crate reads: their reader gives such transitions as
/// chromatograms (`srm::SrmFromScans`). Every reader
/// answers through `finite::Finished`: a NaN or infinite number of the file is an error, not a value.
pub fn open_bare(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    open_as(fs, limits, false, None)
}

/// `open_bare` for a listing: a SCIEX pair is read from its container and index alone (`wiff::reader::open_listing`).
fn open_as(
    mut fs: FileSet,
    limits: &Limits,
    listing: bool,
    only: Option<Option<u32>>,
) -> Result<Box<dyn Reader>> {
    let name = fs
        .members
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_default();
    let bytes = fs.members.iter().map(|m| m.dim).sum();
    let copied = textcopy::undo(&mut fs);
    #[cfg(feature = "tutte")]
    let known = riconosci(&mut fs).or_else(|| renamed::by_content(&mut fs));
    // the page looks at the content itself, before it chooses the module (`upload-helpers.js`)
    #[cfg(not(feature = "tutte"))]
    let known = riconosci(&mut fs);
    let Some(v) = known else {
        return Err(refusal(&mut fs, name));
    };
    // only a build with the SCIEX reader names it: the other families must not pull it in
    #[cfg(any(feature = "sciex", feature = "tutte"))]
    let sciex = (listing || only.is_some()) && v.id == mzlab_core::wiff::reader::ENTRY.id;
    #[cfg(not(any(feature = "sciex", feature = "tutte")))]
    let sciex = {
        let _ = (listing, only);
        false
    };
    let mut l = if sciex {
        #[cfg(any(feature = "sciex", feature = "tutte"))]
        {
            if listing {
                mzlab_core::wiff::reader::open_listing(fs, limits)?
            } else {
                mzlab_core::wiff::reader::open_only_id(fs, limits, only.flatten())?
            }
        }
        #[cfg(not(any(feature = "sciex", feature = "tutte")))]
        unreachable!()
    } else {
        (v.open)(fs, limits)?
    };
    let wrap = match l.format() {
        readers::Format::ThermoRaw => srm::has_srm_scans(&mut *l, 0),
        // the engine has no reader of its own for these: it never builds the traces
        readers::Format::Altro(_) => !listing,
        _ => false,
    };
    if wrap {
        l = Box::new(srm::SrmFromScans::new(l));
    }
    let mut l = finite::Finished::new(l).of_size(bytes);
    l.text_copy = copied;
    Ok(Box::new(l))
}

/// The extensions that name one format read only by this crate: a file so named that no reader takes is a cut or damaged copy, not another format (`.mzML`, `.mzML.gz`,
/// `.wiff` and the folders are left out: the engine reads the plain ones, a `.wiff` needs its pair, a folder member is named by its folder).
const ONLY_HERE: [&str; 23] = [
    ".imzml",
    ".mzxml",
    ".mzxml.gz",
    ".cdf",
    ".nc",
    ".qgd",
    ".lcd",
    ".raw",
    ".wiff.scan",
    ".uimf",
    ".mbi",
    ".h5",
    ".t2d",
    ".jpf",
    ".jdx",
    ".xms",
    ".itm",
    ".ita",
    ".itmx",
    ".itax",
    ".epos",
    ".mcd",
    ".sac",
];

/// The open format a file is of whatever its name, from its start.
fn open_kind(head: &[u8]) -> Option<&'static str> {
    let has = |t: &str| head.windows(t.len()).any(|w| w == t.as_bytes());
    if has("<mzXML") {
        Some("mzXML")
    } else if has("<mzML") || has("<indexedmzML") {
        Some("mzML")
    } else if head.starts_with(b"CDF\x01") || head.starts_with(b"CDF\x02") {
        Some("CDF")
    } else {
        None
    }
}

/// Why no reader takes `fs`: a member named like a format of the registry that is empty (`err.file.empty`), or whose start is not that of its format
/// (`err.file.notThisFormat`, a cut or damaged copy; `err.file.renamed` when it is an mzML, mzXML or CDF this build does not read); anything else is `err.file.notAccepted` (the engine of the site then asks the readers module).
fn refusal(fs: &mut FileSet, name: String) -> Error {
    let short = |n: &str| n.rsplit(['/', '\\']).next().unwrap_or(n).to_string();
    for i in 0..fs.members.len() {
        let kind = open_kind(&fs.testa(i, 4096));
        let m = &fs.members[i];
        let n = m.name.to_ascii_lowercase();
        let all_of_them = estensioni();
        let Some(e) = all_of_them
            .iter()
            .filter(|e| n.ends_with(**e))
            .max_by_key(|e| e.len())
        else {
            continue;
        };
        if m.dim == 0 {
            return Error::new("err.file.empty").with("name", short(&m.name));
        }
        if let Some(kind) = kind.filter(|k| !n.contains(&k.to_ascii_lowercase()) && *e != ".nc") {
            return Error::new("err.file.renamed")
                .with("name", short(&m.name))
                .with("kind", kind);
        }
        if ONLY_HERE.contains(e) {
            // a `.wiff.scan` has no signature of its own: its pair is refused for the `.wiff` beside it, which is the file to name (only a build with
            // the SCIEX reader knows the extension, and only there is `FileSet::find`, with its Unicode tables, already in the module)
            #[cfg(any(feature = "sciex", feature = "tutte"))]
            let pair = fs.find(".wiff").filter(|_| *e == ".wiff.scan");
            #[cfg(not(any(feature = "sciex", feature = "tutte")))]
            let pair: Option<usize> = None;
            let (m, e) = pair
                .and_then(|i| fs.members.get(i))
                .map_or((m, *e), |w| (w, ".wiff"));
            return Error::new("err.file.notThisFormat")
                .with("name", short(&m.name))
                .with("ext", e)
                .with("size", m.dim);
        }
    }
    Error::new("err.file.notAccepted").with("name", name)
}

/// Opens `fs` with the reader that recognises it; the SRM traces of scans with an SRM filter become chromatograms (`srm::SrmFromScans`).
pub fn open(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    Ok(Box::new(srm::SrmFromScans::new(open_bare(fs, limits)?)))
}

/// `open` for a listing (`readers::list_samples`): the dataset is read as far as its index and no further where the reader can (a `.wiff.scan` is not read).
/// Not wrapped in `SrmFromScans`: it probes the scans of every sample, which a listing must not do (a refused sample would fail the whole file).
pub fn open_listing(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    open_as(fs, limits, true, None)
}

/// `open_bare` for the engine of the site, which reads a SCIEX pair through the `sciex` module (`natives/open.rs` of `mzlab-wasm`): `listing` reads the pair from its container and
/// index alone, `sample` decodes the blocks of the injection at that position alone (the index builder of one injection), as the engine's own reader does; other formats open as `open_bare`.
#[cfg(any(feature = "sciex", feature = "tutte"))]
pub fn open_bare_part(
    mut fs: FileSet,
    limits: &Limits,
    listing: bool,
    sample: Option<usize>,
) -> Result<Box<dyn Reader>> {
    match sample {
        Some(c)
            if riconosci(&mut fs).is_some_and(|v| v.id == mzlab_core::wiff::reader::ENTRY.id) =>
        {
            Ok(Box::new(finite::Finished::new(
                mzlab_core::wiff::reader::open_only(fs, limits, Some(c))?,
            )))
        }
        _ => open_as(fs, limits, listing, None),
    }
}

/// `open` for a route that reads the sample of id `id` only (`None`: the first): a SCIEX pair decodes the scan blocks of that injection alone (the others are listed and built when asked),
/// any other format opens as `open` does.
pub fn open_sample(fs: FileSet, limits: &Limits, id: Option<u32>) -> Result<Box<dyn Reader>> {
    Ok(Box::new(srm::SrmFromScans::new(open_as(
        fs,
        limits,
        false,
        Some(id),
    )?)))
}

/// Every extension of the registry of this build, without repeats.
pub fn estensioni() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for e in registry().iter().flat_map(|v| v.estensioni.iter().copied()) {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// Why the engine does not do for sample `c` of `l`: `"srm"` when its SRM traces exist only as scans, `"variant"` when the file is of an instrument or a scan type the engine's reader
/// was not written for (SCIEX other than the 3200 QTRAP, scheduled MRM), in sample `c` or in any other sample: the page hands the whole pair to one reader.
pub fn reasons(l: &mut dyn Reader, c: usize) -> Vec<&'static str> {
    let mut m = Vec::new();
    if srm::has_srm_scans(l, c) {
        m.push("srm");
    }
    #[cfg(feature = "sciex")]
    if l.variant(c) || (0..l.samples().len()).any(|k| k != c && l.variant(k)) {
        m.push("variant");
    }
    m
}

/// Why the engine does not do for the dataset `fs` (before it is opened): `"variant"` when it is an Agilent `.D` of a variant the engine's reader cannot read the
/// points of (QqQ MRM, Q-TOF profile or time-of-flight spectra, compressed spectra), so that the page does not try the engine first.
#[cfg(any(feature = "agilent", feature = "tutte"))]
pub fn reasons_together(fs: &mut FileSet) -> Vec<&'static str> {
    let mut m = Vec::new();
    if mzlab_core::agilent::reader::variant(fs) {
        m.push("variant");
    }
    m
}

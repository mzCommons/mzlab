//! The family `shimadzu`: LabSolutions / GCMSsolution files, OLE2 containers read with `mzlab_core::ole`. `.qgd` (GC/MS, `GCMS Raw Data`) and `.lcd` of a single quadrupole (`Mass Raw Data`:
//! scans and SIM) and of a triple quadrupole (`TLM Raw Data`: MRM as SRM chromatograms, product-ion scans as MS2 spectra), and of a Q-TOF (`QTFL RawData`, `qtof`) and of an ion trap TOF (`TTFL Raw Data`, `ittof`).
//! Written from the files themselves (stream layout in docs/agenti/shimadzu.md); the Apache-2.0 crate `openszraw` was read to learn where the streams are, not copied.

mod dir;
mod ittof;
mod lc_program;
mod load;
mod lss;
mod meta;
mod mrm;
mod pda;
mod product;
mod profile;
mod prop;
mod qtof;
mod reader;
mod rec;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::method_fields::Field;
use mzlab_core::ole::Ole;
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, Sample, CONTRATTO};

use load::{Data, Fam};
use lss::Lss;
use meta::Meta;

/// The counts as `f64`, only when an `f32` cannot hold one of them: the site decides by the same rule (`transport::decode_scansione`), so its mzML has the same bytes.
fn wide(y: impl Iterator<Item = u64> + Clone) -> Option<Vec<f64>> {
    y.clone()
        .any(|v| f64::from(v as f32) != v as f64)
        .then(|| y.map(|v| v as f64).collect())
}

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "shimadzu",
    contratto: CONTRATTO,
    estensioni: &[".qgd", ".lcd", ".gcd"],
    riconosci: recognize,
    open,
};

/// What a container holds, from the names of its directory (a storage can be there and empty: the data are told by `carica::scegli`). `Ignoto` and `Rotto`: a `.qgd`/`.lcd`
/// that is an OLE2 container of other storages (another instrument's data), or whose directory lies beyond its end: refused with what was found, or as `err.file.cutShort` when its header points past the end (a cut copy).
enum Content {
    Data,
    QTof,
    ItTof,
    LcOnly,
    Ignoto(String),
    Broken,
}

fn content(names: &[String]) -> Option<Content> {
    let ha = |n: &str| names.iter().any(|x| x == n);
    if load::families().iter().any(|f| ha(f.storage())) {
        Some(Content::Data)
    } else if ha("QTFL RawData") {
        Some(Content::QTof)
    } else if ha(ittof::STORAGE) {
        Some(Content::ItTof)
    } else if ha(lss::STORAGE) {
        Some(Content::LcOnly)
    } else {
        None
    }
}

/// The member of `fs` that is a Shimadzu container, and what it holds; failing that, a `.qgd`/`.lcd` OLE2 container it cannot read the data of.
fn find(fs: &mut FileSet) -> Option<(usize, Content)> {
    (0..fs.members.len())
        .find_map(|i| {
            let c = content(&dir::names(&mut fs.members[i])?)?;
            Some((i, c))
        })
        .or_else(|| (0..fs.members.len()).find_map(|i| Some((i, other(&mut fs.members[i])?))))
}

/// A member named `.qgd`/`.lcd` that starts as an OLE2 container: the storages of its root (`Ignoto`), or `Rotto` when its directory cannot be followed.
fn other(m: &mut mzlab_core::readers::Member) -> Option<Content> {
    let n = m.name.to_ascii_lowercase();
    if !ENTRY.estensioni.iter().any(|e| n.ends_with(e)) || !dir::ole(m) {
        return None;
    }
    Some(match dir::names(m) {
        Some(v) => Content::Ignoto(
            v.iter()
                .skip(1)
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        ),
        None => Content::Broken,
    })
}

fn recognize(fs: &mut FileSet) -> Fiducia {
    match find(fs) {
        Some((_, Content::Data | Content::QTof | Content::ItTof | Content::LcOnly)) => {
            Fiducia::Si
        }
        Some((_, Content::Ignoto(_) | Content::Broken)) => Fiducia::Forse,
        None => Fiducia::No,
    }
}

fn refusal(detail: &str) -> Error {
    Error::new("err.file.shimadzu").with("detail", detail)
}

/// A copy cut before its directory (its header points past the end, `Ole::header_cut`): the same notice as a cut found after `open`.
fn cut_before(m: &mut mzlab_core::readers::Member) -> Option<Error> {
    let mut h = vec![0u8; m.dim.min(512) as usize];
    m.data.read_at(0, &mut h).ok()?;
    let need = Ole::header_cut(&h).filter(|&n| n > m.dim)?;
    Some(
        Error::new("err.file.cutShort")
            .with("name", &m.name)
            .with("size", m.dim)
            .with("needed", need),
    )
}

/// A copy cut short (its header and directory whole) opens with the records it holds, the rest is counted (`missing`, `warn.file.truncated`); one that lost a
/// stream the index of the records needs would open with no scans, unsaid, and is refused as cut short.
fn index_whole(ole: &Ole, fam: Fam, need: u64, m: &mzlab_core::readers::Member) -> Result<()> {
    let g = fam.storage();
    let lost = |n: &str| ole.is_lost(&format!("{g}/{n}"));
    // the index of the records is rebuilt from the records (`rec::rebuild`) for `.qgd` and `Mass Raw Data`; the times and the TIC cannot be, and `TLM Raw Data` needs its index
    let rebuilt = fam != Fam::Tlm;
    let needs: &[&str] = if rebuilt {
        &["Retention Time", "TIC Data"]
    } else {
        &["Spectrum Index", "Retention Time", "TIC Data"]
    };
    if needs.iter().any(|n| lost(n)) {
        return Err(Error::new("err.file.cutShort")
            .with("name", &m.name)
            .with("size", m.dim)
            .with("needed", need));
    }
    Ok(())
}

/// The file name without its folder, as the other readers keep it.
fn base_name(n: &str) -> String {
    n.rsplit(['/', '\\']).next().unwrap_or(n).to_string()
}

/// The Q-TOF storage holds spectra (`Profile Data` or `Centroid Data` with bytes), whatever the other storages say.
fn holds_qtof(ole: &Ole) -> bool {
    ["Profile Data", "Centroid Data"].iter().any(|n| {
        ole.read(&format!("QTFL RawData/{n}"))
            .is_some_and(|b| !b.is_empty())
    })
}

/// What the method says of the records: how the axis of the profile scans was confirmed, and the records not read.
fn records_told(d: &Data, meta: &mut Meta) {
    if let Some(a) = &d.axis {
        // the axis is worked out, not written in the file: the method says from what
        meta.fields.push(Field::new(
            "shimadzu:Mass Raw Data/Status",
            "profileAxis",
            format!(
                "m/z {} to {}, confirmed by {} of {} ions of the centroid scans",
                a.low, a.high, a.agree, a.ions
            ),
        ));
    }
    if d.profiles > 0 {
        meta.warnings.push(format!(
            "{} profile scans not read: no centroid scan of the file confirms the m/z of their samples",
            d.profiles
        ));
    }
    if d.unreadable > d.profiles {
        meta.warnings.push(format!(
            "{} of {} records not decoded",
            d.unreadable - d.profiles,
            d.records
        ));
    }
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let refused = fs.not_accepted();
    let (i, c) = find(&mut fs).ok_or(refused)?;
    match &c {
        Content::Ignoto(v) => {
            return Err(refusal(&format!(
                "not a LabSolutions/GCMSsolution data file (storages: {v})"
            )))
        }
        Content::Broken => {
            let m = &mut fs.members[i];
            if let Some(e) = cut_before(m) {
                return Err(e);
            }
            let d = m.dim;
            return Err(refusal(&format!("the file is cut short or damaged: its directory lies beyond its {d} bytes; copy the whole file again")));
        }
        _ => {}
    }
    let mut m = fs.members.swap_remove(i);
    // the container and the raw stream are both in memory
    limits.fits(m.dim.saturating_mul(2))?;
    let mut data = Vec::new();
    data.try_reserve_exact(m.dim as usize)
        .map_err(|_| Error::memory_budget())?;
    data.resize(m.dim as usize, 0);
    m.data.read_at(0, &mut data)?;
    let ole = Ole::open(data, &m.name, limits)?;
    let cut = ole.cut_short();
    let fam = load::choose(&ole);
    if fam.is_none() && ittof::holds(&ole) {
        let r = ittof::open(ole, (base_name(&m.name), m.dim), cut, limits)?;
        return Ok(Box::new(r));
    }
    // a Q-TOF `.lcd` has the empty `Mass Raw Data`/`TLM Raw Data` storages of every `.lcd` next to a full `QTFL RawData`
    if fam.is_none() && holds_qtof(&ole) {
        let r = qtof::open(ole, (base_name(&m.name), m.dim), cut, limits)?;
        return Ok(Box::new(r));
    }
    let Some(fam) = fam else {
        return without_masses(ole, &m, limits);
    };
    if let Some(need) = cut {
        index_whole(&ole, fam, need, &m)?;
    }
    let mut d = load::load(&ole, fam, limits)?;
    let mut meta = meta::collect(&ole, fam);
    let lss = Lss::read(&ole, &mut meta, limits)?;
    d.cromat.extend(lss.traces(d.cromat.len()));
    records_told(&d, &mut meta);
    Ok(reader(&ole, &m, fam, d, lss, meta))
}

/// A run without mass spectra: a `.gcd`, or a `.lcd` of an LC alone.
fn without_masses(
    ole: Ole,
    m: &mzlab_core::readers::Member,
    limits: &Limits,
) -> Result<Box<dyn Reader>> {
    let mut meta = meta::collect(&ole, Fam::Lss);
    let lss = Lss::read(&ole, &mut meta, limits)?;
    if lss.is_empty() {
        return Err(match ole.cut_short() {
            Some(need) => Error::new("err.file.cutShort")
                .with("name", &m.name)
                .with("size", m.dim)
                .with("needed", need),
            None => refusal("the file holds no mass spectra and no trace of a detector"),
        });
    }
    let d = Data {
        cromat: lss.traces(0),
        ..Data::default()
    };
    Ok(reader(&ole, m, Fam::Lss, d, lss, meta))
}

fn reader(
    ole: &Ole,
    m: &mzlab_core::readers::Member,
    fam: Fam,
    d: Data,
    lss: Lss,
    meta: Meta,
) -> Box<dyn Reader> {
    let name = base_name(&m.name);
    Box::new(ShimadzuReader {
        samples: vec![Sample {
            id: 0,
            name: name.clone(),
            scansioni: d.indice.len(),
            size: None,
        }],
        sha1: ole.sha1_hex(),
        name,
        dim: m.dim,
        fam,
        d,
        lss,
        meta,
        cut: ole.cut_short().is_some(),
        streams: (ole.lost_streams(), ole.paths_list().count()),
    })
}

pub struct ShimadzuReader {
    name: String,
    dim: u64,
    sha1: String,
    fam: Fam,
    samples: Vec<Sample>,
    d: Data,
    lss: Lss,
    meta: Meta,
    /// The copy is cut short: the records that do not decode are the ones past the end of the file, not damaged ones.
    cut: bool,
    /// Streams of the container past the cut and all its streams: a lost one that is not a record (an instrument name, a method) is told as a cut.
    streams: (usize, usize),
}

impl ShimadzuReader {
    fn one(&self, c: usize) -> Result<()> {
        (c == 0)
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn id(&self) -> (&str, u64, &str) {
        (&self.name, self.dim, &self.sha1)
    }
}

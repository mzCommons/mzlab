//! The `.mcf` containers of flexControl and flexImaging (docs/agenti/bruker-flex.md): `Storage.mcf_idx` names the containers and the program, `<guid>_N.mcf_idx` the place of the blobs
//! of `<guid>_N.mcf`. A spectrum is two blobs with one GUID, its parameters and its counts, and a third in another container, its calibration.

use super::blob::{Blob, Value};
use super::broken;
use super::calib::Law;
use super::params::Params;
use crate::bruker::sqlite_min::{Sqlite, Val};
use crate::brukerbaf::blocks::packed;
use mzlab_core::error::{Error, Result};
use mzlab_core::readers::{FileSet, Limits, Member};
use std::collections::{BTreeMap, HashMap};

pub const STORAGE: &str = "Storage.mcf_idx";

/// Kinds of a blob in `ContainerIndex`.
const COUNTS: i64 = 258;
const PARAMETERS: i64 = 259;
/// Kind of an object in `SandboxMember`: the names of the parameters.
const NAMES: i64 = 520;
/// `Relations`: from a calibration to the spectrum it is of.
const CALIBRATES: i64 = 4;
/// `SandboxInfo`: what the instrument wrote, not a result made from it.
const RAW: i64 = 1;
/// The largest blob read that is not of counts: a real one is under 20 kB.
const MAX_BLOB: u64 = 4 << 20;
/// A parameter only the flex series has: a rapifleX run names its acquisition engine as the program, not flexControl.
const OWN_PARAMETER: &str = "NTBCal";

type Guid = (i64, i64);

/// A blob: the member that holds it, its offset and its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    member: usize,
    at: u64,
    size: u64,
}

/// The blobs of one spectrum.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrum {
    guid: Guid,
    parameters: Option<Place>,
    counts: Option<Place>,
    calibration: Option<Place>,
}

/// The names of the parameters by their number.
pub type Names = HashMap<i64, String>;

pub struct Container {
    pub names: Names,
    /// In the order of the file.
    pub spectra: Vec<Spectrum>,
    /// The members read: the indexes and the containers.
    pub members: Vec<usize>,
}

/// Is `fs` a run whose spectra are in containers? Other Bruker runs have such files beside their `analysis.*` for the results alone.
pub fn is_one(fs: &FileSet) -> bool {
    let others = [
        "analysis.tdf",
        "analysis.tsf",
        "analysis.baf",
        "analysis.yep",
    ];
    fs.find(STORAGE).is_some() && others.iter().all(|n| fs.find(n).is_none())
}

/// Reads the tables of the database `members[i]` with `f`; the member stays as it was.
fn tables<T>(
    members: &mut [Member],
    i: usize,
    limits: &Limits,
    f: impl FnOnce(&mut Sqlite) -> Result<T>,
) -> Result<T> {
    let m = &mut members[i];
    let data = std::mem::replace(&mut m.data, Box::new(Vec::<u8>::new()));
    let mut db = Sqlite::open(data, m.dim, None, limits)?;
    let out = f(&mut db);
    m.data = db.into_main();
    out
}

/// Gives `f` the columns `want` of each row of `table`; a table that is not there has no rows.
fn rows<const N: usize>(
    db: &mut Sqlite,
    table: &str,
    want: [&str; N],
    mut f: impl FnMut([&Val; N]),
) -> Result<()> {
    let Some(t) = db.table(table).cloned() else {
        return Ok(());
    };
    let at = want.map(|n| t.col(n));
    db.rows(&t, |r| {
        f(at.map(|c| c.and_then(|c| r.get(c)).unwrap_or(&Val::Null)));
        Ok(true)
    })
}

fn guid(a: &Val, b: &Val) -> Option<Guid> {
    a.i64().zip(b.i64())
}

/// What `Storage.mcf_idx` says: the program that wrote the run, and the numbers of the containers with raw data.
fn storage(db: &mut Sqlite) -> Result<(bool, Vec<i64>)> {
    let mut flex = false;
    rows(db, "DataSources", ["ProgramName"], |[name]| {
        flex |= name
            .text()
            .is_some_and(|n| n.to_ascii_lowercase().contains("flex"));
    })?;
    let mut raw = Vec::new();
    let columns = ["sandboxGuidA", "sandboxGuidB", "sandboxType"];
    rows(db, "SandboxInfo", columns, |[a, b, kind]| {
        raw.extend(guid(a, b).filter(|_| kind.i64() == Some(RAW)));
    })?;
    let mut streams = Vec::new();
    let columns = ["Stream", "SandboxGuidA", "SandboxGuidB"];
    rows(db, "ListStreams", columns, |[n, a, b]| {
        streams.extend(
            n.i64()
                .filter(|_| guid(a, b).is_some_and(|g| raw.contains(&g))),
        );
    })?;
    streams.sort_unstable();
    Ok((flex, streams))
}

/// What the index of one container says.
#[derive(Default)]
struct Index {
    /// Kind, place and GUID of each blob.
    blobs: Vec<(Guid, i64, Place)>,
    names: Vec<Guid>,
    /// The calibration of each spectrum.
    calibrations: Vec<(Guid, Guid)>,
}

impl Index {
    fn read(db: &mut Sqlite, member: usize) -> Result<Index> {
        let mut x = Index::default();
        let columns = ["GuidA", "GuidB", "BlobResType", "Offset", "BlobSize"];
        rows(db, "ContainerIndex", columns, |[a, b, kind, at, size]| {
            let n = |v: &Val| v.i64().and_then(|n| u64::try_from(n).ok());
            let place = n(at)
                .zip(n(size))
                .map(|(at, size)| Place { member, at, size });
            if let (Some(g), Some(k), Some(p)) = (guid(a, b), kind.i64(), place) {
                x.blobs.push((g, k, p));
            }
        })?;
        let columns = ["ObjectGuidA", "ObjectGuidB", "ObjectResType"];
        rows(db, "SandboxMember", columns, |[a, b, kind]| {
            x.names
                .extend(guid(a, b).filter(|_| kind.i64() == Some(NAMES)));
        })?;
        let columns = [
            "FromGuidA",
            "FromGuidB",
            "ToGuidA",
            "ToGuidB",
            "RelationType",
        ];
        rows(db, "Relations", columns, |[a, b, c, d, kind]| {
            let pair = guid(c, d).zip(guid(a, b));
            x.calibrations
                .extend(pair.filter(|_| kind.i64() == Some(CALIBRATES)));
        })?;
        Ok(x)
    }
}

impl Container {
    pub fn open(fs: &mut FileSet, limits: &Limits) -> Result<Container> {
        let main = fs.find(STORAGE).ok_or_else(|| fs.not_accepted())?;
        let (flex, streams) = tables(&mut fs.members, main, limits, storage)?;
        let mut c = Container {
            names: Names::new(),
            spectra: Vec::new(),
            members: vec![main],
        };
        let mut spectra: BTreeMap<Guid, usize> = BTreeMap::new();
        let mut calibrations: HashMap<Guid, Guid> = HashMap::new();
        let mut blobs: HashMap<Guid, Place> = HashMap::new();
        let mut names = Vec::new();
        for n in streams {
            let file = |end: &str| {
                let end = format!("_{n}.{end}");
                fs.find(&end).ok_or_else(|| {
                    let folder = fs.members[main]
                        .name
                        .rsplit_once(['/', '\\'])
                        .map_or("", |x| x.0);
                    Error::new("err.file.brukerNoBin")
                        .with("name", folder)
                        .with("file", format!("*{end}"))
                })
            };
            let (index, data) = (file("mcf_idx")?, file("mcf")?);
            c.members.extend([index, data]);
            let x = tables(&mut fs.members, index, limits, |db| Index::read(db, data))?;
            limits.ok_entries((x.blobs.len() + blobs.len()) as u64)?;
            for (g, kind, place) in x.blobs {
                let k = match kind {
                    COUNTS | PARAMETERS => *spectra.entry(g).or_insert_with(|| {
                        c.spectra.push(Spectrum {
                            guid: g,
                            parameters: None,
                            counts: None,
                            calibration: None,
                        });
                        c.spectra.len() - 1
                    }),
                    _ => {
                        blobs.insert(g, place);
                        continue;
                    }
                };
                match kind {
                    COUNTS => c.spectra[k].counts = Some(place),
                    _ => c.spectra[k].parameters = Some(place),
                }
            }
            names.extend(x.names);
            calibrations.extend(x.calibrations);
        }
        for s in &mut c.spectra {
            s.calibration = calibrations
                .get(&s.guid)
                .and_then(|g| blobs.get(g))
                .copied();
        }
        for place in names.iter().filter_map(|g| blobs.get(g)) {
            let b = place.bytes(&mut fs.members, limits)?;
            let (r, v) = Blob::read(&b)?;
            for d in r.list(&v, "Declarations") {
                if let (Some(Value::Int(key)), Some(Value::Text(name))) =
                    (r.field(d, "Key"), r.field(d, "PermanentName"))
                {
                    c.names.insert(*key, name.clone());
                }
            }
        }
        if !flex && !c.names.values().any(|n| n == OWN_PARAMETER) {
            return Err(fs.not_accepted());
        }
        Ok(c)
    }
}

impl Place {
    fn bytes(&self, members: &mut [Member], limits: &Limits) -> Result<Vec<u8>> {
        let m = &mut members[self.member];
        if self.at.checked_add(self.size).is_none_or(|end| end > m.dim) {
            return Err(broken(format!("{} is cut short", m.name)));
        }
        limits.fits(self.size)?;
        let mut b = vec![0; self.size as usize];
        m.data.read_at(self.at, &mut b)?;
        Ok(b)
    }

    fn small(self) -> Result<Place> {
        (self.size <= MAX_BLOB)
            .then_some(self)
            .ok_or_else(|| broken("a blob is too large"))
    }
}

impl Spectrum {
    /// The GUID as Windows writes it, which `ID_raw` has too.
    pub fn id(&self) -> String {
        let mut b = [0u8; 16];
        b[..8].copy_from_slice(&self.guid.0.to_le_bytes());
        b[8..].copy_from_slice(&self.guid.1.to_le_bytes());
        // the first three groups are little-endian numbers
        const ORDER: [usize; 16] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut s = String::new();
        for (i, k) in ORDER.into_iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                s.push('-');
            }
            s.push_str(&format!("{:02x}", b[k]));
        }
        s
    }

    /// The parameters under the names of `acqus`.
    pub fn params(&self, members: &mut [Member], names: &Names, limits: &Limits) -> Result<Params> {
        let place = self
            .parameters
            .ok_or_else(|| broken("a spectrum with no parameters"))?;
        let b = place.small()?.bytes(members, limits)?;
        let (r, v) = Blob::read(&b)?;
        let mut list = Vec::new();
        for group in ["IntValues", "DoubleValues", "StringValues"] {
            for one in r.list(&v, group) {
                let Some(Value::Int(key)) = r.field(one, "Key") else {
                    continue;
                };
                let text = match r.field(one, "Value") {
                    Some(Value::Int(i)) => i.to_string(),
                    Some(Value::Real(x)) => x.to_string(),
                    // the state of the calibration is a whole document, which the calibration blob repeats
                    Some(Value::Text(t)) if !t.starts_with("<?xml") => t.trim().to_string(),
                    _ => continue,
                };
                list.extend(names.get(key).map(|n| (n.clone(), text)));
            }
        }
        Ok(Params::of(list))
    }

    /// The constants of the calibration; `None` when the run has none for this spectrum.
    pub fn law(&self, members: &mut [Member], limits: &Limits) -> Result<Option<Law>> {
        let Some(place) = self.calibration else {
            return Ok(None);
        };
        let b = place.small()?.bytes(members, limits)?;
        let (r, v) = Blob::read(&b)?;
        let t = r
            .field(&v, "Transformator")
            .ok_or_else(|| broken("a calibration with no constants"))?;
        let names = ["TimeDelay", "TimeBase", "C0", "C1", "C2", "C3", "DM"];
        let mut n = names.map(|n| r.number(t, n));
        // a law without the cubic term has no such fields
        for last in &mut n[5..] {
            last.get_or_insert(0.0);
        }
        let mut all = [0.0; 7];
        for (to, from) in all.iter_mut().zip(n) {
            *to = from
                .filter(|v| v.is_finite())
                .ok_or_else(|| broken("the constants of a calibration"))?;
        }
        Ok(Some(Law(all)))
    }

    pub fn counts(&self, members: &mut [Member], limits: &Limits) -> Result<Vec<i32>> {
        let place = self
            .counts
            .ok_or_else(|| broken("a spectrum with no counts"))?;
        let b = place.bytes(members, limits)?;
        let (r, v) = Blob::read(&b)?;
        let Some(Value::Bytes(at)) = r.field(&v, "Intensities") else {
            return Err(broken("the counts are not packed"));
        };
        let y = packed(&b[at.clone()], limits)?;
        // the blob says how many the counts are and the largest one, or -1 when nobody looked for it
        let most = y.iter().copied().fold(0.0, f64::max);
        let says =
            |name: &str, found: f64| r.number(&v, name).is_none_or(|n| n < 0.0 || n == found);
        if !says("UncompressedPoints", y.len() as f64)
            || !says("MaxIntensity", most)
            || most > f64::from(i32::MAX)
        {
            return Err(broken("the counts are not those the file declares"));
        }
        Ok(y.into_iter().map(|v| v as i32).collect())
    }
}

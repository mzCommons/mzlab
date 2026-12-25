//! A netCDF-3 file, read only (classic `CDF\x01` and 64-bit offset `CDF\x02`; the format of the Unidata documentation, "The NetCDF File Format"): the header (`numrecs`, dimensions, global
//! attributes, variables with their attributes) and the data of a variable, big-endian, record variables included. Every number read from the file (name lengths, counts, dimensions, offsets)
//! is checked against `Limiti` and against the size of the file before it allocates or reads. netCDF-4 (HDF5) is `err.file.netcdf4`.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::Limits;

mod counts;
mod pieces;

/// The bytes of the window the header is read through.
const WINDOW: u64 = 1 << 16;
/// The longest name of a dimension, attribute or variable.
const NAME_MAX: u64 = 1 << 12;
const TAG_DIM: u32 = 0x0A;

const TAG_VAR: u32 = 0x0B;
const TAG_ATT: u32 = 0x0C;

impl Kind {
    fn da(n: u32) -> Result<Kind> {
        Ok(match n {
            1 => Kind::Byte,
            2 => Kind::Char,
            3 => Kind::Short,
            4 => Kind::Int,
            5 => Kind::Float,
            6 => Kind::Double,
            _ => return Err(broken("unknown nc_type")),
        })
    }
    pub fn width(self) -> u64 {
        match self {
            Kind::Byte | Kind::Char => 1,
            Kind::Short => 2,
            Kind::Int | Kind::Float => 4,
            Kind::Double => 8,
        }
    }
    /// Appends to `out` the values of the big-endian elements of `b` (a whole number of them): the type is matched once for the piece, not for each element.
    fn values(self, b: &[u8], out: &mut Vec<f64>) {
        match self {
            Kind::Byte => out.extend(b.iter().map(|&x| f64::from(x as i8))),
            Kind::Char => out.extend(b.iter().map(|&x| f64::from(x))),
            Kind::Short => out.extend(
                b.chunks_exact(2)
                    .map(|x| f64::from(i16::from_be_bytes([x[0], x[1]]))),
            ),
            Kind::Int => out.extend(
                b.chunks_exact(4)
                    .map(|x| f64::from(i32::from_be_bytes([x[0], x[1], x[2], x[3]]))),
            ),
            Kind::Float => out.extend(
                b.chunks_exact(4)
                    .map(|x| f64::from(f32::from_be_bytes([x[0], x[1], x[2], x[3]]))),
            ),
            Kind::Double => out.extend(
                b.chunks_exact(8)
                    .map(|x| f64::from_be_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]])),
            ),
        }
    }

    /// One big-endian value of this type.
    fn value(self, b: &[u8]) -> f64 {
        let a = |n: usize| -> [u8; 8] {
            let mut x = [0u8; 8];
            x[..n].copy_from_slice(&b[..n]);
            x
        };
        match self {
            Kind::Byte => f64::from(b[0] as i8),
            Kind::Char => f64::from(b[0]),
            Kind::Short => f64::from(i16::from_be_bytes([b[0], b[1]])),
            Kind::Int => f64::from(i32::from_be_bytes([b[0], b[1], b[2], b[3]])),
            Kind::Float => f64::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]])),
            Kind::Double => f64::from_be_bytes(a(8)),
        }
    }
}

/// The most bytes of a variable held at once when it is decoded.
const PIECE: usize = 1 << 18;

impl Cur<'_> {
    fn bytes(&mut self, n: u64) -> Result<Vec<u8>> {
        if n > self.limits.byte || self.pos.checked_add(n).is_none_or(|f| f > self.dim) {
            return Err(broken("header runs past the end of the file"));
        }
        let (a, f) = (self.pos, self.pos + n);
        if a < self.base || f > self.base + self.buf.len() as u64 {
            let l = n.max(WINDOW).min(self.dim - a);
            self.buf = vec![0u8; usize::try_from(l).map_err(|_| Error::memory_budget())?];
            self.data.read_at(a, &mut self.buf)?;
            self.base = a;
        }
        self.pos = f;
        let i = (a - self.base) as usize;
        Ok(self.buf[i..i + n as usize].to_vec())
    }
    fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// An offset: 32 bits in the classic format, 64 in the other.
    fn offset(&mut self, v64: bool) -> Result<u64> {
        if v64 {
            let b = self.bytes(8)?;
            Ok(u64::from_be_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))
        } else {
            self.u32().map(u64::from)
        }
    }
    fn fill(&mut self, n: u64) -> Result<()> {
        self.bytes((4 - n % 4) % 4).map(drop)
    }
    fn name(&mut self) -> Result<String> {
        let n = u64::from(self.u32()?);
        if n > NAME_MAX {
            return Err(broken("name too long"));
        }
        let b = self.bytes(n)?;
        self.fill(n)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    /// The tag and the count of a list (`ABSENT` is two zeros).
    fn list(&mut self, tag: u32) -> Result<usize> {
        let (t, n) = (self.u32()?, self.u32()?);
        if t == 0 && n == 0 {
            return Ok(0);
        }
        if t != tag {
            return Err(broken("unexpected tag in the header"));
        }
        // every entry of a list takes at least four bytes: a count past that is damage, not a file too big for memory
        if u64::from(n) > (self.dim - self.pos.min(self.dim)) / 4 {
            return Err(broken(
                "a list of the header counts more entries than the file holds",
            ));
        }
        self.limits.ok_entries(u64::from(n))
    }
    fn attributes(&mut self) -> Result<Vec<Attr>> {
        let n = self.list(TAG_ATT)?;
        let mut out = Vec::new();
        for _ in 0..n {
            let name = self.name()?;
            let kind = Kind::da(self.u32()?)?;
            let c = u64::from(self.u32()?);
            let byte = c
                .checked_mul(kind.width())
                .ok_or_else(|| broken("header runs past the end of the file"))?;
            let b = self.bytes(byte)?;
            self.fill(byte)?;
            let val = if kind == Kind::Char {
                Val::Testo(text_of(&b).trim_end_matches('\0').to_string())
            } else {
                let w = kind.width() as usize;
                Val::Num(b.chunks_exact(w).map(|x| kind.value(x)).collect())
            };
            out.push(Attr { name, val });
        }
        Ok(out)
    }
}

impl Cdf {
    /// Parses the header of the file `data` of `dim` bytes.
    pub fn open(data: &mut dyn ReadAt, dim: u64, limits: &Limits) -> Result<Cdf> {
        let mut c = Cur {
            data,
            dim,
            pos: 0,
            buf: Vec::new(),
            base: 0,
            limits: *limits,
        };
        let m = c.bytes(4.min(dim)).map_err(|_| broken("too short"))?;
        if m.starts_with(b"\x89HDF") {
            return Err(Error::new("err.file.netcdf4"));
        }
        if m.len() < 4 || &m[..3] != b"CDF" || !matches!(m[3], 1 | 2) {
            return Err(broken("not a netCDF-3 file"));
        }
        let v64 = m[3] == 2;
        let numrecs = u64::from(c.u32()?);
        let mut cdf = Cdf {
            numrecs,
            dim: Vec::new(),
            att: Vec::new(),
            var: Vec::new(),
            recsize: 0,
            size: dim,
            streaming: numrecs == 0xFFFF_FFFF,
        };
        cdf.sizes(&mut c)?;
        cdf.att = c.attributes()?;
        cdf.variables(&mut c, v64)?;
        cdf.record(numrecs);
        cdf.counts_agree(c.pos)?;
        Ok(cdf)
    }

    fn sizes(&mut self, c: &mut Cur) -> Result<()> {
        for _ in 0..c.list(TAG_DIM)? {
            c.name()?;
            let length = u64::from(c.u32()?);
            self.dim.push(Dim { length });
        }
        Ok(())
    }

    fn variables(&mut self, c: &mut Cur, v64: bool) -> Result<()> {
        for _ in 0..c.list(TAG_VAR)? {
            let name = c.name()?;
            let n = u64::from(c.u32()?);
            let nd = c.limits.ok_entries(n)?;
            let mut dims = Vec::new();
            for _ in 0..nd {
                let d = c.u32()? as usize;
                if d >= self.dim.len() {
                    return Err(broken("dimension id out of range"));
                }
                dims.push(d);
            }
            let att = c.attributes()?;
            let kind = Kind::da(c.u32()?)?;
            let vsize = u64::from(c.u32()?);
            let begin = c.offset(v64)?;
            let record = dims.first().is_some_and(|&d| self.dim[d].length == 0);
            if begin > self.size && !record {
                return Err(broken("variable starts past the end of the file"));
            }
            self.var.push(Var {
                name,
                dims,
                att,
                tipo: kind,
                vsize,
                begin,
                record,
            });
        }
        Ok(())
    }

    /// `recsize` (a single record variable is not padded), and `numrecs` when the file says "streaming".
    fn record(&mut self, numrecs: u64) {
        let rec: Vec<&Var> = self.var.iter().filter(|v| v.record).collect();
        self.recsize = match rec.as_slice() {
            [v] => per_record(&self.dim, v).saturating_mul(v.tipo.width()),
            _ => rec.iter().map(|v| v.vsize).sum(),
        };
        if numrecs == 0xFFFF_FFFF {
            let start = rec.iter().map(|v| v.begin).min().unwrap_or(0);
            self.numrecs = (self.size.saturating_sub(start))
                .checked_div(self.recsize)
                .unwrap_or(0);
        }
    }

    pub fn find(&self, name: &str) -> Option<&Var> {
        self.var.iter().find(|v| v.name == name)
    }

    /// A global attribute as text.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.att.iter().find_map(|a| match &a.val {
            Val::Testo(t) if a.name == name => Some(t.trim()).filter(|t| !t.is_empty()),
            _ => None,
        })
    }

    /// A global attribute as a number.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.att.iter().find_map(|a| match &a.val {
            Val::Num(n) if a.name == name => n.first().copied(),
            _ => None,
        })
    }

    /// The length of a dimension (the number of records for the unlimited one).
    pub fn length_dim(&self, d: usize) -> u64 {
        match self.dim.get(d) {
            Some(x) if x.length == 0 => self.numrecs,
            Some(x) => x.length,
            None => 0,
        }
    }

    /// The number of elements of a variable.
    /// Elements `da..da + n` of `v` lie whole in the file (inside the variable and before the end of a copy cut short).
    pub fn whole(&self, v: &Var, da: u64, n: u64) -> bool {
        let Some(e) = n.checked_sub(1).and_then(|k| da.checked_add(k)) else {
            return true;
        };
        let w = v.tipo.width();
        let pos = if v.record {
            let epr = per_record(&self.dim, v).max(1);
            v.begin
                .saturating_add((e / epr).saturating_mul(self.recsize))
                .saturating_add((e % epr).saturating_mul(w))
        } else {
            v.begin.saturating_add(e.saturating_mul(w))
        };
        e < self.elements(v) && pos.saturating_add(w) <= self.size
    }

    /// The elements of `v` as a count to read: more values than the file has bytes for is damage (`err.file.cdfDamaged`), a count that fits
    /// but passes `limits` is a file too big for memory.
    pub fn count(&self, v: &Var, limits: &Limits) -> Result<usize> {
        let n = self.elements(v);
        if n.saturating_mul(v.tipo.width()) > self.size {
            return Err(broken(
                "a variable holds more values than the file has bytes",
            ));
        }
        limits.ok_entries(n)
    }

    pub fn elements(&self, v: &Var) -> u64 {
        v.dims
            .iter()
            .fold(1u64, |a, &d| a.saturating_mul(self.length_dim(d)))
    }

    /// Elements `da..da + n` of `v` as numbers (`scale_factor` and `add_offset` are not applied here).
    pub fn read(
        &self,
        data: &mut dyn ReadAt,
        limits: &Limits,
        v: &Var,
        da: u64,
        n: u64,
    ) -> Result<Vec<f64>> {
        limits.ok_entries(n)?;
        // the values are decoded piece by piece, never the whole window as bytes first
        self.check(limits, v, da, n)?;
        let mut out = Vec::new();
        out.try_reserve_exact(n as usize)
            .map_err(|_| Error::memory_budget())?;
        self.to_pieces(data, v, da, n, |b| v.tipo.values(b, &mut out))?;
        Ok(out)
    }

    /// The strings of a `char` variable (rows of its last dimension, trailing NULs and spaces cut).
    pub fn strings(&self, data: &mut dyn ReadAt, limits: &Limits, v: &Var) -> Result<Vec<String>> {
        let row = v.dims.last().map_or(1, |&d| self.length_dim(d)).max(1);
        let n = self.elements(v);
        let b = self.raw_values(data, limits, v, 0, n)?;
        Ok(b.chunks(row as usize)
            .map(|r| {
                // the text ends at its first zero: past it, or without one that was ever written, lie the bytes the exporter had in memory
                let s = text_of(r.split(|&c| c == 0).next().unwrap_or_default());
                let s = s.trim();
                let junk = s.contains(|c: char| c.is_control() && !c.is_whitespace());
                if junk {
                    String::new()
                } else {
                    s.to_string()
                }
            })
            .collect())
    }
}

/// The text of a file older than UTF-8: Latin-1 when it is not UTF-8.
fn text_of(b: &[u8]) -> String {
    std::str::from_utf8(b).map_or_else(
        |_| b.iter().map(|&c| char::from(c)).collect(),
        str::to_string,
    )
}

impl Var {
    /// An attribute of the variable as a number.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.att.iter().find_map(|a| match &a.val {
            Val::Num(n) if a.name == name => n.first().copied(),
            _ => None,
        })
    }
    pub fn text(&self, name: &str) -> Option<&str> {
        self.att.iter().find_map(|a| match &a.val {
            Val::Testo(t) if a.name == name => Some(t.trim()),
            _ => None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Byte,
    Char,
    Short,
    Int,
    Float,
    Double,
}

pub struct Dim {
    /// 0: the unlimited (record) dimension.
    pub length: u64,
}

pub enum Val {
    Testo(String),
    Num(Vec<f64>),
}

pub struct Attr {
    pub name: String,
    pub val: Val,
}

pub struct Var {
    pub name: String,
    pub dims: Vec<usize>,
    pub att: Vec<Attr>,
    pub tipo: Kind,
    pub vsize: u64,
    pub begin: u64,
    /// Its first dimension is the unlimited one.
    pub record: bool,
}

pub struct Cdf {
    pub numrecs: u64,
    pub dim: Vec<Dim>,
    pub att: Vec<Attr>,
    pub var: Vec<Var>,
    /// Bytes of one record (all the record variables).
    pub recsize: u64,
    pub size: u64,
    /// `numrecs` was not written ("streaming"): it is counted from the bytes of the file.
    pub streaming: bool,
}

/// The header read through a window over the file.
struct Cur<'a> {
    data: &'a mut dyn ReadAt,
    dim: u64,
    pos: u64,
    buf: Vec<u8>,
    base: u64,
    limits: Limits,
}

/// A header that does not match the bytes of the file: one notice for a cut copy and a damaged one.
pub(super) fn broken(why: &str) -> Error {
    Error::new("err.file.cdfDamaged").with("detail", why)
}

/// Elements of a variable per record (the product of its dimensions after the unlimited one).
fn per_record(dim: &[Dim], v: &Var) -> u64 {
    v.dims[1..]
        .iter()
        .fold(1u64, |a, &d| a.saturating_mul(dim[d].length))
}

/// `x * scale_factor + add_offset` for the stored numbers of `v` (the file keeps `(t - offset) / factor`).
pub(super) fn scale(x: &mut [f64], v: &Var) {
    let (f, o) = (
        v.number("scale_factor").unwrap_or(1.0),
        v.number("add_offset").unwrap_or(0.0),
    );
    if f != 1.0 || o != 0.0 {
        x.iter_mut().for_each(|y| *y = *y * f + o);
    }
}

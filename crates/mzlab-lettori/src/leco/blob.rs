//! The profiles of a `.smp` of ChromaTOF 5: the matrix of the spectra by the bins of the flight time, cut in tiles of 100 spectra by 133 bins. A tile is a sum
//! of products of a vector along the time and one along the bins (`vector`), each with a step.

use super::vector::unpack;
use super::{broken, f64_at, find, text, u32_at, u64_at, About, Sum};
use mzlab_core::error::Result;
use mzlab_core::readers::{Limits, Member};

/// The name of the part with the spectra, and how far from the start of the file it is looked for.
const NAME: &[u8] = b"SATRFACT";
const LOOK: u64 = 64 << 20;
const CHUNK: usize = 1 << 20;
/// The bytes of its header that are read.
const HEADER: usize = 192;
/// The bytes of a row of the table of the spectra, of the index of the tiles and of the head of a product.
const ROW: usize = 16;
const ENTRY: usize = 12;
const PRODUCT: usize = 12;
/// The most bins that are believed.
const BINS_MAX: usize = 1 << 22;
/// How far the total and the highest point of a spectrum may be from those of the table: a part of them, and some counts for each point summed.
const APART: (f64, f64) = (0.01, 2.0);

pub struct Blob {
    pub about: About,
    /// Where the part starts in the file.
    base: u64,
    pub mz: Vec<f64>,
    /// The total and the highest point of every spectrum, from the table of the file.
    pub sums: Vec<Sum>,
    /// Along the time and along the bins.
    time: Axis,
    bins: Axis,
    /// Products, place and size of every tile; no size past the end of the file.
    tiles: Vec<Tile>,
    /// The spectra with all their tiles; those after them, up to the end of `sums`, have some.
    pub whole: usize,
    /// The file ends before the end of the spectra.
    pub cut: bool,
    held: Option<Held>,
}

#[derive(Clone, Copy)]
struct Tile {
    products: usize,
    at: u64,
    size: Option<usize>,
}

/// The spectra of a row of tiles.
struct Held {
    row: usize,
    values: Vec<f64>,
}

/// How an axis is cut: the last tile takes what is left.
#[derive(Clone, Copy)]
struct Axis {
    len: usize,
    step: usize,
    tiles: usize,
}

impl Axis {
    fn new(len: u64, step: u64, most: usize) -> Option<Axis> {
        let (len, step) = (usize::try_from(len).ok()?, usize::try_from(step).ok()?);
        ((1..=most).contains(&len) && (1..=1 << 16).contains(&step)).then(|| Axis {
            len,
            step,
            tiles: (len / step).max(1),
        })
    }

    fn tile_of(&self, i: usize) -> usize {
        (i / self.step).min(self.tiles - 1)
    }

    /// The places of tile `t`.
    fn range(&self, t: usize) -> std::ops::Range<usize> {
        let end = if t + 1 == self.tiles {
            self.len
        } else {
            (t + 1) * self.step
        };
        t * self.step..end
    }
}

/// Where the part starts, and the bytes before it.
fn look(file: &mut Member, limits: &Limits) -> Result<(u64, Vec<u8>)> {
    limits.fits(file.dim.min(LOOK))?;
    let mut head: Vec<u8> = Vec::new();
    while (head.len() as u64) < file.dim.min(LOOK) {
        let from = head.len();
        let n = (file.dim - from as u64).min(CHUNK as u64) as usize;
        head.resize(from + n, 0);
        file.data.read_at(from as u64, &mut head[from..])?;
        let back = from.saturating_sub(NAME.len());
        if let Some(i) = find(&head[back..], NAME) {
            head.truncate(back + i);
            return Ok((head.len() as u64, head));
        }
    }
    Err(broken("no spectra"))
}

impl Blob {
    pub fn read(file: &mut Member, limits: &Limits) -> Result<Blob> {
        let (base, before) = look(file, limits)?;
        let mut h = [0u8; HEADER];
        if base + HEADER as u64 > file.dim {
            return Err(broken("the file ends in the header of the spectra"));
        }
        file.data.read_at(base, &mut h)?;
        let time = Axis::new(u64_at(&h, 56), u64_at(&h, 160), limits.entries);
        let bins = Axis::new(u32_at(&h, 80).into(), u64_at(&h, 152), BINS_MAX);
        let (Some(time), Some(bins)) = (time, bins) else {
            return Err(broken("spectra, bins or tiles"));
        };
        let count = time.tiles * bins.tiles;
        if u64_at(&h, 168) != count as u64 {
            return Err(broken("the tiles do not fit the spectra"));
        }
        limits.ok_entries(count as u64)?;
        limits.fits(8 * (bins.len * (time.range(time.tiles - 1).len()).max(time.step)) as u64)?;
        let mut table = |at: u64, len: usize| {
            let from = base.saturating_add(at);
            let mut b = vec![0u8; len];
            let ends = from.checked_add(len as u64);
            if ends.is_none_or(|e| e > file.dim) {
                return Err(broken("the file ends in the tables of the spectra"));
            }
            file.data.read_at(from, &mut b)?;
            Ok(b)
        };
        let rows = table(u64_at(&h, 28), time.len * ROW)?;
        let index = table(u64_at(&h, 36), (count + 1) * ENTRY)?;
        let tiles = sized(&index, file.dim.saturating_sub(base));
        let largest = tiles.iter().filter_map(|t| t.size).max();
        limits.fits(largest.unwrap_or(0) as u64)?;
        let held = |t: usize| tiles[t * bins.tiles..(t + 1) * bins.tiles].iter();
        let lacks = (0..time.tiles).find(|&t| held(t).any(|x| x.size.is_none()));
        let none = (0..time.tiles).find(|&t| held(t).all(|x| x.size.is_none()));
        let until = |t: Option<usize>| t.map_or(time.len, |t| time.range(t).start);
        let mut sums: Vec<Sum> = rows
            .chunks_exact(ROW)
            .map(|r| (f64_at(r, 0), f64_at(r, 8)))
            .collect();
        sums.truncate(until(none));
        if sums.is_empty() {
            return Err(broken("no spectrum is whole"));
        }
        if sums.iter().any(|s| !(s.0 >= 0.0 && s.1 >= 0.0)) {
            return Err(broken("the table of the spectra"));
        }
        let hertz = f64::from(u32_at(&h, 72));
        let mz = masses(&h, hertz, bins.len).ok_or_else(|| broken("the masses of the bins"))?;
        let interval = f64::from(u32_at(&h, 84)) * f64::from(u32_at(&h, 88)) / hertz;
        let start = f64_at(&h, 136);
        if !(interval > 0.0 && interval < 1e4 && (0.0..1e6).contains(&start)) {
            return Err(broken("the times of the spectra"));
        }
        let cut = lacks.is_some();
        Ok(Blob {
            about: About {
                interval,
                start,
                masses: (mz[0], mz[mz.len() - 1]),
                declared: time.len,
                acquired: text::filetime(u64_at(&h, 120)),
                version: text::wide_version(&before),
                ..About::default()
            },
            base,
            mz,
            sums,
            time,
            bins,
            whole: until(lacks),
            cut,
            tiles,
            held: None,
        })
    }

    /// The points of spectrum `k`; an error when they are not those the table of the file describes.
    pub fn points(&mut self, file: &mut Member, k: usize) -> Result<Vec<f32>> {
        let row = self.time.tile_of(k);
        if self.held.as_ref().is_none_or(|h| h.row != row) {
            self.held = None;
            self.held = Some(self.load(file, row)?);
        }
        let n = self.bins.len;
        let from = (k - self.time.range(row).start) * n;
        let values = self.held.as_ref().map_or(&[][..], |h| &h.values);
        let one = values.get(from..from + n).unwrap_or_default();
        let top = one.iter().copied().fold(0.0, f64::max);
        let far = |v: f64, told: f64, points: usize| {
            (v - told).abs() > told * APART.0 + APART.1 * points as f64
        };
        let told = self.sums.get(k).copied().unwrap_or_default();
        let apart = far(one.iter().sum(), told.0, n) || far(top, told.1, 8);
        if k < self.whole && apart {
            return Err(broken(format!("the points of spectrum {}", k + 1)));
        }
        Ok(one.iter().map(|&v| v.max(0.0) as f32).collect())
    }

    /// Row `row` of the tiles, as spectra one after the other.
    fn load(&self, file: &mut Member, row: usize) -> Result<Held> {
        let high = self.time.range(row).len();
        let mut values = vec![0.0; high * self.bins.len];
        let (mut along, mut across) = (vec![0.0; high], Vec::new());
        let mut bytes = Vec::new();
        for column in 0..self.bins.tiles {
            let tile = self.tiles[row * self.bins.tiles + column];
            let Some(size) = tile.size else { continue };
            bytes.resize(size, 0);
            file.data.read_at(self.base + tile.at, &mut bytes)?;
            let range = self.bins.range(column);
            across.resize(range.len(), 0.0);
            let lost = || broken("a tile is shorter than its products");
            let mut at = tile.products.saturating_mul(PRODUCT);
            for product in bytes.get(..at).ok_or_else(lost)?.chunks_exact(PRODUCT) {
                let mut part = |words: u32| {
                    let from = at;
                    at = at.saturating_add((words as usize).saturating_mul(4));
                    bytes.get(from..at).ok_or_else(lost)
                };
                unpack(part(u32_at(product, 0))?, &mut along)?;
                unpack(part(u32_at(product, 4))?, &mut across)?;
                let step = f64::from(f32::from_le_bytes(super::array(product, 8)));
                for (line, &a) in values.chunks_exact_mut(self.bins.len).zip(&along) {
                    let a = a * (step * step);
                    for (v, b) in line[range.clone()].iter_mut().zip(&across) {
                        *v += a * b;
                    }
                }
            }
        }
        Ok(Held { row, values })
    }
}

/// The tiles of the index. They are kept one after the other, not in its order: a tile ends where the next one starts.
fn sized(index: &[u8], end: u64) -> Vec<Tile> {
    let place = |e: &[u8]| u64_at(e, 4);
    let mut places: Vec<u64> = index.chunks_exact(ENTRY).map(place).collect();
    places.sort_unstable();
    places.dedup();
    let size = |at: u64| {
        let next = *places.get(places.partition_point(|&p| p <= at))?;
        (next <= end).then_some((next - at) as usize)
    };
    let tiles = index.chunks_exact(ENTRY).map(|e| Tile {
        products: u32_at(e, 0) as usize,
        at: place(e),
        size: size(place(e)),
    });
    let mut tiles: Vec<Tile> = tiles.collect();
    tiles.pop(); // the end of the last one
    tiles
}

/// The mass of every bin, a polynomial of the flight time in ns; `None` unless they grow.
fn masses(h: &[u8], hertz: f64, bins: usize) -> Option<Vec<f64>> {
    let c = [96, 104, 112].map(|at| f64_at(h, at));
    let first = f64::from(u32_at(h, 76));
    let ns = 1e9 / hertz;
    let mass = |i: usize| {
        let t = (first + i as f64) * ns;
        c[0] + t * (c[1] + t * c[2])
    };
    let mz: Vec<f64> = (0..bins).map(mass).collect();
    let grow = mz[0] > 0.0 && mz.windows(2).all(|w| w[1] > w[0]);
    (grow && mz[bins - 1].is_finite()).then_some(mz)
}

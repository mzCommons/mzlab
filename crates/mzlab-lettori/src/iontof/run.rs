//! Where the spectra of the run are, their times, and how each one decodes. The four kinds of file are told by what they hold, not by the name.

use super::props::Props;
use super::tree::{Node, Tree, ROOT};
use super::{broken, f64_at, u32_at};
use crate::tof_frames::Point;
use mzlab_core::error::Result;
use mzlab_core::readers::Limits;

/// Seconds of a channel of the flight time, when the file does not say it.
const CHANNEL: f64 = 5e-11;
/// The channels of a block of `SIMSData`, and the length of its row in `MacroChannelInfo`.
const MACRO: u32 = 256;
const MACRO_ROW: usize = 24;
/// Before the masses of an Orbitrap spectrum of the raw run.
const PACKET: usize = 20;
/// `SIMSData` up to this size is kept in memory: a spectrum takes a piece of each of its blocks.
const HELD: u64 = 128 << 20;
/// Electronvolts and unified mass units of a kilogram and a joule.
const CHARGE: f64 = 1.602_176_634e-19;
const DALTON: f64 = 1.660_539_066_60e-27;

/// m/z = ((bin * step - k0) / sf) squared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Law {
    pub sf: f64,
    pub k0: f64,
    pub step: f64,
}

impl Law {
    pub fn mz(&self, bin: u32) -> Option<f64> {
        let t = f64::from(bin) * self.step - self.k0;
        let r = t / self.sf;
        (t > 0.0).then_some(r * r)
    }
}

/// The ions of one scan in one block of `SIMSData`.
struct Piece {
    scan: u32,
    block: u32,
    at: u64,
    len: u32,
}

/// A value read piece by piece, or held when it is small or packed.
enum Stored {
    Held(Vec<u8>),
    Place(u64, u64),
}

impl Stored {
    fn open(tree: &mut Tree, at: u64) -> Result<Stored> {
        match tree.place(at) {
            Ok((at, len)) if len > HELD => Ok(Stored::Place(at, len)),
            _ => tree.value(at).map(Stored::Held),
        }
    }
    fn len(&self) -> u64 {
        match self {
            Stored::Held(b) => b.len() as u64,
            Stored::Place(_, len) => *len,
        }
    }
    fn part(&self, tree: &mut Tree, from: u64, len: u64) -> Result<Vec<u8>> {
        if from.checked_add(len).is_none_or(|end| end > self.len()) {
            return Err(broken("data shorter than its index"));
        }
        match self {
            Stored::Held(b) => Ok(b[from as usize..(from + len) as usize].to_vec()),
            Stored::Place(at, _) => tree.bytes(at + from, len),
        }
    }
}

enum Points {
    /// The list of the ions of each scan, in packed parts, with the shift of the flight time in each column of the image.
    Ions(Vec<Vec<u64>>, Vec<i32>),
    /// Counts in every bin, `u32` or `f32`.
    Bins(Vec<(u64, bool)>),
    Events {
        data: Stored,
        pieces: Vec<Piece>,
        event: usize,
    },
    /// The spectra of an Orbitrap: the raw ones, or all in two lists with the place where each one ends.
    Packets(Vec<u64>),
    Lists {
        mass: Stored,
        height: Stored,
        ends: Vec<u32>,
    },
}

/// The points of one spectrum.
pub enum Decoded {
    Bins(Vec<Point>),
    Lines(Vec<f64>, Vec<f64>),
}

/// The ion chosen before the Orbitrap, for a run that has only one method.
#[derive(Debug, Clone, Copy)]
pub struct Chosen {
    pub mz: f64,
    pub width: Option<f64>,
    pub energy: Option<f64>,
}

pub struct Run {
    points: Points,
    /// One for all the spectra, or one for each.
    laws: Vec<Law>,
    /// Minutes from the start of the run; empty when the file does not say them.
    pub times: Vec<f64>,
    pub spectra: usize,
    pub polarity: i8,
    pub orbitrap: bool,
    pub level: u8,
    pub chosen: Option<Chosen>,
    /// The settings at the start and at the end of the run; a file can have one of the two.
    pub start: Props,
    pub end: Props,
}

/// What the file holds; `None`: a file of this maker without spectra (settings, reports).
pub fn read(tree: &mut Tree, limits: &Limits) -> Result<Option<Run>> {
    // a damaged first folder is an error, not a file of another program
    tree.children(ROOT)?;
    if let Some(raw) = tree.child(ROOT, "rawdata") {
        return raw_run(tree, raw).map(Some);
    }
    if let Some(at) = tree.find(ROOT, "filterdata/TofCorrection/Spectrum/Reduced Data") {
        return analysis(tree, at).map(Some);
    }
    let Some(at) = tree.child(ROOT, "CommonDataObjects") else {
        return Ok(None);
    };
    if let Some(set) = tree.child(at, "SIMSDataSet") {
        return data_set(tree, set, limits).map(Some);
    }
    match tree.child(at, "DataViewCollection") {
        Some(views) => data_views(tree, views),
        None => Ok(None),
    }
}

fn settings(tree: &mut Tree, at: u64, names: &[&str]) -> Props {
    for name in names {
        if let Some(folder) = tree.child(at, name) {
            match Props::read(tree, folder) {
                Ok(p) if !p.0.is_empty() => return p,
                _ => {}
            }
        }
    }
    Props::default()
}

/// The law of the folder at `at`, for channels of `unit` seconds.
fn law(tree: &mut Tree, at: u64, unit: f64) -> Option<Law> {
    let (sf, k0) = (tree.f64(at, "sf")?, tree.f64(at, "k0")?);
    // the width is in picoseconds
    let width = tree.f64(at, "channelwidth").filter(|w| *w > 0.0);
    let step = width.map_or(1.0, |w| w * 1e-12 / unit);
    // 100 ps over 50 ps is 2, whatever the rounding says
    let whole = step.round();
    let step = if (step - whole).abs() < 1e-6 {
        whole
    } else {
        step
    };
    (sf > 0.0 && step > 0.0).then_some(Law { sf, k0, step })
}

fn unit(p: &Props) -> f64 {
    let t = p.number("Registration.TimeResolution");
    t.filter(|t| *t > 0.0).unwrap_or(CHANNEL)
}

impl Run {
    fn new(points: Points, spectra: usize, start: Props, end: Props) -> Run {
        let mut run = Run {
            points,
            laws: Vec::new(),
            times: Vec::new(),
            spectra,
            polarity: 0,
            orbitrap: false,
            level: 1,
            chosen: None,
            start,
            end,
        };
        let sign = run.number("Context.MassScale.Polarity");
        run.polarity = sign.map_or(0, |s| s.clamp(-1.0, 1.0) as i8);
        run
    }

    /// A setting, from the end of the run first: there the totals are known.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.end.number(name).or_else(|| self.start.number(name))
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.end.text(name).or_else(|| self.start.text(name))
    }

    /// The times of spectra that follow each other, from the shots of each one.
    fn times_of(&mut self, shots: &[u32]) {
        let Some(cycle) = self.number("Measurement.CycleTime").filter(|c| *c > 0.0) else {
            return;
        };
        if shots.len() < self.spectra {
            return;
        }
        let mut done = 0u64;
        self.times = shots[..self.spectra]
            .iter()
            .map(|&n| {
                let t = done as f64 * cycle / 60.0;
                done += u64::from(n);
                t
            })
            .collect();
    }

    /// The method of the Orbitrap, when all the spectra have the same.
    fn orbitrap_method(&mut self) {
        self.orbitrap = true;
        if let Some(p) = self.number("Acquisition.#1.Polarity") {
            self.polarity = p.clamp(-1.0, 1.0) as i8;
        }
        if self.number("Acquisition.NumPhases") != Some(1.0) {
            // each phase has its own method, and which one a spectrum belongs to is not known
            self.level = 0;
            return;
        }
        let of = |name: &str| self.number(&format!("Acquisition.#1.ScanParameters.{name}"));
        let level = of("MSOrder").unwrap_or(1.0).clamp(1.0, 10.0) as u8;
        let mz = of("MSMS.IsolationRange.Center").filter(|m| level > 1 && *m > 0.0);
        self.chosen = mz.map(|mz| Chosen {
            mz,
            width: of("MSMS.IsolationRange.Width").filter(|w| *w > 0.0),
            energy: of("MSMS.CollisionEnergy").filter(|e| *e > 0.0),
        });
        self.level = level;
    }

    /// The m/z of a bin of spectrum `k`.
    pub fn law(&self, k: usize) -> Option<Law> {
        self.laws.get(k).or(self.laws.first()).copied()
    }

    /// The channels added to the flight time of the first and of the last column of the image.
    pub fn shift(&self) -> Option<(i32, i32)> {
        match &self.points {
            Points::Ions(_, shift) => Some((*shift.first()?, *shift.last()?)),
            _ => None,
        }
    }

    pub fn decode(&self, tree: &mut Tree, k: usize) -> Result<Decoded> {
        let lost = || broken("no such spectrum");
        match &self.points {
            Points::Ions(scans, shift) => {
                let parts = scans.get(k).ok_or_else(lost)?;
                ions(tree, parts, shift).map(Decoded::Bins)
            }
            Points::Bins(list) => {
                let &(at, real) = list.get(k).ok_or_else(lost)?;
                let b = tree.value(at)?;
                let one = |c: &[u8]| {
                    let w = u32_at(c, 0).unwrap_or(0);
                    match real {
                        true => f32::from_bits(w) as i32,
                        false => i32::try_from(w).unwrap_or(i32::MAX),
                    }
                };
                let counts = b.chunks_exact(4).map(one).enumerate();
                Ok(Decoded::Bins(
                    counts
                        .filter(|c| c.1 > 0)
                        .map(|(i, y)| (i as u32, 0, y))
                        .collect(),
                ))
            }
            Points::Events {
                data,
                pieces,
                event,
            } => events(tree, data, pieces, *event, k as u32).map(Decoded::Bins),
            Points::Packets(list) => {
                let b = tree.value(*list.get(k).ok_or_else(lost)?)?;
                let values = b.get(PACKET..).unwrap_or_default();
                let n = values.len() / 16;
                let real = |i: usize| f64_at(values, 8 * i).unwrap_or(0.0);
                Ok(Decoded::Lines(
                    (0..n).map(real).collect(),
                    (n..2 * n).map(real).collect(),
                ))
            }
            Points::Lists { mass, height, ends } => {
                let end = u64::from(*ends.get(k).ok_or_else(lost)?);
                let first = k.checked_sub(1).map_or(0, |p| u64::from(ends[p]));
                let n = end.checked_sub(first).ok_or_else(lost)?;
                let law = self.law(k).ok_or_else(lost)?;
                let m = mass.part(tree, first * 4, n * 4)?;
                let y = height.part(tree, first * 8, n * 8)?;
                let bins = m.chunks_exact(4).map(|c| u32_at(c, 0).unwrap_or(0));
                Ok(Decoded::Lines(
                    // here the time is the frequency: the law is upside down
                    bins.map(|b| law.sf / (law.k0 - f64::from(b)).powi(2))
                        .collect(),
                    y.chunks_exact(8)
                        .map(|c| f64_at(c, 0).unwrap_or(0.0))
                        .collect(),
                ))
            }
        }
    }
}

/// The columns of the image do not start their ions at the same distance from the analyser: the primary ions come at 45 degrees and reach one side later.
/// The maker's program takes this away before it adds the columns; here the same, in whole channels, from the size of the image and the speed of the primary ions.
fn columns(p: &Props, unit: f64) -> Vec<i32> {
    let of = |name: &str| p.number(name).filter(|v| *v > 0.0);
    let all = (
        of("Registration.Raster.Resolution"),
        of("Registration.Raster.FieldOfView"),
        of("Instrument.PrimaryGun.Energy"),
        of("Instrument.PrimaryGun.MassPerCharge"),
    );
    let (Some(n), Some(field), Some(volts), Some(mass)) = all else {
        return Vec::new();
    };
    if n > 65536.0 {
        return Vec::new();
    }
    let speed = (2.0 * volts * CHARGE / (mass * DALTON)).sqrt();
    let each = field / n / speed / unit * std::f64::consts::FRAC_1_SQRT_2;
    (0..n as u32)
        .map(|x| (each * (f64::from(x) - (n - 1.0) / 2.0) + 0.5).floor() as i32)
        .collect()
}

/// The ions of a scan by channel. A word starting with C0 is the column of the ions that follow, the other marked ones are the row and the pixel.
fn ions(tree: &mut Tree, parts: &[u64], shift: &[i32]) -> Result<Vec<Point>> {
    let mut channels: Vec<u32> = Vec::new();
    let mut now = 0i32;
    for &at in parts {
        for c in tree.value(at)?.chunks_exact(4) {
            let w = u32_at(c, 0).unwrap_or(0);
            if w >> 24 == 0xC0 {
                now = shift.get((w & 0xFFFF) as usize).copied().unwrap_or(0);
            } else if w >> 30 == 0 {
                channels.push(w.saturating_add_signed(now));
            }
        }
    }
    channels.sort_unstable();
    let mut out: Vec<Point> = Vec::new();
    for c in channels {
        match out.last_mut().filter(|p| p.0 == c) {
            Some(p) => p.2 = p.2.saturating_add(1),
            None => out.push((c, 0, 1)),
        }
    }
    Ok(out)
}

fn raw_run(tree: &mut Tree, raw: u64) -> Result<Run> {
    let start = settings(tree, ROOT, &["propstart"]);
    let end = settings(tree, ROOT, &["propend"]);
    let list = tree.children(raw)?;
    // the ions of each scan, and the time of its start: written after the mark of the scan by the time of flight, before it by the Orbitrap
    let mut scans: Vec<Vec<u64>> = Vec::new();
    let mut packets = Vec::new();
    let (mut after, mut before) = (Vec::new(), Vec::new());
    let mut last = None;
    for Node { name, at, .. } in list {
        match name.as_str() {
            "6" => {
                scans.push(Vec::new());
                before.push(last);
                after.push(None);
            }
            "18" => {
                last = tree.value(at).ok().and_then(|v| super::u64_at(&v, 0));
                if let Some(t @ None) = after.last_mut() {
                    *t = last;
                }
            }
            "14" => {
                if scans.is_empty() {
                    scans.push(Vec::new());
                    after.push(None);
                }
                if let Some(s) = scans.last_mut() {
                    s.push(at);
                }
            }
            "64" => packets.push(at),
            _ => {}
        }
    }
    let minutes = |t: &[Option<u64>], n: usize| -> Vec<f64> {
        let t: Option<Vec<u64>> = t.get(..n).and_then(|t| t.iter().copied().collect());
        // the nanoseconds of the first scan count: before it the beam was off
        t.unwrap_or_default()
            .iter()
            .map(|&ns| ns as f64 / 6e10)
            .collect()
    };
    let ions = scans.iter().any(|s| !s.is_empty());
    if !packets.is_empty() && !ions {
        let n = packets.len();
        let mut run = Run::new(Points::Packets(packets), n, start, end);
        run.times = minutes(&before, n);
        run.orbitrap_method();
        return Ok(run);
    }
    // the scan that was starting when the run ended has nothing
    while scans.last().is_some_and(Vec::is_empty) {
        scans.pop();
    }
    let n = scans.len();
    let mut run = Run::new(Points::Ions(scans, Vec::new()), n, start, end);
    run.times = minutes(&after, n);
    let width = unit(&run.start);
    let scale = tree.child(ROOT, "MassScale");
    let law = scale.and_then(|at| law(tree, at, width));
    run.laws = vec![law.ok_or_else(|| broken("no MassScale"))?];
    if let Points::Ions(_, shift) = &mut run.points {
        *shift = columns(&run.start, width);
    }
    Ok(run)
}

fn analysis(tree: &mut Tree, reduced: u64) -> Result<Run> {
    let start = settings(tree, ROOT, &["propstart"]);
    let end = settings(tree, ROOT, &["propend"]);
    let width = unit(&start);
    let array = tree.child(reduced, "IITFSpecArray");
    let array = array.ok_or_else(|| broken("no IITFSpecArray"))?;
    let (mut spectra, mut shots) = (Vec::new(), Vec::new());
    if let Some(at) = tree.child(array, "ScanSpectra") {
        for n in tree.children(at)? {
            match n.name.as_str() {
                "ScanSpectrum" => spectra.push((n.at, false)),
                "ScanHeader" => {
                    let head = tree.value(n.at).ok();
                    shots.extend(head.and_then(|v| u32_at(&v, 0)));
                }
                _ => {}
            }
        }
    }
    // the older versions keep only the total
    if spectra.is_empty() {
        shots.clear();
        spectra.extend(tree.child(array, "Data").map(|at| (at, true)));
    }
    let n = spectra.len();
    let mut run = Run::new(Points::Bins(spectra), n, start, end);
    run.times_of(&shots);
    let scales = [
        tree.child(reduced, "IMassScaleSFK0"),
        tree.child(ROOT, "MassScale"),
    ];
    let law = scales
        .into_iter()
        .flatten()
        .find_map(|at| law(tree, at, width));
    run.laws = vec![law.ok_or_else(|| broken("no mass scale"))?];
    Ok(run)
}

fn words(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).filter_map(|c| u32_at(c, 0)).collect()
}

/// The shots of each spectrum, eight bytes each: the low half is enough.
fn shots(tree: &mut Tree, set: u64, name: &str) -> Vec<u32> {
    let all = tree.get(set, name).unwrap_or_default();
    words(&all).into_iter().step_by(2).collect()
}

fn data_set(tree: &mut Tree, set: u64, limits: &Limits) -> Result<Run> {
    let start = settings(tree, set, &["propstart"]);
    let end = settings(tree, set, &["Header", "propend"]);
    if let Some(ends) = tree.get(set, "RawData-pixelOffsets") {
        let ends = words(&ends);
        let shots = shots(tree, set, "VoxelData.AnalysisShots");
        let mut part = |name: &str| {
            let at = tree.child(set, name);
            Stored::open(tree, at.ok_or_else(|| broken(name))?)
        };
        let (mass, height) = (
            part("RawData-massValues")?,
            part("RawData-intensityValues")?,
        );
        let n = ends.len();
        let mut run = Run::new(Points::Lists { mass, height, ends }, n, start, end);
        let law = (tree.f64(set, "massScaleSF"), tree.f64(set, "massScaleK0"));
        let (Some(sf), Some(k0)) = law else {
            return Err(broken("no massScaleSF"));
        };
        run.laws = vec![Law { sf, k0, step: 1.0 }];
        run.times_of(&shots);
        run.orbitrap_method();
        return Ok(run);
    }
    let shots = shots(tree, set, "numAnalysisShots");
    let scans = tree.u32(set, "sizeZ").unwrap_or(0);
    limits.ok_entries(u64::from(scans))?;
    let side = |name: &str, tree: &mut Tree| tree.u32(set, name).unwrap_or(0);
    let wide = side("sizeX", tree) > 256 || side("sizeY", tree) > 256;
    let data = tree.child(set, "SIMSData");
    let data = Stored::open(tree, data.ok_or_else(|| broken("no SIMSData"))?)?;
    let info = tree.get(set, "MacroChannelInfo");
    let pieces = pieces(
        tree,
        &data,
        &info.ok_or_else(|| broken("no MacroChannelInfo"))?,
        limits,
    )?;
    let points = Points::Events {
        data,
        pieces,
        event: if wide { 4 } else { 2 },
    };
    let mut run = Run::new(points, scans as usize, start, end);
    run.times_of(&shots);
    let width = run
        .number("Registration.TimeResolution")
        .filter(|t| *t > 0.0)
        .unwrap_or(CHANNEL);
    let scale = tree.child(set, "MassScale");
    let law = scale.and_then(|at| law(tree, at, width));
    run.laws = vec![law.ok_or_else(|| broken("no MassScale"))?];
    Ok(run)
}

/// The index of `SIMSData`: each block of channels starts with the scans that have ions in it and where they are.
fn pieces(tree: &mut Tree, data: &Stored, info: &[u8], limits: &Limits) -> Result<Vec<Piece>> {
    let mut out = Vec::new();
    for (block, row) in info.chunks_exact(MACRO_ROW).enumerate() {
        let (Some(at), Some(size), Some(scans)) = (
            super::u64_at(row, 0),
            super::u64_at(row, 8),
            u32_at(row, 16),
        ) else {
            continue;
        };
        if scans == 0 {
            continue;
        }
        limits.ok_entries(out.len() as u64 + u64::from(scans))?;
        let table = words(&data.part(tree, at, u64::from(scans) * 8)?);
        for (i, p) in table.chunks_exact(2).enumerate() {
            let next = table.get(2 * i + 3).map_or(size, |&n| u64::from(n));
            let len = next.checked_sub(u64::from(p[1]));
            let len = len.and_then(|n| u32::try_from(n).ok());
            out.push(Piece {
                scan: p[0],
                block: block as u32,
                at: at.saturating_add(u64::from(p[1])),
                len: len.ok_or_else(|| broken("the index of SIMSData"))?,
            });
        }
    }
    out.sort_by_key(|p| (p.scan, p.block));
    Ok(out)
}

/// The ions of scan `k`: in each piece, a word with the channel and the number of ions less one, then the column and the row of each.
fn events(
    tree: &mut Tree,
    data: &Stored,
    pieces: &[Piece],
    event: usize,
    k: u32,
) -> Result<Vec<Point>> {
    let first = pieces.partition_point(|p| p.scan < k);
    let mut out: Vec<Point> = Vec::new();
    for p in pieces[first..].iter().take_while(|p| p.scan == k) {
        let b = data.part(tree, p.at, u64::from(p.len))?;
        let mut at = 0;
        while at < b.len() {
            let w = u32_at(&b, at).ok_or_else(|| broken("SIMSData"))?;
            let n = (w >> 8) + 1;
            at = at.saturating_add(4 + event.saturating_mul(n as usize));
            if at > b.len() {
                return Err(broken("SIMSData"));
            }
            let bin = p.block.saturating_mul(MACRO) + w % MACRO;
            let n = n as i32;
            match out.last_mut().filter(|l| l.0 == bin) {
                Some(l) => l.2 = l.2.saturating_add(n),
                None => out.push((bin, 0, n)),
            }
        }
    }
    Ok(out)
}

/// The views of an `.itax`: each one with the total spectrum it was drawn from.
fn data_views(tree: &mut Tree, views: u64) -> Result<Option<Run>> {
    let (mut spectra, mut laws) = (Vec::new(), Vec::new());
    let mut settings_of = Props::default();
    for view in tree.children(views)? {
        let path = "dataSource/simsDataCache/spectrum/uncorrectedData";
        let Some(at) = tree.find(view.at, path) else {
            continue;
        };
        let p = settings(tree, view.at, &["properties", "Header", "propstart"]);
        let scale = tree.find(view.at, "dataLimits/MassScale");
        if let Some(l) = scale.and_then(|at| law(tree, at, unit(&p))) {
            spectra.push((at, false));
            laws.push(l);
            if settings_of.0.is_empty() {
                settings_of = p;
            }
        }
    }
    if spectra.is_empty() {
        return Ok(None);
    }
    let n = spectra.len();
    let mut run = Run::new(Points::Bins(spectra), n, Props::default(), settings_of);
    run.laws = laws;
    Ok(Some(run))
}

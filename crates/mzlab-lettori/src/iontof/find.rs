//! Where the spectra are. The four kinds of file are told by what they hold, not by the name.

use super::props::Props;
use super::run::{Law, Piece, Points, Run, Stored};
use super::tree::{Node, Tree, ROOT};
use super::{broken, u32_at, u64_at};
use mzlab_core::error::Result;
use mzlab_core::readers::Limits;

/// Seconds of a channel of the flight time, when the file does not say it.
const CHANNEL: f64 = 5e-11;
/// The length of a row of `MacroChannelInfo`.
const MACRO_ROW: usize = 24;
/// Electronvolts and unified mass units of a kilogram and a joule.
const CHARGE: f64 = 1.602_176_634e-19;
const DALTON: f64 = 1.660_539_066_60e-27;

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
                last = tree.value(at).ok().and_then(|v| u64_at(&v, 0));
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
        let (Some(at), Some(size), Some(scans)) = (u64_at(row, 0), u64_at(row, 8), u32_at(row, 16))
        else {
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

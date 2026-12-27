//! Stanford Research Systems analog scan files (RGA_analog_scan_format.pdf).
//! Serialized RGA documents use a separate format and are not ANA scans.
use crate::exchange::run::{Layout, One, Points, Run, Scan};
use crate::exchange::{broken, named};
use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};

const MAGIC: &[u8] = b"ANALOG_RGA_SCAN\0";
const HEADER: usize = 52;
const DATE: usize = 50;

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "srs-rga",
    contratto: CONTRATTO,
    estensioni: &[".ana"],
    riconosci: |fs| match fs.find(".ana") {
        Some(i) if fs.testa(i, MAGIC.len()) == MAGIC => Fiducia::Si,
        _ => Fiducia::No,
    },
    open,
};

fn text(bytes: &[u8]) -> Option<&str> {
    let s = std::str::from_utf8(bytes.split(|&b| b == 0).next()?)
        .ok()?
        .trim();
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic() || b == b' ')).then_some(s)
}

// Local wall clock. No time zone is recorded. Count Gregorian days so elapsed
// time remains correct across midnight, month boundaries and leap years.
fn timestamp(bytes: &[u8]) -> Option<(i64, String)> {
    let mut parts = text(bytes)?.split_ascii_whitespace();
    let month = parts.next()?;
    let m = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|s| s.eq_ignore_ascii_case(month))?;
    let day: i64 = parts.next()?.strip_suffix(',')?.parse().ok()?;
    let year: i64 = parts.next()?.parse().ok()?;
    let mut clock = parts.next()?.split(':');
    let h: u8 = clock.next()?.parse().ok()?;
    let min: u8 = clock.next()?.parse().ok()?;
    let sec: u8 = clock.next()?.parse().ok()?;
    let pm = match parts.next()? {
        "AM" => 0,
        "PM" => 12,
        _ => return None,
    };
    if parts.next().is_some()
        || clock.next().is_some()
        || !(1..=9999).contains(&year)
        || !(1..=12).contains(&h)
        || min >= 60
        || sec >= 60
    {
        return None;
    }
    let hour = h % 12 + pm;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let months = [
        31,
        28 + i64::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=months[m]).contains(&day) {
        return None;
    }
    let y = year - 1;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + months[..m].iter().sum::<i64>() + day - 1;
    Some((
        days * 86400 + i64::from(hour) * 3600 + i64::from(min) * 60 + i64::from(sec),
        format!(
            "{year:04}-{:02}-{day:02}T{hour:02}:{min:02}:{sec:02}",
            m + 1
        ),
    ))
}

struct Analog {
    first: f64,
    density: f64,
    rows: Vec<(u64, usize)>,
}

impl Analog {
    fn decode(&self, bytes: &[u8]) -> Points {
        bytes
            .chunks_exact(4)
            .enumerate()
            .filter_map(|(i, b)| {
                let value = f32::from_le_bytes(b.try_into().ok()?);
                value
                    .is_finite()
                    .then_some((self.first + i as f64 / self.density, value))
            })
            .unzip()
    }
}

impl Layout for Analog {
    fn points(&mut self, data: &mut dyn ReadAt, _: usize, k: usize) -> Result<Points> {
        let &(offset, len) = self.rows.get(k).ok_or_else(|| broken("ANA scan index"))?;
        let mut bytes = vec![0; len];
        data.read_at(offset, &mut bytes)?;
        Ok(self.decode(&bytes))
    }
}

fn index(data: &mut dyn ReadAt, size: u64, limits: &Limits) -> Result<(One, Analog)> {
    if size < HEADER as u64 {
        return Err(broken("Short ANA header"));
    }
    let mut header = [0; HEADER];
    data.read_at(0, &mut header)?;
    let word = |i: usize| u16::from_le_bytes([header[i], header[i + 1]]);
    let (first, last, density, count) = (word(30), word(32), word(34), word(36));
    if !header.starts_with(MAGIC)
        || first == 0
        || last < first
        || density == 0
        || 1 + u32::from(last - first) * u32::from(density) != u32::from(count)
    {
        return Err(broken("Invalid ANA scan grid"));
    }
    let unit = text(&header[38..48]).ok_or_else(|| broken("Invalid ANA unit"))?;
    let stride = DATE + 4 * usize::from(count);
    let rows = (size - HEADER as u64).div_ceil(stride as u64);
    if rows > limits.entries as u64 || usize::from(count) > limits.entries {
        return Err(broken("ANA entry limit"));
    }
    // Keep offsets and scan metadata, with scratch space for one profile.
    limits.fits(
        rows.saturating_mul(1024)
            .saturating_add(u64::from(count) * 32 + DATE as u64),
    )?;
    let mut layout = Analog {
        first: first.into(),
        density: density.into(),
        rows: Vec::new(),
    };
    let mut one = One::default();
    one.about.maker = Some("Stanford Research Systems".into());
    one.about
        .fields
        .push(("Signal unit".into(), unit.into(), false));
    one.about
        .fields
        .push(("Noise floor".into(), word(48).to_string(), false));
    one.about
        .fields
        .push(("Electron multiplier".into(), word(50).to_string(), false));
    read_scans(data, size, stride, unit, &mut layout, &mut one)?;
    traces(&mut one, unit);
    Ok((one, layout))
}

fn read_scans(
    data: &mut dyn ReadAt,
    size: u64,
    stride: usize,
    unit: &str,
    layout: &mut Analog,
    one: &mut One,
) -> Result<()> {
    let rows = (size - HEADER as u64).div_ceil(stride as u64);
    let mut buf = vec![0; stride];
    let mut origin = None;
    for i in 0..rows {
        let offset = HEADER as u64 + i * stride as u64;
        let len = (size - offset).min(stride as u64) as usize;
        if len < DATE + 4 {
            one.lost += 1;
            break;
        }
        data.read_at(offset, &mut buf[..len])?;
        let time = timestamp(&buf[..DATE]).and_then(|(seconds, iso)| {
            let start = origin.get_or_insert_with(|| {
                one.about.acquired = Some(iso);
                seconds
            });
            (seconds >= *start).then_some((seconds - *start) as f64 / 60.)
        });
        let points = layout.decode(&buf[DATE..len]);
        if points.0.is_empty() {
            one.lost += 1;
            continue;
        }
        layout.rows.push((offset + DATE as u64, len - DATE));
        one.scans.push(Scan {
            time,
            profile: true,
            partial: time.is_none() || DATE + points.0.len() * 4 != stride,
            fields: vec![("Signal unit".into(), unit.into())],
            level: 1,
            total: points.1.iter().copied().map(f64::from).sum(),
            top: f64::from(points.1.iter().copied().fold(f32::NEG_INFINITY, f32::max)),
            ..Scan::default()
        });
    }
    if one.scans.is_empty() {
        return Err(broken("No usable ANA scans"));
    }
    Ok(())
}

fn traces(one: &mut One, unit: &str) {
    // The default run traces assume detector counts. ANA reports signed
    // signals in its own unit. Do not place an undated scan on the clock.
    for (id, kind) in [("TIC", ChromKind::Tic), ("BPC", ChromKind::Bpc)] {
        let (time, intensity) = one
            .scans
            .iter()
            .filter_map(|s| {
                Some((
                    s.time?,
                    if kind == ChromKind::Tic {
                        s.total
                    } else {
                        s.top
                    },
                ))
            })
            .unzip();
        one.traces.push(Chromatogram {
            index: one.traces.len(),
            id: id.into(),
            kind,
            unit: unit.into(),
            q1: None,
            q3: None,
            time,
            intensity,
        });
    }
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let i = fs.find(".ana").ok_or_else(|| fs.not_accepted())?;
    let mut file = fs.members.remove(i);
    let (sample, layout) =
        index(&mut *file.data, file.dim, limits).map_err(|e| named(e, &file.name))?;
    Ok(Run {
        id: ENTRY.id,
        not_carried: &[],
        file,
        samples: vec![sample],
        layout: Box::new(layout),
    }
    .boxed())
}

#[cfg(test)]
mod tests;

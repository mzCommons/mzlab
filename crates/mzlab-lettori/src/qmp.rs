//! Pfeiffer Quadera measurements. Each channel has its own clock. Keep the
//! original samples as traces instead of interpolating a common scan grid.
mod jet;

use crate::exchange::run::{About, Layout, One, Points, Run};
use crate::exchange::{broken, named};
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};
use std::collections::BTreeMap;

const EXT: &str = ".qmp";
const MAGIC: &[u8] = b"\x00\x01\x00\x00Standard Jet DB\x00\x01\x00\x00\x00";

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "pfeiffer-qmp",
    contratto: CONTRATTO,
    estensioni: &[EXT],
    riconosci: |fs| match fs.find(EXT) {
        Some(i) if fs.testa(i, MAGIC.len()) == MAGIC => Fiducia::Si,
        _ => Fiducia::No,
    },
    open,
};

struct Traces;

impl Layout for Traces {
    fn points(&mut self, _: &mut dyn ReadAt, _: usize, k: usize) -> Result<Points> {
        Err(Error::new("error.badIndex").with("k", k))
    }
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let i = fs.find(EXT).ok_or_else(|| fs.not_accepted())?;
    let mut file = fs.members.remove(i);
    limits.fits(file.dim)?;
    let mut bytes = vec![0; usize::try_from(file.dim).map_err(|_| broken("QMP file size"))?];
    file.data.read_at(0, &mut bytes)?;
    let one = decode(&bytes, limits).map_err(|e| named(e, &file.name))?;
    Ok(Run {
        id: ENTRY.id,
        not_carried: &[("method", "Instrument settings and display layout")],
        file,
        samples: vec![one],
        layout: Box::new(Traces),
    }
    .boxed())
}

#[derive(Default)]
struct Channel {
    unit: usize,
    points: Vec<(i64, f64)>,
}

fn decode(bytes: &[u8], limits: &Limits) -> Result<One> {
    // Allow for the source, both long values, decoded pairs and output vectors.
    let free = limits.byte.saturating_sub(bytes.len() as u64);
    let limit = (free / 64).min(limits.entries as u64) as usize;
    let (blocks, mut lost) =
        jet::read(bytes, limit).ok_or_else(|| broken("QMP measurement history"))?;
    let mut series = BTreeMap::<u32, Channel>::new();
    let mut masses = BTreeMap::new();
    for block in blocks {
        // A mass summary repeats the final current and timestamp. Only use
        // an unambiguous pair, never infer a mass from table row order.
        if let Some(mass) = block.mass.filter(|m| *m > 0.0)
            && let [(t, value)] = block.points.as_slice()
        {
            masses
                .entry((*t, value.to_bits()))
                .and_modify(|m| *m = None)
                .or_insert(Some(mass));
            continue;
        }
        let ch = series.entry(block.component).or_default();
        if !ch.points.is_empty() && ch.unit != block.unit {
            lost += 1;
            continue;
        }
        ch.unit = block.unit;
        ch.points.extend(block.points);
    }
    let start = series
        .values()
        .flat_map(|c| &c.points)
        .map(|p| p.0)
        .min()
        .ok_or_else(|| broken("No QMP measurement points"))?;
    let mut ends = std::collections::BTreeSet::new();
    for ch in series.values_mut() {
        ch.points.sort_by_key(|p| p.0);
        if ch.unit == 1
            && let Some(&(t, v)) = ch.points.last()
            && !ends.insert((t, v.to_bits()))
        {
            masses.remove(&(t, v.to_bits()));
        }
    }
    let mut traces = Vec::new();
    for (component, ch) in series {
        let &(t, v) = ch
            .points
            .last()
            .ok_or_else(|| broken("Empty QMP channel"))?;
        let mass = masses
            .get(&(t, v.to_bits()))
            .copied()
            .flatten()
            .filter(|_| ch.unit == 1);
        let id = match mass {
            Some(m) => format!("SIM SIC Q1={m} channel={component}"),
            None => format!("Channel {component}"),
        };
        let unit = match ch.unit {
            1 => "ampere",
            7 => "volt",
            _ => "",
        };
        let (time, intensity) = ch
            .points
            .into_iter()
            .map(|(t, v)| ((t - start) as f64 / 600_000_000.0, v))
            .unzip();
        traces.push(Chromatogram {
            index: traces.len(),
            id,
            kind: if mass.is_some() {
                ChromKind::Sic
            } else {
                ChromKind::Analog
            },
            q1: mass,
            q3: None,
            unit: unit.into(),
            time,
            intensity,
        });
    }
    Ok(One {
        traces,
        lost,
        about: About {
            maker: Some("Pfeiffer Vacuum".into()),
            ..About::default()
        },
        ..One::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: u32, unit: u16, mass: Option<f64>, ticks: i64, value: f64) -> Vec<u8> {
        let mut data = vec![0; 80];
        data[0] = 29;
        data[6..10].copy_from_slice(&id.to_le_bytes());
        data[44] = u8::from(mass.is_some());
        data[56] = 1;
        data[62..64].copy_from_slice(&unit.to_le_bytes());
        data[66] = 11;
        data[68] = 1;
        data[78] = 3;
        let mut offsets = vec![80u16; 8];
        for field in [
            mass.map(f64::to_le_bytes),
            Some(value.to_le_bytes()),
            Some(ticks.to_le_bytes()),
        ] {
            if let Some(bytes) = field {
                data.extend(0x80000008u32.to_le_bytes());
                data.extend([0; 8]);
                data.extend(bytes);
            }
            offsets.push(data.len() as u16);
        }
        data.extend(offsets.into_iter().rev().flat_map(u16::to_le_bytes));
        data.extend([10, 0, 255, 255, 255, 255]);
        data
    }

    fn database(rows: &[Vec<u8>]) -> Vec<u8> {
        let mut file = vec![0; 3 * 4096];
        file[..MAGIC.len()].copy_from_slice(MAGIC);
        let table = &mut file[4096..8192];
        table[0] = 2;
        table[16] = rows.len() as u8;
        table[45] = 29;
        let mut pos = 63 + 25 * 29;
        for i in 0..29 {
            let name = match i {
                0 => "MeasureDataHistoryID",
                1 => "DeviceComponentDataID",
                26 => "MeasureDataHistoryZDataBlob",
                27 => "MeasureDataHistoryYDataBlob",
                28 => "MeasureDataHistoryXDataBlob",
                _ => "Other",
            };
            table[pos] = (2 * name.len()) as u8;
            pos += 2;
            for byte in name.bytes() {
                table[pos] = byte;
                pos += 2;
            }
        }
        let page = &mut file[8192..];
        page[0] = 1;
        page[4] = 1;
        page[12] = rows.len() as u8;
        let mut end = 4096;
        for (i, r) in rows.iter().enumerate() {
            let start = end - r.len();
            page[start..end].copy_from_slice(r);
            page[14 + 2 * i..16 + 2 * i].copy_from_slice(&(start as u16).to_le_bytes());
            end = start;
        }
        file
    }

    #[test]
    fn independent_clocks_and_mass_summary() {
        let bytes = database(&[
            record(9, 1, Some(40.), 600000100, 2.),
            record(2, 7, None, 300000100, 4.),
            record(1, 1, None, 600000100, 2.),
            record(1, 1, None, 100, -1.),
        ]);
        let sample = decode(&bytes, &Limits::sito()).unwrap();
        assert_eq!(sample.lost, 0);
        assert_eq!(sample.traces.len(), 2);
        let current = &sample.traces[0];
        assert_eq!(current.q1, Some(40.));
        assert_eq!(current.time, [0., 1.]);
        assert_eq!(current.intensity, [-1., 2.]);
        assert_eq!(current.unit, "ampere");
        assert_eq!(sample.traces[1].unit, "volt");
        assert_eq!(sample.traces[1].time, [0.5]);
        assert!(jet::read(&bytes, 3).is_none());
    }

    #[test]
    fn damaged_row_and_ambiguous_mass() {
        let mut bytes = database(&[
            record(9, 1, Some(40.), 100, 2.),
            record(1, 1, None, 100, 2.),
            record(2, 1, None, 100, 2.),
            record(3, 1, None, 100, f64::NAN),
        ]);
        let sample = decode(&bytes, &Limits::sito()).unwrap();
        assert_eq!(sample.lost, 1);
        assert_eq!(sample.traces.len(), 2);
        assert!(sample.traces.iter().all(|c| c.q1.is_none()));
        bytes[4096 + 16] = 6;
        assert_eq!(decode(&bytes, &Limits::sito()).unwrap().lost, 3);
        assert!(decode(&bytes[..8192], &Limits::sito()).is_err());
    }
}

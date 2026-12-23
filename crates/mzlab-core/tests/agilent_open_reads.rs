//! Count logical reads at the shared Agilent reader boundary, before browser read-ahead.
mod agilent_synth;

use agilent_synth::{encode, sample};
use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::{self, FileSet, Limits, Member};
use mzlab_core::{Error, Result};
use std::cell::RefCell;
use std::rc::Rc;

/// Scans read at the opening for each kind of scan (`points_check::LEARN`); this run has one kind.
const LEARN: usize = 9;

type Log = Rc<RefCell<Vec<(&'static str, u64, usize)>>>;

struct Input {
    name: &'static str,
    bytes: Vec<u8>,
    log: Log,
    stop: Option<(&'static str, u64)>,
}

impl ReadAt for Input {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.log.borrow_mut().push((self.name, offset, buf.len()));
        if self
            .stop
            .is_some_and(|(name, at)| name == self.name && offset >= at)
        {
            return Err(Error::new("err.load.cancelled"));
        }
        self.bytes.read_at(offset, buf)
    }
}

fn folder(n: usize, stop: Option<(&'static str, u64)>) -> (FileSet, Log) {
    let log = Log::default();
    let mut scans = sample();
    for i in 4..n {
        let mut s = sample().remove(0);
        s.time = 3.0 + i as f64 / 100.;
        scans.push(s);
    }
    let (scan, peak) = encode(&scans);
    let members = [
        ("MSScan.bin", scan),
        ("MSPeak.bin", peak),
        ("Devices.xml", b"<Devices/>".to_vec()),
    ]
    .into_iter()
    .map(|(name, bytes)| Member {
        name: format!("test.D/AcqData/{name}"),
        dim: bytes.len() as u64,
        data: Box::new(Input {
            name,
            bytes,
            log: log.clone(),
            stop,
        }),
        sha1: None,
    })
    .collect();
    (FileSet { members }, log)
}

#[test]
fn the_index_needs_no_peak_and_each_selection_reads_only_its_range() {
    let mut reference = None;
    for limits in [Limits::sito(), Limits::desktop()] {
        let (fs, log) = folder(12_000, None);
        let mut reader = readers::open(fs, &limits).unwrap();
        let index = reader.index(0).unwrap().to_vec();
        assert_eq!(index.len(), 12_000);
        assert_eq!((index[0].tic, index[2].tic), (830.5, 0.0));
        let cold = log.take();
        // the points are read only for the few scans the reader learns the rules of the run from
        let learnt: Vec<_> = cold.iter().filter(|r| r.0 == "MSPeak.bin").collect();
        assert!(learnt.len() <= LEARN, "{} scans", learnt.len());
        assert!(learnt.iter().all(|&&(_, at, n)| index.iter().any(|s| {
            s.position
                .is_some_and(|p| (p.offset, p.length as usize) == (at, n))
        })));
        assert_eq!(reader.index(0).unwrap(), index);
        assert!(log.borrow().is_empty());
        let mut selected = Vec::new();
        for k in [11999, 0, 3, 1, 0] {
            let s = reader.scan(0, k).unwrap();
            let pos = index[k].position.unwrap();
            assert_eq!(
                log.take(),
                vec![("MSPeak.bin", pos.offset, pos.length as usize)]
            );
            assert_eq!(s.rt, index[k].rt);
            assert_eq!(s.mz, vec![50.5, 84.0, 86.25]);
            assert_eq!(
                s.intensity.iter().copied().map(f64::from).sum::<f64>(),
                index[k].tic
            );
            selected.push(s);
        }
        if let Some(first) = &reference {
            assert_eq!(first, &selected);
        } else {
            reference = Some(selected);
        }
        assert!(cold.iter().all(|&(_, _, n)| n <= 1 << 20));
    }
}

#[test]
fn cancellation_stops_the_index_and_optional_metadata() {
    for stop in [("MSScan.bin", 1 << 20), ("Devices.xml", 0)] {
        let (fs, log) = folder(12_000, Some(stop));
        let result = readers::open(fs, &Limits::sito());
        assert_eq!(
            result.err().map(|e| e.key),
            Some("err.load.cancelled"),
            "{stop:?}"
        );
        assert_eq!(log.borrow().last().unwrap().0, stop.0);
    }
}

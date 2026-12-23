//! What a run of the set carries besides its scans: a trailer record per scan, a status log of one record and a tune value; and the logs of a pump, an oven or a sampler. Invented numbers.
use crate::bytes::{pascal, put_f32, put_f64, put_u32};
use crate::head::Device;
use crate::index::{run_header, Addresses, RunFacts};
use crate::writer::{MsWriter, RawWriter};
use std::io::{Cursor, Read, Seek, Write};

/// The trailer fields every run of the set carries: (type, label); 8 is a 32-bit integer, 10 and 11 a 32- and a 64-bit real.
pub(crate) const TRAILER: [(u32, &str); 5] = [
    (8, "Micro Scan Count:"),
    (10, "Ion Injection Time (ms):"),
    (8, "Master Scan Number:"),
    (8, "Charge State:"),
    (11, "Monoisotopic M/Z:"),
];

/// The trailer record of a scan of `level` whose survey scan is number `master`.
pub(crate) fn trailer_record(level: u8, master: usize) -> Vec<u8> {
    let (master, charge) = if level > 1 {
        (master as u32, 2)
    } else {
        (0, 0)
    };
    let mut b = Vec::new();
    put_u32(&mut b, 1);
    put_f32(&mut b, 12.0);
    put_u32(&mut b, master);
    put_u32(&mut b, charge);
    put_f64(&mut b, 0.0);
    b
}

/// The logs of a run: a spray voltage and a capillary temperature once, and the same as tune values.
pub(crate) fn logs(ms: &mut MsWriter<'_, Cursor<Vec<u8>>>) {
    const FIELDS: [(u32, u32, &str); 2] = [
        (11, 2, "Spray Voltage (kV):"),
        (11, 1, "Capillary Temp (C):"),
    ];
    let values = [3.5f64, 275.0].map(f64::to_le_bytes).concat();
    let mut record = 0.01f32.to_le_bytes().to_vec();
    record.extend(&values);
    ms.status(&FIELDS, &[record]);
    ms.tune(&FIELDS, values);
}

impl<W: Read + Write + Seek> RawWriter<W> {
    /// Writes a controller with logs and no value (a pump, an oven): the labels of its status log, one record per instant (minutes, values) and its
    /// messages (minutes, text); its run-header address.
    pub fn device_log(
        &mut self,
        labels: &[&str],
        records: &[(f32, Vec<f32>)],
        messages: &[(f32, &str)],
    ) -> std::io::Result<u64> {
        let mut b = Vec::new();
        put_u32(&mut b, labels.len() as u32);
        for label in labels {
            put_u32(&mut b, 10); // a 32-bit real
            put_u32(&mut b, 0);
            b.extend(pascal(label));
        }
        let status = self.position() + b.len() as u64;
        for (t, values) in records {
            put_f32(&mut b, *t);
            values.iter().for_each(|v| put_f32(&mut b, *v));
        }
        let errors = self.position() + b.len() as u64;
        put_u32(&mut b, 0);
        for (t, message) in messages {
            put_f32(&mut b, *t);
            b.extend(pascal(message));
        }
        let own = self.position() + b.len() as u64;
        let facts = RunFacts {
            scans: 0,
            events: 0,
            trailers: 0,
            status: records.len() as u32,
            errors: messages.len() as u32,
            largest: 0.0,
            mass: (0.0, 0.0),
            decimals: 2,
            times: (0.0, 0.0),
            device: (Device::Other, self.controllers.len() as u32),
        };
        let at = Addresses {
            status,
            errors,
            own,
            ..Addresses::default()
        };
        b.extend(run_header(self.version, &facts, &at));
        self.put(&b)?;
        self.controllers.push((Device::Other, own));
        Ok(own)
    }
}

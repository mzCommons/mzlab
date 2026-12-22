//! The status log of the other controllers (pump, column oven, sampler): records of named values over time, in the layout of the log of the mass
//! spectrometer. Flow, composition, pressure and oven temperature of the run are here even when no channel of the file has them.
use std::io::{Read, Seek};

use super::*;
use crate::status_log::{read_before, StatusLog};

/// The status log of one controller that is not the mass spectrometer.
#[derive(Debug)]
pub struct DeviceLog {
    /// Position of the controller in the list of the file.
    pub controller: usize,
    pub log: StatusLog,
}

impl RawFileReader {
    /// The device logs with at least two records. A log whose records have a counter in place of the time (the audit trail) is not one of them; a log
    /// that cannot be read counts in the second value.
    pub fn device_logs<R: Read + Seek>(&self, source: &mut R) -> (Vec<DeviceLog>, usize) {
        let mut r = BinaryReader::new(source);
        let (mut out, mut unread) = (Vec::new(), 0);
        let addrs = &self.raw_file_info.preamble.run_header_addrs;
        for (controller, &addr) in addrs.iter().enumerate() {
            if addr == 0 || self.unread_header(addr) {
                continue;
            }
            let Ok(rh) = r
                .seek_to(addr)
                .and_then(|()| RunHeader::read(&mut r, self.version))
            else {
                continue;
            };
            let n = rh.sample_info.inst_log_length;
            if self.is_ms_run(&rh) || n < 2 {
                continue;
            }
            let region = rh.error_log_addr.saturating_sub(rh.inst_log_addr);
            match read_before(&mut r, rh.inst_log_addr, n, region) {
                Ok(Some(log)) if counter(log.times_min()) => {}
                Ok(Some(log)) => out.push(DeviceLog { controller, log }),
                _ => unread += 1,
            }
        }
        (out, unread)
    }
}

/// Whether the times are 0, 1, 2...: the number of the record, not a time.
fn counter(t: &[f32]) -> bool {
    t.iter().enumerate().all(|(k, t)| *t == k as f32)
}

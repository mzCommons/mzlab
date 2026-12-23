//! The ion-mobility part of the Agilent reader: the files of the frames, taken from the folder for `ims.rs`.

use super::super::ims::{self, Ims};
use super::*;

/// The frames of the run.
pub(super) const FRAMES: &str = "AcqData/IMSFrame.bin";
pub(super) const FRAMES_XSD: &str = "AcqData/IMSFrame.xsd";
pub(super) const FRAME_METHODS: &str = "AcqData/IMSFrameMeth.xml";

fn lack(name: &str) -> Error {
    Error::new("err.file.agilent").with("detail", format!("{name} is missing"))
}

/// `MSScan.bin` of an ion-mobility run with its size, taken out of the folder: it holds a record for every drift bin and is not read whole.
pub(super) fn take_ims(fs: &mut FileSet) -> Option<(Box<dyn ReadAt>, u64)> {
    let x = find(fs, XSD).filter(|&x| fs.members[x].dim <= 1 << 20)?;
    let xsd = fs.testa(x, fs.members[x].dim as usize);
    let m = find(fs, SCAN).filter(|_| ims::is_ims(&xsd))?;
    let m = &mut fs.members[m];
    let len = std::mem::take(&mut m.dim);
    Some((
        std::mem::replace(&mut m.data, Box::new(Vec::<u8>::new())),
        len,
    ))
}

/// The run of the frames in `scan` (`take_ims`), with the small files of the folder that `get` has.
pub(super) fn open_run<'a>(
    name: &str,
    scan: (Box<dyn ReadAt>, u64),
    fs: &FileSet,
    get: impl Fn(&str) -> Option<&'a [u8]>,
    files: &Files,
) -> Result<(AgilentD, Ims)> {
    find(fs, PROFILE).ok_or_else(|| lack(PROFILE))?;
    let need = |n: &str| get(n).ok_or_else(|| lack(n));
    let own = ims::FrameFiles {
        xsd: need(XSD)?,
        frames: need(FRAMES)?,
        frames_xsd: need(FRAMES_XSD)?,
        methods: need(FRAME_METHODS)?,
    };
    Ims::open(name, scan, &own, files, files.ms_peak_len)
}

/// Names `MSPeak.bin` as not decoded: the peaks the maker's program found over the whole run.
pub(super) fn note_peaks(d: &mut AgilentD, fs: &FileSet) {
    let bytes = find(fs, PEAK).map_or(0, |i| fs.members[i].dim);
    if bytes > 0 {
        d.metadata.push(super::super::meta::Item {
            origin: PEAK.into(),
            name: "undecoded bytes".into(),
            value: bytes.to_string(),
        });
    }
}

//! The detectors of a ChemStation run, in files beside its mass spectra: the UV spectra of a diode array (`dad1.uv`) and one trace for each signal of a detector
//! (`dad1A.ch`, `FID1A.ch`). Layouts and what was seen of them: `docs/agenti/agilent-detectors.md`. Numbers are big-endian in the head and in the traces,
//! little-endian in the UV records.

use crate::mzml::{ChromKind, Chromatogram};
use crate::wiff::dad::DadData;

/// Where the points of a trace begin, and the UV records.
const CH_DATA: usize = 0x1800;
const UV_DATA: usize = 0x1000;
/// The head of a UV record: its kind (67), its length, the time (ms), the first and last wavelength and the step (twentieths of nm), 8 bytes of settings.
const UV_HEAD: usize = 22;
const UV_KIND: u16 = 67;

fn at<const N: usize>(b: &[u8], from: usize) -> Option<[u8; N]> {
    b.get(from..)?.first_chunk().copied()
}

fn f64_at(b: &[u8], from: usize) -> Option<f64> {
    at(b, from)
        .map(f64::from_be_bytes)
        .filter(|v| v.is_finite())
}

/// The factor of the counts; a head without a usable one is not a file of these.
fn scale(b: &[u8], from: usize) -> Option<f64> {
    f64_at(b, from).filter(|v| *v != 0.0)
}

/// The text at `from`: a byte with its length, then UTF-16.
fn text(b: &[u8], from: usize) -> String {
    let n = b.get(from).map_or(0, |n| usize::from(*n));
    let units = b.get(from + 1..from + 1 + 2 * n).unwrap_or(&[]);
    let units: Vec<u16> = (units.chunks_exact(2))
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units).trim().to_string()
}

/// The version a file begins with, as a text after its length.
fn version(b: &[u8]) -> &[u8] {
    let n = b.first().map_or(0, |n| usize::from(*n));
    b.get(1..1 + n).unwrap_or(&[])
}

/// The spectra of a diode array: the times and the total of each, and the head of the matrix, which is decoded again when asked.
#[derive(Debug, Clone)]
pub(crate) struct Uv {
    bytes: std::sync::Arc<Vec<u8>>,
    scale: f64,
    /// First, last wavelength and step in twentieths of nm.
    axis: [u16; 3],
    time: Vec<f64>,
    total: Vec<f64>,
    /// Spectra the head declares and the file does not give.
    pub(super) lost: usize,
}

/// The absorbances of a record in counts, added to `out`: each value is the difference from the one before, or -32768 and the value itself in 4 bytes.
fn uv_row(mut b: &[u8], channels: usize, scale: f64, out: &mut Vec<f32>) -> Option<f64> {
    let (mut v, mut sum) = (0i32, 0i64);
    for _ in 0..channels {
        let d = i16::from_le_bytes(at(b, 0)?);
        b = &b[2..];
        if d == i16::MIN {
            v = i32::from_le_bytes(at(b, 0)?);
            b = &b[4..];
        } else {
            v = v.wrapping_add(i32::from(d));
        }
        sum += i64::from(v);
        out.push((f64::from(v) * scale) as f32);
    }
    b.is_empty().then_some(sum as f64 * scale)
}

impl Uv {
    /// `None` when the file is not of the version known, or has no spectrum that reads.
    pub(super) fn read(bytes: std::sync::Arc<Vec<u8>>) -> Option<Uv> {
        let b = bytes.as_slice();
        if version(b) != b"131" {
            return None;
        }
        let (declared, scale) = (u32::from_be_bytes(at(b, 0x116)?), scale(b, 0xC0D)?);
        let head = b.get(UV_DATA..)?;
        let word = |k| at(head, k).map(u16::from_le_bytes);
        let axis = [word(8)?, word(10)?, word(12)?];
        if word(0)? != UV_KIND || axis[2] == 0 || axis[1] < axis[0] || axis[0] == 0 {
            return None;
        }
        let mut uv = Uv {
            bytes: bytes.clone(),
            scale,
            axis,
            time: Vec::new(),
            total: Vec::new(),
            lost: 0,
        };
        (uv.time, uv.total, _) = uv.rows(false);
        uv.lost = (declared as usize).saturating_sub(uv.time.len());
        (!uv.time.is_empty()).then_some(uv)
    }

    fn channels(&self) -> usize {
        usize::from((self.axis[1] - self.axis[0]) / self.axis[2]) + 1
    }

    /// The times (min), the totals and, when `keep`, the matrix. A record that does not decode, or on other wavelengths, is left out; the first that is no
    /// record at all (the table of the times, the end of a cut file) ends the walk.
    fn rows(&self, keep: bool) -> (Vec<f64>, Vec<f64>, Vec<f32>) {
        let (mut time, mut total, mut matrix) = (Vec::new(), Vec::new(), Vec::new());
        let n = self.channels();
        let mut rest = self.bytes.get(UV_DATA..).unwrap_or(&[]);
        while let Some(head) = rest.first_chunk::<UV_HEAD>() {
            let word = |k: usize| u16::from_le_bytes([head[k], head[k + 1]]);
            let len = usize::from(word(2));
            if word(0) != UV_KIND || len < UV_HEAD || len > rest.len() {
                break;
            }
            let (record, after) = rest.split_at(len);
            rest = after;
            let start = if keep { matrix.len() } else { 0 };
            matrix.truncate(start);
            let same = [word(8), word(10), word(12)] == self.axis;
            let sum = uv_row(&record[UV_HEAD..], n, self.scale, &mut matrix).filter(|_| same);
            match sum {
                Some(sum) => {
                    let ms = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
                    time.push(f64::from(ms) / 60000.0);
                    total.push(sum);
                }
                None => matrix.truncate(start),
            }
        }
        (time, total, matrix)
    }

    pub(super) fn trace(&self) -> Chromatogram {
        chromatogram(
            "DAD TWC".into(),
            "mAU".into(),
            self.time.clone(),
            self.total.clone(),
        )
    }

    #[cfg(any(not(target_family = "wasm"), feature = "uv-out", feature = "mappa-dad"))]
    pub(super) fn matrix(&self) -> DadData {
        let (time_min, twc_mau, matrix_mau) = self.rows(true);
        let nm = |k: usize| (f64::from(self.axis[0]) + k as f64 * f64::from(self.axis[2])) / 20.0;
        let ends = time_min.first().zip(time_min.last());
        DadData {
            duration_min: ends.map_or(0.0, |(a, b)| b - a),
            time_min,
            twc_mau,
            wavelengths_nm: (0..self.channels()).map(nm).collect(),
            wl_start_nm: nm(0),
            wl_stop_nm: nm(self.channels() - 1),
            wl_step_nm: f64::from(self.axis[2]) / 20.0,
            matrix_mau,
        }
    }
}

fn chromatogram(id: String, unit: String, time: Vec<f64>, intensity: Vec<f64>) -> Chromatogram {
    Chromatogram {
        index: 0,
        id,
        kind: if unit == "mAU" {
            ChromKind::Pda
        } else {
            ChromKind::Analog
        },
        q1: None,
        q3: None,
        unit,
        time,
        intensity,
    }
}

/// Version 130: blocks of `0x10`, a count and that many values, each the difference from the one before, or -32768 and the value itself in 4 bytes.
fn blocks(b: &[u8]) -> (Vec<f64>, bool) {
    let (mut y, mut v, mut p) = (Vec::new(), 0i32, 0);
    while let Some([0x10, n]) = at(b, p) {
        p += 2;
        for _ in 0..n {
            let Some(d) = at(b, p).map(i16::from_be_bytes) else {
                return (y, false);
            };
            p += 2;
            if d == i16::MIN {
                let Some(whole) = at(b, p).map(i32::from_be_bytes) else {
                    return (y, false);
                };
                (v, p) = (whole, p + 4);
            } else {
                v = v.wrapping_add(i32::from(d));
            }
            y.push(f64::from(v));
        }
    }
    // two zero bytes close the last block
    (y, at(b, p) == Some([0, 0]))
}

/// Version 181: each value changes the slope by a difference, or is 32767 and the value itself in 6 bytes.
fn slopes(b: &[u8]) -> (Vec<f64>, bool) {
    let (mut y, mut v, mut slope, mut p) = (Vec::new(), 0i64, 0i64, 0);
    while let Some(d) = at(b, p).map(i16::from_be_bytes) {
        p += 2;
        if d == i16::MAX {
            let Some([a, c, e, f, g, h]) = at(b, p) else {
                return (y, false);
            };
            let sign = if a & 0x80 != 0 { 0xff } else { 0 };
            (v, slope, p) = (i64::from_be_bytes([sign, sign, a, c, e, f, g, h]), 0, p + 6);
        } else {
            slope = slope.wrapping_add(i64::from(d));
            v = v.wrapping_add(slope);
        }
        y.push(v as f64);
    }
    (y, p == b.len())
}

/// Version 179: plain little-endian `f64`, as many as the head says.
fn plain(b: &[u8], want: usize) -> (Vec<f64>, bool) {
    let y: Vec<f64> = (b.chunks_exact(8).take(want))
        .filter_map(|c| at(c, 0).map(f64::from_le_bytes))
        .collect();
    let whole = y.len() == want;
    (y, whole)
}

/// Why a signal file gives no trace.
const CUT: &str = "cut short, its trace is not read";

/// The values, the first and last time (ms) and the number of steps between them.
struct Values {
    y: Vec<f64>,
    ends: (f64, f64),
    gaps: usize,
    whole: bool,
}

const CH_VERSIONS: [&[u8]; 3] = [b"130", b"179", b"181"];

fn values(b: &[u8]) -> Result<Values, String> {
    let v = version(b);
    let head = || CUT.to_string();
    let data = b.get(CH_DATA..).ok_or_else(head)?;
    let raw: [[u8; 4]; 2] = [
        at(b, 0x11A).ok_or_else(head)?,
        at(b, 0x11E).ok_or_else(head)?,
    ];
    let float = raw.map(|b| f64::from(f32::from_be_bytes(b)));
    match v {
        b"130" => {
            let (y, whole) = blocks(data);
            let [a, z] = raw.map(|b| f64::from(i32::from_be_bytes(b)));
            let gaps = y.len().saturating_sub(1);
            Ok(Values {
                gaps,
                y,
                ends: (a, z),
                whole,
            })
        }
        // the end is one step after the last point; the head has no count, and the steps seen are whole milliseconds: another one is of a file cut short
        b"181" => {
            let (y, whole) = slopes(data);
            let gaps = y.len();
            let step = (float[1] - float[0]) / gaps.max(1) as f64;
            let whole = whole && (step - step.round()).abs() < 0.01;
            Ok(Values {
                gaps,
                y,
                ends: (float[0], float[1]),
                whole,
            })
        }
        _ => {
            let want = at(b, 0x116).map_or(0, |b| u32::from_be_bytes(b) as usize);
            let (y, whole) = plain(data, want);
            Ok(Values {
                gaps: want.saturating_sub(1),
                y,
                ends: (float[0], float[1]),
                whole,
            })
        }
    }
}

/// The trace of the signal file `name`, and what it lacks; an error says why there is none.
pub(super) fn signal(name: &str, b: &[u8]) -> Result<(Chromatogram, Option<String>), String> {
    let v = values(b)?;
    let counted = version(b) == b"179"; // the head has the number of its points: a file cut short keeps its times
    let (zero, scale) = f64_at(b, 0x1274)
        .zip(scale(b, 0x127C))
        .ok_or("no scale of its values")?;
    let (t0, t1) = v.ends;
    if v.y.is_empty() || !(v.whole || counted) || !(t0.is_finite() && t1.is_finite() && t1 >= t0) {
        return Err(CUT.into());
    }
    let lost =
        (counted && !v.whole).then(|| format!("{} of {} points read", v.y.len(), v.gaps + 1));
    let step = (t1 - t0) / v.gaps.max(1) as f64;
    let points =
        v.y.iter()
            .enumerate()
            .map(|(k, y)| ((t0 + k as f64 * step) / 60000.0, y * scale + zero));
    let (time, y) = points.filter(|(_, y)| y.is_finite()).unzip();
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let says = text(b, 0x1075);
    // «DAD A, Sig=254,4 Ref=off» in `dad1A.ch`: the name of the file has the detector and its channel
    let says = match says.split_once(", ") {
        Some((head, rest)) if head.len() <= 5 => rest.trim(),
        _ => says.as_str(),
    };
    let mut id = stem.to_ascii_uppercase();
    if !says.is_empty() {
        id = format!("{id}: {says}");
    }
    Ok((chromatogram(id, text(b, 0x104C), time, y), lost))
}

/// What the detector files of a folder give.
#[derive(Default)]
pub(super) struct Found {
    pub(super) uv: Option<Uv>,
    pub(super) traces: Vec<Chromatogram>,
    pub(super) notes: Vec<String>,
    /// The files read, no longer listed as not decoded.
    pub(super) files: Vec<String>,
    /// How many files of a known layout do not read whole.
    pub(super) damaged: usize,
}

/// Reads `files` (name, bytes), in order: the total of the diode array comes first, then the traces by name.
pub(super) fn read(files: &[(String, std::sync::Arc<Vec<u8>>)]) -> Found {
    let mut found = Found::default();
    for (name, bytes) in files {
        let is_uv = name.to_ascii_lowercase().ends_with(".uv");
        let known: &[&[u8]] = if is_uv { &[b"131"] } else { &CH_VERSIONS };
        let v = version(bytes);
        let note = if !v.is_empty() && !known.contains(&v) {
            // a layout never seen, or no file of a detector: said in the document, and nothing of it counts as damaged
            let v = String::from_utf8_lossy(v.get(..8).unwrap_or(v));
            Some(format!("version {v} of the file is not known"))
        } else {
            let note = if is_uv {
                found.take_uv(name, bytes)
            } else {
                found.take_signal(name, bytes)
            };
            found.damaged += usize::from(note.is_some());
            note
        };
        found
            .notes
            .extend(note.map(|text| format!("{name}: {text}")));
    }
    found
}

impl Found {
    fn take_uv(&mut self, name: &str, bytes: &std::sync::Arc<Vec<u8>>) -> Option<String> {
        let uv = Uv::read(bytes.clone()).filter(|_| self.uv.is_none());
        let Some(uv) = uv else {
            return Some("its spectra are not read".into());
        };
        let n = uv.time.len();
        let note = (uv.lost > 0).then(|| format!("{n} of {} UV spectra read", n + uv.lost));
        self.traces.insert(0, uv.trace());
        self.uv = Some(uv);
        self.files.push(name.into());
        note
    }

    fn take_signal(&mut self, name: &str, bytes: &[u8]) -> Option<String> {
        match signal(name, bytes) {
            Ok((t, note)) => {
                self.traces.push(t);
                self.files.push(name.into());
                note
            }
            Err(e) => Some(e),
        }
    }
}

impl super::AgilentD {
    /// The detector files of a ChemStation run: their traces, the UV spectra, and the names of the ones not read.
    pub(crate) fn with_detectors(mut self, files: &[(String, std::sync::Arc<Vec<u8>>)]) -> Self {
        use sha1::{Digest as _, Sha1};
        let found = read(files);
        for (name, b) in files {
            let sha: String = (Sha1::digest(b.as_slice()).iter())
                .map(|x| format!("{x:02x}"))
                .collect();
            self.file_sha1.push((name.clone(), sha));
            if !found.files.contains(name) {
                self.metadata.push(super::meta::Item {
                    origin: name.clone(),
                    name: "undecoded bytes".into(),
                    value: b.len().to_string(),
                });
            }
        }
        self.uv = found.uv;
        self.detectors_lost = found.damaged;
        for t in found.traces {
            // a MassHunter GC writes the same trace in `AcqData` too: that one stays, with the unit only the `.ch` has
            match self.traces.iter_mut().find(|h| same_points(h, &t)) {
                Some(h) => h.unit = t.unit,
                None => self.traces.push(t),
            }
        }
        self.notes.extend(found.notes);
        self
    }
}

/// The same points, as far as the 4 bytes of a value in `AcqData` tell.
fn same_points(a: &Chromatogram, b: &Chromatogram) -> bool {
    let near = |(x, y): (&f64, &f64)| (x - y).abs() <= 1e-6 * x.abs().max(y.abs());
    a.time.len() == b.time.len()
        && a.time.iter().zip(&b.time).all(near)
        && a.intensity.iter().zip(&b.intensity).all(near)
}

#[cfg(test)]
#[path = "detector_tests.rs"]
mod tests;

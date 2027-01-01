//! `FilePass` as bytes and back, for a caller whose passes run apart from the one that joins them (the workers of the page): every number keeps its
//! bits, so `Job::finish` gives the same table and log. Only for the same build: the bytes have no version and are never stored.

use mzlab_core::error::{Error, Result};
use mzlab_core::ionfill::Exposure;
use mzlab_core::ionscale::{Factor, ScanKind, Source};
use mzlab_core::mzcal::{Evidence, Offset};
use mzlab_core::quant_ions::{FileScale, PeakIons};

use super::filelog::FileLog;
use super::ions::RowIons;
use super::offsets::GroupOffset;
use super::polarity::Sides;
use super::replicates::{Cand, RowRep};
use super::rtref::RtShift;
use super::run::{FilePass, Hit, Row};

/// The bytes written and the fixed words seen so far: a word is written once, then its number.
#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    words: Vec<&'static str>,
}

struct Reader<'a> {
    left: &'a [u8],
    words: Vec<&'static str>,
}

fn broken() -> Error {
    Error::new("error.io")
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.left.split_at_checked(n).ok_or_else(broken)?;
        self.left = b;
        Ok(a)
    }
}

trait Wire: Sized {
    fn put(&self, w: &mut Writer);
    fn get(r: &mut Reader) -> Result<Self>;
}

impl Wire for u8 {
    fn put(&self, w: &mut Writer) {
        w.out.push(*self);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok(r.take(1)?[0])
    }
}

impl Wire for bool {
    fn put(&self, w: &mut Writer) {
        u8::from(*self).put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok(u8::get(r)? != 0)
    }
}

impl Wire for i8 {
    fn put(&self, w: &mut Writer) {
        self.to_le_bytes()[0].put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok(i8::from_le_bytes([u8::get(r)?]))
    }
}

impl Wire for u64 {
    fn put(&self, w: &mut Writer) {
        w.out.extend_from_slice(&self.to_le_bytes());
    }
    fn get(r: &mut Reader) -> Result<Self> {
        let b = r.take(8)?.try_into().map_err(|_| broken())?;
        Ok(u64::from_le_bytes(b))
    }
}

impl Wire for f64 {
    fn put(&self, w: &mut Writer) {
        self.to_bits().put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok(f64::from_bits(u64::get(r)?))
    }
}

impl Wire for usize {
    fn put(&self, w: &mut Writer) {
        (*self as u64).put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        usize::try_from(u64::get(r)?).map_err(|_| broken())
    }
}

impl Wire for String {
    fn put(&self, w: &mut Writer) {
        self.len().put(w);
        w.out.extend_from_slice(self.as_bytes());
    }
    fn get(r: &mut Reader) -> Result<Self> {
        let n = usize::get(r)?;
        String::from_utf8(r.take(n)?.to_vec()).map_err(|_| broken())
    }
}

impl Wire for &'static str {
    fn put(&self, w: &mut Writer) {
        let k = w.words.iter().position(|x| x == self);
        k.unwrap_or(w.words.len()).put(w);
        if k.is_none() {
            self.to_string().put(w);
            w.words.push(self);
        }
    }
    /// A word of the engine (a flag, a status): a few in all, each kept for the life of the program the first time a pass brings it.
    fn get(r: &mut Reader) -> Result<Self> {
        let k = usize::get(r)?;
        if k == r.words.len() {
            let word = String::get(r)?;
            r.words.push(Box::leak(word.into_boxed_str()));
        }
        r.words.get(k).copied().ok_or_else(broken)
    }
}

impl<T: Wire> Wire for Option<T> {
    fn put(&self, w: &mut Writer) {
        self.is_some().put(w);
        if let Some(v) = self {
            v.put(w);
        }
    }
    fn get(r: &mut Reader) -> Result<Self> {
        bool::get(r)?.then(|| T::get(r)).transpose()
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn put(&self, w: &mut Writer) {
        self.len().put(w);
        for v in self {
            v.put(w);
        }
    }
    fn get(r: &mut Reader) -> Result<Self> {
        (0..usize::get(r)?).map(|_| T::get(r)).collect()
    }
}

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn put(&self, w: &mut Writer) {
        self.0.put(w);
        self.1.put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok((A::get(r)?, B::get(r)?))
    }
}

impl<A: Wire, B: Wire, C: Wire> Wire for (A, B, C) {
    fn put(&self, w: &mut Writer) {
        self.0.put(w);
        self.1.put(w);
        self.2.put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok((A::get(r)?, B::get(r)?, C::get(r)?))
    }
}

impl Wire for ScanKind {
    fn put(&self, w: &mut Writer) {
        self.name().put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        ScanKind::parse(<&'static str>::get(r)?).ok_or_else(broken)
    }
}

impl Wire for Source {
    fn put(&self, w: &mut Writer) {
        (*self == Source::Method).put(w);
    }
    fn get(r: &mut Reader) -> Result<Self> {
        Ok(match bool::get(r)? {
            true => Source::Method,
            false => Source::Data,
        })
    }
}

/// Every field of a struct in turn: a field added to the struct and not here does not compile.
macro_rules! wire {
    ($($t:ident { $($f:ident),* })*) => {$(
        impl Wire for $t {
            fn put(&self, w: &mut Writer) {
                let $t { $($f),* } = self;
                $($f.put(w);)*
            }
            fn get(r: &mut Reader) -> Result<Self> {
                Ok($t { $($f: Wire::get(r)?),* })
            }
        }
    )*};
}

wire! {
    Hit { area, height, sn, rt, points, shape, start_rt, end_rt, half_pts, fwhm_s, asym }
    PeakIons { area, height, sn }
    RowIons { kind, source, seconds, peak }
    Cand { apex, sn, points, height }
    RowRep { group, apex, sn, points, height, files, of, blanks }
    Row { file, target, hit, flags, peaks, half, offset, rt_shift, span, ions, cands, rep }
    Sides { rows, negative }
    Evidence { ion_mz, rt_min, status, n_scans, apex_rt_min, apex_intensity, spread_da, snr }
    Offset { da, auto, side }
    GroupOffset { polarity, offset, reference }
    RtShift { reference, expected, apex, shift, status, sn, search, peaks, runner_up }
    Factor { kind, seconds, source, field, data_seconds, missing, fill_ref_ms }
    Exposure { rt, weight }
    FileScale { factor, kind, named, exposure }
    FileLog { name, blank, offsets, detected, forced, min_sn, min_half, rt, scales, window_ppm, centroid_da }
    FilePass { rows, log }
}

impl FilePass {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::default();
        self.put(&mut w);
        w.out
    }

    /// The pass `to_bytes` wrote; bytes that are short or go on after it are an error.
    pub fn from_bytes(bytes: &[u8]) -> Result<FilePass> {
        let mut r = Reader {
            left: bytes,
            words: Vec::new(),
        };
        let pass = FilePass::get(&mut r)?;
        if r.left.is_empty() {
            Ok(pass)
        } else {
            Err(broken())
        }
    }
}

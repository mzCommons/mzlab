//! The scan packets of the synthetic Orbitrap `.raw`: an MS1 in profile with its centroids, resolutions and noise nodes, a dependent MS2 in centroid.
use super::{Opt, B_COEF, DF, HIGH, LOW};
use mzlab_rawsynth::{FtPacket, Profile, ProfileChunk};

/// SplitMix64: the same file for the same options on every machine.
pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn freq(mz: f64) -> f64 {
    (B_COEF / mz).sqrt()
}
fn f_first() -> f64 {
    freq(LOW)
}
fn bin_mz(bin: u32) -> f64 {
    let f = f_first() - f64::from(bin) * DF;
    B_COEF / (f * f)
}

/// What the index entry of a scan says, and the packet.
pub(crate) struct Scan {
    pub(crate) bytes: Vec<u8>,
    pub(crate) tic: f64,
    pub(crate) base_int: f64,
    pub(crate) base_mz: f64,
    pub(crate) ms2: bool,
    pub(crate) precursor: f64,
    /// The centroids of an MS1 (empty for an MS2): `--dda` picks its precursors among them.
    pub(crate) cents: Vec<(f32, f32)>,
}

/// One Gaussian chunk of `bins` bins per apex (overlapping ones skipped) and its centroid.
#[allow(clippy::type_complexity)]
fn peaks(o: &Opt, rng: &mut Rng, apex: Vec<u32>) -> (Vec<ProfileChunk>, Vec<(f32, f32)>) {
    let mut chunks: Vec<ProfileChunk> = Vec::new();
    let mut cents: Vec<(f32, f32)> = Vec::new();
    let mut next_free = 0u32;
    for a in apex {
        let first = a.saturating_sub(o.bins / 2);
        if first < next_free {
            continue;
        }
        let height = (10f64.powf(3.0 + 4.0 * rng.unit())) as f32;
        let mid = (o.bins as f32 - 1.0) / 2.0;
        let sig: Vec<f32> = (0..o.bins)
            .map(|i| {
                let d = (i as f32 - mid) / (o.bins as f32 / 6.0);
                height * (-0.5 * d * d).exp()
            })
            .collect();
        cents.push((bin_mz(first + o.bins / 2) as f32, height));
        chunks.push(ProfileChunk {
            first,
            fudge: 0.0,
            values: sig,
        });
        next_free = first + o.bins + 1;
    }
    (chunks, cents)
}

/// An MS1 packet: profile chunks of `bins` bins around each peak, the centroid list (f32 m/z, f32 intensity), one resolution per peak, four noise nodes.
pub(crate) fn ms1(o: &Opt, rng: &mut Rng) -> Scan {
    let nbins_total = ((f_first() - freq(HIGH)) / DF) as u32;
    let mut apex: Vec<u32> = (0..o.peaks)
        .map(|_| (rng.unit() * f64::from(nbins_total - o.bins - 1)) as u32)
        .collect();
    apex.sort_unstable();
    let (chunks, cents) = peaks(o, rng, apex);
    let p = FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        profile: Some(Profile {
            first: f_first(),
            step: -DF,
            bins: nbins_total,
            layout: mzlab_rawsynth::LAYOUT, // one m/z correction per chunk
            chunks,
        }),
        resolutions: cents
            .iter()
            .map(|&(m, _)| (120_000.0 * (200.0 / f64::from(m)).sqrt()) as f32)
            .collect(),
        noise: (0..4)
            .map(|k| {
                [
                    (LOW + (HIGH - LOW) * k as f64 / 3.0) as f32,
                    150.0 + 10.0 * k as f32,
                    20.0,
                ]
            })
            .collect(),
        centroids: cents,
        ..FtPacket::default()
    };
    let (tic, bi, bm) = p.stats();
    Scan {
        bytes: p.bytes(),
        tic,
        base_int: bi,
        base_mz: bm,
        ms2: false,
        precursor: 0.0,
        cents: p.centroids,
    }
}

/// A dependent MS2 packet with centroids only.
pub(crate) fn ms2(o: &Opt, rng: &mut Rng, precursor: f64) -> Scan {
    let mut cents: Vec<(f32, f32)> = (0..o.ms2_peaks)
        .map(|_| {
            (
                (LOW + (precursor - LOW) * rng.unit()) as f32,
                (10f64.powf(2.0 + 4.0 * rng.unit())) as f32,
            )
        })
        .collect();
    cents.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = cents.len();
    let p = FtPacket {
        low: LOW as f32,
        high: precursor as f32 + 10.0,
        centroids: cents,
        descriptors: (0..if o.charges { n as u32 } else { 0 })
            .map(|k| k | (k % 4) << 24 | u32::from(k % 3 == 0) << 20)
            .collect(),
        resolutions: vec![30_000.0; n],
        noise: (0..4)
            .map(|k| [(LOW + (precursor - LOW) * k as f64 / 3.0) as f32, 50.0, 5.0])
            .collect(),
        ..FtPacket::default()
    };
    let (tic, bi, bm) = p.stats();
    Scan {
        bytes: p.bytes(),
        tic,
        base_int: bi,
        base_mz: bm,
        ms2: true,
        precursor,
        cents: Vec::new(),
    }
}

//! A scan packet of an FT analyzer (Orbitrap, Astral): a header of 8 words, the scan range (and the range of every other SIM window), the profile, the
//! centroid list of each window, the resolutions and the noise nodes. Also the Orbitrap calibration and its inverse, to put a profile peak at an exact m/z.
use crate::bytes::{put_f32, put_f64, put_u32};

/// One chunk of profile bins: its first bin, its m/z correction and its values.
#[derive(Clone, Debug)]
pub struct ProfileChunk {
    pub first: u32,
    pub fudge: f32,
    pub values: Vec<f32>,
}

/// A profile on a frequency grid: bin `k` sits at `first + k * step` Hz.
#[derive(Clone, Debug)]
pub struct Profile {
    pub first: f64,
    pub step: f64,
    pub bins: u32,
    /// The layout word ([`LAYOUT`]: one m/z correction per chunk).
    pub layout: u32,
    pub chunks: Vec<ProfileChunk>,
}

/// A SIM window after the first: its range and its centroids.
#[derive(Clone, Debug, Default)]
pub struct Window {
    pub low: f32,
    pub high: f32,
    pub centroids: Vec<(f32, f32)>,
}

/// The layout word of an Orbitrap packet: every profile chunk has an m/z correction.
pub const LAYOUT: u32 = 0x80;
/// The layout bit of centroids with `f64` m/z.
pub const WIDE_MZ: u32 = 0x1_0000;

/// What a packet holds.
#[derive(Clone, Debug, Default)]
pub struct FtPacket {
    pub low: f32,
    pub high: f32,
    pub profile: Option<Profile>,
    /// (m/z, intensity), narrow (`f32` m/z).
    pub centroids: Vec<(f32, f32)>,
    /// (m/z, intensity) with `f64` m/z: when not empty, the packet is wide and these replace `centroids`.
    pub wide_centroids: Vec<(f64, f32)>,
    /// The windows after the first (a SIM scan of several ranges). msconvert reads such a packet only without labels, resolutions and noise; with them it
    /// stops, and no instrument file at hand shows how they are laid out, so [`crate::set`] leaves them out.
    pub windows: Vec<Window>,
    /// Only the header: peak-list size 0, no peak list, no resolutions, no noise (an MS2 without peaks of an Astral DIA file).
    pub header_only: bool,
    /// One word per centroid: its position in the low 20 bits, its charge in the top byte. Empty: every peak with a
    /// resolution gets its position alone.
    pub descriptors: Vec<u32>,
    pub resolutions: Vec<f32>,
    /// (m/z, noise, baseline).
    pub noise: Vec<[f32; 3]>,
}

impl FtPacket {
    fn wide(&self) -> bool {
        !self.wide_centroids.is_empty()
    }

    /// The peaks of each window.
    fn window_peaks(&self) -> impl Iterator<Item = usize> + '_ {
        let first = if self.wide() {
            self.wide_centroids.len()
        } else {
            self.centroids.len()
        };
        std::iter::once(first).chain(self.windows.iter().map(|w| w.centroids.len()))
    }

    /// Words of the peak list: per window, a count and 2 (narrow) or 3 (wide) words a peak.
    fn peak_words(&self) -> u32 {
        if self.header_only {
            return 0;
        }
        let first = if self.wide() {
            1 + 3 * self.wide_centroids.len()
        } else {
            1 + 2 * self.centroids.len()
        };
        (first
            + self
                .windows
                .iter()
                .map(|w| 1 + 2 * w.centroids.len())
                .sum::<usize>()) as u32
    }

    /// The packet bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let prof_words = self.profile.as_ref().map_or(0, |p| {
            6 + p
                .chunks
                .iter()
                .map(|c| 3 + c.values.len() as u32)
                .sum::<u32>()
        });
        // an ion-trap packet has no labels, resolutions or noise
        let trap =
            self.resolutions.is_empty() && self.noise.is_empty() && self.descriptors.is_empty();
        let plain = if trap && !self.windows.is_empty() {
            0 // with the Orbitrap bit msconvert looks for the labels of each window
        } else {
            LAYOUT
        };
        let layout = self.profile.as_ref().map_or(plain, |p| p.layout)
            | if self.wide() { WIDE_MZ } else { 0 };
        let (labels, res_words, noise_words) = if self.header_only || trap {
            (0, 0, 0)
        } else {
            let n = self.resolutions.len() as u32;
            // a count for each window, as the peak list has
            (
                self.labels().count() as u32,
                1 + self.windows.len() as u32 + n,
                3 * self.noise.len() as u32,
            )
        };
        let mut b = Vec::new();
        for x in [
            1 + self.windows.len() as u32,
            prof_words,
            self.peak_words(),
            layout,
            labels,
            res_words,
            noise_words,
            0,
        ] {
            put_u32(&mut b, x); // windows, profile, peak list, layout, labels, resolutions, noise, unused
        }
        put_f32(&mut b, self.low);
        put_f32(&mut b, self.high);
        for w in &self.windows {
            put_f32(&mut b, w.low);
            put_f32(&mut b, w.high);
        }
        if let Some(p) = &self.profile {
            p.put(&mut b);
        }
        if self.header_only {
            return b;
        }
        if self.wide() {
            put_u32(&mut b, self.wide_centroids.len() as u32);
            for &(m, i) in &self.wide_centroids {
                put_f64(&mut b, m);
                put_f32(&mut b, i);
            }
        } else {
            put_cents(&mut b, &self.centroids);
        }
        for w in &self.windows {
            put_cents(&mut b, &w.centroids);
        }
        if trap {
            return b;
        }
        self.put_labels(&mut b);
        b
    }

    /// The word of each peak: the ones asked for, otherwise its number (no charge, no mark).
    fn labels(&self) -> impl Iterator<Item = u32> + '_ {
        let plain = if self.descriptors.is_empty() {
            self.resolutions.len() as u32
        } else {
            0
        };
        self.descriptors.iter().copied().chain(0..plain)
    }

    /// The label of each peak, the resolutions of each window, the noise.
    fn put_labels(&self, b: &mut Vec<u8>) {
        for d in self.labels() {
            put_u32(b, d);
        }
        let mut left = &self.resolutions[..];
        for (i, n) in self.window_peaks().enumerate() {
            // the last window takes what is left
            let n = if i == self.windows.len() {
                left.len()
            } else {
                n.min(left.len())
            };
            let (own, rest) = left.split_at(n);
            left = rest;
            put_u32(b, n as u32);
            for &r in own {
                put_f32(b, r);
            }
        }
        for node in &self.noise {
            for &x in node {
                put_f32(b, x);
            }
        }
    }

    /// The TIC, the base peak intensity and its m/z, from the centroids of every window (the first of equal peaks).
    pub fn stats(&self) -> (f64, f64, f64) {
        let wide = self.wide_centroids.iter().map(|&(m, i)| (m, i));
        let narrow = self
            .centroids
            .iter()
            .chain(self.windows.iter().flat_map(|w| &w.centroids))
            .map(|&(m, i)| (f64::from(m), i));
        let (mut tic, mut bi, mut bm) = (0f64, 0f64, 0f64);
        for (m, i) in wide.chain(narrow) {
            tic += f64::from(i);
            if f64::from(i) > bi {
                bi = f64::from(i);
                bm = m;
            }
        }
        (tic, bi, bm)
    }
}

fn put_cents(b: &mut Vec<u8>, cents: &[(f32, f32)]) {
    put_u32(b, cents.len() as u32);
    for &(m, i) in cents {
        put_f32(b, m);
        put_f32(b, i);
    }
}

/// The Orbitrap calibration of an event (coefficients 2 to 4): `m/z = a + b / f² + c / f⁴`, `f` in Hz.
#[derive(Clone, Copy, Debug)]
pub struct Orbitrap {
    pub a: f64,
    pub b: f64,
    pub c: f64,
}

impl Orbitrap {
    /// The 5 coefficients a scan event stores.
    pub fn coefficients(&self) -> Vec<f64> {
        vec![0.0, 0.0, self.a, self.b, self.c]
    }

    /// The m/z of frequency `f`, computed as the reader computes it.
    pub fn mz(&self, f: f64) -> f64 {
        let f2 = f * f;
        self.a + self.b / f2 + self.c / (f2 * f2)
    }

    /// The frequency of `mz`: with `u = 1/f²` the calibration is `c u² + b u + a - mz = 0`; of its two roots, the one nearest the first-order
    /// solution `u = (mz - a) / b`.
    pub fn freq(&self, mz: f64) -> f64 {
        let first = (mz - self.a) / self.b;
        let u = if self.c == 0.0 {
            first
        } else {
            let d = (self.b * self.b - 4.0 * self.c * (self.a - mz)).sqrt();
            let (r1, r2) = (
                (-self.b + d) / (2.0 * self.c),
                (-self.b - d) / (2.0 * self.c),
            );
            if (r1 - first).abs() <= (r2 - first).abs() {
                r1
            } else {
                r2
            }
        };
        1.0 / u.sqrt()
    }
}

impl Profile {
    /// The profile block: grid, chunk count, bins, then each chunk (its first bin, its length, the correction when the layout has one, the values).
    fn put(&self, b: &mut Vec<u8>) {
        put_f64(b, self.first);
        put_f64(b, self.step);
        put_u32(b, self.chunks.len() as u32);
        put_u32(b, self.bins);
        for c in &self.chunks {
            put_u32(b, c.first);
            put_u32(b, c.values.len() as u32);
            if self.layout & 0xFF != 0 {
                put_f32(b, c.fudge);
            }
            for &v in &c.values {
                put_f32(b, v);
            }
        }
    }

    /// A chunk of `values` whose point `apex` lands exactly on `mz`: the grid bin nearest the frequency of `mz`, then the m/z correction of the chunk
    /// for the rest (the profile layout must carry corrections: `layout & 0xFF != 0`).
    pub fn chunk_at(&self, cal: &Orbitrap, mz: f64, apex: usize, values: Vec<f32>) -> ProfileChunk {
        let bin = ((cal.freq(mz) - self.first) / self.step).round();
        assert!(
            bin >= apex as f64,
            "m/z {mz} is before the start of the profile grid"
        );
        let grid = self.first + bin * self.step;
        ProfileChunk {
            first: bin as u32 - apex as u32,
            fudge: (mz - cal.mz(grid)) as f32,
            values,
        }
    }
}

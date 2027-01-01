//! Mass calibration of a Q-TOF run (`MSMassCal.bin`, `DefaultMassCal.xml`), see `lcms.rs`. A scan whose record says it has its own coefficients
//! (`MassCalOffset` > 0) and has no record behind it (file missing, cut short, record emptied) has no calibration (`Miss::NoRecord`), and a `CalibrationID`
//! that names no default calibration is `Miss::NoDefault`: never the default or first coefficients, which would shift its masses.

use std::collections::HashMap;

use crate::readers::text_end;

pub(super) const MASS_CAL_HEAD: usize = 72;
const MASS_CAL_REC: usize = 84;

impl Calibration {
    /// `mass_cal`: `MSMassCal.bin`, `default_cal`: `DefaultMassCal.xml` (BOM allowed); either may be missing.
    pub fn parse(mass_cal: Option<&[u8]>, default_cal: Option<&[u8]>) -> Calibration {
        let defaults = default_cal
            .map(|b| defaults_of(&String::from_utf8_lossy(b)))
            .unwrap_or_default();
        let mut scans: Vec<Option<[f64; 10]>> = mass_cal
            .filter(|b| b.len() >= MASS_CAL_HEAD)
            .map(|b| {
                b[MASS_CAL_HEAD..]
                    .chunks_exact(MASS_CAL_REC)
                    .map(|r| {
                        let n = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
                        let mut v = [0f64; 10];
                        for (k, x) in v.iter_mut().enumerate() {
                            let o = 4 + k * 8;
                            *x = f64::from_le_bytes(r[o..o + 8].try_into().unwrap_or([0; 8]));
                        }
                        // without its slope, or with the first bytes of it, a record gives no mass; nor does one with a value that is no number
                        let whole = n == 10 && v[0].abs() > 1e-12;
                        (whole && v.iter().all(|x| x.is_finite())).then_some(v)
                    })
                    .collect()
            })
            .unwrap_or_default();
        drop_part(&mut scans);
        drop_odd(&mut scans, &defaults);
        Calibration {
            defaults,
            scans,
            lost: 0,
            // a hole of zeros or of junk inside the file can take terms too
            cut: default_cal.is_some_and(|b| {
                text_end::stops(b) || b.contains(&0) || std::str::from_utf8(b).is_err()
            }),
        }
    }

    /// One record for the whole run, the mean of the ones of `MSMassCal.bin`: how the frames of an ion-mobility run are calibrated (`ims.rs`).
    /// `offsets`: the `MassCalOffset` of each frame, the byte where its record starts (0: it has none). `lost` counts the ones that
    /// are not in the file: the mean is of the others.
    pub(super) fn average(&mut self, offsets: impl Iterator<Item = f64>) {
        let lost = offsets.filter(|o| *o > 0.0).filter(|o| {
            let at = (*o as usize).checked_sub(MASS_CAL_HEAD);
            let row = at.and_then(|a| self.scans.get(a / MASS_CAL_REC));
            row.is_none_or(Option::is_none)
        });
        self.lost = lost.count();
        let n = self.scans.iter().flatten().count();
        let mean = (n > 0).then(|| {
            let mut v = [0f64; 10];
            for (x, s) in v.iter_mut().enumerate() {
                *s = self.scans.iter().flatten().map(|r| r[x]).sum::<f64>() / n as f64;
            }
            v
        });
        self.scans = vec![mean];
    }

    pub fn is_empty(&self) -> bool {
        self.defaults.is_empty()
    }

    /// The law of the scan record number `index`, whose `CalibrationID` is `id` (`None`: a layout without the field, the first default): the
    /// coefficients of its own record in `MSMassCal.bin`, required when `own` (its `MassCalOffset` > 0), else the default ones; the powers of the
    /// polynomial always from the default calibration it names. Looked up once for a scan, then asked for each of its points.
    pub(super) fn law(
        &self,
        id: Option<i32>,
        index: Option<usize>,
        own: bool,
    ) -> Result<Law, Miss> {
        let def = match id {
            Some(id) => self.defaults.iter().find(|d| d.id == id),
            None => self.defaults.first(),
        }
        .ok_or(Miss::NoDefault)?;
        let rec = index.and_then(|i| self.scans.get(i)?.as_ref());
        if own && rec.is_none() {
            return Err(Miss::NoRecord);
        }
        let (head, c): ([f64; 4], &[f64]) = match rec {
            Some(s) => ([s[0], s[1], s[2], s[3]], &s[4..]),
            None => ([def.a, def.t0, def.tmin, def.tmax], &def.c[..]),
        };
        Ok(Law {
            head,
            terms: def.powers.iter().copied().zip(c.iter().copied()).collect(),
        })
    }
}

/// Empties the last record when only its first part is there: a copy with zeros at its end can keep the slope of a record and lose the rest. The records of
/// a run all end with the same unused coefficients, so one that ends with more zeros than each of the others was not written whole.
fn drop_part(scans: &mut [Option<[f64; 10]>]) {
    let zeros = |r: &[f64; 10]| {
        let bytes = r
            .iter()
            .rev()
            .flat_map(|v| v.to_le_bytes().into_iter().rev());
        bytes.take_while(|b| *b == 0).count()
    };
    let Some(last) = scans.iter().rposition(Option::is_some) else {
        return;
    };
    let usual = scans[..last].iter().flatten().map(zeros).max();
    if scans[last].as_ref().map(zeros) > usual.or(Some(MASS_CAL_REC)) {
        scans[last] = None;
    }
}

/// The records of one calibration differ only in the slope and the offset of the time axis, and by little: the range and the terms of the polynomial are the
/// same in each, those of a default calibration. A record with its own range or terms has damaged bytes: when most records have those of a default, also
/// when several are damaged alike; else when it is alone while three or more others share theirs. A slope or an offset far from the ones most records
/// of three or more share is damage too. Such a record is emptied, so its scan is counted and gets no mass instead of a wrong one.
fn drop_odd(scans: &mut [Option<[f64; 10]>], defaults: &[DefaultCal]) {
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
    let named = |r: &[f64; 10]| {
        defaults.iter().any(|d| {
            let terms = d.c.iter().copied().chain(std::iter::repeat(0.0));
            let own = [d.tmin, d.tmax].into_iter().chain(terms);
            r[2..].iter().zip(own).all(|(&x, y)| same(x, y))
        })
    };
    let total = scans.iter().flatten().count();
    let by_default = 2 * scans.iter().flatten().filter(|r| named(r)).count() >= total;
    if by_default {
        for place in scans.iter_mut() {
            if place.as_ref().is_some_and(|r| !named(r)) {
                *place = None;
            }
        }
    }
    let tail = |r: &[f64; 10]| -> [u64; 8] { std::array::from_fn(|k| r[k + 2].to_bits()) };
    let mut groups: HashMap<[u64; 8], Vec<[f64; 2]>> = HashMap::new();
    for r in scans.iter().flatten() {
        groups.entry(tail(r)).or_default().push([r[0], r[1]]);
    }
    if !groups.values().any(|g| g.len() >= 3) {
        return;
    }
    let median = |g: &[[f64; 2]], k: usize| {
        let mut v: Vec<f64> = g.iter().map(|p| p[k]).collect();
        crate::sortc::slice_by(&mut v, f64::total_cmp);
        v[v.len() / 2]
    };
    let near = |p: &[f64], (a, t0): (f64, f64)| {
        (p[0] - a).abs() <= 5e-3 * a.abs() && (p[1] - t0).abs() <= 0.1 * t0.abs() + 1.0
    };
    // `None`: a lone record whose terms no default names. A small group says nothing about which of its records is right, and neither do slopes and offsets
    // that most records of the group do not share: those stay.
    let usual: HashMap<[u64; 8], Option<(f64, f64)>> = groups
        .iter()
        .filter_map(|(k, g)| match g.len() {
            1 if !by_default => Some((*k, None)),
            1 | 2 => None,
            n => {
                let mid = (median(g, 0), median(g, 1));
                let agree = g.iter().filter(|p| near(*p, mid)).count();
                (2 * agree > n).then_some((*k, Some(mid)))
            }
        })
        .collect();
    for place in scans.iter_mut() {
        let Some(r) = place else { continue };
        let fits = usual
            .get(&tail(r))
            .is_none_or(|u| u.is_some_and(|mid| near(r, mid)));
        if !fits {
            *place = None;
        }
    }
}

/// From a flight time to an m/z, for one scan: `a`, `t0`, `tmin`, `tmax`, and the powers of the polynomial with their coefficients.
pub(super) struct Law {
    head: [f64; 4],
    terms: Vec<(u32, f64)>,
}

/// Points worked on together: the same operation on each, one after the other, is what a compiler turns into wide instructions.
const LANE: usize = 32;

impl Law {
    /// The m/z of the flight times, or the first time that has none.
    pub(super) fn mz(&self, times: &[f64]) -> Result<Vec<f64>, f64> {
        let [a, t0, tmin, tmax] = self.head;
        let mut out = Vec::with_capacity(times.len());
        for part in times.chunks(LANE) {
            // t, t², t⁴, t⁸, t¹⁶: each power is their product from the lowest up, the bits of `powi`, without a call for each term of each point
            let mut squares = [[1.0; LANE]; 5];
            for (s, t) in squares[0].iter_mut().zip(part) {
                *s = t.max(tmin).min(tmax);
            }
            for i in 1..squares.len() {
                squares[i] = squares[i - 1].map(|v| v * v);
            }
            let mut corr = [0.0; LANE];
            for &(p, c) in &self.terms {
                let mut power = [1.0; LANE];
                for s in squares.iter().enumerate().filter(|s| p >> s.0 & 1 == 1) {
                    power.iter_mut().zip(s.1).for_each(|(v, s)| *v *= s);
                }
                corr.iter_mut().zip(&power).for_each(|(v, p)| *v += c * p);
            }
            out.extend(part.iter().zip(&corr).map(|(t, corr)| {
                let x = a * (t - t0);
                x * x - corr
            }));
        }
        match out.iter().position(|v| !v.is_finite()) {
            Some(i) => Err(times[i]),
            None => Ok(out),
        }
    }
}

/// Why a flight time has no m/z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Miss {
    /// `DefaultMassCal.xml` has no calibration with the `CalibrationID` of the scan.
    NoDefault,
    /// The scan says it has its own record (`MassCalOffset` > 0) and `MSMassCal.bin` has none for it (missing, shorter than the run, record emptied).
    NoRecord,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct DefaultCal {
    id: i32,
    a: f64,
    t0: f64,
    tmin: f64,
    tmax: f64,
    powers: Vec<u32>,
    c: Vec<f64>,
}

/// The mass calibration of a Q-TOF run: the defaults and the coefficients of each scan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Calibration {
    defaults: Vec<DefaultCal>,
    scans: Vec<Option<[f64; 10]>>,
    /// Frames of an ion-mobility run whose record is not in the file (`average`).
    pub(super) lost: usize,
    /// `DefaultMassCal.xml` lost a part: it ends before its root is closed, or has a hole. The terms of the polynomial it lost would move every m/z.
    pub(super) cut: bool,
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let a = s.find(open)? + open.len();
    Some(&s[a..a + s[a..].find(close)?])
}

fn defaults_of(xml: &str) -> Vec<DefaultCal> {
    let mut out = Vec::new();
    for part in xml.split("<DefaultCalibration ").skip(1) {
        let body = part.split("</DefaultCalibration>").next().unwrap_or("");
        let Some(id) = between(body, "DefaultCalibrationID=\"", "\"").and_then(|v| v.parse().ok())
        else {
            continue;
        };
        let mut cal = DefaultCal {
            id,
            ..Default::default()
        };
        for step in body.split("<Step ").skip(1) {
            let formula = between(step, "<CalibrationFormula>", "<").unwrap_or("");
            let flags: u32 = between(step, "<ValueUseFlags>", "<")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            let values: Vec<f64> = step
                .split("<Value Number=\"")
                .skip(1)
                .filter_map(|v| between(v, ">", "<")?.trim().parse().ok())
                .collect();
            match formula {
                "Traditional" if values.len() >= 2 => {
                    cal.a = values[0];
                    cal.t0 = values[1];
                }
                "Polynomial" if values.len() >= 3 => {
                    cal.tmin = values[0];
                    cal.tmax = values[1];
                    cal.c = values[2..].to_vec();
                    cal.powers = (0..32).filter(|k| flags >> k & 1 == 1).collect();
                }
                _ => {}
            }
        }
        out.push(cal);
    }
    out
}

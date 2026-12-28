//! A scan event. Every version writes the same self-describing record: a preamble of on/off codes, the counted reactions, the counted scan windows, the
//! counted calibration, the counted source voltages, a count of source ranges and (version 66) the event's name. The sizes the reader knows are what
//! that record weighs on each family: 288 bytes on a Q Exactive or an Exploris (one reaction, 5 coefficients, 2 voltages), 232 and 56 more a reaction
//! on a tribrid (7 coefficients, no voltage), 344 for two reactions. Checked on public files of versions 57 to 66
//! (`tools/raw_layout_check.py`).
use crate::bytes::{put_f64, put_u32};

/// Bytes of the preamble of a version 64 scan event.
pub const PREAMBLE_V64: usize = 128;
/// Bytes of a version 66 scan event of an Exploris with one window.
pub const EVENT_LEN: usize = 288;
/// Coefficients of the calibration of a hybrid with an ion trap; an Exploris stores 5.
const HYBRID_COEFFICIENTS: usize = 7;

/// Bytes of a preamble.
fn preamble_len(version: u32) -> usize {
    match version {
        0..=47 => 32,
        48..=50 => 40,
        51..=60 => 80,
        61..=62 => 120,
        63..=65 => PREAMBLE_V64,
        _ => 136,
    }
}

/// Which instruments a preamble imitates: the codes of an option the instrument does not have differ.
#[derive(Clone, Copy, PartialEq)]
enum Family {
    /// Q Exactive, Exploris, Astral.
    Beam,
    /// Ion traps and hybrids with one.
    Trap,
    /// Triple quadrupoles.
    Quad,
}

/// The codes of an option: on, off, not said.
const ON: u8 = 0;
const OFF: u8 = 1;
const ANY: u8 = 2;

/// One step of the precursor chain of a dependent scan.
#[derive(Clone, Copy, Debug)]
pub struct Precursor {
    pub mz: f64,
    pub width: f64,
    pub energy: f64,
    /// The activation word of the reaction: bit 0 says the energy is set, the rest is the activation type (1 = CID, 11 = HCD); 0 leaves the
    /// activation to the preamble. A triple quadrupole writes 12: its filter strings have no energy.
    pub flag: u32,
}

/// What a scan event says.
#[derive(Clone, Debug)]
pub struct Event {
    pub positive: bool,
    pub profile: bool,
    pub level: u8,
    pub dependent: bool,
    /// Byte 7 (0 = full, 2 = SIM, 3 = SRM).
    pub scan_type: u8,
    /// Byte 11 (3 = ESI).
    pub ionization: u8,
    /// Byte 24 (4 = CID or HCD).
    pub activation: u8,
    /// Byte 40 (0 = ITMS, 4 = FTMS, 7 = ASTMS).
    pub analyzer: u8,
    /// The precursor chain, first step first: one for an MS2, two for an MS3.
    pub precursors: Vec<Precursor>,
    pub low: f64,
    pub high: f64,
    /// The scan windows after the first (SIM of several ranges, the products of an SRM event).
    pub more_windows: Vec<(f64, f64)>,
    /// The mass calibration (Orbitrap: 5 coefficients, m/z = B / f² with B the fourth).
    pub coefficients: Vec<f64>,
    /// The source voltages (source fragmentation, then FAIMS compensation).
    pub voltages: Vec<f64>,
    /// Source fragmentation (byte 8), turbo scan rate (byte 9) and FAIMS compensation (byte 122) on: a real event writes 0 for on, 1 for off.
    pub source_fragmentation: bool,
    pub turbo: bool,
    pub compensation: bool,
    /// A collision added to the electron transfer (byte 120: a real event writes 1 for on).
    pub supplemental: bool,
}

impl Event {
    /// An Orbitrap full scan, positive ESI, calibrated with `m/z = b / f²`.
    pub fn ftms_full(profile: bool, low: f64, high: f64, b: f64) -> Self {
        Self {
            positive: true,
            profile,
            level: 1,
            dependent: false,
            scan_type: 0,
            ionization: 3,
            activation: 0,
            analyzer: 4,
            precursors: Vec::new(),
            low,
            high,
            more_windows: Vec::new(),
            coefficients: vec![0.0, 0.0, 0.0, b, 0.0],
            voltages: Vec::new(),
            source_fragmentation: false,
            turbo: false,
            compensation: false,
            supplemental: false,
        }
    }

    /// An Orbitrap HCD MS2 of `mz` (width 1, energy 30), centroided.
    pub fn ftms_ms2(mz: f64, low: f64, high: f64, b: f64) -> Self {
        Self {
            level: 2,
            dependent: true,
            activation: 4,
            precursors: vec![Precursor {
                mz,
                width: 1.0,
                energy: 30.0,
                flag: 0,
            }],
            ..Self::ftms_full(false, low, high, b)
        }
    }

    /// An ion-trap CID scan of the precursor chain `chain` (MS2 for one m/z, MS3 for two; width 2, energy 35), centroided, without a calibration.
    pub fn itms_msn(chain: &[f64], low: f64, high: f64) -> Self {
        Self {
            level: chain.len() as u8 + 1,
            dependent: true,
            activation: 4,
            analyzer: 0,
            precursors: chain
                .iter()
                .map(|&mz| Precursor {
                    mz,
                    width: 2.0,
                    energy: 35.0,
                    flag: 1,
                })
                .collect(),
            coefficients: Vec::new(),
            ..Self::ftms_full(false, low, high, 0.0)
        }
    }

    /// An SRM event of a triple quadrupole: precursor `q1` (width 0.7) at `energy`, one window per product.
    pub fn srm(q1: f64, energy: f64, products: &[(f64, f64)]) -> Self {
        let &(low, high) = products.first().expect("one product at least");
        Self {
            level: 2,
            scan_type: 3,
            activation: 4,
            analyzer: 6,
            precursors: vec![Precursor {
                mz: q1,
                width: 0.7,
                energy,
                flag: 12,
            }],
            more_windows: products[1..].to_vec(),
            coefficients: Vec::new(),
            ..Self::ftms_full(false, low, high, 0.0)
        }
    }

    fn preamble(&self, version: u32, family: Family) -> Vec<u8> {
        let on = |x: bool, off: u8| if x { ON } else { off };
        let (absent, isolation) = match family {
            Family::Trap => (OFF, 0),
            _ => (ANY, ANY),
        };
        let mut p = vec![0u8; 136];
        // valid, corona, detector
        (p[0], p[2], p[3]) = (1, ANY, 1);
        p[4] = u8::from(self.positive);
        p[5] = u8::from(self.profile);
        p[6] = self.level;
        p[7] = self.scan_type;
        p[8] = on(self.source_fragmentation, OFF);
        p[9] = on(self.turbo, if family == Family::Trap { OFF } else { ANY });
        p[10] = u8::from(self.dependent);
        p[11] = self.ionization;
        p[24] = self.activation;
        p[28..32].fill(255);
        p[32] = isolation;
        p[36] = ANY;
        p[40] = self.analyzer;
        p[41..44].fill(ANY);
        p[44..46].fill(absent);
        p[46] = OFF;
        p[56] = OFF;
        p[72..74].fill(ANY);
        p[88] = ANY;
        p[104] = ANY;
        if family == Family::Beam {
            // a beam instrument also writes the collision energy here
            p[104] = OFF;
            if let Some(r) = self.precursors.last() {
                p[104] = ON;
                p[112..120].copy_from_slice(&r.energy.to_le_bytes());
            }
        }
        p[120] = if self.supplemental { 1 } else { isolation };
        p[121] = ANY;
        p[122] = on(self.compensation, absent);
        // how many values the voltage has: one, or not said
        p[123] = if self.compensation { 1 } else { 4 };
        if version >= 66 {
            p[124..131].fill(ANY);
            if family == Family::Trap {
                (p[124], p[128], p[129]) = (0, 0, 0);
            }
        }
        p.truncate(preamble_len(version));
        p
    }

    /// The bytes of the event. A beam instrument writes a reaction on a survey scan too: the middle and the width of its window.
    fn record(&self, version: u32, family: Family, name: &str) -> Vec<u8> {
        let mut b = self.preamble(version, family);
        let survey = (family == Family::Beam && self.precursors.is_empty()).then(|| Precursor {
            mz: (self.low + self.high) / 2.0,
            width: self.high - self.low,
            energy: 0.0,
            flag: 11,
        });
        put_u32(
            &mut b,
            self.precursors.len() as u32 + u32::from(survey.is_some()),
        );
        for p in self.precursors.iter().chain(survey.as_ref()) {
            for x in [p.mz, p.width, p.energy] {
                put_f64(&mut b, x);
            }
            put_u32(&mut b, p.flag);
            put_u32(&mut b, u32::from(survey.is_some()));
            if version >= 66 {
                // the isolated range when the word before says so, then the isolation offset
                let range = if survey.is_some() {
                    [self.low, self.high, 0.0]
                } else {
                    [0.0; 3]
                };
                for x in range {
                    put_f64(&mut b, x);
                }
            }
        }
        put_u32(&mut b, 1 + self.more_windows.len() as u32);
        for (low, high) in std::iter::once(&(self.low, self.high)).chain(&self.more_windows) {
            put_f64(&mut b, *low);
            put_f64(&mut b, *high);
        }
        for list in [&self.coefficients, &self.voltages] {
            put_u32(&mut b, list.len() as u32);
            for x in list {
                put_f64(&mut b, *x);
            }
        }
        // source ranges
        put_u32(&mut b, 0);
        if version >= 66 {
            b.extend(crate::bytes::pascal(name));
        }
        b
    }

    /// The event with the calibration of a hybrid; `traps_too`: also a trap scan, all zeros.
    fn hybrid(&self, traps_too: bool) -> Self {
        let mut e = self.clone();
        if traps_too || !e.coefficients.is_empty() {
            e.coefficients.resize(HYBRID_COEFFICIENTS, 0.0);
        }
        e
    }

    /// An event of version 47 to 64 of an ion trap or a hybrid.
    pub fn before_v66(&self, version: u32) -> Vec<u8> {
        assert!(version < 66);
        self.hybrid(false).record(version, Family::Trap, "")
    }

    /// The version 64 bytes.
    pub fn v64(&self) -> Vec<u8> {
        self.before_v66(64)
    }

    /// An event of a triple quadrupole of version 57 to 64.
    pub fn quadrupole(&self, version: u32) -> Vec<u8> {
        assert!(version < 66);
        self.record(version, Family::Quad, "")
    }

    /// A version 66 event of an Exploris: 288 bytes with one window (at most one precursor).
    pub fn v66(&self) -> Vec<u8> {
        assert!(self.precursors.len() <= 1, "an Exploris has no MSn");
        let mut e = self.clone();
        // source fragmentation and FAIMS compensation
        e.voltages.resize(2, 0.0);
        let b = e.record(66, Family::Beam, "");
        debug_assert!(!e.more_windows.is_empty() || b.len() == EVENT_LEN);
        b
    }

    /// A version 66 event of a tribrid: 232 bytes and 56 more per reaction.
    pub fn v66_counted(&self) -> Vec<u8> {
        assert!(self.voltages.is_empty(), "described events carry voltages");
        self.hybrid(true).record(66, Family::Trap, "")
    }

    /// A version 66 event of a tribrid with voltages or a `name` (a targeted scan carries its compound's).
    pub fn v66_described(&self, name: &str) -> Vec<u8> {
        self.hybrid(false).record(66, Family::Trap, name)
    }
}

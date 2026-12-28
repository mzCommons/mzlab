//! A writer of Isodat files with invented numbers (docs/agenti/isodat.md): only the parts the reader uses, in the order and with the bytes of the format.
#![allow(dead_code)]

pub struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn u(&mut self, v: &[u32]) -> &mut Self {
        self.0.extend(v.iter().flat_map(|x| x.to_le_bytes()));
        self
    }
    pub fn d(&mut self, v: f64) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    pub fn f(&mut self, v: f32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    /// A text: a mark, its length, UTF-16.
    pub fn t(&mut self, t: &str) -> &mut Self {
        let units: Vec<u16> = t.encode_utf16().collect();
        self.0.extend([0xFF, 0xFE, 0xFF, units.len() as u8]);
        self.0.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        self
    }
    /// The first object of a class.
    pub fn class(&mut self, name: &str) -> &mut Self {
        self.0.extend([0xFF, 0xFF, 3, 0, name.len() as u8, 0]);
        self.0.extend(name.bytes());
        self
    }
    /// A later object of a class.
    pub fn object(&mut self) -> &mut Self {
        self.0.extend([0x2A, 0x80]);
        self
    }
    /// What every object starts with.
    pub fn head(&mut self) -> &mut Self {
        self.u(&[3]);
        self.0.extend([0x2F, 0]);
        self
    }
}

pub const START: u32 = 1_600_000_000;

/// Gas, masses and first resistor.
pub const GASES: [(&str, [f64; 3]); 2] = [("N2", [28.0, 29.0, 30.0]), ("CO2", [44.0, 45.0, 46.0])];
pub const POINTS: usize = 40;

/// Second `k` of a table and what collector `c` of gas `g` reads there.
pub fn second(k: usize) -> f32 {
    0.25 + 0.5 * k as f32
}

pub fn volts(g: usize, c: usize, k: usize) -> f64 {
    let near = (k as f64 - 17.0) / 4.0;
    (1_000.0 * (g + 1) as f64 + 7.0 * c as f64) * (-near * near).exp() + 0.125 * (c + k) as f64
}

fn start(name: &str) -> Bytes {
    let mut b = Bytes(Vec::new());
    b.class(name).head();
    b.class("CTimeObject").head();
    b.t("Date").t("Date").u(&[0, 1, START]);
    b
}

/// The collectors of each gas: mass, place, resistor, number of the cup.
fn collectors(b: &mut Bytes) {
    b.class("CEvalIntegrationUnitHWInfoStore").head();
    for (_, masses) in GASES {
        for (c, mz) in masses.into_iter().enumerate() {
            b.object().head().t("").u(&[0, 1]).d(mz).u(&[c as u32]);
            b.d(3e8 * 10f64.powi(c as i32)).u(&[c as u32 + 2]);
        }
    }
}

fn points(b: &mut Bytes, g: usize) {
    for k in 0..POINTS {
        b.f(second(k));
        for c in 0..3 {
            b.d(volts(g, c, k));
        }
    }
}

const TABLE: u32 = (POINTS * 28) as u32;

fn block(b: &mut Bytes, name: &str, acquired: bool) {
    b.t(name).t(name).u(&[0, 2, GASES.len() as u32]);
    for (g, (gas, masses)) in GASES.into_iter().enumerate() {
        b.object().head().t(if acquired { "" } else { gas });
        b.t("").u(&[0, 1, 1]).object().u(&[1, TABLE]);
        points(b, g);
        b.u(&[TABLE, 0]).t("").u(&[2, 1, 3, 1, 5]).t(gas).t("");
        for (c, mz) in masses.into_iter().enumerate() {
            b.object()
                .head()
                .t("")
                .u(&[0, 4, c as u32 + 2])
                .d(mz)
                .d(1.0);
        }
    }
}

/// A cell of the peak table: label, format, gas, unit, reference.
fn cell(b: &mut Bytes, label: &str, how: [&str; 4], value: &[u8]) {
    let [format, gas, unit, reference] = how;
    b.object().head().t("").t("").u(&[0, 7]);
    b.t(label)
        .t(label)
        .t(format)
        .t(gas)
        .t("")
        .t(unit)
        .t(reference);
    b.u(&[0]).t("").u(&[0, 1]);
    if format == "%s" {
        b.u(&[0, 1]);
    }
    b.u(&[value.len() as u32]);
    b.0.extend(value);
    b.u(&[1]);
}

/// Seconds of start, top and end of the only peak of each gas.
pub const PEAK: [f64; 3] = [4.25, 8.75, 13.25];

fn peaks(b: &mut Bytes) {
    b.class("CGCPeakList").head().t("").t("").u(&[0, 2, 2]);
    for (g, (gas, masses)) in GASES.into_iter().enumerate() {
        let nr = g as u32 + 1;
        b.object().head().u(&[2]).d(0.5).d(0.25);
        for mz in masses {
            b.u(&[2, mz as u32, 3, nr, 16]);
            b.d(PEAK[0]).d(0.5).u(&[34, 0]).d(PEAK[1]).d(900.0 + mz);
            b.u(&[52, 0]).d(PEAK[2]).d(0.75);
            b.d(5_000.0 + mz).d(5.0).u(&[0, 0, 0]);
        }
        cell(b, "Nr.", ["%u", gas, " ", " "], &nr.to_le_bytes());
        cell(b, "Is Ref.?", ["%u", "", " ", " "], &0u32.to_le_bytes());
        // a cell with no value
        cell(b, "Reset Standard", [" ", "", " ", " "], &[]);
        let name: Vec<u8> = "tank".encode_utf16().flat_map(u16::to_le_bytes).collect();
        cell(b, "Ref. Name", ["%s", "", " ", " "], &name);
        let delta = -3.5 - g as f64;
        cell(
            b,
            "d first/second",
            ["%.3f", "", "[per mil]", "VPDB"],
            &delta.to_le_bytes(),
        );
    }
    // the standards after the last peak have the same labels
    cell(
        b,
        "d first/second",
        ["%.3f", "", "[per mil]", "VPDB"],
        &77f64.to_le_bytes(),
    );
}

fn sequence(b: &mut Bytes, pairs: &[(&str, &str)]) {
    b.t("Sequence Line Information")
        .t("Sequence Line Information");
    b.u(&[0, 2, pairs.len() as u32]);
    for (name, value) in pairs {
        b.object().head().t(value).t(name).u(&[0]);
    }
}

fn messages(b: &mut Bytes) {
    b.class("CISLScriptMessageData").head();
    b.t("")
        .t("Peak centre found at [123]")
        .t("CUserInfo")
        .u(&[0]);
    b.class("CMeasurmentErrors").head();
}

fn integration(b: &mut Bytes) {
    b.u(&[200]);
    b.0.push(0);
    b.class("CActionPeakCenter").head();
}

pub const LINE: [(&str, &str); 3] = [("Row", "4"), ("Identifier 1", "leaf α"), ("Amount", "0.5")];

/// A `.dxf`: two gases of three collectors.
pub fn dxf() -> Vec<u8> {
    let mut b = start("CFileHeader");
    collectors(&mut b);
    integration(&mut b);
    block(&mut b, "RawDataBlock", false);
    block(&mut b, "OrigDataBlock", true);
    b.class("CH3FactorResult")
        .head()
        .t("")
        .t("H3 Factor")
        .u(&[0, 4])
        .d(2.5);
    messages(&mut b);
    peaks(&mut b);
    sequence(&mut b, &LINE);
    b.u(&[0; 6]).u(&[1, 2]);
    b.0
}

/// A `.cf`: the same gases, with the ratios of the maker beside them.
pub fn cf() -> Vec<u8> {
    let mut b = start("CFileHeader");
    collectors(&mut b);
    for (g, (gas, masses)) in GASES.into_iter().enumerate() {
        for name in ["Trace Data", "Ratio Data"] {
            b.object().head().t(&format!("{name} {gas}")).t("");
            b.u(&[POINTS as u32, 3]).object().head();
            b.0.truncate(b.0.len() - 6);
            b.u(&[2]).t("").u(&[2, TABLE]);
            points(&mut b, g);
            b.u(&[0; 4]);
            for mz in masses {
                b.t(&format!("Mass {mz}")).u(&[0]);
            }
        }
    }
    peaks(&mut b);
    grid(
        &mut b,
        &[("Line", "4"), ("Identifier 1", "leaf α"), ("Comment", "")],
    );
    b.0
}

/// The sequence line of an older file: a row of names, then a row of values.
fn grid(b: &mut Bytes, pairs: &[(&str, &str)]) {
    b.class("CSequenceLineInformationGridStorage")
        .head()
        .t("")
        .t("Sequence Line");
    b.u(&[0; 20]);
    for (k, (name, _)) in pairs.iter().enumerate() {
        b.u(&[10]);
        // a text and a tag, and a look after the first cell
        b.0.extend([if k > 0 { 0x13 } else { 3 }, 0]);
        if k > 0 {
            b.u(&[36]);
        }
        b.t(name).u(&[0]).t("Identifier ID");
    }
    for (_, value) in pairs {
        b.u(&[10]);
        if value.is_empty() {
            b.0.extend([0, 0]);
        } else {
            b.0.extend([1, 0]);
            b.t(value);
        }
        b.u(&[0]);
    }
    b.u(&[7, 7]);
}

/// What collector `c` reads in read `k` of a dual inlet run; the standard is a bit higher.
pub fn read(standard: bool, k: usize, c: usize) -> f64 {
    let first = if standard { 12_000.0 } else { 11_900.0 };
    first - 25.0 * k as f64 + 1_500.0 * c as f64
}

pub const CYCLES: usize = 3;
/// Milliseconds of the clock at the first read, and from a read to the next.
const CLOCK: u32 = u32::MAX - 20_000;
pub const STEP: u32 = 15_000;

fn one(b: &mut Bytes, standard: bool, k: usize, masses: usize) {
    // the first read is of the standard, then sample and standard in turn: the clock goes over its last value
    let place = if standard { 2 * k } else { 2 * k + 1 } as u32;
    let tick = CLOCK.wrapping_add(place * STEP);
    b.t("").u(&[0, 2, tick, 0, 6, masses as u32]);
    for c in 0..masses {
        b.d(read(standard, k, c));
    }
}

/// A `.did` (with the names of the reads) or a `.caf`: the standard before the first cycle is written with the reads of the sample.
pub fn dual_inlet(named: bool) -> Vec<u8> {
    let mut b = start("CFileHeader");
    collectors(&mut b);
    integration(&mut b);
    b.class("CDualInletRawData").head();
    let name = |b: &mut Bytes, t: String| {
        b.object().head();
        if named {
            b.t(&t);
        }
    };
    let title = "DualInlet RawData Standard Block";
    b.t(title).t(title).u(&[0, 2, CYCLES as u32]);
    for k in 1..=CYCLES {
        name(&mut b, format!("Standard {}", k - 1));
        one(&mut b, true, k, 3);
    }
    let title = "DualInlet RawData Sample Block";
    b.t(title).t(title).u(&[0, 2, CYCLES as u32 + 1]);
    name(&mut b, "Standard Pre".into());
    one(&mut b, true, 0, 3);
    for k in 0..CYCLES {
        name(&mut b, format!("Sample {k}"));
        one(&mut b, false, k, 3);
    }
    b.t("Index to Mass");
    for mz in GASES[1].1 {
        b.t(&format!("Mass {mz}"));
    }
    if named {
        results(&mut b);
        sequence(&mut b, &LINE);
        b.u(&[0; 4]).u(&[1, 1]);
    } else {
        grid(&mut b, &[("Line", "4"), ("Identifier 1", "leaf α")]);
        rows(&mut b);
    }
    b.0
}

/// The results of each cycle.
fn results(b: &mut Bytes) {
    b.class("CDualInletEvaluatedDataCollect").head();
    b.t("Delta").t("d 45CO2/44CO2 ").t("").t("Delta");
    b.u(&[0, 1, 1, CYCLES as u32]);
    for k in 0..CYCLES {
        b.d(k as f64).d(-1.5 + 0.25 * k as f64);
    }
    b.t("Gas Indices");
}

/// The results as rows of a table: the standard, then the sample.
fn rows(b: &mut Bytes) {
    b.class("CEvalDataIntTransferPart").head();
    for n in 1..=4u32 {
        cell(b, "Nr.", ["%u", "", " ", " "], &n.to_le_bytes());
        cell(b, "Is Ref.?", ["%u", "", " ", " "], &(n % 2).to_le_bytes());
        let delta = f64::from(n) * 0.5;
        cell(
            b,
            "d 45CO2/44CO2",
            ["%.3f", "", "[per mil]", "VPDB"],
            &delta.to_le_bytes(),
        );
    }
    b.object().head().t("CO2");
}

/// A `.scn` against `axis`: `Clock`, `High Voltage` or `MagnetCurrent`.
pub fn scn(axis: &str) -> Vec<u8> {
    let mut b = start("CScanStorage");
    b.0.clear();
    b.class("CScanStorage").head().t("").t("a comment");
    b.u(&[POINTS as u32, 3])
        .class("CBinary")
        .u(&[2])
        .t("")
        .u(&[2, TABLE]);
    for k in 0..POINTS {
        b.f(1_000.0 + 50.0 * k as f32);
        for c in 0..3 {
            b.d(volts(0, c, k));
        }
    }
    b.u(&[0; 3])
        .t("Arial")
        .u(&[0])
        .t(axis)
        .t("Intensity")
        .t("Ratio");
    b.class("CPlotRange").f(2.0).f(5.9).u(&[0, 0]);
    // the last collector has no mass
    for label in ["Mass  44.00 [C1]", "Mass  45.00 [C2]", "Cup 3"] {
        b.t(label).u(&[0]);
    }
    let unit = match axis {
        "Clock" => "sec",
        "MagnetCurrent" => "Steps",
        _ => "KV",
    };
    b.t(unit).u(&[3, START, 0, 0, 0]);
    b.0
}

/// A file of each kind.
pub fn all() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("run.dxf", dxf()),
        ("run.cf", cf()),
        ("run.did", dual_inlet(true)),
        ("run.caf", dual_inlet(false)),
        ("time.scn", scn("Clock")),
        ("volts.scn", scn("High Voltage")),
    ]
}

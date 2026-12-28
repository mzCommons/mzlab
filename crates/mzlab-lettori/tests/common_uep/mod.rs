//! Writes `.uep` packages (docs/agenti/waters-uep.md) for the tests: injections of an MSe run with a lock mass, their points packed as UNIFI packs them. Invented
//! numbers only.
#![allow(dead_code)]

/// Position on the detector and counts.
pub type Points = Vec<(u32, i32)>;

/// The m/z of a position, of which the calibration of the file knows some points: its square root is a straight line.
pub fn mz(at: f64) -> f64 {
    (5.0 + at / 2000.0).powi(2)
}

/// The nearest position to an m/z.
pub fn place(m: f64) -> u32 {
    ((m.sqrt() - 5.0) * 2000.0).round() as u32
}

/// The true m/z of the reference.
pub const REFERENCE: f64 = 400.0;

#[derive(Clone)]
pub struct Scan {
    pub rt: f64,
    pub points: Points,
    pub set_mass: f64,
}

#[derive(Clone)]
pub struct Function {
    pub number: u32,
    pub name: &'static str,
    /// Empty, `LOW` or `HIGH`.
    pub level: &'static str,
    pub energy: (f64, f64),
    pub lock: bool,
    /// Scans in a block: more than one is a run with drift times.
    pub in_block: u32,
    pub scans: Vec<Scan>,
}

#[derive(Clone)]
pub struct Injection {
    pub name: &'static str,
    pub started: &'static str,
    pub functions: Vec<Function>,
    /// The table of UNIFI: minutes, the m/z measured.
    pub table: Vec<(f64, f64)>,
    pub pressure: Vec<f32>,
}

/// How the parts are written.
#[derive(Clone, Copy, PartialEq)]
pub enum Ending {
    Index,
    /// The file stops after its last part.
    Cut,
}

fn peak(at: u32, top: i32) -> Points {
    let shape = [(0, 8), (1, 3), (2, 1), (3, 3), (4, 8)];
    shape.iter().map(|&(i, d)| (at - 2 + i, top / d)).collect()
}

/// A run with a lock mass of two scans, and three scans at each energy. The reference is measured 100 ppm too high at the start and 200 at the end.
pub fn injection(name: &'static str, started: &'static str) -> Injection {
    let scan = |rt: f64, points: Points| Scan {
        rt,
        points,
        set_mass: -1.0,
    };
    let mut wide = peak(place(150.0), 80);
    // far from the one before, and higher than 16 bits hold: both need a repair
    wide.extend(peak(place(3000.0), 90_000));
    let ions = |k: u32| {
        let mut p = peak(place(120.0 + f64::from(k)), 64);
        p.extend(peak(place(250.0), 24_000));
        p
    };
    let noisy: Points = (0..400)
        .map(|i| (20_000 + i * 3, 1 + (i % 7) as i32))
        .collect();
    let function = |number, name, level, energy, scans| Function {
        number,
        name,
        level,
        energy,
        lock: number == 1,
        in_block: 1,
        scans,
    };
    Injection {
        name,
        started,
        functions: vec![
            function(
                1,
                "1: LockSpray",
                "",
                (6.0, 0.0),
                vec![
                    scan(0.0, peak(place(REFERENCE * 1.0001), 2400)),
                    scan(1.0, peak(place(REFERENCE * 1.0002), 2400)),
                ],
            ),
            function(
                2,
                "2: MSe low",
                "LOW",
                (6.0, 0.0),
                vec![scan(0.25, ions(0)), scan(0.5, wide), scan(0.75, noisy)],
            ),
            function(
                3,
                "3: MSe high",
                "HIGH",
                (20.0, 40.0),
                vec![
                    scan(0.26, ions(1)),
                    scan(0.51, Vec::new()),
                    scan(0.76, ions(2)),
                ],
            ),
        ],
        table: vec![(0.0, REFERENCE * 1.0001), (1.0, REFERENCE * 1.0002)],
        pressure: vec![100.0, 101.0, 103.5],
    }
}

fn hash(b: &[u8]) -> usize {
    let mixed = (u32::from(b[0]) << 8) ^ (u32::from(b[1]) << 4) ^ u32::from(b[2]);
    ((40543u32.wrapping_mul(mixed) >> 4) & 0xFFF) as usize
}

/// LZRW3: groups of 16 items after their control bits, a copy as the length and the place in the table.
pub fn pack(b: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0];
    let mut table = vec![usize::MAX; 4096];
    let (mut at, mut literals) = (0, 0usize);
    while at < b.len() {
        let control = out.len();
        out.extend([0, 0]);
        let mut bits = 0u16;
        for item in 0..16 {
            if at >= b.len() {
                break;
            }
            let slot = (at + 3 <= b.len()).then(|| hash(&b[at..]));
            let from = slot.map(|s| table[s]).filter(|&p| p != usize::MAX);
            let same = from.map_or(0, |p| {
                let most = 18.min(b.len() - at).min(at - p);
                (0..most).take_while(|&i| b[p + i] == b[at + i]).count()
            });
            if let (Some(slot), true) = (slot, same >= 3) {
                bits |= 1 << item;
                out.push(((slot >> 4) & 0xF0) as u8 | (same - 3) as u8);
                out.push((slot & 0xFF) as u8);
                for p in at - literals..at {
                    table[hash(&b[p..])] = p;
                }
                literals = 0;
                table[slot] = at;
                at += same;
            } else {
                out.push(b[at]);
                at += 1;
                literals += 1;
                if literals == 3 {
                    table[hash(&b[at - 3..])] = at - 3;
                    literals = 2;
                }
            }
        }
        out[control..control + 2].copy_from_slice(&bits.to_le_bytes());
    }
    out
}

/// The numbers as differences of 16 bits, packed, then the ones that do not fit; how many those are.
fn block(v: impl Iterator<Item = i64>, fits: std::ops::RangeInclusive<i64>) -> (Vec<u8>, i32) {
    let (mut last, mut packed, mut repairs, mut n) = (0, Vec::new(), Vec::new(), 0);
    for (i, x) in v.enumerate() {
        let d = x - last;
        last = x;
        packed.extend((d as u16).to_le_bytes());
        if !fits.contains(&d) {
            repairs.extend((i as i32).to_le_bytes());
            repairs.extend((d as i32).to_le_bytes());
            n += 1;
        }
    }
    let mut out = if packed.is_empty() {
        Vec::new()
    } else {
        pack(&packed)
    };
    out.extend(repairs);
    (out, n)
}

/// The rows and the blocks of a function.
fn streams(f: &Function) -> (Vec<u8>, Vec<u8>) {
    let (mut rows, mut data) = (Vec::new(), Vec::new());
    for (k, s) in f.scans.iter().enumerate() {
        let (at, a) = block(s.points.iter().map(|p| i64::from(p.0)), 0..=65535);
        let (y, b) = block(s.points.iter().map(|p| i64::from(p.1)), -32768..=32767);
        let flags = if at.is_empty() {
            Vec::new()
        } else {
            pack(&vec![0; s.points.len()])
        };
        let tic: f64 = s.points.iter().map(|p| f64::from(p.1)).sum();
        let top = s.points.iter().map(|p| p.1).max().unwrap_or(0);
        for v in [s.rt, tic, f64::from(top), 50.0, 1000.0] {
            rows.extend(v.to_le_bytes());
        }
        rows.extend((k as i32 + 1).to_le_bytes());
        let (start, end) = f.energy;
        for v in [start, end, 0.0, 30.0, s.set_mass, 0.0, 0.1, 100.0] {
            rows.extend(v.to_le_bytes());
        }
        for b in [&at, &y, &flags] {
            rows.extend((b.len() as i64).to_le_bytes());
        }
        for v in [s.points.len() as i32, a, b] {
            rows.extend(v.to_le_bytes());
        }
        data.extend([at, y, flags].concat());
    }
    (rows, data)
}

fn list(v: impl Iterator<Item = f64>) -> String {
    let v: Vec<String> = v.map(|x| x.to_string()).collect();
    v.join(",")
}

fn function_xml(f: &Function, rows: &str, data: &str) -> String {
    let positions = (0..12).map(|i| 8_000.0 + 7_000.0 * f64::from(i));
    let reference = format!(
        "<referenceMasses><tableLines><referenceMass><charge>1</charge><mz>{REFERENCE}</mz></referenceMass></tableLines></referenceMasses>"
    );
    let count = |label: &str, n: u32| {
        format!("<countVector label=\"{label}\" dataType=\"int\"><calculation><coefficients>{n}</coefficients></calculation></countVector>")
    };
    let inner = |name: &str, at: &str, v: &str, kind: &str| {
        format!("<stream location=\"{at}\" name=\"{name}\"><{v} dataType=\"{kind}\"/></stream>")
    };
    [
        "<channel id=\"0\" dataDescription=\"MS_SCANNING_BLOCKED\" derived=\"false\"><propertyGroups><common>".to_string(),
        format!("<channelName>{}</channelName><channelNumber>{}</channelNumber></common></propertyGroups>", f.name, f.number),
        "<analyticalTechnique><mscommon><acquisitionLowMass>50</acquisitionLowMass><acquisitionHighMass>1000</acquisitionHighMass>".into(),
        "<massAnalyser>QTOF</massAnalyser><ionisationMode>-</ionisationMode><ionisationType>ESI</ionisationType></mscommon>".into(),
        format!("<TOF><nominalResolution>30000</nominalResolution><mseLevel>{}</mseLevel></TOF>", f.level),
        if f.lock { reference } else { String::new() },
        format!("<massCalMapping><referenceMOverZs>{}</referenceMOverZs>", list(positions.clone().map(mz))),
        format!("<observedPositions>{}</observedPositions>", list(positions.clone())),
        format!("<observedPositionErrors>{}</observedPositionErrors></massCalMapping></analyticalTechnique>", list(positions.map(|_| 0.1))),
        format!("<stream location=\"{rows}\" compression=\"2\"><rtVector coordinate=\"DefaultX\" dataType=\"double\"/><ticVector coordinate=\"DefaultY\" dataType=\"double\"/>"),
        "<bpIntensityVector dataType=\"double\"/><startMassVector dataType=\"double\"/><endMassVector dataType=\"double\"/><scanNumberVector dataType=\"int\"/>".into(),
        "<collisionEnergyVector dataType=\"double\"/><collisionEnergyRampEndVector dataType=\"double\"/><collisionEnergyVector2 dataType=\"double\"/>".into(),
        "<coneVoltageVector dataType=\"double\"/><setMassVector dataType=\"double\"/><setMassSpanVector dataType=\"double\"/><scanTimeVector dataType=\"double\"/>".into(),
        "<dreTransmissionPercent dataType=\"double\"/><countVector label=\"compressedIndexBlock\" dataType=\"long\"/>".into(),
        "<countVector label=\"compressedIntensityBlock\" dataType=\"long\"/><countVector label=\"compressedErrorBlock\" dataType=\"long\"/>".into(),
        count("scansInBlockStream", f.in_block),
        inner("scansInBlockStream", rows, "scanSizeVector", "int"),
        inner("indexRepairStream", rows, "indexRepairVector", "int"),
        inner("intensityRepairStream", rows, "intensityRepairVector", "int"),
        inner("compressedIndexBlock", data, "massIndexBytes", "byte"),
        inner("compressedIntensityBlock", data, "intensityBytes", "byte"),
        inner("compressedErrorBlock", data, "errorBytes", "byte"),
        "</stream></channel>".into(),
        // the TIC UNIFI draws from the same rows
        format!("<channel id=\"1\" parentChannelId=\"0\" dataDescription=\"MS_CHROMATOGRAM\" derived=\"false\"><stream location=\"{rows}\"/></channel>"),
    ]
    .concat()
}

impl Injection {
    /// The parts in the order of the file, with the id of the item in place of its name.
    fn parts(&self, item: usize) -> Vec<(String, Vec<u8>)> {
        let id = |k: usize| format!("{:032X}", item * 256 + k);
        let mut out = Vec::new();
        let result = format!(
            "<result id=\"{0}\"><cor:common xmlns:cor=\"c\"><cor:category>Data</cor:category><cor:name>{1}</cor:name></cor:common><sample><sampleName>{1}</sampleName>\
             <acquisition><acquisitionRunTime>1</acquisitionRunTime><acquisitionStartTime>{2}</acquisitionStartTime><submittedBy>an operator</submittedBy>\
             <wellPosition>1:A,1</wellPosition><gradientTable>&lt;gradientTable&gt;&lt;row&gt;&lt;time&gt;0&lt;/time&gt;&lt;flowrate&gt;0.3&lt;/flowrate&gt;&lt;/row&gt;&lt;/gradientTable&gt;\
             </gradientTable></acquisition><quantitationProperties><injectionVolume>2</injectionVolume></quantitationProperties></sample></result>",
            id(0), self.name, self.started
        );
        out.push((format!("{}_InstanceData.xml", id(0)), result.into_bytes()));
        let mut xml = String::from("<channels xmlns=\"urn:x\">");
        let mut data: Vec<(String, Vec<u8>)> = Vec::new();
        let line = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        xml += &format!(
            "<channel id=\"P\" dataDescription=\"GENERIC_2D\" derived=\"false\"><channelName>Pump pressure</channelName><stream location=\"{}\">\
             <rtVector coordinate=\"DefaultX\" dataType=\"float\"><calculation><coefficients>0 0.5</coefficients></calculation></rtVector>\
             <pressureVector coordinate=\"DefaultY\" dataType=\"float\"/></stream></channel>",
            id(9)
        );
        data.push((id(9), line(&self.pressure)));
        for (i, f) in self.functions.iter().enumerate() {
            let (rows, points) = streams(f);
            let (a, b) = (id(10 + 2 * i), id(11 + 2 * i));
            xml += &function_xml(f, &a, &b);
            data.extend([(a, rows), (b, points)]);
        }
        if !self.table.is_empty() {
            xml += &format!(
                "<channel id=\"L\" dataDescription=\"GENERIC\" derived=\"true\"><stream location=\"{}\"><rtVector dataType=\"double\"/>\
                 <referenceMassVector dataType=\"double\"/><massVector dataType=\"double\"/></stream></channel>",
                id(8)
            );
            let rows = self.table.iter().flat_map(|r| [r.0, REFERENCE, r.1]);
            data.push((id(8), rows.flat_map(f64::to_le_bytes).collect()));
        }
        xml +=
            "<channel id=\"R\" dataDescription=\"GENERIC_3D_SPARSE\" derived=\"true\"/></channels>";
        out.push((format!("{}_SectionXml.xml", id(1)), xml.into_bytes()));
        let record = "<expRecord><instrument>&lt;method driver=&quot;1/2|Pump_1.0|A pump&quot;/&gt;&lt;method driver=&quot;3/4|Flight_1.0|Invented QTof&quot;/&gt;</instrument></expRecord>";
        out.push((format!("{}_SectionXml.xml", id(2)), record.into()));
        for (stream, b) in data {
            let about = format!(
                "<exportStreamMetaData itemID=\"{}\" streamID=\"{stream}\"><size>{}</size></exportStreamMetaData>",
                id(0),
                b.len()
            );
            out.push((format!("{}_{stream}.", id(0)), b));
            out.push((
                format!("{}_{stream}._StreamMetaData.xml", id(0)),
                about.into(),
            ));
        }
        let about = format!(
            "<exportItem><adminData><applicationVersion>1.9.0</applicationVersion></adminData><referencedSections><section itemSectionID=\"{}\"/>\
             <section itemSectionID=\"{}\"/></referencedSections></exportItem>",
            id(1), id(2)
        );
        out.push((format!("{}_ItemMetaData.xml", id(0)), about.into()));
        out
    }
}

pub fn package(all: &[Injection], ending: Ending) -> Vec<u8> {
    let mut out = b"WATERSPACKAGE Version:1".to_vec();
    out.resize(100, b' ');
    let mut index = String::from("\u{feff}<index>");
    for (i, injection) in all.iter().enumerate() {
        for (name, b) in injection.parts(i + 1) {
            index += &format!(
                "<file name=\"\\Data\\{name}\" start=\"{}\" size=\"{}\"/>",
                out.len(),
                b.len()
            );
            out.extend(b);
        }
    }
    index += "</index>";
    if ending == Ending::Index {
        for b in [index.as_str(), "<validation/>"] {
            out.extend(b.as_bytes());
            out.extend((b.len() as u32).to_le_bytes());
        }
    }
    out
}

/// Two injections, the later one first in the file.
pub fn pair() -> Vec<Injection> {
    vec![
        injection("Second", "2031/02/03 11:00:00.0000000 EUROPE/ROME"),
        injection("First", "2031/02/03 10:00:00.0000000 EUROPE/ROME"),
    ]
}

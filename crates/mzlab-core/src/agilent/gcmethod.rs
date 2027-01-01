//! The GC part of `acqmeth.txt`: oven program, inlet, column and MSD transfer line, and the `gc` section of `method/1`. Read here: the MassHunter
//! report with `#1 Rate` lines, the one with `then 10 C/min to …` steps and the oven table of a 6890; `gclayouts.rs` has the rest. Unknown is absent.

#[cfg(feature = "agilent-d")]
use crate::method::{num, obj, text, V};

/// One rate of the oven program.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OvenRamp {
    pub rate_c_min: f64,
    pub to_c: f64,
    pub hold_min: f64,
}

/// The GC part of the method report, in the units the report uses (what is not in the report stays `None`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GcMethod {
    pub oven_initial_c: Option<f64>,
    pub oven_hold_min: Option<f64>,
    pub oven_ramps: Vec<OvenRamp>,
    pub equilibration_min: Option<f64>,
    pub run_time_min: Option<f64>,
    /// "Front SS Inlet He": the inlet and its gas as the report names them; of two, the one of the injection location.
    pub inlet: String,
    pub inlet_mode: String,
    pub inlet_heater_c: Option<f64>,
    pub inlet_pressure_psi: Option<f64>,
    pub inlet_total_flow_ml_min: Option<f64>,
    /// The column that starts at that inlet (or the only one listed).
    pub column_flow_ml_min: Option<f64>,
    pub column_control_mode: String,
    pub column_velocity_cm_s: Option<f64>,
    pub column_holdup_min: Option<f64>,
    /// The column description line (maker and part number) and the line under it.
    pub column_info: String,
    pub column_name: String,
    pub column_dimensions: String,
    pub transfer_line_c: Option<f64>,
    pub injection_volume_ul: Option<f64>,
}

#[path = "gclayouts.rs"]
mod layouts;

#[derive(Default)]
struct Inlet {
    name: String,
    mode: String,
    heater: Option<f64>,
    pressure: Option<f64>,
    flow: Option<f64>,
}

#[derive(Default)]
struct Column {
    info: String,
    name: String,
    dimensions: String,
    from: String,
    control: String,
    flow: Option<f64>,
    velocity: Option<f64>,
    holdup: Option<f64>,
}

#[derive(Clone, Copy)]
enum Section {
    Other,
    Oven,
    /// The two-column text of a 6890 ChemStation: only its oven is read.
    Table,
    Inlet,
    Column,
    Transfer,
}

/// The settings of a column block: a line with another key is its name.
const COLUMN_KEYS: [&str; 18] = [
    "Flow",
    "Setpoint",
    "(Initial)",
    "Post Run",
    "Column Information",
    "Temperature Range",
    "Dimensions",
    "Column lock",
    "Out",
    "Pressure",
    "Average Velocity",
    "Holdup Time",
    "Control Mode",
    "Flow Program",
    "Run Time",
    "Temperature",
    "Heater",
    "Hold Time",
];

/// "Key      value" lines of the report: the key and the value are apart by two spaces or more.
fn spaced(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_end();
    let i = t.find("  ")?;
    let (k, v) = t.split_at(i);
    (!k.trim().is_empty() && !v.trim().is_empty()).then(|| (k.trim(), v.trim()))
}

/// The first number of a value ("270 °C", "On    270 °C" → 270).
fn first_number(v: &str) -> Option<f64> {
    v.split_whitespace().find_map(|w| w.parse().ok())
}

/// The value of a setting that has a switch: nothing when it is off.
fn switched(v: &str) -> Option<f64> {
    (!v.starts_with("Off")).then(|| first_number(v))?
}

/// The section a header line opens; `None` for a line that belongs to the section before it.
fn header(line: &str) -> Option<Section> {
    let t = line.trim();
    let front_or_back = t.starts_with("Front ") || t.starts_with("Back ");
    // A header is a name alone: "Front Inlet Title      SPLIT" is a setting.
    let inlet = front_or_back && t.contains("Inlet") && !t.contains("   ");
    Some(match t {
        "Oven" => Section::Oven,
        "OVEN" if !line.starts_with(' ') => Section::Table,
        _ if t.contains("MSD Transfer Line") => Section::Transfer,
        _ if t.starts_with("Column #") => Section::Column,
        _ if inlet && !t.ends_with("Temperature") => Section::Inlet,
        "ALS" | "Signals" | "GC" | "GC Summary" | "Run Table" | "Timed Events" | "Column" => {
            Section::Other
        }
        _ if t.ends_with("Injector") || t.ends_with("Aux Heater") || t.contains("Detector") => {
            Section::Other
        }
        _ if [
            "Aux ",
            "Thermal ",
            "Valve ",
            "Collision Cell",
            "Columna",
            "PAL",
            "QQQ",
        ]
        .iter()
        .any(|p| t.starts_with(p)) =>
        {
            Section::Other
        }
        _ => return None,
    })
}

/// A step of a temperature program written in words: `60 °C for 1 min` or `then 10 °C/min to 325 °C for 10 min`. The rate is 0 for the first one.
fn step(s: &str) -> Option<OvenRamp> {
    let (head, hold) = s.trim().rsplit_once(" for ")?;
    let hold_min = first_number(hold)?;
    // "°C" in the code page of some reports comes out as one unreadable character.
    if !head.contains(['C', '\u{fffd}']) {
        return None;
    }
    if let Some(rest) = head.strip_prefix("then ") {
        let to_c = first_number(rest.split_once(" to ")?.1)?;
        let rate_c_min = first_number(rest).filter(|r| *r > 0.0)?;
        return Some(OvenRamp {
            rate_c_min,
            to_c,
            hold_min,
        });
    }
    let to_c = head.split_whitespace().next()?.parse().ok()?;
    Some(OvenRamp {
        rate_c_min: 0.0,
        to_c,
        hold_min,
    })
}

/// A line of the oven text of a 6890: its first temperature, times and the rows `# rate final-temperature final-time`.
fn table_line(g: &mut GcMethod, t: &str) {
    let after = |key: &str| t.split_once(key).and_then(|(_, v)| first_number(v));
    if t.starts_with("Initial temp:") {
        g.oven_initial_c = after("Initial temp:");
    } else if t.starts_with("Initial time:") {
        g.oven_hold_min = after("Initial time:");
        g.equilibration_min = after("Equilibration time:");
    } else if t.starts_with("Run time:") {
        g.run_time_min = after("Run time:");
    } else {
        let n: Vec<f64> = t
            .split_whitespace()
            .filter_map(|w| w.parse().ok())
            .collect();
        if let [_, rate_c_min, to_c, hold_min] = n[..]
            && t.split_whitespace().count() == 4
        {
            g.oven_ramps.push(OvenRamp {
                rate_c_min,
                to_c,
                hold_min,
            });
        }
    }
}

fn oven_line(g: &mut GcMethod, ramp: &mut Option<OvenRamp>, k: &str, v: &str, t: &str) {
    match k {
        "(Initial)" => g.oven_initial_c = first_number(v),
        "Hold Time" => g.oven_hold_min = first_number(v),
        "Equilibration Time" => g.equilibration_min = first_number(v),
        k if k.starts_with('#') && k.ends_with("Rate") => {
            g.oven_ramps.extend(ramp.take());
            *ramp = first_number(v).map(|rate_c_min| OvenRamp {
                rate_c_min,
                ..Default::default()
            });
        }
        k if k.starts_with('#') && k.ends_with("Value") => {
            if let Some(r) = ramp {
                r.to_c = first_number(v).unwrap_or(0.0);
            }
        }
        k if k.starts_with('#') && k.ends_with("Hold Time") => {
            if let Some(r) = ramp {
                r.hold_min = first_number(v).unwrap_or(0.0);
            }
        }
        k => {
            // some reports number the steps: "#1    then 20 C/min to …"
            let numbered = t.strip_prefix('#').and_then(|r| r.split_once(' '));
            let t = numbered.map_or(t, |(_, rest)| rest.trim_start());
            let words = k == "Oven Program" || k.starts_with("Oven#");
            match step(if words { v } else { t }) {
                Some(s) if s.rate_c_min > 0.0 => g.oven_ramps.push(s),
                Some(s) => {
                    g.oven_initial_c = Some(s.to_c);
                    g.oven_hold_min = Some(s.hold_min);
                }
                None => {}
            }
        }
    }
}

fn inlet_line(i: &mut Inlet, k: &str, v: &str) {
    match k {
        "Mode" => i.mode = v.to_string(),
        "Heater" => i.heater = switched(v),
        "(Initial)" if v.contains('C') => i.heater = first_number(v),
        "Pressure" => i.pressure = switched(v),
        "Total Flow" => i.flow = switched(v),
        _ => {}
    }
}

/// A name some reports print twice in a row is written once.
fn once(s: &str) -> &str {
    let half = s.len() / 2;
    match (s.get(..half), s.get(half..)) {
        (Some(a), Some(b)) if a == b => a,
        _ => s,
    }
}

#[cfg(feature = "agilent-d")]
/// The numbers of `60 m x 250 µm x 0.25 µm`: length (m), inner diameter and film (µm).
fn dimensions(s: &str) -> Option<[f64; 3]> {
    let mut parts = s.split(" x ");
    let [a, b, c] = [parts.next()?, parts.next()?, parts.next()?];
    let meters = a.split_whitespace().nth(1).is_some_and(|u| u == "m");
    meters.then_some(())?;
    Some([first_number(a)?, first_number(b)?, first_number(c)?])
}

fn column_line(c: &mut Column, k: &str, v: &str, t: &str) {
    if let Some(from) = t.strip_prefix("In:") {
        c.from = from.trim().to_string();
        return;
    }
    match k {
        "In" => c.from = v.to_string(),
        "Column Information" => c.info = v.to_string(),
        "Dimensions" => c.dimensions = v.to_string(),
        "Control Mode" => c.control = v.to_string(),
        "Average Velocity" => c.velocity = first_number(v),
        "Holdup Time" => c.holdup = first_number(v),
        "(Initial)" | "Flow" if v.contains("mL/min") => c.flow = c.flow.or(first_number(v)),
        _ if t.contains(" m x ") => {
            let (before, dims) = t.rsplit_once(':').unwrap_or(("", t));
            c.dimensions = dims.trim().to_string();
            let name = before.split(':').next().unwrap_or("").trim();
            if c.name.is_empty() && !name.contains("C—") && !name.ends_with(['C', '\u{fffd}']) {
                c.name = name.to_string();
            }
        }
        "Description" => c.name = v.to_string(),
        k if c.dimensions.is_empty() && !COLUMN_KEYS.contains(&k) => {
            let words: Vec<&str> = once(t).split_whitespace().collect();
            c.name = format!("{} {}", c.name, words.join(" ")).trim().to_string();
        }
        _ => {}
    }
}

/// `parse_gc` of the report as it is on disk (`text` is its usual decoding): a report in Chinese is read from its bytes.
pub fn parse_gc_bytes(bytes: &[u8], text: &str) -> GcMethod {
    parse_gc(layouts::translated(bytes).as_deref().unwrap_or(text))
}

/// Reads the GC part of the report: the lines before the mass spectrometer's, by section.
pub fn parse_gc(text: &str) -> GcMethod {
    let mut g = GcMethod::default();
    let (mut inlets, mut columns) = (Vec::<Inlet>::new(), Vec::<Column>::new());
    let (mut section, mut ramp) = (Section::Other, None);
    let (mut location, mut injectors) = (String::new(), Vec::<String>::new());
    let end = |l: &&str| !l.contains("MS Information") && !l.contains("MS ACQUISITION");
    for line in text.lines().take_while(end) {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if matches!(section, Section::Table) {
            if line.starts_with(' ') {
                table_line(&mut g, t);
                continue;
            }
            section = Section::Other;
        }
        if let Some(side) = t.strip_suffix(" Injector").filter(|s| !s.contains(' ')) {
            injectors.push(side.to_string());
        }
        if let Some(next) = header(line) {
            match next {
                Section::Inlet => inlets.push(Inlet {
                    name: t.to_string(),
                    ..Default::default()
                }),
                Section::Column => columns.push(Column::default()),
                _ => {}
            }
            section = next;
            continue;
        }
        if let Some(v) = t.strip_prefix("Injection Location") {
            // The report calls the back of the instrument "Rear" here and "Back" elsewhere.
            location = v.trim_start_matches([' ', ':']).replace("Rear", "Back");
        }
        let (k, v) = spaced(line).unwrap_or((t, t));
        if k == "Run Time" && g.run_time_min.is_none() {
            g.run_time_min = first_number(v);
        }
        g.injection_volume_ul = volume(t).or(g.injection_volume_ul);
        match section {
            Section::Oven => oven_line(&mut g, &mut ramp, k, v, t),
            Section::Inlet => inlets
                .last_mut()
                .into_iter()
                .for_each(|i| inlet_line(i, k, v)),
            Section::Column => {
                let c = columns.last_mut();
                c.into_iter().for_each(|c| column_line(c, k, v, t));
            }
            Section::Transfer => {
                let program = step(t).filter(|s| s.rate_c_min == 0.0).map(|s| s.to_c);
                let set = match k {
                    "(Initial)" if v.contains('C') => first_number(v),
                    "Heater" => switched(v),
                    _ => None,
                };
                g.transfer_line_c = g.transfer_line_c.or(set).or(program);
            }
            Section::Table | Section::Other => {}
        }
    }
    g.oven_ramps.extend(ramp);
    let part = text.lines().take_while(end);
    layouts::read(part, &mut g, &mut inlets, &mut columns);
    injectors.dedup();
    if let ("", [only]) = (location.as_str(), injectors.as_slice()) {
        location = only.clone();
    }
    choose(&mut g, &location, &inlets, &columns);
    g
}

/// "Injection Volume  1.00 microliters" or "... 2 µL", indented or not.
fn volume(line: &str) -> Option<f64> {
    let v = line.strip_prefix("Injection Volume ")?;
    (v.contains('L') || v.ends_with("liters")).then(|| first_number(v))?
}

/// The side of the instrument an inlet or a column connection names first: "Front", "Back".
fn side(name: &str) -> Option<&str> {
    name.split_whitespace().next()
}

/// Keeps one inlet and the column that starts there. Of several inlets it is the one where the only connected column starts (a 6890 may say
/// "Front" or "ALS" for an injection into the back), or else the one of the injection location.
fn choose(g: &mut GcMethod, location: &str, inlets: &[Inlet], columns: &[Column]) {
    let mut connected = columns.iter().filter(|c| !c.from.is_empty());
    let only = match (connected.next(), connected.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    };
    let at_location = |i: &&Inlet| !location.is_empty() && i.name.starts_with(location);
    let inlet = match inlets {
        [one] => Some(one),
        many => only
            .and_then(|c| many.iter().find(|i| i.name == c.from))
            .or_else(|| many.iter().find(at_location)),
    };
    if let Some(i) = inlet {
        g.inlet = i.name.clone();
        g.inlet_mode = i.mode.clone();
        g.inlet_heater_c = i.heater;
        g.inlet_pressure_psi = i.pressure;
        g.inlet_total_flow_ml_min = i.flow;
    }
    let mut of_inlet = columns
        .iter()
        .filter(|c| !g.inlet.is_empty() && c.from == g.inlet);
    // "Front SS Inlet He" and "Front Inlet SS" are the same place, written in two ways by one report
    let same_side = |c: &&Column| g.inlet.is_empty() || side(&c.from) == side(&g.inlet);
    let column = match (of_inlet.next(), of_inlet.next()) {
        (Some(c), None) => Some(c),
        _ => only
            .filter(same_side)
            .or_else(|| columns.first().filter(|_| columns.len() == 1)),
    };
    if let Some(c) = column {
        g.column_info = c.info.clone();
        g.column_name = c.name.clone();
        g.column_dimensions = c.dimensions.clone();
        g.column_control_mode = c.control.clone();
        g.column_flow_ml_min = c.flow;
        g.column_velocity_cm_s = c.velocity;
        g.column_holdup_min = c.holdup;
    }
}

// the site engine reads no `.D`: it has the parser of `method`, not the document
#[cfg(feature = "agilent-d")]
/// The `gc` section of `method/1`: absent when the report says nothing about the gas chromatograph.
pub(super) fn section(g: &GcMethod) -> Option<V> {
    let ramps: Vec<V> = g
        .oven_ramps
        .iter()
        .filter(|r| r.rate_c_min > 0.0)
        .filter_map(|r| {
            obj(vec![
                ("rate_C_min", Some(V::Num(r.rate_c_min))),
                ("to_C", Some(V::Num(r.to_c))),
                ("hold_min", Some(V::Num(r.hold_min))),
            ])
        })
        .collect();
    let dims = dimensions(&g.column_dimensions);
    let oven = obj(vec![
        ("initial_C", num(g.oven_initial_c)),
        ("initial_hold_min", num(g.oven_hold_min)),
        ("ramps", Some(V::Arr(ramps))),
        ("equilibration_min", num(g.equilibration_min)),
    ]);
    let inlet = obj(vec![
        ("name", text(&g.inlet)),
        ("mode", text(&g.inlet_mode)),
        ("heater_C", num(g.inlet_heater_c)),
        ("pressure_psi", num(g.inlet_pressure_psi)),
        ("total_flow_mL_min", num(g.inlet_total_flow_ml_min)),
    ]);
    let column = obj(vec![
        ("name", text(&g.column_name)),
        ("description", text(&g.column_info)),
        ("length_m", num(dims.map(|d| d[0]))),
        ("inner_diameter_um", num(dims.map(|d| d[1]))),
        ("film_um", num(dims.map(|d| d[2]))),
        ("flow_mL_min", num(g.column_flow_ml_min)),
        ("control_mode", text(&g.column_control_mode)),
    ]);
    // A run time alone does not make a gas chromatograph.
    let transfer = num(g.transfer_line_c);
    let parts = [&oven, &inlet, &column, &transfer];
    parts.iter().any(|p| p.is_some()).then_some(())?;
    obj(vec![
        ("oven", oven),
        ("run_time_min", num(g.run_time_min)),
        ("inlet", inlet),
        ("column", column),
        ("transfer_line_C", transfer),
        ("injection_uL", num(g.injection_volume_ul)),
    ])
}

#[cfg(all(test, feature = "agilent-d"))]
#[path = "gcmethod_tests.rs"]
mod tests;

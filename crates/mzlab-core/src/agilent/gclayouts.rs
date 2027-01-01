//! Three other shapes of the GC report: the two columns side by side of a 6890 ChemStation, the list of `Front Inlet …` and `Column 1 …` keys of the
//! first MassHunter GC firmware, and reports written in Chinese (GBK). Each one gives the inlets, columns and oven of the main reader.

use super::{first_number, spaced, Column, GcMethod, Inlet, OvenRamp};

/// One heading of the two-column text and the lines under it.
struct Block<'a> {
    head: &'a str,
    lines: Vec<&'a str>,
}

impl<'a> Block<'a> {
    fn new(head: &'a str) -> Self {
        let head = head.trim();
        Block {
            head,
            lines: Vec::new(),
        }
    }

    /// The `key:  value` lines.
    fn settings(&self) -> impl Iterator<Item = (&'a str, &'a str)> + '_ {
        let pairs = self.lines.iter().filter_map(|l| l.split_once(':'));
        pairs.map(|(k, v)| (k.trim(), v.trim()))
    }
}

/// A line at the margin holds one heading, or two side by side; what is indented under it belongs to the heading above.
fn blocks<'a>(text: impl Iterator<Item = &'a str>) -> Vec<Block<'a>> {
    let mut all: Vec<Block> = Vec::new();
    // the left block of the open row, and the byte where the right one starts
    let (mut left, mut split) = (None, None);
    for line in text.filter(|l| !l.trim().is_empty()) {
        if !line.starts_with(' ') {
            let second = |i: usize| line[i..].find(|c| c != ' ').map(|j| i + j);
            split = line.trim_end().find("  ").and_then(second);
            left = Some(all.len());
            all.push(Block::new(&line[..split.unwrap_or(line.len())]));
            all.extend(split.map(|s| Block::new(&line[s..])));
        } else if let Some(i) = left {
            let halves = split.and_then(|s| line.split_at_checked(s));
            let (a, b) = halves.unwrap_or((line, ""));
            all[i].lines.push(a.trim());
            if split.is_some() {
                all[i + 1].lines.push(b.trim());
            }
        }
    }
    all
}

/// A setting with its switch after it: `250 'C (On)`.
fn set_on(v: &str) -> Option<f64> {
    v.ends_with("(On)").then(|| first_number(v))?
}

fn inlet(b: &Block) -> Option<Inlet> {
    let name = match b.head {
        h if h.starts_with("FRONT INLET") => "Front Inlet",
        h if h.starts_with("BACK INLET") => "Back Inlet",
        _ => return None,
    };
    let mut i = Inlet {
        name: name.to_string(),
        ..Default::default()
    };
    for (k, v) in b.settings() {
        match k {
            "Mode" => i.mode = v.to_string(),
            "Initial temp" => i.heater = set_on(v),
            "Pressure" => i.pressure = set_on(v),
            "Total flow" => i.flow = first_number(v),
            _ => {}
        }
    }
    (!i.mode.is_empty()).then_some(i)
}

/// An installed column: the one that says at which inlet it starts.
fn column(b: &Block) -> Option<Column> {
    if !b.head.starts_with("COLUMN ") || b.head.starts_with("COLUMN COMP") {
        return None;
    }
    let mut c = Column::default();
    let mut size = [None; 3];
    for (k, v) in b.settings() {
        match k {
            "Model Number" => c.info = v.to_string(),
            "Nominal length" => size[0] = Some(v),
            "Nominal diameter" => size[1] = Some(v),
            "Nominal film thickness" => size[2] = Some(v),
            "Mode" => c.control = v.to_string(),
            "Initial flow" => c.flow = first_number(v),
            "Average velocity" => c.velocity = first_number(v),
            "Inlet" => c.from = v.to_string(),
            _ => {}
        }
    }
    // the phase is a line of its own, under "Capillary Column" and the part number
    let bare = |l: &&&str| {
        !l.is_empty() && !l.contains(':') && !l.ends_with("Column") && !l.starts_with('(')
    };
    c.name = b
        .lines
        .iter()
        .find(bare)
        .map(|l| l.to_string())
        .unwrap_or_default();
    if let [Some(l), Some(d), Some(f)] = size {
        c.dimensions = format!("{l} x {d} x {f}");
    }
    (!c.from.is_empty()).then_some(c)
}

fn transfer_line(b: &Block) -> Option<f64> {
    let aux = b.head.starts_with("THERMAL AUX")
        && b.lines.iter().any(|l| l.contains("MSD Transfer Line"));
    let mut settings = b.settings();
    aux.then(|| {
        settings
            .find(|(k, _)| *k == "Initial temp")
            .and_then(|(_, v)| set_on(v))
    })?
}

/// What the main reader does not see in the GC part of a report.
pub(super) fn read<'a>(
    text: impl Iterator<Item = &'a str> + Clone,
    g: &mut GcMethod,
    inlets: &mut Vec<Inlet>,
    columns: &mut Vec<Column>,
) {
    for b in blocks(text.clone()) {
        inlets.extend(inlet(&b));
        columns.extend(column(&b));
        g.transfer_line_c = g.transfer_line_c.or_else(|| transfer_line(&b));
    }
    keyed(text, g, inlets, columns);
}

/// The settings of the first MassHunter GC firmware: one `key   value` line each, the key says what it is about.
struct Keys<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Keys<'a> {
    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    fn num(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(first_number)
    }

    fn oven(&self, g: &mut GcMethod, initial: f64) {
        g.oven_initial_c = Some(initial);
        g.oven_hold_min = self.num("Initial Oven Time");
        g.equilibration_min = self.num("Oven Equilibration Time");
        let ramp = |n: u32| {
            Some(OvenRamp {
                rate_c_min: self.num(&format!("#{n} Rate"))?,
                to_c: self.num(&format!("#{n} Value"))?,
                hold_min: self.num(&format!("#{n} Hold Time"))?,
            })
        };
        g.oven_ramps = (1..).map_while(ramp).collect();
    }

    fn inlet(&self, side: &str) -> Option<Inlet> {
        self.get(&format!("{side} Inlet Title"))?;
        let of = |what: &str| format!("Split/Splitless {side} Inlet {what}");
        let on = |what: &str, switch: &str| {
            let set = self.get(&format!("{side} Inlet {switch}")) == Some("On");
            set.then(|| self.num(&of(what)))?
        };
        Some(Inlet {
            name: format!("{side} Inlet"),
            mode: self
                .get(&of("Injection Mode"))
                .unwrap_or_default()
                .to_string(),
            heater: on("Temperature", "Zone Control"),
            pressure: on("Pressure", "Pressure Control"),
            flow: self.num(&of("Total Flow")),
        })
    }

    fn column(&self, n: u32) -> Option<Column> {
        let of = |what: &str| self.get(&format!("Column {n} {what}"));
        let from = of("Source")?.to_string();
        let words = [of("Manufacturer"), of("Type")].into_iter().flatten();
        let size = [of("Length"), of("Diameter"), of("Film Thickness")];
        Some(Column {
            info: words.collect::<Vec<_>>().join(" "),
            name: of("Description").unwrap_or_default().to_string(),
            dimensions: match size {
                [Some(l), Some(d), Some(f)] => format!("{l} m x {d} um x {f} um"),
                _ => String::new(),
            },
            from,
            control: of("Mode").unwrap_or_default().to_string(),
            flow: of("Flow").and_then(first_number),
            velocity: of("Average Linear Velocity").and_then(first_number),
            holdup: None,
        })
    }
}

fn keyed<'a>(
    text: impl Iterator<Item = &'a str>,
    g: &mut GcMethod,
    inlets: &mut Vec<Inlet>,
    columns: &mut Vec<Column>,
) {
    let keys = Keys(text.filter_map(spaced).collect());
    let Some(initial) = keys.num("Initial Oven Temperature") else {
        return;
    };
    keys.oven(g, initial);
    inlets.extend(["Front", "Back"].into_iter().filter_map(|s| keys.inlet(s)));
    columns.extend((1..=2).filter_map(|n| keys.column(n)));
    let aux = keys.get("Thermal Aux 2 Heater Type") == Some("MSD")
        && keys.get("Thermal Aux 2 Heater") == Some("On");
    if aux {
        g.transfer_line_c = keys.num("Thermal Aux 2 Heater Initial Temperature");
    }
}

/// The words of a report in Chinese that the reader needs, as their GBK bytes, and their English.
const GBK: [(&[u8], &str); 40] = [
    (b"\xc7\xb0\xbd\xf8\xd1\xf9\xc6\xf7", "Front Injector"),
    (b"\xba\xf3\xbd\xf8\xd1\xf9\xc6\xf7", "Back Injector"),
    (b"\xc7\xb0\xbc\xec\xb2\xe2\xc6\xf7", "Front Detector"),
    (b"\xba\xf3\xbc\xec\xb2\xe2\xc6\xf7", "Back Detector"),
    (b"\xc7\xb0 ", "Front "),
    (b"\xba\xf3 ", "Back "),
    (b"\xbd\xf8\xd1\xf9\xbf\xda", "Inlet"),
    (b"\xd6\xf9\xcf\xe4 \xb3\xcc\xd0\xf2", "Oven Program"),
    (b"\xd6\xf9\xcf\xe4", "Oven"),
    (b"\xc6\xbd\xba\xe2\xca\xb1\xbc\xe4", "Equilibration Time"),
    (b"\xd4\xcb\xd0\xd0\xca\xb1\xbc\xe4", "Run Time"),
    (b"\xbd\xf8\xd1\xf9\xc1\xbf", "Injection Volume"),
    (b"\xc8\xbb\xba\xf3 ", "then "),
    (b" \xb5\xbd ", " to "),
    (b" \xd3\xc3\xd3\xda ", " for "),
    (b"\xb7\xd6\xd6\xd3", "min"),
    (b"\xc4\xa3\xca\xbd", "Mode"),
    (b"\xb2\xbb\xb7\xd6\xc1\xf7", "Splitless"),
    (b"\xb7\xd6\xc1\xf7", "Split"),
    (b"\xbc\xd3\xc8\xc8\xc6\xf7", "Heater"),
    (b"\xb4\xf2\xbf\xaa", "On"),
    (b"\xb9\xd8\xb1\xd5", "Off"),
    (b"\xd7\xdc\xc1\xf7\xcb\xd9", "Total Flow"),
    (b"\xc1\xf7\xcb\xd9 \xb3\xcc\xd0\xf2", "Flow Program"),
    (b"\xc1\xf7\xcb\xd9", "Flow"),
    (b"\xd1\xb9\xc1\xa6", "Pressure"),
    (b"\xb8\xa8\xd6\xfa\xbc\xd3\xc8\xc8\xc7\xf8", "Thermal Aux"),
    (b"MSD \xb4\xab\xca\xe4\xcf\xdf", "MSD Transfer Line"),
    (b"\xce\xc2\xb6\xc8 \xb3\xcc\xd0\xf2", "Temperature Program"),
    (b"\xc9\xab\xc6\xd7\xd6\xf9", "Column"),
    (b"\xbd\xf8\xd1\xf9: ", "In: "),
    (b"\xb3\xf6\xd1\xf9: ", "Out: "),
    (b"\xa3\xa8\xb3\xf5\xca\xbc\xd6\xb5\xa3\xa9", "(Initial)"),
    (b"\xc6\xbd\xbe\xf9\xcb\xd9\xc2\xca", "Average Velocity"),
    (b"\xd6\xcd\xc1\xf4\xca\xb1\xbc\xe4", "Holdup Time"),
    (
        b"MS \xb2\xc9\xbc\xaf\xb2\xce\xca\xfd",
        "MS ACQUISITION PARAMETERS",
    ),
    (b"MS \xd0\xc5\xcf\xa2", "MS Information"),
    (b"\xa1\xe6", "C"),
    (b"\xa6\xcc", "\u{b5}"),
    (b"\xa1\xe3", "\u{b0}"),
];

/// A report written in Chinese with its words in English; `None` for any other report.
pub(super) fn translated(bytes: &[u8]) -> Option<String> {
    // "Oven", as the report writes it
    let oven = b"\xd6\xf9\xcf\xe4";
    bytes.windows(oven.len()).any(|w| w == oven).then_some(())?;
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(&first) = rest.first() {
        if let Some((zh, en)) = GBK.iter().find(|(zh, _)| rest.starts_with(zh)) {
            out.extend_from_slice(en.as_bytes());
            rest = &rest[zh.len()..];
        } else {
            // a GBK character is two bytes: stepping over it whole keeps the search on the characters
            let n = if first >= 0x81 { 2.min(rest.len()) } else { 1 };
            out.extend_from_slice(&rest[..n]);
            rest = &rest[n..];
        }
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

//! The LC modules of the `method/1` of an LC/MS run (pump gradient, column compartment, sampler, detectors), from `lcmethod::LcMethod`.

use super::doc::param;
use super::lcdoc::*;
use super::lcmethod::{LcMethod, Rc};
use crate::method::{num, obj, text, V};

/// The gradient of the pump: a table of time, A, B, flow rows, or a timetable of functions (`Change Solvent Composition`, `Change Flow`). A timetable lists only
/// the changes: the run starts at the composition and the flow of the pump, which are the point at 0 min when the first row comes later.
fn gradient(m: &LcMethod, pump: &str) -> Vec<V> {
    let rows: Vec<&Rc> =
        m.rc.iter()
            .filter(|r| r.kind == pump && r.table.as_deref() == Some("Timetable"))
            .collect();
    let last = rows.iter().filter_map(|r| r.row).max();
    let cell = |row: usize, name: &str| {
        rows.iter()
            .find(|r| r.row == Some(row) && r.name == name)
            .and_then(|r| r.value.as_deref())
    };
    // (time, B %, flow)
    let mut points: Vec<(f64, Option<f64>, Option<f64>)> = Vec::new();
    for row in 0..=last.unwrap_or(0).min(100_000) {
        let Some(t) = cell(row, "Time").and_then(whole) else {
            continue;
        };
        let (mut b, mut flow) = (
            cell(row, "B").and_then(whole),
            cell(row, "Flow").and_then(whole),
        );
        if let (Some(f), Some(p)) = (cell(row, "Function"), cell(row, "Parameter")) {
            if f.contains("Solvent Composition") {
                b = p.split_once("B:").and_then(|(_, v)| lead(v));
            } else if f == "Change Flow" {
                flow = p.split_once(':').and_then(|(_, v)| lead(v));
            }
        }
        if b.is_none() && flow.is_none() {
            continue;
        }
        match points.last_mut() {
            Some(l) if l.0 == t => {
                l.1 = b.or(l.1);
                l.2 = flow.or(l.2);
            }
            _ => points.push((t, b, flow)),
        }
    }
    if points.first().is_some_and(|p| p.0 > 0.0) {
        if let Some(b) = initial_b(m, pump) {
            points.insert(0, (0.0, Some(b), pump_flow(m, pump)));
        }
    }
    points
        .into_iter()
        .filter_map(|(t, b, f)| {
            obj(vec![
                ("t_min", Some(V::Num(t))),
                ("B_pct", num(b)),
                ("flow_mL_min", num(f)),
            ])
        })
        .collect()
}

fn pump_flow(m: &LcMethod, pump: &str) -> Option<f64> {
    m.rc_param(pump, "Flow")?.value.as_deref().and_then(whole)
}

/// The rows of the `Solvent Composition` table of a pump, one per channel: each cell by its column name.
fn channels<'a>(m: &'a LcMethod, pump: &str) -> Vec<Vec<(&'a str, &'a str)>> {
    let mut out: Vec<(usize, Vec<(&str, &str)>)> = Vec::new();
    for r in &m.rc {
        if r.kind != pump || r.table.as_deref() != Some("Solvent Composition") {
            continue;
        }
        let (Some(row), Some(v)) = (r.row, r.value.as_deref()) else {
            continue;
        };
        match out.iter_mut().find(|(k, _)| *k == row) {
            Some((_, cells)) => cells.push((&r.name, v)),
            None => out.push((row, vec![(&r.name, v)])),
        }
    }
    out.into_iter().map(|(_, cells)| cells).collect()
}

fn cell<'a>(row: &[(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    row.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

/// The percentage of channel B before the first timetable row (the `Solvent Composition` table).
fn initial_b(m: &LcMethod, pump: &str) -> Option<f64> {
    let rows = channels(m, pump);
    let b = rows.iter().find(|r| cell(r, "Channel") == Some("B"))?;
    cell(b, "Percent").and_then(whole)
}

/// What a solvent of the library of the pump is called: `100.0 % Water V.03` is `Water` (the version of its entry and the share of a pure solvent say nothing).
fn solvent_name(s: &str) -> &str {
    let s = s.strip_prefix("100.0 % ").unwrap_or(s);
    let version = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
    match s.rsplit_once(" V.") {
        Some((name, v)) if version(v) => name,
        _ => s,
    }
}

/// The eluent of each channel in use: the solvent of the bottle selected and the name the user gave it (`Water, 0.1% formic acid`).
fn solvents(m: &LcMethod, pump: &str) -> Vec<V> {
    let named = |row: &Vec<(&str, &str)>| {
        if cell(row, "Used") == Some("No") {
            return None;
        }
        let (kind, own) = match cell(row, "Selected") {
            Some("Ch. 2") => (["Solvent 2", "Ch2 Solv."], "Name 2"),
            _ => (["Solvent 1", "Ch. 1 Solv."], "Name 1"),
        };
        let kind = kind.iter().find_map(|k| cell(row, k)).map(solvent_name);
        let own = cell(row, own).filter(|o| kind.is_none_or(|k| !k.eq_ignore_ascii_case(o)));
        let name: Vec<&str> = kind.into_iter().chain(own).collect();
        (!name.is_empty()).then_some(())?;
        obj(vec![
            ("channel", cell(row, "Channel").and_then(text)),
            ("name", text(&name.join(", "))),
        ])
    };
    channels(m, pump).iter().filter_map(named).collect()
}

/// `lc` with where the method says each part it has.
fn with_sources(lc: Option<V>, pump: &str, oven: Option<&Rc>) -> Option<V> {
    let Some(V::Obj(mut f)) = lc else { return None };
    let has = |k: &str| f.iter().any(|(n, _)| *n == k);
    let read = |k: &str, what: String| {
        let at = text(&format!("{RC_ORIGIN} / {what}"));
        obj(vec![("kind", text("read")), ("at", at)]).filter(|_| has(k))
    };
    let of = |k: &str, what: &str| read(k, format!("{pump}/{what}"));
    let sources = obj(vec![
        (
            "gradient",
            of("gradient", "Timetable and Solvent Composition"),
        ),
        ("solvents", of("solvents", "Solvent Composition")),
        ("flow", of("flow_mL_min", "Flow")),
        ("run_time", of("duration_min", "Stoptime")),
        ("oven", oven.and_then(|r| read("oven_C", rc_name(r)))),
    ]);
    f.extend(sources.map(|s| ("sources", s)));
    Some(V::Obj(f))
}

/// The pump that drives the run: the one with a timetable, else the one with a flow, else the first (`Binary Pump`, `Quat. Pump`, `Iso. Pump`…).
fn main_pump(m: &LcMethod) -> Option<&str> {
    let pumps: Vec<&str> =
        m.rc.iter()
            .map(|r| r.kind.as_str())
            .filter(|k| k.contains("Pump"))
            .collect();
    let has = |k: &&str, f: &dyn Fn(&Rc) -> bool| m.rc.iter().any(|r| r.kind == *k && f(r));
    pumps
        .iter()
        .find(|k| has(k, &|r| r.table.as_deref() == Some("Timetable")))
        .or_else(|| {
            pumps.iter().find(|k| {
                has(k, &|r| {
                    r.name == "Flow"
                        && r.table.is_none()
                        && r.value.as_deref().and_then(whole).is_some_and(|v| v > 0.0)
                })
            })
        })
        .or(pumps.first())
        .copied()
}

pub(super) fn lc(m: &LcMethod) -> Option<V> {
    let pump = main_pump(m).unwrap_or("Binary Pump");
    let oven = m.rc.iter().find(|r| {
        r.kind == "Column Comp."
            && (r.name == "Temperature" || r.name == "Right temperature")
            && r.value.as_deref().and_then(whole).is_some()
    });
    let pressure = m.rc_param(pump, "High Pressure Limit");
    let lc = obj(vec![
        ("gradient", Some(V::Arr(gradient(m, pump)))),
        ("flow_mL_min", num(pump_flow(m, pump))),
        ("B_start_pct", num(initial_b(m, pump))),
        (
            "oven_C",
            num(oven.and_then(|r| r.value.as_deref()).and_then(whole)),
        ),
        (
            "duration_min",
            num(m
                .rc
                .iter()
                .find(|r| r.kind == pump && r.name == "Stoptime")
                .and_then(|r| r.value.as_deref())
                .and_then(whole)),
        ),
        (
            "pressure_max",
            pressure.and_then(|r| {
                obj(vec![
                    ("value", num(r.value.as_deref().and_then(whole))),
                    ("unit", r.unit.as_deref().and_then(text)),
                ])
            }),
        ),
        ("solvents", Some(V::Arr(solvents(m, pump)))),
    ]);
    with_sources(lc, pump, oven)
}

pub(super) fn sampler(m: &LcMethod) -> Option<V> {
    let params: Vec<V> =
        m.rc.iter()
            .filter(|r| r.kind.contains("Sampler") || r.kind.contains("ALS"))
            .filter(|r| r.table.is_none())
            .filter_map(|r| {
                let v = r.value.as_deref().and_then(whole)?;
                param(&r.name, &r.section, v, r.unit.as_deref().unwrap_or(""))
            })
            .collect();
    obj(vec![("parameters", Some(V::Arr(params)))])
}

/// The diode-array detector: the signals in use (wavelength, bandwidth, reference), the spectrum range and step, the data rate, the slit and the lamps.
pub(super) fn detectors(m: &LcMethod) -> Vec<V> {
    let dad: Vec<&Rc> = m.rc.iter().filter(|r| r.kind == "DAD").collect();
    if dad.is_empty() {
        return vec![];
    }
    let own = |name: &str| {
        dad.iter()
            .find(|r| r.table.is_none() && r.name == name)
            .and_then(|r| r.value.as_deref())
    };
    let signal = |row: usize, name: &str| {
        dad.iter()
            .find(|r| {
                r.table.as_deref() == Some("Signal table") && r.row == Some(row) && r.name == name
            })
            .and_then(|r| r.value.as_deref())
    };
    let last = dad
        .iter()
        .filter(|r| r.table.as_deref() == Some("Signal table"))
        .filter_map(|r| r.row)
        .max();
    let channels: Vec<V> = (0..=last.unwrap_or(0).min(64))
        .filter(|&k| last.is_some() && signal(k, "Use Sig.") == Some("Yes"))
        .filter_map(|k| {
            let reference = signal(k, "Use Ref.") == Some("Yes");
            obj(vec![
                ("nm", num(signal(k, "Wavelength").and_then(whole))),
                ("bandwidth_nm", num(signal(k, "Bandwidth").and_then(whole))),
                (
                    "reference_nm",
                    num(signal(k, "Ref Wavel.").and_then(whole)).filter(|_| reference),
                ),
                (
                    "reference_bandwidth_nm",
                    num(signal(k, "Ref Bandw.").and_then(whole)).filter(|_| reference),
                ),
                ("name", signal(k, "Signal").and_then(text)),
            ])
        })
        .collect();
    let from = own("Spectrum Range WL from").and_then(whole);
    let to = own("Spectrum Range WL to").and_then(whole);
    // `>0.05 min (1.0 s response time) (5 Hz)`: the data rate is the last number before «Hz»
    let hz = own("Peakwidth").and_then(|p| {
        let head = p.rsplit_once("Hz")?.0.trim_end();
        whole(head.rsplit_once('(')?.1)
    });
    let lamps: Vec<&str> = dad
        .iter()
        .filter(|r| r.name.ends_with("Lamp Required") && r.value.as_deref() == Some("Yes"))
        .filter_map(|r| r.name.strip_suffix(" Lamp Required"))
        .collect();
    obj(vec![
        ("type", Some(V::s("DAD"))),
        (
            "nm",
            from.zip(to)
                .map(|(a, b)| V::Arr(vec![V::Num(a), V::Num(b)])),
        ),
        ("step_nm", num(own("Spectrum Step").and_then(whole))),
        ("frequency_Hz", num(hz)),
        ("lamp", text(&lamps.join("+"))),
        ("slit_nm", num(own("Slit").and_then(lead))),
        ("channels", Some(V::Arr(channels))),
    ])
    .into_iter()
    .collect()
}

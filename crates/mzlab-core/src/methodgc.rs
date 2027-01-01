//! The `gc` view of `file_method/1`: the oven program as a table and the rest of the gas chromatograph (run time, inlet, column, transfer line) as
//! labelled rows, from the `gc` section of `method/1`. Numbers are printed by the rule of `methodview::shown`; what the document lacks has no row.

use crate::json::{Out, Value};
use crate::methodview::shown;

/// One labelled row: `id` is the catalog key `method.gc.<id>`.
struct Row {
    id: &'static str,
    value: Option<f64>,
    shown: String,
    unit: &'static str,
}

fn number(id: &'static str, holder: Option<&Value>, key: &str, unit: &'static str) -> Option<Row> {
    let v = holder?.get(key)?.f64()?;
    Some(Row {
        id,
        value: Some(v),
        shown: shown(v),
        unit,
    })
}

fn words(id: &'static str, parts: &[Option<&str>]) -> Option<Row> {
    let text: Vec<&str> = parts
        .iter()
        .flatten()
        .copied()
        .filter(|s| !s.is_empty())
        .collect();
    (!text.is_empty()).then(|| Row {
        id,
        value: None,
        shown: text.join(", "),
        unit: "",
    })
}

/// "30.00 m × 250.00 µm × 0.25 µm", the sizes the column has.
fn size(column: Option<&Value>) -> Option<Row> {
    let text: Vec<String> = [
        ("length_m", "m"),
        ("inner_diameter_um", "\u{b5}m"),
        ("film_um", "\u{b5}m"),
    ]
    .iter()
    .filter_map(|(k, unit)| Some(format!("{} {unit}", shown(column?.get(k)?.f64()?))))
    .collect();
    (!text.is_empty()).then(|| Row {
        id: "column_size",
        value: None,
        shown: text.join(" \u{d7} "),
        unit: "",
    })
}

fn rows(doc: &Value, gc: &Value) -> Vec<Row> {
    let (inlet, column) = (gc.get("inlet"), gc.get("column"));
    let oven = gc.get("oven");
    fn text<'a>(h: Option<&'a Value>, k: &str) -> Option<&'a str> {
        h.and_then(|v| v.get(k)).and_then(Value::str)
    }
    // what the sequence row injected comes before what the method programs
    let injection = number("injection", doc.get("sample"), "injection_uL", "\u{b5}L")
        .or_else(|| number("injection", Some(gc), "injection_uL", "\u{b5}L"));
    [
        number("run_time", Some(gc), "run_time_min", "min"),
        number("equilibration", oven, "equilibration_min", "min"),
        words("inlet", &[text(inlet, "name")]),
        words("inlet_mode", &[text(inlet, "mode")]),
        number("inlet_temperature", inlet, "heater_C", "\u{b0}C"),
        number("inlet_pressure", inlet, "pressure_psi", "psi"),
        number("total_flow", inlet, "total_flow_mL_min", "mL/min"),
        words(
            "column",
            &[text(column, "name"), text(column, "description")],
        ),
        size(column),
        number("column_flow", column, "flow_mL_min", "mL/min"),
        words("flow_control", &[text(column, "control_mode")]),
        number("transfer_line", Some(gc), "transfer_line_C", "\u{b0}C"),
        injection,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The steps of the oven: the initial temperature (no rate) and one row per ramp.
fn write_program(o: &mut Out, oven: Option<&Value>) {
    let initial = oven.and_then(|v| {
        let t = v.get("initial_C")?.f64()?;
        Some((None, t, v.get("initial_hold_min").and_then(Value::f64)))
    });
    let ramps = oven
        .and_then(|v| v.get("ramps"))
        .map(Value::arr)
        .unwrap_or_default()
        .iter()
        .filter_map(|r| {
            let rate = r.get("rate_C_min")?.f64()?;
            let to = r.get("to_C")?.f64()?;
            Some((Some(rate), to, r.get("hold_min").and_then(Value::f64)))
        });
    o.raw("\"program\":[");
    for (i, (rate, to, hold)) in initial.into_iter().chain(ramps).enumerate() {
        o.raw(if i > 0 { ",{" } else { "{" }).raw("\"rate_C_min\":");
        opt(o, rate);
        o.raw(",\"to_C\":").num(to).raw(",\"hold_min\":");
        opt(o, hold);
        o.raw(",\"shown\":{\"rate\":")
            .str(&rate.map(shown).unwrap_or_default())
            .raw(",\"to\":")
            .str(&shown(to))
            .raw(",\"hold\":")
            .str(&hold.map(shown).unwrap_or_default())
            .raw("}}");
    }
    o.raw("]");
}

fn opt(o: &mut Out, v: Option<f64>) {
    match v {
        Some(v) => o.num(v),
        None => o.raw("null"),
    };
}

/// `"gc":{"program":[…],"rows":[…],"source":{…}}` of `file_method/1`, `null` for a method with no `gc` section.
pub fn write_gc(o: &mut Out, doc: Option<&Value>) {
    let Some((doc, gc)) = doc.and_then(|d| Some((d, d.get("gc")?))) else {
        o.raw("null");
        return;
    };
    o.raw("{");
    write_program(o, gc.get("oven"));
    o.raw(",\"rows\":[");
    // the window lists the sample's own volume with the sample: it skips that row here
    let listed = doc
        .get("sample")
        .and_then(|s| s.get("injection_uL"))
        .is_some();
    for (i, r) in rows(doc, gc).iter().enumerate() {
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .str(r.id)
            .raw(",\"value\":");
        opt(o, r.value);
        o.raw(",\"shown\":")
            .str(&r.shown)
            .raw(",\"unit\":")
            .str(r.unit);
        if listed && r.id == "injection" {
            o.raw(",\"in_sample\":true");
        }
        o.raw("}");
    }
    // the section is only made by the reader of the GC method report
    o.raw("],\"source\":{\"kind\":\"read\",\"at\":\"acqmeth.txt\"}}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(doc: &str) -> String {
        let v = crate::json::parse(doc.as_bytes()).unwrap();
        let mut o = Out::default();
        write_gc(&mut o, Some(&v));
        o.0
    }

    #[test]
    fn the_oven_is_a_table_and_the_rest_are_rows() {
        let out = view(
            r#"{"sample":{"injection_uL":1},"gc":{"oven":{"initial_C":45,"initial_hold_min":2,"ramps":[{"rate_C_min":7,"to_C":210,"hold_min":3}]},"column":{"name":"Phase","description":"Maker 1-2","length_m":25,"film_um":0.2},"injection_uL":1}}"#,
        );
        assert!(out.starts_with(r#"{"program":[{"rate_C_min":null,"to_C":45,"hold_min":2,"shown":{"rate":"","to":"45.00","hold":"2.00"}},{"rate_C_min":7,"#), "{out}");
        assert!(out.contains(r#""shown":"Phase, Maker 1-2""#), "{out}");
        assert!(
            out.contains("\"shown\":\"25.00 m \u{d7} 0.20 \u{b5}m\""),
            "{out}"
        );
        assert!(
            out.contains("\"id\":\"injection\",\"value\":1,") && out.contains("\"in_sample\":true"),
            "{out}"
        );
        assert_eq!(view(r#"{"lc":{}}"#), "null");
    }
}

//! The `mcpServers` object of an `mcp.json`: the `mzlab` entry read, added or taken out. The rest keeps its order and its values.

use mzlab_core::json::{parse, write_value, Out, Value};

const SERVERS: &str = "mcpServers";

fn members(text: &str) -> Result<Vec<(String, Value)>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let t = text.trim_start_matches('\u{feff}');
    match parse(t.as_bytes()) {
        Ok(Value::Obj(o)) => Ok(o),
        _ => Err("it is not a JSON object".into()),
    }
}

fn servers(o: &[(String, Value)]) -> Result<&[(String, Value)], String> {
    match o.iter().find(|(k, _)| k == SERVERS) {
        None => Ok(&[]),
        Some((_, Value::Obj(s))) => Ok(s),
        Some(_) => Err(format!("its {SERVERS} is not an object")),
    }
}

pub(super) fn args(text: &str) -> Result<Option<Vec<String>>, String> {
    let o = members(text)?;
    let e = servers(&o)?.iter().find(|(k, _)| k == "mzlab");
    Ok(e.map(|(_, v)| {
        let a = v.get("args").map_or(&[][..], |a| a.arr());
        a.iter().filter_map(|x| x.str().map(String::from)).collect()
    }))
}

fn pretty(o: &mut String, v: &Value, depth: usize) {
    let pad = |o: &mut String, d: usize| {
        o.push('\n');
        o.push_str(&"  ".repeat(d));
    };
    match v {
        Value::Obj(m) if !m.is_empty() => {
            o.push('{');
            for (i, (k, v)) in m.iter().enumerate() {
                o.push_str(if i > 0 { "," } else { "" });
                pad(o, depth + 1);
                o.push_str(&crate::extract::jstr(k));
                o.push_str(": ");
                pretty(o, v, depth + 1);
            }
            pad(o, depth);
            o.push('}');
        }
        _ => {
            let mut one = Out::default();
            write_value(&mut one, v);
            o.push_str(&one.0);
        }
    }
}

fn text_of(o: Vec<(String, Value)>) -> String {
    let mut t = String::new();
    pretty(&mut t, &Value::Obj(o), 0);
    t.push('\n');
    t
}

pub(super) fn with(text: &str, exe: &str, args: &[String]) -> Result<String, String> {
    let mut o = members(text)?;
    let mut s = servers(&o)?.to_vec();
    let list = args.iter().map(|a| Value::Str(a.clone())).collect();
    let new = Value::Obj(vec![
        ("command".into(), Value::Str(exe.into())),
        ("args".into(), Value::Arr(list)),
    ]);
    set(&mut s, "mzlab", new);
    set(&mut o, SERVERS, Value::Obj(s));
    Ok(text_of(o))
}

fn set(o: &mut Vec<(String, Value)>, key: &str, v: Value) {
    match o.iter_mut().find(|(k, _)| k == key) {
        Some(e) => e.1 = v,
        None => o.push((key.into(), v)),
    }
}

pub(super) fn without(text: &str) -> Result<String, String> {
    let mut o = members(text)?;
    let mut s = servers(&o)?.to_vec();
    s.retain(|(k, _)| k != "mzlab");
    set(&mut o, SERVERS, Value::Obj(s));
    Ok(text_of(o))
}

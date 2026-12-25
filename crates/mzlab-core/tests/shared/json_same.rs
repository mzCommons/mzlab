//! Shared: two JSON values are the same, numbers within 1e-9 (relative, or absolute under 1).
#![allow(dead_code)]

use serde_json::Value;

pub fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

pub fn same(path: &str, got: &Value, want: &Value) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => assert!(
            close(a.as_f64().unwrap(), b.as_f64().unwrap()),
            "{path}: {a} against {b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same(&format!("{path}[{i}]"), x, y);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{path}: keys"
            );
            for (k, y) in b {
                same(&format!("{path}.{k}"), &a[k], y);
            }
        }
        (a, b) => assert_eq!(a, b, "{path}"),
    }
}

pub fn same_in(path: &str, got: &Value, want: &Value, what: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => assert!(
            close(a.as_f64().unwrap(), b.as_f64().unwrap()),
            "{what} {path}: {a} against {b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{what} {path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same_in(&format!("{path}[{i}]"), x, y, what);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{what} {path}: keys"
            );
            for (k, y) in b {
                same_in(&format!("{path}.{k}"), &a[k], y, what);
            }
        }
        (a, b) => assert_eq!(a, b, "{what} {path}"),
    }
}

pub fn differences(path: &str, got: &Value, want: &Value, bad: &mut Vec<String>) -> usize {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if !(a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)) {
                bad.push(format!("{path}: {a} against {b}"));
            }
            1
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .map(|(i, (x, y))| differences(&format!("{path}[{i}]"), x, y, bad))
            .sum(),
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => b
            .iter()
            .map(|(k, y)| differences(&format!("{path}.{k}"), &a[k], y, bad))
            .sum(),
        (a, b) => {
            if a != b {
                bad.push(format!(
                    "{path}: {} against {}",
                    a.to_string().chars().take(70).collect::<String>(),
                    b.to_string().chars().take(70).collect::<String>()
                ));
            }
            1
        }
    }
}

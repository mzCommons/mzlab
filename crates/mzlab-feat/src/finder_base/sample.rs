//! What the name of a file of a series says (`guess_sample`): label, treatment time and type.

/// What the name of a file says: label (the stem), time in minutes, type (`sample`, `blank`, `standard`, `control`).
#[derive(Debug, Clone, PartialEq)]
pub struct Guess {
    pub label: String,
    pub time: Option<f64>,
    pub kind: &'static str,
}

/// `Path(name).stem`: the last component without its last suffix.
pub fn stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(i) if i > 0 && i + 1 < base.len() => base[..i].to_string(),
        _ => base.to_string(),
    }
}

/// `guess_sample`: label, time (min) and type from a file name ('blank', 't30', 'STD_12ppm', '120min', 'dark'), read by the one parser of the names.
pub fn guess(name: &str) -> Guess {
    let label = stem(name);
    let (role, minutes) = mzlab_core::samples::role_and_minutes(name);
    let kind = match role {
        "blank" => "blank",
        "dark" => "control",
        "std" | "calibration" => "standard",
        _ => "sample",
    };
    let time = if kind == "sample" { minutes } else { None };
    Guess { label, time, kind }
}

// Ported from Attributio annotate.py.
//! The small formats of the explanations: a number or a dash, and `%g`.

/// Python's `{:g}`: six significant digits, no trailing zeros.
pub use mzlab_core::json::fmt_g;

/// A number with `nd` decimals, or `-` when there is none.
pub fn num_txt(v: Option<f64>, nd: usize) -> String {
    match v {
        Some(x) if !x.is_nan() => format!("{x:.nd$}"),
        _ => "-".into(),
    }
}

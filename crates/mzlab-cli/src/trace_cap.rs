//! The point cap of `trace chrom` and `trace xic`: a trace above 2 x DEFAULT_N points is thinned unless `--whole` asks for every point; `--n N` picks
//! another cap. What a cap did is logged (evidence.thinning with its `cap` member, and the standard error), so the answer says how to get the rest.
use crate::extract::Parsed;

/// Intervals of the default cap: at most about 2 x DEFAULT_N points stay (the analog route's own default).
pub(crate) const DEFAULT_N: usize = 2000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cap {
    /// No flag: the default cap.
    Default,
    /// `--whole`: every point.
    Whole,
    /// `--n N`.
    N(usize),
}

impl Cap {
    /// `--n N` or `--whole` (not both), else the default cap. The default cap is for the JSON answer an agent reads; the CSV is the input of the
    /// `peak` commands, which must see every point, so without a flag it stays whole.
    pub(crate) fn from_flags(p: &Parsed) -> std::result::Result<Cap, String> {
        let n = super::n_flag(p)?;
        match (n, p.flag("--whole")) {
            (Some(_), true) => Err("--n and --whole exclude each other".into()),
            (Some(n), false) => Ok(Cap::N(n)),
            (None, true) => Ok(Cap::Whole),
            (None, false) if p.csv()? => Ok(Cap::Whole),
            (None, false) => Ok(Cap::Default),
        }
    }

    /// The intervals the reduction uses, `None` for the whole trace.
    pub(crate) fn n(self) -> Option<usize> {
        match self {
            Cap::Default => Some(DEFAULT_N),
            Cap::Whole => None,
            Cap::N(n) => Some(n),
        }
    }

    /// The default cap is silent on a trace it did not touch, so small traces keep their bytes.
    pub(crate) fn quiet_if_whole(self) -> bool {
        self == Cap::Default
    }

    /// What `trace xic --dry-run` prints about the cap.
    pub(crate) fn plan(self) -> String {
        match self {
            Cap::Default => format!(",\"max_points_per_extreme\":{DEFAULT_N},\"cap\":\"default\""),
            Cap::Whole => ",\"cap\":\"whole\"".into(),
            Cap::N(n) => format!(",\"max_points_per_extreme\":{n}"),
        }
    }
}

/// The standard error line of a cap that dropped points.
pub(crate) fn dropped_line(what: &str, cap: Cap, n: usize, b: usize, k: usize) -> String {
    let flag = if cap == Cap::Default {
        format!("default cap {n}")
    } else {
        format!("--n {n}")
    };
    let more = if cap == Cap::Default {
        "; --whole keeps every point"
    } else {
        ""
    };
    format!(
        "{what}: {flag} kept {k} of {b} points ({} dropped){more}\n",
        b - k
    )
}

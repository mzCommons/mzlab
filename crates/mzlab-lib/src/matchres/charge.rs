//! Charge evidence is independent of spectral similarity. Never infer magnitude from polarity alone.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub query: Option<i8>,
    pub reference: Option<i8>,
}

impl Evidence {
    pub fn new(z: f64, pol: i8, adduct: &str) -> Self {
        let query = (z.fract() == 0.0 && (1.0..=127.0).contains(&z.abs())).then(|| {
            if pol == 0 {
                z as i8
            } else {
                (z.abs() as i8) * pol.signum()
            }
        });
        Self {
            query,
            reference: reference_charge(adduct.trim()),
        }
    }

    pub fn status(self) -> &'static str {
        match (self.query, self.reference) {
            (Some(a), Some(b)) if a != b => "mismatch",
            (Some(_), Some(_)) => "same",
            _ => "unknown",
        }
    }
}

fn reference_charge(adduct: &str) -> Option<i8> {
    // Bracketed ions can state the net charge even for an unlisted adduct.
    if let Some((ion, suffix)) = adduct.rsplit_once(']') {
        if !ion.starts_with('[') || !ion.contains('M') {
            return None;
        }
        let (n, sign) = if let Some(n) = suffix.strip_suffix('+') {
            (n, 1)
        } else {
            (suffix.strip_suffix('-')?, -1)
        };
        let n = if n.is_empty() {
            1
        } else {
            n.parse::<i8>().ok()?
        };
        return (n > 0).then(|| n * sign);
    }
    match adduct {
        "M+" => Some(1),
        "M-" => Some(-1),
        _ => None,
    }
}

impl super::MatchResult {
    pub(crate) fn check_charge(&mut self, z: f64, pol: i8) {
        for hit in self.compounds.iter_mut().flat_map(|c| &mut c.spectra) {
            hit.charge = Evidence::new(z, pol, &hit.adduct);
        }
    }
}

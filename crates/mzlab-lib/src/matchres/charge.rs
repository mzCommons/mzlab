//! Charge evidence is independent of spectral similarity. Never infer magnitude from polarity alone.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub query: Option<i8>,
    pub reference: Option<i8>,
}

impl Evidence {
    /// The charge of a library spectrum: the stored one, else the one its ion label states. Two that disagree leave it unknown.
    pub fn of(meta: &crate::spec::Meta) -> Self {
        let label = reference_charge(meta.adduct.trim());
        let stored = (meta.charge != 0).then_some(meta.charge);
        let reference = match (stored, label) {
            (Some(a), Some(b)) if a != b => None,
            _ => stored.or(label),
        };
        Self {
            query: None,
            reference,
        }
    }

    /// The same evidence against a query of charge `z` (0: unknown) and polarity `pol`.
    pub fn against(self, z: f64, pol: i8) -> Self {
        let query = (z.fract() == 0.0 && (1.0..=127.0).contains(&z.abs())).then(|| {
            if pol == 0 {
                z as i8
            } else {
                (z.abs() as i8) * pol.signum()
            }
        });
        Self { query, ..self }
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
            hit.charge = hit.charge.against(z, pol);
        }
    }

    /// A window has no precursor: the distance of its centre from an entry is no mass error.
    pub(crate) fn no_delta(&mut self) {
        for hit in self.compounds.iter_mut().flat_map(|c| &mut c.spectra) {
            (hit.delta_mz, hit.delta_ppm) = (f64::NAN, f64::NAN);
        }
    }
}

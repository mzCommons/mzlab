//! The parameters of `quant.targets@1` (the defaults of its descriptor), read from the resolved parameters of a job, the CLI flags or the JSON the
//! browser sends: one reader for the three, so a value means the same everywhere. A value out of its range is refused, never clamped.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::ionscale::{Facts, ScanKind};
use mzlab_core::json::Value;
use mzlab_core::mzcal::Spec;

use super::targets::Target;

/// How the m/z offset (observed - true) of each file is taken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OffsetMode {
    /// A number of Da for every file (0 = none).
    Fixed(f64),
    /// Measured per file and polarity on the first `standard`/`parent` row of the targets (none: 0, logged).
    Auto,
    /// Measured per file on the ion the text names (`auto:MZ[@RT]`, the `--mz-offset` of `trace xic`).
    Ion(Spec),
}

/// The internal reference the retention-time windows follow from file to file (`rt_ref`).
#[derive(Debug, Clone, PartialEq)]
pub enum RtRef {
    /// The windows stay where the table puts them (default).
    Off,
    /// The first `standard`/`parent` row (any polarity); `rt` = the RT it is expected at, else the centre of its window.
    Auto { rt: Option<f64> },
    /// The row with this id.
    Id { id: String, rt: Option<f64> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Params {
    /// Half-window of every XIC, Da.
    pub da: f64,
    /// No `da` was given: a high-resolution file is read in ppm, as on the site. `ppm` = the half window of (survey, product ions) of the file
    /// being read, `None` at unit resolution.
    pub da_auto: bool,
    pub ppm: (Option<f64>, Option<f64>),
    /// Which of (survey, product ions) of the file are high-resolution centroids, read with `da` because none was given.
    pub centroid: (bool, bool),
    /// Lowest S/N of a detected peak.
    pub min_sn: f64,
    /// Fewest points and lowest Gaussian correlation (`peakq::quality`) of an acceptable shape.
    pub min_points: usize,
    pub min_shape: f64,
    /// Shape gates on the width of the peak, all off (0) by default so the detected set does not move: scans in an unbroken run at or over half
    /// the height (at least), full width at half maximum in seconds (at most), asymmetry at 10 % of the height as the larger of right/left and
    /// left/right (at most, 1 = symmetric). A peak that misses one is `bad_shape`, its numbers kept.
    pub min_half: usize,
    pub max_fwhm: f64,
    pub max_asym: f64,
    pub offset: OffsetMode,
    /// Comma list of case-insensitive globs over the file names: the blanks.
    pub blank_pattern: String,
    /// The same over the standards: the files whose ion ratios give the reference (`ratio.rs`).
    pub standards: String,
    pub ms_level: u8,
    /// Savitzky-Golay half window of the detection copy (points, 0 = automatic per trace) and valley depth in % (`peak auto-lr`).
    pub smooth_half: usize,
    pub valley_pct: f64,
    pub rt_ref: RtRef,
    /// The text of `rt_ref` as given (`auto`, `IS1@2.3`), for the log and the error.
    pub rt_ref_text: String,
    /// Half-width, minutes, added to each side of the reference window where its apex is looked for (`rt_ref` on).
    pub rt_span: f64,
    /// The opt-in ion scale: area, height and S/N in ions next to the cps ones, one factor per file and polarity (`quant_ions`).
    pub ions: bool,
    /// The scan type named (`None`: read from the scans of each file) and the method values given (a field left out gives the data estimate).
    pub scan_type: Option<ScanKind>,
    pub facts: Facts,
    /// The opt-in replicate rule (`replicates.rs`): a target counts for a group of files when each has a peak of its own at the same time and
    /// no blank has one. `replicate_groups`: groups apart by `;`, each a comma list of file-name globs (empty: every file that is no blank is one group).
    pub replicates: bool,
    pub replicate_groups: String,
}

impl Params {
    /// These parameters with the windows of one file, where no `da` was given: the width of the peaks on a high-resolution profile. Centroid files
    /// keep `da`: a strong ion whose m/z drifts can leave a measured window and lose part of its area (#10561).
    pub fn for_file<R: ReadAt>(&self, idx: &mut Index<R>) -> Result<Params> {
        // (the ppm window, whether a high-resolution level keeps `da`)
        let mut window = |level: u8| -> Result<(Option<f64>, bool)> {
            let ppm = if self.da_auto {
                mzlab_core::peakwidth::file_ppm(idx, level)?
            } else {
                None
            };
            Ok(match ppm {
                Some(q) if mzlab_core::peakwidth::has_profile(idx, level)? => (Some(q), false),
                Some(_) => (None, true),
                None => (None, false),
            })
        };
        let (survey, product) = (window(1)?, window(2)?);
        Ok(Params {
            ppm: (survey.0, product.0),
            centroid: (survey.1, product.1),
            ..self.clone()
        })
    }

    /// Half window of the XIC at `mz`, Da: `da`, or the ppm of the file when no `da` was given and those scans are high resolution.
    pub fn half(&self, mz: f64, product: bool) -> f64 {
        self.window_ppm(product).map_or(self.da, |q| mz * q * 1e-6)
    }

    /// Whether a target is read on high-resolution centroid scans with `da` because none was given.
    pub fn centroid_da(&self, targets: &[Target]) -> bool {
        targets.iter().any(|t| {
            if t.precursor.is_some() || self.ms_level > 1 {
                self.centroid.1
            } else {
                self.centroid.0
            }
        })
    }

    /// The widest ppm window the targets are read with, for the log of the file.
    pub fn widest(&self, targets: &[Target]) -> Option<f64> {
        (targets.iter())
            .filter_map(|t| self.window_ppm(t.precursor.is_some()))
            .reduce(f64::max)
    }

    /// The ppm window of the scans read (`product`: those of a precursor); `None`: `da`.
    pub fn window_ppm(&self, product: bool) -> Option<f64> {
        let ppm = if product || self.ms_level > 1 {
            self.ppm.1
        } else {
            self.ppm.0
        };
        ppm.filter(|_| self.da_auto)
    }
}

impl Default for Params {
    fn default() -> Self {
        Params {
            da: 0.5,
            da_auto: true,
            ppm: (None, None),
            centroid: (false, false),
            min_sn: 3.0,
            min_points: 5,
            min_shape: 0.5,
            min_half: 0,
            max_fwhm: 0.0,
            max_asym: 0.0,
            offset: OffsetMode::Fixed(0.0),
            blank_pattern: String::new(),
            standards: String::new(),
            ms_level: 1,
            smooth_half: 0,
            valley_pct: 10.0,
            rt_ref: RtRef::Off,
            rt_ref_text: "off".into(),
            rt_span: 0.6,
            ions: false,
            scan_type: None,
            facts: Facts::default(),
            replicates: false,
            replicate_groups: String::new(),
        }
    }
}

pub(super) fn bad(name: &str, v: &str) -> Error {
    Error::new("err.quant.targets.param")
        .with("name", name.to_string())
        .with("value", v.to_string())
}

/// Whether `name` matches one of the globs of the comma list `patterns` (case-insensitive, `*` and `?`).
fn matches(patterns: &str, name: &str) -> bool {
    let low: Vec<char> = name.to_lowercase().chars().collect();
    (patterns.split(',').map(str::trim))
        .filter(|g| !g.is_empty())
        .any(|g| mzlab_core::glob::glob(&g.to_lowercase().chars().collect::<Vec<_>>(), &low))
}

fn text_of(v: &Value) -> String {
    match v {
        Value::Num(n) => n.to_string(),
        Value::Str(s) => s.trim().to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// The offset text: `0` or a number of Da (|D| <= 0.6), `auto`, or `auto:MZ[@RT]`.
pub fn offset_of(t: &str) -> Result<OffsetMode> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(OffsetMode::Fixed(0.0));
    }
    if t.eq_ignore_ascii_case("auto") {
        return Ok(OffsetMode::Auto);
    }
    Ok(match Spec::parse(t)? {
        Spec::Zero => OffsetMode::Fixed(0.0),
        Spec::Fixed(d) => OffsetMode::Fixed(d),
        s => OffsetMode::Ion(s),
    })
}

/// The `rt_ref` text: empty or `off`; `auto[@RT]`; or a target id, optionally `ID@RT` (RT = where the reference is expected, minutes; an id that
/// itself ends in `@` and a number cannot be named, the number is read as the RT).
pub fn rt_ref_of(t: &str, name: &str) -> Result<RtRef> {
    let t = t.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("off") {
        return Ok(RtRef::Off);
    }
    // a tail that is not a number is part of the id (`IS@b` names the row `IS@b`, or is refused when no row has it)
    let tail = t.bytes().rposition(|b| b == b'@').and_then(|i| {
        let x = t[i + 1..].trim().parse::<f64>().ok()?;
        Some((t[..i].trim(), x))
    });
    let (head, rt) = match tail {
        Some((h, x)) if x.is_finite() && x >= 0.0 => (h, Some(x)),
        Some(_) => return Err(bad(name, t)),
        None => (t, None),
    };
    if head.is_empty() {
        return Err(bad(name, t));
    }
    Ok(if head.eq_ignore_ascii_case("auto") {
        RtRef::Auto { rt }
    } else {
        RtRef::Id {
            id: head.to_string(),
            rt,
        }
    })
}

impl Params {
    /// The shape gates as the shared type (`mzlab_core::shape_gates`).
    pub fn gates(&self) -> mzlab_core::shape_gates::ShapeGates {
        mzlab_core::shape_gates::ShapeGates {
            min_half: self.min_half,
            max_fwhm: self.max_fwhm,
            max_asym: self.max_asym,
        }
    }

    /// The parameters of `params`; an absent one keeps its default, a wrong one is `err.quant.targets.param` (or the `err.mz.offset.*` of the offset).
    pub fn of(params: &[(String, Value)]) -> Result<Params> {
        let mut p = Params::default();
        for (k, v) in params {
            let t = text_of(v);
            let num = || t.parse::<f64>().ok().filter(|x| x.is_finite());
            let count = |min: f64| num().filter(|x| *x >= min && x.fract() == 0.0);
            match k.as_str() {
                // `null`, as the log writes it: automatic
                "da" if matches!(v, Value::Null) => {}
                "da" => {
                    p.da_auto = false;
                    p.da = num()
                        .filter(|x| (0.001..=5.0).contains(x))
                        .ok_or_else(|| bad(k, &t))?
                }
                "min_sn" => p.min_sn = num().filter(|x| *x >= 0.0).ok_or_else(|| bad(k, &t))?,
                "min_points" => p.min_points = count(1.0).ok_or_else(|| bad(k, &t))? as usize,
                "min_shape" => {
                    p.min_shape = num()
                        .filter(|x| (0.0..=1.0).contains(x))
                        .ok_or_else(|| bad(k, &t))?
                }
                "min_half" => p.min_half = count(0.0).ok_or_else(|| bad(k, &t))? as usize,
                "max_fwhm" => p.max_fwhm = num().filter(|x| *x >= 0.0).ok_or_else(|| bad(k, &t))?,
                "max_asym" => {
                    p.max_asym = num()
                        .filter(|x| *x == 0.0 || *x >= 1.0)
                        .ok_or_else(|| bad(k, &t))?
                }
                "offset" => p.offset = offset_of(&t)?,
                "blank_pattern" => p.blank_pattern = t,
                "standards" => p.standards = t,
                "ms_level" => {
                    p.ms_level = count(1.0)
                        .filter(|x| *x <= 10.0)
                        .ok_or_else(|| bad(k, &t))? as u8
                }
                "smooth_half" => {
                    p.smooth_half = count(0.0)
                        .filter(|x| *x <= 30.0)
                        .ok_or_else(|| bad(k, &t))? as usize
                }
                "valley" => {
                    p.valley_pct = num()
                        .filter(|x| (0.0..=100.0).contains(x))
                        .ok_or_else(|| bad(k, &t))?
                }
                "rt_ref" => {
                    p.rt_ref = rt_ref_of(&t, k)?;
                    p.rt_ref_text = t.trim().to_string();
                }
                "rt_span" => {
                    p.rt_span = num()
                        .filter(|x| (0.05..=5.0).contains(x))
                        .ok_or_else(|| bad(k, &t))?
                }
                "replicates" => {
                    p.replicates = match t.to_lowercase().as_str() {
                        "true" | "1" | "yes" => true,
                        "false" | "0" | "no" | "" => false,
                        _ => return Err(bad(k, &t)),
                    }
                }
                "replicate_groups" => p.replicate_groups = t,
                "ions" | "scan_type" | "fill_ms" | "dwell_ms" | "scan_s" | "step_da"
                | "mass_lo" | "mass_hi" => p.set_ion_key(k, &t)?,
                _ => return Err(bad(k, &t)),
            }
        }
        // a scan type or a method value says how to read the ion scale: without the opt-in it would be dropped without a word
        if !p.ions && (p.scan_type.is_some() || p.facts != Facts::default()) {
            return Err(Error::new("err.quant.targets.needsIons"));
        }
        Ok(p)
    }

    /// One key of the ion scale: the opt-in, the scan type, or a method time (0 = not given, a negative or non-numeric value is refused).
    fn set_ion_key(&mut self, k: &str, t: &str) -> Result<()> {
        match k {
            "ions" => {
                self.ions = match t.to_lowercase().as_str() {
                    "true" | "1" | "yes" => true,
                    "false" | "0" | "no" | "" => false,
                    _ => return Err(bad(k, t)),
                }
            }
            "scan_type" => {
                self.scan_type = match t {
                    "" | "auto" => None,
                    v => Some(ScanKind::parse(v).ok_or_else(|| bad(k, t))?),
                }
            }
            _ => {
                let v = t.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0);
                let v = Some(v.ok_or_else(|| bad(k, t))?).filter(|x| *x > 0.0);
                match k {
                    "fill_ms" => self.facts.fill_ms = v,
                    "dwell_ms" => self.facts.dwell_ms = v,
                    "scan_s" => self.facts.scan_s = v,
                    "step_da" => self.facts.step_da = v,
                    "mass_lo" => self.facts.mass_lo = v,
                    _ => self.facts.mass_hi = v,
                }
            }
        }
        Ok(())
    }

    /// The question of the ion scale (`quant_ions`): the scan type named and the method values, `None` without the opt-in.
    pub fn ions_ask(&self) -> Option<(Option<ScanKind>, Facts)> {
        self.ions.then_some((self.scan_type, self.facts))
    }

    /// The offset as the text the parameter takes (`0`, `0.24`, `auto`, `auto:MZ@RT`).
    pub fn offset_text(&self) -> String {
        match self.offset {
            OffsetMode::Fixed(d) => format!("{d}"),
            OffsetMode::Auto => "auto".into(),
            OffsetMode::Ion(s) => s.to_string(),
        }
    }

    /// The groups of the replicate rule as file indexes: each `;` part of `replicate_groups` takes the non-blank files its globs match; with no
    /// groups named, every non-blank file is one group. A group with no file is dropped.
    pub fn replicate_sets(&self, names: &[String], blank: &[bool]) -> Vec<Vec<usize>> {
        let open = |g: &str| -> Vec<usize> {
            (0..names.len())
                .filter(|&i| !blank[i] && (g.is_empty() || matches(g, &names[i])))
                .collect()
        };
        let parts: Vec<&str> = if self.replicate_groups.trim().is_empty() {
            vec![""]
        } else {
            self.replicate_groups.split(';').map(str::trim).collect()
        };
        parts
            .into_iter()
            .map(open)
            .filter(|v| !v.is_empty())
            .collect()
    }

    /// Whether `name` is a blank: it matches one of the globs of `blank_pattern` (case-insensitive, `*` and `?`).
    pub fn is_blank(&self, name: &str) -> bool {
        matches(&self.blank_pattern, name)
    }

    /// Whether `name` is a standard: it matches one of the globs of `standards`.
    pub fn is_standard(&self, name: &str) -> bool {
        matches(&self.standards, name)
    }
}

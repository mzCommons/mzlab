//! The chromatography of a run, as far as the order of elution by polarity needs it: the phase (reversed, HILIC, other, unknown), the column text and the gradient,
//! and the side of the parent a shift of retention time means. In reversed phase a later product is less polar; in HILIC it is more polar; with another
//! mechanism or an unknown one the retention time says nothing about polarity, so no product is judged by it. Evidence only: nothing is dropped or scored here.

use crate::hypo::Dir;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, Obj};

/// How the column separates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Reversed,
    /// HILIC and normal phase: the polar compound is kept longer.
    Hilic,
    /// Ion exchange, mixed mode, graphitic carbon, chiral, size, SFC or GC: no order by polarity.
    Other,
    Unknown,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Reversed => "reversed",
            Phase::Hilic => "hilic",
            Phase::Other => "other",
            Phase::Unknown => "unknown",
        }
    }

    /// `reversed`, `hilic`, `other` or `unknown` (any case); `None` for `auto`, empty or anything else.
    pub fn parse(s: &str) -> Option<Phase> {
        match s.trim().to_ascii_lowercase().as_str() {
            "reversed" => Some(Phase::Reversed),
            "hilic" => Some(Phase::Hilic),
            "other" => Some(Phase::Other),
            "unknown" => Some(Phase::Unknown),
            _ => None,
        }
    }

    /// Does a later or earlier product mean a less or more polar one?
    pub fn orders_by_polarity(self) -> bool {
        matches!(self, Phase::Reversed | Phase::Hilic)
    }

    /// The polarity a shift of RT from the parent points to: free within `margin` and whenever the phase does not order by polarity.
    pub fn side(self, shift: f64, margin: f64) -> Dir {
        match self {
            Phase::Reversed => Dir::from_delta_logp(shift, margin),
            Phase::Hilic => Dir::from_delta_logp(-shift, margin),
            _ => Dir::Free,
        }
    }
}

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

/// Whole-word match of a short token (`rp`, `iex`) in a text split at anything that is not a letter or a digit.
fn word(t: &str, w: &str) -> bool {
    t.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|x| x == w)
}

/// The phase a column text names (`ACQUITY BEH C18`, `ZIC-HILIC`), `None` when it names none the program knows. Mixed mode, ion exchange, graphitic carbon,
/// chiral, size exclusion and GC phases are `Other`; an explicit HILIC beats a bonded-phase word; amide, silica, diol and amino count as HILIC only without
/// a reversed-phase word (`C18-Amide` is reversed).
pub fn classify_column(column: &str) -> Option<Phase> {
    let t = column.to_ascii_lowercase();
    let reversed = has(
        &t,
        &[
            "c18",
            "c-18",
            "c8",
            "c-8",
            "c4",
            "c30",
            "c1 ",
            "octadecyl",
            "octyl",
            "phenyl",
            "pfp",
            "pentafluoro",
            "hss t3",
            "reverse",
            "rp-",
            "polar-rp",
            "polar rp",
        ],
    ) || word(&t, "rp")
        || word(&t, "rplc")
        || word(&t, "t3");
    let other = has(
        &t,
        &[
            "ion exchange",
            "ion-exchange",
            "mixed-mode",
            "mixed mode",
            "hypercarb",
            "graphit",
            "chiral",
            "size exclusion",
            "cyclodextrin",
            "db-5",
            "hp-5",
            "rtx-",
        ],
    ) || ["sfc", "iex", "sax", "scx", "wax", "wcx", "sec", "gc"]
        .iter()
        .any(|w| word(&t, w));
    if other {
        return Some(Phase::Other);
    }
    if has(&t, &["hilic", "zic-"]) || word(&t, "zic") {
        return Some(Phase::Hilic);
    }
    if reversed {
        return Some(Phase::Reversed);
    }
    if has(
        &t,
        &[
            "amide",
            "silica",
            "diol",
            "amino",
            "nh2",
            "normal phase",
            "normal-phase",
        ],
    ) {
        return Some(Phase::Hilic);
    }
    None
}

/// A gradient as `t:%B;t:%B;...` (minutes, not going back; percent of the organic channel); `None` unless two or more pairs read and do not go back in time.
pub fn parse_gradient(s: &str) -> Option<Vec<(f64, f64)>> {
    let pts: Option<Vec<(f64, f64)>> = s
        .split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let (a, b) = p.split_once(':')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        })
        .collect();
    pts.filter(|p| p.len() >= 2 && p.windows(2).all(|w| w[0].0 <= w[1].0))
}

/// Points of %B the organic channel must move for a gradient to count as rising or falling.
const SPAN: f64 = 20.0;

/// How the organic fraction goes from the start to the highest or lowest point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Rising,
    Falling,
    Flat,
}

impl Trend {
    fn name(self) -> &'static str {
        match self {
            Trend::Rising => "rising",
            Trend::Falling => "falling",
            Trend::Flat => "flat",
        }
    }
}

/// The start and the trend of a gradient.
fn trend_of(g: &[(f64, f64)]) -> (f64, Trend) {
    let start = g[0].1;
    let hi = g.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let lo = g.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let t = if hi - start >= SPAN && hi - start >= start - lo {
        Trend::Rising
    } else if start - lo >= SPAN {
        Trend::Falling
    } else {
        Trend::Flat
    };
    (start, t)
}

/// Where the phase came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The user set it.
    Set,
    /// The column text names it.
    Column,
    /// Only the gradient points to it.
    Gradient,
    /// Nothing says, so the phase is unknown and the RT judges no product; the report says so.
    Unsaid,
}

/// The chromatography the retention times were measured on, with what was read to decide it and the notes that follow from a mismatch.
#[derive(Clone, Debug)]
pub struct Lc {
    pub phase: Phase,
    pub source: Source,
    pub column: String,
    pub gradient: Option<Vec<(f64, f64)>>,
    pub notes: Vec<&'static str>,
}

impl Lc {
    /// `phase` is `auto` or a name of `Phase`; `column` and `gradient` may be empty. With `auto` the column decides, then the gradient (rising = reversed,
    /// falling = HILIC), else the phase is unknown and the RT judges nothing. Notes (never errors): the column and the phase set disagree, the gradient does not fit the phase,
    /// the gradient could not be read.
    pub fn resolve(phase: &str, column: &str, gradient: &str) -> Lc {
        let column = column.trim().to_string();
        let g = parse_gradient(gradient);
        let mut notes = Vec::new();
        if !gradient.trim().is_empty() && g.is_none() {
            notes.push("gradient_unreadable");
        }
        let named = classify_column(&column);
        let tr = g.as_deref().map(trend_of);
        let (phase_v, source) = if let Some(p) = Phase::parse(phase) {
            if named.is_some_and(|c| c != p) {
                notes.push("column_says_other_phase");
            }
            (p, Source::Set)
        } else if let Some(c) = named {
            (c, Source::Column)
        } else {
            match tr {
                Some((_, Trend::Rising)) => (Phase::Reversed, Source::Gradient),
                Some((_, Trend::Falling)) => (Phase::Hilic, Source::Gradient),
                _ => (Phase::Unknown, Source::Unsaid),
            }
        };
        if let Some((start, t)) = tr {
            match (phase_v, t) {
                (Phase::Reversed, Trend::Falling) => notes.push("gradient_falls_for_reversed"),
                (Phase::Hilic, Trend::Rising) => notes.push("gradient_rises_for_hilic"),
                (Phase::Hilic, _) if start < 60.0 => notes.push("hilic_starts_low_in_organic"),
                (Phase::Reversed, _) if start > 70.0 => {
                    notes.push("reversed_starts_high_in_organic")
                }
                _ => {}
            }
        }
        Lc {
            phase: phase_v,
            source,
            column,
            gradient: g,
            notes,
        }
    }

    /// The block `lc` of `pillars/1`.
    pub fn json(&self) -> Value {
        let src = match self.source {
            Source::Set => "set",
            Source::Column => "column",
            Source::Gradient => "gradient",
            Source::Unsaid => "unsaid",
        };
        let g = self.gradient.as_deref().map(|g| {
            let (start, t) = trend_of(g);
            Obj::new()
                .n("start_b", start)
                .n("end_b", g[g.len() - 1].1)
                .put("trend", text(t.name()))
                .done()
        });
        Obj::new()
            .put("phase", text(self.phase.name()))
            .put("source", text(src))
            .put(
                "column",
                if self.column.is_empty() {
                    Value::Null
                } else {
                    text(&self.column)
                },
            )
            .put(
                "column_class",
                classify_column(&self.column).map_or(Value::Null, |p| text(p.name())),
            )
            .put("gradient", g.unwrap_or(Value::Null))
            .put(
                "notes",
                Value::Arr(self.notes.iter().map(|n| text(n)).collect()),
            )
            .done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_text_names_its_phase() {
        assert_eq!(
            classify_column("ACQUITY UPLC BEH C18 2.1x100"),
            Some(Phase::Reversed)
        );
        assert_eq!(classify_column("Kinetex Biphenyl"), Some(Phase::Reversed));
        assert_eq!(classify_column("HSS T3"), Some(Phase::Reversed));
        assert_eq!(classify_column("ZIC-HILIC 150x2.1"), Some(Phase::Hilic));
        assert_eq!(classify_column("BEH Amide"), Some(Phase::Hilic));
        assert_eq!(classify_column("ACE C18-Amide"), Some(Phase::Reversed));
        assert_eq!(classify_column("Hypercarb"), Some(Phase::Other));
        assert_eq!(classify_column("Oasis mixed-mode WCX"), Some(Phase::Other));
        assert_eq!(classify_column("my column"), None);
        assert_eq!(classify_column(""), None);
    }

    /// The column texts a Waters column manager reports, and a comment typed at the sampler, as the files write them.
    #[test]
    fn the_column_types_of_a_waters_inlet_name_their_phase() {
        let phase = |t: &str| classify_column(t);
        assert_eq!(
            phase("ACQUITY UPLC\u{ae} BEH Amide 1.7\u{b5}m Column"),
            Some(Phase::Hilic)
        );
        assert_eq!(
            phase("ACQUITY UPLC\u{ae} CSH\u{2122} C18 1.7\u{b5}m"),
            Some(Phase::Reversed)
        );
        assert_eq!(
            phase("ACQUITY UPLC\u{ae} Protein BEH C4 Column"),
            Some(Phase::Reversed)
        );
        assert_eq!(phase("ACQUITY BEH C18 2.1 x 50mm"), Some(Phase::Reversed));
        // a name that says nothing keeps Auto from deciding
        assert_eq!(phase("column 2"), None);
    }

    #[test]
    fn the_same_shift_points_to_opposite_sides_in_reversed_and_hilic() {
        assert_eq!(Phase::Reversed.side(1.0, 0.2), Dir::LessPolar);
        assert_eq!(Phase::Hilic.side(1.0, 0.2), Dir::MorePolar);
        assert_eq!(Phase::Hilic.side(-1.0, 0.2), Dir::LessPolar);
        assert_eq!(Phase::Reversed.side(0.1, 0.2), Dir::Free);
        assert_eq!(Phase::Other.side(3.0, 0.2), Dir::Free);
        assert_eq!(Phase::Unknown.side(-3.0, 0.2), Dir::Free);
    }

    #[test]
    fn the_phase_comes_from_what_was_set_then_the_column_then_the_gradient() {
        let up = "0:5;10:95";
        let down = "0:95;10:50";
        assert_eq!(Lc::resolve("hilic", "C18", up).phase, Phase::Hilic);
        assert!(Lc::resolve("hilic", "C18", "")
            .notes
            .contains(&"column_says_other_phase"));
        let c = Lc::resolve("auto", "BEH Amide", up);
        assert_eq!((c.phase, c.source), (Phase::Hilic, Source::Column));
        assert!(c.notes.contains(&"gradient_rises_for_hilic"));
        let g = Lc::resolve("auto", "", down);
        assert_eq!((g.phase, g.source), (Phase::Hilic, Source::Gradient));
        let g = Lc::resolve("", "", up);
        assert_eq!((g.phase, g.source), (Phase::Reversed, Source::Gradient));
        let a = Lc::resolve("auto", "", "");
        assert_eq!((a.phase, a.source), (Phase::Unknown, Source::Unsaid));
        assert!(Lc::resolve("auto", "C18", down)
            .notes
            .contains(&"gradient_falls_for_reversed"));
        assert!(Lc::resolve("auto", "HILIC", "0:40;10:90")
            .notes
            .contains(&"gradient_rises_for_hilic"));
        assert!(Lc::resolve("auto", "", "0:5;x")
            .notes
            .contains(&"gradient_unreadable"));
    }

    #[test]
    fn a_gradient_needs_two_pairs_in_time_order() {
        assert_eq!(
            parse_gradient("0:5;10:95"),
            Some(vec![(0.0, 5.0), (10.0, 95.0)])
        );
        assert_eq!(parse_gradient("0:5"), None);
        assert_eq!(parse_gradient("10:5;0:95"), None);
        assert!(
            parse_gradient("0:5;5:5;5:95;10:95").is_some(),
            "a step has two points at one time"
        );
    }
}

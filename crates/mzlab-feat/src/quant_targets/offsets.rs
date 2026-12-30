//! The m/z offset of each polarity group of a file for `quant.targets`: a fixed number of Da, the `auto:MZ[@RT]` spec, or `auto` measured on the first
//! standard/parent row of the polarity (else of none), measured before the sweep takes the index.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::round;
use mzlab_core::mzcal::{Offset, Spec};

use super::params::{OffsetMode, Params};
use super::targets::{Role, Target};

/// The offset in force for one polarity group of one file.
pub(crate) struct GroupOffset {
    pub polarity: Option<i8>,
    pub offset: Offset,
    /// The reference row it was measured on (`offset = auto`).
    pub reference: Option<String>,
}

/// The polarity groups of the targets in first-seen order.
pub(super) fn groups(targets: &[Target]) -> Vec<Option<i8>> {
    let mut g: Vec<Option<i8>> = Vec::new();
    for t in targets {
        if !g.contains(&t.polarity) {
            g.push(t.polarity);
        }
    }
    g
}

/// The reference row `offset = auto` measures a group on: the first of that polarity, else the first without one.
pub(super) fn reference(targets: &[Target], pol: Option<i8>) -> Option<&Target> {
    // a product ion is not in the survey scans, where the offset is measured
    let refs = || (targets.iter()).filter(|t| t.role == Role::Reference && t.precursor.is_none());
    refs()
        .find(|t| t.polarity == pol)
        .or_else(|| refs().find(|t| t.polarity.is_none()))
}

/// `groups` as one file reads them: with `both` (its scans change polarity in turns) the targets that name none are read in each polarity.
pub(super) fn groups_in(targets: &[Target], both: bool) -> Vec<Option<i8>> {
    let mut g = groups(targets);
    if both {
        g.retain(Option::is_some);
        for p in [Some(1), Some(-1)] {
            if !g.contains(&p) {
                g.push(p);
            }
        }
    }
    g
}

/// The offset of each polarity group of one file, measured before the sweep takes the index.
pub(super) fn offsets<R: ReadAt>(
    idx: &mut Index<R>,
    targets: &[Target],
    groups: Vec<Option<i8>>,
    p: &Params,
) -> Result<Vec<GroupOffset>> {
    let mut out = Vec::new();
    for pol in groups {
        let (offset, reference) = match p.offset {
            OffsetMode::Fixed(da) => (Offset::fixed(da), None),
            OffsetMode::Ion(s) => (s.resolve(idx, pol)?, None),
            OffsetMode::Auto => match reference(targets, pol) {
                None => (Offset::default(), None),
                Some(r) => {
                    let s = Spec::Auto {
                        mz: r.mz,
                        rt: Some(round((r.rt_min + r.rt_max) / 2.0, 4)),
                    };
                    (s.resolve(idx, pol)?, Some(r.id.clone()))
                }
            },
        };
        out.push(GroupOffset {
            polarity: pol,
            offset,
            reference,
        });
    }
    Ok(out)
}

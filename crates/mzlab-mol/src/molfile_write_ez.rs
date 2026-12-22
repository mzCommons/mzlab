//! The "either" mark of a double bond the record leaves open, for the molfile writer: which bonds get it and the rule that decides whether
//! cis and trans mean anything at all on that bond.

use crate::model::{Mol, Stereo};
use crate::molfile::{Draft, Wedge};
use crate::molfile_stereo::double_bonds;
use crate::molfile_write::OutBond;

/// "Either" on a double bond the record leaves open: the reader would read cis or trans back from the drawing, so a text that never said
/// which one would gain an answer. Left alone: a bond with a stereo element of its own, one the reader itself leaves out (a ring of up to
/// seven atoms, an end without a substituent), an aromatic one and one with two of a kind on an end.
pub(crate) fn mark_open_doubles(
    m: &Mol,
    draft: &Draft,
    adj: &[Vec<(usize, usize)>],
    varb: &[bool],
    out: &mut [OutBond],
) {
    let stated = |a: usize, b: usize| {
        m.stereo.iter().any(|s| match s {
            Stereo::Db { a: x, b: y, .. } => {
                (*x as usize).min(*y as usize) == a.min(b)
                    && (*x as usize).max(*y as usize) == a.max(b)
            }
            Stereo::Tetra { .. } => false,
        })
    };
    let read_back: Vec<(usize, usize)> = double_bonds(draft)
        .iter()
        .filter_map(|s| match s {
            Stereo::Db { a, b, .. } => Some((*a as usize, *b as usize)),
            Stereo::Tetra { .. } => None,
        })
        .collect();
    let open: Vec<usize> = (0..out.len())
        .filter(|&i| {
            out[i].o == 2
                && out[i].mark == Wedge::None
                && !varb[i]
                && !stated(out[i].a, out[i].b)
                && read_back.contains(&(out[i].a.min(out[i].b), out[i].a.max(out[i].b)))
        })
        .collect();
    if open.is_empty() {
        return;
    }
    let arom = m.aromatic_bonds();
    let classes = m.constitution_classes();
    for i in open {
        if arom.get(i) == Some(&true) || !open_ends(adj, &classes, out[i].a, out[i].b) {
            continue;
        }
        out[i].mark = Wedge::Either;
    }
}

/// Whether both ends of the bond carry a substituent and no end carries two of a kind: the condition for cis/trans to mean anything.
fn open_ends(adj: &[Vec<(usize, usize)>], classes: &[usize], a: usize, b: usize) -> bool {
    [(a, b), (b, a)].iter().all(|&(x, skip)| {
        let near: Vec<usize> = adj[x]
            .iter()
            .map(|&(n, _)| n)
            .filter(|&n| n != skip)
            .collect();
        match near.as_slice() {
            [_] => true,
            [p, q] => classes.get(*p) != classes.get(*q),
            _ => false,
        }
    })
}

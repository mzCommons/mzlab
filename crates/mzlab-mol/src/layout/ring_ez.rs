//! Cis/trans of the double bonds inside a large ring. A ring drawn as a plain polygon turns the same way at every atom, so every ring
//! double bond comes out cis; a macrolide written with trans bonds would be drawn as another isomer. The repair reflects a short arc of
//! the ring across the chord between the two atoms that hold it: every bond length and the closure of the ring survive, and the turn at
//! each end of the arc changes side, so the bonds there swap cis for trans. Greedy and in ascending index order, so it is deterministic.

use super::clean::{ez_wrong, penalty};
use super::trig::*;
use super::G;

type Pos = Vec<Option<V>>;

/// Longest arc the repair reflects. A trans bond needs the turns at its ends to go opposite ways, which a short arc already gives; a long
/// one would fold the ring over itself and cost a search square in the size of the ring.
const MAX_ARC: usize = 6;

/// Reflects arcs of every ring of eight atoms or more while that leaves fewer defined double bonds drawn the wrong way.
pub fn fix_ring_ez(g: &mut G) {
    for ri in 0..g.rings.len() {
        if g.rings[ri].len() < 8 {
            continue;
        }
        for _ in 0..g.rings[ri].len() {
            let wrong = ez_wrong(g, &g.pos);
            if wrong.is_empty() || g.work.get() > super::clean::WORK_BUDGET {
                break;
            }
            match best_arc(g, ri, wrong.len()) {
                Some(p) => g.pos = p,
                None => break,
            }
        }
    }
}

/// The reflected layout that leaves the fewest wrong double bonds (ties: the lowest overlap penalty, then the shortest arc), or nothing
/// when no arc of this ring improves on `wrong`.
fn best_arc(g: &mut G, ri: usize, wrong: usize) -> Option<Pos> {
    let r = g.rings[ri].clone();
    let n = r.len();
    let mut best: Option<(usize, f64, Pos)> = None;
    for i in 0..n {
        let (x, y) = (r[i], r[(i + 1) % n]);
        // the arc starts at a bond drawn the wrong way: the turn at `x` is what the reflection changes
        if !wrong_db(g, x, y) {
            continue;
        }
        for len in 1..=MAX_ARC.min(n - 2) {
            let far = r[(i + 1 + len) % n];
            let (Some(pa), Some(pb)) = (g.pos[x], g.pos[far]) else {
                continue;
            };
            let arc: Vec<usize> = (1..=len).map(|k| r[(i + k) % n]).collect();
            let Some(mask) = behind(g, &arc, &r) else {
                continue;
            };
            let mut trial = g.pos.clone();
            for (a, m) in mask.iter().enumerate() {
                if *m && let Some(p) = trial[a] {
                    trial[a] = Some(reflect(p, pa, pb));
                }
            }
            let left = ez_wrong(g, &trial).len();
            if left >= wrong {
                continue;
            }
            let pen = penalty(g, &trial, &mask);
            if best.as_ref().is_none_or(|b| (left, pen) < (b.0, b.1)) {
                best = Some((left, pen, trial));
            }
        }
    }
    best.map(|b| b.2)
}

/// Whether the bond is a defined double bond drawn with the wrong cis/trans.
fn wrong_db(g: &G, x: usize, y: usize) -> bool {
    ez_wrong(g, &g.pos).into_iter().any(|k| {
        let d = &g.dbs[k];
        (d.a == x && d.b == y) || (d.a == y && d.b == x)
    })
}

/// The atoms the arc carries with it: the arc itself and everything hanging off it, never through another atom of the ring. Nothing when
/// a frozen atom or an atom without a position would have to move.
fn behind(g: &G, arc: &[usize], ring: &[usize]) -> Option<Vec<bool>> {
    let mut mask = vec![false; g.n];
    let mut stack = Vec::new();
    for &a in arc {
        mask[a] = true;
        stack.push(a);
    }
    while let Some(x) = stack.pop() {
        if g.frozen[x] || g.pos[x].is_none() {
            return None;
        }
        for &y in &g.adj[x] {
            if mask[y] || ring.contains(&y) {
                continue;
            }
            mask[y] = true;
            stack.push(y);
        }
    }
    Some(mask)
}

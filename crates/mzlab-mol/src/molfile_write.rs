//! `mol/1` into a molfile: V2000, or V3000 when the record has more than 999 atoms or bonds or enhanced-stereo groups. Written so that
//! `Mol::from_molfile` reads the same record back: hydrogens through the valence field where the reader's rule would give another count,
//! tetrahedral centres as one wedge chosen with the reader's own parity rule, `unknown` centres and double bonds as "either" marks. Stereo
//! needs the 2D coordinate layer; without coordinates every atom sits at the origin and only the constitution travels.

use crate::model::{Mol, Parity, Status, Stereo};
use crate::molfile::{Draft, DraftAtom, DraftBond, Wedge};
use crate::molfile_stereo::{adjacency, parity};
use crate::molfile_write_var::endpts_line;
use crate::valence::shortfall;

/// Elements whose hydrogens the reader computes (the others get none, whatever the file says).
const ORGANIC: &[&str] = &[
    "B", "C", "N", "O", "P", "S", "F", "Cl", "Br", "I", "Si", "As", "Se",
];
/// V2000 counts are three digits.
const V2000_MAX: usize = 999;
/// V3000 lines are at most 80 characters; longer ones continue with `-`.
const V3000_WIDTH: usize = 80;

/// One bond as it is written: the atom it starts from first (a wedge belongs to that atom), order 1-3 and the stereo mark.
pub(crate) struct OutBond {
    pub a: usize,
    pub b: usize,
    pub o: u8,
    pub mark: Wedge,
}

impl Mol {
    /// The molfile of the record, `title` on its first line (cut at the first line break, at most 80 bytes).
    pub fn to_molfile(&self, title: &str) -> String {
        let mut title = title.lines().next().unwrap_or("");
        let mut cut = title.len().min(80);
        while !title.is_char_boundary(cut) {
            cut -= 1;
        }
        title = &title[..cut];
        let xyz = self.xyz();
        let bonds = self.out_bonds(&xyz);
        let valence = self.valences();
        let dim = if self.coords.as_ref().is_some_and(|c| c.dim == 3) {
            "3D"
        } else {
            "2D"
        };
        let mut s = format!("{title}\n  mzLab             {dim}\n\n");
        if self.atoms.len() > V2000_MAX
            || bonds.len() > V2000_MAX
            || !self.groups.is_empty()
            || !self.variable.is_empty()
        {
            self.v3000(&mut s, &xyz, &bonds, &valence);
        } else {
            self.v2000(&mut s, &xyz, &bonds, &valence);
        }
        s.push_str("M  END\n");
        s
    }

    /// The bonds as `to_molfile` writes them: begin atom (a wedge belongs to it), end atom, order and the stereo mark (0 none, 1 wedge up,
    /// -1 hash down, 2 either), in the order of `self.bonds`.
    pub fn written_bonds(&self) -> Vec<(u32, u32, u8, i8)> {
        let marks = self.out_bonds(&self.xyz());
        marks
            .iter()
            .map(|b| {
                let m = match b.mark {
                    Wedge::Up => 1,
                    Wedge::Down => -1,
                    Wedge::Either => 2,
                    Wedge::None => 0,
                };
                (b.a as u32, b.b as u32, b.o, m)
            })
            .collect()
    }

    /// x, y, z of every atom (zeros without a coordinate layer).
    fn xyz(&self) -> Vec<[f64; 3]> {
        let mut out = vec![[0.0; 3]; self.atoms.len()];
        if let Some(c) = &self.coords {
            for (o, r) in out.iter_mut().zip(&c.xy) {
                let n = r.len().min(3);
                o[..n].copy_from_slice(&r[..n]);
            }
        }
        out
    }

    /// The valence to write per atom: `Some(total)` when the reader's default would give another hydrogen count, `Some(0)` for none at all.
    fn valences(&self) -> Vec<Option<u32>> {
        let mut sum = vec![0u32; self.atoms.len()];
        for b in &self.bonds {
            sum[b.a as usize] += u32::from(b.o);
            sum[b.b as usize] += u32::from(b.o);
        }
        let mut out = vec![None; self.atoms.len()];
        for (i, a) in self.atoms.iter().enumerate() {
            let s = sum[i];
            let default = shortfall(&a.el, i32::from(a.chg), s).saturating_sub(u32::from(a.rad));
            if ORGANIC.contains(&a.el.as_str()) && default != u32::from(a.h) {
                out[i] = Some(s + u32::from(a.h));
            }
        }
        out
    }

    /// The bonds with their marks: one wedge per defined centre, a wavy bond per `unknown` centre, "either" on `unknown` double bonds.
    fn out_bonds(&self, xyz: &[[f64; 3]]) -> Vec<OutBond> {
        let mut out = Vec::with_capacity(self.bonds.len());
        for b in &self.bonds {
            out.push(OutBond {
                a: b.a as usize,
                b: b.b as usize,
                o: b.o,
                mark: Wedge::None,
            });
        }
        // the bond a variable attachment is written on carries no stereo mark
        let varb: Vec<bool> = out
            .iter()
            .map(|b| self.variable_of_bond(b.a, b.b).is_some())
            .collect();
        let draft = self.draft(xyz, &out);
        let adj = adjacency(&draft);
        let mut centres = Vec::new();
        for s in &self.stereo {
            if let Stereo::Tetra { c, .. } = s {
                centres.push(*c as usize);
            }
        }
        for s in &self.stereo {
            match s {
                Stereo::Tetra {
                    c,
                    par: Some(p),
                    status: Status::Defined,
                    ..
                } => {
                    let c = *c as usize;
                    if let Some((n, bi, w)) = wedge_for(&draft, &adj, &out, &centres, &varb, c, *p)
                    {
                        out[bi] = OutBond {
                            a: c,
                            b: n,
                            o: 1,
                            mark: w,
                        };
                    }
                }
                Stereo::Tetra {
                    c,
                    status: Status::Unknown,
                    ..
                } => {
                    let c = *c as usize;
                    if let Some(&(n, bi)) = adj[c].iter().find(|&&(_, bi)| {
                        out[bi].o == 1 && out[bi].mark == Wedge::None && !varb[bi]
                    }) {
                        out[bi] = OutBond {
                            a: c,
                            b: n,
                            o: 1,
                            mark: Wedge::Either,
                        };
                    }
                }
                Stereo::Db {
                    a,
                    b,
                    status: Status::Unknown,
                    ..
                } => {
                    if let Some(x) = out
                        .iter_mut()
                        .find(|x| x.a.min(x.b) == *a as usize && x.a.max(x.b) == *b as usize)
                    {
                        x.mark = Wedge::Either;
                    }
                }
                _ => {}
            }
        }
        crate::molfile_write_ez::mark_open_doubles(self, &draft, &adj, &varb, &mut out);
        out
    }

    /// The draft the reader would build from these coordinates and bonds, for its parity rule.
    fn draft(&self, xyz: &[[f64; 3]], bonds: &[OutBond]) -> Draft {
        let mut d = Draft {
            atoms: Vec::new(),
            bonds: Vec::new(),
            collections: Vec::new(),
            stated_h: Vec::new(),
            variable: Vec::new(),
        };
        for (i, a) in self.atoms.iter().enumerate() {
            d.atoms.push(DraftAtom {
                el: a.el.clone(),
                iso: a.iso,
                chg: a.chg,
                rad: a.rad,
                xyz: xyz[i],
                valence: None,
                query: false,
            });
        }
        for b in bonds {
            d.bonds.push(DraftBond {
                a: b.a,
                b: b.b,
                order: b.o,
                wedge: b.mark,
                arom: false,
                query: 0,
                multi_wedge: false,
            });
        }
        d
    }

    fn v2000(&self, s: &mut String, xyz: &[[f64; 3]], bonds: &[OutBond], valence: &[Option<u32>]) {
        let chiral = u8::from(self.stereo.iter().any(|x| {
            matches!(
                x,
                Stereo::Tetra {
                    status: Status::Defined,
                    ..
                }
            )
        }));
        s.push_str(&format!(
            "{:>3}{:>3}  0  0{chiral:>3}  0  0  0  0  0999 V2000\n",
            self.atoms.len(),
            bonds.len()
        ));
        for (i, a) in self.atoms.iter().enumerate() {
            let (p, v) = (
                xyz[i],
                valence[i].map_or(0, |v| if v == 0 { 15 } else { v }),
            );
            s.push_str(&format!(
                "{:>10}{:>10}{:>10} {:<3} 0  0  0  0  0{v:>3}  0  0  0  0  0  0\n",
                fixed(p[0], 4),
                fixed(p[1], 4),
                fixed(p[2], 4),
                a.el
            ));
        }
        for b in bonds {
            let mark = match (b.mark, b.o) {
                (Wedge::Up, _) => 1,
                (Wedge::Down, _) => 6,
                (Wedge::Either, 1) => 4,
                (Wedge::Either, _) => 3,
                (Wedge::None, _) => 0,
            };
            s.push_str(&format!(
                "{:>3}{:>3}{:>3}{mark:>3}  0  0  0\n",
                b.a + 1,
                b.b + 1,
                b.o
            ));
        }
        let prop = |s: &mut String, tag: &str, v: Vec<(u32, i32)>| {
            for chunk in v.chunks(8) {
                s.push_str(&format!("M  {tag}{:>3}", chunk.len()));
                for (a, x) in chunk {
                    s.push_str(&format!(" {:>3} {x:>3}", a + 1));
                }
                s.push('\n');
            }
        };
        let per = |f: &dyn Fn(&crate::model::Atom) -> i32| -> Vec<(u32, i32)> {
            let mut v = Vec::new();
            for (i, a) in self.atoms.iter().enumerate() {
                if f(a) != 0 {
                    v.push((i as u32, f(a)));
                }
            }
            v
        };
        prop(s, "CHG", per(&|a| i32::from(a.chg)));
        prop(s, "ISO", per(&|a| i32::from(a.iso)));
        prop(s, "RAD", per(&|a| radical_code(a.rad)));
    }

    fn v3000(&self, s: &mut String, xyz: &[[f64; 3]], bonds: &[OutBond], valence: &[Option<u32>]) {
        s.push_str("  0  0  0     0  0            999 V3000\n");
        let mut v = |line: String| v30(s, &line);
        v("BEGIN CTAB".into());
        // stars are numbered in the order of the bonds that carry them, so a second write gives the same bytes
        let order: Vec<usize> = bonds
            .iter()
            .filter_map(|b| self.variable_of_bond(b.a, b.b).map(|(k, _)| k))
            .collect();
        let stars = self.star_positions(xyz, &order);
        v(format!(
            "COUNTS {} {} 0 0 0",
            self.atoms.len() + stars.len(),
            bonds.len()
        ));
        v("BEGIN ATOM".into());
        for (i, a) in self.atoms.iter().enumerate() {
            let (p, val) = (xyz[i], &valence[i]);
            let (x, y, z) = (fixed(p[0], 6), fixed(p[1], 6), fixed(p[2], 6));
            let mut l = format!("{} {} {x} {y} {z} 0", i + 1, a.el);
            if a.chg != 0 {
                l += &format!(" CHG={}", i32::from(a.chg));
            }
            if radical_code(a.rad) != 0 {
                l += &format!(" RAD={}", radical_code(a.rad));
            }
            if a.iso != 0 {
                l += &format!(" MASS={}", u32::from(a.iso));
            }
            if let Some(n) = val {
                l += &format!(" VAL={}", if *n == 0 { -1 } else { *n as i32 });
            }
            v(l);
        }
        for (k, p) in stars.iter().enumerate() {
            let (x, y, z) = (fixed(p[0], 6), fixed(p[1], 6), fixed(p[2], 6));
            v(format!("{} * {x} {y} {z} 0", self.atoms.len() + k + 1));
        }
        v("END ATOM".into());
        if !bonds.is_empty() {
            v("BEGIN BOND".into());
            let mut nth = 0;
            for (i, b) in bonds.iter().enumerate() {
                let cfg = match b.mark {
                    Wedge::Up => " CFG=1",
                    Wedge::Down => " CFG=3",
                    Wedge::Either => " CFG=2",
                    Wedge::None => "",
                };
                if let Some((_, var)) = self.variable_of_bond(b.a, b.b) {
                    nth += 1;
                    v(format!(
                        "{} {}",
                        i + 1,
                        endpts_line(b.o, self.atoms.len() + nth, var)
                    ));
                    continue;
                }
                v(format!("{} {} {} {}{cfg}", i + 1, b.o, b.a + 1, b.b + 1));
            }
            v("END BOND".into());
        }
        for l in self.collection_lines() {
            v(l);
        }
        v("END CTAB".into());
    }

    /// The `COLLECTION` block of the enhanced-stereo groups (nothing without groups).
    fn collection_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.groups.is_empty() {
            return out;
        }
        out.push("BEGIN COLLECTION".to_string());
        let (mut rac, mut rel) = (0, 0);
        for g in &self.groups {
            let name = match g.kind {
                crate::model::GroupKind::Abs => "STEABS".to_string(),
                crate::model::GroupKind::And => {
                    rac += 1;
                    format!("STERAC{rac}")
                }
                crate::model::GroupKind::Or => {
                    rel += 1;
                    format!("STEREL{rel}")
                }
            };
            let mut l = format!("MDLV30/{name} ATOMS=({}", g.atoms.len());
            for a in &g.atoms {
                l += &format!(" {}", a + 1);
            }
            out.push(l + ")");
        }
        out.push("END COLLECTION".to_string());
        out
    }
}

/// The wedge that gives centre `c` its parity `par` under the reader's rule: `(neighbour, bond, mark)` on a free single bond, preferring
/// neighbours that are not centres themselves and have few bonds.
fn wedge_for(
    draft: &Draft,
    adj: &[Vec<(usize, usize)>],
    out: &[OutBond],
    centres: &[usize],
    keep: &[bool],
    c: usize,
    par: Parity,
) -> Option<(usize, usize, Wedge)> {
    let mut cands = Vec::new();
    for &(n, bi) in &adj[c] {
        if out[bi].o == 1 && out[bi].mark == Wedge::None && !keep[bi] {
            cands.push((n, bi));
        }
    }
    // insertion sort: few candidates, and a generic sort costs the `.wasm` more than this loop
    let key = |&(n, _): &(usize, usize)| {
        let stem = on_stem(draft, c, &adj[c], n);
        (stem, centres.contains(&n), adj[n].len(), n)
    };
    for i in 1..cands.len() {
        let mut j = i;
        while j > 0 && key(&cands[j - 1]) > key(&cands[j]) {
            cands.swap(j - 1, j);
            j -= 1;
        }
    }
    for (n, bi) in cands {
        for w in [Wedge::Up, Wedge::Down] {
            if parity(draft, c, &adj[c], &[(n, w)]) == Some(par) {
                return Some((n, bi, w));
            }
        }
    }
    None
}

/// Whether the other two of three neighbours of `c` lie on one straight line with it: a wedge to `n` would then sit on the stem of a
/// "T", where the sign hangs on the last decimal and programs disagree, so it is the last choice.
fn on_stem(draft: &Draft, c: usize, nbrs: &[(usize, usize)], n: usize) -> bool {
    if nbrs.len() != 3 {
        return false;
    }
    let at = draft.atoms[c].xyz;
    let mut d = [[0.0; 2]; 2];
    for (k, &(x, _)) in nbrs.iter().filter(|&&(x, _)| x != n).take(2).enumerate() {
        let p = draft.atoms[x].xyz;
        d[k] = [p[0] - at[0], p[1] - at[1]];
    }
    let [u, v] = d;
    let (dot, cross) = (u[0] * v[0] + u[1] * v[1], u[0] * v[1] - u[1] * v[0]);
    // within about 5 degrees of opposite
    dot < 0.0 && cross.abs() < -0.09 * dot
}

/// `M  RAD` / `RAD=` code: 2 for one unpaired electron (doublet), 3 for two (triplet); the reader reads 1 and 3 as two electrons.
fn radical_code(rad: u8) -> i32 {
    match rad {
        1 => 2,
        2 => 3,
        _ => 0,
    }
}

/// `v` with `nd` decimals, rounded half away from zero (integer arithmetic: the precision formatter of `core::fmt` costs the `.wasm` more).
pub fn fixed(v: f64, nd: u32) -> String {
    let p = 10u64.pow(nd);
    let n = (v * p as f64).round() as i64;
    // the sign of the value, as printf writes it: a -0.0 or -0.00001 read from a file goes back as -0.0000
    let sign = if v.is_sign_negative() { "-" } else { "" };
    let a = n.unsigned_abs();
    // two u32 parts: the u64 formatter is not otherwise in the `.wasm`
    format!(
        "{sign}{}.{:0w$}",
        (a / p) as u32,
        (a % p) as u32,
        w = nd as usize
    )
}

/// One `M  V30` line, cut between tokens with `-` continuations so that no line passes 80 characters.
fn v30(s: &mut String, body: &str) {
    let mut line = String::from("M  V30");
    for tok in body.split(' ') {
        if line.len() + 1 + tok.len() > V3000_WIDTH - 1 && line.len() > 6 {
            s.push_str(&line);
            s.push_str(" -\n");
            line = String::from("M  V30");
        }
        line.push(' ');
        line.push_str(tok);
    }
    s.push_str(&line);
    s.push('\n');
}

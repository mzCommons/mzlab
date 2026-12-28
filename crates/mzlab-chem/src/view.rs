//! The Reactivity card of Draw (`fukui-view/1`): from a flat drawing (`fukui-drawn/1`) or a 3D record (`fukui-gate/1`) to the condensed Fukui
//! indices and the maps of the Fukui densities, all of one geometry. A drawing gets its shape here: ETKDG conformers with the drawn stereo, the one of
//! lowest GFN2-xTB energy. The geometry is turned first, so that the picture shows its widest face the way round of the drawing. On request the same
//! densities come point by point in space too (`view/volume.rs`).

use crate::embed::{embed_stereo, Stereo};
use crate::fukui::Fukui;
use crate::mol3d::{symbol, Mol3d};
use crate::react::ENGINE;
use crate::xtb::{alpb, Grid, System, ANGSTROM_TO_BOHR};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, round, Out, Value};
use mzlab_core::sortc::SortC;

mod volume;

const SEED: u64 = 42;
/// Conformers tried for a drawing; fewer for a large molecule, where each energy costs seconds.
const TRIED: usize = 12;
const TRIED_LARGE: usize = 4;
const LARGE: usize = 45;
/// More attempts when the embedding misses the drawn double bonds: rounds of `TRIED` seeds.
const ROUNDS: u64 = 4;
/// Step of the map and of the sum across it, and the margin around the atoms (angstrom).
const STEP: f64 = 0.25;
const MARGIN: f64 = 3.0;
/// Two atoms nearer than this in the picture hide each other (angstrom).
const CLEAR: f64 = 0.9;

/// The request as numbers. `xyz` is empty for a drawing.
struct Input {
    m: Mol3d,
    drawn: bool,
    stereo: Stereo,
    open: i64,
    xy: Vec<f64>,
    water: bool,
    /// Step of the volume in angstrom, when the request asks for one.
    volume: Option<f64>,
}

fn bad(field: &str) -> Error {
    Error::new("error.chem.opts").with("field", field)
}

/// A list of finite numbers; a missing one is empty.
fn numbers(v: &Value, key: &str) -> Result<Vec<f64>> {
    let Some(list) = v.get(key) else {
        return Ok(Vec::new());
    };
    let read = |x: &Value| x.f64().filter(|x| x.is_finite());
    let out: Option<Vec<f64>> = list.arr().iter().map(read).collect();
    out.ok_or_else(|| bad(key))
}

/// Rows of `w` atom indices below `n` (the last `free` columns are not indices).
fn rows(v: &Value, key: &str, w: usize, free: usize, n: usize) -> Result<Vec<Vec<i64>>> {
    let flat = numbers(v, key)?;
    let ok = |r: &[f64]| r[..w - free].iter().all(|&x| x >= 0.0 && (x as usize) < n);
    if flat.len() % w != 0 || !flat.chunks(w).all(ok) {
        return Err(bad(key));
    }
    let row = |r: &[f64]| r.iter().map(|&x| x as i64).collect();
    Ok(flat.chunks(w).map(row).collect())
}

impl Input {
    fn read(request: &str) -> Result<Input> {
        let v = json::parse(request.as_bytes()).map_err(|_| bad("json"))?;
        let el: Vec<u8> = numbers(&v, "el")?.iter().map(|&z| z as u8).collect();
        let n = el.len();
        let xyz = numbers(&v, "xyz")?;
        if n == 0 || !(xyz.is_empty() || xyz.len() == 3 * n) {
            return Err(bad("geometry"));
        }
        let mut charge: Vec<i8> = numbers(&v, "charge")?.iter().map(|&c| c as i8).collect();
        charge.resize(n, 0);
        let bonds: Vec<_> = rows(&v, "bonds", 3, 1, n)?
            .iter()
            .map(|r| (r[0] as usize, r[1] as usize, r[2] as u8))
            .collect();
        let mut arom = vec![false; n];
        for b in bonds.iter().filter(|b| b.2 == 4) {
            arom[b.0] = true;
            arom[b.1] = true;
        }
        let mut stereo = Stereo::default();
        for r in rows(&v, "tetra", 6, 2, n)? {
            let i = |k: usize| r[k] as usize;
            let last = usize::try_from(r[4]).ok().filter(|&x| x < n);
            stereo
                .tetra
                .push((i(0), [i(1), i(2), i(3)], last, r[5] == 1));
        }
        for r in rows(&v, "double", 5, 1, n)? {
            let at = std::array::from_fn(|k| r[k] as usize);
            stereo.double.push((at, r[4] == 1));
        }
        let drawn = xyz.is_empty();
        let mut place = xyz
            .chunks(3)
            .map(|p| [p[0], p[1], p[2]])
            .collect::<Vec<_>>();
        place.resize(n, [0.0; 3]);
        Ok(Input {
            m: Mol3d {
                heavy_index: (0..n).map(|i| (el[i] != 1).then_some(i)).collect(),
                el,
                xyz: place,
                bonds,
                charge,
                arom,
            },
            drawn,
            stereo,
            open: v.get("open_stereo").and_then(Value::f64).unwrap_or(0.0) as i64,
            xy: numbers(&v, "xy")?,
            water: v.get("water").and_then(Value::bool).unwrap_or(false),
            volume: volume::step(&v)?,
        })
    }

    fn solvent(&self) -> Option<&'static alpb::Solvent> {
        self.water.then_some(&alpb::WATER)
    }

    /// Gives a drawing the conformer of lowest energy; returns how many had the drawn stereo and a converged energy.
    fn shape(&mut self) -> Result<usize> {
        let n = if self.m.len() > LARGE {
            TRIED_LARGE
        } else {
            TRIED
        };
        let mut found = Vec::new();
        let mut last = Error::new("error.fukui.shape");
        for k in 0..ROUNDS {
            match embed_stereo(&self.m, &self.stereo, SEED + k * 997 * TRIED as u64, n) {
                Ok(c) => {
                    found = c;
                    break;
                }
                Err(e) => last = e,
            }
        }
        if found.is_empty() {
            return Err(Error::new("error.fukui.shape").with("reason", last.key));
        }
        let mut best: Option<(f64, usize)> = None;
        let mut count = 0;
        for (i, c) in found.iter().enumerate() {
            let s = System::new(&self.m.el, &c.xyz, self.solvent())?.solve(0, None)?;
            if s.converged {
                count += 1;
                if best.is_none_or(|b| s.energy < b.0) {
                    best = Some((s.energy, i));
                }
            }
        }
        let (_, i) = best.ok_or_else(|| Error::new("error.chem.scc").with("reason", "N"))?;
        self.m.xyz.clone_from(&found[i].xyz);
        Ok(count)
    }

    /// Turns the geometry: the widest direction of the heavy atoms along x, the next along y, the side towards the reader the one that agrees with
    /// the drawing. A rotation only, never a mirror image.
    fn turn(&mut self) {
        let heavy: Vec<usize> = (0..self.m.len()).filter(|&i| self.m.el[i] != 1).collect();
        let used = if heavy.len() > 2 {
            heavy
        } else {
            (0..self.m.len()).collect()
        };
        let mean: [f64; 3] = std::array::from_fn(|k| {
            used.iter().map(|&i| self.m.xyz[i][k]).sum::<f64>() / used.len() as f64
        });
        let mut cov = nalgebra::DMatrix::<f64>::zeros(3, 3);
        for &i in &used {
            for a in 0..3 {
                for b in 0..3 {
                    cov[(a, b)] += (self.m.xyz[i][a] - mean[a]) * (self.m.xyz[i][b] - mean[b]);
                }
            }
        }
        let e = cov.symmetric_eigen();
        let mut order = [0, 1, 2];
        order.sortc_by(|&a, &b| e.eigenvalues[b].total_cmp(&e.eigenvalues[a]));
        let mut ax: [[f64; 3]; 2] =
            std::array::from_fn(|k| std::array::from_fn(|r| e.eigenvectors[(r, order[k])]));
        for (k, axis) in ax.iter_mut().enumerate() {
            let along =
                |i: usize| -> f64 { (0..3).map(|c| (self.m.xyz[i][c] - mean[c]) * axis[c]).sum() };
            let drawn = self.xy.chunks(2).enumerate().map(|(i, p)| along(i) * p[k]);
            // Without a drawing the first atom away from the middle decides, so the picture does not depend on the sign of an eigenvector.
            let first = || used.iter().map(|&i| along(i)).find(|v| v.abs() > 0.1);
            let s: f64 = drawn.sum();
            if (if s.abs() > 1e-6 {
                s
            } else {
                first().unwrap_or(1.0)
            }) < 0.0
            {
                axis.iter_mut().for_each(|v| *v = -*v);
            }
        }
        let [u, v] = ax;
        let w = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for p in &mut self.m.xyz {
            let d: [f64; 3] = std::array::from_fn(|k| p[k] - mean[k]);
            *p = [u, v, w].map(|a| d[0] * a[0] + d[1] * a[1] + d[2] * a[2]);
        }
        self.tilt(&used);
    }

    /// Two atoms one above the other hide each other's value: the picture is then tilted, as little as it takes, up to 40 degrees around x and y.
    fn tilt(&mut self, used: &[usize]) {
        // Half-angle tangents: an exact rotation without sines.
        let turned = |p: &[f64; 3], a: i32, b: i32| {
            let [(sa, ca), (sb, cb)] = [a, b].map(|k| {
                let t = f64::from(k) * 0.09;
                (2.0 * t / (1.0 + t * t), (1.0 - t * t) / (1.0 + t * t))
            });
            let (y, z) = (p[1] * ca - p[2] * sa, p[1] * sa + p[2] * ca);
            [p[0] * cb + z * sb, y, z * cb - p[0] * sb]
        };
        let hidden = |a: i32, b: i32| {
            let at: Vec<_> = used.iter().map(|&i| turned(&self.m.xyz[i], a, b)).collect();
            let mut sum = 0.0;
            for (i, p) in at.iter().enumerate() {
                for q in &at[..i] {
                    let (x, y) = (p[0] - q[0], p[1] - q[1]);
                    sum += (CLEAR - (x * x + y * y).sqrt()).max(0.0);
                }
            }
            sum
        };
        let mut best = (hidden(0, 0), 0, 0);
        if best.0 > 0.0 {
            for (a, b) in (-4..=4).flat_map(|a| (-4..=4).map(move |b| (a, b))) {
                let cost = hidden(a, b) + 0.01 * f64::from(a * a + b * b);
                if cost < best.0 {
                    best = (cost, a, b);
                }
            }
            let (_, a, b) = best;
            self.m.xyz.iter_mut().for_each(|p| *p = turned(p, a, b));
        }
    }

    /// The box around the atoms with points every `step` angstrom.
    fn grid(&self, step: f64) -> Grid {
        let end = |k: usize, f: fn(f64, f64) -> f64, from: f64| {
            self.m.xyz.iter().map(|p| p[k]).fold(from, f)
        };
        let low: [f64; 3] = std::array::from_fn(|k| end(k, f64::min, f64::INFINITY) - MARGIN);
        let high: [f64; 3] = std::array::from_fn(|k| end(k, f64::max, f64::NEG_INFINITY) + MARGIN);
        Grid {
            origin: low.map(|v| v * ANGSTROM_TO_BOHR),
            step: step * ANGSTROM_TO_BOHR,
            n: std::array::from_fn(|k| ((high[k] - low[k]) / step).ceil() as usize + 1),
        }
    }
}

/// `fukui-view/1` of a request: a `fukui-drawn/1` or `fukui-gate/1` with an optional `"water": true` and
/// `"volume": true` or `{"step": angstrom}`. Without `volume` the answer has no such field.
pub fn fukui_view_json(request: &str) -> Result<String> {
    let mut q = Input::read(request)?;
    let conformers = if q.drawn { q.shape()? } else { 0 };
    q.turn();
    let fine = q.volume.map(|step| q.grid(step));
    if let Some(g) = &fine {
        volume::fits(g)?;
    }
    let m = &q.m;
    let sys = System::new(&m.el, &m.xyz, q.solvent())?;
    let nel = sys.electrons();
    if nel % 2 == 1 {
        return Err(Error::new("error.chem.charge").with("charge", "0"));
    }
    let n = sys.solve(0, None)?;
    let c = sys.solve(1, Some(&n.guess))?;
    let a = sys.solve(-1, Some(&n.guess))?;
    if !(n.converged && c.converged && a.converged) {
        return Err(Error::new("error.chem.scc").with("reason", "N, N+1 or N-1 did not converge"));
    }
    let f = Fukui::from_charges(&n.q, &a.q, &c.q);
    let p = sys.density_matrix(&n, nel);
    let plus = sys.density_matrix(&a, nel + 1) - &p;
    let minus = p - sys.density_matrix(&c, nel - 1);
    let g = q.grid(STEP);
    let maps = sys.project(&m.xyz, [&plus, &minus], &g);

    let mut o = Out::default();
    o.raw("{\"schema\":\"fukui-view/1\",\"engine\":")
        .str(ENGINE);
    o.raw(",\"method\":\"GFN2-xTB\",\"solvent\":");
    o.str(if q.water { "water" } else { "none" });
    o.raw(",\"geometry\":")
        .str(if q.drawn { "drawing" } else { "file" });
    o.raw(",\"conformers\":").int(conformers as i64);
    o.raw(",\"open_stereo\":").int(q.open).raw(",\"atoms\":[");
    for i in 0..m.len() {
        o.raw(if i > 0 { ",{\"i\":" } else { "{\"i\":" })
            .int(i as i64);
        o.raw(",\"el\":").str(symbol(m.el[i]));
        let [x, y, z] = m.xyz[i];
        let zero = f.f_zero[i].unwrap_or(0.0);
        let values = [x, y, z, n.q[i], f.f_plus[i], zero, f.f_minus[i]];
        for (k, v) in ATOM_KEYS.iter().zip(values) {
            o.raw(k).num(round(v, 4));
        }
        o.raw("}");
    }
    bonds(&mut o, m);
    o.raw("],\"energy_eh\":[").num(round(n.energy, 8));
    o.raw(",").num(round(c.energy, 8));
    o.raw(",").num(round(a.energy, 8));
    o.raw("]");
    write_maps(&mut o, &maps, &g);
    if let (Some(g), Some(step)) = (&fine, q.volume) {
        let fields = sys.sample(&m.xyz, [&plus, &minus], g);
        volume::write(&mut o, &fields, g, step);
    }
    o.raw("}");
    Ok(o.0)
}

/// The densities summed along z.
fn write_maps(o: &mut Out, maps: &[Vec<f64>; 2], g: &Grid) {
    o.raw(",\"map\":{\"unit\":\"e/A2\",\"step\":").num(STEP);
    o.raw(",\"nx\":").int(g.n[0] as i64);
    o.raw(",\"ny\":").int(g.n[1] as i64);
    o.raw(",\"x0\":")
        .num(round(g.origin[0] / ANGSTROM_TO_BOHR, 4));
    o.raw(",\"y0\":")
        .num(round(g.origin[1] / ANGSTROM_TO_BOHR, 4));
    for (k, map) in [",\"f_plus\":[", ",\"f_minus\":["].iter().zip(maps) {
        o.raw(k);
        for (i, v) in map.iter().enumerate() {
            let v = v * ANGSTROM_TO_BOHR * ANGSTROM_TO_BOHR;
            // + 0.0: a value that rounds to minus zero is written as 0
            o.raw(if i > 0 { "," } else { "" }).num(round(v, 4) + 0.0);
        }
        o.raw("]");
    }
    o.raw("}");
}

const ATOM_KEYS: [&str; 7] = [
    ",\"x\":",
    ",\"y\":",
    ",\"z\":",
    ",\"q\":",
    ",\"f_plus\":",
    ",\"f_zero\":",
    ",\"f_minus\":",
];

/// Rows atom, atom, order (4 = aromatic).
fn bonds(o: &mut Out, m: &Mol3d) {
    o.raw("],\"bonds\":[");
    for (k, b) in m.bonds.iter().enumerate() {
        o.raw(if k > 0 { ",[" } else { "[" }).int(b.0 as i64);
        o.raw(",")
            .int(b.1 as i64)
            .raw(",")
            .int(i64::from(b.2))
            .raw("]");
    }
}

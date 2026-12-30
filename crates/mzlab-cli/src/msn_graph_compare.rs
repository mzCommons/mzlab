//! `mzlab-cli msn compare A.json B.json`: the validation of an MSn tree (`docs/agenti/msnlib.md` §4). Two `msn-graph/1` graphs of the same standard (two days, same options)
//! are checked on five criteria: the isolated nodes (same paths of precursors), the arcs with `rel` >= 10 % in both, the formulas proposed, the MS2 entropy per energy and the
//! m/z shift of the matched nodes. The answer is a JSON with the numbers; `validated` is true when every criterion holds. Used by `lib.rs` (`msn_graph_cmd`).

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, round, Out, Value};
use mzlab_lib::scores::{entropy_from_pairs, match_peaks};

/// Matching window of nodes, arcs and paths, ppm.
const PPM: f64 = 5.0;
/// Least relative intensity of an arc to count.
const EDGE_REL: f64 = 10.0;
/// Least MS2 entropy similarity of two spectra of the same energy.
const ENTROPY_MIN: f64 = 0.8;
/// Largest m/z shift of a matched node, ppm.
const DEVIATION_MAX: f64 = 3.0;

struct Node {
    mz: f64,
    isolated: bool,
    path: Vec<String>,
    formula: Option<String>,
}

struct Edge {
    from: f64,
    to: f64,
    rel: f64,
}

struct Spectrum {
    att: String,
    ce: f64,
    path: Vec<String>,
    peaks: Vec<(f64, f64)>,
}

struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    spectra: Vec<Spectrum>,
}

fn bad() -> Error {
    Error::new("err.msngrafo.badGraph")
}

/// The m/z labels of the steps of a tree path (`305@cid35>244@cid35` → ["305", "244"]): the labels are rounded, the precise m/z is the one of the node.
fn steps(tree: &str) -> Vec<String> {
    tree.split('>')
        .filter_map(|s| Some(s.split('@').next()?.to_string()))
        .collect()
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(|x| x.f64()).unwrap_or(0.0)
}

fn load(text: &str) -> Result<Graph> {
    let v = parse(text.as_bytes()).map_err(|_| bad())?;
    mzlab_core::msngraph::version(&v).map_err(|e| {
        if e.key == "error.newerFormat" {
            e
        } else {
            bad()
        }
    })?;
    let list = |k: &str| v.get(k).map_or(&[][..], |x| x.arr());
    let nodes = list("nodes")
        .iter()
        .map(|n| Node {
            mz: num(n, "mz"),
            isolated: n.get("isolated").and_then(|b| b.bool()).unwrap_or(false),
            path: n
                .get("tree")
                .and_then(|a| a.arr().first())
                .and_then(|p| p.str())
                .map(steps)
                .unwrap_or_default(),
            formula: n
                .get("formula")
                .and_then(|f| f.get("choice")?.str())
                .map(str::to_string),
        })
        .collect::<Vec<_>>();
    let mz_of = |id: Option<&str>| {
        let k = id?.strip_prefix('n')?.parse::<usize>().ok()?;
        nodes.get(k).map(|n| n.mz)
    };
    let edges = list("edges")
        .iter()
        .filter_map(|a| {
            let rel = a
                .get("measurements")
                .map_or(&[][..], |m| m.arr())
                .iter()
                .map(|m| num(m, "rel"))
                .fold(0.0, f64::max);
            Some(Edge {
                from: mz_of(a.get("from")?.str())?,
                to: mz_of(a.get("to")?.str())?,
                rel,
            })
        })
        .collect();
    let spectra = list("spectra")
        .iter()
        .filter(|s| num(s, "level") == 2.0)
        .map(|s| {
            let mut peaks: Vec<(f64, f64)> = s
                .get("peaks")
                .map_or(&[][..], |p| p.arr())
                .iter()
                .map(|p| (num(p, "mz"), num(p, "rel")))
                .collect();
            peaks.sort_by(|x, y| x.0.total_cmp(&y.0));
            Spectrum {
                att: s
                    .get("activation")
                    .and_then(|x| x.str())
                    .unwrap_or("")
                    .into(),
                ce: num(s, "ce"),
                path: steps(s.get("tree").and_then(|x| x.str()).unwrap_or("")),
                peaks,
            }
        })
        .collect();
    Ok(Graph {
        nodes,
        edges,
        spectra,
    })
}

fn ppm(a: f64, b: f64) -> f64 {
    (a - b) / b * 1e6
}

/// One-to-one pairs `(i, j)` whose cost is known, the cheapest first.
fn pair_up(
    na: usize,
    nb: usize,
    cost: impl Fn(usize, usize) -> Option<f64>,
) -> Vec<(usize, usize, f64)> {
    let mut c: Vec<(usize, usize, f64)> = (0..na)
        .flat_map(|i| (0..nb).map(move |j| (i, j)))
        .filter_map(|(i, j)| Some((i, j, cost(i, j)?)))
        .collect();
    c.sort_by(|x, y| x.2.total_cmp(&y.2));
    let (mut ua, mut ub) = (vec![false; na], vec![false; nb]);
    c.retain(|&(i, j, _)| {
        !(ua[i] || ub[j]) && {
            ua[i] = true;
            ub[j] = true;
            true
        }
    });
    c
}

fn criterion(o: &mut Out, name: &str, ok: bool, fields: &[(&str, f64)]) {
    o.raw(",\"").raw(name).raw("\":{");
    for (k, v) in fields {
        o.raw("\"").raw(k).raw("\":").num(round(*v, 4)).raw(",");
    }
    o.raw("\"ok\":")
        .raw(if ok { "true" } else { "false" })
        .raw("}");
}

fn strong(g: &Graph) -> Vec<&Edge> {
    g.edges.iter().filter(|a| a.rel >= EDGE_REL).collect()
}

fn c_nodes(ga: &Graph, gb: &Graph, body: &mut Out) -> bool {
    let (ia, ib): (Vec<&Node>, Vec<&Node>) = (
        ga.nodes.iter().filter(|n| n.isolated).collect(),
        gb.nodes.iter().filter(|n| n.isolated).collect(),
    );
    let common = pair_up(ia.len(), ib.len(), |i, j| {
        let m = ppm(ia[i].mz, ib[j].mz).abs();
        (!ia[i].path.is_empty() && ia[i].path == ib[j].path && m <= PPM).then_some(m)
    })
    .len();
    let ok = common == ia.len() && common == ib.len();
    let fields = [
        ("a", ia.len() as f64),
        ("b", ib.len() as f64),
        ("common", common as f64),
    ];
    criterion(body, "isolated_nodes", ok, &fields);
    ok
}

fn c_edges(ga: &Graph, gb: &Graph, body: &mut Out) -> bool {
    let (fa, fb) = (strong(ga), strong(gb));
    let common = pair_up(fa.len(), fb.len(), |i, j| {
        let m = ppm(fa[i].from, fb[j].from)
            .abs()
            .max(ppm(fa[i].to, fb[j].to).abs());
        (m <= PPM).then_some(m)
    })
    .len();
    let ok = common == fa.len() && common == fb.len();
    let fields = [
        ("strong_a", fa.len() as f64),
        ("strong_b", fb.len() as f64),
        ("common", common as f64),
    ];
    criterion(body, "edges", ok, &fields);
    ok
}

/// Nodes paired by m/z, shared by the formula and the shift checks.
fn node_pairs(ga: &Graph, gb: &Graph) -> Vec<(usize, usize, f64)> {
    pair_up(ga.nodes.len(), gb.nodes.len(), |i, j| {
        let m = ppm(ga.nodes[i].mz, gb.nodes[j].mz).abs();
        (m <= PPM).then_some(m)
    })
}

fn c_formulas(ga: &Graph, gb: &Graph, pairs: &[(usize, usize, f64)], body: &mut Out) -> bool {
    let (mut seen, mut different) = (0, 0);
    for &(i, j, _) in pairs {
        let (x, y) = (&ga.nodes[i].formula, &gb.nodes[j].formula);
        if x.is_some() || y.is_some() {
            seen += 1;
            different += usize::from(x != y);
        }
    }
    let fields = [("compared", seen as f64), ("different", different as f64)];
    criterion(body, "formulas", different == 0, &fields);
    different == 0
}

fn c_entropy(ga: &Graph, gb: &Graph, body: &mut Out) -> bool {
    let sp = pair_up(ga.spectra.len(), gb.spectra.len(), |i, j| {
        let (x, y) = (&ga.spectra[i], &gb.spectra[j]);
        (x.path == y.path && x.att == y.att && (x.ce - y.ce).abs() < 0.01).then_some(0.0)
    });
    let ent: Vec<f64> = sp
        .iter()
        .map(|&(i, j, _)| entropy(&ga.spectra[i], &gb.spectra[j]))
        .collect();
    let minimum = ent.iter().copied().fold(1.0, f64::min);
    let without = ga.spectra.len() + gb.spectra.len() - 2 * sp.len();
    let ok = without == 0 && minimum >= ENTROPY_MIN;
    let fields = [
        ("min", minimum),
        ("threshold", ENTROPY_MIN),
        ("pairs", sp.len() as f64),
        ("unpaired", without as f64),
    ];
    criterion(body, "ms2_entropy", ok, &fields);
    ok
}

fn c_deviation(pairs: &[(usize, usize, f64)], body: &mut Out) -> bool {
    let maximum = pairs.iter().map(|c| c.2).fold(0.0, f64::max);
    let ok = maximum <= DEVIATION_MAX;
    let fields = [
        ("max", maximum),
        ("threshold", DEVIATION_MAX),
        ("pairs", pairs.len() as f64),
    ];
    criterion(body, "deviation_ppm", ok, &fields);
    ok
}

/// The comparison text for two graph texts.
pub fn compare(a: &str, b: &str) -> Result<String> {
    let (ga, gb) = (load(a)?, load(b)?);
    let mut body = Out::default();
    let pairs = node_pairs(&ga, &gb);
    // Every criterion is evaluated (no short-circuit) so the outcome lists all numbers.
    let oks = [
        c_nodes(&ga, &gb, &mut body),
        c_edges(&ga, &gb, &mut body),
        c_formulas(&ga, &gb, &pairs, &mut body),
        c_entropy(&ga, &gb, &mut body),
        c_deviation(&pairs, &mut body),
    ];
    let all = oks.iter().all(|&k| k);
    let mut o = Out::default();
    o.raw("{\"schema\":\"msn-compare/1\",\"ppm\":").num(PPM);
    o.raw(",\"validated\":")
        .raw(if all { "true" } else { "false" });
    o.raw(&body.0).raw("}\n");
    Ok(o.0)
}

/// Entropy similarity of two MS2 spectra, peaks matched within `PPM` of the largest m/z.
fn entropy(a: &Spectrum, b: &Spectrum) -> f64 {
    let (am, ai): (Vec<f64>, Vec<f64>) = a.peaks.iter().copied().unzip();
    let (bm, bi): (Vec<f64>, Vec<f64>) = b.peaks.iter().copied().unzip();
    let top = am.iter().chain(&bm).copied().fold(0.0, f64::max);
    let pairs = match_peaks(&am, &ai, &bm, &bi, top * PPM * 1e-6);
    entropy_from_pairs(&ai, &bi, &pairs)
}

/// The arguments after `compare`: the two graph files and `--out`.
pub fn run_compare(args: impl Iterator<Item = String>) -> Result<(String, Option<PathBuf>)> {
    let usage = |m: &str| Error::new("err.cli.line").with("message", m);
    let (mut files, mut out) = (Vec::new(), None);
    let mut it = args;
    while let Some(x) = it.next() {
        match x.as_str() {
            "--out" => match it.next().filter(|p| !p.starts_with("--")) {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Err(usage("--out needs a path")),
            },
            f if !f.starts_with("--") => files.push(PathBuf::from(f)),
            f => return Err(usage(&format!("unknown argument {f}"))),
        }
    }
    let [a, b] = files.as_slice() else {
        return Err(usage(
            "usage: mzlab-cli msn compare A.json B.json [--out PATH]",
        ));
    };
    let read = |p: &PathBuf| {
        crate::flow_set::present(p)?;
        std::fs::read_to_string(p)
            .map_err(|e| Error::new("err.flow.io").with("detail", e.to_string()))
    };
    Ok((compare(&read(a)?, &read(b)?)?, out))
}

//! A table built by hand for the graph of the proofs: a parent, its products, an isomer pair, a decoy without an MS2 and one with a proof against.

use std::path::{Path, PathBuf};

use mzlab_feat::evid::*;
use mzlab_feat::family::evidence::EdgeKind as FamEdge;
use mzlab_feat::hypo::{generate, HypoParams, Inputs as HypoInputs, Registry, Rules, SRC_RULE};
use mzlab_feat::kinetic::{parent_kinetics, ChainBank, FormBank, Setup, K_PARENT_MIN};
use mzlab_feat::table::*;

pub const TIMES: [f64; 8] = [0.0, 2.0, 5.0, 10.0, 20.0, 40.0, 60.0, 90.0];
pub const FILES: usize = 10;

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn registry() -> Registry {
    let rules = Rules::parse(&std::fs::read(root().join("TP_Mine/data/regole_tp_3.json")).unwrap())
        .unwrap();
    let inp = HypoInputs {
        parent: "C9H13NO3",
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: None,
    };
    generate(&rules, &inp, &HypoParams::default()).unwrap()
}

pub struct Spec {
    pub mz: f64,
    pub rt: f64,
    pub members: Vec<(f64, f64, u8)>,
    pub treated: Vec<f64>,
    pub controls: [f64; 2],
}

pub fn decay() -> Vec<f64> {
    TIMES.iter().map(|t| 1e8 * (-0.05 * t).exp()).collect()
}

pub fn forming() -> Vec<f64> {
    TIMES
        .iter()
        .map(|t| 1e7 * (1.0 - (-0.05f64 * t).exp()))
        .collect()
}

pub fn table(rows: &[Spec]) -> Aligned {
    let mut t = Aligned::with_capacity(FILES, rows.len());
    t.member_start.push(0);
    for r in rows {
        t.mz.push(r.mz);
        t.rt.push(r.rt);
        for k in 0..FILES {
            let a = if k < TIMES.len() {
                r.treated[k]
            } else {
                r.controls[k - TIMES.len()]
            };
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(r.rt as f32);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
        for m in &r.members {
            t.member_mz.push(m.0);
            t.member_rt.push(m.1 as f32);
            t.member_role.push(m.2);
        }
        t.member_start.push(t.member_mz.len() as u32);
    }
    t
}

pub struct World {
    pub reg: Registry,
    pub aligned: Aligned,
    pub libs: Vec<LibHit>,
    pub arcs: Vec<RowArc>,
    pub facts: Vec<Facts>,
}

pub fn rule_hyps(reg: &Registry) -> Vec<usize> {
    let mut v: Vec<usize> = (0..reg.hyps.len())
        .filter(|&i| reg.hyps[i].steps == 1 && reg.hyps[i].sources & SRC_RULE != 0)
        .collect();
    v.sort_by(|&a, &b| reg.hyps[a].mz.total_cmp(&reg.hyps[b].mz));
    v.dedup_by(|a, b| (reg.hyps[*a].mz - reg.hyps[*b].mz).abs() < 0.01);
    v
}

pub fn spec(
    mz: f64,
    rt: f64,
    members: Vec<(f64, f64, u8)>,
    treated: Vec<f64>,
    controls: [f64; 2],
) -> Spec {
    Spec {
        mz,
        rt,
        members,
        treated,
        controls,
    }
}

/// The seven rows of the world: the parent, a true product with an adduct, a false ISF, an isomer pair, a decoy without MS2 and an "against" one.
pub fn rows_of(reg: &Registry) -> Vec<Spec> {
    let h = rule_hyps(reg);
    let mz = |k: usize| reg.hyps[h[k]].mz;
    vec![
        spec(
            168.1019,
            6.0,
            vec![(168.1019, 6.0, ROLE_M), (169.1052, 6.0, ROLE_ISOTOPE)],
            decay(),
            [1e8, 0.0],
        ),
        spec(
            mz(0),
            4.0,
            vec![(mz(0), 4.0, ROLE_M), (mz(0) + 21.98194, 4.0, ROLE_ADDUCT)],
            forming(),
            [0.0, 0.0],
        ),
        spec(
            120.0,
            6.0,
            vec![(120.0, 6.0, ROLE_M), (140.0, 6.0, ROLE_UNDETERMINED)],
            forming(),
            [0.0, 0.0],
        ),
        spec(
            mz(1),
            3.0,
            vec![(mz(1), 3.0, ROLE_M)],
            forming(),
            [0.0, 0.0],
        ),
        spec(
            mz(1),
            3.5,
            vec![(mz(1), 3.5, ROLE_M)],
            forming(),
            [0.0, 0.0],
        ),
        spec(
            mz(2),
            2.0,
            vec![(mz(2), 2.0, ROLE_M)],
            forming(),
            [0.0, 0.0],
        ),
        spec(
            mz(3),
            2.5,
            vec![(mz(3), 2.5, ROLE_M)],
            forming(),
            [8e6, 9e6],
        ),
    ]
}

pub fn world() -> World {
    let reg = registry();
    let lib = |row, entropy, ppm| LibHit {
        row,
        name: format!("candidato {row}"),
        library: "LIB".into(),
        entropy,
        shared: 8,
        ppm,
        experimental: true,
    };
    let rows = rows_of(&reg);
    let arc = RowArc {
        row: 2,
        lo: 0,
        up: 1,
        r: 0.95,
        kind: FamEdge::Undetermined,
        readings: vec!["NH4/NH3".into(), "FA/HCOOH".into()],
        proofs: vec![],
    };
    let mut facts = vec![Facts::default(); rows.len()];
    facts[1] = Facts {
        isotope: Some(0.95),
        fragments: Some(0.85),
        purity: Some(0.9),
        network: Some(0.7),
    };
    World {
        aligned: table(&rows),
        libs: vec![
            lib(1, 0.85, 1.0),
            lib(3, 0.80, 2.0),
            lib(4, 0.78, 2.0),
            lib(6, 0.9, 1.5),
        ],
        arcs: vec![arc],
        facts,
        reg,
    }
}

pub fn with_inputs<T>(w: &World, t: &PointsTable, f: impl FnOnce(&Inputs) -> T) -> T {
    let (forms, chain) = (FormBank::new(&TIMES), ChainBank::new(&TIMES, K_PARENT_MIN));
    let y = decay();
    let parent = parent_kinetics(&forms, &TIMES, &y, None);
    let setup = Setup {
        times: &TIMES,
        forms: &forms,
        chain: &chain,
        parent,
        pseudo: 1e4,
    };
    let treated: Vec<usize> = (0..TIMES.len()).collect();
    let inp = Inputs {
        table: t,
        aligned: &w.aligned,
        facts: &w.facts,
        arcs: &w.arcs,
        registry: &w.reg,
        libs: &w.libs,
        external: &[],
        kinetics: Some(Kinetics {
            setup: &setup,
            treated: &treated,
            controls: &[8, 9],
        }),
        parent: Some((168.1019, 6.0)),
    };
    f(&inp)
}

pub fn graph(w: &World, t: &PointsTable) -> Vec<Identity> {
    with_inputs(w, t, build_graph)
}

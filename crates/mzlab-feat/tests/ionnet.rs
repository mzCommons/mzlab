//! `features.group@1` against a synthetic truth: invented compounds (no real names) seen as several ion species with their isotopologues in eight files,
//! co-eluting pairs of different compounds and lone rows. The grouping must reach ARI >= 0.8 against the compounds, find >= 0.8 of the true ion identity
//! edges, and keep every row of the per-ion table.

use mzlab_core::json::{parse, Value};
use mzlab_feat::ionnet::{group, group_text, params_of, EdgeKind};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const FILES: usize = 8;
const PROTON: f64 = 1.007276;
/// (name, shift, molecules) of the species the generator draws.
const SPECIES: [(&str, f64, f64); 5] = [
    ("[M+H]+", PROTON, 1.0),
    ("[M+Na]+", 22.989218, 1.0),
    ("[M+NH4]+", 18.033823, 1.0),
    ("[M+H-H2O]+", PROTON - 18.010565, 1.0),
    ("[2M+H]+", PROTON, 2.0),
];

/// xorshift64*: the same numbers on every platform.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// One row of the truth: compound, species (None = isotopologue) and the row itself.
struct Truth {
    compound: Vec<usize>,
    species: Vec<Option<usize>>,
}

fn push_row(t: &mut Aligned, rng: &mut Rng, mz: f64, rt: f64, heights: &[f64]) {
    t.mz.push(mz * (1.0 + rng.range(-2e-6, 2e-6)));
    t.rt.push(rt);
    for &h in heights {
        let seen = h > 0.0;
        t.area.push(h * 6.0);
        t.height.push(h as f32);
        t.apex_rt
            .push((rt + if seen { rng.range(-0.005, 0.005) } else { 0.0 }) as f32);
        t.width.push(0.08);
        t.state.push(if seen { CELL_DETECTED } else { CELL_ABSENT });
    }
}

/// The synthetic series: `n` compounds, most with 2-4 species, every species with its M+1 (and M+2 for the strong ones).
fn series(seed: u64, n: usize) -> (Aligned, Truth) {
    let mut rng = Rng(seed);
    let mut t = Aligned::with_capacity(FILES, n * 8);
    let mut truth = Truth {
        compound: Vec::new(),
        species: Vec::new(),
    };
    for c in 0..n {
        let m = rng.range(150.0, 700.0);
        // pairs of compounds share an RT (co-elution within the tolerance) but not their levels over the files
        let rt = 1.0 + (c / 2) as f64 * 0.37 + if c % 2 == 1 { 0.03 } else { 0.0 };
        let level: Vec<f64> = (0..FILES)
            .map(|f| {
                if (c + f) % 7 == 3 {
                    0.0
                } else {
                    rng.range(0.2, 5.0) * 1e5
                }
            })
            .collect();
        let k = if c % 5 == 4 {
            1
        } else {
            2 + (rng.next() * 3.0) as usize
        };
        let mut kinds: Vec<usize> = vec![0];
        while kinds.len() < k {
            let s = 1 + (rng.next() * 4.0) as usize % 4;
            if !kinds.contains(&s) {
                kinds.push(s);
            }
        }
        for (i, &s) in kinds.iter().enumerate() {
            let (_, shift, mol) = SPECIES[s];
            let mz = mol * m + shift;
            let share = if i == 0 { 1.0 } else { rng.range(0.1, 0.6) };
            let h: Vec<f64> = level
                .iter()
                .map(|&l| l * share * rng.range(0.93, 1.07))
                .collect();
            push_row(&mut t, &mut rng, mz, rt, &h);
            truth.compound.push(c);
            truth.species.push(Some(s));
            let r1 = 0.000_475 * mz * mol;
            let h1: Vec<f64> = h
                .iter()
                .map(|&x| {
                    if x > 0.0 {
                        x * r1 * rng.range(0.95, 1.05)
                    } else {
                        0.0
                    }
                })
                .collect();
            push_row(&mut t, &mut rng, mz + 1.003_354_8, rt, &h1);
            truth.compound.push(c);
            truth.species.push(None);
        }
    }
    (t, truth)
}

fn choose2(n: f64) -> f64 {
    n * (n - 1.0) / 2.0
}

/// Adjusted Rand index of two labelings.
fn ari(a: &[usize], b: &[u32]) -> f64 {
    let n = a.len();
    let (ka, kb) = (
        a.iter().max().unwrap() + 1,
        *b.iter().max().unwrap() as usize + 1,
    );
    let mut cont = vec![0f64; ka * kb];
    for i in 0..n {
        cont[a[i] * kb + b[i] as usize] += 1.0;
    }
    let sum_ij: f64 = cont.iter().map(|&x| choose2(x)).sum();
    let sa: f64 = (0..ka)
        .map(|i| choose2((0..kb).map(|j| cont[i * kb + j]).sum()))
        .sum();
    let sb: f64 = (0..kb)
        .map(|j| choose2((0..ka).map(|i| cont[i * kb + j]).sum()))
        .sum();
    let exp = sa * sb / choose2(n as f64);
    (sum_ij - exp) / (0.5 * (sa + sb) - exp)
}

/// The budget of the page when it asks for none (192 MB): the step must fit in it on these series, as in the browser.
fn site() -> mzlab_core::budget::MemBudget {
    mzlab_core::budget::MemBudget::from_request(0.0)
}

fn defaults() -> mzlab_feat::ionnet::Params {
    params_of(&[], 1).unwrap().0
}

#[test]
fn groups_match_the_compounds() {
    for seed in [7u64, 99, 2026] {
        let (t, truth) = series(seed, 40);
        let g = group(&t, &defaults());
        let score = ari(&truth.compound, &g.group);
        assert!(score >= 0.8, "seed {seed}: ARI {score}");
    }
}

#[test]
fn ion_identity_edges_are_found() {
    for seed in [7u64, 99, 2026] {
        let (t, truth) = series(seed, 40);
        let g = group(&t, &defaults());
        let found = |a: usize, b: usize| {
            g.edges
                .iter()
                .any(|e| e.kind == EdgeKind::Ion && e.a == a && e.b == b)
        };
        let (mut want, mut got) = (0, 0);
        for a in 0..t.len() {
            for b in a + 1..t.len() {
                if truth.compound[a] == truth.compound[b]
                    && truth.species[a].is_some()
                    && truth.species[b].is_some()
                {
                    want += 1;
                    got += usize::from(found(a, b));
                }
            }
        }
        let recall = got as f64 / want as f64;
        assert!(recall >= 0.8, "seed {seed}: recall {recall} ({got}/{want})");
        // the species named on a row is the true one
        let named = (0..t.len()).filter(|&r| g.ion[r].is_some()).count();
        let right = (0..t.len())
            .filter(|&r| matches!((g.ion[r], truth.species[r]), (Some(i), Some(s)) if defaults().ions[i].name == SPECIES[s].0))
            .count();
        eprintln!("seed {seed}: right {right}, wrong {}", named - right);
        assert!(
            right as f64 >= 0.9 * named as f64,
            "seed {seed}: {right}/{named} species right"
        );
    }
}

#[path = "ionnet_parts/files.rs"]
mod files;

#[test]
fn every_row_stays() {
    let (t, _) = series(7, 40);
    let origin = Origin {
        inputs: (0..FILES)
            .map(|k| (format!("f{k}.mzML"), format!("{k:02x}").repeat(32)))
            .collect(),
        ..Origin::default()
    };
    let bytes = write_table(&t, &Recipe::default(), &origin);
    let text = group_text(&[], &bytes, &site()).unwrap().text;
    let v: Value = parse(text.as_bytes()).unwrap();
    assert_eq!(v.get("format").and_then(Value::str), Some("ionnet/1"));
    let ids: Vec<u32> = v
        .get("id")
        .unwrap()
        .arr()
        .iter()
        .map(|x| x.f64().unwrap() as u32)
        .collect();
    assert_eq!(ids, (1..=t.len() as u32).collect::<Vec<_>>());
    for col in [
        "group",
        "corr_group",
        "charge",
        "iso",
        "ion",
        "neutral",
        "mz",
        "rt",
    ] {
        assert_eq!(v.get(col).unwrap().arr().len(), t.len(), "{col}");
    }
    assert!(v
        .get("group")
        .unwrap()
        .arr()
        .iter()
        .all(|g| g.f64().unwrap() >= 1.0));
    // the same bytes twice
    assert_eq!(group_text(&[], &bytes, &site()).unwrap().text, text);
}

#[test]
fn an_unknown_species_is_refused() {
    let p = vec![("ions_pos".to_string(), Value::Str("[M+H]+,[M+Xx]+".into()))];
    let e = params_of(&p, 1).unwrap_err();
    assert_eq!(e.key, "err.flow.group.ion");
    let p = vec![("polarity".to_string(), Value::Str("negative".into()))];
    let (q, positive) = params_of(&p, 1).unwrap();
    assert!(!positive && q.ions[0].name == "[M-H]-");
}

/// The series squeezed into a narrow RT range, so that many compounds co-elute and correlate: the case where the pair lookup costs most.
fn crowded(seed: u64, n: usize) -> Aligned {
    let (mut t, _) = series(seed, n);
    let squeeze = |x: f64| 1.0 + (x - 1.0) * 0.05;
    for r in 0..t.len() {
        t.rt[r] = squeeze(t.rt[r]);
    }
    for v in t.apex_rt.iter_mut() {
        *v = squeeze(f64::from(*v)) as f32;
    }
    t
}

#[test]
fn the_bytes_stay_on_a_crowded_table() {
    // sha256 of the ionnet/1 text, frozen from the engine before the sorted lookup of linked pairs; refrozen when the isotope charge became one per
    // envelope (seed 7: only the notes of the +1 edges changed; seeds 99 and 2026: also the 20 and 42 rows of z=1 compounds that read as z=2); refrozen when the +2 step
    // took the halogen cap of the per-file grouping in place of a flat 1.2 (same edge counts per kind, other readings of the random +2 pairs); refrozen when a pair that ties on both rows got
    // one ion edge (2, 21 and 58 more edges on the three tables: 119 to 121, 771 to 792, 2379 to 2437)
    // With singly charged envelopes constraining ion candidates, only 2, 21 and 58 tie notes lost
    // an incompatible doubly charged alternative. All row columns and edge counts are unchanged.
    let mut got = Vec::new();
    for (seed, n) in [(7u64, 40), (99, 300), (2026, 900)] {
        let t = crowded(seed, n);
        let bytes = write_table(&t, &Recipe::default(), &Origin::default());
        let text = group_text(&[], &bytes, &site()).unwrap().text;
        let g = group(&t, &defaults());
        let params = defaults();
        for (&charge, &ion) in g.charge.iter().zip(&g.ion) {
            if let Some(i) = ion.filter(|_| charge != 0) {
                assert_eq!(params.ions[i].z.abs(), charge, "seed {seed}");
            }
        }
        // a pair of rows has at most one edge of each kind, and a correlation edge only when no other edge links them
        let mut seen = std::collections::BTreeSet::new();
        for e in &g.edges {
            assert!(
                seen.insert((e.a, e.b, e.kind)),
                "seed {seed}: duplicate edge"
            );
        }
        for e in g.edges.iter().filter(|e| e.kind == EdgeKind::Corr) {
            assert!(
                !seen.contains(&(e.a, e.b, EdgeKind::Ion))
                    && !seen.contains(&(e.a, e.b, EdgeKind::Isotope))
            );
        }
        // Keep the original byte check as well: only the ambiguity note may change.
        let original = text.replace(" (also fits NH3 loss)", "");
        assert_eq!(
            mzlab_core::budget::sha256_hex(original.as_bytes()),
            GOLD[got.len()]
        );
        got.push(mzlab_core::budget::sha256_hex(text.as_bytes()));
    }
    assert_eq!(
        got,
        [
            "f1dfb8188a5d5378b90cf41045080d5a8552fa6f9cf990009a44b621aec49e64",
            "9f2adec69d07e178707f14ad7a13f9e2c249c23ac539609bb355ee5d80f8e936",
            "460e6efdad9d0c65b0b7cf4c5846dda5d4e200e7f3063b8405e9ec8a48f545e0",
        ]
    );
}

const GOLD: [&str; 3] = [
    "554201e1ad3f2c9bcd5ed3c65186639832babed1dd4e14c091cdf5aa2ad239e1",
    "2e4a19a3ebbca334cce88e9ae5db7466cca8b8c6aa5cdd8d62cbab67ce8b06ff",
    "8726016f5f51e7dfa3eaed50986d9a359dd7ebcc04345058eec5e48b4a138e3f",
];

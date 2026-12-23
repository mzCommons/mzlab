//! Search quality of one library against held-out spectra (#6251): `cargo run --release -p mzlab-lib --example compare_builds -- LIB.mzlib QUERIES [ppm] [frag_da]` -> JSON.
//! QUERIES (any library format) must come from a laboratory that is not in LIB. A query is `present` when LIB has its compound (first InChIKey block) with a precursor in
//! the window and the same polarity, else `absent`: a good score is then a false positive. Same settings for every library, so two reports can be compared.
use mzlab_lib::libset::LibSet;
use mzlab_lib::matchres::{match_query, MatchParams};
use mzlab_lib::parse::{detect, parse_all};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::search::{Query, Tol};
use serde_json::json;

const LIMITS: [f64; 3] = [0.7, 0.8, 0.9];

#[derive(Default)]
struct Tally {
    queries: u32,
    /// The compound is first, or among the first three.
    first: u32,
    in_three: u32,
    /// Two compounds share the best score.
    tied: u32,
    score: f64,
    /// Best candidate at or above each of `LIMITS`: the right compound, another one.
    right: [u32; 3],
    wrong: [u32; 3],
    /// Best candidate at or above each of `LIMITS` without an InChIKey: right or wrong cannot be told.
    unknown: [u32; 3],
}

impl Tally {
    fn json(&self) -> serde_json::Value {
        json!({"queries": self.queries, "first": self.first, "in_three": self.in_three, "tied": self.tied,
               "mean_best_score": self.score / f64::from(self.queries.max(1)), "limits": LIMITS, "right_at_limit": self.right, "wrong_at_limit": self.wrong,
               "unknown_at_limit": self.unknown})
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: f64| a.get(i).map_or(d, |s| s.parse().unwrap());
    let (ppm, frag) = (num(2, 10.0), num(3, 0.01));
    let open = || Library::open(std::fs::read(&a[0]).unwrap(), CACHE_BYTES).unwrap();
    let mut held = std::collections::HashMap::<(String, i8), Vec<f64>>::new();
    let lib = open();
    for i in 0..lib.n_spectra() {
        let (m, l) = (lib.meta(i).unwrap(), lib.rec(i).unwrap());
        let key: String = m.inchikey.chars().take(14).collect();
        held.entry((key, l.pol)).or_default().push(l.prec);
    }
    let set = LibSet::new(vec![lib]).unwrap();
    let raw = std::fs::read(&a[1]).unwrap();
    let (specs, _) = parse_all(detect(&a[1], &raw[..raw.len().min(8192)]).unwrap(), &raw);
    let mut p = MatchParams::new(Tol::Ppm(ppm), frag.into(), 1);
    p.analogs = false;
    let (mut present, mut absent) = (Tally::default(), Tally::default());
    let t = std::time::Instant::now();
    let mut spent = std::time::Duration::ZERO;
    for s in &specs {
        let key: String = s.meta.inchikey.chars().take(14).collect();
        let Some(q) = Query::new(s.prec, s.pol, &s.mz, &s.it).filter(|_| key.len() == 14) else {
            continue;
        };
        let known = held
            .get(&(key.clone(), s.pol))
            .is_some_and(|v| v.iter().any(|m| (m - s.prec).abs() <= s.prec * ppm * 1e-6));
        let t1 = std::time::Instant::now();
        let r = match_query(&set, &q, &p).unwrap();
        spent += t1.elapsed();
        let c = &r.compounds;
        let tally = if known { &mut present } else { &mut absent };
        let score = |i: usize| c.get(i).map_or(0.0, |x| x.spectra[0].score);
        let right = c.first().is_some_and(|x| x.inchikey14 == key);
        tally.queries += 1;
        tally.first += u32::from(right);
        tally.in_three += u32::from(c.iter().take(3).any(|x| x.inchikey14 == key));
        tally.tied += u32::from(c.len() > 1 && score(0) - score(1) < 1e-9);
        tally.score += score(0);
        for (k, lim) in LIMITS.iter().enumerate() {
            let hit = u32::from(score(0) >= *lim);
            if right {
                tally.right[k] += hit;
            } else if c.first().is_some_and(|x| x.inchikey14.len() != 14) {
                tally.unknown[k] += hit;
            } else {
                tally.wrong[k] += hit;
            }
        }
    }
    let n = present.queries + absent.queries;
    println!(
        "{}",
        json!({"schema": "library-build-comparison/1", "ppm": ppm, "frag_da": frag, "present": present.json(), "absent": absent.json(),
               "search_ms_mean": spent.as_secs_f64() * 1e3 / f64::from(n.max(1)), "total_s": t.elapsed().as_secs_f64()})
    );
}

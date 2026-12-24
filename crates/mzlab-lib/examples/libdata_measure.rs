//! Measures of a spectral library that change with what the format leaves out (#5742). JSON on stdout.
//! `cargo run --release -p mzlab-lib --example libdata_measure -- loss RECORDS.txt PACKAGE.mzlib`: MassBank records against the peaks a package stores
//! (m/z error, peaks left out), then leave-one-out identity search with other storage choices (exact numbers, no noise cut, no merge, top 30 peaks).
//! `... -- speed PACKAGE.mzlib [N_QUERIES]`: open, first and warm query of a complete or slim package; peak memory of the process.
use mzlab_lib::clean::{clean, CleanOpts};
use mzlab_lib::flash::{flash_top, FlashAcc, FlashMode};
use mzlab_lib::io::FileIo;
use mzlab_lib::parse::{detect, parse_all};
use mzlab_lib::prep::Scorer;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::scores::Spec;
use mzlab_lib::search::{analogs, identity, AnalogOpts, IdentityOpts, Query, Tol};
use mzlab_lib::spec::Spectrum;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

const PREC_PPM: f64 = 10.0;
const FRAG_DA: f64 = 0.01;
/// The storage choices compared: `stored` is the package as it is; every other one changes a single step of it.
const ARMS: [&str; 6] = [
    "stored",
    "exact",
    "no_noise_cut",
    "no_merge",
    "top30",
    "top10",
];

fn open(path: &str) -> Library<FileIo> {
    let f = std::fs::File::open(path).expect("package");
    Library::open(FileIo::new(f), CACHE_BYTES).expect("open")
}

fn quantile(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    let last = v.len().saturating_sub(1);
    v.get((last as f64 * q).round() as usize)
        .copied()
        .unwrap_or(f64::NAN)
}

/// Median, 99th percentile and maximum.
fn spread(mut v: Vec<f64>) -> Value {
    json!({"n": v.len(), "p50": quantile(&mut v, 0.5), "p99": quantile(&mut v, 0.99), "max": quantile(&mut v, 1.0)})
}

fn unit(prec: f64, mz: Vec<f64>, it: Vec<f64>) -> Spec {
    let mx = it.iter().copied().fold(0.0, f64::max);
    let it = it.iter().map(|v| v / mx).collect();
    Spec { mz, it, prec }
}

fn cleaned(s: &Spectrum, o: &CleanOpts) -> Spec {
    let (mz, it) = clean(s.prec, &s.mz, &s.it, o);
    unit(s.prec, mz, it)
}

/// The spectrum as the format stores it: m/z in 1e-5 Da, intensity in 1/65535 of the highest peak (at least 1).
fn as_stored(s: &Spec) -> Spec {
    let mz = s.mz.iter().map(|m| (m * 1e5).round() / 1e5).collect();
    let it =
        s.it.iter()
            .map(|v| (v * 65535.0).round().max(1.0) / 65535.0);
    Spec {
        mz,
        it: it.collect(),
        prec: s.prec,
    }
}

fn arms(s: &Spectrum) -> [Spec; ARMS.len()] {
    let d = CleanOpts::default();
    let exact = cleaned(s, &d);
    let with = |o: CleanOpts| as_stored(&cleaned(s, &o));
    [
        as_stored(&exact),
        exact,
        with(CleanOpts { noise: 0.0, ..d }),
        with(CleanOpts {
            centroid_da: 0.0,
            ..d
        }),
        with(CleanOpts { max_peaks: 30, ..d }),
        with(CleanOpts { max_peaks: 10, ..d }),
    ]
}

fn key14(s: &Spectrum) -> &str {
    s.meta.inchikey.get(..14).unwrap_or("")
}

/// Charge written in the adduct (`[M+2H]2+`), 1 when it states none.
fn charge(s: &Spectrum) -> u32 {
    s.meta
        .adduct
        .rsplit(']')
        .next()
        .and_then(|t| t.trim_matches(['+', '-', '*']).parse().ok())
        .unwrap_or(1)
}

/// The contributor in a MassBank accession (`MSBNK-Contributor-ID`).
fn source(s: &Spectrum) -> &str {
    s.meta.accession.split('-').nth(1).unwrap_or("")
}

/// How the peaks of the package differ from those of the records it was made from.
fn fidelity(recs: &[Spectrum], lib: &Library<FileIo>) -> Value {
    let by_acc: HashMap<&str, &Spectrum> = recs
        .iter()
        .map(|s| (s.meta.accession.as_str(), s))
        .collect();
    let (mut found, mut same) = (0, 0);
    let (mut round_ppm, mut near_ppm, mut prec_ppm) = (vec![], vec![], vec![]);
    let (mut raw, mut stored, mut near_prec, mut weak, mut merged) = (0, 0, 0, 0, 0);
    let mut capped = 0;
    for i in 0..lib.n_spectra() {
        let m = lib.meta(i).expect("meta");
        let Some(s) = by_acc.get(m.accession.as_str()) else {
            continue;
        };
        found += 1;
        let (mz, it) = lib.peaks(i).expect("peaks");
        let exact = cleaned(s, &CleanOpts::default());
        let ours = as_stored(&exact);
        let eq = ours.mz.len() == mz.len()
            && ours.mz.iter().zip(&mz).all(|(a, b)| (a - b).abs() < 1.5e-5)
            && ours.it.iter().zip(&it).all(|(a, b)| (a - b).abs() < 2e-5);
        same += eq as usize;
        if eq {
            round_ppm.extend(
                exact
                    .mz
                    .iter()
                    .zip(&mz)
                    .map(|(a, b)| ((a - b) / a * 1e6).abs()),
            );
        }
        let rec = lib.rec(i).expect("record");
        prec_ppm.push(((rec.prec - s.prec) / s.prec * 1e6).abs());
        // each stored peak against the nearest peak of the record: a merged peak lies between the ones it came from
        near_ppm.extend(mz.iter().map(|a| {
            let d =
                s.mz.iter()
                    .map(|b| (a - b).abs())
                    .fold(f64::INFINITY, f64::min);
            d / a * 1e6
        }));
        let below: Vec<f64> =
            s.mz.iter()
                .zip(&s.it)
                .filter(|(m, _)| **m < s.prec - 1.6)
                .map(|(_, i)| *i)
                .collect();
        let mx = below.iter().copied().fold(0.0, f64::max);
        let strong = below.iter().filter(|i| **i >= 0.01 * mx).count();
        raw += s.mz.len();
        stored += mz.len();
        near_prec += s.mz.len() - below.len();
        weak += below.len() - strong;
        merged += strong.saturating_sub(mz.len());
        capped += (mz.len() >= mzlab_lib::clean::MAX_PEAKS) as usize;
    }
    let far = near_ppm.iter().filter(|v| **v > 5.0).count();
    json!({
        "records_in_package": found, "same_as_rebuilt": same, "precursor_ppm": spread(prec_ppm),
        "rounding_ppm": spread(round_ppm), "nearest_record_peak_ppm": spread(near_ppm), "peaks_over_5_ppm": far,
        "peaks": {"records": raw, "package": stored, "left_out_near_precursor": near_prec, "left_out_below_1_percent": weak,
            "merged_within_0.05_da": merged, "spectra_at_the_500_cap": capped},
    })
}

#[derive(Default, Clone)]
struct Tally {
    n: usize,
    // per arm: truth in the first 1, 3 and 10 compounds
    hit: [[usize; 3]; ARMS.len()],
    /// Correct first compound gained and lost against `stored`.
    gained: [usize; ARMS.len()],
    lost: [usize; ARMS.len()],
    d_entropy: [Vec<f64>; ARMS.len()],
    d_cosine: [Vec<f64>; ARMS.len()],
}

impl Tally {
    fn json(self) -> Value {
        let rate = |v: usize| v as f64 / self.n.max(1) as f64;
        let mut arms = serde_json::Map::new();
        let (mut de, mut dc) = (self.d_entropy.into_iter(), self.d_cosine.into_iter());
        for (k, name) in ARMS.iter().enumerate() {
            let [a, b, c] = self.hit[k];
            arms.insert(
                (*name).into(),
                json!({"top1": rate(a), "top3": rate(b), "top10": rate(c), "gained": self.gained[k], "lost": self.lost[k],
                    "entropy_change": spread(de.next().unwrap_or_default()), "cosine_change": spread(dc.next().unwrap_or_default())}),
            );
        }
        json!({"queries": self.n, "arms": arms})
    }

    fn merge(&mut self, o: Tally) {
        self.n += o.n;
        for k in 0..ARMS.len() {
            for j in 0..3 {
                self.hit[k][j] += o.hit[k][j];
            }
            self.gained[k] += o.gained[k];
            self.lost[k] += o.lost[k];
            self.d_entropy[k].extend(&o.d_entropy[k]);
            self.d_cosine[k].extend(&o.d_cosine[k]);
        }
    }
}

/// Searches record `q` in the other records. `None` when the answer is not a choice: no other record of the compound, or no other compound at the precursor.
fn search_one(
    recs: &[Spectrum],
    specs: &[[Spec; ARMS.len()]],
    order: &[usize],
    q: usize,
    other_source: bool,
    t: &mut Tally,
) -> Option<()> {
    let s = &recs[q];
    let w = s.prec * PREC_PPM * 1e-6;
    let from = order.partition_point(|&i| recs[i].prec < s.prec - w);
    let cands: Vec<usize> = order[from..]
        .iter()
        .copied()
        .take_while(|&i| recs[i].prec <= s.prec + w)
        .filter(|&i| i != q && !key14(&recs[i]).is_empty())
        .filter(|&i| !other_source || source(&recs[i]) != source(s))
        .collect();
    let truth = key14(s);
    let known = cands.iter().any(|&i| key14(&recs[i]) == truth);
    if truth.is_empty() || !known || cands.iter().all(|&i| key14(&recs[i]) == truth) {
        return None;
    }
    t.n += 1;
    let mut first = [false; ARMS.len()];
    let mut base: Vec<(f64, f64)> = vec![];
    for k in 0..ARMS.len() {
        // the query is prepared as the library is, except for the caps, which only packages have
        let query = &specs[q][if k >= 4 { 0 } else { k }];
        let mut sc = Scorer::new(query);
        let mut best: BTreeMap<&str, f64> = BTreeMap::new();
        for (c, &i) in cands.iter().enumerate() {
            let r = sc.score(query, &specs[i][k], FRAG_DA);
            if k == 0 {
                base.push((r.entropy, r.cosine));
            } else {
                t.d_entropy[k].push((r.entropy - base[c].0).abs());
                t.d_cosine[k].push((r.cosine - base[c].1).abs());
            }
            let e = best.entry(key14(&recs[i])).or_insert(-1.0);
            *e = e.max(r.entropy);
        }
        let mine = best[truth];
        // a tie with another compound counts against the truth
        let rank = best
            .iter()
            .filter(|(c, v)| **c != truth && **v >= mine)
            .count();
        for (j, top) in [1, 3, 10].into_iter().enumerate() {
            t.hit[k][j] += (rank < top) as usize;
        }
        first[k] = rank == 0;
        t.gained[k] += (first[k] && !first[0]) as usize;
        t.lost[k] += (!first[k] && first[0]) as usize;
    }
    Some(())
}

fn recall(recs: &[Spectrum], pick: impl Fn(&Spectrum) -> bool + Sync, other_source: bool) -> Value {
    let specs: Vec<_> = recs.iter().map(arms).collect();
    let mut order: Vec<usize> = (0..recs.len()).collect();
    order.sort_by(|&a, &b| recs[a].prec.total_cmp(&recs[b].prec));
    let n = std::thread::available_parallelism().map_or(1, |v| v.get());
    let mut all = Tally::default();
    std::thread::scope(|sc| {
        let work = |from: usize| {
            let mut t = Tally::default();
            for q in (from..recs.len()).step_by(n).filter(|&q| pick(&recs[q])) {
                search_one(recs, &specs, &order, q, other_source, &mut t);
            }
            t
        };
        let hs: Vec<_> = (0..n).map(|k| sc.spawn(move || work(k))).collect();
        for h in hs {
            all.merge(h.join().expect("worker"));
        }
    });
    all.json()
}

fn loss(records: &str, package: &str) -> Value {
    let b = std::fs::read(records).expect("records");
    let (all, stats) = parse_all(detect(records, &b).expect("format"), &b);
    let n = all.len();
    let recs: Vec<Spectrum> = all
        .into_iter()
        .filter(|s| s.prec > 0.0 && !cleaned(s, &CleanOpts::default()).mz.is_empty())
        .collect();
    json!({
        "records": n, "dropped_by_parser": stats.dropped, "without_peaks_or_precursor": n - recs.len(),
        "fidelity": fidelity(&recs, &open(package)),
        "any_source": recall(&recs, |_| true, false),
        "other_source": recall(&recs, |_| true, true),
        "charge_2_or_more": recall(&recs, |s| charge(s) >= 2, false),
    })
}

fn peak_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

/// First call, then median and slowest-of-100 of the others, in ms.
fn timed(qs: &[Query], mut f: impl FnMut(&Query)) -> Value {
    let mut ms: Vec<f64> = qs
        .iter()
        .map(|q| {
            let t = Instant::now();
            f(q);
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    let first = ms.remove(0);
    json!({"first": first, "p50": quantile(&mut ms, 0.5), "p99": quantile(&mut ms, 0.99)})
}

fn speed(package: &str, n: usize) -> Value {
    let t = Instant::now();
    let lib = open(package);
    let opened = t.elapsed().as_secs_f64() * 1e3;
    let step = (lib.n_spectra() as usize / n).max(1);
    // the queries come from a second handle, so the caches of `lib` stay cold
    let other = open(package);
    let qs: Vec<Query> = (0..n)
        .map(|k| ((k * 7919) % n * step) as u32)
        .filter_map(|i| {
            let (r, p) = (other.rec(i).ok()?, other.peaks(i).ok()?);
            Query::new(r.prec, r.pol, &p.0, &p.1)
        })
        .collect();
    drop(other);
    let o = |pol| IdentityOpts {
        prec_tol: Tol::Ppm(PREC_PPM),
        frag_da: FRAG_DA,
        pol,
        top: 10,
    };
    let ident = timed(&qs, |q| {
        identity(&lib, q, &o(q.pol)).expect("identity");
    });
    let after_identity = peak_mb();
    // every spectrum of the polarity, whatever the precursor: by the fragment index when the file has it, else by reading all the peaks
    let mut acc = FlashAcc::new();
    let whole = |q: &Query| lib.ranges(q.pol, 0.0, 1e6).expect("ranges");
    let any = if lib.is_indexed() {
        timed(&qs, |q| {
            let r = whole(q);
            flash_top(
                &lib,
                q,
                FlashMode::Open,
                FRAG_DA,
                &r,
                &mut acc,
                Some(10),
                |_| true,
            )
            .expect("flash");
        })
    } else {
        timed(&qs[..qs.len().min(20)], |q| {
            let mut sc = Scorer::new(&q.spec);
            let mut s = Spec::default();
            let mut best = 0.0f64;
            for i in whole(q).into_iter().flatten() {
                lib.peaks_into(i, &mut s.mz, &mut s.it).expect("peaks");
                best = best.max(sc.score(&q.spec, &s, FRAG_DA).entropy);
            }
            std::hint::black_box(best);
        })
    };
    let analog = lib.is_indexed().then(|| {
        timed(&qs, |q| {
            analogs(&lib, q, &AnalogOpts::default()).expect("analogs");
        })
    });
    json!({"spectra": lib.n_spectra(), "indexed": lib.is_indexed(), "queries": qs.len(), "open_ms": opened, "identity_ms": ident,
        "peak_mb_after_identity": after_identity, "any_precursor_ms": any, "analogs_ms": analog, "peak_mb": peak_mb()})
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let out = match a[..] {
        ["loss", records, package] => loss(records, package),
        ["speed", package] => speed(package, 500),
        ["speed", package, n] => speed(package, n.parse().expect("N_QUERIES")),
        _ => panic!("usage: loss RECORDS.txt PACKAGE.mzlib | speed PACKAGE.mzlib [N_QUERIES]"),
    };
    println!("{}", serde_json::to_string_pretty(&out).expect("json"));
}

//! Build-time merging of duplicates (`BuildOpts::dedup`): repeats of the same compound, polarity, precursor and top peaks are left out once,
//! everything else stays, and a build without the option is the same as before.
use mzlab_lib::build::{build_in_memory, BuildOpts, Builder};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};

fn spec(name: &str, ik: &str, pol: i8, prec: f64, peaks: &[(f64, f64)], acc: &str) -> Spectrum {
    Spectrum {
        prec,
        pol,
        mz: peaks.iter().map(|p| p.0).collect(),
        it: peaks.iter().map(|p| p.1).collect(),
        meta: Meta {
            name: name.into(),
            inchikey: ik.into(),
            accession: acc.into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
        isolation: None,
    }
}

const IK_A: &str = "AAAAAAAAAAAAAA-BBBBBBBBBB-N";
const IK_B: &str = "CCCCCCCCCCCCCC-BBBBBBBBBB-N";
const PEAKS: &[(f64, f64)] = &[
    (91.054, 100.0),
    (119.049, 40.0),
    (137.06, 25.0),
    (65.039, 10.0),
];

fn set() -> Vec<Spectrum> {
    vec![
        spec("Alpha", IK_A, 1, 180.1019, PEAKS, "A1"),
        // the same spectrum again, from another source: tiny intensity and m/z noise below the key's resolution
        spec(
            "alpha",
            IK_A,
            1,
            180.10192,
            &[
                (91.0541, 99.0),
                (119.049, 41.0),
                (137.0601, 25.0),
                (65.039, 10.0),
            ],
            "A2",
        ),
        // same compound, other polarity: kept
        spec("Alpha", IK_A, -1, 178.0873, PEAKS, "A3"),
        // same compound, other fragments (another energy): kept
        spec(
            "Alpha",
            IK_A,
            1,
            180.1019,
            &[(77.039, 100.0), (91.054, 60.0), (105.07, 20.0)],
            "A4",
        ),
        // another compound with the same spectrum: kept
        spec("Beta", IK_B, 1, 180.1019, PEAKS, "B1"),
        // no InChIKey: the name decides
        spec("Gamma  acid", "", 1, 250.2, PEAKS, "G1"),
        spec("gamma acid", "", 1, 250.2, PEAKS, "G2"),
        // neither InChIKey nor name: never merged
        spec("", "", 1, 300.3, PEAKS, "N1"),
        spec("", "", 1, 300.3, PEAKS, "N2"),
    ]
}

fn accessions(b: &[u8]) -> Vec<String> {
    let lib = Library::open(b, CACHE_BYTES).unwrap();
    lib.verify().unwrap();
    let mut v: Vec<String> = (0..lib.n_spectra())
        .map(|i| lib.meta(i).unwrap().accession)
        .collect();
    v.sort();
    v
}

#[test]
fn repeats_are_left_out_once_and_the_first_one_stays() {
    let opts = BuildOpts {
        dedup: true,
        ..BuildOpts::default()
    };
    let mut builder = Builder::new(Vec::<u8>::new(), opts);
    for s in set() {
        builder.add(&s).unwrap();
    }
    assert_eq!(builder.merged(), 2);
    let mut b = Vec::new();
    let info = builder.finish(&mut b).unwrap();
    assert_eq!(info.n_spectra, 7);
    assert_eq!(accessions(&b), ["A1", "A3", "A4", "B1", "G1", "N1", "N2"]);
}

#[test]
fn without_the_option_nothing_is_merged_and_the_bytes_do_not_change() {
    let (plain, info) = build_in_memory(&set(), BuildOpts::default()).unwrap();
    assert_eq!(info.n_spectra, 9);
    // a set with no repeats gives the same bytes with or without the option
    let unique: Vec<Spectrum> = set()
        .into_iter()
        .filter(|s| !matches!(s.meta.accession.as_str(), "A2" | "G2" | "N2"))
        .collect();
    let on = BuildOpts {
        dedup: true,
        ..BuildOpts::default()
    };
    assert_eq!(
        build_in_memory(&unique, on).unwrap().0,
        build_in_memory(&unique, BuildOpts::default()).unwrap().0
    );
    assert_eq!(accessions(&plain).len(), 9);
}

/// `near_dup`: the same compound and precursor with a similar spectrum (a repeated energy) is left out, a different spectrum stays,
/// and the peak cap of `set_max_peaks` applies to what is added after it.
#[test]
fn near_repeats_are_left_out_and_the_peak_cap_applies_after_it_is_set() {
    let noisy: Vec<(f64, f64)> = PEAKS
        .iter()
        .copied()
        .chain([(100.2, 3.0), (110.3, 2.5), (120.4, 2.0)])
        .collect();
    let set = vec![
        spec("Alpha", IK_A, 1, 180.1019, PEAKS, "A1"),
        // another energy of the same record: the same ions, other proportions (entropy similarity well above 0.9)
        spec(
            "Alpha",
            IK_A,
            1,
            180.1019,
            &[
                (91.054, 80.0),
                (119.049, 100.0),
                (137.06, 28.0),
                (65.039, 10.0),
                (66.1, 3.0),
            ],
            "A2",
        ),
        // a different spectrum of the same precursor: kept
        spec(
            "Alpha",
            IK_A,
            1,
            180.1019,
            &[(77.039, 100.0), (105.07, 60.0), (151.1, 20.0)],
            "A3",
        ),
        // the same compound at another precursor (another adduct): kept
        spec("Alpha", IK_A, 1, 202.0838, PEAKS, "A4"),
    ];
    let build = |near: bool| {
        let mut b = Builder::new(
            Vec::<u8>::new(),
            BuildOpts {
                dedup: true,
                near_dup: near,
                ..BuildOpts::default()
            },
        );
        for s in &set {
            b.add(s).unwrap();
        }
        let m = b.merged();
        let mut out = Vec::new();
        b.finish(&mut out).unwrap();
        (m, accessions(&out))
    };
    let want = |m: u64, v: &[&str]| (m, v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    // exact rule: A2 has other ions than A1, so it stays; the near rule drops it
    assert_eq!(build(false), want(0, &["A1", "A2", "A3", "A4"]));
    assert_eq!(build(true), want(1, &["A1", "A3", "A4"]));

    let mut b = Builder::new(Vec::<u8>::new(), BuildOpts::default());
    b.add(&spec("Whole", IK_A, 1, 180.1019, &noisy, "W1"))
        .unwrap();
    b.set_max_peaks(4);
    b.add(&spec("Cut", IK_B, 1, 181.1, &noisy, "C1")).unwrap();
    let mut out = Vec::new();
    b.finish(&mut out).unwrap();
    let lib = Library::open(out.as_slice(), CACHE_BYTES).unwrap();
    let n: Vec<(String, usize)> = (0..lib.n_spectra())
        .map(|i| {
            (
                lib.meta(i).unwrap().accession,
                lib.rec(i).unwrap().n_peaks as usize,
            )
        })
        .collect();
    assert_eq!(n, [("W1".to_string(), 7), ("C1".to_string(), 4)]);
}

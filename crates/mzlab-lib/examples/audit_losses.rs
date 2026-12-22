//! Local, read-only package audit before duplicate removal. Run once per filtered
//! source and polarity: cargo run --release -p mzlab-lib --example audit_losses -- FILE [PEAK_CAP]
//! Use 30 for the published GNPS input. The default is the builder's standard cap.
//! Counts begin at parser output. Raw line losses belong to the source ledger.
//! Each stage counts what survives, so subtract adjacent rows, never sum them.
//! Rounding that moves a mass without losing a peak is reported separately.

use mzlab_lib::{
    clean::{clean, dequant_mz, quant_mz, CleanOpts, MAX_MZ, MAX_PEAKS},
    parse::{detect, Parser},
    spec::Spectrum,
};
use serde_json::{json, Value};
use std::io::{Read, Seek};

const STAGES: [&str; 8] = [
    "parsed",
    "valid",
    "precursor",
    "noise",
    "centroid",
    "cap",
    "mass_grid",
    "accepted",
];

#[derive(Default)]
struct Audit {
    counts: [(u64, u64); STAGES.len()],
    moved: u64,
    changed: u64,
}

impl Audit {
    fn add(&mut self, s: &Spectrum, opts: CleanOpts) {
        // Replay prefixes from the same input. In particular the noise threshold
        // must be computed after removing the precursor, not on the raw maximum.
        let mut prefix = CleanOpts {
            precursor_removal_da: 0.0,
            noise: 0.0,
            centroid_da: 0.0,
            max_peaks: usize::MAX,
        };
        let len = |o: &CleanOpts| clean(s.prec, &s.mz, &s.it, o).0.len();
        let valid = len(&prefix);
        prefix.precursor_removal_da = opts.precursor_removal_da;
        let precursor = len(&prefix);
        prefix.noise = opts.noise;
        let noise = len(&prefix);
        prefix.centroid_da = opts.centroid_da;
        let (mut masses, _) = clean(s.prec, &s.mz, &s.it, &prefix);
        let centroid = masses.len();
        if centroid > opts.max_peaks {
            masses = clean(s.prec, &s.mz, &s.it, &opts).0;
        }
        let cap = masses.len();
        // As in Builder::add, consecutive equal grid coordinates become one peak.
        masses.retain(|m| *m < MAX_MZ);
        let mut grid = Vec::with_capacity(masses.len());
        for m in masses {
            let key = quant_mz(m);
            self.moved += u64::from(dequant_mz(key) != m);
            grid.push(key);
        }
        grid.dedup();
        let accepted =
            if (s.prec > 0.0 || (s.prec == 0.0 && (s.ei || s.ri.is_some()))) && s.prec < MAX_MZ {
                grid.len()
            } else {
                0
            };
        let sizes = [
            s.mz.len(),
            valid,
            precursor,
            noise,
            centroid,
            cap,
            grid.len(),
            accepted,
        ];
        for ((spectra, peaks), n) in self.counts.iter_mut().zip(sizes) {
            *spectra += u64::from(n > 0);
            *peaks += n as u64;
        }
        self.changed += u64::from(accepted != s.mz.len());
    }
}

fn audit(
    mut input: impl Read + Seek,
    name: &str,
    cap: usize,
) -> Result<Value, Box<dyn std::error::Error>> {
    if !(1..=MAX_PEAKS).contains(&cap) {
        return Err("peak cap outside the package range".into());
    }
    let opts = CleanOpts {
        max_peaks: cap,
        ..CleanOpts::default()
    };
    let mut buf = vec![0; 1 << 20];
    let n = input.read(&mut buf[..8192])?;
    let format = detect(name, &buf[..n]).map_err(|_| "unsupported library format")?;
    input.rewind()?;
    let mut totals = Audit::default();
    let stats = {
        let mut parser = Parser::new(format, |s| totals.add(&s, opts));
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            parser.push(&buf[..n]);
        }
        parser.end();
        parser.stats
    };
    let stages: Vec<_> = STAGES
        .iter()
        .zip(totals.counts)
        .map(|(stage, (spectra, peaks))| json!({"stage":stage,"spectra":spectra,"peaks":peaks}))
        .collect();
    Ok(json!({
        "schema":"library-cleaning-audit/1", "peak_cap":cap,
        "parser":{"dropped":stats.dropped,"no_precursor":stats.no_prec,"no_peaks":stats.no_peaks,
                  "broken":stats.broken,"truncated_records":stats.cut},
        "stages":stages,"masses_changed_by_rounding":totals.moved,
        "spectra_with_fewer_peaks":totals.changed
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or("expected FILE [PEAK_CAP]")?;
    let cap = args
        .next()
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(MAX_PEAKS);
    if args.next().is_some() {
        return Err("expected FILE [PEAK_CAP]".into());
    }
    let report = audit(std::fs::File::open(&name)?, &name, cap)?;
    println!("{report}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn cumulative_counts_and_parser_rejections() {
        let data = b"BEGIN IONS\nPEPMASS=200\n50 100\n50.01 20\n60 0.5\n70 10\n199 50000\nEND IONS\nBEGIN IONS\nPEPMASS=200\n199 1\nEND IONS\nBEGIN IONS\n70 1\nEND IONS\n";
        let r = audit(Cursor::new(data), "private.mgf", 1).unwrap();
        assert!(!r.to_string().contains("private"));
        assert_eq!(r["parser"]["no_precursor"], 1);
        let stages = r["stages"].as_array().unwrap();
        for (row, expected) in stages.iter().zip([6, 6, 4, 3, 2, 1, 1, 1]) {
            assert_eq!(row["peaks"], expected);
        }
        assert_eq!(stages[1]["spectra"], 2);
        assert_eq!(stages[2]["spectra"], 1);
        assert_eq!(r["spectra_with_fewer_peaks"], 2);
        assert!(audit(Cursor::new(data), "a.mgf", 0).is_err());
        assert!(audit(Cursor::new(data), "a.mgf", MAX_PEAKS + 1).is_err());
    }

    #[test]
    fn grid_collisions_and_an_invalid_precursor_have_separate_counts() {
        let mut a = Audit::default();
        let opts = CleanOpts {
            centroid_da: 0.0,
            ..Default::default()
        };
        let mut s = Spectrum {
            ei: true,
            mz: vec![80.000001, 80.000002],
            it: vec![1.0, 1.0],
            ..Default::default()
        };
        a.add(&s, opts);
        assert_eq!(a.counts[5], (1, 2));
        assert_eq!(a.counts[7], (1, 1));
        assert_eq!(a.moved, 2);
        s.prec = MAX_MZ;
        a.add(&s, opts);
        assert_eq!(a.counts[6], (2, 2));
        assert_eq!(a.counts[7], (1, 1));
    }
}

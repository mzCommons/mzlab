//! Labelled text files with invented numbers (docs/agenti/jcamp.md).
#![allow(dead_code)]

/// Every file, under the name it opens with.
pub fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("profile.jpf", jpf()),
        ("profile.jsp", jpf()),
        ("library.jdx", library()),
        ("series.jdx", series()),
    ]
}

/// The points of the peak at `centre`: seven, 0.01 apart.
fn peak(centre: f64, height: f64) -> Vec<(f64, f64)> {
    let shape = [0.0, 0.1, 0.6, 1.0, 0.6, 0.1, 0.0];
    let at = |(i, s): (usize, &f64)| (centre + (i as f64 - 3.0) * 0.01, s * height);
    shape.iter().enumerate().map(at).collect()
}

/// The points of `jpf`.
pub fn profile() -> Vec<(f64, f64)> {
    [peak(100.0, 500.0), peak(200.5, 2000.0), peak(321.25, 40.0)].concat()
}

/// A spectrum as MassCenter of JEOL exports it: one profile, tabs between the numbers.
pub fn jpf() -> Vec<u8> {
    let points = profile();
    let mut t = String::from(
        "##JEOL-DX=2.00\r\n##DATA TYPE=Mass Profile Spectrum\r\n##SAMPLE NAME=Mix 1\r\n##OWNER=Nobody\r\n##MEASUREMENT DATE=2020/01/02,03:04\r\n\
         ##SPECTROMETER=JMS-T999\r\n##IONIZATION MODE=FI+(eiFi)\r\n##IONIZATION POLARITY=+\r\n##RETENTION TIME=7.500000 min\r\n##SCAN LAW=TOF\r\n",
    );
    t += &format!("##NPOINTS={}\r\n##DATA=\r\n", points.len());
    for (x, y) in points {
        t += &format!("{x:.6}\t{y:.3}\r\n");
    }
    (t + "##END=\r\n").into_bytes()
}

/// The peaks of the spectrum `k` of `library`, by m/z.
pub fn peaks(k: usize) -> Vec<(f64, f64)> {
    let base = 50.0 + 10.0 * k as f64;
    (0..4 + k)
        .map(|i| (base + 7.5 * i as f64, 10.0 + ((i * 37 + k) % 90) as f64))
        .collect()
}

pub const LIBRARY: usize = 5;

/// A library: a spectrum in each block, the highest peak first.
pub fn library() -> Vec<u8> {
    let mut t = String::new();
    for k in 0..LIBRARY {
        let mut p = peaks(k);
        p.sort_by(|a, b| b.1.total_cmp(&a.1));
        t += &format!(
            "##TITLE=Invented {k}\n##JCAMP-DX=5.00 $$ a comment\n##DATA TYPE=MASS SPECTRUM\n##DATA CLASS=PEAK TABLE\n##ORIGIN=Nowhere\n##MOLFORM=C{k}\n\
             ##XUNITS=M/Z\n##YUNITS=RELATIVE ABUNDANCE\n##NPOINTS={}\n##PEAK TABLE=(XY..XY)\n",
            p.len()
        );
        for two in p.chunks(2) {
            let words: Vec<String> = two.iter().map(|(x, y)| format!("{x},{y}")).collect();
            t += &(words.join(" ") + "\n");
        }
        t += "##END=\n";
    }
    t.into_bytes()
}

/// Some scans of a run in one block: the labels of the run once, then number, time in seconds and points of each scan. The masses and intensities have a factor.
pub fn series() -> Vec<u8> {
    let mut t = String::from(
        "\u{FEFF}##TITLE=Run 7\n##JCAMP-DX=6.00\n##DATA TYPE=MASS SPECTRUM\n##.SPECTROMETER TYPE=QUADRUPOLE\n##.IONIZATION MODE=ESI-\n##$NOTE=two\nlines\n##XFACTOR=0.1\n##YFACTOR=2\n",
    );
    for k in 0..4 {
        t += &format!("##SCAN NUMBER={}\n##RETENTION TIME={}\n##NPOINTS=2\n##XYDATA=(XY..XY)\n1000; {}\n{}; 5\n", k + 1, 30 * (k + 1), 100 + k, 2000 + k);
    }
    (t + "##END\n").into_bytes()
}

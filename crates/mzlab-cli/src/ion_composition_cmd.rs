//! `mzlab-cli ion formula MZ [--spectrum FILE|-] [--ms2 FILE] [--set NAME=VALUE...] [--out PATH]`: the formulas that fit an exact m/z, with the spectrum
//! prepared by the engine (centroiding, S/N cut, observed M+1/M and M+2/M, minimum fit). The JSON of `api/composition` (`mzlab_core::comproute`), byte for
//! byte what the page and the app show for the same raw spectrum and parameters.

use std::path::PathBuf;

use mzlab_core::routes::Query;

use crate::plain::peaks_in;
use crate::Outcome;

/// The names `--set` takes: the query keys of the route.
const NAMES: &[&str] = &[
    "ion", "z", "tol", "unit", "max", "n", "rdb", "elements", "rules", "parent", "m1", "m2",
    "isotol", "r200", "sppm", "sint", "imin", "inoise", "fppm", "norm", "w", "cent", "sn",
    "minfit", "otol", "isoc",
];

pub const HELP: &str = "mzlab-cli ion formula: the elemental compositions that fit an exact m/z, as JSON (candidates, never an identification).

usage: mzlab-cli ion formula MZ [--spectrum FILE|-] [--ms2 FILE] [--set NAME=VALUE...] [--json] [--out PATH]

  MZ             the exact m/z of the ion
  --spectrum F   the RAW spectrum around the ion, one `mz intensity` pair per line or the spectrum/1 JSON of `mzlab-cli spectrum
                 get` (- = standard input); the engine centroids and cuts it, reads
                 the isotope peaks (-0.5 to +6.5 Da, wider with Cl, Br, Se) for the isotope score and measures M+1/M and M+2/M.
                 With a spectrum or MS2 each result has score {mass, iso, frag, plausibility, total}: plausibility (0-1) is lower for
                 many P, S, Cl, Br, F atoms or many N, O per carbon, and total is the fit multiplied by it; no candidate is removed
                 (with three F or more, the F atoms take 0.12 off the total at most, so plausibility then depends on the fit)
  --ms2 FILE     the MS2 spectrum of the ion, same format: the fragment constraint (the S/N cut applies to it too)
  --set NAME=V   ion (default [M+H]+; [M+NH4]+ [M+Na]+ [M+K]+ [M+H-H2O]+ [M-H]- [M+Cl]- [M+HCOO]- [M+CH3COO]- M+. M-. [M]+ [M]-), z (2 with [M+H]+ = [M+2H]2+), tol (5), unit (ppm|mda), max (10), n (none|even|odd), rdb (-1,100), elements (C:0-60,...), rules (HC,NC,...),
                 parent, cent (file|max), sn (0 = no cut: peaks under sn x median are dropped), minfit (0: drop candidates under that % of fit),
                 otol (0.006 Da: window of the isotope peaks), isoc (1: compare the measured M+1/M, M+2/M with each candidate), m1, m2 (set them
                 yourself), r200, sppm, sint, imin, inoise, fppm, norm, w, isotol (score settings of the isotope panel)
  --json         the only format (accepted so that the command reads like the others)
  --out PATH     write there instead of the standard output

The answer is {mz, charge, tol, unit, ion, n_candidates, results: [...], prep}: `prep` names what was applied (cent, sn, noise = the median that sn was
multiplied by, minfit, otol, n_raw, n_centroid, n_kept, n_obs, m1, m2, iso_check, n_ms2, n_ms2_kept, ms2_noise); it appears only
when a spectrum or a preparation setting is given; with minfit above 0 the answer also has n_dropped_minfit. Exit codes: 2 a bad option, number or request; 4 a spectrum file that cannot be read; 6 --out.";

/// The text the route reads: a spectrum document becomes its `mz intensity` lines, plain text goes as it is. A text with no peak in it is
/// refused: the route would answer as if no spectrum had been given.
fn read(path: &str) -> Result<String, Outcome> {
    let t = peaks_in::text(path)?;
    if let Some(p) = peaks_in::of_json(&t) {
        return Ok(p?.iter().map(|(m, y)| format!("{m} {y}\n")).collect());
    }
    if t.trim().is_empty()
        || t.lines()
            .any(|l| peaks_in::peaks(l).is_ok_and(|p| !p.is_empty()))
    {
        return Ok(t);
    }
    peaks_in::peaks(&t).map(|_| t)
}

/// The options as (query pairs, m/z text, `--out`); `Err` is the outcome to return at once.
type Parsed = (Vec<(String, String)>, Option<PathBuf>);

fn parse(args: Vec<String>) -> Result<Parsed, Outcome> {
    let (mut pos, mut out, mut pairs) = (Vec::new(), None, Vec::<(String, String)>::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Err(Outcome::ok(format!("{HELP}\n").into_bytes())),
            "--json" => {}
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Err(Outcome::fail("--out needs a path")),
            },
            "--spectrum" | "--ms2" => {
                let Some(p) = it.next() else {
                    return Err(Outcome::fail(&format!("{a} needs a path")));
                };
                let t = read(&p)?;
                pairs.push((a.trim_start_matches("--").replace("spectrum", "spec"), t));
            }
            "--set" => {
                let Some((k, v)) = it.next().and_then(|s| {
                    s.split_once('=')
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                }) else {
                    return Err(Outcome::fail("--set needs NAME=VALUE"));
                };
                if !NAMES.contains(&k.as_str()) {
                    return Err(Outcome::fail(&format!(
                        "--set {k} is not a composition setting (see --help)"
                    )));
                }
                pairs.push((k, v));
            }
            o if o.starts_with("--") => return Err(Outcome::fail(&format!("unknown option {o}"))),
            _ => pos.push(a),
        }
    }
    let [mz] = pos.as_slice() else {
        return Err(Outcome::fail("ion formula needs one m/z"));
    };
    pairs.push(("mz".into(), mz.clone()));
    Ok((pairs, out))
}

pub fn run(args: Vec<String>) -> Outcome {
    let (pairs, out) = match parse(args) {
        Ok(p) => p,
        Err(o) => return o,
    };
    match mzlab_core::comproute::composition_try(&Query(pairs)) {
        Ok(j) => crate::emit(format!("{j}\n"), &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
mod tests {
    use crate::execute;

    fn run(a: &[&str]) -> crate::Outcome {
        execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_command_prints_the_route_json_and_exits_are_pinned() {
        let o = run(&[
            "ion",
            "formula",
            "180.0634",
            "--set",
            "elements=C:0-12,H:0-24,O:0-8",
        ]);
        assert_eq!(o.code, 0);
        let want = mzlab_core::comproute::composition_route(&mzlab_core::routes::Query::parse(
            "mz=180.0634&elements=C%3A0-12%2CH%3A0-24%2CO%3A0-8",
        ))
        .unwrap();
        assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
        assert_eq!(run(&["ion", "formula", "--help"]).code, 0);
        for bad in [
            vec!["ion", "formula"],
            vec!["ion", "formula", "1", "--nope"],
            vec!["ion", "formula", "1", "--set", "x=1"],
            vec!["ion", "formula", "x"],
            vec!["ion", "formula", "1", "--set", "cent=weird"],
        ] {
            assert_eq!(run(&bad).code, 2, "{bad:?}");
        }
        assert_eq!(
            run(&["ion", "formula", "1", "--spectrum", "/nonexistent/s.txt"]).code,
            4
        );
        for bad in [
            vec!["ion", "formula", "inf", "--json"],
            vec!["ion", "formula", "1e20", "--json"],
            vec!["ion", "formula", "1e308", "--json"],
            vec!["ion", "formula", "99999999999999999999999", "--json"],
            vec!["ion", "formula", "180.0634", "--set", "tol=inf", "--json"],
            vec!["ion", "formula", "180.0634", "--set", "tol=NaN", "--json"],
            vec!["ion", "formula", "180.0634", "--set", "tol=-1", "--json"],
        ] {
            let o = run(&bad);
            assert_eq!(o.code, 2, "{bad:?}");
            let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
            assert_eq!(v["schema"], "error/1", "{bad:?}");
        }
    }
}

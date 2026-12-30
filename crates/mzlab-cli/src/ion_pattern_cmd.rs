//! `mzlab-cli ion pattern FORMULA ADDUCT [--mass MZ] [--out PATH]`: the unit-resolution isotope pattern of an ion, the JSON of `api/ion_pattern`
//! (`mzlab_core::ionpattern`), byte for byte what the page and the app show. With `--mass` the formula is the known part of a heavier ion.

use crate::argv::split;
use crate::Outcome;

// `ion fit` (the pattern against a measured spectrum) is declared here: `lib.rs` is at its line limit
#[path = "ion_fit_cmd.rs"]
pub(crate) mod fit;

#[path = "ion_simulate_cmd.rs"]
pub(crate) mod simulate;

pub const HELP: &str = "mzlab-cli ion pattern: the unit-resolution isotope pattern of a formula with an adduct, as JSON.

usage: mzlab-cli ion pattern FORMULA ADDUCT [--mass MZ] [--out PATH]

  FORMULA     the neutral formula, e.g. C9H8O4; groups nest, e.g. (ZnO)5
  ADDUCT      an adduct of the catalog, e.g. \"[M+H]+\"
  --mass MZ   the monoisotopic m/z of the whole ion: FORMULA is its known part (ZnO --mass 400), the rest is
              filled with an average organic composition (averagine) and the sticks are moved onto MZ
  --out PATH  write there instead of the standard output

The answer is {\"n\": element counts of the ion, \"z\": charge, \"peaks\": [{\"off\": nominal offset, \"mz\", \"abundance_pct\": % of the highest}]};
with --mass also \"mass\" and \"rest\" (the atoms filled in, counted in \"n\" too).";

pub fn run(args: Vec<String>) -> Outcome {
    let a = match split(args, HELP, &[("--mass", "an m/z")]) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let [formula, adduct] = a.pos.as_slice() else {
        return Outcome::fail("ion pattern needs a formula and an adduct");
    };
    match mzlab_core::ionpattern::route_mass(formula, adduct, a.last("--mass").unwrap_or("")) {
        Ok(j) => crate::emit(format!("{j}\n"), &a.out),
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
    fn the_command_prints_the_route_json() {
        let o = run(&["ion", "pattern", "C9H8O4", "[M+H]+"]);
        assert_eq!(o.code, 0);
        let want = mzlab_core::ionpattern::route("C9H8O4", "[M+H]+").unwrap();
        assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    }

    #[test]
    fn usage_errors_exit_2() {
        for a in [
            vec!["ion", "pattern"],
            vec!["ion", "pattern", "C"],
            vec!["ion", "pattern", "C", "[M+X]+"],
            vec!["ion", "pattern", "--nope"],
        ] {
            assert_eq!(run(&a).code, 2, "{a:?}");
        }
        assert_eq!(run(&["ion", "pattern", "--help"]).code, 0);
    }
}

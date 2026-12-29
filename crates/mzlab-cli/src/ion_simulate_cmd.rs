//! Synthetic isotope spectra from the same request as Replace in the viewer.
use crate::Outcome;

const HELP: &str = r#"mzlab-cli ion simulate: generate a synthetic isotope spectrum.

usage: mzlab-cli ion simulate FILE.json|- [--out PATH]

Read a JSON request from a file or standard input (-). For example:
{"formula":"C6H12O6","adducts":[{"name":"[M+H]+","percent":60},{"name":"[M+Na]+","percent":40}],"scale":420}

Set scale to the desired positive peak height. Each adduct has a name and an optional
percent (default 100). For a charge series add charges with center and width.
For a Gaussian profile add profile_points and one resolution setting: width_da,
width_ppm or r200. Observed spectra and file references are rejected.

The isotope-simulation/1 answer contains centroid arrays mz and y. In profile mode
it also contains pmz and py. Use --out PATH to write the JSON to a file."#;

pub fn run(args: Vec<String>) -> Outcome {
    let args = match crate::argv::split(args, HELP, &[]) {
        Ok(args) => args,
        Err(out) => return out,
    };
    let [src] = args.pos.as_slice() else {
        return Outcome::fail("ion simulate needs one JSON file or -");
    };
    let request = match crate::emit::text_in(src) {
        Ok(text) => text,
        Err(e) => return Outcome::fail(&e),
    };
    match mzlab_core::isosim::simulate_text(&request) {
        Ok(json) => crate::emit(format!("{json}\n"), &args.out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
mod tests {
    use crate::execute;
    use std::fs;

    #[test]
    fn synthetic_series_match_replace_and_reject_observations() {
        let path = std::env::temp_dir().join(format!("ion_simulate_{}.json", std::process::id()));
        let run = || {
            execute(&[
                "ion".into(),
                "simulate".into(),
                path.to_string_lossy().into_owned(),
            ])
        };
        let input = super::HELP.lines().find(|s| s.starts_with('{')).unwrap();
        for extra in [
            "",
            r#""width_da":0.02,"profile_points":6,"#,
            r#""charges":{"center":2,"width":1},"#,
        ] {
            let req = input.replacen('{', &format!("{{{extra}"), 1);
            fs::write(&path, &req).unwrap();
            let out = run();
            assert_eq!(out.code, 0, "{}", out.stderr);
            let expected = mzlab_core::isosim::simulate_text(&req).unwrap();
            assert_eq!(out.stdout, format!("{expected}\n").as_bytes());
        }
        for invalid in [
            input.replace(",\"scale\":420", ""),
            input.replacen('{', r#"{"y":[1],"#, 1),
        ] {
            fs::write(&path, invalid).unwrap();
            let out = run();
            crate::contract_tests::one_error(&out, 2, "invalid simulation");
        }
        fs::remove_file(path).unwrap();
    }
}

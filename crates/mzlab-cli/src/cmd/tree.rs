//! Acquisition paths from the Scan panel's index-only route.
use crate::extract;
use crate::spectrum_cmd::query;
use crate::trace_cmd::{finish, one_file};
use crate::Outcome;
use mzlab_core::error::Error;

const HELP: &str =
    "mzlab-cli msn tree: precursor acquisition paths, scan counts and time ranges as msn-tree/1.

usage: mzlab-cli msn tree FILE [--precursor-tol T] [--merge-energies] [--sample ID] [--out PATH]

  --precursor-tol T  nom (default), a positive tolerance in Da or a value ending in ppm
  --merge-energies   group scans across collision energies (separate by default)
  --sample ID        select a sample in a multi-sample file (default first)
  --out PATH         write JSON there instead of standard output";

fn execute(args: Vec<String>) -> Result<Outcome, String> {
    let Some(p) = extract::parse(
        args,
        &["--precursor-tol", "--sample", "--out"],
        &["--merge-energies"],
    )?
    else {
        return Ok(Outcome::ok(format!("{HELP}\n").into_bytes()));
    };
    let file = one_file(&p, "msn tree")?;
    if let Some(error) = crate::emit::over_input(&p.out(), p.pos.iter().map(String::as_str)) {
        return Ok(error);
    }
    let sample = p.sample(&file)?;
    let tol = p.get("--precursor-tol").unwrap_or("nom");
    if tol.trim().is_empty() {
        return Err("--precursor-tol needs a value".into());
    }
    mzlab_core::msngraph::from_request(&|key| (key == "tol").then(|| tol.to_string())).map_err(
        |_| "--precursor-tol needs nom or a positive tolerance in Da or ppm".to_string(),
    )?;
    let q = query(&[
        ("tol", tol.into()),
        (
            "ce",
            if p.flag("--merge-energies") { "0" } else { "1" }.into(),
        ),
    ]);
    let result = extract::with_tmp("msntree", |tmp| {
        let mut s = extract::open_sample(&file, sample, tmp)?;
        let tree = s
            .routes
            .handle("/api/msn_tree", &q)?
            .ok_or_else(|| Error::new("err.scan.none"))?;
        Ok((tree, s.note.clone()))
    });
    Ok(finish(result, &p.out()))
}

pub(super) fn run(args: Vec<String>) -> Outcome {
    execute(args).unwrap_or_else(|e| Outcome::fail(&e))
}

#[cfg(test)]
mod tests {
    use crate::extract::tests::{page_routes, run};
    use mzlab_core::routes::Query;
    const FILE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/golden/ref/msntree_rotta/msn.mzML"
    );

    #[test]
    fn acquisition_tree_matches_scan_for_each_grouping() {
        let mut routes = page_routes(FILE);
        for tol in ["nom", "0.02", "10ppm"] {
            for ce in ["1", "0"] {
                let mut args = vec!["msn", "tree", FILE];
                if tol != "nom" {
                    args.extend(["--precursor-tol", tol]);
                }
                if ce == "0" {
                    args.push("--merge-energies");
                }
                let expected = routes
                    .handle(
                        "/api/msn_tree",
                        &Query::parse(&format!("tol={tol}&ce={ce}")),
                    )
                    .unwrap()
                    .unwrap();
                let out = run(&args);
                assert_eq!(out.code, 0, "{}", out.stderr);
                assert!(expected.contains("msn-tree/1"));
                assert_eq!(
                    String::from_utf8(out.stdout).unwrap(),
                    format!("{expected}\n")
                );
            }
        }
    }

    #[test]
    fn invalid_grouping_does_not_fall_back_to_nominal() {
        for tol in ["", "0", "-1ppm", "inf", "bad"] {
            let out = run(&["msn", "tree", FILE, "--precursor-tol", tol]);
            assert_eq!(out.code, 2);
            assert!(String::from_utf8(out.stdout).unwrap().contains("error/1"));
        }
    }
}

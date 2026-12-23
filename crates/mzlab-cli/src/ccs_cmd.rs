//! `mzlab-cli ion ccs MZ --set z=N,k0=V|ccs=A`: the collision cross section of an ion from its 1/K0, or the way back. The answer is that of `/api/ccs`
//! (`mzlab_core::ccs::route`, the same function as the site and the app).

use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli ion ccs: the collision cross section (CCS) of an ion from its reduced mobility, or the way back (Mason-Schamp).

usage: mzlab-cli ion ccs MZ --set NAME=VALUE,... [--out PATH]

  MZ            the m/z of the ion
  --set z=N     its charge; the sign does not matter
  --set k0=V    its 1/K0 in V s/cm2: the answer gives the CCS
  --set ccs=A   its CCS in square angstrom: the answer gives 1/K0; one of k0 and ccs
  --set gas=G   the gas: N2 (default), He, Ar, CO2 or a mass in Da
  --set temp=T  the temperature in K (default 305)
  --out PATH    write there instead of the standard output
  output        ccs/1 {mz,z,gas,temp,k0,ccs}: gas is the mass in Da
exit codes: 0 ok, 2 usage or a value that is missing or not a positive number";

fn read(p: &Parsed) -> Result<Query, String> {
    let [mz] = p.pos.as_slice() else {
        return Err("ion ccs needs one m/z".into());
    };
    let mut q = vec![("mz".to_string(), mz.clone())];
    for one in p.all("--set").iter().flat_map(|v| v.split(',')) {
        match one.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some((k @ ("z" | "k0" | "ccs" | "gas" | "temp"), v)) => q.push((k.into(), v.into())),
            _ => return Err(format!("--set takes z, k0, ccs, gas or temp, not {one}")),
        }
    }
    let has = |k: &str| q.iter().any(|(n, _)| n == k);
    if has("k0") == has("ccs") {
        return Err("ion ccs needs one of --set k0=V and --set ccs=A".into());
    }
    Ok(Query(q))
}

pub fn run(args: Vec<String>) -> Outcome {
    let asked = match extract::parse(args, &["--set", "--out"], &[]) {
        Ok(Some(p)) => read(&p).map(|q| (q, p.out())),
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Err(e),
    };
    match asked {
        Err(e) => Outcome::fail(&e),
        Ok((q, out)) => match mzlab_core::ccs::route(&q) {
            Ok(j) => crate::emit(j + "\n", &out),
            Err(e) => Outcome::fail_error(&e),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::execute;

    fn run(a: &[&str]) -> crate::Outcome {
        execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn prints_the_answer_of_the_route() {
        let o = run(&[
            "ion", "ccs", "500", "--set", "z=1,k0=1", "--set", "temp=300",
        ]);
        let q = mzlab_core::routes::Query::parse("mz=500&z=1&k0=1&temp=300");
        let want = mzlab_core::ccs::route(&q).unwrap() + "\n";
        assert_eq!((o.code, String::from_utf8(o.stdout).unwrap()), (0, want));
    }

    #[test]
    fn a_wrong_request_is_usage() {
        for set in [
            "z=1",
            "z=1,k0=1,ccs=200",
            "k0=1",
            "z=0,k0=1",
            "z=1,k0=1,x=2",
        ] {
            assert_eq!(run(&["ion", "ccs", "500", "--set", set]).code, 2, "{set}");
        }
        assert_eq!(run(&["ion", "ccs", "--set", "z=1,k0=1"]).code, 2);
    }
}

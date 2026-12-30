//! `mzlab-cli ion peptide TEXT`: masses, isotopes and expected fragments of a peptide written in ProForma. The answer is that of `/api/peptide`
//! (`mzlab_core::peptide::route`, the same function as the site and the app).

use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli ion peptide: masses, isotopes and expected fragments of a peptide with its modifications.

usage: mzlab-cli ion peptide TEXT [--set NAME=VALUE...] [--format json|csv] [--out PATH]

  TEXT             the peptide in PSI ProForma 2.1, such as 'PEPT[Phospho]IDEK/2'; quote it in the shell
  --set z=N        the charge of the ion (default: the one of TEXT, else 1)
  --set frag=WAY   the fragment series: cid (b,y), hcd (a,b,y; default), etd (c,y,z.,z'), ethcd (b,c,y,z.,z'), all, or a list such as b,y
  --set fz=N       the highest charge of a fragment (default: one less than z, at least 1)
  --set loss=1     also the fragments that lost water, ammonia or a part of a modification
  --set iso=PCT    the lowest isotope peak, in percent of the tallest (default 0.1)
  --format csv     the table of the fragments instead of the JSON
  --out PATH       write there instead of the standard output

One NAME=VALUE for each --set. A modification without a known site ([Phospho]?SAGTEK) gives every form it stands for: `forms` of a fragment
lists the forms that give it (from 0), null when all do. In the CSV the forms count from 1 and an empty cell is all.
Refused, with a reason: crosslinks, branches, two peptides in one text, adducts, glycan compositions, modifications outside the table without a mass.
output             peptide/1; masses in Da, m/z with 6 decimals; intensities are not predicted
exit codes: 0 ok, 2 usage or a text that cannot be read, 6 the output cannot be written";

const NAMES: [&str; 5] = ["z", "frag", "fz", "loss", "iso"];

fn read(p: &Parsed) -> Result<Query, String> {
    let [text] = p.pos.as_slice() else {
        return Err("ion peptide needs one peptide; quote it in the shell".into());
    };
    let mut q = vec![("seq".to_string(), text.clone())];
    for one in p.all("--set") {
        match one.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some((k, v)) if NAMES.contains(&k) => q.push((k.into(), v.into())),
            _ => return Err(format!("--set takes z, frag, fz, loss or iso, not {one}")),
        }
    }
    if p.csv()? {
        q.push(("format".into(), "csv".into()));
    }
    Ok(Query(q))
}

pub fn run(args: Vec<String>) -> Outcome {
    let asked = match extract::parse(args, &["--set", "--format", "--out"], &[]) {
        Ok(Some(p)) => read(&p).map(|q| (q, p.out())),
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Err(e),
    };
    match asked {
        Err(e) => Outcome::fail(&e),
        Ok((q, out)) => match mzlab_core::peptide::route::route(&q) {
            Ok(t) if t.ends_with('\n') => crate::emit(t, &out),
            Ok(t) => crate::emit(t + "\n", &out),
            Err(e) => Outcome::fail_error(&e),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::execute;
    use mzlab_core::peptide::route::route;
    use mzlab_core::routes::Query;

    fn run(a: &[&str]) -> crate::Outcome {
        let head = ["ion", "peptide"].iter().chain(a);
        execute(&head.map(|s| s.to_string()).collect::<Vec<_>>())
    }

    fn out(a: &[&str]) -> String {
        let o = run(a);
        assert_eq!(o.code, 0, "{a:?}");
        String::from_utf8(o.stdout).unwrap()
    }

    #[test]
    fn prints_the_answer_of_the_route() {
        let text = "S[+79.966]AGTEK/3";
        let mut q = Query(vec![
            ("seq".into(), text.into()),
            ("frag".into(), "b,y".into()),
        ]);
        let set = [text, "--set", "frag=b,y"];
        assert_eq!(out(&set), route(&q).unwrap() + "\n");
        q.0.push(("format".into(), "csv".into()));
        let csv = out(&[text, "--set", "frag=b,y", "--format", "csv"]);
        assert_eq!(csv, route(&q).unwrap());
    }

    #[test]
    fn a_wrong_request_is_usage() {
        for a in [
            &[][..],
            &["AGK", "SGK"],
            &["AGK", "--set", "q=1"],
            &["AGK", "--set", "z=0"],
            &["AGK", "--format", "xml"],
            &["AG[Nosuch]K"],
            &["AGK/-1"],
        ] {
            assert_eq!(run(a).code, 2, "{a:?}");
        }
    }
}

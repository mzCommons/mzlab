//! `mzlab-cli file method FILE --peaks`: the peak table the program that wrote the file left in it, as the `vendor_peaks` of its `method/1`
//! (the same numbers the Method window of the site and of the app holds). Nothing is integrated here.

use mzlab_core::json::{parse, write_value, Out, Value};

use crate::Outcome;

/// The document of one sample from its `method/1` text.
fn document(file: &str, method: Option<&str>) -> mzlab_core::Result<String> {
    let doc = method.map(|m| parse(m.as_bytes())).transpose()?;
    let get = |k: &str| doc.as_ref().and_then(|d| d.get(k));
    // only the warnings of the table: the others are about the method
    let warnings: Vec<Value> = get("warnings")
        .map(Value::arr)
        .unwrap_or_default()
        .iter()
        .filter(|w| {
            w.get("place")
                .and_then(Value::str)
                .is_some_and(|p| p.starts_with("vendor_peaks"))
        })
        .cloned()
        .collect();
    let mut o = Out::default();
    o.raw("{\"schema\":\"vendor_peaks/1\",\"file\":").str(file);
    o.raw(",\"table\":");
    write_value(&mut o, get("vendor_peaks").unwrap_or(&Value::Null));
    o.raw(",\"warnings\":");
    write_value(&mut o, &Value::Arr(warnings));
    o.raw("}");
    Ok(o.0)
}

fn read(
    file: &std::path::Path,
    id: Option<u32>,
    tmp: &std::path::Path,
) -> mzlab_core::Result<String> {
    let mut s = crate::extract::open_sample(file, id, tmp)?;
    if crate::extract::is_mzml(file) {
        s.mzml = crate::extract::open_mzml(file, None, &s.name, &[])?.0;
    }
    let method = s
        .mzml
        .method(&s.name, mzlab_core::method_fit::DOC_MAX as u64)?;
    let name = file
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    document(&name, method.as_deref())
}

pub(super) fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--sequence") {
        return Outcome::fail("--peaks does not take --sequence");
    }
    let c = match crate::extract::sample_request(args, "method", true) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{}\n", super::HELP).into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let r = crate::extract::with_tmp("method", |tmp| {
        let ids: Vec<Option<u32>> = match &c.sample {
            Some(w) if !crate::extract::is_mzml(&c.file) => {
                crate::sample_select::resolve(&c.file, w)?
                    .into_iter()
                    .map(Some)
                    .collect()
            }
            _ => vec![None],
        };
        let mut text = Vec::new();
        for (n, id) in ids.into_iter().enumerate() {
            let sub = tmp.join(n.to_string());
            std::fs::create_dir_all(&sub).map_err(crate::extract::io)?;
            text.push(read(&c.file, id, &sub)?);
        }
        Ok(text.join("\n"))
    });
    match r {
        Err(e) => crate::sample_select::fail(&e),
        Ok(t) => crate::emit(t + "\n", &c.out),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_table_and_only_its_warnings_are_given() {
        let m = r#"{"schema":"method/1","vendor_peaks":{"rows":[{"rt_min":1}],"rows_total":1},"warnings":[{"key":"meta.missing","place":"x"},{"key":"meta.truncated","place":"vendor_peaks"}]}"#;
        assert_eq!(
            super::document("a.cdf", Some(m)).unwrap(),
            r#"{"schema":"vendor_peaks/1","file":"a.cdf","table":{"rows":[{"rt_min":1}],"rows_total":1},"warnings":[{"key":"meta.truncated","place":"vendor_peaks"}]}"#
        );
        assert!(super::document("b.raw", None)
            .unwrap()
            .contains("\"table\":null"));
    }
}

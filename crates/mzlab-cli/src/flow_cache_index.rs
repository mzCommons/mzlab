//! The entries of the cache of a run folder (`flow_cache.rs`) as `cache/index.json` writes them, and back.

use std::path::{Path, PathBuf};

use mzlab_core::json::Value;
use mzlab_core::step::DataType;

use super::{s, Entry};
use crate::flow::Lineage;

/// A path as written in the index: relative to the run folder, or whole for an input of the plan that is elsewhere.
fn rel(work: &Path, p: &Path) -> Value {
    match p.strip_prefix(work) {
        Ok(p) => s(&p.to_string_lossy()),
        Err(_) => s(&whole(p).to_string_lossy()),
    }
}

pub(super) fn whole(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

fn paths(work: &Path, v: Option<&Value>) -> Vec<PathBuf> {
    v.map(Value::arr)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::str)
        .map(|p| work.join(p))
        .collect()
}

fn pairs(v: &[(String, Value)]) -> Value {
    Value::Obj(v.to_vec())
}

fn write_lineage(work: &Path, l: &Lineage) -> Value {
    let layers = l
        .layers
        .iter()
        .map(|(step, p)| Value::Arr(vec![s(step), pairs(p)]))
        .collect();
    let list = |v: &[PathBuf]| Value::Arr(v.iter().map(|p| rel(work, p)).collect());
    Value::Obj(vec![
        ("name".into(), s(&l.name)),
        ("original".into(), s(&l.original)),
        ("instance".into(), s(&l.instance)),
        (
            "item".into(),
            l.item.map_or(Value::Null, |k| Value::Num(k as f64)),
        ),
        (
            "first".into(),
            l.first.as_ref().map_or(Value::Null, |p| rel(work, p)),
        ),
        ("layers".into(), Value::Arr(layers)),
        ("index".into(), list(&l.index)),
        ("peaks".into(), list(&l.peaks)),
    ])
}

fn read_lineage(work: &Path, v: &Value) -> Lineage {
    let text = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    let layers = v.get("layers").map(Value::arr).unwrap_or_default();
    let layer = |x: &Value| {
        let step = x.at(0).and_then(Value::str)?.to_string();
        match x.at(1)? {
            Value::Obj(kv) => Some((step, kv.clone())),
            _ => None,
        }
    };
    Lineage {
        name: text("name"),
        original: text("original"),
        instance: text("instance"),
        item: v.get("item").and_then(Value::f64).map(|k| k as usize),
        first: v.get("first").and_then(Value::str).map(|p| work.join(p)),
        layers: layers.iter().filter_map(layer).collect(),
        index: paths(work, v.get("index")),
        peaks: paths(work, v.get("peaks")),
    }
}

pub(super) fn write_entry(work: &Path, key: &str, e: &Entry) -> Value {
    let estimates = e
        .estimates
        .iter()
        .map(|(n, v, p)| Value::Arr(vec![s(n), v.clone(), p.clone()]))
        .collect();
    let mut fields = vec![
        ("key".into(), s(key)),
        ("port".into(), s(&e.port)),
        ("file".into(), s(&e.file)),
        ("sha256".into(), s(&e.sha256)),
        ("type".into(), s(e.ty.name())),
        ("estimates".into(), Value::Arr(estimates)),
        (
            "warnings".into(),
            Value::Arr(e.warnings.iter().map(|w| s(w)).collect()),
        ),
        ("preset".into(), e.preset.as_deref().map_or(Value::Null, s)),
        ("file_info".into(), e.said.clone().unwrap_or(Value::Null)),
        (
            "extra".into(),
            e.extra.as_ref().map_or(Value::Null, |(p, f, h, t)| {
                Value::Obj(vec![
                    ("port".into(), s(p)),
                    ("file".into(), s(f)),
                    ("sha256".into(), s(h)),
                    ("type".into(), s(t.name())),
                ])
            }),
        ),
        (
            "more".into(),
            Value::Arr(
                e.more
                    .iter()
                    .map(|(p, f, h, t)| {
                        Value::Obj(vec![
                            ("port".into(), s(p)),
                            ("file".into(), s(f)),
                            ("sha256".into(), s(h)),
                            ("type".into(), s(t.name())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "lineage".into(),
            e.lineage
                .as_ref()
                .map_or(Value::Null, |l| write_lineage(work, l)),
        ),
    ];
    if let Some(sha) = &e.hypotheses_sha256 {
        fields.push(("hypotheses_sha256".into(), s(sha)));
    }
    Value::Obj(fields)
}

pub(super) fn read_entry(work: &Path, v: &Value) -> Option<(String, Entry)> {
    let text = |k: &str| v.get(k).and_then(Value::str).map(str::to_string);
    let estimates = v.get("estimates").map(Value::arr).unwrap_or_default();
    let estimate = |x: &Value| {
        Some((
            x.at(0)?.str()?.to_string(),
            x.at(1)?.clone(),
            x.at(2)?.clone(),
        ))
    };
    let lineage = v
        .get("lineage")
        .filter(|l| !l.is_null())
        .map(|l| read_lineage(work, l));
    let e = Entry {
        hypotheses_sha256: text("hypotheses_sha256"),
        port: text("port")?,
        file: text("file")?,
        sha256: text("sha256")?,
        ty: DataType::from_name(&text("type")?)?,
        estimates: estimates.iter().filter_map(estimate).collect(),
        warnings: v
            .get("warnings")
            .map(Value::arr)
            .unwrap_or_default()
            .iter()
            .filter_map(|w| w.str().map(str::to_string))
            .collect(),
        preset: text("preset"),
        said: v.get("file_info").filter(|f| !f.is_null()).cloned(),
        lineage,
        extra: match v.get("extra") {
            None | Some(Value::Null) => None,
            Some(output) => Some(read_output(output)?),
        },
        // all or nothing: an entry with a damaged further output is not restored, so the step makes every output again
        more: v
            .get("more")
            .map_or(Some(&[][..]), |m| match m {
                Value::Arr(a) => Some(a.as_slice()),
                _ => None,
            })?
            .iter()
            .map(read_output)
            .collect::<Option<Vec<_>>>()?,
    };
    Some((text("key")?, e))
}

fn read_output(x: &Value) -> Option<(String, String, String, DataType)> {
    let text = |key: &str| x.get(key)?.str().map(str::to_string);
    Some((
        text("port")?,
        text("file")?,
        text("sha256")?,
        DataType::from_name(x.get("type")?.str()?)?,
    ))
}

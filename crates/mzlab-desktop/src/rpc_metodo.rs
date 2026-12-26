//! The ops `lr_metodo`, `lr_metodo_wiff`, `lr_metodo_m` and `lr_metodo_m_check` of `rpc`: the native twin of `rust-metodo.js`, so the Method window of the app shows the method recorded in the file.
//! Same documents as the site (`mzlab-wasm/src/method.rs`, `mzlab-lettori-wasm/src/wiff_method.rs`): a reader's own method, the one an mzML carries, a `.wiff` matched by SHA-1, a `.dam`.

use std::collections::HashMap;

use mzlab_core::labmethods;
use mzlab_core::method::{self, Source, SrcFile};
use mzlab_core::method_fit::DOC_MAX;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::ole::Ole;
use mzlab_core::readers::Limits;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{text, Answer, Eng};

/// A `.wiff` is read whole to open its container; as on the site, more than this is refused.
const WIFF_MAX: u64 = 192 << 20;
/// How much of the start of an mzML is searched for the source files and the first `sample=N`.
const HEAD: usize = 1 << 20;

fn base(name: &str) -> &str {
    name.split('#').next().unwrap_or(name)
}

/// The method of a `.wiff` kept for an mzML made from it: shown only while that file still names this `.wiff` and sample, since another file can take its name.
pub(crate) struct WiffDoc {
    sha: String,
    sample: u32,
    doc: String,
}

impl State {
    pub(crate) fn op_metodo(&self, eng: &mut Eng, op: &str, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        match op {
            "lr_metodo" => self.metodo_of(eng, s("name")),
            "lr_metodo_wiff" => self.metodo_wiff(eng, p["fid"].as_u64().unwrap_or(0) as u32),
            "lr_metodo_wiff_whole" => {
                let fid = p["fid"].as_u64().unwrap_or(0) as u32;
                let name = &self.picked(fid)?.name;
                let whole = self
                    .lone_bytes(fid)?
                    .is_some_and(|b| mzlab_core::wiff::embedded::opens_alone(b, name));
                text(whole.to_string())
            }
            "lr_metodo_m" => {
                let b64 = |v: &Value| v.as_str().map(|t| t.to_string()).unwrap_or_default();
                let data = base64_decode(&b64(&p["data"]))?;
                let lens: Vec<usize> = p["lens"]
                    .as_array()
                    .map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0) as usize).collect())
                    .unwrap_or_default();
                let mut files = Vec::new();
                let mut at = 0usize;
                for (n, len) in s("names").split('\n').zip(lens) {
                    let end = (at + len).min(data.len());
                    files.push((n, &data[at..end]));
                    at = end;
                }
                text(mzlab_core::agilent::quant::metodo_m(s("name"), &files))
            }
            "lr_metodo_m_check" => text(mzlab_core::agilent::quant::check::check_json(
                s("name"),
                s("m_doc"),
                s("run_doc"),
            )?),
            _ => Err(Error::new("rpc.unknown")),
        }
    }

    /// `{"source": "mzml" | "wiff" | "dam" | "none", "method": {...}}` of the item `item` (`lr_metodo` of `rust-metodo.js`).
    fn metodo_of(&self, eng: &mut Eng, item: &str) -> Result<Answer> {
        self.lab_sync(eng)?;
        let file = base(item);
        let slot = self.open_lr(eng, file)?;
        // a sample of a maker's file: from its reader; else the document an mzML carries in its run
        let emb = {
            let (mut rd, size) = self.src_named(&mut eng.nat, slot, file)?;
            if let Some((l, c)) = mzlab_core::idxread::ReadAt::reader(&mut rd) {
                l.method(c)?
            } else {
                let head = Mzml::new(rd, size).run_head(DOC_MAX as u64)?;
                method::from_userparam(&head).unwrap_or_default()
            }
        };
        let mut doc = emb.clone();
        let mut source = if emb.is_empty() { "none" } else { "mzml" };
        if doc.is_empty()
            && let Some(w) = eng.wiff_docs.get(file)
            && self.made_from(file, &w.sha) == Some(w.sample)
        {
            doc = w.doc.clone();
            source = "wiff";
        }
        if doc.is_empty() {
            doc = self.dam_metodo(eng, slot, file, item)?;
            if !doc.is_empty() {
                source = "dam";
            }
        }
        // an mzML written by another program: its header (a part of a DDA file, «name#MS1», reads the header of its file)
        if doc.is_empty() && file.to_ascii_lowercase().ends_with(".mzml") {
            let (rd, size) = self.src_named(&mut eng.nat, slot, file)?;
            doc = Mzml::new(rd, size)
                .method(file, DOC_MAX as u64)?
                .unwrap_or_default();
            if !doc.is_empty() {
                source = "mzml";
            }
        }
        text(format!(
            "{{\"source\":\"{source}\",\"method\":{}}}",
            if doc.is_empty() { "null" } else { &doc }
        ))
    }

    /// `method/1` of the loaded method preselected for the item (`""` when no method is loaded).
    fn dam_metodo(&self, eng: &mut Eng, slot: u32, file: &str, item: &str) -> Result<String> {
        let (rd, size) = self.src_named(&mut eng.nat, slot, file)?;
        let mut m = Mzml::new(rd, size);
        let data = mzlab_core::itemroutes::item_method(&eng.idx[&slot].idx, &mut m, item)?;
        labmethods::document(&data, &Self::labs_of(eng), item)
    }

    /// True when the samples of the `.wiff` picked as `fid` carry `Wiff2SampleInfo`: its spectra are in the encrypted `.wiff2`.
    fn in_wiff2(&self, fid: u32, name: &str) -> Result<bool> {
        Ok(self
            .lone_wiff(fid, name)?
            .is_some_and(|ole| mzlab_core::wiff::listing::spectra_in_wiff2(&ole)))
    }

    /// The container of the `.wiff` picked as `fid`; `None` when it does not open as one, or is too big to be read whole.
    fn lone_wiff(&self, fid: u32, name: &str) -> Result<Option<Ole>> {
        let bytes = self.lone_bytes(fid)?;
        Ok(bytes.and_then(|b| Ole::open(b, name, &Limits::held()).ok()))
    }

    /// The bytes of the `.wiff` picked as `fid`; `None` when it is too big to be read whole.
    fn lone_bytes(&self, fid: u32) -> Result<Option<Vec<u8>>> {
        let (mut w, n) = self.mzml_of(fid)?;
        if n > WIFF_MAX {
            return Ok(None);
        }
        let mut b = vec![0u8; n as usize];
        mzlab_core::idxread::ReadAt::read_at(&mut w, 0, &mut b)?;
        Ok(Some(b))
    }

    /// The sample of the `.wiff` with SHA-1 `sha` that the mzML `name` says it was made from (`None`: it names another file, or no sample).
    fn made_from(&self, name: &str, sha: &str) -> Option<u32> {
        let (mut r, size) = self.mzml_named(name).ok()?;
        let mut head = vec![0u8; (size as usize).min(HEAD)];
        mzlab_core::idxread::ReadAt::read_at(&mut r, 0, &mut head).ok()?;
        let t = String::from_utf8_lossy(&head);
        if !method::source_sha1s(&t).iter().any(|(_, h)| h == sha) {
            return None;
        }
        method::sample_of_id(&t[t.find("sample=")?..])
    }

    /// A `.wiff` alone: the open mzML files it was made from (same SHA-1) get the method of its sample; `{sha1, matched: [{name, sample}], needs2}`; `needs2` (read only when nothing matched) is true when the spectra are in the `.wiff2`.
    fn metodo_wiff(&self, eng: &mut Eng, fid: u32) -> Result<Answer> {
        let picked = self.picked(fid)?;
        Limits {
            byte: WIFF_MAX,
            ..Limits::sito()
        }
        .fits(picked.size)?;
        let sha = {
            let (mut r, n) = self.mzml_of(fid)?;
            method::sha1_hex(&mut r, n)?
        };
        let mut data = None;
        let mut found: Vec<(String, u32)> = Vec::new();
        let files: Vec<String> = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .list()?
            .into_iter()
            .map(|x| x.0)
            .filter(|n| n.to_ascii_lowercase().ends_with(".mzml") && !n.ends_with(".part"))
            .collect();
        let mut docs: HashMap<String, WiffDoc> = HashMap::new();
        for name in files {
            let Some(sample) = self.made_from(&name, &sha) else {
                continue;
            };
            if data.is_none() {
                let (mut w, n) = self.mzml_of(fid)?;
                let mut b = vec![0u8; n as usize];
                mzlab_core::idxread::ReadAt::read_at(&mut w, 0, &mut b)?;
                data = Some(b);
            }
            let ole = Ole::open(
                data.clone().unwrap_or_default(),
                &picked.name,
                &Limits::held(),
            )?;
            let src = Source {
                format: "sciex-wiff",
                files: vec![SrcFile {
                    name: picked.name.clone(),
                    sha1: Some(sha.clone()),
                    bytes: picked.size,
                }],
                sample: Some(sample),
            };
            docs.insert(
                name.clone(),
                WiffDoc {
                    sha: sha.clone(),
                    sample,
                    doc: mzlab_core::method_wiff::from_wiff(&ole, sample, &src),
                },
            );
            found.push((name, sample));
        }
        eng.wiff_docs.extend(docs);
        // nothing matched: say whether the page should ask for an mzML export, as the reader does (`err.file.wiffNeeds2`)
        let needs2 = found.is_empty() && self.in_wiff2(fid, &picked.name)?;
        text(matched_json(&sha, &found, needs2))
    }
}

/// `{sha1, matched: [{name, sample}], needs2}` of `lr_metodo_wiff`.
fn matched_json(sha: &str, found: &[(String, u32)], needs2: bool) -> String {
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"sha1\":").str(sha).raw(",\"matched\":[");
    for (i, (n, s)) in found.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(n)
            .raw(",\"sample\":")
            .int(i64::from(*s))
            .raw("}");
    }
    o.raw("],\"needs2\":")
        .raw(if needs2 { "true" } else { "false" })
        .raw("}");
    o.0
}

fn base64_decode(t: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(t)
        .map_err(|_| Error::new("err.file.notWiff").with("name", "method folder"))
}

#[cfg(test)]
#[path = "rpc_metodo_tests.rs"]
mod tests;

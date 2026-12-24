//! The route `feat/grafo` of `rpc`: the structure graph of `mzlab_feat::chem` (the same functions as the `.wasm` `molkit`). `{op: "feat/grafo", kind: "analyse", smiles}` gives the
//! `grafo/1` of a SMILES, `kind: "fragments"` (`molfile`, `a`, `b`) the cuts of a molfile (`frag/1`) and `kind: "partial"` (`molfile`, `delta`) a partial structure (`parz/1`).
//! `kind: "positions"` (`smiles`, `transform`, `peaks` as JSON text, `tol`, `ppm`, `positive`, optional `reatt` as the `reatt/1` text of the parent) gives the `posiz/1`
//! of a product (the classes of positions its MS2 supports; with `reatt`, also `prior`).
//! `kind: "labels"` (`request` as a JSON object or text) gives the `label/1` of the structures of a drawing (`mzlab-cli mol label`); `kind: "cut"`
//! (`request` the same way) the `cut/1` of a cut across bonds (`mzlab-cli mol cut`); `kind: "sub"` (`request` the same way) the `substructure/1` of a
//! substructure search (`mzlab-cli mol search --sub`); `kind: "analysis"` (`request` the same way) the `analysis/1` of one drawn structure
//! (`mzlab-cli mol anal`); `kind: "check"` the `check/1` of a drawing (`mzlab-cli mol check`), `kind: "cip"` its `cip/1` (`mzlab-cli mol cip`), `kind: "descriptors"` its `descriptors/1` (`mzlab-cli mol measure`), `kind: "hilite"` the `highlight/1` of its evidence colours (`mzlab-cli mol hilite`); `kind: "parent"` the `parent/1` card of a parent compound (`mzlab-cli mol parent`); `kind: "parentms2"` the `parentms2/1` check of its reference MS2: a file of the disk by number `{"fid", "file", "scan", "card_sha256"}` (read in blocks, any size) or a vendor file as `{"members": [{"name", "fid"}], "sample", ...}`; the older requests with base64 bytes (`data`, members' `data`) still answer (`mzlab-cli mol parent-ms2`); `kind: "biot"` the BioTransformer input file of a parent, or the `imported/1` list of its output (`mzlab-cli mol biot`); `kind: "structure_task"` / `"structure_proposals"` the assistant's structure task of one feature card and its checked answer (`mzlab-cli llm context REQUEST.json`); `kind: "ecosar"` the ECOSAR input list of a structures table, or the `ecosar/1` predictions of a result file (`mzlab-cli mol ecosar`); `kind: "baseline"` the `baseline/1` floor of aquatic toxicity of a structures table (`mzlab-cli mol baseline`);
//! `kind: "sdf"` the `.mol`/`.sdf` text of a drawing (`sdf/1`, `mzlab-cli mol export`); `kind: "draw"` the `draw/1` scene, molfile, KET, CDXML, SVG text or PNG bytes of a spec (`mzlab-cli mol draw`); `kind: "open"` the `open/1` text of a structure file given as `{"data": base64}` (`mzlab-cli mol open`); `kind: "mech"` the `mechanism/1` check of the curved arrows
//! of a mechanism (`mzlab-cli mol mech`); `kind: "sel"` the `selection/1` of a selection (`mzlab-cli mol sel`); `kind: "link"` the `link/1` URLs of
//! the outside lookups of the right-click menu (`mzlab-cli mol link`);
//! `kind: "reactivity"` (`smiles`, `opts` as a JSON object or text) gives the `reatt/1` of `mzlab_chem::reactivity_json` (the same function as the `.wasm` `chem`).
//! `kind: "fukui_fixed"` (`el` atomic numbers, `xyz` three numbers in angstrom per atom, `water` bool) gives the `fukui-fixed/1` of `mzlab_chem::fixed::fukui_fixed_json` (the same function as the `.wasm` `chem`, `fukui_fixed`).
//! `kind: "fukui_gate"` (`request` `{"molfile"}`, or `{"drawn"}` for a flat drawing) gives the `fukui-gate/1` or `fukui-drawn/1` of `mzlab_feat::chem::fukui_3d::gate_json` (the molkit `.wasm`, `fukui_gate`).
//! `kind: "fukui_view"` (`request`: that answer with an optional `"water"`) gives the `fukui-view/1` of `mzlab_chem::view::fukui_view_json` (the `chem` `.wasm`, `fukui_view`).
//! An error keeps its key (`error.grafo.ring`, `error.grafo.delta.neg`, ...) as the `.wasm` throws it.

use mzlab_core::{Error, Result};
use mzlab_feat::chem::{
    analysis, check, cip, cut, descriptors, draw, fragments, graph, hilite, labels, link, mech,
    parent_card, positions, sdf, sel, structure_file, substructure,
};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{text, Answer};

/// The kinds whose `request` (an object or its text) goes to one `chem` function and comes back as text.
const TEXT_KINDS: [&str; 22] = [
    "labels",
    "cut",
    "sel",
    "link",
    "sub",
    "analysis",
    "check",
    "cip",
    "mech",
    "sdf",
    "hilite",
    "open",
    "descriptors",
    "parent",
    "parentms2",
    "biot",
    "ecosar",
    "baseline",
    "structure_task",
    "structure_proposals",
    "fukui_gate",
    "fukui_view",
];

impl State {
    pub(crate) fn op_graph(&self, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let n = |k: &str| p[k].as_i64().map_or(-1, |v| v as i32);
        match s("kind") {
            "analyse" => text(graph::analyse_json(s("smiles"))?),
            "fragments" => text(fragments::fragments_json(s("molfile"), n("a"), n("b"))?),
            "partial" => text(fragments::partial_json(s("molfile"), s("delta"))?),
            "positions" => text(positions::positions_prior_json(
                s("smiles"),
                s("transform"),
                s("peaks"),
                p["tol"].as_f64().unwrap_or(0.5),
                p["ppm"].as_bool().unwrap_or(false),
                p["positive"].as_bool().unwrap_or(true),
                s("reatt"),
            )?),
            "draw" => {
                let req = if p["request"].is_object() {
                    p["request"].to_string()
                } else {
                    s("request").to_string()
                };
                // a picture of kind png is the file itself (bytes); every other answer is text
                let a = draw::answer(&req)?;
                if a.format == draw::Format::Png && !a.wrapped {
                    return Ok(Answer::Bytes(a.bytes));
                }
                text(String::from_utf8(a.bytes).unwrap_or_default())
            }
            k if TEXT_KINDS.contains(&k) => {
                let req = if p["request"].is_object() {
                    p["request"].to_string()
                } else {
                    s("request").to_string()
                };
                text(match s("kind") {
                    "cut" => cut::cut_json(&req)?,
                    "sel" => sel::sel_json(&req)?,
                    "link" => link::link_json(&req)?,
                    "mech" => mech::mech_json(&req)?,
                    "sub" => substructure::search_json(&req)?,
                    "analysis" => analysis::analysis_json(&req)?,
                    "check" => check::check_json(&req)?,
                    "sdf" => sdf::sdf_json(&req)?,
                    "cip" => cip::cip_json(&req)?,
                    "descriptors" => descriptors::descriptors_json(&req)?,
                    "structure_task" => mzlab_feat::chem::proposal::task_json(&req)?,
                    "structure_proposals" => mzlab_feat::chem::proposal::proposals_json(&req)?,
                    "parent" => parent_card::parent_json(&req)?,
                    "parentms2" => self.parent_ms2(&req)?,
                    "biot" => mzlab_ops::run::feat::run_tp::biot_text(&req)?,
                    "ecosar" => mzlab_feat::hypo::ecosar_io::ecosar_text(&req)?,
                    "baseline" => mzlab_feat::hypo::baseline::baseline_text(&req)?,
                    "hilite" => hilite::hilite_json(&req)?,
                    "open" => structure_file::open_json(&req)?,
                    "fukui_gate" => mzlab_feat::chem::fukui_3d::gate_json(&req)?,
                    "fukui_view" => mzlab_chem::view::fukui_view_json(&req)?,
                    _ => labels::labels_json(&req)?,
                })
            }
            "reactivity" => {
                let opts = if p["opts"].is_object() {
                    p["opts"].to_string()
                } else {
                    s("opts").to_string()
                };
                text(mzlab_chem::reactivity_json(s("smiles"), &opts)?)
            }
            "fukui_fixed" => text(fukui_fixed(p)?),
            _ => Err(Error::new("rpc.unknown")),
        }
    }
}

/// `fukui-fixed/1` of the request: `el`, `xyz` (three numbers per atom, angstrom) and `water`.
fn fukui_fixed(p: &Value) -> Result<String> {
    let el: Vec<u8> = p["el"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_u64().unwrap_or(0) as u8).collect())
        .unwrap_or_default();
    let flat: Vec<f64> = p["xyz"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect())
        .unwrap_or_default();
    let xyz: Vec<[f64; 3]> = flat.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    mzlab_chem::fixed::fukui_fixed_json(&el, &xyz, p["water"].as_bool().unwrap_or(false))
}

impl State {
    /// `parentms2/1` of the request: a vendor file as its members (`.raw`, `.wiff` + `.wiff.scan`, `.D`), opened as mzlab-cli opens it, else an mzML.
    /// Members given by number (`fid`) and an mzML given by number are read from the disk, as `mzlab-cli mol parent-ms2` reads them; bytes given as
    /// base64 (`data`) are the older request of a page without the disk dialogs.
    fn parent_ms2(&self, req: &str) -> Result<String> {
        let v: Value = serde_json::from_str(req).unwrap_or(Value::Null);
        let mut open = |fs, id: Option<u32>| {
            mzlab_lettori::open_sample(fs, &mzlab_core::readers::Limits::desktop(), id)
        };
        let Some(members) = v["members"].as_array() else {
            if v.get("fid").is_none() {
                return mzlab_core::parentms2::check_json(req);
            }
            let a = Asked::of(&v, false)?;
            let path = self.picked(fid_of(&v)?)?.path;
            let f = std::fs::File::open(&path)
                .map_err(|e| Error::new("err.file.unknown").with("detail", e.to_string()))?;
            return mzlab_core::parentms2::check(
                std::io::BufReader::new(f),
                &a.file,
                a.scan,
                a.sha.as_deref(),
            );
        };
        if !members.iter().any(|m| m.get("fid").is_some()) {
            return mzlab_core::parentms2_set::check_set_json(req, &mut open);
        }
        let mut paths = Vec::new();
        for m in members {
            let name = m["name"].as_str().ok_or_else(|| bad("members"))?;
            paths.push((name.to_string(), self.picked(fid_of(m)?)?.path));
        }
        if paths.is_empty() {
            return Err(bad("members"));
        }
        let a = Asked::of(&v, true)?;
        let fs = crate::natives::fileset(&paths)?;
        mzlab_core::parentms2_set::check_set(
            fs,
            &mut open,
            &a.file,
            a.sample,
            a.scan,
            a.sha.as_deref(),
        )
    }
}

/// A request the route cannot read: `err.parent.ms2` with `why`, as `check_json` and `check_set_json` say it.
fn bad(why: &str) -> Error {
    Error::new("err.parent.ms2").with("why", why)
}

/// The number of a file of the disk (`fid`).
fn fid_of(v: &Value) -> Result<u32> {
    v["fid"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| bad("fid"))
}

/// The fields of a `parentms2` request besides its bytes: the name the card keeps, the scan, the sample (vendor files) and the card's SHA-256.
struct Asked {
    file: String,
    scan: i64,
    sample: Option<u32>,
    sha: Option<String>,
}

impl Asked {
    fn of(v: &Value, set: bool) -> Result<Asked> {
        let whole = |k: &str| v[k].as_f64().filter(|s| *s >= 0.0 && s.fract() == 0.0);
        let file = v["file"].as_str().ok_or_else(|| bad("file"))?.to_string();
        let scan = whole("scan").ok_or_else(|| bad("scan"))? as i64;
        let sample = match &v["sample"] {
            Value::Null => None,
            _ if set => Some(whole("sample").ok_or_else(|| bad("sample"))? as u32),
            _ => None,
        };
        let sha = v["card_sha256"].as_str().map(str::to_string);
        Ok(Asked {
            file,
            scan,
            sample,
            sha,
        })
    }
}

//! `mzlab-cli schema [NAME|--list]`: the JSON Schemas of `docs/schemi/`, embedded at build time. `--list` is the `schemas/1` document; `NAME`
//! (`error/1`, `mzflow/2`) prints that schema. The step and tool catalogs of the folder are data, not schemas, and are not embedded.

use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{text, write, Obj};

use crate::Outcome;

macro_rules! embed {
    ($($f:literal),* $(,)?) => {
        pub(crate) static FILES: &[(&str, &str)] = &[$(($f, include_str!(concat!("../../../docs/schemi/", $f)))),*];
    };
}

embed!(
    "analysis-1.json",
    "archive-1.json",
    "annotations-1.json",
    "biot-input-1.json",
    "bp4nta-1.json",
    "ccs-1.json",
    "peptide-1.json",
    "peptide-dia-1.json",
    "peptide-panel-1.json",
    "peptide-search-1.json",
    "glycopeptide-search-1.json",
    "protein-quant-1.json",
    "assist-roles-1.json",
    "carryover-1.json",
    "channels-1.json",
    "check-1.json",
    "companions-1.json",
    "halogen-1.json",
    "background-1.json",
    "compare-1.json",
    "composition-1.json",
    "pfas-1.json",
    "cip-1.json",
    "fukui-drawn-1.json",
    "fukui-fixed-1.json",
    "fukui-gate-1.json",
    "fukui-sites-1.json",
    "fukui-view-1.json",
    "commands-2.json",
    "commands-find-1.json",
    "convert-1.json",
    "compact-steps-1.json",
    "conditions-1.json",
    "context-1.json",
    "cut-1.json",
    "dad-delay-1.json",
    "dad-purity-1.json",
    "decision_saved-1.json",
    "descriptors-1.json",
    "design-1.json",
    "design_canonical-1.json",
    "design_check-1.json",
    "design_proposal-1.json",
    "draw-1.json",
    "draw_edit-1.json",
    "draw-image-1.json",
    "elements-1.json",
    "estimate-1.json",
    "estimates-1.json",
    "error-1.json",
    "evalrun-1.json",
    "evid-1.json",
    "figure-export-1.json",
    "feature_card-1.json",
    "feature_decisions-1.json",
    "feature_pipeline-3.json",
    "feature_slots-1.json",
    "tags-1.json",
    "tptab-1.json",
    "attrib-1.json",
    "feature_uv-1.json",
    "features-notes-1.json",
    "kin_series-1.json",
    "qc-2.json",
    "series-qc-1.json",
    "row-evidence-1.json",
    "features-plan-1.json",
    "features-report-1.json",
    "file_info-1.json",
    "file_method-1.json",
    "sequence-1.json",
    "functions-1.json",
    "filtri-1.json",
    "flowcheck-1.json",
    "flow-import-1.json",
    "lipid-amounts-1.json",
    "study-1.json",
    "flow-results-1.json",
    "flowpkg-info-1.json",
    "methods-sheets-1.json",
    "methods-check-1.json",
    "flowauto-1.json",
    "flowbatch-1.json",
    "flowsweep-1.json",
    "flowqueue-1.json",
    "flowpreview-1.json",
    "flowcommand-1.json",
    "recipes-1.json",
    "flowdry-1.json",
    "flowlive-1.json",
    "flowrun-1.json",
    "folder-1.json",
    "frag-atoms-1.json",
    "fragrules-1.json",
    "grafico-1.json",
    "groups-1.json",
    "highlight-1.json",
    "glycan-1.json",
    "hypotheses-3.json",
    "imported-1.json",
    "insilico-1.json",
    "inspection-1.json",
    "interp-1.json",
    "iso-fit-1.json",
    "spec-deconv-1.json",
    "iso-fit-batch-1.json",
    "isotope-simulation-1.json",
    "ion_mz-1.json",
    "ms2-annot-1.json",
    "querychecks-1.json",
    "ion_pattern-1.json",
    "index-build-1.json",
    "items-1.json",
    "layout-1.json",
    "layout-check-1.json",
    "layout-render-1.json",
    "method-check-1.json",
    "raw-cache-1.json",
    "raw-companions-1.json",
    "raw-info-1.json",
    "raw-isotopes-1.json",
    "raw-mdf-1.json",
    "raw-ms2-1.json",
    "raw-plan-1.json",
    "raw-profile-1.json",
    "raw-scan-1.json",
    "raw-tic-1.json",
    "scaninfo-1.json",
    "raw-where-1.json",
    "raw-xic-1.json",
    "pack-run-1.json",
    "unpack-run-1.json",
    "unzip-run-1.json",
    "public-files-1.json",
    "verify-pack-1.json",
    "kinetic-class-1.json",
    "trend-1.json",
    "covariate-1.json",
    "removal-1.json",
    "pillars-1.json",
    "tp-scheme-1.json",
    "label-1.json",
    "lib-default-1.json",
    "sirius-send-1.json",
    "sirius-status-1.json",
    "lib-find-1.json",
    "lib-import-1.json",
    "lib-manifest-1.json",
    "lib-sources-1.json",
    "libmatch-1.json",
    "libmatch-coisolation-1.json",
    "link-1.json",
    "liste-1.json",
    "llm-conv-1.json",
    "llm-provider-1.json",
    "llmlog-1.json",
    "llmreg-1.json",
    "massacc-1.json",
    "mcp-apps-1.json",
    "mcp-config-1.json",
    "mcp-connect-1.json",
    "raw-events-1.json",
    "raw-log-1.json",
    "quant-targets-1.json",
    "quant-targets-plan-1.json",
    "mechanism-1.json",
    "msp-edit-1.json",
    "mobility-map-1.json",
    "ion-image-1.json",
    "tic-ion-1.json",
    "mobility-spectrum-1.json",
    "mobility-trace-1.json",
    "mobilogram-1.json",
    "row-mobility-1.json",
    "table-spectra-1.json",
    "molecules-1.json",
    "msn-figures-1.json",
    "msn-graph-1.json",
    "msn-tree-1.json",
    "msn-lib-export-1.json",
    "mol-find-1.json",
    "msn-lib-op-1.json",
    "msn-lib-1.json",
    "msn-rules-1.json",
    "msn-rules-sum-1.json",
    "msn-search-1.json",
    "msn-summary-1.json",
    "ms2links-1.json",
    "mz-match-1.json",
    "mzflow-2.json",
    "mzml-validation-1.json",
    "mzml-write-1.json",
    "mzpeak-write-1.json",
    "mgf-write-1.json",
    "mzrun-2.json",
    "noise-floor-1.json",
    "qaqc-1.json",
    "ri-ladder-1.json",
    "trace-candidates-1.json",
    "normative-build-1.json",
    "open-1.json",
    "pair-1.json",
    "param-choices-1.json",
    "param-proposal-1.json",
    "parent-1.json",
    "parentms2-1.json",
    "parentmsn-1.json",
    "peak-auto-1.json",
    "peak-auto-lr-1.json",
    "peak-table-auto-1.json",
    "peak-windows-1.json",
    "plausible-1.json",
    "polpair-1.json",
    "prov-1.json",
    "read-1.json",
    "reading-1.json",
    "replay-1.json",
    "reflist-1.json",
    "reflist-builtin-1.json",
    "regole_tp-3.json",
    "rete-1.json",
    "rowfilter-1.json",
    "run-report-2.json",
    "runorder-1.json",
    "sample-check-1.json",
    "sample-import-1.json",
    "sample-list-1.json",
    "sample-pair-1.json",
    "sample-select-1.json",
    "sample-vars-1.json",
    "samples-1.json",
    "residual-1.json",
    "row-2.json",
    "row_traces-2.json",
    "row_traces_set-1.json",
    "row_traces_plan-1.json",
    "scanlist-1.json",
    "schemas-1.json",
    "screen-1.json",
    "search-1.json",
    "cmd-fuzzy-1.json",
    "selection-1.json",
    "signals-1.json",
    "spectrum-1.json",
    "spectrum-injections-1.json",
    "spectrum-ions-1.json",
    "spectrum-bins-1.json",
    "spectrum-compare-1.json",
    "spectrum-export-1.json",
    "spectrum-export-options-1.json",
    "step-params-1.json",
    "substructure-1.json",
    "substructure_db-1.json",
    "tabcheck-1.json",
    "tables-1.json",
    "tablediff-1.json",
    "tools-compact-1.json",
    "tools-schema-1.json",
    "tp-2.json",
    "tp-evidence-1.json",
    "why-missing-1.json",
    "tp-pairing-1.json",
    "tp-structures-1.json",
    "trace-1.json",
    "trace-set-1.json",
    "union-1.json",
    "uvband-1.json",
    "verify-1.json",
    "licenses-1.json",
    "serve-1.json",
    "report-1.json",
    "version-1.json",
    "xicplan-1.json",
);

/// Reads a plain (unescaped) top-level string field from the start of a JSON object without parsing the whole schema.
fn top_str<'a>(src: &'a str, key: &str) -> Option<&'a str> {
    let limit = src.floor_char_boundary(src.len().min(512));
    let head = &src[..limit];
    let after_open = head.find('{')? + 1;
    let end = head[after_open..]
        .find('{')
        .map_or(head.len(), |p| after_open + p);
    let head = &head[after_open..end];
    let mut at = 0;
    while let Some(pos) = head[at..].find(key) {
        let kstart = at + pos;
        let rest = &head[kstart + key.len()..];
        let before_ok = kstart > 0 && head.as_bytes()[kstart - 1] == b'"';
        if before_ok
            && let Some(after_q) = rest.strip_prefix('"')
            && let Some(after_colon) = after_q.trim_start().strip_prefix(':')
            && let Some(val_start) = after_colon.trim_start().strip_prefix('"')
            && let Some(end) = val_start.find('"')
        {
            let val = &val_start[..end];
            if !val.as_bytes().contains(&b'\\') {
                return Some(val);
            }
            return None;
        }
        at = kstart + key.len();
    }
    None
}

/// Full-parse fallback for `head`.
fn head_parse(src: &str) -> (String, String) {
    let v = parse(src.as_bytes()).unwrap_or(Value::Null);
    let get = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    (get("$id"), get("title"))
}

/// The name (`$id`) and the title of an embedded schema.
fn head(src: &str) -> (String, String) {
    if let (Some(id), Some(title)) = (top_str(src, "$id"), top_str(src, "title")) {
        return (id.to_string(), title.to_string());
    }
    head_parse(src)
}

/// Every embedded schema: name, title, text; sorted by name.
pub(crate) fn all() -> Vec<(String, String, &'static str)> {
    let mut v: Vec<_> = FILES
        .iter()
        .map(|(_, src)| {
            let (n, t) = head(src);
            (n, t, *src)
        })
        .collect();
    v.sort();
    v
}

pub(crate) fn list_json() -> String {
    let items = all()
        .iter()
        .map(|(n, t, s)| {
            Obj::new()
                .put("name", text(n))
                .put("title", text(t))
                .i("bytes", s.len() as i64)
                .done()
        })
        .collect();
    write(
        &Obj::new()
            .put("schema", text("schemas/1"))
            .put("schemas", Value::Arr(items))
            .done(),
    ) + "\n"
}

fn find_schema(want: &str) -> Option<&'static str> {
    FILES.iter().find_map(|(_, src)| {
        let id_match = match top_str(src, "$id") {
            Some(id) => id == want,
            None => head_parse(src).0 == want,
        };
        id_match.then_some(*src)
    })
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let mut name = None;
    let mut list = false;
    for a in args {
        match a.as_str() {
            "--list" => list = true,
            "--json" => {}
            s if s.starts_with('-') => return Outcome::fail(&format!("unknown option {s}")),
            _ if name.is_none() => name = Some(a),
            _ => return Outcome::fail("one schema name at most"),
        }
    }
    let Some(want) = name.filter(|_| !list) else {
        return Outcome::ok(list_json().into_bytes());
    };
    match find_schema(&want) {
        Some(src) => Outcome::ok(src.as_bytes().to_vec()),
        None => {
            let err = mzlab_core::Error::new("err.cli.schema.unknown").with("name", want);
            Outcome::fail_error(&err).with_hint("mzlab-cli schema --list lists the schemas")
        }
    }
}

#[cfg(test)]
#[test]
fn fast_head_matches_full_parse_for_every_embedded_schema() {
    for (file, src) in FILES {
        assert_eq!(head(src), head_parse(src), "{file}");
    }
}

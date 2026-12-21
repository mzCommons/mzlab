//! The native executor of `msn.figure@1`: the figure of the fragmentation graph `msn-graph/1` of `spectra.msn_graph` as an SVG, a stand-alone HTML or a PNG,
//! the same bytes as `mzlab-cli msn figure` and, for svg and html, as the `.wasm` `msnfigura` of the browser. It is a step of its own, after the
//! graph: the figure needs only the graph (the raw file is not read again), and a Flow output holds one file, so each format is one run of the step
//! (`--set figure.format=html`).

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::json::Value;
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

use crate::flow::{read_one, Exec, FileRunner};
use crate::msn_outputs::{bytes, Format};
use mzlab_feat::msnfigure::{bad_param, figure_text, View};

/// The executor of the step, read by the runner after its own list.
pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("msn.figure", Exec::File("figure", figure_job))];

/// `msn.figure@1`: one figure of the graph.
pub fn figure_step() -> Step {
    Step {
        ins: vec![Port::new("graph", DataType::Report, "Fragmentation graph (msn-graph/1)")],
        outs: vec![Port::new("figure", DataType::Report, "Figure of the graph (SVG, HTML or PNG)")],
        params: vec![
            Param::choice("format", "Format", &["svg", "html", "png"])
                .default_str("svg")
                .doc("svg: the static figure, colours written in the file; html: one file with no external resource, two views, data table and downloads; png: the SVG rasterised (only in a build with the cargo feature `png`)"),
            Param::choice("view", "View", &["tree", "radial"])
                .default_str("tree")
                .doc("tree: columns by MS level; radial: the precursor in the centre, one ring per step of the best path (the HTML has both and opens on this one)"),
        ],
        runs_in: RunsIn {
            wasm: Some("msnfigura"),
            wasm_ceiling_bytes: Some(512_000),
            native: true,
        },
        errors: vec!["err.msnfigura.bad", "err.msnfigura.empty", "err.msnfigura.png", "err.msnfigura.png.render"],
        ..Step::core(
            "msn.figure",
            "MSn graph as a figure",
            "Draws the fragmentation graph as an SVG, a stand-alone HTML or a PNG: ions with m/z, relative intensity, MS levels and the proposed formulas, arrows for the neutral losses. The formulas are candidates of the graph, not identifications.",
        )
    }
}

fn param<'a>(job: &'a Job, name: &str) -> Option<&'a str> {
    job.resolved
        .params
        .iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v): &(String, Value)| v.str())
}

fn figure_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let graph = read_one(r, job, "graph")?.1;
    let (format, view) = (
        param(job, "format").unwrap_or("svg"),
        param(job, "view").unwrap_or("tree"),
    );
    // png is rasterized here (resvg, feature `png`); svg and html are the text the `.wasm` `msnfigura` writes too
    let bytes = if format == "png" {
        let text = String::from_utf8(graph).map_err(|_| Error::new("err.msnfigura.bad"))?;
        let view = View::from_name(view).ok_or_else(|| bad_param("view", view))?;
        bytes(&text, Format::Png, view)?
    } else {
        figure_text(&graph, format, view)?.into_bytes()
    };
    let out = r.work.join(format!("{}.{format}", job.instance.id));
    crate::flow_out::lock::put(&out, bytes)?;
    r.keep(out, DataType::Report)
}

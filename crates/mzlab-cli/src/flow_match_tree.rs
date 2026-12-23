//! The `tree` algorithm of `spectra.match@1` on files: the graph `msn-graph/1` in `query` against the library `msn-lib/1`. The search is
//! `mzlab_core::msngraph::step_search`, the function the page runs too.

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::Job;
use mzlab_core::msngraph::step_search;

use crate::flow_match::Named;

fn text<'a>(f: Named<'a>) -> Result<&'a str> {
    std::str::from_utf8(f.1).map_err(|_| Error::new("err.flow.match.format").with("file", f.0))
}

/// Runs the search of the job on the texts in `query` (graph) and `library`.
pub(crate) fn tree_text(job: &Job, query: Named, library: Named) -> Result<String> {
    let params = &job.resolved.params;
    let param = |name: &str| params.iter().find(|(k, _)| k == name).map(|(_, v)| v);
    step_search(&param, job.step.id, text(query)?, text(library)?)
}

//! Build the same precursor groups as the Scan graph request.
use super::{io, Args, Error, Graph, Grouping, MemBudget, Options, Path, Result};
use mzlab_core::budget::sha256_hex_read;
use mzlab_core::msngraph::{from_request, graph_json};
use mzlab_core::msntree_build::Tol;
use mzlab_core::mzmlwrite::Options as MzmlOpzioni;
use mzlab_core::readers_mzml::Peaks;

pub(super) fn tolerance(text: String) -> std::result::Result<Tol, String> {
    if text.trim().is_empty() {
        return Err("--precursor-tol needs a value".into());
    }
    from_request(&|key| (key == "tol").then(|| text.clone()))
        .map(|(_, group)| group.tol)
        .map_err(|_| "--precursor-tol needs nom or a positive tolerance in Da or ppm".into())
}

impl Args {
    pub(crate) fn tree(&self, tmp: &Path) -> Result<(Graph, String)> {
        checked(&self.file, &self.o, tmp, &self.group)
    }
}

pub fn graph(file: &Path, o: &Options, tmp: &Path) -> Result<(Graph, String)> {
    build(file, o, tmp, &Grouping::default())
}

pub fn graph_of_tree(file: &Path, o: &Options, tmp: &Path) -> Result<(Graph, String)> {
    checked(file, o, tmp, &Grouping::default())
}

/// The graph of `file`, its index built in `tmp`: an mzML is read as it is, any other dataset a reader takes (a Thermo `.raw`, ...) is first written to
/// `tmp` as mzML with the peaks of the file.
fn build(file: &Path, o: &Options, tmp: &Path, group: &Grouping) -> Result<(Graph, String)> {
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    crate::flow_set::present(file)?;
    let converted = tmp.join("0.mzML");
    let is_mzml = name.to_lowercase().ends_with(".mzml");
    if !is_mzml {
        let (peaks, opz) = (Peaks::File, MzmlOpzioni::default());
        crate::flow_base::write_mzml(file, None, &converted, peaks, opz)?;
    }
    let source = if is_mzml { file } else { &converted };
    let idx = tmp.join("0.mzidx");
    crate::build_index(source, &idx, mzlab_core::budget_auto::native_index_budget())?;
    let sha = sha256_hex_read(std::fs::File::open(&idx).map_err(io)?).map_err(io)?;
    let scans = crate::open(&idx)?.scans;
    let mut m = std::fs::File::open(source).map_err(io)?;
    let mut o = mzlab_feat::chem::rules::with_expected(o);
    if o.budget == usize::MAX {
        o.budget = MemBudget::mb(mzlab_core::budget_auto::native_auto_mb()).cap();
    }
    let o = &o;
    graph_json(&scans, &mut m, (&name, &sha), (o, group))
}

/// `graph`, refused when the file has no MSn scan with its path: the graph and the library entry of nothing would look like an answer.
pub(super) fn checked(
    file: &Path,
    o: &Options,
    tmp: &Path,
    group: &Grouping,
) -> Result<(Graph, String)> {
    let (g, json) = build(file, o, tmp, group)?;
    if g.nodes.is_empty() && g.spettri.is_empty() {
        return Err(Error::new("err.tree.noPath"));
    }
    Ok((g, json))
}

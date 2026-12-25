//! The metadata tables of one kind of entity (spectra, wavelength spectra, chromatograms): a row for each one, and rows for its scans, precursors, selected ions and products.
//! They are compressed in memory as they grow and go to the archive at the end.
use std::collections::HashMap;

use mzlab_core::error::{Error, Result};
use mzlab_core::mzml_validate::{is_term, Class};
use mzlab_parquet::write::{Kind, Node, TableWriter, Val};

use super::arrays::aux_node;
use super::columns::{self, dissociation, marker, mobility, Cols, Mapping};
use super::dom::{El, Groups};
use super::param::{list, list_node, params, text, Param, Seen};

/// What a row needs to know of the rest of the file.
#[derive(Default)]
pub struct File {
    pub groups: Groups,
    pub seen: Seen,
    /// The number of each instrument configuration.
    pub instruments: HashMap<String, i64>,
    pub default_instrument: i64,
    /// The index of each spectrum by its id.
    pub spectra: HashMap<String, i64>,
}

/// A finished member: its name, what it is, its bytes and its column mapping.
pub struct Done {
    pub name: String,
    pub entity: &'static str,
    pub kind: &'static str,
    pub bytes: Vec<u8>,
    pub mapping: String,
}

struct Table {
    kind: &'static str,
    w: TableWriter,
    buf: Vec<u8>,
    rows: i64,
}

impl Table {
    fn new(kind: &'static str, nodes: Vec<Node>) -> Table {
        Table {
            kind,
            w: TableWriter::new(nodes),
            buf: Vec::new(),
            rows: 0,
        }
    }
    fn row(&mut self, v: &[Val]) -> Result<()> {
        self.rows += 1;
        self.w
            .row(&mut self.buf, v)
            .map_err(|e| Error::io("err.file.mzpeakWrite", e))
    }
}

/// The columns of a table that are terms.
struct Terms {
    meta: Cols,
    scan: Cols,
    window: Cols,
    isolation: Cols,
    activation: Cols,
    ion: Cols,
    product: Cols,
}

pub struct Rows {
    entity: &'static str,
    /// The name of its members without `.parquet`.
    file: &'static str,
    terms: Terms,
    meta: Table,
    scans: Table,
    precursors: Table,
    ions: Table,
    products: Table,
}

/// How many points an entity has as a profile and as peaks, and its arrays that are not columns.
#[derive(Default)]
pub struct Signals {
    pub points: Option<u64>,
    pub peaks: Option<u64>,
    pub aux: Vec<Val>,
}

fn int(name: &str) -> Node {
    Node::leaf(name, Kind::U64)
}
fn word(name: &str) -> Node {
    Node::leaf(name, Kind::Text)
}
fn count(n: Option<u64>) -> Val {
    n.map_or(Val::Null, |n| Val::Int(n as i64))
}

fn isolation_node(c: &Cols) -> Node {
    let mut n = c.nodes();
    n.push(list_node());
    Node::group("isolation_window", n)
}

/// The nodes of the entity table, in the order of `Rows::meta_row`.
fn meta_nodes(entity: &str, c: &Cols) -> Vec<Node> {
    let mut n = vec![int("index"), word("id")];
    match entity {
        "chromatogram" => n.extend([
            Node::leaf("scan_polarity", Kind::I8),
            word("chromatogram_type"),
        ]),
        _ => n.extend([
            Node::leaf("time", Kind::F64),
            Node::leaf("scan_polarity", Kind::I8),
            word("spectrum_representation"),
            word("spectrum_type"),
            word("spectra_combination"),
        ]),
    }
    n.extend(c.nodes());
    n.push(int("number_of_data_points"));
    if entity == "spectrum" {
        n.push(int("number_of_peaks"));
    }
    n.extend([word("data_processing_id"), list_node(), aux_node()]);
    n.push(Node::leaf("number_of_auxiliary_arrays", Kind::U32));
    n
}

impl Rows {
    pub fn new(entity: &'static str) -> Rows {
        let (file, meta) = match entity {
            "chromatogram" => ("chromatograms_metadata", columns::chromatogram()),
            "spectrum" => ("spectra_metadata", columns::spectrum()),
            _ => ("wavelength_spectra_metadata", columns::wavelength()),
        };
        let t = Terms {
            meta,
            scan: columns::scan(),
            window: columns::scan_window(),
            isolation: columns::isolation(),
            activation: columns::activation(),
            ion: columns::ion(),
            product: columns::isolation(),
        };
        let mobile = || {
            [
                Node::leaf("ion_mobility_value", Kind::F64),
                word("ion_mobility_type"),
            ]
        };
        let mut scan = vec![int("source_index"), int("scan_index")];
        scan.extend(t.scan.nodes());
        scan.extend(mobile());
        scan.extend([
            Node::leaf("instrument_configuration_id", Kind::U32),
            word("spectrum_reference"),
        ]);
        scan.push(list_node());
        let mut window = t.window.nodes();
        window.push(list_node());
        scan.push(Node::list("scan_windows", Node::group("item", window)));
        let mut activation = vec![word("dissociation_method")];
        activation.extend(t.activation.nodes());
        activation.push(list_node());
        let precursor = vec![
            int("source_index"),
            int("precursor_index"),
            word("precursor_id"),
            isolation_node(&t.isolation),
            Node::group("activation", activation),
        ];
        let mut ion = vec![
            int("source_index"),
            int("precursor_index"),
            int("selected_ion_index"),
        ];
        ion.extend(t.ion.nodes());
        ion.extend(mobile());
        ion.push(list_node());
        let product = vec![
            int("source_index"),
            int("precursor_index"),
            int("product_index"),
            isolation_node(&t.product),
            list_node(),
        ];
        Rows {
            entity,
            file,
            meta: Table::new("metadata", meta_nodes(entity, &t.meta)),
            scans: Table::new("scans", scan),
            precursors: Table::new("precursors", precursor),
            ions: Table::new("selected_ions", ion),
            products: Table::new("products", product),
            terms: t,
        }
    }

    /// The index that the next entity gets.
    pub fn next(&self) -> u64 {
        self.meta.rows as u64
    }

    /// The rows of the spectrum or chromatogram `e`, whose terms are `p`.
    pub fn add(
        &mut self,
        e: &El,
        mut p: Vec<Param>,
        s: Signals,
        dp: &str,
        f: &mut File,
    ) -> Result<()> {
        let k = self.meta.rows;
        let mut combination = None;
        let mut first = Val::Null;
        if let Some(l) = e.kid("scanList") {
            let mut own = params(l, &f.groups, &mut f.seen);
            combination = marker(&mut own, combines);
            p.extend(own);
            for scan in l.kids.iter().filter(|x| x.name == "scan") {
                let time = self.scan(k, scan, f)?;
                if first == Val::Null {
                    first = time;
                }
            }
        }
        self.meta_row(e, p, s, dp, combination, first)?;
        // a chromatogram has its precursor and its product without a list
        let one = |name: &'static str| e.kids.iter().filter(move |x| x.name == name);
        let mut parents = Vec::new();
        for x in e.items("precursorList").iter().chain(one("precursor")) {
            parents.push(self.precursor(k, x, f)?);
        }
        for x in e.items("productList").iter().chain(one("product")) {
            // the product of a reaction belongs to its one precursor
            let parent = if let [one] = &parents[..] {
                one.clone()
            } else {
                Val::Null
            };
            self.product(k, x, parent, f)?;
        }
        Ok(())
    }

    fn meta_row(
        &mut self,
        e: &El,
        mut p: Vec<Param>,
        s: Signals,
        dp: &str,
        combination: Option<String>,
        time: Val,
    ) -> Result<()> {
        let id = text(e.attr("id").unwrap_or_default());
        let polarity = match marker(&mut p, |a| a == "MS:1000130" || a == "MS:1000129") {
            Some(a) => Val::Int(if a == "MS:1000130" { 1 } else { -1 }),
            None => Val::Null,
        };
        let mut v = vec![Val::Int(self.meta.rows), id];
        if self.entity == "chromatogram" {
            let kind = marker(&mut p, |a| is_term(a, Class::ChromType));
            v.extend([polarity, kind.map_or(Val::Null, Val::Text)]);
        } else {
            let shape = marker(&mut p, |a| a == "MS:1000127" || a == "MS:1000128");
            let shape = shape.unwrap_or_else(|| "MS:1000128".into());
            let kind = marker(&mut p, |a| is_term(a, Class::SpectrumType));
            // the format wants a type: without one, what the level says
            let kind = kind.unwrap_or_else(|| {
                let level = p
                    .iter()
                    .find(|p| p.acc == "MS:1000511")
                    .and_then(Param::number);
                match level {
                    Some(1.0) => "MS:1000579".into(),
                    Some(l) if l > 1.0 => "MS:1000580".into(),
                    _ => "MS:1000294".into(),
                }
            });
            let combination = combination.unwrap_or_else(|| "MS:1000795".into());
            v.extend([time, polarity]);
            v.extend([shape, kind, combination].map(Val::Text));
        }
        v.extend(self.terms.meta.take(&mut p));
        v.push(count(s.points));
        if self.entity == "spectrum" {
            v.push(count(s.peaks));
        }
        let aux = Val::Int(s.aux.len() as i64);
        v.extend([text(dp), list(&p), Val::List(s.aux), aux]);
        self.meta.row(&v)
    }

    /// Gives the start time of the scan.
    fn scan(&mut self, k: i64, e: &El, f: &mut File) -> Result<Val> {
        let mut p = params(e, &f.groups, &mut f.seen);
        let mut v = vec![Val::Int(k), Val::Int(self.scans.rows)];
        v.extend(self.terms.scan.take(&mut p));
        let time = v[2].clone();
        v.extend(mobility(&mut p));
        let config = e
            .attr("instrumentConfigurationRef")
            .and_then(|r| f.instruments.get(r));
        v.push(Val::Int(*config.unwrap_or(&f.default_instrument)));
        let other = e.attr("spectrumRef").or(e.attr("externalSpectrumID"));
        v.extend([text(other.unwrap_or_default()), list(&p)]);
        let mut windows = Vec::new();
        for w in e.items("scanWindowList") {
            let mut p = params(w, &f.groups, &mut f.seen);
            let mut g = self.terms.window.take(&mut p);
            g.push(list(&p));
            windows.push(Val::Group(g));
        }
        v.push(Val::List(windows));
        self.scans.row(&v)?;
        Ok(time)
    }

    /// Gives the index of the parent spectrum, when it is in the file.
    fn precursor(&mut self, k: i64, e: &El, f: &mut File) -> Result<Val> {
        let id = e.attr("spectrumRef").or(e.attr("externalSpectrumID"));
        let parent = e.attr("spectrumRef").and_then(|r| f.spectra.get(r));
        let parent = parent.map_or(Val::Null, |i| Val::Int(*i));
        let window = window(e, &mut self.terms.isolation, f);
        let mut p = e
            .kid("activation")
            .map_or(Vec::new(), |a| params(a, &f.groups, &mut f.seen));
        let method = marker(&mut p, dissociation).unwrap_or_default();
        let mut act = vec![text(&method)];
        act.extend(self.terms.activation.take(&mut p));
        act.push(list(&p));
        let row = [
            Val::Int(k),
            parent.clone(),
            text(id.unwrap_or_default()),
            window,
            Val::Group(act),
        ];
        self.precursors.row(&row)?;

        for i in e.items("selectedIonList") {
            let mut p = params(i, &f.groups, &mut f.seen);
            let mut v = vec![Val::Int(k), parent.clone(), Val::Int(self.ions.rows)];
            v.extend(self.terms.ion.take(&mut p));
            v.extend(mobility(&mut p));
            v.push(list(&p));
            self.ions.row(&v)?;
        }
        Ok(parent)
    }

    fn product(&mut self, k: i64, e: &El, parent: Val, f: &mut File) -> Result<()> {
        let window = window(e, &mut self.terms.product, f);
        let n = Val::Int(self.products.rows);
        self.products
            .row(&[Val::Int(k), parent, n, window, Val::List(Vec::new())])
    }

    /// The members of the tables that have rows, with the same key-value `kv` in each.
    pub fn finish(self, kv: &[(&str, &str)], seen: &mut Seen) -> Result<Vec<Done>> {
        let (t, mut out) = (&self.terms, Vec::new());
        let n = self.meta.rows.to_string();
        let key = format!("{}_count", self.entity);
        let mut kv = kv.to_vec();
        kv.push((&key, &n));
        for mut x in [
            self.meta,
            self.scans,
            self.precursors,
            self.ions,
            self.products,
        ] {
            if x.rows == 0 {
                continue;
            }
            let mut m = Mapping::default();
            match x.kind {
                "metadata" => {
                    meta_mapping(self.entity, &mut m);
                    t.meta.mapping(&mut m);
                }
                "scans" => {
                    t.scan.mapping(&mut m);
                    t.window.mapping(&mut m);
                }
                "precursors" => {
                    t.isolation.mapping(&mut m);
                    m.add(
                        "dissociation method",
                        "activation.dissociation_method",
                        "MS:1000044",
                        "",
                        true,
                    );
                    t.activation.mapping(&mut m);
                }
                "selected_ions" => t.ion.mapping(&mut m),
                _ => t.product.mapping(&mut m),
            }
            seen.term("UO:");
            x.w.finish(&mut x.buf, &kv)
                .map_err(|e| Error::io("err.file.mzpeakWrite", e))?;
            out.push(Done {
                name: match x.kind {
                    "metadata" => format!("{}.parquet", self.file),
                    k => format!("{}_{k}.parquet", self.file),
                },
                entity: self.entity,
                kind: x.kind,
                bytes: x.buf,
                mapping: m.json(),
            });
        }
        Ok(out)
    }
}

fn combines(acc: &str) -> bool {
    ["MS:1000571", "MS:1000573", "MS:1000575", "MS:1000795"].contains(&acc)
}

fn meta_mapping(entity: &str, m: &mut Mapping) {
    m.add("scan polarity", "scan_polarity", "MS:1000465", "", false);
    if entity == "chromatogram" {
        m.add(
            "chromatogram type",
            "chromatogram_type",
            "MS:1000626",
            "",
            true,
        );
    } else {
        let shape = "spectrum_representation";
        m.add("spectrum representation", shape, "MS:1000525", "", true);
        m.add("spectrum type", "spectrum_type", "MS:1000559", "", true);
        m.add(
            "spectra combination",
            "spectra_combination",
            "MS:1000570",
            "",
            true,
        );
    }
    m.add(
        "number of data points",
        "number_of_data_points",
        "MS:1003060",
        "",
        false,
    );
    if entity == "spectrum" {
        m.add(
            "number of peaks",
            "number_of_peaks",
            "MS:1003059",
            "",
            false,
        );
    }
}

/// The `isolation_window` group of a precursor or of a product.
fn window(e: &El, cols: &mut Cols, f: &mut File) -> Val {
    let Some(w) = e.kid("isolationWindow") else {
        return Val::Null;
    };
    let mut p = params(w, &f.groups, &mut f.seen);
    let mut v = cols.take(&mut p);
    v.push(list(&p));
    Val::Group(v)
}

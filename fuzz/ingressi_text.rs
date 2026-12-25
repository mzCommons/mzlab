//! Entry points of the fuzz targets of the files that are not spectra: archives, structures, tables, plans and sample lists. As in `ingressi.rs`, every function takes
//! arbitrary bytes and must return, never panic, loop or take memory the input does not justify. The first byte picks the reader (`% n`), the rest is the file.
//! Kept apart because it needs `mzlab-feat` and `mzlab-mol`; `crates/mzlab-cli/tests/fuzz_text.rs` runs the same functions on the seeds and on the stored crashes.

use mzlab_core::error::Result;
use mzlab_core::pack_read::FileSink;

/// A sink that counts and drops the bytes.
struct Count(u64);

impl FileSink for Count {
    fn exists(&mut self, _: &str) -> Result<bool> {
        Ok(false)
    }
    fn begin(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn write(&mut self, b: &[u8]) -> Result<()> {
        self.0 += b.len() as u64;
        Ok(())
    }
    fn end(&mut self, _: bool) -> Result<()> {
        Ok(())
    }
}

fn split(data: &[u8]) -> Option<(u8, &[u8], &str)> {
    let (&f, body) = data.split_first()?;
    let text = match std::str::from_utf8(body) {
        Ok(t) => t,
        Err(e) => std::str::from_utf8(&body[..e.valid_up_to()]).unwrap_or(""),
    };
    Some((f, body, text))
}

/// `.zip` archives and the manifest of a pack.
pub fn archives(data: &[u8]) {
    let Some((f, body, _)) = split(data) else {
        return;
    };
    match f % 2 {
        0 => {
            let (mut src, mut sink) = (body.to_vec(), Count(0));
            let len = body.len() as u64;
            let _ = mzlab_core::zipread::unzip(
                &mut src,
                len,
                "in.zip",
                &mut sink,
                mzlab_core::zipread::Limit::Usual(64 << 20),
                false,
                false,
            );
        }
        _ => {
            let _ = mzlab_core::pack::parse_manifest(body);
        }
    }
}

/// The files and texts of Draw: molfile, SMILES, the structure files, a substructure query.
pub fn structures(data: &[u8]) {
    let Some((f, body, text)) = split(data) else {
        return;
    };
    match f % 6 {
        0 => drop(mzlab_mol::Mol::from_smiles(text)),
        1 => drop(mzlab_mol::Mol::from_molfile(text)),
        2 => drop(mzlab_mol::Mol::from_json(text)),
        3 => drop(mzlab_feat::chem::structure_file::open_json_bytes(body)),
        4 => drop(mzlab_feat::chem::graph::Mol::parse(text)),
        _ => drop(mzlab_feat::chem::graph::Mol::from_molfile(text)),
    }
}

/// Feature tables, lists and the tables of other programs.
pub fn tables(data: &[u8]) {
    let Some((f, body, text)) = split(data) else {
        return;
    };
    match f % 10 {
        0 => drop(mzlab_feat::store::read_table(body)),
        1 => drop(mzlab_feat::store::read_file(body)),
        2 => drop(mzlab_feat::suspects::Suspects::open(body)),
        3 => drop(mzlab_feat::import::read_quant(text, "x.csv", 1)),
        4 => drop(mzlab_feat::import::read_msdial(text, "x.txt", 1)),
        5 => drop(mzlab_feat::import::read_mgf(text)),
        6 => drop(mzlab_feat::lists::from_json(body)),
        7 => drop(mzlab_feat::lists::from_legacy_text(text)),
        8 => drop(mzlab_feat::quant_targets::parse(body)),
        _ => drop(mzlab_feat::transitions::parse(text)),
    }
}

/// Flow plans, sample lists, designs, gradients, sequences and formulas.
pub fn plans(data: &[u8]) {
    let Some((f, body, text)) = split(data) else {
        return;
    };
    match f % 9 {
        0 => drop(mzlab_core::flow::parse(body)),
        1 => drop(mzlab_core::samples::csv_read(text)),
        2 => drop(mzlab_core::samples::from_json(body)),
        3 => drop(mzlab_core::design::from_json(body)),
        4 => drop(mzlab_core::gradient::parse_csv(text)),
        5 => drop(mzlab_core::sequence::read(body, "x.sld")),
        6 => drop(mzlab_core::formula_any::parse_formula_any(text)),
        7 => drop(mzlab_core::molecules::from_json(body)),
        _ => drop(mzlab_core::composition::parse_elements(text)),
    }
}

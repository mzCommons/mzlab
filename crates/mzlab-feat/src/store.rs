//! Files of the feature tables: `.mzfeatf` (the table of one file, named `<sha256 of the input>.<fingerprint of the recipe>.mzfeatf`) and `.mzfeat`
//! (the aligned table of a series, `<series>.mzfeat`). Both have the same container, little-endian, versioned by the magic:
//!
//! `MZFEAT01` | meta length (u64) | meta (JSON text) | padding to 64 bytes | arrays, each starting at a multiple of 64 bytes from the end of the padding.
//!
//! The meta carries the recipe and its fingerprints, the version of the crate, the SHA-256 of every input file (from its index), the times (empty when
//! the bytes must be reproducible) and the directory of the arrays (`name`, `dtype`, `count`, `offset`). `evid` holds the graph of the proofs (`evid/1`, JSON): empty in
//! the file of one sample and when no graph was built. The bytes depend only on the table and on the meta given: no clock, no path.

use mzlab_core::budget::WriteAt;
use mzlab_core::error::Result;
use mzlab_core::json::Out;

use crate::kin_block::KinBlock;
use crate::rowident::adduct_names;
use crate::table::{Aligned, FileFeatures};
use crate::tp_block::TpBlock;

/// The old paths of the crate-internal base of the container (`interp::store`, `spill`), in `store_base` with the rest.
pub(crate) use crate::store_base::{bad, ALIGN, MAGIC, PIECE};
/// The old paths of the base of the container, which lives in `store_base` so that `store_read` and `evid` do not depend on `store`.
pub use crate::store_base::{Origin, Section, TABLE_FORMAT, TABLE_FORMAT_SNR};

/// The texts of a recipe that the meta of a container carries (`recipe::Recipe` implements it), so that `store` does not depend on the recipe.
pub trait RecipeTexts {
    fn file_text(&self) -> String;
    fn table_text(&self) -> String;
}

/// FNV-1a over `text` in two 64-bit lanes with different seeds: 32 hex digits.
pub fn fingerprint(text: &str) -> String {
    let (mut a, mut b) = (0xcbf29ce484222325u64, 0x84222325cbf29ce4u64);
    for &c in text.as_bytes() {
        a = (a ^ c as u64).wrapping_mul(0x100000001b3);
        b = (b ^ c as u64).wrapping_mul(0x100000001b3).rotate_left(5);
    }
    format!("{a:016x}{b:016x}")
}

/// A column of a container: a slice of one of the types of the format.
#[derive(Clone, Copy)]
enum Col<'a> {
    F64(&'a [f64]),
    F32(&'a [f32]),
    U32(&'a [u32]),
    U16(&'a [u16]),
    U8(&'a [u8]),
    I8(&'a [i8]),
}

macro_rules! put_le {
    ($seq:expr_2021, $v:expr_2021) => {
        for part in $v.chunks(PIECE) {
            $seq.buf.clear();
            $seq.buf.extend(part.iter().flat_map(|x| x.to_le_bytes()));
            $seq.flush()?;
        }
    };
}

impl Col<'_> {
    /// `(dtype, count, bytes per element)`.
    fn shape(&self) -> (&'static str, usize, usize) {
        match self {
            Col::F64(v) => ("f64", v.len(), 8),
            Col::F32(v) => ("f32", v.len(), 4),
            Col::U32(v) => ("u32", v.len(), 4),
            Col::U16(v) => ("u16", v.len(), 2),
            Col::U8(v) => ("u8", v.len(), 1),
            Col::I8(v) => ("i8", v.len(), 1),
        }
    }

    fn put<W: WriteAt>(&self, seq: &mut Seq<W>) -> Result<()> {
        match self {
            Col::F64(v) => put_le!(seq, v),
            Col::F32(v) => put_le!(seq, v),
            Col::U32(v) => put_le!(seq, v),
            Col::U16(v) => put_le!(seq, v),
            Col::U8(v) => seq.bytes(v)?,
            Col::I8(v) => {
                for part in v.chunks(PIECE) {
                    seq.buf.clear();
                    seq.buf.extend(part.iter().map(|&x| x as u8));
                    seq.flush()?;
                }
            }
        }
        Ok(())
    }
}

/// Sequential writer over a `WriteAt` with a reusable conversion buffer.
struct Seq<'a, W: WriteAt> {
    sink: &'a mut W,
    pos: u64,
    buf: Vec<u8>,
}

impl<W: WriteAt> Seq<'_, W> {
    fn bytes(&mut self, b: &[u8]) -> Result<()> {
        self.sink.write_at(self.pos, b)?;
        self.pos += b.len() as u64;
        Ok(())
    }

    /// Writes the conversion buffer.
    fn flush(&mut self) -> Result<()> {
        self.sink.write_at(self.pos, &self.buf)?;
        self.pos += self.buf.len() as u64;
        Ok(())
    }

    fn pad_to(&mut self, n: usize) -> Result<()> {
        let k = (n - (self.pos as usize) % n) % n;
        self.bytes(&[0u8; ALIGN][..k])
    }
}

/// Directory of the arrays: `(name, dtype, count, offset from the start of the data)` and the length of the data.
fn plan(
    cols: &[(&'static str, Col)],
    evid: usize,
) -> (Vec<(&'static str, &'static str, usize, usize)>, usize) {
    let (mut dir, mut at) = (Vec::with_capacity(cols.len() + 1), 0usize);
    let items = cols.iter().map(|(n, c)| (*n, c.shape()));
    for (name, (dtype, count, size)) in items.chain([("evid", ("u8", evid, 1))]) {
        at = at.div_ceil(ALIGN) * ALIGN;
        dir.push((name, dtype, count, at));
        at += count * size;
    }
    (dir, at)
}

/// The names of the adducts that the codes of `ion` stand for, as the meta `adducts`.
fn adducts_json(j: &mut Out) {
    j.raw(",\"adducts\":[");
    for (i, a) in adduct_names().iter().enumerate() {
        j.raw(if i > 0 { "," } else { "" }).str(a);
    }
    j.raw("]");
}

/// The JSON meta: format, versions, recipe, fingerprints, inputs, times, shape and directory of the arrays.
fn meta_json(
    kind: &str,
    text: &str,
    o: &Origin,
    shape: &[(&str, usize)],
    extra: &str,
    dir: &[(&'static str, &'static str, usize, usize)],
) -> String {
    let mut j = Out::default();
    j.raw("{\"format\":")
        .str(kind)
        .raw(",\"version\":")
        .int(if kind != "table" {
            1
        } else if dir.iter().any(|d| d.0 == "snr") {
            TABLE_FORMAT_SNR
        } else {
            TABLE_FORMAT
        })
        .raw(",\"crate\":")
        .str(env!("CARGO_PKG_VERSION"));
    j.raw(",\"feat_version\":")
        .int(crate::FEAT_VERSION as i64)
        .raw(",\"recipe\":")
        .str(text);
    j.raw(",\"recipe_hash\":")
        .str(&fingerprint(text))
        .raw(",\"inputs\":[");
    for (i, (name, sha)) in o.inputs.iter().enumerate() {
        j.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(name)
            .raw(",\"sha256\":")
            .str(sha);
        if let Some(original) = o.original(i) {
            j.raw(",\"original\":").str(original);
        }
        j.raw("}");
    }
    j.raw("]");
    if !o.facts.is_empty() {
        j.raw(",\"columns\":[");
        for (i, f) in o.facts.iter().enumerate() {
            j.raw(if i > 0 { "," } else { "" });
            f.write(&mut j);
        }
        j.raw("]");
    }
    if let Some(s) = &o.samples {
        j.raw(",\"samples\":").str(s);
    }
    j.raw(",\"times\":{");
    for (i, (step, secs)) in o.times.iter().enumerate() {
        j.raw(if i > 0 { "," } else { "" })
            .str(step)
            .raw(":")
            .num(*secs);
    }
    j.raw("}");
    for (k, n) in shape {
        j.raw(",").str(k).raw(":").int(*n as i64);
    }
    if shape.contains(&("identity", 1)) {
        adducts_json(&mut j);
    }
    j.raw(extra);
    j.raw(",\"arrays\":[");
    for (i, (name, dtype, count, off)) in dir.iter().enumerate() {
        j.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(name)
            .raw(",\"dtype\":")
            .str(dtype);
        j.raw(",\"count\":")
            .int(*count as i64)
            .raw(",\"offset\":")
            .int(*off as i64)
            .raw("}");
    }
    j.raw("]}");
    j.0
}

/// Writes a whole container to `sink`, in order: header, meta, the columns and the `evid` section (never held as one buffer).
#[allow(clippy::too_many_arguments)] // one call per container kind, all parts distinct
fn write_container<W: WriteAt>(
    sink: &mut W,
    kind: &str,
    recipe: &str,
    o: &Origin,
    shape: &[(&str, usize)],
    extra: &str,
    cols: &[(&'static str, Col)],
    evid: &mut dyn Section,
) -> Result<()> {
    let (dir, _) = plan(cols, evid.len());
    let meta = meta_json(kind, recipe, o, shape, extra, &dir);
    let mut seq = Seq {
        sink,
        pos: 0,
        buf: Vec::with_capacity(PIECE * 8),
    };
    seq.bytes(MAGIC)?;
    seq.bytes(&(meta.len() as u64).to_le_bytes())?;
    seq.bytes(meta.as_bytes())?;
    seq.pad_to(ALIGN)?;
    for (_, col) in cols.iter() {
        // padding between two columns: less than ALIGN bytes
        seq.pad_to(ALIGN)?;
        col.put(&mut seq)?;
    }
    seq.pad_to(ALIGN)?;
    let seq = std::cell::RefCell::new(seq);
    evid.emit(&mut |b| seq.borrow_mut().bytes(b))
}

fn file_cols(f: &FileFeatures) -> Vec<(&'static str, Col<'_>)> {
    vec![
        ("mz", Col::F64(&f.mz)),
        ("rt", Col::F32(&f.rt)),
        ("left", Col::F32(&f.left)),
        ("right", Col::F32(&f.right)),
        ("apex", Col::U32(&f.apex)),
        ("scan_lo", Col::U32(&f.scan_lo)),
        ("scan_hi", Col::U32(&f.scan_hi)),
        ("area", Col::F64(&f.area)),
        ("height", Col::F32(&f.height)),
        ("npts", Col::U16(&f.npts)),
        ("flags", Col::U8(&f.flags)),
        ("iso_group", Col::U32(&f.iso_group)),
        ("charge", Col::I8(&f.charge)),
        ("shape", Col::F32(&f.shape)),
        ("snr", Col::F32(&f.snr)),
        ("fwhm", Col::F32(&f.fwhm)),
        ("asym", Col::F32(&f.asym)),
        ("gaps", Col::U16(&f.gaps)),
        ("qreason", Col::U8(&f.qreason)),
        ("ms2_n", Col::U16(&f.ms2_n)),
        ("purity", Col::F32(&f.purity)),
        ("area_win", Col::F64(&f.area_win)),
        ("family_id", Col::U32(&f.family_id)),
        ("role", Col::U8(&f.role)),
        ("alt", Col::U8(&f.alt)),
    ]
}

/// Writes the `.mzfeatf` of one file to `sink`.
pub fn write_file_to<W: WriteAt, R: RecipeTexts + ?Sized>(
    sink: &mut W,
    f: &FileFeatures,
    r: &R,
    o: &Origin,
) -> Result<()> {
    let mut cols = file_cols(f);
    if !f.q3.is_empty() {
        cols.push(("q3", Col::F64(&f.q3)));
    }
    let dt = [f.dt];
    cols.push(("dt", Col::F64(&dt)));
    write_container(
        sink,
        "file",
        &r.file_text(),
        o,
        &[("rows", f.len())],
        "",
        &cols,
        &mut (&[][..]),
    )
}

/// Bytes of the `.mzfeatf` of one file.
pub fn write_file<R: RecipeTexts + ?Sized>(f: &FileFeatures, r: &R, o: &Origin) -> Vec<u8> {
    let mut v = Vec::new();
    write_file_to(&mut v, f, r, o).expect("a Vec grows");
    v
}

/// Adds the columns of the block `tp/2` to `cols` when the table has one; says whether it did.
fn tp_cols<'a>(tp: &'a TpBlock, cols: &mut Vec<(&'static str, Col<'a>)>) -> bool {
    if tp.is_empty() {
        return false;
    }
    cols.push(("tp_status", Col::U8(&tp.status)));
    cols.push(("tp_notes", Col::U8(&tp.notes)));
    cols.push(("tp_via", Col::U8(&tp.via)));
    cols.push(("tp_kinship", Col::U8(&tp.kinship)));
    true
}

/// Bytes of the `.mzfeat` of a series, with an empty `evid` section.
pub fn write_table<R: RecipeTexts + ?Sized>(t: &Aligned, r: &R, o: &Origin) -> Vec<u8> {
    write_table_with_evid(t, r, o, &[])
}

/// Writes the `.mzfeat` of a series to `sink` with `evid` (the graph of the proofs, `evid/1` JSON) as its last section.
pub fn write_table_to<W: WriteAt, R: RecipeTexts + ?Sized>(
    sink: &mut W,
    t: &Aligned,
    r: &R,
    o: &Origin,
    evid: &mut dyn Section,
) -> Result<()> {
    write_table_tp(sink, t, &t.tp, r, o, evid)
}

/// `write_table_to` with the block `tp/2` given apart from the table (the view of the products is computed from the proofs, which borrow the table).
pub fn write_table_tp<W: WriteAt, R: RecipeTexts + ?Sized>(
    sink: &mut W,
    t: &Aligned,
    tp: &TpBlock,
    r: &R,
    o: &Origin,
    evid: &mut dyn Section,
) -> Result<()> {
    write_table_recipe(sink, t, tp, &KinBlock::default(), &r.table_text(), o, evid)
}

/// Bytes of the `.mzfeat` of `t` with the block `kin` (`kinetic-cols/1`), its `tp/2` block and `evid` bytes kept, under the recipe text of the source table.
pub fn write_table_kin(
    t: &Aligned,
    kin: &KinBlock,
    recipe: &str,
    o: &Origin,
    evid: &[u8],
) -> Vec<u8> {
    let mut v = Vec::new();
    write_table_recipe(&mut v, t, &t.tp, kin, recipe, o, &mut { evid }).expect("a Vec grows");
    v
}

/// Bytes of the `.mzfeat` of a series whose recipe is the text `recipe` of another table (`"recipe"` of its meta), with no block `tp/2` and no graph of the proofs.
pub fn write_table_like(t: &Aligned, recipe: &str, o: &Origin) -> Vec<u8> {
    let mut v = Vec::new();
    write_table_recipe(
        &mut v,
        t,
        &TpBlock::default(),
        &KinBlock::default(),
        recipe,
        o,
        &mut (&[][..]),
    )
    .expect("a Vec grows");
    v
}

/// Adds the optional column `name`, when the table holds it.
fn push_f32<'a>(cols: &mut Vec<(&'static str, Col<'a>)>, name: &'static str, col: &'a [f32]) {
    if !col.is_empty() {
        cols.push((name, Col::F32(col)));
    }
}

fn transition_cols<'a>(t: &'a Aligned, cols: &mut Vec<(&'static str, Col<'a>)>) {
    if !t.q3.is_empty() {
        cols.push(("q3", Col::F64(&t.q3)));
    }
    if !t.transition_polarity.is_empty() {
        cols.push(("transition_polarity", Col::I8(&t.transition_polarity)));
    }
}

fn write_table_recipe<W: WriteAt>(
    sink: &mut W,
    t: &Aligned,
    tp: &TpBlock,
    kin: &KinBlock,
    recipe: &str,
    o: &Origin,
    evid: &mut dyn Section,
) -> Result<()> {
    let ids: Vec<u32> = (0..t.len()).map(|r| t.id(r)).collect();
    let m = t.meta.or_none(t.len());
    let mut cols = vec![
        ("id", Col::U32(&ids)),
        ("mz", Col::F64(&t.mz)),
        ("rt", Col::F64(&t.rt)),
        ("area", Col::F64(&t.area)),
        ("height", Col::F32(&t.height)),
        ("apex_rt", Col::F32(&t.apex_rt)),
        ("width", Col::F32(&t.width)),
        ("state", Col::U8(&t.state)),
        ("member_start", Col::U32(&t.member_start)),
        ("member_mz", Col::F64(&t.member_mz)),
        ("member_rt", Col::F32(&t.member_rt)),
        ("member_role", Col::U8(&t.member_role)),
        ("rt_lo", Col::F32(&m.rt_lo)),
        ("rt_hi", Col::F32(&m.rt_hi)),
        ("charge", Col::I8(&m.charge)),
        ("q_shape", Col::F32(&m.q_shape)),
        ("q_snr", Col::F32(&m.q_snr)),
        ("q_fwhm", Col::F32(&m.q_fwhm)),
        ("qreason", Col::U8(&m.qreason)),
        ("iso_m1", Col::F32(&m.iso_m1)),
        ("ms2_file", Col::U32(&m.ms2_file)),
        ("ms2_purity", Col::F32(&m.ms2_purity)),
    ];
    transition_cols(t, &mut cols);
    push_f32(&mut cols, "left", &t.left);
    push_f32(&mut cols, "snr", &t.snr);
    if !t.band.is_empty() {
        cols.push(("mob_lo", Col::F64(&t.band.lo)));
        cols.push(("mob_hi", Col::F64(&t.band.hi)));
    }
    let ident = !t.ident.is_empty();
    if ident {
        cols.push(("neutral", Col::F64(&t.ident.neutral)));
        cols.push(("ion", Col::U8(&t.ident.ion)));
        cols.push(("src", Col::U8(&t.ident.src)));
    }
    let iso = !t.iso.is_empty();
    if iso {
        cols.push(("iso_group", Col::U32(&t.iso.group)));
        cols.push(("iso_charge", Col::I8(&t.iso.charge)));
        cols.push(("family", Col::U32(&t.iso.family)));
    }
    let mut shape = vec![
        ("rows", t.len()),
        ("files", t.n_files),
        ("summaries", usize::from(!t.meta.is_empty())),
        ("identity", usize::from(ident)),
    ];
    if iso {
        shape.push(("isotopes", 1));
    }
    let mut tp = if tp_cols(tp, &mut cols) {
        format!(",\"tp\":{}", tp.meta_json())
    } else {
        String::new()
    };
    if !kin.is_empty() {
        cols.push(("kin_class", Col::U8(&kin.class)));
        cols.push(("kin_max_t0", Col::F64(&kin.max_t0)));
        cols.push(("kin_max_blank", Col::F64(&kin.max_blank)));
        cols.push(("kin_treated_dark", Col::F64(&kin.treated_dark)));
        cols.push(("kin_t_max", Col::F64(&kin.t_max)));
        cols.push(("kin_t_half", Col::F64(&kin.t_half)));
        tp.push_str(&format!(",\"kinetic\":{}", kin.meta_json()));
    }
    write_container(sink, "table", recipe, o, &shape, &tp, &cols, evid)
}

/// Bytes of the `.mzfeat` of a series with the graph of the proofs (`evid/1`, JSON bytes of `evid::graph_json`) in the `evid` section.
pub fn write_table_with_evid<R: RecipeTexts + ?Sized>(
    t: &Aligned,
    r: &R,
    o: &Origin,
    evid: &[u8],
) -> Vec<u8> {
    let mut v = Vec::new();
    write_table_to(&mut v, t, r, o, &mut { evid }).expect("a Vec grows");
    v
}

pub use crate::store_read::*;

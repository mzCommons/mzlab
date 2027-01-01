//! Table of the features of a series aligned across files.

pub use crate::aligned_meta::{MobBand, RowIdent, RowMeta, RowQ, NO_FILE};

/// Cell states of `Aligned::state` (one per row and file; never read `area > 0` as presence).
/// A peak was found in the file by the detection.
pub const CELL_DETECTED: u8 = 0;
/// Found by the targeted pass (reserved).
pub const CELL_TARGETED: u8 = 1;
/// Area re-extracted by forced integration where the detection found nothing.
pub const CELL_FILLED: u8 = 2;
/// Below the threshold: the file has no peak for the row.
pub const CELL_ABSENT: u8 = 3;
/// Not measured: the file does not cover the RT where the row elutes (acquisition cut). Area is NaN; it is missing, never "absent".
pub const CELL_NA: u8 = 4;

/// The `apex_rt` of a cell that gap filling made from the flat signal of a broad row (#9380): a NaN like the one of every cell without a detected peak, so
/// no reader changes, with a payload that tells it from an ordinary filled cell (`Aligned::flat_cell`). A reader of an older table finds a plain NaN.
pub const FLAT_APEX: u32 = 0x7fc0_f1a7;

/// Rounding of the edges of a row (f32) against its RT, min.
const RANGE_EPS: f64 = 1e-4;

/// Whether a cell holds no peak (absent or not measured).
pub fn no_peak(state: u8) -> bool {
    state == CELL_ABSENT || state == CELL_NA
}

/// The evidence words of a value, one vocabulary for every output that reports a cell per file (Dig points, targeted integration):
/// `detected` (a peak that passed the checks), `forced` (an area integrated where the checks found no peak: the targeted pass, or a detected
/// peak the Dig rejected), `filled` (the gap filling of the alignment) and `absent` (no area; a file that does not cover the RT included).
pub const EVIDENCE: [&str; 4] = ["detected", "forced", "filled", "absent"];

/// The evidence word of a cell in `state`; `rejected` = a detected peak that a later check turned into `CELL_FILLED`.
pub fn evidence_word(state: u8, rejected: bool) -> &'static str {
    match state {
        CELL_DETECTED => EVIDENCE[0],
        s if no_peak(s) => EVIDENCE[3],
        CELL_TARGETED => EVIDENCE[1],
        _ if rejected => EVIDENCE[1],
        _ => EVIDENCE[2],
    }
}

/// What the table knows of a row in a file. The number and its state come together, so a reader cannot take one and forget the other: each case has its
/// name and a `match` must say what it does with all of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cell {
    /// The area of a peak the detection found.
    Detected(f64),
    /// The area of the targeted pass.
    Targeted(f64),
    /// The area integrated where the detection found nothing.
    Filled(f64),
    /// A peak with no usable area: the file has no normalisation factor, or the area is not above zero.
    NoArea,
    /// The file covers the row and has no peak.
    Absent,
    /// The file ends before the row or starts after it.
    NotMeasured,
}

/// Features of a series aligned across files: one row per group, cells are `row * n_files + file`.
/// `apex_rt`/`width`/`left` are NaN where the file has no detected peak; `width` = right - left (minutes).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aligned {
    pub n_files: usize,
    pub mz: Vec<f64>,
    pub rt: Vec<f64>,
    /// MRM only: the Q3 of the transition of each row (`mz` is its Q1); empty for a table of ions.
    pub q3: Vec<f64>,
    /// MRM polarity by row (+1, -1, or 0 for unknown). Empty for ions and older tables.
    pub transition_polarity: Vec<i8>,
    pub area: Vec<f64>,
    pub height: Vec<f32>,
    pub apex_rt: Vec<f32>,
    pub width: Vec<f32>,
    /// Start of the window each cell was integrated over, in the times of its file (the end is `left + width`); empty in a table written before it.
    pub left: Vec<f32>,
    pub state: Vec<u8>,
    /// Opt-in (`AlignParams::cell_snr`): the S/N of the peak behind each cell, same layout as `area`; NaN where the cell holds no detected peak (absent, not
    /// measured, filled). Empty when off, so every default byte stays; when not empty it has `len() * n_files` values.
    pub snr: Vec<f32>,
    /// "Per family" mode only: the ions of each row, `member_start[row]..member_start[row + 1]` (empty in "per ion" mode). The first member of a
    /// row is its reference ion, the one whose cells the row holds; `member_role` = most frequent `ROLE_*` of the ion over the files.
    pub member_start: Vec<u32>,
    pub member_mz: Vec<f64>,
    pub member_rt: Vec<f32>,
    pub member_role: Vec<u8>,
    /// Pairs of rows that the gap filling saw as two apexes in some file (`driftjoin`); never saved.
    pub apart: Vec<(u32, u32)>,
    /// The summaries of the rows (`rowmeta::compute`); empty when not computed.
    pub meta: RowMeta,
    /// Neutral mass, adduct and source of each row (`RowIdent::compute`, after the last sort); empty when not computed.
    pub ident: RowIdent,
    /// The view of the transformation products (`tp::build`); empty when not computed.
    pub tp: crate::tp_block::TpBlock,
    /// Isotope group, charge and identity (family) of each row (`untargeted::{isotopes,ident}`); empty when not computed.
    pub iso: IsoBlock,
    /// The mobility band of each row; empty for a table that was not split by mobility.
    pub band: MobBand,
}

/// Per-row isotope and identity marks of a per-ion table: the rows stay ions, these are only signs. `group` = 1-based id of the isotope group (0 = alone),
/// `charge` = charge of that group (0 = alone), `family` = 1-based id of the identity the ion belongs to (0 = alone).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IsoBlock {
    pub group: Vec<u32>,
    pub charge: Vec<i8>,
    pub family: Vec<u32>,
}

impl IsoBlock {
    pub fn is_empty(&self) -> bool {
        self.group.is_empty()
    }

    pub fn heap_bytes(&self) -> usize {
        self.group.capacity() * 4 + self.charge.capacity() + self.family.capacity() * 4
    }
}

impl Aligned {
    pub(crate) fn valid_transition_polarity(&self) -> bool {
        let signs = &self.transition_polarity;
        signs.is_empty()
            || (signs.len() == self.len()
                && self.q3.len() == self.len()
                && signs.iter().all(|p| (-1..=1).contains(p)))
    }

    /// An empty table with room for `rows` rows of `n_files` cells (no reallocation while rows are pushed).
    pub fn with_capacity(n_files: usize, rows: usize) -> Aligned {
        let cells = rows * n_files;
        Aligned {
            n_files,
            mz: Vec::with_capacity(rows),
            rt: Vec::with_capacity(rows),
            area: Vec::with_capacity(cells),
            height: Vec::with_capacity(cells),
            apex_rt: Vec::with_capacity(cells),
            width: Vec::with_capacity(cells),
            state: Vec::with_capacity(cells),
            ..Aligned::default()
        }
    }

    pub fn len(&self) -> usize {
        self.mz.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mz.is_empty()
    }

    /// Index of the cell of `row` in `file`.
    pub fn cell(&self, row: usize, file: usize) -> usize {
        row * self.n_files + file
    }

    /// Whether the cell of `row` in `file` is a filled cell that holds the flat signal of its row (see `FLAT_APEX`).
    pub fn flat_cell(&self, row: usize, file: usize) -> bool {
        let c = self.cell(row, file);
        self.state[c] == CELL_FILLED && self.apex_rt[c].to_bits() == FLAT_APEX
    }

    /// The area of `row` in `file` with what it stands for.
    pub fn look(&self, row: usize, file: usize) -> Cell {
        let c = self.cell(row, file);
        let a = self.area[c];
        let usable = a.is_finite() && a > 0.0;
        match self.state[c] {
            CELL_NA => Cell::NotMeasured,
            CELL_ABSENT => Cell::Absent,
            _ if !usable => Cell::NoArea,
            CELL_DETECTED => Cell::Detected(a),
            CELL_TARGETED => Cell::Targeted(a),
            _ => Cell::Filled(a),
        }
    }

    /// The area of `row` in `file` when it is a usable number, gap filling included.
    pub fn measured(&self, row: usize, file: usize) -> Option<f64> {
        match self.look(row, file) {
            Cell::Detected(a) | Cell::Targeted(a) | Cell::Filled(a) => Some(a),
            Cell::NoArea | Cell::Absent | Cell::NotMeasured => None,
        }
    }

    /// The value of `row` in `file` as a point of a course: its area, 0 where the file covers the row and has no peak, NaN where nobody knows (the file
    /// ends before the row, or its peak has no usable area). A NaN is a missing point, never a small one.
    pub fn point(&self, row: usize, file: usize) -> f64 {
        match self.look(row, file) {
            Cell::Detected(a) | Cell::Targeted(a) | Cell::Filled(a) => a,
            Cell::Absent => 0.0,
            Cell::NoArea | Cell::NotMeasured => f64::NAN,
        }
    }

    /// The largest usable area of `row` over `files`, 0 when none has one.
    pub fn largest(&self, row: usize, files: impl IntoIterator<Item = usize>) -> f64 {
        let areas = files.into_iter().filter_map(|k| self.measured(row, k));
        areas.fold(0.0, f64::max)
    }

    /// How far the peak of `row` in `file` is from the RT of the row (min): the row is in the common frame of the series, a file keeps its own times.
    /// 0 where the file has no peak.
    pub fn moved(&self, row: usize, file: usize) -> f64 {
        let c = self.cell(row, file);
        let apex = f64::from(self.apex_rt[c]);
        if no_peak(self.state[c]) || !apex.is_finite() {
            return 0.0;
        }
        apex - self.rt[row]
    }

    /// The RT range of `row` in the times of `file`, to compare with its scans (NaN when the row has none). The table must have its summaries.
    /// A table of an older version may hold a range without the RT of its row: that one is already in the times of the file.
    pub fn range_in(&self, row: usize, file: usize) -> (f64, f64) {
        let (lo, hi) = (
            f64::from(self.meta.rt_lo[row]),
            f64::from(self.meta.rt_hi[row]),
        );
        let own = lo - RANGE_EPS <= self.rt[row] && self.rt[row] <= hi + RANGE_EPS;
        let d = if own { self.moved(row, file) } else { 0.0 };
        (lo + d, hi + d)
    }

    /// Members of `row` as indices into the `member_*` columns (just the row itself in "per ion" mode: empty range).
    pub fn members(&self, row: usize) -> std::ops::Range<usize> {
        if self.member_start.is_empty() {
            return 0..0;
        }
        self.member_start[row] as usize..self.member_start[row + 1] as usize
    }

    /// Number of ions in the family of `row` (0 in "per ion" mode).
    pub fn family_size(&self, row: usize) -> usize {
        self.members(row).len()
    }

    /// Bytes of the heap held by the columns.
    pub fn heap_bytes(&self) -> usize {
        self.mz.capacity() * 8
            + self.rt.capacity() * 8
            + self.area.capacity() * 8
            + (self.height.capacity()
                + self.apex_rt.capacity()
                + self.width.capacity()
                + self.left.capacity())
                * 4
            + self.state.capacity()
            + self.q3.capacity() * 8
            + self.transition_polarity.capacity()
            + self.member_start.capacity() * 4
            + self.member_mz.capacity() * 8
            + self.member_rt.capacity() * 4
            + self.member_role.capacity()
            + self.meta.heap_bytes()
            + self.ident.heap_bytes()
            + self.tp.heap_bytes()
            + self.iso.heap_bytes()
            + self.band.heap_bytes()
    }
}

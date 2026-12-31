//! The block `tp/2` of the aligned table (`TpBlock`) with its codes, thresholds and formula candidates: plain data with no dependency, so the
//! table can carry it without reaching the gates of `tp`. The old paths `mzlab_feat::tp::…` stay as re-exports.

use mzlab_core::peakq::local_evidence::Evidence;

/// `NO_PARENT` in `TpBlock::parent_row`.
pub const NO_PARENT: u32 = u32::MAX;

/// The calibration offset is measured on a parent row within this many Da of its ion and applied up to the same limit.
pub const OFFSET_MAX: f64 = 0.6;

/// Status of a row (`TpBlock::status`).
pub const ST_TP: u8 = 0;
pub const ST_CONTROL: u8 = 1;
pub const ST_ISF: u8 = 2;
pub const ST_UNEXPLAINED: u8 = 3;
pub const ST_PARENT: u8 = 4;

/// The word of a status, in `attrib/1` and in the CSV of the table.
pub fn status_word(code: u8) -> &'static str {
    match code {
        ST_TP => "tp",
        ST_CONTROL => "control",
        ST_ISF => "in-source fragment",
        ST_UNEXPLAINED => "unexplained",
        ST_PARENT => "parent",
        _ => "none",
    }
}

/// Notes of a row (`TpBlock::notes`, bits).
pub const NOTE_T0_PRESENT: u8 = 1;
pub const NOTE_ISF_COELUTES: u8 = 2;
pub const NOTE_ISF_OF_PRODUCT: u8 = 4;
pub const NOTE_CHIMERIC_MS2: u8 = 8;
/// Gate 1 by role (`build_by_role`): the reference that took the row out (the blank, the t0, the dark: "it forms in the dark too").
pub const NOTE_BLANK: u8 = 16;
pub const NOTE_T0: u8 = 32;
pub const NOTE_DARK: u8 = 64;
/// The series has no t0: every row carries it (more false positives).
pub const NOTE_NO_T0: u8 = 128;

/// How a row is explained (`TpBlock::via`, bits).
pub const VIA_RULE: u8 = 1;
pub const VIA_CLEAVAGE: u8 = 2;
pub const VIA_IMPORTED: u8 = 4;
pub const VIA_MS2: u8 = 8;
/// An arc of the network of mass differences (`rete`) explains the row.
pub const VIA_NETWORK: u8 = 16;
/// The formula of the row, found from its mass inside the elements of the parent, reaches the score asked for (`tp::score`).
pub const VIA_FORMULA: u8 = 32;
/// The row was a member of the family of another row (an in-source fragment, a co-eluting molecule, an undetermined ion) and is a row of its own for the products; its role is the one of its member.
pub const VIA_FAMILY: u8 = 64;
/// Review reason only, never positive evidence of a product.
pub const VIA_NO_PROMINENCE: u8 = 128;

/// What was measured on the treated trace that rose highest, for a row flagged `VIA_NO_PROMINENCE`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Background {
    /// Signed height above the line joining the flank medians, counts.
    pub height: f64,
    /// Median absolute distance of the flank scans from that line, counts.
    pub flank_variation: f64,
    /// Time of the highest scan minus the aligned time, minutes.
    pub apex_offset: f64,
}

/// The export columns of a table with rows under review.
pub(crate) const REVIEW_HEAD: [&str; 4] = [
    "tp_review_reason",
    "tp_local_height",
    "tp_local_flank_variation",
    "tp_local_apex_offset_min",
];

/// Kinship with the parent (`TpBlock::kinship`).
pub const KIN_NONE: u8 = 0;
pub const KIN_DOUBTFUL: u8 = 1;
pub const KIN_POSSIBLE: u8 = 2;
pub const KIN_PROBABLE: u8 = 3;
pub const KIN_CERTAIN: u8 = 4;

/// Thresholds of the gates; the values recorded in the block are the ones that were used.
#[derive(Debug, Clone, PartialEq)]
pub struct TpParams {
    /// The treated samples must beat the controls by this factor (NORMAN 3:1; 10:1 is the strict choice).
    pub ratio: f64,
    /// Largest coefficient of variation of the ratio of areas child/parent for an in-source fragment.
    pub isf_cv: f64,
    /// Largest distance in retention time of an in-source fragment from its parent, minutes.
    pub isf_rt: f64,
    /// Fewest times with both ions measured to judge a ratio.
    pub isf_points: usize,
    /// Tolerance of the fragments of the parent's MS2 and of the neutral losses: ppm, or Da when negative (the unit axis, `axis::half`).
    pub ppm: f64,
    /// An MS2 with a purity of isolation below this does not count as a proof.
    pub purity_min: f64,
    /// The parent is saturated at the detector: the kinetic coupling with its decay is not used.
    pub saturated: bool,
}

impl Default for TpParams {
    fn default() -> Self {
        TpParams {
            ratio: 3.0,
            isf_cv: 0.2,
            isf_rt: 0.1,
            isf_points: 3,
            ppm: 10.0,
            purity_min: 0.5,
            saturated: false,
        }
    }
}

/// What gate 1 by role adds to the meta: the rows taken out by each reference, whether the t0 is missing, the parent in the dark over the t0
/// (the share left after adsorption; shown, never a threshold) and the kinds of the blanks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoleCounts {
    pub by_blank: usize,
    /// The rows a reference took out only through the flat-signal cells that gap filling made in the references (#9380, `Aligned::flat_cell`): before those
    /// cells they would have passed gate 1. `tp::score` scores them and counts them in the share of the best rows, and never shows them.
    pub flat_rows: Vec<u32>,
    pub by_t0: usize,
    pub by_dark: usize,
    pub no_t0: bool,
    pub dark_over_t0: Option<f64>,
    pub blank_kinds: Vec<String>,
}

/// The schema of the meta of the block (version 2: English keys; version 1 had Italian ones and is refused).
pub const TP_SCHEMA: &str = "tp/2";

/// The block `tp/2`: one byte per row and column.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TpBlock {
    pub status: Vec<u8>,
    pub notes: Vec<u8>,
    pub via: Vec<u8>,
    pub kinship: Vec<u8>,
    pub parent_row: u32,
    /// m/z of the ion of the parent when it is a member of its row (the reference ion is then a fragment of it); None when it is the reference ion.
    pub parent_mz: Option<f64>,
    pub params: TpParams,
    /// Present when gate 1 read the roles (`build_by_role`).
    pub roles: Option<RoleCounts>,
    /// Formula candidates of the rows formed and not explained, sorted by row (`candidati`); a lead, never a verdict.
    pub fit_candidates: Vec<(u32, Vec<FitCandidate>)>,
    /// The arc that explains each row of `VIA_NETWORK`, a source always before the rows it explains.
    pub network: Vec<NetworkLink>,
    /// The set of weights that scored the rows (`tp::score_scale`): the parent had a structure, the parent had an MS2. None when the rows were not scored or the file was written before this was saved.
    pub scale: Option<(bool, bool)>,
    /// The measures behind each row of `VIA_NO_PROMINENCE`, sorted by row.
    pub background: Vec<(u32, Background)>,
    /// The ions grouped under the parent and under each product that has more than one (`tp::grouped_ions`), sorted by row; shown, never scored.
    pub ions: Vec<(u32, Vec<GroupedIon>)>,
    /// (row joined, row it was joined into) by `tp::score`: one compound seen under several adducts. Read once by `add_grouped_ions`, never stored.
    pub joins: Vec<(u32, u32)>,
}

/// An ion that the table groups under a row: an isotopologue, an adduct, an in-source fragment. `main` marks the ion that stands for the row.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupedIon {
    pub mz: f64,
    pub rt: f32,
    /// A `ROLE_*` of the table.
    pub role: u8,
    /// The adduct the m/z difference to the other ions names, when it does.
    pub adduct: Option<String>,
    /// The largest area of the ion over the files; None when the table does not hold the ion as a row of its own.
    pub area: Option<f64>,
    pub main: bool,
}

/// Row `row` comes from row `from` (both from 0) by the rule `rule`, which changes the formula by `delta`.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkLink {
    pub row: u32,
    pub from: u32,
    pub rule: String,
    pub delta: String,
}

impl TpBlock {
    pub(crate) fn clear_review(&mut self) {
        for bits in &mut self.via {
            *bits &= !VIA_NO_PROMINENCE;
        }
        self.background.clear();
    }

    /// Keep the measures of the rows just flagged; `best` holds by row the treated trace that rose highest.
    pub fn record_background(&mut self, best: &[Option<Evidence>]) {
        self.background = best
            .iter()
            .enumerate()
            .filter(|(r, _)| self.no_prominence(*r))
            .filter_map(|(r, e)| {
                e.map(|e| {
                    let measured = Background {
                        height: e.height,
                        flank_variation: e.flank_error,
                        apex_offset: e.offset,
                    };
                    (r as u32, measured)
                })
            })
            .collect();
    }

    pub(crate) fn background_of(&self, row: usize) -> Option<Background> {
        if !self.no_prominence(row) {
            return None;
        }
        let i = self.background.binary_search_by_key(&(row as u32), |x| x.0);
        i.ok().map(|i| self.background[i].1)
    }

    /// The three measures of a row in the order of `REVIEW_HEAD`, empty for a row that was not flagged.
    pub(crate) fn review_measures(&self, row: usize) -> [Option<f64>; 3] {
        match self.background_of(row) {
            Some(b) => [b.height, b.flank_variation, b.apex_offset].map(Some),
            None => [None; 3],
        }
    }

    pub(crate) fn has_review(&self) -> bool {
        self.via.iter().any(|v| v & VIA_NO_PROMINENCE != 0)
    }

    pub(crate) fn review_reason(&self, row: usize) -> &'static str {
        if self.no_prominence(row) {
            "no_local_prominence"
        } else {
            ""
        }
    }

    pub(crate) fn write_csv_status(&self, out: &mut String, row: usize, review: bool) {
        if let Some(&status) = self.status.get(row) {
            out.push(',');
            out.push_str(status_word(status));
            if review {
                out.push(',');
                out.push_str(self.review_reason(row));
                for v in self.review_measures(row) {
                    out.push(',');
                    if let Some(v) = v {
                        crate::export_write::write_sig8(out, v);
                    }
                }
            }
        }
    }

    pub(crate) fn no_prominence(&self, row: usize) -> bool {
        self.via
            .get(row)
            .is_some_and(|v| v & VIA_NO_PROMINENCE != 0)
    }

    pub fn len(&self) -> usize {
        self.status.len()
    }

    pub fn is_empty(&self) -> bool {
        self.status.is_empty()
    }

    pub fn heap_bytes(&self) -> usize {
        self.status.capacity() * 4
    }

    /// The m/z of the ion of the parent, which is not the one of its row when the parent is a member of it. The table has to hold the parent.
    pub fn parent_ion_mz(&self, t: &crate::aligned::Aligned) -> f64 {
        self.parent_mz.unwrap_or(t.mz[self.parent_row as usize])
    }

    /// The ions grouped under `row` (empty when it has one ion).
    pub fn ions_of(&self, row: usize) -> &[GroupedIon] {
        self.ions
            .binary_search_by_key(&(row as u32), |x| x.0)
            .map_or(&[][..], |i| &self.ions[i].1)
    }

    /// Rows with `status`.
    pub fn count(&self, status: u8) -> usize {
        self.status.iter().filter(|&&s| s == status).count()
    }
}

/// A formula candidate of a row.
#[derive(Debug, Clone, PartialEq)]
pub struct FitCandidate {
    pub neutral_formula: String,
    pub ion_formula: String,
    pub ppm: f64,
    pub element_fit: f64,
    pub ms2_explained: Option<f64>,
    pub isotope_fit: Option<f64>,
    pub total: f64,
    /// The score of the product and its parts (`tp::score`), when the rows were ranked.
    pub ranked: Option<Ranked>,
}

/// How much a formula looks like a product of the parent, and what says so (`tp::score`). A part is `None` when nothing could be measured.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ranked {
    pub score: f64,
    /// Bonds of the parent to cut for the nearest piece with the same heavy atoms (0 = the whole skeleton); `None` = no such piece within two cuts, or
    /// no structure given.
    pub cuts: Option<u8>,
    /// Oxygens and hydrogens of the formula minus those of that piece.
    pub d_o: i32,
    pub d_h: i32,
    /// Share of the MS2 of the row with the same m/z as a fragment of the parent, and with the same neutral loss.
    pub shared: Option<f64>,
    pub losses: Option<f64>,
    /// Share of the MS2 of the row that sub-formulas of the candidate explain.
    pub explained: Option<f64>,
    /// Observed M+1/M over the one of the formula.
    pub m1: Option<f64>,
    /// Shape quality of the peak of the row, 0 to 1 (`quality.rs`); `None` when it was not measured.
    pub shape: Option<f64>,
    /// Group added whole to the rest of the formula before the comparison with the parent (`glucuronide`, `sulfate`, ...), when the formula needed one.
    pub group: Option<String>,
    /// `glucuronide` or `sulfate` when the MS2 of the row shows the neutral loss of that group from the precursor; `HNO3`, `NO2`, `HNO2` or
    /// `NO` for a formula with a new N-O2 group (`tp/nitrogen_loss.rs`). Evidence only: it has no weight in the score.
    pub loss: Option<String>,
    /// The adduct the row was read as when it is not the plain ion of the polarity (`[M+Na]+`, `[M+NH4]+`...): the neutral formula comes from it. Evidence of
    /// the row; None for the plain ion, and then the key is not written.
    pub adduct: Option<String>,
}

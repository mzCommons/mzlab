//! Several runs searched for the proteins of one FASTA file, then read as one study: the error rates of spectra, peptides and protein groups are counted over all
//! the runs together, because the wrong ones of each run add up while the right ones are found again.

use std::collections::BTreeMap;

use super::areas::{Area, Wanted};
use super::design::{Design, Role};
use super::label::{Kind, Label};
use super::lfq::{self, Areas, Profile};
use super::mixture::{envelope, Shares};
use super::reporter::{Matched, Reading};
use super::silac::{Family, Forms, REACH};
use super::terms::{id_format, Term};
use super::{infer, Evidence, Inference};
use crate::error::{Error, Result};
use crate::idxread::ReadAt;
use crate::pepsearch::route::{Facts, Proteins, Step, BATCH};
use crate::pepsearch::{confidence, Asked, Confidence, Database, Hit, SiteChance, Spectrum};
use crate::routes::{Query, Routes};

/// The areas are read for the spectra under this error rate in their own run: the rate over all the runs, known at the end, is close to it.
const EARLY: f64 = 0.05;

/// One run of the study. A run is a sample: fractions of one sample are not joined.
pub struct Run {
    pub name: String,
    pub sha256: Option<String>,
    /// The settings with the tolerances this run was searched with.
    pub(super) asked: Asked,
    pub ms2: usize,
    pub searched: usize,
    /// MS2 scans left out, by reason.
    pub left: BTreeMap<&'static str, usize>,
    /// The spectra with a match.
    pub(super) spectra: Vec<Seen>,
    /// The format of their ids.
    pub(super) ids: Term,
    /// The areas, by ion (`ion`).
    pub(super) areas: BTreeMap<Ion, Area>,
    /// The middle error of the precursors, ppm.
    pub shift: f64,
    /// The SILAC forms, by ion.
    pub(super) forms: BTreeMap<Ion, Forms>,
    /// Of a run with reporter ions: their middle error, m/z, and whether they are in MS3 scans.
    pub(super) reporters: Option<(f64, bool)>,
}

/// What the results say of a matched spectrum.
pub(super) struct Seen {
    pub native: String,
    pub index: usize,
    pub rt: f64,
    pub mz: f64,
    pub sites: Vec<SiteChance>,
    /// The reporter ions, where the label has them and the match is good.
    pub reading: Option<Reading>,
}

/// A peptide with its modifications and its charge. Forms that differ in the site alone are one: the areas do not tell them apart.
pub(super) type Ion = (usize, Vec<usize>, i32);

/// The labelled forms of a peptide are one ion too: they are one peptide in several samples.
pub(super) fn ion(db: &Database, h: &Hit) -> Ion {
    let mut rules: Vec<usize> = h.spots.iter().map(|s| s.rule).collect();
    crate::sortc::slice_ord(&mut rules);
    (db.plain(h.peptide), rules, h.charge)
}

/// What the user chose for the proteins.
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    /// The highest error rate of the protein groups listed.
    pub protein_q: f64,
    /// The areas of the runs are brought to the same level.
    pub normalize: bool,
    /// Only the proteins with this text in their accession set the level: what is known not to change.
    pub reference: Option<String>,
    /// Peptide ions two runs must share to be compared.
    pub common: usize,
    /// The lowest share of its own signal a labelled peptide is used with.
    pub purity: f64,
}

/// A spectrum with less than half of its ions from its peptide says more of the others.
pub const PURITY: f64 = 0.5;
/// Of the areas of a SILAC peptide, less than this explained by its forms is another peptide on one of them.
pub const FIT: f64 = 0.7;

impl Choices {
    fn of(q: &Query, label: Option<&Label>) -> Result<Choices> {
        let bad = |name: &str, v: &str| {
            Error::new("err.request.badValue")
                .with("name", name)
                .with("value", v)
        };
        let protein_q = q.num("protq")?.unwrap_or(0.01);
        if !(protein_q > 0.0 && protein_q <= 1.0) {
            return Err(bad("protq", &protein_q.to_string()));
        }
        let normalize = match q.some("normalize") {
            None | Some("median") => true,
            Some("none") => false,
            Some(odd) => return Err(bad("normalize", odd)),
        };
        let common = match q.num("common")? {
            None => lfq::COMMON,
            Some(v) if v.fract() == 0.0 && (1.0..=100.0).contains(&v) => v as usize,
            Some(v) => return Err(bad("common", &v.to_string())),
        };
        let forms = matches!(label, Some(l) if matches!(l.kind, Kind::Silac(_)));
        let usual = if forms { FIT } else { PURITY };
        let purity = q.num("purity")?.unwrap_or(usual);
        if !(0.0..=1.0).contains(&purity) {
            return Err(bad("purity", &purity.to_string()));
        }
        let reference = q.some("reference").map(String::from);
        if let Some(text) = reference.as_ref().filter(|_| !normalize) {
            return Err(bad("reference", text));
        }
        Ok(Choices {
            protein_q,
            normalize,
            reference,
            common,
            purity,
        })
    }
}

/// The runs, while they are added.
pub struct Study {
    query: Query,
    pub(super) facts: Facts,
    pub(super) choices: Choices,
    pub(super) db: Database,
    pub(super) runs: Vec<Run>,
    hits: Vec<Hit>,
    pub(super) label: Option<Label>,
    /// How the reporters of a lot are mixed.
    pub(super) shares: Option<Shares>,
}

/// The query with the fixed modifications of the label, which nobody has to write.
fn with_label(q: &Query, label: Option<&Label>) -> Query {
    let Some(label) = label.filter(|l| !l.fixed.is_empty()) else {
        return q.clone();
    };
    let given = q.get("fixed").map_or("Carbamidomethyl@C", str::trim);
    let mut rules: Vec<&str> = match given {
        "none" => vec![],
        text => text
            .split(';')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect(),
    };
    let more = label.fixed.iter().map(String::as_str);
    more.for_each(|r| {
        if !rules.contains(&r) {
            rules.push(r);
        }
    });
    let others = q.0.iter().filter(|(k, _)| k != "fixed").cloned();
    let fixed = ("fixed".to_string(), rules.join(";"));
    Query(others.chain([fixed]).collect())
}

impl Study {
    /// `q` as `search peptides` takes it, and `protq`, `normalize` (`median`, `none`), `common`; for labelled samples `label` (`Label::of`), `design`
    /// (`Design::new`) and `impurities` (`Label::shares`), both the text of a table, and `purity`.
    pub fn new(q: &Query, proteins: &Proteins) -> Result<Study> {
        let label = q.some("label").filter(|l| *l != "none");
        let label = label.map(Label::of).transpose()?;
        let shares = match &label {
            Some(l) => l.shares(q.some("impurities"))?,
            None => match ["design", "impurities"]
                .iter()
                .find(|k| q.some(k).is_some())
            {
                Some(k) => return Err(Error::new("err.proteins.label").with("name", *k)),
                None => None,
            },
        };
        let query = with_label(q, label.as_ref());
        // the tolerances are set again for each run
        let mut asked = Asked::of(&query, (true, true))?;
        if let Some(l) = &label {
            asked.settings.labels.clone_from(&l.forms);
            // a table with a mistake stops the study before the search
            if let Some(text) = q.some("design") {
                super::design::check(text, &l.channels())?;
            }
        }
        let (fasta, facts) = proteins.facts()?;
        let choices = Choices::of(q, label.as_ref())?;
        let db = Database::new(fasta, &asked.settings)?;
        if let Some(text) = &choices.reference {
            if !db.all_proteins().iter().any(|p| p.accession.contains(text)) {
                let e = Error::new("err.request.badValue").with("name", "reference");
                return Err(e.with("value", text));
            }
        }
        Ok(Study {
            query,
            choices,
            facts,
            db,
            runs: vec![],
            hits: vec![],
            label,
            shares,
        })
    }

    /// Search one more run and read the areas of its peptides.
    pub fn add<R: ReadAt>(
        &mut self,
        name: &str,
        r: &mut Routes<R>,
        threads: usize,
        step: Step,
    ) -> Result<()> {
        if !r.idx.scans.iter().any(|s| s.level == 2) {
            return Err(Error::new("err.pepsearch.noMs2").with("name", name));
        }
        let mut asked = Asked::of(&self.query, r.sharpness())?;
        if let Some(l) = &self.label {
            asked.settings.labels.clone_from(&l.forms);
        }
        self.db
            .set_tolerances(asked.settings.precursor, asked.settings.fragment);
        let run = r.ms2_run()?;
        if matches!(&self.label, Some(l) if matches!(l.kind, Kind::Reporter(_)))
            && !r.sharp_reporters()
        {
            return Err(Error::new("err.proteins.reporters").with("name", name));
        }
        let all = run.spectra.len();
        let mut hits: Vec<Hit> = vec![];
        for (k, part) in run.spectra.chunks(BATCH).enumerate() {
            let from = k * BATCH;
            if !step(from, all) {
                return Err(Error::new("err.load.cancelled"));
            }
            hits.extend(self.db.search(part, threads)?.into_iter().map(|h| Hit {
                spectrum: h.spectrum + from,
                ..h
            }));
        }
        step(all, all);
        let rates = confidence(&self.plain(&hits));
        let early = EARLY.max(asked.q);
        let good: Vec<bool> = (hits.iter().zip(&rates.spectra))
            .map(|(h, q)| !h.decoy && *q <= early)
            .collect();
        let mut spectra: Vec<Seen> = (hits.iter().zip(&good))
            .map(|(h, good)| {
                let k = run.scans[h.spectrum];
                let scan = &r.idx.scans[k];
                Seen {
                    native: scan.native.clone(),
                    index: k,
                    rt: scan.rt,
                    mz: run.spectra[h.spectrum].precursor_mz,
                    sites: match good {
                        true => self.db.site_chances(&run.spectra[h.spectrum], h),
                        false => vec![],
                    },
                    reading: None,
                }
            })
            .collect();
        let sure: Vec<f64> = (hits.iter().zip(&good))
            .filter(|(_, good)| **good)
            .map(|(h, _)| h.error_ppm)
            .collect();
        let shift = crate::signal::median_or(&sure, 0.0);
        let at = (good.as_slice(), shift);
        let (mut areas, mut forms, mut reporters) = (BTreeMap::new(), BTreeMap::new(), None);
        match self.label.as_ref().map(|l| &l.kind) {
            None => areas = self.areas(r, &hits, &spectra, at, &asked)?,
            Some(Kind::Silac(_)) => forms = self.forms(r, &hits, &spectra, at, &asked)?,
            Some(Kind::Reporter(_)) => {
                let ms2 = run.scans.iter().copied().zip(&run.spectra).collect();
                reporters = self.reporters(r, &hits, (&mut spectra, &ms2), at, &asked)?;
            }
        }
        // from here a hit names its spectrum among those of all the runs
        let base = self.hits.len();
        self.hits
            .extend(hits.into_iter().enumerate().map(|(i, h)| Hit {
                spectrum: base + i,
                ..h
            }));
        self.runs.push(Run {
            name: name.to_string(),
            sha256: r
                .idx
                .source
                .get("sha256")
                .and_then(|v| v.str())
                .map(String::from),
            asked,
            ms2: run.ms2,
            searched: all,
            left: run.left,
            ids: id_format(&spectra),
            spectra,
            areas,
            shift,
            forms,
            reporters,
        });
        Ok(())
    }

    /// The hits with the plain form of their peptide: the forms are one peptide, and its error rate is one.
    fn plain(&self, hits: &[Hit]) -> Vec<Hit> {
        let one = |h: &Hit| Hit {
            peptide: self.db.plain(h.peptide),
            ..h.clone()
        };
        hits.iter().map(one).collect()
    }

    /// The times of the spectra of each ion.
    fn times(&self, hits: &[Hit], spectra: &[Seen], good: &[bool]) -> BTreeMap<Ion, Vec<f64>> {
        let mut times: BTreeMap<Ion, Vec<f64>> = BTreeMap::new();
        let all = hits.iter().zip(spectra).zip(good);
        for ((h, s), _) in all.filter(|(_, good)| **good) {
            times.entry(ion(&self.db, h)).or_default().push(s.rt);
        }
        times
    }

    fn reporters<R: ReadAt>(
        &self,
        r: &mut Routes<R>,
        hits: &[Hit],
        (spectra, ms2): (&mut [Seen], &BTreeMap<usize, &Spectrum>),
        (good, shift): (&[bool], f64),
        asked: &Asked,
    ) -> Result<Option<(f64, bool)>> {
        let Some((label, Kind::Reporter(ions))) = self.label.as_ref().map(|l| (l, &l.kind)) else {
            return Ok(None);
        };
        let which: Vec<usize> = (0..hits.len()).filter(|k| good[*k]).collect();
        let matched: Vec<Matched> = which
            .iter()
            .map(|k| {
                let (peptide, rules, charge) = ion(&self.db, &hits[*k]);
                Matched {
                    scan: spectra[*k].index,
                    mz: self.db.ion_mz(peptide, &rules, charge) * (1.0 + shift * 1e-6),
                    charge,
                }
            })
            .collect();
        let set = (ions.as_slice(), label.close());
        let found = r.reporters(
            &matched,
            ms2,
            set,
            self.shares.as_ref(),
            asked.settings.precursor,
        )?;
        for (k, reading) in which.into_iter().zip(found.each) {
            spectra[k].reading = Some(reading);
        }
        Ok(Some((found.shift, found.ms3)))
    }

    fn forms<R: ReadAt>(
        &self,
        r: &mut Routes<R>,
        hits: &[Hit],
        spectra: &[Seen],
        (good, shift): (&[bool], f64),
        asked: &Asked,
    ) -> Result<BTreeMap<Ion, Forms>> {
        let mut wanted = vec![];
        let mut ions = vec![];
        for (ion, rt) in self.times(hits, spectra, good) {
            let (peptide, rules, z) = &ion;
            let heavier: Option<Vec<f64>> = self.db.shifts(*peptide).into_iter().collect();
            // a peptide without a residue of each label is the same in two samples
            let Some(heavier) = heavier else { continue };
            let (atoms, changes) = self.db.atoms(*peptide, rules)?;
            let mut forms = vec![(0.0, envelope(&atoms, None, REACH))];
            let more = heavier.into_iter().zip(&changes);
            forms.extend(more.map(|(m, c)| (m, envelope(&atoms, Some(c), REACH))));
            wanted.push(Family {
                mz: self.db.ion_mz(*peptide, rules, *z) * (1.0 + shift * 1e-6),
                charge: *z,
                forms,
                rt,
            });
            ions.push(ion);
        }
        let found = r.silac_areas(&wanted, asked.settings.precursor)?;
        let found = ions.into_iter().zip(found);
        Ok(found.filter_map(|(i, f)| Some((i, f?))).collect())
    }

    fn areas<R: ReadAt>(
        &self,
        r: &mut Routes<R>,
        hits: &[Hit],
        spectra: &[Seen],
        (good, shift): (&[bool], f64),
        asked: &Asked,
    ) -> Result<BTreeMap<Ion, Area>> {
        let times = self.times(hits, spectra, good);
        let wanted: Vec<Wanted> = times
            .iter()
            .map(|((peptide, rules, z), rt)| Wanted {
                mz: self.db.ion_mz(*peptide, rules, *z) * (1.0 + shift * 1e-6),
                charge: *z,
                rt: rt.clone(),
            })
            .collect();
        let found = r.peptide_areas(&wanted, asked.settings.precursor)?;
        Ok(times
            .into_keys()
            .zip(found)
            .filter_map(|(i, a)| Some((i, a?)))
            .collect())
    }

    /// Read the runs together.
    pub fn finish(self) -> Result<Results> {
        if self.runs.is_empty() {
            return Err(Error::new("err.pepsearch.noMs2"));
        }
        let design = match &self.label {
            Some(l) => {
                let names: Vec<&str> = self.runs.iter().map(|r| r.name.as_str()).collect();
                Some(Design::new(
                    self.query.some("design"),
                    &l.channels(),
                    &names,
                )?)
            }
            None => None,
        };
        let rates = confidence(&self.plain(&self.hits));
        let limit = self.runs[0].asked.q;
        let peptides: Vec<usize> = (0..rates.peptides.len())
            .filter(|k| rates.peptides[*k].q <= limit)
            .collect();
        let evidence: Vec<Evidence> = peptides
            .iter()
            .map(|k| {
                let p = &rates.peptides[*k];
                Evidence {
                    proteins: self.db.protein_numbers(p.peptide),
                    score: p.score,
                    decoy: p.decoy,
                }
            })
            .collect();
        let found = infer(&evidence);
        let mut out = Results {
            groups_of: vec![vec![]; evidence.len()],
            study: self,
            rates,
            peptides,
            found,
            factors: vec![],
            ions: vec![],
            ions_of: vec![],
            profiles: vec![],
            design,
        };
        for (k, g) in out.found.groups.iter().enumerate() {
            g.peptides.iter().for_each(|p| out.groups_of[*p].push(k));
        }
        out.measure();
        Ok(out)
    }
}

/// The columns `of` of a row.
fn part(areas: &Areas, of: &[usize]) -> Areas {
    of.iter().map(|k| areas[*k]).collect()
}

/// One peptide ion in the runs.
pub(super) struct IonRow {
    pub ion: Ion,
    /// Its place in `Results::peptides`.
    pub peptide: usize,
    pub areas: Areas,
    /// Its spectra in each run.
    pub spectra: Vec<usize>,
    /// With a label, the share of the signal in each run that is its own: the middle one of its spectra.
    pub purity: Vec<Option<f64>>,
}

/// The study, read.
pub struct Results {
    pub(super) study: Study,
    pub(super) rates: Confidence,
    /// The peptides under the error rate asked, decoys too: places in `rates.peptides`. The evidence of the groups has the same order.
    pub(super) peptides: Vec<usize>,
    pub(super) found: Inference,
    /// The groups that hold each peptide.
    pub(super) groups_of: Vec<Vec<usize>>,
    /// The ions of each group: places in `ions`.
    pub(super) ions_of: Vec<Vec<usize>>,
    pub factors: Vec<f64>,
    pub(super) ions: Vec<IonRow>,
    /// Of each group.
    pub(super) profiles: Vec<Profile>,
    /// The samples of a study with a label.
    pub(super) design: Option<Design>,
}

impl Results {
    /// Where each hit is: its run and its place in it.
    pub(super) fn place(&self, hit: usize) -> (usize, usize) {
        let mut rest = hit;
        for (r, run) in self.study.runs.iter().enumerate() {
            if rest < run.spectra.len() {
                return (r, rest);
            }
            rest -= run.spectra.len();
        }
        (0, 0)
    }

    /// The accepted matches: a target spectrum and its peptide under the error rate asked. Each with its run, its spectrum, its error rate and its peptide.
    pub(super) fn matches(&self) -> Vec<(&Hit, (usize, usize), f64, usize)> {
        let limit = self.study.runs[0].asked.q;
        let targets: BTreeMap<usize, usize> = (self.peptides.iter().enumerate())
            .map(|(i, k)| (i, &self.rates.peptides[*k]))
            .filter(|(_, p)| !p.decoy)
            .map(|(i, p)| (p.peptide, i))
            .collect();
        let peptide = |h: &Hit| targets.get(&self.study.db.plain(h.peptide)).copied();
        let all = self.study.hits.iter().zip(&self.rates.spectra).enumerate();
        all.filter(|(_, (h, q))| !h.decoy && **q <= limit)
            .filter_map(|(i, (h, q))| Some((h, self.place(i), *q, peptide(h)?)))
            .collect()
    }

    /// The columns of the amounts: the samples of a label, else the runs.
    pub(super) fn columns(&self) -> usize {
        let samples = self.design.as_ref().map(|d| d.samples.len());
        samples.unwrap_or(self.study.runs.len())
    }

    /// The name of each column: a sample, or a run without a label.
    pub(super) fn names(&self) -> Vec<&str> {
        match &self.design {
            Some(d) => d.samples.iter().map(|s| s.name.as_str()).collect(),
            None => self.study.runs.iter().map(|r| r.name.as_str()).collect(),
        }
    }

    /// The signal of a match in the channels of its run, and the share that is its own.
    fn channels(
        &self,
        run: usize,
        seen: usize,
        key: &Ion,
    ) -> Option<(&[Option<f64>], Option<f64>)> {
        let run = &self.study.runs[run];
        let own = &run.spectra[seen];
        match &own.reading {
            Some(r) => Some((&r.channels, r.purity)),
            None => run
                .forms
                .get(key)
                .map(|f| (f.areas.as_slice(), Some(f.fit))),
        }
    }

    fn measure(&mut self) {
        let (runs, columns) = (self.study.runs.len(), self.columns());
        let mut rows: BTreeMap<Ion, (IonRow, Vec<Vec<f64>>)> = BTreeMap::new();
        for (h, (run, seen), _, peptide) in self.matches() {
            let key = ion(&self.study.db, h);
            let (row, pure) = rows.entry(key.clone()).or_insert_with(|| {
                let row = IonRow {
                    areas: vec![None; columns],
                    ion: key.clone(),
                    peptide,
                    spectra: vec![0; runs],
                    purity: vec![],
                };
                (row, vec![vec![]; runs])
            });
            row.spectra[run] += 1;
            let Some(design) = &self.design else {
                row.areas[run] = self.study.runs[run].areas.get(&key).map(|a| a.area);
                continue;
            };
            // the forms of an ion are read once in a run, its reporters in every spectrum
            let forms = !self.study.runs[run].forms.is_empty();
            if forms && row.spectra[run] > 1 {
                continue;
            }
            let Some((channels, purity)) = self.channels(run, seen, &key) else {
                continue;
            };
            pure[run].extend(purity);
            if purity.is_some_and(|p| p < self.study.choices.purity) {
                continue;
            }
            let mine = design.samples.iter().zip(&mut row.areas);
            for (s, area) in mine.filter(|(s, _)| s.plex == design.of[run]) {
                if let Some(v) = channels[s.channel] {
                    *area = Some(area.unwrap_or(0.0) + v);
                }
            }
        }
        let labelled = self.design.is_some();
        self.ions = rows
            .into_values()
            .map(|(row, pure)| IonRow {
                purity: match labelled {
                    true => pure
                        .iter()
                        .map(|p| (!p.is_empty()).then(|| crate::signal::median_or(p, 0.0)))
                        .collect(),
                    false => vec![],
                },
                ..row
            })
            .collect();
        self.ions_of = vec![vec![]; self.found.groups.len()];
        for (k, i) in self.ions.iter().enumerate() {
            (self.groups_of[i.peptide].iter()).for_each(|g| self.ions_of[*g].push(k));
        }
        let blocks = self.blocks();
        self.factors = vec![1.0; columns];
        if self.study.choices.normalize {
            for block in &blocks {
                let level = self.ions.iter().filter(|i| self.is_reference(i));
                let all: Vec<Areas> = level.map(|i| part(&i.areas, block)).collect();
                let found = lfq::factors(&all, block.len());
                block
                    .iter()
                    .zip(found)
                    .for_each(|(k, f)| self.factors[*k] = f);
            }
        }
        self.profiles = (0..self.found.groups.len())
            .map(|g| self.profile(g, &blocks))
            .collect();
    }

    /// Whether the ion sets the level of the columns: every group that has it is of the reference, or there is none.
    pub(super) fn is_reference(&self, ion: &IonRow) -> bool {
        let Some(text) = &self.study.choices.reference else {
            return true;
        };
        let of = |g: &usize| {
            let members = &self.found.groups[*g].members;
            members.iter().all(|m| self.accession(*m).contains(text))
        };
        let groups = &self.groups_of[ion.peptide];
        !groups.is_empty() && groups.iter().all(of)
    }

    /// The columns compared with each other peptide by peptide. The reporters of a plex are one block: the signal of a peptide in another plex depends on
    /// the moment its spectrum was taken. Areas of survey scans are one block all together. A blank channel is in none.
    fn blocks(&self) -> Vec<Vec<usize>> {
        let Some(d) = &self.design else {
            return vec![(0..self.study.runs.len()).collect()];
        };
        let used = |k: &usize| d.samples[*k].role != Role::Blank;
        let all: Vec<usize> = (0..d.samples.len()).filter(used).collect();
        let reporters = matches!(&self.study.label, Some(l) if matches!(l.kind, Kind::Reporter(_)));
        if !reporters {
            return vec![all];
        }
        let of = |p: usize| {
            all.iter()
                .copied()
                .filter(|k| d.samples[*k].plex == p)
                .collect()
        };
        (0..d.plexes.len()).map(of).collect()
    }

    fn profile(&self, g: usize, blocks: &[Vec<usize>]) -> Profile {
        let common = self.study.choices.common;
        // a peptide of two groups says nothing of either
        let own = self.ions_of[g].iter().map(|k| &self.ions[*k]);
        let own: Vec<&IonRow> = own
            .filter(|i| self.groups_of[i.peptide].len() == 1)
            .collect();
        let mut out = lfq::sums(own.iter().map(|i| &i.areas), self.factors.len());
        for block in blocks {
            let areas: Vec<Areas> = own.iter().map(|i| part(&i.areas, block)).collect();
            let factors: Vec<f64> = block.iter().map(|k| self.factors[*k]).collect();
            let found = lfq::profile(&areas, &factors, common).abundance;
            block
                .iter()
                .zip(found)
                .for_each(|(k, v)| out.abundance[*k] = v);
        }
        if blocks.len() > 1 {
            self.bridge(&mut out.abundance, blocks);
        }
        out
    }

    /// The plexes brought together by the bridge, protein by protein (Plubell et al. 2017, 10.1074/mcp.M116.065524). Where a plex has no bridge for the
    /// protein its amounts say nothing beside the others: they are left out. A study without a bridge keeps the amounts of each plex as they are.
    fn bridge(&self, abundance: &mut [Option<f64>], blocks: &[Vec<usize>]) {
        if !self.bridged() {
            return;
        }
        let Some(d) = &self.design else { return };
        let level = |b: &Vec<usize>| -> Option<f64> {
            let of = b.iter().filter(|k| d.samples[**k].role == Role::Bridge);
            let of: Option<Vec<f64>> = of.map(|k| abundance[*k]).collect();
            let of = of.filter(|v| !v.is_empty())?;
            Some(of.iter().map(|v| libm::log(*v)).sum::<f64>() / of.len() as f64)
        };
        let levels: Vec<Option<f64>> = blocks.iter().map(level).collect();
        let known: Vec<f64> = levels.iter().flatten().copied().collect();
        let mean = known.iter().sum::<f64>() / known.len().max(1) as f64;
        for (block, level) in blocks.iter().zip(levels) {
            for k in block {
                abundance[*k] = level.and_then(|l| Some(abundance[*k]? * libm::exp(mean - l)));
            }
        }
    }

    /// Whether every plex has a bridge.
    pub(super) fn bridged(&self) -> bool {
        self.design.as_ref().is_some_and(|d| {
            let has = |p: usize| {
                d.samples
                    .iter()
                    .any(|s| s.plex == p && s.role == Role::Bridge)
            };
            (0..d.plexes.len()).all(has)
        })
    }

    /// The groups to list: the targets under the error rate asked for proteins.
    pub(super) fn listed(&self) -> Vec<usize> {
        let most = self.study.choices.protein_q;
        let all = self.found.groups.iter().enumerate();
        all.filter(|(_, g)| !g.decoy && g.q.is_some_and(|q| q <= most))
            .map(|(k, _)| k)
            .collect()
    }
}

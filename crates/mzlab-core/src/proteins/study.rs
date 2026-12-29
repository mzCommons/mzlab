//! Several runs searched for the proteins of one FASTA file, then read as one study: the error rates of spectra, peptides and protein groups are counted over all
//! the runs together, because the wrong ones of each run add up while the right ones are found again.

use std::collections::BTreeMap;

use super::areas::{Area, Wanted};
use super::lfq::{self, Areas, Profile};
use super::terms::{id_format, Term};
use super::{infer, Evidence, Inference};
use crate::error::{Error, Result};
use crate::idxread::ReadAt;
use crate::pepsearch::route::{Facts, Proteins, Step, BATCH};
use crate::pepsearch::{confidence, Asked, Confidence, Database, Hit, SiteChance};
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
}

/// What the results say of a matched spectrum.
pub(super) struct Seen {
    pub native: String,
    pub index: usize,
    pub rt: f64,
    pub mz: f64,
    pub sites: Vec<SiteChance>,
}

/// A peptide with its modifications and its charge. Forms that differ in the site alone are one: the areas do not tell them apart.
pub(super) type Ion = (usize, Vec<usize>, i32);

pub(super) fn ion(h: &Hit) -> Ion {
    let mut rules: Vec<usize> = h.spots.iter().map(|s| s.rule).collect();
    crate::sortc::slice_ord(&mut rules);
    (h.peptide, rules, h.charge)
}

/// What the user chose for the proteins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choices {
    /// The highest error rate of the protein groups listed.
    pub protein_q: f64,
    /// The areas of the runs are brought to the same level.
    pub normalize: bool,
    /// Peptide ions two runs must share to be compared.
    pub common: usize,
}

impl Choices {
    pub(crate) fn of(q: &Query) -> Result<Choices> {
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
        Ok(Choices {
            protein_q,
            normalize,
            common,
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
}

impl Study {
    /// `q` as `search peptides` takes it, and `protq`, `normalize` (`median`, `none`), `common`.
    pub fn new(q: &Query, proteins: &Proteins) -> Result<Study> {
        let (fasta, facts) = proteins.facts()?;
        // the tolerances are set again for each run
        let asked = Asked::of(q, (true, true))?;
        Ok(Study {
            query: q.clone(),
            choices: Choices::of(q)?,
            facts,
            db: Database::new(fasta, &asked.settings)?,
            runs: vec![],
            hits: vec![],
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
        let asked = Asked::of(&self.query, r.sharpness())?;
        self.db
            .set_tolerances(asked.settings.precursor, asked.settings.fragment);
        let run = r.ms2_run()?;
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
        let rates = confidence(&hits);
        let early = EARLY.max(asked.q);
        let good: Vec<bool> = (hits.iter().zip(&rates.spectra))
            .map(|(h, q)| !h.decoy && *q <= early)
            .collect();
        let spectra: Vec<Seen> = (hits.iter().zip(&good))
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
                }
            })
            .collect();
        let sure: Vec<f64> = (hits.iter().zip(&good))
            .filter(|(_, good)| **good)
            .map(|(h, _)| h.error_ppm)
            .collect();
        let shift = crate::signal::median_or(&sure, 0.0);
        let areas = self.areas(r, &hits, &spectra, (&good, shift), &asked)?;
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
        });
        Ok(())
    }

    fn areas<R: ReadAt>(
        &self,
        r: &mut Routes<R>,
        hits: &[Hit],
        spectra: &[Seen],
        (good, shift): (&[bool], f64),
        asked: &Asked,
    ) -> Result<BTreeMap<Ion, Area>> {
        let mut times: BTreeMap<Ion, Vec<f64>> = BTreeMap::new();
        for ((h, s), _) in hits
            .iter()
            .zip(spectra)
            .zip(good)
            .filter(|(_, good)| **good)
        {
            times.entry(ion(h)).or_default().push(s.rt);
        }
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
        let rates = confidence(&self.hits);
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
        };
        for (k, g) in out.found.groups.iter().enumerate() {
            g.peptides.iter().for_each(|p| out.groups_of[*p].push(k));
        }
        out.measure();
        Ok(out)
    }
}

/// One peptide ion in the runs.
pub(super) struct IonRow {
    pub ion: Ion,
    /// Its place in `Results::peptides`.
    pub peptide: usize,
    pub areas: Areas,
    /// Its spectra in each run.
    pub spectra: Vec<usize>,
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
        let all = self.study.hits.iter().zip(&self.rates.spectra).enumerate();
        all.filter(|(_, (h, q))| !h.decoy && **q <= limit)
            .filter_map(|(i, (h, q))| Some((h, self.place(i), *q, *targets.get(&h.peptide)?)))
            .collect()
    }

    fn measure(&mut self) {
        let runs = self.study.runs.len();
        let mut rows: BTreeMap<Ion, IonRow> = BTreeMap::new();
        for (h, (run, _), _, peptide) in self.matches() {
            let key = ion(h);
            let row = rows.entry(key.clone()).or_insert_with(|| IonRow {
                areas: vec![None; runs],
                ion: key.clone(),
                peptide,
                spectra: vec![0; runs],
            });
            row.spectra[run] += 1;
            row.areas[run] = self.study.runs[run].areas.get(&key).map(|a| a.area);
        }
        self.ions = rows.into_values().collect();
        let all: Vec<Areas> = self.ions.iter().map(|i| i.areas.clone()).collect();
        self.factors = match self.study.choices.normalize {
            true => lfq::factors(&all, runs),
            false => vec![1.0; runs],
        };
        self.ions_of = vec![vec![]; self.found.groups.len()];
        for (k, i) in self.ions.iter().enumerate() {
            (self.groups_of[i.peptide].iter()).for_each(|g| self.ions_of[*g].push(k));
        }
        let common = self.study.choices.common;
        self.profiles = (0..self.found.groups.len())
            .map(|g| {
                // a peptide of two groups says nothing of either
                let own = self.ions_of[g].iter().map(|k| &self.ions[*k]);
                let own = own.filter(|i| self.groups_of[i.peptide].len() == 1);
                let own: Vec<Areas> = own.map(|i| i.areas.clone()).collect();
                lfq::profile(&own, &self.factors, common)
            })
            .collect();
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

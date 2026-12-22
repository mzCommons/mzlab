//! The spectra of a folder: the index of the scans of the scanning functions in the order of time (`build_index`) and, once before the first read
//! through it, the check of their records (`ready`): a scan with a record no acquisition writes is left out, counted and named, the others are read.

use super::dat::{sum_a, whole, Encoding};
use super::idx;
use super::inf::Mode;
use super::mrm::off_tic;
use super::reader::WatersReader;
use mzlab_core::error::Result;
use mzlab_core::readers::{Position, ScanEntry};
use mzlab_core::sortc::slice_by;

/// How far the ion counts of a scan of 6-byte records may lie from the TIC of the index, as a part of it: their rounding is below 1e-4.
const TIC_PART: f64 = 1e-3;

/// The experiment as MassLynx names it, after the function number in the filter (`scanname.rs` reads it); an unknown kind adds nothing.
fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Ms => " MS",
        Mode::Parent => " MSe",
        Mode::Msms | Mode::Figlie => " MS/MS",
        _ => "",
    }
}

impl WatersReader {
    /// The spectra: every scan of a scanning function (the lock mass included, marked in its filter), in the order of time. One written with no points
    /// is an empty spectrum with its time and precursor, as msconvert writes it: without it the cycle would look shorter than it was.
    pub(super) fn build_index(&mut self) {
        let mut v: Vec<(f32, usize, usize)> = Vec::new();
        for (i, f) in self.funs.iter().enumerate() {
            if f.cod.is_none() || f.dat.is_none() {
                continue;
            }
            v.extend(
                f.righe
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.acquired())
                    .map(|(k, r)| (r.rt, i, k)),
            );
        }
        slice_by(&mut v, |a, b| {
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
        });
        for &(_, i, k) in &v {
            let f = &self.funs[i];
            let r = f.righe[k];
            let precursor = (f.livello == 2)
                .then(|| {
                    f.sts
                        .as_ref()
                        .and_then(|t| t.value("Set Mass", k))
                        .filter(|&m| m > 0.0)
                        .or(f.ext.set_mass)
                })
                .flatten();
            self.indice.push(ScanEntry {
                id: format!("function={} process=0 scan={}", f.f.indice, k + 1),
                rt: f64::from(r.rt),
                livello: f.livello,
                polarita: f.polarita,
                tic: f64::from(r.tic),
                base_peak: None,
                filtro: if f.f.riferimento() {
                    format!("function {} lock mass", f.f.indice)
                } else {
                    format!("function {}{}", f.f.indice, mode_name(f.ext.mode))
                },
                precursore: precursor,
                position: f.dat.map(|m| Position {
                    membro: u16::try_from(m).unwrap_or(0),
                    offset: r.offset,
                    length: u32::try_from(
                        u64::from(r.count) * f.cod.map_or(0, |c| c.width() as u64),
                    )
                    .unwrap_or(u32::MAX),
                }),
            });
            self.map.push((i, k));
        }
    }

    /// Every scan of the index read once, its records checked and, in the 6-byte ones, their sum against the TIC of the index: a damaged one leaves the index, is counted in `bad` (`warn.waters.damaged`) and
    /// named per function in a notice. Runs before the first read through the index, so the index, the counts and the reads agree.
    pub(super) fn ready(&mut self) -> Result<()> {
        if self.checked {
            return Ok(());
        }
        let mut keep = Vec::with_capacity(self.map.len());
        // the damaged scans of each function, and of the scans of 6-byte records: function, place in `map`, sum of the counts
        let mut per = vec![0usize; self.funs.len()];
        let mut sums: Vec<(usize, usize, f64)> = Vec::new();
        for &(i, r) in &self.map {
            let f = &self.funs[i];
            let ok = match (f.cod, f.dat) {
                (Some(cod), Some(dat)) => {
                    match idx::extension(&f.righe, r, cod.width() as u64, f.dat_len) {
                        Ok((off, len)) => {
                            let b = self.c.read_from(dat, off, len)?;
                            let ok = whole(cod, &b);
                            if ok && cod == Encoding::A {
                                sums.push((i, keep.len(), sum_a(&b)));
                            }
                            ok
                        }
                        Err(_) => false,
                    }
                }
                _ => true,
            };
            per[i] += usize::from(!ok);
            keep.push(ok);
        }
        for (i, bad) in per.iter_mut().enumerate() {
            let of = || sums.iter().filter(|s| s.0 == i);
            let v: Vec<(f64, f32)> = of()
                .map(|s| (s.2, self.funs[i].righe[self.map[s.1].1].tic))
                .collect();
            for (s, _) in of().zip(off_tic(&v, TIC_PART)).filter(|x| x.1) {
                keep[s.1] = false;
                *bad += 1;
            }
        }
        let mut k = keep.iter();
        self.indice.retain(|_| *k.next().unwrap_or(&true));
        let mut k = keep.iter();
        self.map.retain(|_| *k.next().unwrap_or(&true));
        self.bad += per.iter().sum::<usize>();
        for (f, x) in self.funs.iter().zip(per).filter(|p| p.1 > 0) {
            let n = f.f.indice;
            let a = format!("{}: function {n}: {x} damaged scans left out", self.c.name);
            self.warnings.push(("meta.notDecoded".into(), a));
        }
        if let Some(s) = self.samples.first_mut() {
            s.scansioni = self.indice.len();
        }
        self.checked = true;
        Ok(())
    }
}

//! The `.mzidx` whose rounds are ordered by other instances (`Spill::rounds`, the helper workers of the site) has the bytes of the one the builder makes
//! alone: any window, rounds nobody takes, answers that never come or are cut short.
#![allow(clippy::unwrap_used)]
mod fake_reader;
use std::collections::VecDeque;
use std::io::Cursor;

use fake_reader::Finto;
use mzlab_core::mzidx_spill::Spill;
use mzlab_core::mzml::Corriere;
use mzlab_core::{mzidx, readers_mzml, upload};

/// A scratch file in memory with a helper in this process: the job `n` is refused, lost or cut when `n % 5` is in the list given.
struct Helped {
    file: Cursor<Vec<u8>>,
    out: VecDeque<(u64, Option<Vec<u8>>)>,
    window: usize,
    refuse: &'static [u64],
    lose: &'static [u64],
    cut: &'static [u64],
    done: usize,
}

impl Corriere for Helped {
    fn window(&self) -> usize {
        self.window
    }
    fn send(&mut self, seq: u64, job: &[u8], bound: usize) -> bool {
        if self.refuse.contains(&(seq % 5)) {
            return false;
        }
        assert!(
            self.out.len() < self.window,
            "more rounds out than the window"
        );
        let mut a = mzidx::round_job(job).unwrap();
        assert_eq!(a.len(), bound, "the slot of the answer is made for it");
        self.done += 1;
        if self.cut.contains(&(seq % 5)) {
            a.pop();
        }
        self.out
            .push_back((seq, (!self.lose.contains(&(seq % 5))).then_some(a)));
        true
    }
    fn take(&mut self, seq: u64) -> Option<Vec<u8>> {
        let (s, a) = self.out.pop_front().unwrap();
        assert_eq!(s, seq, "the oldest round comes back first");
        a
    }
}

impl Spill for Helped {
    fn put(&mut self, o: u64, d: &[u8]) -> mzlab_core::Result<()> {
        Spill::put(&mut self.file, o, d)
    }
    fn get(&mut self, o: u64, b: &mut [u8]) -> mzlab_core::Result<()> {
        Spill::get(&mut self.file, o, b)
    }
    fn rounds(&mut self) -> Option<&mut dyn Corriere> {
        Some(self)
    }
}

#[test]
fn rounds_ordered_elsewhere_give_the_same_index() {
    let mut l = Finto::vario(700, 400, 47);
    let mut mz = Vec::new();
    readers_mzml::write(&mut l, 0, &mut mz, &mut |_, _| {}).unwrap();
    let mut table = upload::prepare(&mut mz.clone(), mz.len() as u64, "r.mzML")
        .unwrap()
        .table;
    let budget = 1 << 20;
    // the survey scans as 32-bit and as 64-bit sections; of both polarities, whose sections read the peaks of one table
    for (hr1, both) in [(false, false), (true, false), (false, true), (true, true)] {
        table.hr1 = hr1;
        let turn = |(i, p): (usize, &mut i8)| *p = if both && i % 4 < 2 { -1 } else { 1 };
        table.polarity.iter_mut().enumerate().for_each(turn);
        let build = |sp: &mut dyn Spill| {
            let mut out = Cursor::new(Vec::new());
            mzidx::build_mzml_spill(&table, Cursor::new(&mz), &mut out, budget, Some(sp)).unwrap();
            out.into_inner()
        };
        let want = build(&mut Cursor::new(Vec::new()));
        assert_eq!(want[8], if both { 6 } else { 5 }, "the version");
        for (window, refuse, lose, cut) in [
            (0, &[][..], &[][..], &[][..]),
            (1, &[], &[], &[]),
            (3, &[], &[], &[]),
            (4, &[1], &[2], &[4]),
            (2, &[0, 1, 2, 3, 4], &[], &[]),
        ] {
            let mut h = Helped {
                file: Cursor::new(Vec::new()),
                out: VecDeque::new(),
                window,
                refuse,
                lose,
                cut,
                done: 0,
            };
            let got = build(&mut h);
            assert!(got == want, "hr1 {hr1} window {window} refuse {refuse:?}");
            assert!(h.out.is_empty(), "a round was never taken back");
            assert_eq!(h.done > 3, window > 0 && refuse.len() < 5, "{}", h.done);
        }
    }
}

/// What is not a job is refused.
#[test]
fn bad_rounds_are_refused() {
    for job in [&[][..], &[1; 7], &[0; 16], &[255; 64]] {
        assert!(mzidx::round_job(job).is_none());
    }
}

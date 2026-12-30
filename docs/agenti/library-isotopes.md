# Library search: a scan that isolated an isotope peak

A library spectrum comes from M alone: each fragment is one peak. When the isolation window of the scan holds M+1 (or M+2, M+3), the same fragment is two or three peaks. The right compound then scores low.
The engine joins the isotope peaks of each fragment on the lightest one before it compares (`mzlab_lib::isofold`, called by `Query::of_scan`). It is the same code for the site, the app, `spectrum match`, MCP and the Flow.

## When
- The scan states its isolation window, and an isotope peak of the precursor lies in it (`mzlab_core::isolated_ion::isotope_reach`, up to M+3). A window with M alone changes nothing, to the byte.
- The fragment tolerance is at most 0.02 Da at the precursor. At unit resolution an isotope and a hydrogen are the same peak.
- Not for a whole DIA window (no precursor), an average of scans or an EI spectrum.
- Where the window comes from: the `peaks/1` of `spectrum get` (`acquisition`, `window_lo`, `window_hi`, `charge`); in the site `LIB.queryOf(p).isolation`; in the Flow the line `ISOLATION_WINDOW=lo hi` that `flow_ms2.rs` and `export_ms.rs` add to a spectrum of the MGF only when the window holds an isotope peak and is at most 5 Da wide.

## How
- A peak is the isotope of a lighter one when it lies k x 1.00335/z above it (k up to the highest isotope in the window), or at the step of 34S, 37Cl or 81Br with the second neutron, within 2 mDa or 5 ppm.
- A 13C step has a limit on the ratio, or a real fragment would be taken. With M well inside the window: the natural abundance for a fragment of that mass. With M+1 alone: the odds that the heavy atom stayed in the fragment.
- A fragment under 1 % of the base peak takes no isotope peak. No step for 15N: it is too near to 13C at the usual tolerances.

## What the user sees
- The scores as measured are always there: `measured` of each spectrum in `libmatch/1`, `score_measured` of a hit of the Flow, the line under the candidate and two columns of the saved table in «Identification». The document says what the window held in `isotopes` (`isolated`, `monoisotopic`, `joined`: the share of the intensity that moved).
- `raw ms2 checks --at RT` (route `at=`): `isolated` names the isotope peak the scan isolated and `better`, the scan of the same chromatographic peak that isolated M where the precursor was highest. The page shows it as the chip «Window on M+1» and a button that opens the better scan.

## Measure
MassBank EU, positive ESI, quadrupole-FT: 15,800 spectra of 2,850 compounds, each searched against the spectra of the other laboratories (5 ppm). The isotope peaks were simulated for each window from the formula of the compound and the mass of the fragment, with 1.5 ppm and 5 % of noise.
A pair passes with entropy at least 0.75 and 6 shared peaks. Right pairs 5,711, wrong pairs of the same mass 3,111.

| window | right, median entropy | right that pass | wrong that pass |
|---|---|---|---|
| M alone | 0.839 | 38.8 % | 4.3 % |
| M alone, joined by mistake | 0.840 | 38.9 % | 4.3 % |
| M+1, 2 % of M, as measured | 0.648 | 15.5 % | 1.6 % |
| M+1, 2 % of M, joined | 0.828 | 36.5 % | 4.0 % |
| M to M+2, as measured | 0.782 | 38.0 % | 4.0 % |
| M to M+2, joined | 0.837 | 38.0 % | 4.1 % |

Joining gives an M+1 spectrum the scores of an M spectrum. More wrong pairs pass than before the joining, as many as with M. The share of right pairs among those that pass stays at 94 %.
Tests: `isofold_tests.rs`, `tests/isotope_window.rs`, `rawms2_checks_tests.rs`, `mzlab-feat/tests/ms2own.rs`, `tests_e2e/e2e_library_review.py`.

"""The verdict of tools/rawsynth_msconvert.py: a known difference counts only when it is the whole difference."""
import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
_spec = importlib.util.spec_from_file_location("rawsynth_msconvert", ROOT / "tools" / "rawsynth_msconvert.py")
tool = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(tool)

CHROMATOGRAMS = "chromatograms paired: 1; only in A: {}; only in B: 0; with another number of points: 0"
TEXT = """A: 0 spectra, 4 chromatograms. B: 0 spectra, 1 chromatograms.
spectra paired by scan number: 0; only in A: 0; only in B: 0
ms level differs: 0; polarity differs: 0
precursors: 0 spectra with another number of precursors; charge differs 0, present in one file only 1
precursor m/z: 3 compared, 0 over the tolerance 5e-2 ppm, largest 0.000e0 ppm
{}
chromatogram intensity: 4 compared, {} over the tolerance 1e-6 relative, largest 0.000e0 relative
verdict: DIFFERENT"""


def test_a_known_difference_must_be_exact():
    variants = ("exploris_variants_v66", "traces")
    assert tool.judge(*variants, 0, "")[0] == "equal"
    assert tool.judge(*variants, 1, TEXT.format(CHROMATOGRAMS.format(3), 0))[0] == "known"
    # another count, a second difference, another file, a comparison that did not run
    assert tool.judge(*variants, 1, TEXT.format(CHROMATOGRAMS.format(2), 0))[0] == "DIFFERENT"
    assert tool.judge(*variants, 1, TEXT.format(CHROMATOGRAMS.format(3), 1))[0] == "DIFFERENT"
    assert tool.judge("tsq_v63", "traces", 1, TEXT.format(CHROMATOGRAMS.format(3), 0)) == ("DIFFERENT", CHROMATOGRAMS.format(3))
    assert tool.judge(*variants, 2, "")[0] == "DIFFERENT"


def test_a_refused_file_must_fail_with_the_error_it_is_known_for():
    said = "error converting /data/lcq_v17.raw: Thermo RAW file reports IsError: /data/lcq_v17.raw"
    assert tool.refused("lcq_v17", [said, said])
    # one pass with another error, no pass at all, a file that msconvert should open
    assert not tool.refused("lcq_v17", [said, "wine: out of memory"])
    assert not tool.refused("lcq_v17", [])
    assert not tool.refused("tsq_v63", [said, said])

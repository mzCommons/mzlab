"""Synthetic `.wiff` pair of a QTRAP 5500 with samples of one name: reference for tests_e2e/e2e_opening_as_app.py.

    python3 tools/wiff_same_names.py OUT [SAMPLES]

Writes OUT/same.wiff + .wiff.scan with SAMPLES samples (6): each has six full scans in profile, the first, the third and the fifth are all called `Blank`. The model makes the site read
the file through the readers module, the way of every SCIEX file but those of the 3200 QTRAP. Invented numbers.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wiff_riferimento as w  # noqa: E402


def main(out=None, samples=None):
    out = Path(out if out is not None else sys.argv[1])
    samples = samples or (int(sys.argv[2]) if len(sys.argv) > 2 else 6)
    out.mkdir(parents=True, exist_ok=True)
    # one peak of seven profile points: one point once it is centroided
    peak = [(1000 + k, c) for k, c in enumerate((2, 9, 30, 52, 31, 8, 1))]
    wr = w.Writer()
    for n in range(1, samples + 1):
        wr.sample(n, [("scan", peak, 1000.0 * k, 133.0) for k in range(6)], {"Experiment0/ExperimentHeader": w.header(15, 30.0)}, log="QTRAP 5500",
                  data_name="Blank" if n % 2 else f"Mix {n}")
    wr.save(out, "same")


if __name__ == "__main__":
    main()

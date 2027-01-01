"""Reference answers of mzlab/project.py for crates/mzlab-core/tests/project_parity.rs.

    python3 tools/project_reference.py OUT.json

Writes [{name, label, time, type, conc, cunit, unknown}] for a few thousand generated file names (no compound names).
"""
import itertools
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from mzlab.project import guess_conc, guess_sample, series_conc, unit_not_known  # noqa: E402


def names() -> list[str]:
    heads = ["", "s_", "Sample-", "std_", "STD", "stds ", "calib_", "standard-", "cal", "taratura_", "curva ", "blank", "BLK_", "bianco_", "mrm-", "full_", "x"]
    cores = ["t0", "t7.5", "t30", "t7,5", "5", "0.5", "10", "120min", "2h", "1d", "3days", "3day", "2 ore", "4gg", "1giorno", "2giorni", "30 min", "7_2ppm", "5ppm", "0.5ppm",
             "10mgL", "5_ug-L", "2 mg/L", "3p5ppb", "1ng/mL", "1,5 ppt", "5 g/l", "2mg/l-1", "4 mgml", "9µg/L", "8μg/l", "1d2", "t5m", "5ms", "20 xyz", "", "12", "3.", "3,",
             "01_30h", "2_65h", "01_7h (2)", "5pg_mL", "10ug mL-1", "5ngL-1", "2_5ng/uL", "10nM", "5 mg_kg", "1_10nmol", "5_ppq", "3 mm_x", "2%"]
    tails = ["", "_1", "-2", " rep", "_t3", "ppm", "_A", "5", "mgL", "_24h"]
    exts = ["", ".mzML", ".MZML", ".raw", ".d", ".wiff", ".lcd", ".mzML.gz"]
    out = []
    for h, c, t, e in itertools.product(heads, cores, tails, exts):
        out.append(h + c + t + e)
    return out[:: max(1, len(out) // 20000)] + ["a.b.c", ".mzML", "..", "std", "blank", "t", "_", "5_", "_5", "t_5", "std_", "std_5.", "std_5p5", "std_5x", "Std00", "STD_00.5", "STD_00_5", "STD_10_1", "STD_05"]


def series() -> list[list[str]]:
    """Lists of names: series counted by the first number, and lists that look like one and are not."""
    out = []
    for head, unit in itertools.product(["Cal", "std_", "20261203_Mix-", "STD "], ["ppb", " ug/L", "_ppm"]):
        for pairs in (["1_10", "2_50", "3_100"], ["3_1", "1_10", "2_5", "2_5", "4_0"], ["0_06", "0_6", "2_4", "7_2", "12"], ["1_2", "2_4", "3_6"], ["1_5", "2_5", "3_5"],
                      ["1_10", "2_50"], ["1_10", "3_50", "4_100"], ["1_10", "2_50", "3_20"], ["1_10", "1_20", "2_50", "3_100"], ["2_1", "3_2", "4_5", "5_10", "1_0_5"],
                      ["1_01", "2_05", "3_10"], ["8_1", "9_2", "10_5"]):
            names = [f"{head}{p}{unit}{e}" for p, e in zip(pairs, itertools.cycle([".mzML", "_2.mzML", ".raw"]))]
            out += [names, names + ["Cal1_10ppt.mzML", "blank.mzML", "QC_5" + unit]]
    return out


if __name__ == "__main__":
    res = []
    for n in names():
        label, t, typ = guess_sample(n)
        c = guess_conc(n)
        res.append({"name": n, "label": label, "time": t, "type": typ, "conc": c[0] if c else None, "cunit": c[1] if c else None, "unknown": unit_not_known(n)})
    res += [{"names": s, "series": series_conc(s)} for s in series()]
    Path(sys.argv[1]).write_text(json.dumps(res), encoding="utf-8")
    print(len(res))

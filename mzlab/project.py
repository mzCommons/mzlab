"""Guess label, treatment time, type (sample | blank | standard) and concentration from a file name."""
from __future__ import annotations

import re
from pathlib import Path

# concentration units found in file names (separators removed, lower case) -> factor that converts them to mg/L
UNITS_MGL = {"ppm": 1.0, "ppb": 1e-3, "ppt": 1e-6, "gl": 1e3, "mgl": 1.0, "ugl": 1e-3, "ngl": 1e-6, "pgl": 1e-9,
             "gml": 1e6, "mgml": 1e3, "ugml": 1.0, "ngml": 1e-3, "pgml": 1e-6, "gul": 1e9, "mgul": 1e6, "ugul": 1e3, "ngul": 1.0, "pgul": 1e-3}
_NUM = r"\d+(?:[.,p]\d+)?"
_UNIT = r"(ppm|ppb|ppt|[munp]?g[/_.\- ]?[mu]?l(?:-1)?)"
# a unit that is not converted to mg/L: a number followed by one of these is not a concentration without a unit
_FOREIGN = r"[_\-\s]*(?:ppq|%|[munpf]g|[munpf]?mol|[munpf]m(?![a-z]))"
_STD = r"(^|[_\-\s])(std|stds|standard|stand|cal|calib|calibr|calibrazione|taratura|curva)(?=[_\-\s\d]|$)"


_EXTS = {".mzidx", ".mzml", ".mzxml", ".mzdata", ".mzmlb", ".mz5", ".imzml", ".mzpeak", ".mzfeatf", ".mgf", ".raw", ".wiff", ".wiff2", ".dam", ".d", ".cdf", ".nc", ".lcd", ".qgd", ".uimf", ".mbi", ".h5", ".iarc", ".t2d", ".xms", ".sms", ".peg", ".smp", ".uep", ".jpf", ".jsp", ".jdx", ".itm", ".ita", ".itmx", ".itax", ".epos", ".pos", ".mcd", ".im", ".sac", ".icp", ".datx", ".op", ".jcamp", ".spc", ".gaml", ".animl", ".mea", ".qmp", ".ffc", ".mzdb", ".run", ".gcd", ".unt", ".u2", ".arw", ".cmbx", ".prm", ".dat", ".asc", ".res", ".result", ".dxf", ".cf", ".did", ".caf", ".scn", ".ch", ".uv", ".dx", ".gz",
         ".scan", ".xml", ".txt", ".csv"}


def _stem(name: str) -> str:
    """File name without a REAL extension: 'std_0.5ppm' and 'mrm-t7.5' keep their decimals (Path.stem would cut them)."""
    base = Path(name).name
    suf = Path(base).suffix
    if suf.lower() in _EXTS:
        base = base[: -len(suf)]
        # `run.mzML.gz` and `run.mzdata.xml` are `run`
        if suf.lower() == ".gz" or (suf.lower() == ".xml" and base.lower().endswith(".mzdata")):
            base = _stem(base)
    return base


def _num(s: str) -> float:
    return float(s.replace("p", ".").replace(",", "."))


def _folded(name: str) -> str:
    return _stem(name).lower().replace("\u00b5", "u").replace("\u03bc", "u")


def _conc_with_unit(low: str) -> tuple[float, str] | None:
    def key(u: str) -> str:
        return re.sub(r"-1$|[/_.\- ]", "", u)
    # laboratory style: the decimal point is written as an underscore, '7_2ppm' = 7.2 ppm (only when a unit follows at once)
    m = re.search(r"(?<![\d.])(\d+)_(\d+)\s*" + _UNIT + r"(?![a-z])", low)
    if m:
        return float(m.group(1) + "." + m.group(2)), key(m.group(3))
    m = re.search(r"(?<![\d.])(" + _NUM + r")\s*[_\-]?\s*" + _UNIT + r"(?![a-z])", low)
    return (_num(m.group(1)), key(m.group(2))) if m else None


def _number_pair(low: str) -> tuple[str, str, str, str] | None:
    """What stands before the first number of 'cal1_10ppb', its two numbers and the unit as written."""
    m = re.search(r"(?<![\d.])(\d+)_(\d+)\s*" + _UNIT + r"(?![a-z])", low)
    return (low[:m.start()], m.group(1), m.group(2), low[m.end(2):m.end()]) if m else None


def series_conc(names: list[str]) -> list[float | None]:
    """The concentrations of the names whose first number counts the files: 'Cal1_10ppb', 'Cal2_50ppb', 'Cal3_100ppb' are 10, 50
    and 100 (in the unit of the name), while one name alone ('STD_7_2ppm') is 7.2 ppm. A series is 3 or more names with the same text before the numbers
    and the same unit, first numbers that follow each other, second numbers without a leading zero that only rise or only fall and
    cover 4 times or more."""
    pairs = [_number_pair(_folded(n)) for n in names]
    out: list[float | None] = [None] * len(names)
    for key in {(p[0], p[3]) for p in pairs if p}:
        mine = [i for i, p in enumerate(pairs) if p and (p[0], p[3]) == key]
        v = sorted({(float(pairs[i][1]), float(pairs[i][2])) for i in mine})
        step = list(zip(v, v[1:]))
        second = [b for _, b in v]
        if (len(v) >= 3 and all(b[0] == a[0] + 1 for a, b in step) and (all(b[1] > a[1] for a, b in step) or all(b[1] < a[1] for a, b in step))
                and max(second) >= 4 * min(second) and not any(len(pairs[i][2]) > 1 and pairs[i][2][0] == "0" for i in mine)):
            for i in mine:
                out[i] = float(pairs[i][2])
    return out


def _std_number(low: str) -> tuple[float, bool] | None:
    """(number after the standard word, whether it cannot be read: a unit that is not converted follows it or the number after it,
    'std_10nM', 'std_1_10nM'; or it has two readings, a leading zero 'std_05' or one or two digits after '_' 'std_12_5')."""
    m = re.search(_STD + r"[_\-\s]*(" + _NUM + r")(?!\d)", low)
    if not m:
        return None
    rest = low[m.end():]
    second = re.match(r"[_\-\s]*" + _NUM, rest)
    foreign = re.match(_FOREIGN, rest) or second and re.match(_FOREIGN, rest[second.end():])
    two = re.match(r"0\d", m.group(3)) and re.search(r"[1-9]", m.group(3)) or m.group(3).isdigit() and re.match(r"_\d{1,2}(?![^\W_])", rest)
    return _num(m.group(3)), bool(foreign or two)


def guess_conc(name: str) -> tuple[float, str | None] | None:
    """(value, unit key of UNITS_MGL) read from a file name such as 'std_0.5ppm', 'STD10mgL', '5_ug-L'; the unit is None
    when only a number follows a standard word ('std_5'). None when no concentration is written, its unit is not converted or it has two readings."""
    low = _folded(name)
    c = _conc_with_unit(low)
    if c:
        return c
    n = _std_number(low)
    return None if n is None or n[1] else (n[0], None)


def unit_not_known(name: str) -> bool:
    """The name of a standard gives a concentration that cannot be read ('std_10nM', 'std_05', 'std_12_5')."""
    low = _folded(name)
    n = _std_number(low)
    return _conc_with_unit(low) is None and n is not None and n[1]


def guess_sample(name: str) -> tuple[str, float | None, str]:
    """(label, time in minutes, type) guessed from a file name: 'blank', 'std_5', 't30', '120min', '2h', '1d'."""
    base = _stem(name)
    low = base.lower()
    if re.search(r"(^|[_\-\s])(blank|blk|bianco)([_\-\s\d]|$)", low):
        return base, None, "blank"
    if re.search(_STD, low):
        return base, None, "standard"
    # the last number with a written unit or a `t` prefix: 'Smp_01_30h_2' is 30 h, a bare 'Run_5' has no time
    last = None
    for m in re.finditer(r"(?:^|(?<=[_\-\s]))(t?)(\d+(?:[.,]\d+)?)\s*(min|m|h|ore|d|days?|gg|giorni|giorno)?(?=[_\-\s]|$)", low):
        if not m.group(1) and not m.group(3):
            continue
        v = float(m.group(2).replace(",", "."))
        if m.group(3) in ("h", "ore"):
            v *= 60
        elif m.group(3) in ("d", "day", "days", "gg", "giorni", "giorno"):
            v *= 1440
        last = v
    if last is None and guess_conc(name) and not re.search(r"(^|[_\-\s])t\d", low):
        return base, None, "standard"
    return base, last, "sample"

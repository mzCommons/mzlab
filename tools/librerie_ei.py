"""GC-EI records of the MS-DIAL public GC-MS library (VS3, Kovats RI) and of MoNA for the merged `mzlab-ei` package (issue #5283, LIB-EI-PACK-MSDIAL).

Both sources are MSP files. A record goes into the package only when all of this holds, and every other record is only counted:
- its own licence is CC0, CC BY or CC BY-SA (`LICENSE:` or, for MoNA, a `license=` in the comments); NC, no licence and unknown texts stay out;
- it has no precursor (a full EI scan may state one, the engine drops it), a positive ion mode, peaks, and it says EI or gives a retention index
  (the engine reads exactly these as GC-EI, see `crates/mzlab-lib/src/parse/ei.rs`).
The kept records are written unchanged except for one `LICENSE:` line when only the comments name the licence, so each spectrum keeps its own licence.
"""
from __future__ import annotations

import hashlib
import io
import json
import re
import zipfile
from pathlib import Path

MSDIAL_FILE = "GCMS DB-Public-KovatsRI-VS3.msp"
MSDIAL_URL = "https://zenodo.org/records/10951913/files/GCMS%20DB-Public-KovatsRI-VS3.msp?download=1"
MSDIAL_MD5 = "34c20f2d8fbfb21c53b44e7ebab6b1ad"
MONA_URL = "https://mona.fiehnlab.ucdavis.edu/rest/downloads/retrieve/a09f9652-c7bc-48b2-9dd9-0dc4343bb360"
MONA_LC_URLS = (                                       # the two MoNA LC-MS/MS exports of tools/librerie_catalogo.json (`mona-lcms-orbitrap`, `mona-lcms-neg`)
    ("mona-lcms-orbitrap.zip", "https://mona.fiehnlab.ucdavis.edu/rest/downloads/retrieve/a2f5bc9e-0542-429f-b042-5ff77fbffea1"),
    ("mona-lcms-neg.zip", "https://mona.fiehnlab.ucdavis.edu/rest/downloads/retrieve/b309b71a-e7e0-448e-b6e4-e295a3a62013"),
)
FREE = ("CC0", "CC BY", "CC BY-SA")
RULES = "7"                                            # raise when a rule below changes: the CI cache starts again
LICENCE_EQ = re.compile(r"^[ \t]*licen[cs]e[ \t]*=[ \t]*(.+?)[ \t]*$", re.M | re.I)                       # `LICENSE=CC0` (MGF); an MSP engine ignores it, so it is only checked
LICENCE_QUOTED = re.compile(r"\"[ \t]*licen[cs]e[ \t]*[=:][ \t]*([^\"\n]*)\"", re.I)                    # "license=CC BY-SA 4.0": the whole quoted value
LICENCE_BARE = re.compile(r"(?:^|[ \t;,])licen[cs]e[ \t]*[=:][ \t]*\"?([^;\"\n]*)", re.I)               # license=... up to `;` or a quote
KEY = re.compile(r"[A-Za-z][A-Za-z0-9 _\-#]*")                                                                 # a header key as the engine accepts it
GRANT = re.compile(r"(cc ?0( 1 0)?( universal)?|cc zero|public domain|(cc )?by( sa)?( \d( \d)?)?|creative commons attribution( share alike)?( \d( \d)?)?)"
                   r"( international| unported| universal| licen[sc]e| legalcode)*")
NUMBER = re.compile(r"[-+]?\d+(?:[.,]\d+)?(?:[eE][-+]?\d+)?")
PRECURSOR_KEYS = ("precursormz", "precursor", "pepmass", "precursorm/z")
RI_KEYS = ("ri", "retentionindex", "kovats", "kovatsri", "kovatsretentionindex")             # the engine reads the first of these that is present
ION_KEYS = ("ionization", "ionizationtype", "ionisation", "spectrumtype")       # the engine reads the first of these that is present
MODE_KEYS = ("ionmode", "polarity", "ionizationmode")
ADDUCT_KEYS = ("precursortype", "adduct", "ionadduct")                        # the engine reads the first of these that is present
DENIAL = re.compile(r"\b(not|no|non|never|without|except|only|unless|restrict\w*|exclud\w*|forbid\w*|prohibit\w*|permission|commercial|derivativ\w*|redistribut\w*|nc|nd)\b", re.I)


def classify(text: str | None) -> str:
    """The licence class of a record's licence text: one of CC0, CC BY, CC BY-SA, dl-de/by-2-0, `NC`, `other: <text>` or `none`."""
    if not text or not text.strip():
        return "none"
    t = re.sub(r"[^a-z0-9/]+", " ", text.lower()).strip()
    c = t.replace(" ", "")
    if re.search(r"\bnc\b|\bby ?nc|non ?commercial", t):
        return "NC"
    if "dlde" in c.replace("/", "").replace("-", "") or "datalicencegermany" in c:
        return "dl-de/by-2-0"
    if re.search(r"\bnd\b|no ?deriv", t):
        return "other: " + text.strip()[:40]
    if "cc0" in c or "publicdomain" in c or "zero" in c:
        return "CC0"
    if "bysa" in c or "sharealike" in c:
        return "CC BY-SA"
    if "ccby" in c or "creativecommonsattribution" in c or re.fullmatch(r"by\d?(\.\d)?", c):
        return "CC BY"
    return "other: " + text.strip()[:40]


def header_text(rec: str) -> str:
    """The lines of a record before `Num Peaks`."""
    out = []
    for line in rec.splitlines():
        kv = key_value(line)
        if kv and kv[0] == "numpeaks":
            break
        out.append(line)
    return "\n".join(out)


def licence_lines(rec: str) -> list[str]:
    """The values of the `License`/`Licence` header lines (keys read as the engine reads them: `LI_CENSE` is one too), peaks excluded."""
    out = []
    for line in rec.splitlines():
        kv = key_value(line)
        if kv and kv[0] == "numpeaks":
            break
        if kv and kv[0] in ("license", "licence"):
            out.append(kv[1])
    return out


def licence_values(rec: str) -> list[str]:
    """Every licence text a record names, in order and without repeats: its `License`/`Licence` header lines, then a `license=` inside another field
    (MoNA writes `"license=CC BY-SA 4.0"` in the comments; a quoted value is read to its closing quote, so a restriction after a comma is kept)."""
    out: list[str] = []
    head = header_text(rec)                                    # never the peak lines: an annotation there is not a licence declaration
    for v in licence_lines(rec) + [m.group(1) for m in LICENCE_EQ.finditer(head)] + [m.group(1) for m in LICENCE_QUOTED.finditer(head)] + [m.group(1) for m in LICENCE_BARE.finditer(head)]:
        v = v.strip()
        if v and v not in out:
            out.append(v)
    return out


def key_value(line: str) -> tuple[str, str] | None:
    """(key as the engine normalises it, value) of a `Key: value` line, else None: no whitespace, `_` or `-` in the key, lower case."""
    t = line.strip().lstrip("\ufeff")                       # the engine drops a byte-order mark at the start of every line
    k, sep, v = t.partition(":")
    if not sep or not KEY.fullmatch(k):
        return None
    return re.sub(r"[\s_\-]+", "", k.lower()), v.strip()


def split_msp(text: str):
    """The records of an MSP file as the engine splits them: a blank line ends a record and a `Name:` line starts one when the record already has a
    name or peaks (keys compared as the engine does, so `Na_me:` counts too)."""
    cur: list[str] = []
    named = in_peaks = False
    for line in text.split("\n"):
        kv = key_value(line)
        if not line.strip():
            if cur:
                yield "\n".join(cur)
            cur, named, in_peaks = [], False, False
            continue
        if kv and kv[0] == "name" and cur and (named or in_peaks):
            yield "\n".join(cur)
            cur, named, in_peaks = [], False, False
        cur.append(line)
        if kv and kv[0] == "name":
            named = True
        elif kv and kv[0] == "numpeaks":
            in_peaks = True
    if cur:
        yield "\n".join(cur)


def header(rec: str) -> dict[str, str]:
    """The `Key: value` lines before the peaks, keys as the engine reads them (`Retention_index` -> `retentionindex`); the first line of a key counts."""
    out: dict[str, str] = {}
    for line in rec.splitlines():
        kv = key_value(line)
        if kv and kv[0] == "numpeaks":
            break
        if kv:
            out.setdefault(kv[0], kv[1])
    return out


def number(v: str | None) -> float:
    """The first number of a value as the engine reads it (a decimal comma too), else 0."""
    m = NUMBER.search(v or "")
    return float(m.group(0).replace(",", ".")) if m else 0.0


def has_peaks(rec: str) -> bool:
    """True when a line after `Num Peaks` gives a usable peak: the first two numbers of a `;` segment, both finite and positive (what the engine keeps)."""
    lines = rec.splitlines()
    for i, line in enumerate(lines):
        kv = key_value(line)
        if kv and kv[0] == "numpeaks":
            for rest in lines[i + 1:]:
                for seg in rest.split(";"):
                    nums = [float(x.replace(",", ".")) for x in NUMBER.findall(seg)[:2]]
                    if len(nums) == 2 and all(n > 0 for n in nums):
                        return True
            return False
    return False


def first_present(h: dict[str, str], keys: tuple[str, ...]) -> str | None:
    """The value of the first of `keys` the record has, as the engine does (a later alias never takes over from an earlier one)."""
    return next((h[k] for k in keys if k in h), None)


def names_ei(ion: str) -> bool:
    """The lower-case ionization text names electron ionization: the word EI by itself (`EI`, `EI-B`, `EI+`, `GC-EI`), as `parse/ei.rs` reads it."""
    return "electron" in ion or "ei" in re.split(r"[^a-z0-9]+", ion)


def commented(h: dict[str, str], key: str) -> str:
    """The value MoNA states as `"key=value"` inside `Comments`, as `rec::commented` reads it, else ""."""
    _, found, rest = h.get("comments", "").partition(f'"{key}=')
    return rest.split('"')[0] if found else ""


def says_ei(h: dict[str, str]) -> bool:
    """The record names electron ionization, as `parse/ei.rs`: its ionization or spectrum type, else, with no ionization field, `ionization=` in the comments."""
    if names_ei((first_present(h, ION_KEYS) or "").strip().lower()):
        return True
    if any(k in h for k in ION_KEYS if k != "spectrumtype"):
        return False
    said = commented(h, "ionization").lower()                       # «electron capture» is another source
    return "electron impact" in said or "electron ioni" in said or "ei" in re.split(r"[^a-z0-9]+", said)


def is_ei(h: dict[str, str]) -> bool:
    """The engine reads a record without precursor as GC-EI only when it says EI or its retention index is plausible (0 < RI < 20000)."""
    return says_ei(h) or 0 < number(first_present(h, RI_KEYS)) < 20000


def full_ei_scan(h: dict[str, str]) -> bool:
    """An EI record whose stated precursor the engine drops: a full scan (`Spectrum_type: MS1`, `MSLEVEL: 1`), or no MS level and `[M]+` as precursor."""
    if not says_ei(h):
        return False
    kind = h.get("spectrumtype", "").strip().lower()
    if "ms" in kind:
        return kind in ("ms", "ms1")
    level = h.get("mslevel", "").strip().lower().removeprefix("ms")
    if level not in ("", "n/a", "na", "null", "none", "unknown", "0"):
        return level == "1"
    adduct = first_present(h, ADDUCT_KEYS) or ""
    return "+" in adduct and "".join(c for c in adduct if c.isascii() and c.isalnum()) == "M"


def has_precursor(h: dict[str, str]) -> bool:
    """A precursor stated in one of its fields or, as MoNA does, only as `pepmass=` in the comments."""
    return any(number(h.get(k)) > 0 for k in PRECURSOR_KEYS) or number(commented(h, "pepmass")) > 0


def affirmative(text: str | None) -> bool:
    """True when the licence text is a bare grant: CC0, CC BY, CC BY-SA or public domain, with a version, «International» or «licence» at most, and a
    parenthesised credit or a link. Anything else («pending», «Not public domain», «CC BY, non-commercial») is not a grant."""
    if any(DENIAL.search(g) for g in re.findall(r"\(([^)]*)\)", text or "")):        # a credit may be in brackets, a restriction may not
        return False
    t = re.sub(r"\([^)]*\)|https?://\S+", " ", text or "")
    return bool(GRANT.fullmatch(re.sub(r"[^a-z0-9]+", " ", t.lower()).strip()))


def polarity(h: dict[str, str]) -> int:
    """+1, -1 or 0 (unknown) exactly as the engine's `pol_from`: the first letter of the mode field, else an adduct ending in `]+` or `]-` (a count
    allowed), else the first sign in the charge."""
    mode = (first_present(h, MODE_KEYS) or "").strip()
    if mode.startswith(("p", "P")):
        return 1
    if mode.startswith(("n", "N")):
        return -1
    adduct = (first_present(h, ADDUCT_KEYS) or "").rstrip()
    if adduct[-1:] in ("+", "-") and adduct[:-1].rstrip("0123456789").endswith("]"):
        return 1 if adduct[-1] == "+" else -1
    sign = next((c for c in first_present(h, ("charge",)) or "" if c in "+-"), "")
    return {"+": 1, "-": -1}.get(sign, 0)


def licence_verdict(rec: str) -> tuple[str, str | None, str | None]:
    """(reason it stays out or `keep`, licence class, the licence text to copy): every text the record names must be a clear grant of the same free class."""
    values = licence_values(rec)
    if not values:
        return "licence none", "none", None
    classes = [classify(v) for v in values]
    bad = next((c for c in classes if c not in FREE), None)
    if bad:
        return "licence " + bad.split(":")[0], bad, None
    if len(set(classes)) > 1:
        return "licence conflict", None, None
    if not all(affirmative(v) for v in values):
        return "licence not a clear grant", classes[0], None
    return "keep", classes[0], values[0]


def verdict(rec: str) -> tuple[str, str | None, str | None]:
    """(`keep` or the reason the record stays out, licence class, licence text) for one record."""
    why, lic, text = licence_verdict(rec)
    if why != "keep":
        return why, lic, text
    h = header(rec)
    if has_precursor(h) and not full_ei_scan(h):
        return "has a precursor", lic, text
    pol = polarity(h)
    if pol != 1:
        return ("negative mode" if pol < 0 else "no polarity"), lic, text
    if not is_ei(h):
        return "not EI", lic, text
    return ("keep" if has_peaks(rec) else "no peaks"), lic, text


def lc_verdict(rec: str) -> tuple[str, str | None, str | None]:
    """Like `verdict`, for an LC-MS/MS record (package `mona-lc`): the same licence gate, then a precursor, a known polarity, no EI and peaks."""
    why, lic, text = licence_verdict(rec)
    if why != "keep":
        return why, lic, text
    h = header(rec)
    if not has_precursor(h):
        return "no precursor", lic, text
    if polarity(h) == 0:
        return "no polarity", lic, text
    if says_ei(h):
        return "EI", lic, text
    return ("keep" if has_peaks(rec) else "no peaks"), lic, text


def with_licence(rec: str, text: str) -> str:
    """The record, with a `LICENSE:` line carrying the licence text it names when it had none of its own (MoNA: only in the comments)."""
    if licence_lines(rec):
        return rec
    lines = rec.splitlines()
    for i, line in enumerate(lines):
        kv = key_value(line)
        if kv and kv[0] == "numpeaks":
            return "\n".join(lines[:i] + [f"LICENSE: {text}"] + lines[i:])
    return rec


def decode(raw: bytes) -> str:
    """UTF-8, else Windows-1252 line by line (old MSP exports write one-byte accents)."""
    out = []
    for line in raw.splitlines():
        try:
            out.append(line.decode("utf-8"))
        except UnicodeDecodeError:
            out.append(line.decode("cp1252", "replace"))
    return "\n".join(out) + "\n"


def texts(path: Path):
    """The MSP texts of a download: the file itself or every `.msp`/`.txt` inside a zip."""
    data = path.read_bytes()
    if data[:2] == b"PK":
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            for info in z.infolist():
                if not info.is_dir() and info.filename.lower().endswith((".msp", ".txt")):
                    yield decode(z.read(info))
    else:
        yield decode(data)


def filter_file(src: Path, out, counts: dict, judge=None) -> int:
    """Writes the kept records of `src` to `out`; `counts` gets the kept licences and the reasons for the others. Returns how many were kept."""
    n = 0
    for text in texts(src):
        for rec in split_msp(text):
            why, lic, text = (judge or verdict)(rec)
            if why != "keep":
                counts["left_out"][why] = counts["left_out"].get(why, 0) + 1
                if why == "licence not a clear grant":                       # the texts, so a spelling that should count can be seen in the CI log
                    t = licence_values(rec)[0][:60]
                    counts["unclear"][t] = counts["unclear"].get(t, 0) + 1
                continue
            out.write(with_licence(rec.strip("\n"), text) + "\n\n")
            counts["licences"][lic] = counts["licences"].get(lic, 0) + 1
            n += 1
    return n


def pin() -> str:
    return hashlib.sha256(" ".join([MSDIAL_URL, MSDIAL_MD5, MONA_URL, *FREE, RULES]).encode()).hexdigest()[:20]


def _one(pid: str, name: str, todo: list[tuple[str, str | None, str | None, Path | None]], cache: Path, fetch, judge=None) -> dict:
    out_name = f"{pid}.msp"
    counts: dict = {"licences": {}, "left_out": {}, "unclear": {}}
    files = []
    with open(cache / out_name, "w", encoding="utf-8", newline="\n") as out:
        for fname, url, md5, path in todo:
            tmp = cache / ("download-" + fname.replace("/", "_"))
            if path is None:
                print(f"downloading {fname}")
                sha = fetch(url, tmp, md5)
                path = tmp
            else:
                sha = hashlib.sha256(path.read_bytes()).hexdigest()
            files.append({"file": fname, "sha256": sha, "kept": filter_file(path, out, counts, judge)})
            if path == tmp:
                tmp.unlink()
    kept = sum(f["kept"] for f in files)
    print(f"{name}: {kept} records kept {counts['licences']}; left out {counts['left_out']}")
    if counts["unclear"]:
        print("  licence texts that are not a clear grant: " + "; ".join(f"{t!r} x{n}" for t, n in sorted(counts["unclear"].items(), key=lambda kv: -kv[1])[:8]))
    return {"file": out_name, "records": kept, "licence": "CC-BY-SA-4.0", "sources": files, "licences": counts["licences"], "left_out": counts["left_out"], "unclear": dict(sorted(counts["unclear"].items(), key=lambda kv: -kv[1])[:8])}


def prepare(cache: Path, fetch, local: dict | None = None) -> dict:
    """The kept GC-EI records of MS-DIAL (`msdial-ei`) and MoNA (`mona-ei`) as MSP files in `cache`, and their provenance by package id.
    Reused when the cache holds a finished build of the same pin. `local` ({"msdial": [paths], "mona": [paths]}) replaces the download in tests.
    A source that cannot be read only warns: the package is built from the other sources."""
    cache.mkdir(parents=True, exist_ok=True)
    prov_path, mark = cache / "provenance-ei.json", cache / "complete-ei"
    if local is None and prov_path.is_file() and mark.is_file() and mark.read_text(encoding="utf-8").strip() == pin():
        return json.loads(prov_path.read_text(encoding="utf-8"))
    mark.unlink(missing_ok=True)
    sources = (
        ("msdial-ei", "MS-DIAL GC-EI", [(MSDIAL_FILE, MSDIAL_URL, MSDIAL_MD5, None)] if local is None else [(p.name, None, None, p) for p in local.get("msdial", [])]),
        ("mona-ei", "MoNA GC-MS", [("mona-gcms.zip", MONA_URL, None, None)] if local is None else [(p.name, None, None, p) for p in local.get("mona", [])]),
    )
    packages, ok = {}, True
    for pid, name, todo in sources:
        if not todo:
            continue
        try:
            packages[pid] = _one(pid, name, todo, cache, fetch)
        except (ConnectionError, OSError, ValueError, zipfile.BadZipFile, SystemExit) as e:    # SystemExit: a checksum that does not match
            ok = False
            print(f"::warning::{pid} not built: {e}")
    prov_path.write_text(json.dumps(packages, indent=1) + "\n", encoding="utf-8")
    if ok and local is None:
        mark.write_text(pin() + "\n", encoding="utf-8")
    return packages


def pin_lc() -> str:
    return hashlib.sha256(" ".join([*(u for _, u in MONA_LC_URLS), *FREE, RULES, "lc"]).encode()).hexdigest()[:20]


def prepare_lc(cache: Path, fetch, local: list[Path] | None = None) -> dict:
    """The kept LC-MS/MS records of MoNA (`mona-lc`, issue #5283 LIB-LC-MONA) as one MSP file in `cache`, with the same licence gate as the GC-EI records.
    Own provenance file and cache mark (`complete-lc`): a rule change for GC-EI never downloads these 670 MB again. A source that cannot be read only warns."""
    cache.mkdir(parents=True, exist_ok=True)
    prov_path, mark = cache / "provenance-lc.json", cache / "complete-lc"
    if local is None and prov_path.is_file() and mark.is_file() and mark.read_text(encoding="utf-8").strip() == pin_lc():
        return json.loads(prov_path.read_text(encoding="utf-8"))
    mark.unlink(missing_ok=True)
    todo = [(f, u, None, None) for f, u in MONA_LC_URLS] if local is None else [(p.name, None, None, p) for p in local]
    packages: dict = {}
    try:
        packages["mona-lc"] = _one("mona-lc", "MoNA LC-MS/MS", todo, cache, fetch, lc_verdict) if todo else None
    except (ConnectionError, OSError, ValueError, zipfile.BadZipFile, SystemExit) as e:
        print(f"::warning::mona-lc not built: {e}")
        packages = {}
    packages = {k: v for k, v in packages.items() if v}
    prov_path.write_text(json.dumps(packages, indent=1) + "\n", encoding="utf-8")
    if packages and local is None:
        mark.write_text(pin_lc() + "\n", encoding="utf-8")
    return packages


def build_lc(p: dict | None, cache: Path | None, builder, completer, work: Path, version: str, out_dir: Path, transport: bool, libs: list[dict]) -> None:
    """The LC-MS/MS records of MoNA as one optional package of both polarities, added to `libs`; never in the default pick."""
    if not p or not p["records"]:
        return
    import librerie_extra as extra
    import librerie_pacchetti as lp                      # it imports this module: only here, not at the start
    print(f"mzLab MoNA LC-MS/MS: {p['records']} records")
    part = {"source": "MoNA", "records": p["records"], "attribution": extra.MONA_LC_ATTRIBUTION}
    slim, full, rep = lp.build_package(builder, completer, [(cache / p["file"], None)], work, "mzlab-mona")
    part["kept"] = rep["inputs"][0]["kept"]
    digest = hashlib.sha256(" ".join([pin_lc(), lp.sha256_file(cache / p["file"])]).encode()).hexdigest()[:8]
    libs.append(lp.merged_entry("mzlab-mona", "mzLab MoNA LC-MS/MS", 0, f"{version}+{digest}", [part], slim, full, rep, out_dir))
    if transport:
        lp.wire.attach(libs[-1], slim, work, out_dir, lp.example, lp.split, lp.sha256_file)
    for f in (slim, full):
        f.unlink()

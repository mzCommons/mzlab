"""MSnLib and GNPS packages of the site, next to MassBank (tools/librerie_pacchetti.py calls this; never committed, built in the Pages CI).

Only spectra whose licence allows adapting and sharing go in, each package with its LICENSE.txt (source, version, licence, what mzLab changed):
- MSnLib (Zenodo record below, CC BY 4.0 for the whole record): the `*_ms2.mgf` files, only the spectra merged over all energies
  (`SPECTYPE=ALL_ENERGIES`, one per compound ion); optional energy packages are kept separate from this default.
- GNPS: the libraries deposited directly in GNPS (CC0 by default, https://ccms-ucsd.github.io/GNPSDocumentation/spectrumcuration);
  the third-party imports (MassBank, MoNA, HMDB, ...) are never fetched. MS2 only, library quality 1-3 (gold, silver, bronze).
Each kept record gets a `LICENSE=` line when it has none, so the licence travels with every spectrum. A record whose own LICENSE/LICENCE
terms differ from the package licence (other, empty, unknown or conflicting values, either spelling) is refused and counted as `refused_terms`. Repeats are merged by the Rust builder
(`--dedup`). The filtered files are kept in a cache folder with `provenance.json` (file names, checksums, counts), so CI downloads once.
The counts follow one chain per source and per file: `raw` records read = `kept` + `skipped` (`skipped_polarity` + `skipped_filter`) + `refused_terms`;
repeats left out and the final count of each package come later from the Rust builder (`repeats_left_out`, `spectra` in the catalog).
"""
from __future__ import annotations

import hashlib
import json
import re
import time
import urllib.request
from pathlib import Path

import librerie_ei as ei

MSNLIB_RECORD = "21105617"
MSNLIB_VERSION = "v8"
MSNLIB_API = f"https://zenodo.org/api/records/{MSNLIB_RECORD}"
MSNLIB_DOI = f"10.5281/zenodo.{MSNLIB_RECORD}"
MSNLIB_FILE = re.compile(r"_(pos|neg)_ms2\.mgf$")
MSNLIB_KEEP_TYPE = "ALL_ENERGIES"
GNPS_BASE = "https://external.gnps2.org/gnpslibrary/"
GNPS_LIBRARIES = ("GNPS-LIBRARY", "GNPS-NIH-NATURALPRODUCTSLIBRARY")
GNPS_QUALITY = ("1", "2", "3")

MSNLIB_ATTRIBUTION = (f"Spectra from MSnLib (Brungs C. et al., Nature Methods 2025; Zenodo doi:{MSNLIB_DOI}, {MSNLIB_VERSION}), licence CC BY 4.0. "
                      "Changed by mzLab: only the MS2 spectra merged over all energies, converted to .mzlib, repeats merged.")
GNPS_ATTRIBUTION = ("Spectra deposited in the GNPS libraries " + ", ".join(GNPS_LIBRARIES) + " (https://external.gnps2.org/gnpslibrary), "
                    "CC0 1.0. Changed by mzLab: MS2 with library quality 1-3, converted to .mzlib, repeats merged. Please cite GNPS "
                    "(Wang M. et al., Nature Biotechnology 2016) and the contributor of each spectrum.")

MSDIAL_ATTRIBUTION = ("GC-EI spectra from the MS-DIAL public GC-MS library VS3 (Zenodo doi:10.5281/zenodo.10951913), only the records that carry their own "
                      "CC BY-SA licence; the contributor of each spectrum is named in its record. Changed by mzLab: converted to .mzlib, repeats merged. "
                      "Please cite MS-DIAL (Tsugawa H. et al., Nature Methods 2015).")
MONA_ATTRIBUTION = ("GC-EI spectra from MassBank of North America (https://mona.fiehnlab.ucdavis.edu), only the records that carry their own CC0, CC BY or "
                    "CC BY-SA licence; the contributor of each spectrum is named in its record. Changed by mzLab: converted to .mzlib, repeats merged.")
MONA_LC_ATTRIBUTION = ("LC-MS/MS spectra from MassBank of North America (https://mona.fiehnlab.ucdavis.edu), only the records that carry their own CC0, CC BY or "
                       "CC BY-SA licence; the contributor of each spectrum is named in its record. Changed by mzLab: converted to .mzlib, repeats merged.")

LICENSE_TEXT = """{name}

Source: {source}
Version: {version}
Licence: {licence} ({licence_url})
Spectra: {spectra}

{attribution}

This package was converted and merged by mzLab (https://github.com/mzCommons/mzlab, doi:10.5281/zenodo.24946752) from the source above.
The original records, authors and accessions stay with the source; each spectrum keeps its accession and licence in its metadata.
"""
LICENCE_NAMES = {"CC0-1.0": "CC0 1.0", "CC-BY-4.0": "CC BY 4.0", "CC-BY-SA-4.0": "CC BY-SA 4.0"}
LICENCE_URLS = {"CC0-1.0": "https://creativecommons.org/publicdomain/zero/1.0/", "CC-BY-4.0": "https://creativecommons.org/licenses/by/4.0/",
                "CC-BY-SA-4.0": "https://creativecommons.org/licenses/by-sa/4.0/"}


# Terms a record may carry for each package, after `licence_token`; anything else (another licence, an empty or unknown value) is refused.
ACCEPTED_TERMS = {"CC-BY-4.0": {"CCBY40"}, "CC0-1.0": {"CC0", "CC010"}}
# part of the cache pin: a change of the licence rule rebuilds the filtered files too
LICENCE_RULE = "record-terms-fail-closed-2"
# part of the cache pin: a change of how lines are decoded makes the filtered MGF files stale
DECODING = "utf-8-then-cp1252"


def decode_line(raw: bytes) -> str:
    """A line as UTF-8, or else as Windows-1252: old GNPS exports write «²» as one byte, which «replace» would turn into U+FFFD."""
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("cp1252", "replace")


def records(lines):
    """MGF records as lists of lines (BEGIN IONS ... END IONS), whatever comes between them is skipped."""
    rec = None
    for line in lines:
        s = line.rstrip("\r\n")
        if s.strip().upper() == "BEGIN IONS":
            rec = [s]
        elif rec is not None:
            rec.append(s)
            if s.strip().upper() == "END IONS":
                yield rec
                rec = None


def fields(rec: list[str]) -> dict:
    out = {}
    for s in rec[1:-1]:
        if "=" in s and not s[:1].isdigit():
            k, v = s.split("=", 1)
            out.setdefault(k.strip().upper(), v.strip())
    return out


def has_peaks(rec: list[str]) -> bool:
    return any(s[:1].isdigit() for s in rec[1:-1])


def precursor(f: dict) -> float:
    try:
        return float((f.get("PEPMASS") or f.get("PRECURSOR_MZ") or "0").split()[0])
    except ValueError:
        return 0.0


def polarity(f: dict) -> str | None:
    v = (f.get("IONMODE") or f.get("POLARITY") or "").strip().lower()
    if v.startswith("pos") or v == "+":
        return "pos"
    if v.startswith("neg") or v == "-":
        return "neg"
    ch = f.get("CHARGE", "").strip()
    return "pos" if ch.endswith("+") else "neg" if ch.endswith("-") else None


def ms2(f: dict) -> bool:
    return f.get("MSLEVEL", "2").strip() in ("2", "")


def keep_msnlib(f: dict, rec: list[str]) -> bool:
    return ms2(f) and f.get("SPECTYPE", "").upper() == MSNLIB_KEEP_TYPE and precursor(f) > 0 and has_peaks(rec)


def keep_gnps(f: dict, rec: list[str]) -> bool:
    return ms2(f) and f.get("LIBRARYQUALITY", "").strip() in GNPS_QUALITY and precursor(f) > 0 and has_peaks(rec) and polarity(f) is not None


def licence_token(v: str) -> str:
    """A licence value without case, spaces, hyphens, underscores and dots, so «CC BY 4.0» and «cc-by-4.0» compare equal.
    Any other character («?», a qualifier in another script) makes the value unknown: "" , which no package accepts."""
    if re.search(r"[^A-Za-z0-9\s._-]", v):
        return ""
    return re.sub(r"[^A-Z0-9]", "", v.upper())


def record_terms(rec: list[str]) -> list[str]:
    """Every value of a licence line of the record: the key is LICENSE or LICENCE in any case, with spaces, hyphens or underscores inside it."""
    out = []
    for s in rec[1:-1]:
        k, eq, v = s.partition("=")
        if eq and re.sub(r"[\s_-]", "", k).upper() in ("LICENSE", "LICENCE"):
            out.append(v.strip())
    return out


def has_plain_line(rec: list[str]) -> bool:
    """True when the record has a line the Rust parser reads as the licence: the key LICENSE (any case, padded only with spaces, never a tab)."""
    return any("=" in s and s.partition("=")[0].strip(" ").upper() == "LICENSE" for s in rec[1:-1])


def terms_ok(rec: list[str], licence: str) -> bool:
    """True when the record carries no terms (the documented default of the package then applies) or only terms equal to that default.
    Conflicting, empty, unknown or other values fail closed."""
    terms = record_terms(rec)
    return all(licence_token(t) in ACCEPTED_TERMS[licence] for t in terms)


def clean_value(v: str | None) -> str:
    """A field value, or "" for the placeholders sources write when they know nothing («N/A», «NA», «null», «InChI=N/A»)."""
    s = (v or "").strip()
    return "" if s.upper().replace("INCHI=", "") in ("", "N/A", "NA", "NULL", "NONE", "UNKNOWN", "0") else s


KEY_FIELDS = ("INCHIKEY", "INCHI_KEY", "INCHIKEYSMILES")     # the spellings the Rust reader accepts for a key
SMILES_FIELDS = ("SMILES", "ISOMERICSMILES")


def smiles_of(f: dict) -> str:
    return next((v for name in SMILES_FIELDS if (v := clean_value(f.get(name)))), "")


def key_of(f: dict) -> str:
    """The InChIKey a record gives itself; a record with only an InChI gets its key from the Rust reader (`mzlab_lib::inchikey`)."""
    return next((k for name in KEY_FIELDS if (k := clean_value(f.get(name)))), "")


def write(out, rec: list[str], licence: str) -> None:
    body = rec[:-1]
    if not has_plain_line(rec):                        # also for an accepted spelling the Rust reader would not see: the default line carries it
        body = body + [f"LICENSE={licence}"]
    out.write("\n".join(body + [rec[-1]]) + "\n\n")


def filter_file(src: Path, outs: dict, keep, licence: str, pol: str | None, counts: dict, energy=None) -> int:
    """Appends the kept records of `src` to `outs[pol]` (polarity of the file name, else of the record); returns how many were kept."""
    n = 0
    with open(src, "rb") as fh:
        for rec in records(decode_line(one) for raw in fh for one in raw.splitlines()):   # LF, CRLF and CR-only files
            f = fields(rec)
            counts["raw"] = counts.get("raw", 0) + 1
            p = pol or polarity(f)
            if p not in outs:                              # polarity neither positive nor negative
                counts["skipped"] = counts.get("skipped", 0) + 1
                counts["skipped_polarity"] = counts.get("skipped_polarity", 0) + 1
                continue
            if not keep(f, rec):                           # not MS2, other spectrum type or quality, no precursor, no peaks
                counts["skipped"] = counts.get("skipped", 0) + 1
                if energy is not None:
                    energy.collect(p, f, rec)
                counts["skipped_filter"] = counts.get("skipped_filter", 0) + 1
                continue
            if not terms_ok(rec, licence):                 # counted apart from the technical filter and from repeats
                counts["refused_terms"] = counts.get("refused_terms", 0) + 1
                continue
            write(outs[p], rec, licence)
            counts[p] = counts.get(p, 0) + 1
            counts["with_key"] = counts.get("with_key", 0) + bool(key_of(f))
            counts["with_inchi"] = counts.get("with_inchi", 0) + bool(clean_value(f.get("INCHI")))
            counts["with_smiles"] = counts.get("with_smiles", 0) + bool(smiles_of(f))
            seen = counts.setdefault("fields", {})
            for name in f:
                seen[name] = seen.get(name, 0) + 1
            n += 1
    return n


def _download(url: str, dest: Path) -> None:
    """One download with 4 network tries; ConnectionError when all fail."""
    last = None
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "mzlab-ci"})
            with urllib.request.urlopen(req, timeout=300) as r, open(dest, "wb") as f:
                while b := r.read(1 << 20):
                    f.write(b)
            return
        except Exception as e:                         # network: retried, then reported as «not available»
            last = e
            time.sleep(2 ** attempt * 3)
    raise ConnectionError(str(last))


def fetch(url: str, dest: Path, md5: str | None = None, tries: int = 3) -> str:
    """Downloads `url` (4 network tries each); checks the MD5 Zenodo states when given and downloads again, up to `tries` times, when it differs
    (a corrupted transfer); a file that stays wrong stops the build. Returns the SHA-256."""
    for n in range(1, tries + 1):
        _download(url, dest)
        h, m = hashlib.sha256(), hashlib.md5()
        with open(dest, "rb") as f:
            for b in iter(lambda: f.read(1 << 20), b""):
                h.update(b)
                m.update(b)
        if not md5 or m.hexdigest() == md5:
            return h.hexdigest()
        print(f"::warning::{dest.name}: MD5 {m.hexdigest()} is not the {md5} stated by Zenodo (try {n} of {tries})")
        dest.unlink(missing_ok=True)
        time.sleep(5 * n)
    raise SystemExit(f"{dest.name}: MD5 is not the {md5} stated by Zenodo after {tries} downloads: build stopped")


def msnlib_files() -> list[tuple[str, str, str | None]]:
    """(name, url, md5) of the MS2 MGF files of the pinned Zenodo record."""
    req = urllib.request.Request(MSNLIB_API, headers={"User-Agent": "mzlab-ci", "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        rec = json.load(r)
    out = []
    for f in rec.get("files", []):
        name = f.get("key") or f.get("filename") or ""
        if MSNLIB_FILE.search(name):
            ck = str(f.get("checksum", ""))
            url = (f.get("links") or {}).get("self") or f"{MSNLIB_API}/files/{name}/content"
            out.append((name, url, ck[4:] if ck.startswith("md5:") else None))
    return sorted(out)


def prepare(cache: Path, sources: dict | None = None, *, expanded=False) -> dict:
    """Filtered MGF per package in `cache` (`<id>.mgf`) and `provenance.json`; reused when already there.
    `sources` replaces the download in tests: {"msnlib": [paths], "gnps": [paths]}."""
    cache.mkdir(parents=True, exist_ok=True)
    from librerie_ampliate import PROFILE
    profile = PROFILE if expanded else None
    prov_path = cache / "provenance.json"
    if prov_path.is_file() and sources is None:
        prov = json.loads(prov_path.read_text(encoding="utf-8"))
        if (prov.get("pin") == pin() and prov.get("profile") == profile and (cache / "complete").is_file()
                and all((cache / p["file"]).is_file() for p in prov["packages"].values())):
            for kind, info in prov.get("fields", {}).items():       # the summary of the run that built the cache
                print(f"{kind} (cached): {info.get('kept', 0)} records kept; with an InChIKey {info.get('with_key', 0)}, an InChI {info.get('with_inchi', 0)}, a SMILES {info.get('with_smiles', 0)}; fields: {', '.join(info.get('fields', {}))}")
            return prov
    (cache / "complete").unlink(missing_ok=True)
    prov = {"pin": pin(), "packages": {}}
    if expanded:
        prov["profile"] = profile
    ok = True
    for kind in ("msnlib", "gnps"):
        try:
            pk, info = _prepare_one(kind, cache, None if sources is None else sources.get(kind, []), expanded=expanded)
            prov["packages"].update(pk)
            prov.setdefault("fields", {})[kind] = info
        except (ConnectionError, OSError, ValueError) as e:
            ok = False
            print(f"::warning::{kind} packages not built: the download failed ({e})")
    prov_path.write_text(json.dumps(prov, indent=1) + "\n", encoding="utf-8")
    if ok:                                             # the CI caches the folder only with this mark: a failed download is retried next time
        (cache / "complete").write_text(pin() + "\n", encoding="utf-8")
    return prov


def _prepare_one(kind: str, cache: Path, local: list[Path] | None, *, expanded=False) -> tuple[dict, dict]:
    from librerie_ampliate import EnergyFiles
    energy = EnergyFiles(cache) if expanded and kind == "msnlib" else None
    licence = "CC-BY-4.0" if kind == "msnlib" else "CC0-1.0"
    keep = keep_msnlib if kind == "msnlib" else keep_gnps
    outs = {p: open(cache / f"{kind}-{p}.mgf", "w", encoding="utf-8", newline="\n") for p in ("pos", "neg")}
    counts: dict = {}
    files = []
    try:
        if local is not None:
            todo = [(p.name, None, None, p) for p in local]
        elif kind == "msnlib":
            todo = [(n, u, m, None) for n, u, m in msnlib_files()]
        else:
            todo = [(f"{g}.mgf", GNPS_BASE + f"{g}.mgf", None, None) for g in GNPS_LIBRARIES]
        for name, url, md5, path in todo:
            tmp = cache / ("download-" + name)
            if path is None:
                print(f"downloading {name}")
                sha = fetch(url, tmp, md5)
                path = tmp
            else:
                sha = hashlib.sha256(path.read_bytes()).hexdigest()
            m = MSNLIB_FILE.search(name) if kind == "msnlib" else None
            before = dict(counts)
            n = filter_file(path, outs, keep, licence, m.group(1) if m else None, counts, energy)
            files.append({"file": name, "sha256": sha, "kept": n, **{k: counts.get(k, 0) - before.get(k, 0) for k in COUNT_KEYS}})
            if path == tmp:
                tmp.unlink()
    finally:
        if energy is not None:
            energy.close()
        for f in outs.values():
            f.close()
    out = {}
    for p in ("pos", "neg"):
        out[f"{kind}-{p}"] = {"file": f"{kind}-{p}.mgf", "records": counts.get(p, 0), "licence": licence, "sources": files, "skipped": counts.get("skipped", 0),
                                  "refused_terms": counts.get("refused_terms", 0)}
    kept = counts.get("pos", 0) + counts.get("neg", 0)
    top = dict(sorted(counts.get("fields", {}).items(), key=lambda kv: -kv[1])[:40])
    if counts.get("refused_terms"):
        print(f"::warning::{kind}: {counts['refused_terms']} records refused for their own licence terms (not {licence})")
    chain = {k: counts.get(k, 0) for k in COUNT_KEYS}
    print(f"{kind}: {chain['raw']} records read = {kept} kept + {chain['skipped_polarity']} without a polarity + {chain['skipped_filter']} filtered out + {chain['refused_terms']} refused for their terms")
    print(f"{kind}: {kept} records kept; with an InChIKey {counts.get('with_key', 0)}, an InChI {counts.get('with_inchi', 0)}, a SMILES {counts.get('with_smiles', 0)}; fields: {', '.join(top)}")
    if kept and not (counts.get("with_key", 0) or counts.get("with_inchi", 0)):
        print(f"::warning::{kind}: no record gives an InChIKey or an InChI, so the library cannot be grouped by compound; check the field names above")
    info = {**chain, "kept": kept, "with_key": counts.get("with_key", 0), "with_inchi": counts.get("with_inchi", 0), "with_smiles": counts.get("with_smiles", 0), "fields": top}
    if energy is not None:
        out.update(energy.entries(files))
        info["energy_records"] = dict(energy.counts)
        info["energy_rejected"] = dict(energy.rejected)
    return out, info


COUNT_KEYS = ("raw", "skipped", "skipped_polarity", "skipped_filter", "refused_terms")
CACHE_SCHEMA = "fields-v3"                         # bump when the saved summary changes: an older cache lacks the field statistics and the read-to-kept counts


def pin() -> str:
    # not ei.pin(): GC-EI has its own mark, and a change there must not refetch MSnLib (1.2 GB)
    return hashlib.sha256(" ".join([MSNLIB_RECORD, MSNLIB_KEEP_TYPE, *GNPS_LIBRARIES, *GNPS_QUALITY, DECODING, LICENCE_RULE, CACHE_SCHEMA]).encode()).hexdigest()[:20]


PACKAGES = (
    ("msnlib-pos", "MSnLib · ESI+ · MS2 (all energies)", 1, "msnlib", MSNLIB_VERSION, "MSnLib", f"https://doi.org/{MSNLIB_DOI}", "CC-BY-4.0", MSNLIB_ATTRIBUTION),
    ("msnlib-neg", "MSnLib · ESI− · MS2 (all energies)", -1, "msnlib", MSNLIB_VERSION, "MSnLib", f"https://doi.org/{MSNLIB_DOI}", "CC-BY-4.0", MSNLIB_ATTRIBUTION),
    ("gnps-pos", "GNPS · ESI+ · MS2 (CC0)", 1, "gnps", "", "GNPS", "https://external.gnps2.org/gnpslibrary", "CC0-1.0", GNPS_ATTRIBUTION),
    ("gnps-neg", "GNPS · ESI− · MS2 (CC0)", -1, "gnps", "", "GNPS", "https://external.gnps2.org/gnpslibrary", "CC0-1.0", GNPS_ATTRIBUTION),
    ("msdial-ei", "MS-DIAL · GC-EI (Kovats RI)", 1, "msdial", "VS3", "MS-DIAL public GC-MS library", "https://doi.org/10.5281/zenodo.10951913", "CC-BY-SA-4.0", MSDIAL_ATTRIBUTION),
    ("mona-ei", "MoNA · GC-MS (EI)", 1, "mona", "", "MoNA", "https://mona.fiehnlab.ucdavis.edu/downloads", "CC-BY-SA-4.0", MONA_ATTRIBUTION),
)


def license_file(dest: Path, name: str, source: str, version: str, licence: str, spectra: int, attribution: str) -> None:
    dest.write_text(LICENSE_TEXT.format(name=name, source=source, version=version or "see sources", licence=licence,
                                        licence_url=LICENCE_URLS.get(licence, licence), spectra=spectra, attribution=attribution), encoding="utf-8")

"""Builds the public spectral-library packages of the site (never committed): the CI of Pages runs this after build_site.py.

    python tools/librerie_pacchetti.py --out site/static/librerie            # downloads the pinned MassBank release (Zenodo)
    python tools/librerie_pacchetti.py --out DIR --zip MassBank.zip          # an already downloaded copy (tests, local use)
    python tools/librerie_pacchetti.py --check-catalog                       # schema of tools/librerie_catalogo.json (exit 1 on any problem)

1. The MassBank-data release below is downloaded and its SHA-256 is checked (a different file stops the build).
2. Only the ESI-MS2 records whose licence is CC0, CC BY, CC BY-SA or the German "Data licence Germany - attribution - Version 2.0" (BfG records; it asks for the
   provider, the licence name and link, the record link and a note that the data were changed) are kept (never NC, never GNPS / MoNA / HMDB / NIST:
   those only come from the user). The 61 records of the lab standards (tests/golden/librerie/massbank_unito, CC BY) are a package of their own.
3. One package per polarity ("mzLab ESI+", "mzLab ESI−", ids `mzlab-pos` and `mzlab-neg`) holds the lab standards, MassBank, MSnLib and GNPS (GNPS cut to its
   30 highest peaks per spectrum; its records with only a SMILES get their InChIKey from tools/library_smiles_keys.py). The Rust builder (crates/mzlab-lib, example `build`) leaves out repeats (same compound and spectrum, then near-repeats of one
   compound and precursor) and writes a SLIM file: no Flash index (two thirds of the old bytes). The reader adds the index after the download
   (`complete_index`, example `complete`); the catalog gives the size and SHA-256 of that complete file in `full`, so the result is checked.
   The slim file is cut into pieces of 4 MiB with a SHA-256 each (resumable download without Range, checked piece by piece, no change to the CSP) and described in
   `catalogo.json` (format `libraries/2`: the packages plus `sources`, the hand-written list of tools/librerie_catalogo.json with the mode `site`|`external`|`link` of each source;
   `external` stays for the readers of `libraries/1`).

Where the download is not possible (network, Zenodo down) the script writes nothing and exits with 0 and a warning: the site is still published,
without packages (the page says so). A wrong SHA-256 of the download is an error.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path

import librerie_ei as ei
import librerie_extra as extra
import librerie_gnps as deposited
import librerie_recupero as recovery
import librerie_trasporto as wire
import library_smiles_keys as smiles_keys

ROOT = Path(__file__).resolve().parent.parent

VERSION = "2026.03"
ZENODO_RECORD = "19590880"
ZIP_URL = f"https://zenodo.org/api/records/{ZENODO_RECORD}/files/MassBank/MassBank-data-{VERSION}.zip/content"
ZIP_SHA256 = "12c6a922929f9bf2484c46586b6101512a415e44680558883b0630c6e47905fb"
DOI = f"10.5281/zenodo.{ZENODO_RECORD}"
DLDE = "DL-DE-BY-2.0"
DLDE_NAME = "Data licence Germany \u2013 attribution \u2013 Version 2.0"
DLDE_URL = "https://www.govdata.de/dl-de/by-2-0"
RECORD_URL = "https://massbank.eu/MassBank/RecordDisplay?id="
KEEP_LICENSES = ("CC0", "CC BY", "CC BY-SA", DLDE)
PIECE = 4 * 1024 * 1024
PACKAGE_IDS = ("mzlab-pos", "mzlab-neg")
OPTIONAL_IDS = ("mzlab-ei", "mzlab-mona", *deposited.IDS)          # built only when their sources hold free records; never in a default pick
GNPS_TOP_PEAKS = 30                                  # GNPS spectra carry many noise peaks (median 26 against 9 in MassBank): the 30 highest keep the best match and the top-1
CATALOG_FORMAT = "libraries/2"
CATALOG_SOURCES = ROOT / "tools" / "librerie_catalogo.json"
FREE_LICENSES = ("CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0")      # the only ones a `site` source may have (redistribution with attribution)
MODES = ("site", "external", "link")
GROUPS = ("base", "specialised")
KINDS = ("experimental", "in_silico")
TECHS = ("lc_msms", "gc_ei", "msn")
MERGED_DIR = ROOT / "tests" / "golden" / "librerie" / "massbank_unito"

ATTRIBUTION = ("Spectra from MassBank Europe (https://massbank.eu), release " + VERSION + " (doi:" + DOI + "): each record keeps its authors, accession and licence "
               "(CC0, CC BY, CC BY-SA or " + DLDE + "). The package as a whole is used under CC BY-SA 4.0.")
DLDE_ATTRIBUTION = ("Records of the contributor BfG (Bundesanstalt f\u00fcr Gew\u00e4sserkunde, Federal Institute of Hydrology, Germany), provided through MassBank Europe, are under "
                    "\"" + DLDE_NAME + "\" (" + DLDE_URL + "). Each record page is " + RECORD_URL + "<accession>. "
                    "Changed by mzLab: the records were converted to .mzlib and merged with the other MassBank records.")
MERGED_ATTRIBUTION = ("Spectra of the lab standards measured by Cristaudo F, Fabbri D, Calza P (MassBank format), licence CC BY 4.0: "
                     "cite the authors and the accession of the record.")


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def download(url: str, dest: Path, want: str) -> None:
    last = None
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "mzlab-ci"})
            with urllib.request.urlopen(req, timeout=120) as r, open(dest, "wb") as f:
                shutil.copyfileobj(r, f, 1 << 20)
            break
        except Exception as e:                         # network: retried, then reported as «not available»
            last = e
            time.sleep(2 ** attempt * 3)
    else:
        raise ConnectionError(str(last))
    got = sha256_file(dest)
    if got != want:
        raise SystemExit(f"{dest.name}: SHA-256 {got} is not the expected {want}: build stopped")


def _field(text: str, key: str) -> str | None:
    m = re.search(r"^" + re.escape(key) + r"\s*(.*)$", text, re.M)
    return m.group(1).strip() if m else None


def _ms(text: str, key: str) -> str | None:
    m = re.search(r"^AC\$MASS_SPECTROMETRY:\s*" + re.escape(key) + r"\s+(.*)$", text, re.M)
    return m.group(1).strip() if m else None


def licence_of(text: str) -> str | None:
    """The licence of a record as the packages name it (the MassBank spelling of the German licence is `dl-de/by-2-0`), or the text as it is."""
    lic = _field(text, "LICENSE:")
    if lic and re.sub(r"[^a-z0-9]", "", lic.lower()) in ("dldeby20", "datalicencegermanyattributionversion20"):
        return DLDE
    return lic


def ei_without_ionisation(text: str, ion: str) -> bool:
    """A GC-EI record that has no `IONIZATION` line but whose instrument type says EI (`GC-EI-TOF`, `EI-B`, ...): 1,280 of the free records of release 2026.03 (#5441)."""
    return not ion and re.fullmatch(r"(GC-)?EI(-\w+)?", (_field(text, "AC$INSTRUMENT_TYPE:") or "").strip().upper()) is not None


def with_ionisation_line(text: str) -> str:
    """The record with `AC$MASS_SPECTROMETRY: IONIZATION EI` after its ION_MODE line, so the engine reads it as GC-EI (it takes the ionisation, not the instrument type)."""
    return re.sub(r"^(AC\$MASS_SPECTROMETRY:\s*ION_MODE\s+.*)$", r"\1\nAC$MASS_SPECTROMETRY: IONIZATION EI", text, count=1, flags=re.M)


def withdrawn(text: str) -> bool:
    """MassBank keeps the records it has withdrawn, with a `DEPRECATED:` line that says why (wrong measurement, wrong structure, duplicate): never a reference."""
    return _field(text, "DEPRECATED:") is not None


def keep(text: str):
    """(class, licence) of a MassBank record that goes into the packages, else None; the class is `pos` or `neg` (ESI MS2) or `ei` (GC-EI: positive, no precursor)."""
    if withdrawn(text):
        return None
    lic = licence_of(text)
    if lic not in KEEP_LICENSES:
        return None
    ion = (_ms(text, "IONIZATION") or "").strip().upper()
    mode = (_ms(text, "ION_MODE") or "").upper()
    if mode not in ("POSITIVE", "NEGATIVE") or "PK$PEAK:" not in text:
        return None
    if (re.fullmatch(r"EI(-\w+)?", ion) or ei_without_ionisation(text, ion)) and mode == "POSITIVE" and _ms(text, "MS_TYPE") in (None, "MS", "MS1"):
        return "ei", lic
    if _ms(text, "MS_TYPE") != "MS2" or not ion.startswith("ESI"):
        return None
    return ("pos" if mode == "POSITIVE" else "neg"), lic


def reject_reason(text: str) -> str | None:
    """Why `keep` leaves a record out (a short label that names the value at fault), or None when it is kept; the audit uses it to explain the GC-EI gap (#5441)."""
    if withdrawn(text):
        return "withdrawn by MassBank"
    lic = licence_of(text)
    if lic not in KEEP_LICENSES:
        return f"licence text `{lic or 'none'}`" if lic and ei.classify(lic) in ei.FREE else f"licence {ei.classify(lic)}"
    mode = (_ms(text, "ION_MODE") or "").upper()
    if mode not in ("POSITIVE", "NEGATIVE"):
        return f"ion mode `{mode or 'none'}`"
    if "PK$PEAK:" not in text:
        return "no peaks"
    ion = (_ms(text, "IONIZATION") or "").strip().upper()
    ms_type = _ms(text, "MS_TYPE")
    if re.fullmatch(r"EI(-\w+)?", ion) or ei_without_ionisation(text, ion):
        if mode != "POSITIVE":
            return "EI, negative mode"
        if ms_type not in (None, "MS", "MS1"):
            return f"EI, MS_TYPE `{ms_type}`"
        return None
    if ms_type != "MS2" or not ion.startswith("ESI"):
        inst = (_field(text, "AC$INSTRUMENT_TYPE:") or "none").upper()
        ri = " with a Kovats index" if re.search(r"^AC\$CHROMATOGRAPHY:\s*KOVATS", text, re.M) else ""
        return f"ionisation `{ion or 'none'}`, MS_TYPE `{ms_type or 'none'}`, instrument `{inst}`{ri}"
    return None


def filter_zip(zpath: Path, work: Path):
    """Writes pos.txt, neg.txt and ei.txt (the kept records one after the other) and returns the counts per class, licence and contributor."""
    classes = ("pos", "neg", "ei")
    out = {c: open(work / f"{c}.txt", "w", encoding="utf-8", newline="\n") for c in classes}
    stats = {c: {"n": 0, "licenses": {}, "contributors": {}} for c in classes}
    try:
        with zipfile.ZipFile(zpath) as z:
            for info in z.infolist():
                base = info.filename.rsplit("/", 1)[-1]
                if info.is_dir() or not (base.startswith("MSBNK-") and base.endswith(".txt")):
                    continue
                text = z.read(info).decode("utf-8", "replace")
                k = keep(text)
                if not k:
                    continue
                pol, lic = k
                parts = info.filename.split("/")
                contrib = parts[-2] if len(parts) >= 3 else "?"
                if pol == "ei" and not _ms(text, "IONIZATION"):
                    text = with_ionisation_line(text)
                out[pol].write(text if text.endswith("\n") else text + "\n")
                s = stats[pol]
                s["n"] += 1
                s["licenses"][lic] = s["licenses"].get(lic, 0) + 1
                s["contributors"][contrib] = s["contributors"].get(contrib, 0) + 1
    finally:
        for f in out.values():
            f.close()
    return stats


def build_mzlib(builder: list[str], src: Path, dest: Path) -> None:
    r = subprocess.run([*builder, str(src), str(dest)], capture_output=True, text=True)
    if r.returncode != 0 or not dest.is_file():
        raise SystemExit(f"the .mzlib builder failed on {src.name}: {r.stderr[-400:]}")
    print("  " + r.stdout.strip().splitlines()[-1] if r.stdout.strip() else f"  {dest.name} built")


def header(p: Path) -> dict:
    """What the 36-byte header of a `.mzlib` says (docs/agenti/libraries.md): minimum reader version, spectra, peaks."""
    with open(p, "rb") as f:
        h = f.read(36)
    if h[:4] != b"MZLB":
        raise SystemExit(f"{p.name}: not a .mzlib")
    return {"reader_min": struct.unpack_from("<H", h, 6)[0], "spectra": struct.unpack_from("<I", h, 8)[0], "peaks": struct.unpack_from("<Q", h, 16)[0]}


def split(p: Path, out_dir: Path, lib_id: str) -> list[dict]:
    """Cuts a file into pieces of PIECE bytes (`<id>/000.bin`, …), each with its SHA-256."""
    d = out_dir / lib_id
    d.mkdir(parents=True, exist_ok=True)
    pieces = []
    with open(p, "rb") as f:
        i = 0
        while True:
            b = f.read(PIECE)
            if not b:
                break
            name = f"{i:03d}.bin"
            (d / name).write_bytes(b)
            pieces.append({"file": f"{lib_id}/{name}", "size": len(b), "sha256": hashlib.sha256(b).hexdigest()})
            i += 1
    return pieces


def entry(lib_id: str, name: str, pol: int, version: str, source: str, link: str, lic_text: str, lics: dict, contrib: dict, mzlib: Path, out_dir: Path, attribution: str,
          spdx: str = "CC-BY-SA-4.0") -> dict:
    """Catalog entry of a complete `.mzlib` served as it is (no index to rebuild); the merged packages use `merged_entry`."""
    h = header(mzlib)
    pieces = split(mzlib, out_dir, lib_id)
    extra.license_file(out_dir / lib_id / "LICENSE.txt", name, f"{source} ({link})", version, spdx, h["spectra"], attribution)
    return {"id": lib_id, "name": name, "version": version, "source": source, "source_url": link, "license": lic_text, "licenses": lics, "contributors": contrib,
            "polarity": pol, "spectra": h["spectra"], "peaks": h["peaks"], "size": mzlib.stat().st_size, "sha256": sha256_file(mzlib),
            "reader_min": h["reader_min"], "attribution": attribution, "license_file": f"{lib_id}/LICENSE.txt", "pieces": pieces}


def build_package(builder: list[str], completer: list[str], inputs: list[tuple[Path, int | None]], work: Path, lib_id: str, *, replicates=False) -> tuple[Path, Path, dict]:
    """Builds the slim file from `inputs` (path, peak cap) in this order, adds the index to a copy and returns (slim, full, report of the builder).
    The first input stays when two repeat each other, so the order is the order of trust."""
    slim, full, rep = work / f"{lib_id}.slim.mzlib", work / f"{lib_id}.mzlib", work / f"{lib_id}.report.json"
    first, *more = inputs
    arg = lambda f: f"{f[0]}@{f[1]}" if f[1] else str(f[0])      # noqa: E731
    cmd = [*builder, arg(first), str(slim), *([] if replicates else ["--dedup", "--near"]), "--slim", "--report", str(rep)]
    for f in more:
        cmd += ["--also", arg(f)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0 or not slim.is_file():
        raise SystemExit(f"the .mzlib builder failed on {lib_id}: {r.stderr[-400:]}")
    print("  " + r.stdout.strip().splitlines()[-1] if r.stdout.strip() else f"  {slim.name} built")
    shutil.copyfile(slim, full)
    r = subprocess.run([*completer, str(full)], capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"the index of {lib_id} could not be built: {r.stderr[-400:]}")
    print("  " + r.stdout.strip().splitlines()[-1] if r.stdout.strip() else f"  {full.name} completed")
    return slim, full, json.loads(rep.read_text(encoding="utf-8"))


def merged_entry(lib_id: str, name: str, pol: int, version: str, parts: list[dict], slim: Path, full: Path, rep: dict, out_dir: Path, *, profile=None) -> dict:
    """Catalog entry of a merged package: the slim file is what is downloaded (pieces, size, SHA-256), `full` the complete file the reader builds from it."""
    h = header(slim)
    pieces = split(slim, out_dir, lib_id)
    attribution = " ".join(p["attribution"] for p in parts)
    sources = ", ".join(f"{p['source']} ({p['kept']})" for p in parts)
    only_msn = lib_id.startswith("msnlib-")
    only_gnps = lib_id in deposited.IDS
    terms = "CC-BY-4.0" if only_msn else "CC0-1.0" if only_gnps else "CC-BY-SA-4.0"
    note = " Each record retains its accession and licence. " if only_msn or only_gnps else " The package as a whole is used under CC BY-SA 4.0. Records retain their accessions (MassBank: MSBNK-…, GNPS: CCMSLIB…) and licences. "
    if profile:
        note += "Replicates retained without a peak cap."
    else:
        note += "repeats of one compound and spectrum were left out" + (" and GNPS spectra were cut to their " + str(GNPS_TOP_PEAKS) + " highest peaks." if any(p["source"] == "GNPS" for p in parts) else ".")
    extra.license_file(out_dir / lib_id / "LICENSE.txt", name, sources, version, terms, h["spectra"], attribution + note)
    return {"id": lib_id, "name": name, "version": version, "source": ", ".join(p["source"] for p in parts), "source_url": "https://github.com/mzCommons/mzlab",
            "license": terms if only_msn or only_gnps else "Per record: CC0, CC BY, CC BY-SA 4.0 or " + DLDE + "; the package as a whole: CC BY-SA 4.0", "licenses": rep["licenses"],
            "contributors": {p["source"]: p["kept"] for p in parts}, "polarity": pol, "spectra": h["spectra"], "peaks": h["peaks"],
            "size": slim.stat().st_size, "sha256": sha256_file(slim), "index": "rebuild", "full": {"size": full.stat().st_size, "sha256": sha256_file(full)},
            "repeats_left_out": rep["merged"], "replicates": "kept" if profile else "merged",
            # a GC-EI spectrum has no collision energy; `energies` is absent in the report of another builder
            **({"energies": rep["energies"]} if "energies" in rep and lib_id != "mzlab-ei" else {}),
            **({"optional": True} if profile or lib_id in OPTIONAL_IDS else {}), **({"caution": "wrong_names"} if only_gnps else {}), "reader_min": h["reader_min"], "attribution": attribution, "license_file": f"{lib_id}/LICENSE.txt", "pieces": pieces}


def load_sources() -> list[dict]:
    return json.loads(CATALOG_SOURCES.read_text(encoding="utf-8"))["sources"]


def check_sources(sources: list[dict]) -> list[str]:
    """Problems of the hand-written list: ids unique and plain, fields present (`description`: the one line the Libraries window shows in the tooltip of the name), `site` only with a free licence, `external` only with a download, `verified` a date."""
    bad, seen = [], set()
    need = ("id", "group", "name", "description", "url", "license", "format", "kind", "tech", "pol", "doi", "verified", "mode", "download", "size", "sha256")
    for f in sources:
        i = f.get("id", "?")
        miss = [k for k in need if k not in f]
        if miss:
            bad.append(f"{i}: missing {', '.join(miss)}")
            continue
        if not re.fullmatch(r"[A-Za-z0-9_-]+", i) or i in seen:
            bad.append(f"{i}: id not plain or repeated")
        seen.add(i)
        if f["mode"] not in MODES or f["group"] not in GROUPS or f["kind"] not in KINDS or f["tech"] not in TECHS or f["pol"] not in (-1, 0, 1):
            bad.append(f"{i}: mode, group, kind, tech or polarity out of range")
        if f["mode"] == "site" and f["license"] not in FREE_LICENSES:
            bad.append(f"{i}: `site` needs a free licence, not {f['license']}")
        if f["mode"] == "external" and not str(f["download"] or "").startswith("https://"):
            bad.append(f"{i}: `external` needs an https download")
        if not re.fullmatch(r"[^\n]{20,110}\.", str(f["description"])):
            bad.append(f"{i}: `description` is not one line of 20 to 110 characters that ends with a full stop")
        if not re.fullmatch(r"\d{4}-\d\d-\d\d", str(f["verified"])):
            bad.append(f"{i}: `verified` is not a date")
        if f["sha256"] is not None and not re.fullmatch(r"[0-9a-f]{64}", f["sha256"]):
            bad.append(f"{i}: sha256 malformed")
    return bad


def external_entries(sources: list[dict]) -> list[dict]:
    """The `external` sources in the shape the readers of `libraries/1` know (the desktop app downloads these)."""
    keys = ("id", "name", "description", "url", "format", "size", "sha256", "license")
    return [{**{k: f[k] for k in keys}, "url": f["download"], "source": f["name"]} for f in sources if f["mode"] == "external"]


def sources_with_packages(sources: list[dict], libs: list[dict]) -> list[dict]:
    """`site` sources take size and SHA-256 from the package built here; one whose package was not built is left out."""
    by = {p["id"]: p for p in libs}
    out = []
    for f in sources:
        if f["mode"] != "site":
            out.append(f)
        elif f["id"] in by:
            out.append({**f, "size": by[f["id"]]["size"], "sha256": by[f["id"]]["sha256"]})
    return out


def example(name: str) -> list[str]:
    """The release binary of an example of crates/mzlab-lib (built on first use)."""
    exe = ROOT / "target" / "release" / "examples" / (name + (".exe" if os.name == "nt" else ""))
    if not exe.is_file():
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "mzlab-lib", "--example", name], cwd=ROOT, check=True)
    return [str(exe)]


def default_builder() -> list[str]:
    return example("build")


def default_completer() -> list[str]:
    return example("complete")


def merged_records(work: Path) -> dict[str, int]:
    """The lab standards as one MassBank text per polarity (`unito-pos.txt`, `unito-neg.txt`); returns the count per polarity."""
    out = {"pos": open(work / "unito-pos.txt", "w", encoding="utf-8", newline="\n"), "neg": open(work / "unito-neg.txt", "w", encoding="utf-8", newline="\n")}
    n = {"pos": 0, "neg": 0}
    try:
        for f in sorted(MERGED_DIR.glob("MSBNK-UniTO-*.txt")):
            t = f.read_text(encoding="utf-8")
            pol = "neg" if (_ms(t, "ION_MODE") or "").upper() == "NEGATIVE" else "pos"
            out[pol].write(t if t.endswith("\n") else t + "\n")
            n[pol] += 1
    finally:
        for o in out.values():
            o.close()
    return n


def add_extra(pol: str, cache: Path | None, packages: dict, work: Path, make_key, inputs: list, parts: list) -> None:
    """Adds the MSnLib, GNPS, ... inputs of one polarity; the GNPS records with only a SMILES get their InChIKey here (`library_smiles_keys.py`)."""
    for lib_id, _name, _sign, _kind, _ver, src, _link, _spdx, attribution in extra.PACKAGES:
        p = packages.get(lib_id)
        if not lib_id.endswith("-" + pol) or not p or not p["records"]:
            continue
        path, cap = cache / p["file"], None
        if src == "GNPS":
            path, cap = smiles_keys.complete(path, work / p["file"], make_key), GNPS_TOP_PEAKS
            attribution += smiles_keys.NOTE if make_key else ""
        inputs.append((path, cap))
        parts.append({"source": src, "records": p["records"], "attribution": attribution})


def build_expanded(pol, sign, label, inputs, parts, extra_cache, prov, builder, completer, work, version, out_dir, transport, libs):
    from librerie_ampliate import profiles
    for key, title, tag, files, origins in profiles(pol, inputs, parts, extra_cache, prov["packages"]):
        if key not in wire.PROFILES:  # no pseudo-MS2 in experimental search
            continue
        slim, full, rep = build_package(builder, completer, files, work, key, replicates=True)
        for q, got in zip(origins, rep["inputs"], strict=True):
            q["kept"] = got["kept"]
        ver = version + "+" + sha256_file(slim)[:16]
        lib = merged_entry(key, f"{title} {label}", sign, ver, origins, slim, full, rep, out_dir, profile=tag)
        lib.update(profile=tag, kind="experimental", description="Replicates retained without a peak cap." if tag == "expanded" else title + " with replicates retained.")
        libs.append(lib)
        if transport:
            wire.attach(lib, slim, work, out_dir, example, split, sha256_file)
        slim.unlink()
        full.unlink()


def run(out_dir: Path, zip_path: Path | None, builder: list[str] | None, version: str = VERSION, extra_cache: Path | None = None,
        extra_sources: dict | None = None, completer: list[str] | None = None, *, expanded=False, transport=False) -> dict | None:
    with tempfile.TemporaryDirectory(prefix="mzlab-lib-") as tmp:
        work = Path(tmp)
        if zip_path is None:
            zip_path = work / "massbank.zip"
            print(f"downloading MassBank-data {VERSION} (Zenodo {ZENODO_RECORD})")
            try:
                download(ZIP_URL, zip_path, ZIP_SHA256)
            except ConnectionError as e:
                print(f"::warning::spectral-library packages not built: the download failed ({e})")
                return None
        stats = filter_zip(zip_path, work)
        completed = recovery.collect(zip_path, work)
        builder = builder or default_builder()
        completer = completer or default_completer()
        prov = extra.prepare(extra_cache, extra_sources, expanded=expanded) if extra_cache is not None else {"packages": {}}
        if extra_cache is not None:
            local = None if extra_sources is None else {k: extra_sources.get(k, []) for k in ("msdial", "mona")}
            prov["packages"].update(ei.prepare(extra_cache, extra.fetch, local))
            prov["packages"].update(ei.prepare_lc(extra_cache, extra.fetch, None if extra_sources is None else extra_sources.get("mona_lc", [])))
        n_lab = merged_records(work)
        make_key = smiles_keys.maker()
        if out_dir.exists():
            shutil.rmtree(out_dir)
        out_dir.mkdir(parents=True)
        libs = []
        for pol, sign, label in (("pos", 1, "ESI+"), ("neg", -1, "ESI−"), ("ei", 1, "GC-EI")):
            # in this order: the first spectrum of a repeat stays
            inputs: list[tuple[Path, int | None]] = []
            parts: list[dict] = []
            if n_lab.get(pol):
                inputs.append((work / f"unito-{pol}.txt", None))
                parts.append({"source": "Lab standards", "records": n_lab[pol], "attribution": MERGED_ATTRIBUTION})
            if stats[pol]["n"]:
                inputs.append((work / f"{pol}.txt", None))
                parts.append({"source": "MassBank Europe", "records": stats[pol]["n"], "attribution": ATTRIBUTION + (" " + DLDE_ATTRIBUTION if stats[pol]["licenses"].get(DLDE) else "")})
            add_extra(pol, extra_cache, prov["packages"], work, make_key, inputs, parts)
            recovery.add(inputs, parts, completed.get(pol))
            if not inputs:
                continue
            lib_id = f"mzlab-{pol}"
            print(f"mzLab {label}: " + ", ".join(f"{q['source']} {q['records']}" for q in parts))
            slim, full, rep = build_package(builder, completer, inputs, work, lib_id)
            for q, got in zip(parts, rep["inputs"]):
                q["kept"] = got["kept"]
            digest = hashlib.sha256(" ".join([ZIP_SHA256, extra.pin(), *(sha256_file(f) for f, _ in inputs)]).encode()).hexdigest()[:8]
            libs.append(merged_entry(lib_id, f"mzLab {label}" + ("" if pol == "ei" else " MS2"), sign, f"{version}+{digest}", parts, slim, full, rep, out_dir))
            if transport:
                wire.attach(libs[-1], slim, work, out_dir, example, split, sha256_file)
            for f in (slim, full):
                f.unlink()
            if expanded:
                build_expanded(pol, sign, label, inputs, parts, extra_cache, prov, builder, completer, work, version, out_dir, transport, libs)
        p = prov["packages"].get("mona-lc")
        if p and p["records"]:                                  # LC-MS/MS records of MoNA: optional, both polarities, never in the default pick
            print(f"mzLab MoNA LC-MS/MS: {p['records']} records")
            part = {"source": "MoNA", "records": p["records"], "attribution": extra.MONA_LC_ATTRIBUTION}
            slim, full, rep = build_package(builder, completer, [(extra_cache / p["file"], None)], work, "mzlab-mona")
            part["kept"] = rep["inputs"][0]["kept"]
            digest = hashlib.sha256(" ".join([ei.pin_lc(), sha256_file(extra_cache / p["file"])]).encode()).hexdigest()[:8]
            libs.append(merged_entry("mzlab-mona", "mzLab MoNA LC-MS/MS", 0, f"{version}+{digest}", [part], slim, full, rep, out_dir))
            if transport:
                wire.attach(libs[-1], slim, work, out_dir, example, split, sha256_file)
            for f in (slim, full):
                f.unlink()
        deposited.build(extra_cache, None if extra_sources is None else extra_sources.get("gnps_deposited", []), make_key, builder, completer, work, version, out_dir, transport, libs)
        sources = load_sources()
        wire.expanded_sources(sources, libs)
        bad = check_sources(sources)
        if bad:
            raise SystemExit("tools/librerie_catalogo.json: " + "; ".join(bad))
        note = {f["id"]: f["description"] for f in sources}
        for lib in libs:
            lib["description"] = note[lib["id"]]                  # the same line as in `sources`: the window, the app and `lib default` read it from the package
        cat = {"format": CATALOG_FORMAT, "piece": PIECE, "libraries": libs, "external": external_entries(sources), "sources": sources_with_packages(sources, libs)}
        (out_dir / "catalogo.json").write_text(json.dumps(cat, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        total = sum(sum(p["size"] for p in lib["pieces"]) for lib in libs)
        done = sum(lib["full"]["size"] for lib in libs)
        print(f"catalogo.json: {len(libs)} packages, {total / 1e6:.1f} MB to download ({done / 1e6:.1f} MB on disk) in {sum(len(lib['pieces']) for lib in libs)} pieces")
        return cat


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check-catalog", action="store_true", help="check tools/librerie_catalogo.json and exit")
    ap.add_argument("--out", type=Path, help="folder that becomes static/librerie/ of the site")
    ap.add_argument("--zip", type=Path, help="an already downloaded MassBank-data zip (not checked against the pinned SHA-256)")
    ap.add_argument("--extra", type=Path, help="cache folder of the MSnLib and GNPS downloads (filtered); without it only MassBank and the lab standards are built")
    ap.add_argument("--builder", nargs="+", help="command that builds IN OUT.mzlib [options] (default: the `build` example of crates/mzlab-lib)")
    ap.add_argument("--completer", nargs="+", help="command that adds the index to FILE.mzlib in place (default: the `complete` example of crates/mzlab-lib)")
    ap.add_argument("--expanded", action="store_true", help="also build optional experimental packages by polarity")
    ap.add_argument("--slim-only", action="store_true", help="omit the optional compressed transport")
    a = ap.parse_args()
    if a.check_catalog:
        bad = check_sources(load_sources())
        print("\n".join(bad) if bad else "catalog ok")
        sys.exit(1 if bad else 0)
    if not a.out:
        ap.error("--out is required")
    run(a.out, a.zip, a.builder, extra_cache=a.extra, completer=a.completer, expanded=a.expanded, transport=not a.slim_only)


if __name__ == "__main__":
    sys.exit(main())

"""The optional packages of the other libraries deposited in GNPS (LIB-GNPS-DEPOSITED, #7390; tools/librerie_pacchetti.py calls this).

GNPS holds many more deposited libraries than the two of the default packages. Many of their structures are new, but with them the wrong best candidates in
ESI+ almost double (docs/agenti/library-sources.md): they are a package of their own for each polarity, `mzlab-gnps-pos` and `mzlab-gnps-neg`, which only the user can choose, and
the catalog says so (`caution`). `LIBRARIES` is the pinned list. Left out: libraries measured in mixtures, with pseudo-MS2 or with names and no structure, the
imports of third parties, and `GNPS-NIST14-MATCHES`, which comes from NIST.
The gate is the one of the default GNPS packages: CC0 unless the record says other terms (then refused), quality 1-3, MS2, a precursor and peaks. The person who
deposited a spectrum (PI, DATACOLLECTOR) stays in its authors.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

import librerie_extra as extra
import library_smiles_keys as smiles_keys

LIBRARIES = (
    "AASDB", "BERKELEY-LAB", "BILELIB19", "CMMC-FOOD-BIOMARKERS", "DMIM-DRUG-METABOLITE-LIBRARY", "DRUGS-OF-ABUSE-LIBRARY", "ECRFS_DB",
    "ELIXDB-LICHEN-DATABASE", "GNPS-COLLECTIONS-MISC", "GNPS-COLLECTIONS-PESTICIDES-NEGATIVE", "GNPS-COLLECTIONS-PESTICIDES-POSITIVE", "GNPS-EMBL-MCF",
    "GNPS-FAULKNERLEGACY", "GNPS-IOBA-NHC", "GNPS-MSMLS", "GNPS-NIH-CLINICALCOLLECTION1", "GNPS-NIH-CLINICALCOLLECTION2",
    "GNPS-NIH-NATURALPRODUCTSLIBRARY_ROUND2_NEGATIVE", "GNPS-NIH-NATURALPRODUCTSLIBRARY_ROUND2_POSITIVE", "GNPS-NIH-SMALLMOLECULEPHARMACOLOGICALLYACTIVE",
    "GNPS-NUTRI-METAB-FEM-NEG", "GNPS-NUTRI-METAB-FEM-POS", "GNPS-PRESTWICKPHYTOCHEM", "GNPS-REFRAME-DRUG-CCS-LIBRARY", "GNPS-SAM-SIK-KANG-LEGACY-LIBRARY",
    "GNPS-SCIEX-LIBRARY", "GNPS-SELLECKCHEM-FDA-PART1", "GNPS-SELLECKCHEM-FDA-PART2", "GNPS-XENORHABDUS-PHOTORHABDUS-COMPOUNDS-LIBRARY",
    "HCE-CELL-LYSATE-LIPIDS", "IQAMDB", "LDB_NEGATIVE", "LDB_POSITIVE", "LEAFBOT", "MIADB", "MMV_NEGATIVE", "MMV_POSITIVE", "NEO-MSMS", "PHENOLICSDB",
    "PSU-MSMLS", "PYRROLIZIDINE-ALKALOID-SPECTRAL-LIBRARY", "TUEBINGEN-NATURAL-PRODUCT-COLLECTION", "UM-NPDC", "WFSR-LIBRARY", "WINE-DB-ORBITRAP",
    "WINE-DB-QTOF", "XANTHONES-DB",
)
IDS = ("mzlab-gnps-pos", "mzlab-gnps-neg")
SOURCE = "GNPS deposited libraries"
ATTRIBUTION = (f"Spectra of {len(LIBRARIES)} libraries deposited in GNPS (https://external.gnps2.org/gnpslibrary), CC0 1.0. Changed by mzLab: MS2 with library "
               "quality 1-3, converted to .mzlib, repeats merged. Please cite GNPS (Wang M. et al., Nature Biotechnology 2016) and the contributor of each spectrum.")
CAUTION = "With these libraries more of the best candidates are wrong: almost twice as many in ESI+, a quarter more in ESI−. Check each name."


def pin() -> str:
    return hashlib.sha256(" ".join([*LIBRARIES, *extra.GNPS_QUALITY, extra.DECODING, extra.LICENCE_RULE]).encode()).hexdigest()[:20]


def prepare(cache: Path, local: list[Path] | None = None) -> dict:
    """The kept records per polarity (`gnps-deposited-pos.mgf`, `-neg.mgf`) in `cache`. Own provenance file and cache mark, so that a change of this list never
    downloads the default sources again. All the libraries or none: with one missing the package is not built, and the next build tries again."""
    prov_path, mark = cache / "provenance-gnps.json", cache / "complete-gnps"
    if local is None and prov_path.is_file() and mark.is_file() and mark.read_text(encoding="utf-8").strip() == pin():
        prov = json.loads(prov_path.read_text(encoding="utf-8"))
        if all((cache / p["file"]).is_file() for p in prov.values()):
            return prov
    mark.unlink(missing_ok=True)
    if local is not None and not local:
        return {}
    counts: dict = {}
    files = []
    outs = {p: open(cache / f"gnps-deposited-{p}.mgf", "w", encoding="utf-8", newline="\n") for p in ("pos", "neg")}
    try:
        for name, path in [(f"{g}.mgf", None) for g in LIBRARIES] if local is None else [(p.name, p) for p in local]:
            tmp = cache / ("download-" + name)
            if path is None:
                sha = extra.fetch(extra.GNPS_BASE + name, tmp)
                path = tmp
            else:
                sha = hashlib.sha256(path.read_bytes()).hexdigest()
            n = extra.filter_file(path, outs, extra.keep_gnps, "CC0-1.0", None, counts)
            files.append({"file": name, "sha256": sha, "kept": n})
            if not n:
                print(f"::warning::{name}: no record kept")
            if path == tmp:
                tmp.unlink()
    except (ConnectionError, OSError) as e:
        print(f"::warning::the packages of the other GNPS libraries were not built: {e}")
        return {}
    finally:
        for f in outs.values():
            f.close()
    print("other GNPS libraries: " + ", ".join(f"{k} {counts.get(k, 0)}" for k in ("raw", "pos", "neg", "skipped", "refused_terms", "with_key", "with_inchi", "with_smiles")))
    prov = {p: {"file": f"gnps-deposited-{p}.mgf", "records": counts.get(p, 0), "licence": "CC0-1.0", "sources": files} for p in ("pos", "neg")}
    prov_path.write_text(json.dumps(prov, indent=1) + "\n", encoding="utf-8")
    if local is None:
        mark.write_text(pin() + "\n", encoding="utf-8")
    return prov


def finish_licence(path: Path, files: list[dict]) -> None:
    """The LICENSE.txt of the package also names each library, with the SHA-256 of the file it was read from (GNPS has no versions), and the caution."""
    lines = [f"- {f['file'].removesuffix('.mgf')} ({f['kept']} spectra, SHA-256 {f['sha256']})" for f in files]
    path.write_text(path.read_text(encoding="utf-8") + "\n" + CAUTION + "\n\nLibraries (spectra of both polarities before the repeats are left out):\n" + "\n".join(lines) + "\n", encoding="utf-8")


def build(cache, local, make_key, builder, completer, work, version, out_dir, transport, libs) -> None:
    """One optional package per polarity, with the caution of the catalog, added to `libs`; none without the folder of the downloads."""
    if cache is None:
        return
    import librerie_pacchetti as lp                      # it imports this module: only here, not at the start
    prov = prepare(cache, local)
    for lib_id, pol, sign, label in zip(IDS, ("pos", "neg"), (1, -1), ("ESI+", "ESI−")):
        p = prov.get(pol)
        if not p or not p["records"]:
            continue
        print(f"mzLab GNPS extra {label}: {p['records']} records")
        path = smiles_keys.complete(cache / p["file"], work / p["file"], make_key)
        part = {"source": "GNPS", "records": p["records"], "attribution": ATTRIBUTION + (smiles_keys.NOTE if make_key else "")}
        slim, full, rep = lp.build_package(builder, completer, [(path, lp.GNPS_TOP_PEAKS)], work, lib_id)
        part["kept"] = rep["inputs"][0]["kept"]
        digest = hashlib.sha256(" ".join([pin(), lp.sha256_file(path)]).encode()).hexdigest()[:8]
        libs.append(lp.merged_entry(lib_id, f"mzLab GNPS extra {label}", sign, f"{version}+{digest}", [part], slim, full, rep, out_dir))
        finish_licence(out_dir / lib_id / "LICENSE.txt", p["sources"])
        if transport:
            lp.wire.attach(libs[-1], slim, work, out_dir, lp.example, lp.split, lp.sha256_file)
        for f in (slim, full):
            f.unlink()

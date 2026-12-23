#!/usr/bin/env python3
"""Lanes of the site's .wasm builds: which modules of a part are built one after another in the same cargo target directory.
`python3 tools/wasm_lanes.py PART` prints one lane per line (module names); the build scripts run the lanes side by side (`wasm_lanes` in tools/wasm_paralleli.sh).

What costs time is not the module but the variant of the heavy crates (`mzlab-core`, `mzlab-feat`: the features cargo resolves for the module, and the codegen units of
tools/cargo_wasm.sh): the first module of a variant takes 50-150 s, the next ones 4-7 s. So a lane keeps together the modules of the same variant, and the lanes of a part take about
the same time. A new module that is not listed is built all the same, in the last lane: list it beside the modules of its variant (`cargo tree -e normal -f '{p} {f}'` shows it).
The lanes change only where and when a module is built, never its bytes."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import moduli  # noqa: E402

LANES = {
    "a": (
        # mzlab-feat with the chemistry
        "chem flowcal flowkin querychk slots table normative",
        # mzlab-feat without it; ms2annot is a variant of its own
        "flowcompare flowemerging flowkinclass flowpillars flowpkg flowreports flowtab flowtrend quanttargets import llm msnfigura ms2annot flowplan",
        # the viewer's modules (one variant of mzlab-core) at one and at two codegen units
        "agilentm calc estimate figure filemethod ion ionfacts isofit manions methodview rawcomp rawiso rawms2 rawprofile rawscan rawxic reflist rolewords rotte samplepair search sequence "
        "specdeconv specpeak specions textread ticfondo mobility cmdfuzzy raw rawchecks dad",
        "flowstat formula msngrafo msnregole flowtp cascadefig",
    ),
    "b": (
        "hr interp",
        "attributio-all finder-lr quantions",
        "grafo molkit parentcard",
        "untargeted pack zip",
    ),
    "lettori": (
        "lettori-andi lettori-shimadzu lettori-waters lettori-zstd lettori-wiffwrite",
        "lettori-aperti lettori-mzxml lettori-bruker lettori-brukerbaf lettori-hdf5 lettori-mzpeak lettori-valida",
        "lettori-thermo lettori-thermo-cold lettori-agilent",
        "lettori-sciex lettori-sciex-cold lettori-sciexmetodo",
    ),
}


def lanes(part: str, names: list[str]) -> list[list[str]]:
    """The lanes of `part` over the modules that exist (`names`); the ones no lane lists go to the last lane."""
    out = [[n for n in lane.split() if n in names] for lane in LANES[part]]
    listed = {n for lane in out for n in lane}
    out[-1] += [n for n in names if n not in listed]
    return [lane for lane in out if lane]


def main() -> int:
    if len(sys.argv) != 2 or sys.argv[1] not in LANES:
        print(f"usage: wasm_lanes.py {'|'.join(LANES)}", file=sys.stderr)
        return 2
    part = sys.argv[1]
    names = [n for n, r in moduli.load_manifests().items() if r["parte"] == part]
    print("\n".join(" ".join(lane) for lane in lanes(part, names)))
    return 0


if __name__ == "__main__":
    sys.exit(main())

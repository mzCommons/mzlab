#!/usr/bin/env python3
"""Native xTB reference of the fixed-geometry Fukui engine (tool only, never in the site).

Reads the geometries of crates/mzlab-chem/tests/data/xtb_680.txt, runs GFN2-xTB for N, N+1 and N-1 electrons in the gas phase and in ALPB water, and writes the
file again with the new numbers. The geometries are invented (RDKit embedding, seed 42, UFF). Needs an xTB release from github.com/grimme-lab/xtb:
    python3 tools/xtb_fukui_reference.py PATH/TO/stage [--out FILE]
"""
import argparse
import os
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / "crates/mzlab-chem/tests/data/xtb_680.txt"
SYMBOL = {1: "H", 6: "C", 7: "N", 8: "O", 9: "F", 14: "Si", 15: "P", 16: "S", 17: "Cl", 35: "Br", 53: "I"}
STATES = ((0, 0), (1, 1), (-1, 1))  # charge and unpaired electrons of N, N-1 and N+1


def cases(text):
    out = {}
    for line in text.splitlines():
        w = line.split()
        if w and w[0] == "case":
            atoms = out[w[1]] = []
        elif w and w[0] == "atom":
            atoms.append((int(w[1]), *w[2:5]))
    return out


def point(stage, atoms, charge, uhf, water):
    """Atomic charges and total energy of one single point."""
    with tempfile.TemporaryDirectory() as d:
        xyz = "".join(f"{SYMBOL[z]} {x} {y} {c}\n" for z, x, y, c in atoms)
        Path(d, "g.xyz").write_text(f"{len(atoms)}\n\n{xyz}", encoding="utf-8")
        cmd = [str(stage / "bin/xtb"), "g.xyz", "--gfn", "2", "--acc", "0.01", "--norestart", "--sp", "--chrg", str(charge), "--uhf", str(uhf)]
        env = dict(os.environ, XTBPATH=str(stage / "share/xtb"), OMP_NUM_THREADS="1", MKL_NUM_THREADS="1")
        r = subprocess.run(cmd + (["--alpb", "water"] if water else []), cwd=d, env=env, capture_output=True, text=True, check=True)
        energy = [line for line in r.stdout.splitlines() if "TOTAL ENERGY" in line][-1].split()[3]
        return [float(q) for q in Path(d, "charges").read_text(encoding="utf-8").split()], float(energy)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("stage", type=Path, help="unpacked xTB release (the folder with bin/ and share/)")
    p.add_argument("--out", type=Path, default=DATA)
    a = p.parse_args()
    stage = a.stage.resolve()
    text = DATA.read_text(encoding="utf-8")
    lines = [line for line in text.splitlines() if line.startswith("#")]
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        for name, atoms in cases(text).items():
            jobs = [pool.submit(point, stage, atoms, c, u, w) for w in (False, True) for c, u in STATES]
            runs = [j.result() for j in jobs]
            lines.append(f"case {name}")
            for i, (z, x, y, c) in enumerate(atoms):
                lines.append(f"atom {z} {x} {y} {c} " + " ".join(f"{q[i]:.6f}" for q, _ in runs))
            lines.append("energy " + " ".join(f"{e:.8f}" for _, e in runs))
    a.out.write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

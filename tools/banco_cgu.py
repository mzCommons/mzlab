"""Size of every site module with one and with two codegen units (WASM-CGU-2-PER-MODULE): `python3 tools/banco_cgu.py [--only NAME,...] [--out FILE]`.
Builds each module of tools/moduli/*.toml as the build scripts do (cdylib alone, wasm-bindgen, wasm-opt with its set), once per unit count, in two separate target
directories, and appends `name  bytes_1  bytes_2  gzip_1  gzip_2` to the TSV (a module already in it is skipped, so a stopped run resumes). Local sizes only: the CI lines stay the authority for caps."""
import argparse, gzip, os, shlex, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import moduli  # noqa: E402


def build(name: str, units: int, tmp: Path) -> tuple[int, int]:
    _uscita, pacchetto, flags, _tetto, opt = subprocess.run([sys.executable, "tools/moduli.py", "--row", name], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip().split("|")
    target = Path(os.environ.get("CGU_TARGET", "/tmp/cgu")) / str(units)
    env = {**os.environ, "CARGO_TARGET_DIR": str(target), "MZLAB_WASM_CDYLIB": "1", "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": str(units)}
    subprocess.run(["bash", "tools/cargo_wasm.sh", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", pacchetto, *shlex.split(flags)], cwd=ROOT, env=env, check=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    crate = target / "wasm32-unknown-unknown" / "release" / (pacchetto.replace("-", "_") + ".wasm")
    out = tmp / f"{name}-{units}"
    subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(out), str(crate)], check=True, capture_output=True)
    wasm = out / (crate.stem + "_bg.wasm")
    subprocess.run(["bash", "tools/wasm_opt.sh", str(wasm), "999999999", name, opt], cwd=ROOT, check=True, capture_output=True)
    data = wasm.read_bytes()
    return len(data), len(gzip.compress(data, 9))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", default="")
    ap.add_argument("--out", default="/tmp/cgu.tsv")
    a = ap.parse_args()
    names = [n for n in moduli.load_manifests() if n != "motore"]
    if a.only:
        names = [n for n in names if n in a.only.split(",")]
    out = Path(a.out)
    done = {l.split("\t")[0] for l in out.read_text().splitlines()} if out.exists() else set()
    for n in names:
        if n in done:
            continue
        with tempfile.TemporaryDirectory() as t:
            try:
                (b1, g1), (b2, g2) = build(n, 1, Path(t)), build(n, 2, Path(t))
            except subprocess.CalledProcessError as e:
                print(f"{n}\tFAILED {e}", file=sys.stderr)
                continue
        with out.open("a") as f:
            f.write(f"{n}\t{b1}\t{b2}\t{g1}\t{g2}\n")


if __name__ == "__main__":
    main()

"""Prebuilt cargo outputs for the pytest jobs of test.yml.
Many tests build the same crates (mzlab-cli, the .wasm of the engine and of the libraries, the examples) in every shard. The `prebuilt` jobs build them once with
`python3 tools/ci_prebuilt.py build GROUP OUT`, upload OUT, and each shard downloads it and sets MZLAB_PREBUILT=OUT: tests/cargo_util.py then installs the file of a
build instead of running cargo (a build that is not listed here, or no variable, runs cargo exactly as before). `canon` turns the arguments of a cargo build
into one key per package, so the tests and this list agree on what a build is. `strip GROUP` leaves only the third-party crates in the lane directories
(the cache of the job, saved on main). `misses` prints the builds a shard ran itself."""
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WASM = "wasm32-unknown-unknown"
DROP = {"-q", "--quiet", "--locked", "--release"}
BASE = "-p mzlab-lettori-wasm --no-default-features --features"

def _wasm(*specs: str) -> list[str]:
    """One wasm32 build per package (with its flags, when it has some)."""
    return [f"build --target {WASM} -p {s}" for s in specs]


def _finder(*features: str) -> list[str]:
    """The package and flags of the mzFinder module of each feature."""
    return [f"mzlab-feat-wasm --no-default-features --features {f}" for f in features]


# GROUP -> its lanes -> the builds, as the tests pass them to cargo (flags in DROP are ignored). The three groups run in parallel jobs; the lanes of a group run side by side
# in that job, each in a target directory of its own (cargo locks a build directory, and a crate at one codegen unit with LTO compiles on one CPU: in one directory the
# builds queued on a single core of the four). A lane keeps together the builds that share a variant of mzlab-core / mzlab-feat / mzlab-lib (the features cargo resolves for
# that build): another lane would compile that variant again. A new build goes to the lane that already has its variant, else to the shortest one.
LANES = {
    "native": [
        ["build -p mzlab-cli"],
        [
            "build -p mzlab-feat-wasm --example native",
            "build -p mzlab-feat-wasm --example estimate_detect",
            "build -p mzlab-feat-wasm --example read_estimate",
            "build -p mzlab-feat-table-wasm --example table",
        ],
        [
            "build -p mzlab-feat-slots-wasm --example slots",
            "build -p mzlab-feat-slots-wasm --example kinetics",
        ],
        # mzidx and the library examples share one mzlab-core
        [
            "build -p mzlab-lettori --features tutte --example synthetic",
            "build -p mzlab-lettori --features thermo --example thermo_synthetic",
            "build -p mzlab-core --example mzidx",
            "build -p mzlab-lib --example fdr_parity",
            "build -p mzlab-lib --example validate",
        ],
    ],
    "wasm-a": [
        # the engine and the small route modules (one mzlab-core)
        _wasm("mzlab-wasm", "mzlab-rotte-wasm", "mzlab-ticfondo-wasm", "mzlab-mobility-wasm", "mzlab-dad-wasm", "mzlab-isofit-wasm", "mzlab-raw-wasm",
              "mzlab-filemethod-wasm", "mzlab-sequence-wasm", "mzlab-agilentm-wasm", "mzlab-estimate-wasm", "mzlab-figure-wasm", "mzlab-functions-wasm", "mzlab-ionfacts-wasm", "mzlab-ms2annot-wasm", "mzlab-querychk-wasm", "mzlab-rolewords-wasm", "mzlab-samplepair-wasm", "mzlab-textread-wasm", "mzlab-reflist-wasm",
              "mzlab-search-wasm", "mzlab-cmdfuzzy-wasm", "mzlab-calc-wasm", "mzlab-ion-wasm", "mzlab-specdeconv-wasm", "mzlab-methodview-wasm", "mzlab-pack-wasm"),
        # mzFinder: the default module and the modules on the same mzlab-feat variants
        _wasm("mzlab-feat-wasm", "mzlab-feat-wasm --features untargeted", "mzlab-llm-wasm", "mzlab-feat-table-wasm", "mzlab-flowcal-wasm", "mzlab-flowkin-wasm", "mzlab-flowplan-wasm", "mzlab-flowplan-wasm --features tp", "mzlab-feat-slots-wasm",
              "mzlab-feat-import-wasm", *_finder("interp", "flow_compare", "flow_kinclass", "flow_package", "flow_pillars", "flow_trend", "quant_targets", "flow_tab", "flow_stat", "finder")),
        # the modules on mzlab-core with every isotope, the MSn graph, then variants no other lane has: the cascade figure, the libraries (mzlab-core without features), the MSn figure
        _wasm("mzlab-feat-grafo-wasm", "mzlab-mol-wasm", "mzlab-parent-wasm", "mzlab-msngrafo-wasm", "mzlab-msnregole-wasm",
              "mzlab-cascadefig-wasm", "mzlab-lib-wasm", "mzlab-msnfigura-wasm"),
        # Attributio and the regulatory lists, then the package module (a variant no other lane has)
        _wasm("mzlab-normative-wasm", "mzlab-attributio-wasm --features rev", "mzlab-attributio-wasm --features all", *_finder("detect", "flow_formula", "flow_emerging"),
              "mzlab-zip-wasm"),
    ],
    # the reader families: six variants of mzlab-core (one per vendor feature, shared by the open formats and Bruker, and by Agilent, Waters and Shimadzu), two per lane
    "wasm-b": [[f"build --target {WASM} {BASE} {f}" for f in fs] for fs in (("aperti", "zstd", "bruker", "brukerbaf", "brukerflex", "brukeryep", "uimf", "valida"), ("agilent", "waters", "shimadzu", "wiffwrite"), ("sciex", "thermo"))],
}
# a native build asked for without features -> the same program as a lane builds it (the default features of mzlab-lettori are `tutte`; thermo_synthetic only writes a .raw)
SAME = {
    "host|mzlab-lettori|||synthetic": "host|mzlab-lettori||tutte|synthetic",
    "host|mzlab-lettori|||thermo_synthetic": "host|mzlab-lettori||thermo|thermo_synthetic",
}
# GROUP -> its builds, lane after lane
GROUPS = {g: [line for lane in lanes for line in lane] for g, lanes in LANES.items()}


def canon(args: list[str]) -> list[str]:
    """One key per package of a `cargo build|run` command line (`--` and what follows are the program's own arguments), or [] for any other command."""
    if not args or args[0] not in ("build", "run"):
        return []
    args = args[1:args.index("--")] if "--" in args else args[1:]
    pk, target, feat, example, nd = [], "", "", "", False
    i = 0
    while i < len(args):
        a = args[i]
        if a in DROP:
            pass
        elif a in ("-p", "--package", "--target", "--features", "--example") and i + 1 < len(args):
            i += 1
            if a in ("-p", "--package"):
                pk.append(args[i])
            elif a == "--target":
                target = args[i]
            elif a == "--features":
                feat = ",".join(sorted(args[i].split(",")))
            else:
                example = args[i]
        elif a == "--no-default-features":
            nd = True
        else:
            return []   # anything else (--bin, --test, --manifest-path, ...): not a build this module knows
        i += 1
    return [f"{target or 'host'}|{p}|{'nd' if nd else ''}|{feat}|{example}" for p in pk]


def outputs(key: str) -> list[str]:
    """Where cargo leaves the file of a key, relative to the repository."""
    target, pkg, _, _, example = key.split("|")
    if target == WASM:
        return [f"target/{WASM}/release/{pkg.replace('-', '_')}.wasm"]
    return [f"target/release/examples/{example}" if example else f"target/release/{pkg}"]


def directory() -> Path | None:
    d = os.environ.get("MZLAB_PREBUILT")
    return Path(d) if d else None


def manifest(d: Path) -> dict[str, str]:
    """key -> path of the stored file, from every manifest-*.json of the directory (one per group)."""
    out: dict[str, str] = {}
    for f in sorted(d.glob("manifest-*.json")):
        out.update(json.loads(f.read_text(encoding="utf-8")))
    return out


def stored(key: str) -> str:
    return f"files/{hashlib.sha1(key.encode()).hexdigest()[:12]}/{Path(outputs(key)[0]).name}"


def lane_dir(group: str, i: int) -> Path:
    """The target directory of lane `i` of a group."""
    return ROOT / "target" / "fam" / f"{group}-{i}"


def build_lane(group: str, i: int, out: Path) -> tuple[dict[str, str], int]:
    """Runs the builds of one lane one after another in the lane's own target directory and stores each file under OUT right after its build
    (the next build of the same crate with other features writes the same path)."""
    target, mapa, rc = lane_dir(group, i), {}, 0
    # CARGO_TARGET_DIR set: tools/ci_cargo/cargo, when first in PATH, passes the command to the real cargo untouched
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    for line in LANES[group][i]:
        args = shlex.split(line)
        t0 = time.monotonic()
        r = subprocess.run(["cargo", args[0], "--release", "--locked", "-q", *args[1:]], cwd=ROOT, env=env)
        if r.returncode:
            print(f"prebuilt: FAILED {line}", file=sys.stderr, flush=True)
            rc = 1
            continue
        for key in canon(args):
            src = target / Path(outputs(key)[0]).relative_to("target")
            dst = out / stored(key)
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
            mapa[key] = stored(key)
            print(f"prebuilt: lane {i} {time.monotonic() - t0:5.0f} s {key} -> {dst.stat().st_size} B", flush=True)
    return mapa, rc


def build(group: str, out: Path) -> int:
    """Runs the lanes of the group side by side and stores every file under OUT with one manifest; non-zero if any build fails."""
    lanes = range(len(LANES[group]))
    out.mkdir(parents=True, exist_ok=True)
    # The lanes start together and each cargo creates the directories of its own CARGO_TARGET_DIR: made here, because two of them creating `target/fam`
    # at the same moment end with «failed to create directory target/fam: File exists» (a cold cache, where the restore has not made it already).
    lane_dir(group, 0).parent.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=len(lanes)) as pool:
        done = list(pool.map(lambda i: build_lane(group, i, out), lanes))
    mapa = {k: v for m, _ in done for k, v in m.items()}
    (out / f"manifest-{group}.json").write_text(json.dumps(mapa, indent=1, sort_keys=True), encoding="utf-8")
    return max(rc for _, rc in done)


def workspace_crates() -> set[str]:
    """Package and crate names of every path package (workspace members and vendor/): the units a commit can change. --no-deps, because a full
    offline resolve needs the manifest of every crate of every target, and a lane fetched only the crates of its own target."""
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"], cwd=ROOT, check=True,
                                     capture_output=True, encoding="utf-8").stdout)
    names = {p["name"] for p in meta["packages"]} | {d["name"] for p in meta["packages"] for d in p["dependencies"] if d.get("path")}
    return names | {n.replace("-", "_") for n in names}


def strip(group: str, ours: set[str] | None = None) -> int:
    """Leaves in the lane directories of GROUP only the third-party crates, the part of the build no commit of this repository changes (Cargo.lock,
    toolchain and profile are in the key of the cache): deps, fingerprints and build-script outputs of the path packages, the examples, the final files
    and the incremental data go. Cargo finds the rest fresh by version and features, not by mtime, so a fresh checkout reuses it. Prints the bytes kept."""
    ours = workspace_crates() if ours is None else ours
    kept = 0
    for i in range(len(LANES[group])):
        root = lane_dir(group, i)
        for prof in [root / "release", *root.glob("*/release")]:
            if not prof.is_dir():
                continue
            for sub in ("examples", "incremental"):
                shutil.rmtree(prof / sub, ignore_errors=True)
            for f in prof.iterdir():
                if f.is_file():
                    f.unlink()
            for sub in ("deps", ".fingerprint", "build"):
                for f in (prof / sub).glob("*"):
                    name = f.name.removeprefix("lib")
                    if name.rsplit("-", 1)[0] in ours or name.split(".")[0] in ours:
                        shutil.rmtree(f) if f.is_dir() else f.unlink()
        kept += sum(f.stat().st_size for f in root.rglob("*") if f.is_file())
    print(f"prebuilt: {group} keeps {kept} B of third-party crates", flush=True)
    return 0


def misses(path: Path) -> int:
    """Prints the keys a shard built itself (tests/cargo_util.py appends them to MZLAB_PREBUILT_MISSES), most frequent first."""
    lines = path.read_text(encoding="utf-8").split() if path.exists() else []
    for k in sorted(set(lines), key=lambda k: -lines.count(k)):
        print(f"{lines.count(k):4d}  {k}")
    print(f"{len(set(lines))} builds not prebuilt")
    return 0


if __name__ == "__main__":
    cmd = sys.argv[1:2]
    if cmd == ["build"] and len(sys.argv) == 4 and sys.argv[2] in GROUPS:
        sys.exit(build(sys.argv[2], Path(sys.argv[3])))
    if cmd == ["strip"] and len(sys.argv) == 3 and sys.argv[2] in GROUPS:
        sys.exit(strip(sys.argv[2]))
    if cmd == ["misses"] and len(sys.argv) == 3:
        sys.exit(misses(Path(sys.argv[2])))
    sys.exit("usage: ci_prebuilt.py build {%s} OUT | strip GROUP | misses FILE" % "|".join(GROUPS))

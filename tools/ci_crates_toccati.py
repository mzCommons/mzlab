"""Which workspace crates does a diff reach? Used by rust.yml (`changes` job): prints `affected=<crate> <crate> ...` or `affected=ALL` when a file outside crates/
that every crate depends on (lockfile, manifests, toolchain, vendor, .cargo) changed. A crate is reached when its own folder changed or it depends, directly or not,
on a changed crate (workspace path dependencies from `cargo metadata --no-deps`, dev-dependencies included). Usage: ci_crates_toccati.py BASE HEAD."""
import json
import re
import subprocess
import sys

import ci_inputs

GLOBAL = re.compile(r"^(Cargo\.(toml|lock)|rust-toolchain\.toml|crates/vendor/|\.cargo/|crates/Cargo\.)")


def main(base: str, head: str) -> str:
    files = [f for f in subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", base, head], capture_output=True, text=True, check=True).stdout.split("\0") if f]
    if any(GLOBAL.match(f) for f in files):
        return "ALL"
    meta = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--offline"], capture_output=True, text=True, check=True).stdout)
    root = meta["workspace_root"].rstrip("/") + "/"
    cartelle = {p["name"]: p["manifest_path"][len(root):].rsplit("/", 1)[0] + "/" for p in meta["packages"]}
    # a crate manifest outside its folder prefix (root package) is not expected: treat an unknown change under crates/ as global
    if any(f.startswith("crates/") and not any(f.startswith(c) for c in cartelle.values()) for f in files):
        return "ALL"
    # a file outside crates/ that a crate embeds or reads (golden data, lang files, schemas) reaches that crate too
    reading = ci_inputs.crates_reading([f for f in files if not f.startswith("crates/")])
    touched = {n for n, c in cartelle.items() if any(f.startswith(c) for f in files) or c.rstrip("/").rsplit("/", 1)[-1] in reading}
    dip = {p["name"]: {d["name"] for d in p["dependencies"] if d["name"] in cartelle} for p in meta["packages"]}
    changed = True
    while changed:
        changed = False
        for n, ds in dip.items():
            if n not in touched and ds & touched:
                touched.add(n)
                changed = True
    return " ".join(sorted(touched))


if __name__ == "__main__":
    print(main(sys.argv[1], sys.argv[2]))

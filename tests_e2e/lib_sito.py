"""The e2e that build their own copy of the site (tools/build_site.py --out) need the Rust engine in it: the page has no other engine. `add_wasm` copies the
.wasm built in site/static/wasm (the CI and the local runs build it there) or, without it, builds it. mzFinder has no other engine either: the modules of
site/static/wasm-feat (tools/build_feat_wasm.sh) are copied too when they exist."""
import shutil, subprocess
from pathlib import Path
from lib import ROOT


def add_wasm(site: Path) -> None:
    src = ROOT / "site" / "static" / "wasm"
    dst = Path(site) / "static" / "wasm"
    if not (src / "mzlab_wasm.js").exists():
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm"], cwd=ROOT, check=True)
        subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(src), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm"], cwd=ROOT, check=True)
    shutil.copytree(src, dst, dirs_exist_ok=True)
    feat = ROOT / "site" / "static" / "wasm-feat"
    if (feat / "manifest.json").exists():
        shutil.copytree(feat, Path(site) / "static" / "wasm-feat", dirs_exist_ok=True)
    for extra, marker in (("wasm-lettori", "manifest.json"), ("wasm-lib", "mzlab_lib_wasm.js")):   # the readers module (a .wiff pair, an Agilent .D) and the libraries module are lazy modules of the page, not of the engine; wasm-lib has no manifest, its glue file is the marker
        src_extra = ROOT / "site" / "static" / extra
        if (src_extra / marker).exists():
            shutil.copytree(src_extra, Path(site) / "static" / extra, dirs_exist_ok=True)


def add_lib(site: Path) -> None:
    """The libraries module (wasm-lib) for a test that matches a library: `add_wasm` only copies it when it is there, and nothing else builds it."""
    dst = Path(site) / "static" / "wasm-lib"
    if (dst / "mzlab_lib_wasm.js").exists():
        return
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm"], cwd=ROOT, check=True, capture_output=True)
    subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(dst), "target/wasm32-unknown-unknown/release/mzlab_lib_wasm.wasm"], cwd=ROOT, check=True)

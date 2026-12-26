"""Builds the static site (the whole program running in the browser) into site/.

    python tools/build_site.py

site/index.html + site/static/ (the web folder as is). The engine of the program, mzFinder included, is Rust (static/wasm/, static/wasm-feat/,
built by the workflow): the site downloads nothing from the net and carries no Python. GitHub Pages serves the site as it is (.github/workflows/pages.yml).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import css_join  # noqa: E402
import css_min  # noqa: E402
import js_min  # noqa: E402
import site_packs  # noqa: E402
import startup_packs  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
# The visible name of the program lives only in mzlab/web/appname.js
APP_NAME = re.search(r'APP_NAME\s*=\s*"([^"]+)"', (ROOT / "mzlab" / "web" / "appname.js").read_text(encoding="utf-8")).group(1)

# Address of the published site (GitHub Pages): link previews (WhatsApp, Telegram, Slack...) need ABSOLUTE addresses for the page and the picture
SITE_URL = "https://mzcommons.github.io/mzlab/"
TAGLINE = "Free mass spectrometry software"        # tagline of the link previews (og:title, twitter:title): what a search result or a shared link says the site is
TITLE_TAG = "Mass spectrometry"      # tagline of the static <title>; same as index.html and as the catalog key app.title in English
DESCRIPTION = "mzLab is free, open-source software for LC-MS and GC-MS data. It opens mzML and vendor raw files in the browser, a desktop app or the command line, and your files stay on your computer."      # same text as SUMMARY of tools/build_manual.py (tests/test_ai_findable.py)


# Site ownership codes from the search consoles (public by design: they only prove who runs the site).
SEARCH_VERIFY = [("google-site-verification", "j4QhzLh8xrfDuTJVqSAkw7reJSc01uQqCVX6PSPzjM8")]


def preview_tags() -> str:
    """Open Graph + Twitter card + description: what a chat app reads (without running any JavaScript) to build the preview of a shared link."""
    a = lambda t: t.replace("&", "&amp;").replace('"', "&quot;")
    title = f"{APP_NAME} · {TAGLINE}"
    img = SITE_URL + "static/anteprima.png?v=3"          # ?v=N: change N with a new picture, the chat apps keep the old one by its address
    meta = [("name", "description", DESCRIPTION), ("property", "og:type", "website"), ("property", "og:site_name", APP_NAME), ("property", "og:locale", "en_US"), ("property", "og:url", SITE_URL),
            ("property", "og:title", title), ("property", "og:description", DESCRIPTION), ("property", "og:image", img), ("property", "og:image:type", "image/png"),
            ("property", "og:image:width", "1200"), ("property", "og:image:height", "630"), ("property", "og:image:alt", f"Logo and name of {APP_NAME}"),
            ("name", "twitter:card", "summary_large_image"), ("name", "twitter:title", title), ("name", "twitter:description", DESCRIPTION), ("name", "twitter:image", img)] + [("name", n, v) for n, v in SEARCH_VERIFY]
    return "\n".join(f'<meta {k}="{n}" content="{a(v)}">' for k, n, v in meta) + f'\n<link rel="canonical" href="{SITE_URL}">'


def json_ld() -> str:
    """schema.org SoftwareApplication for search engines (a data block, never run, so the CSP does not apply); version, DOI and authors come from CITATION.cff."""
    cff = (ROOT / "CITATION.cff").read_text(encoding="utf-8")
    one = lambda k: re.search(rf'^{k}:\s*"([^"]+)"', cff, re.M).group(1)
    people = re.findall(r"- family-names: (.+)\n\s+given-names: (.+)", cff)
    data = {"@context": "https://schema.org", "@type": "SoftwareApplication", "name": APP_NAME, "description": DESCRIPTION, "url": SITE_URL,
            "applicationCategory": "ScientificApplication", "applicationSubCategory": "Mass spectrometry", "operatingSystem": "Web browser, Windows, macOS, Linux",
            "softwareVersion": one("version"), "license": "https://spdx.org/licenses/MIT", "isAccessibleForFree": True,
            "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"}, "identifier": "https://doi.org/" + one("doi"),
            "downloadUrl": "https://github.com/mzCommons/mzlab/releases/latest", "softwareHelp": SITE_URL + "docs/",
            "sameAs": ["https://github.com/mzCommons/mzlab", "https://doi.org/" + one("doi")],
            "author": [{"@type": "Person", "givenName": g.strip(), "familyName": f.strip()} for f, g in people]}
    return '<script type="application/ld+json">' + json.dumps(data, ensure_ascii=False).replace("</", "<\\/") + "</script>"


def write_sitemap(out: Path) -> None:
    """sitemap.xml at the site root: the page, the public pages (home, download, community) and every documentation page (SUMMARY.md order), so search engines find the docs that the app does not link."""
    import build_manual
    import build_public
    urls = [SITE_URL] + build_public.urls() + [build_manual.canonical(p) for _, pages in build_manual.summary() for _, p in pages]
    rows = "".join(f"<url><loc>{u}</loc></url>" for u in dict.fromkeys(urls))
    (out / "sitemap.xml").write_text(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">{rows}</urlset>\n', encoding="utf-8")


# The installed web app is «<name> Web» (its icon carries a «web» badge, tools/generate_icons.py) so it is told apart from the desktop app «<name>»;
# the tab title stays «<Page> · <name>». An already installed PWA may keep the old name until it is reinstalled.
WEB_APP_NAME = f"{APP_NAME} Web"

# Web app manifest (PWA). Paths are relative to the manifest, which sits in the site root, so it works under /QqQ-lab/.
MANIFEST = {
    "name": WEB_APP_NAME, "short_name": WEB_APP_NAME, "lang": "en", "dir": "ltr",
    "description": DESCRIPTION,
    "start_url": "./", "scope": "./", "id": "./", "display": "standalone",
    "background_color": "#ffffff", "theme_color": "#ffffff", "categories": ["education", "science"],
    "icons": [
        {"src": "static/app-icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any"},
        {"src": "static/app-icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any"},
        {"src": "static/app-icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable"},
    ],
}


PROXY_HOST = re.compile(r'^export const PROXY_HOST = "(https://[a-z0-9.-]+(?::[0-9]{1,5})?)?";$', re.M)


def proxy_host(static: Path) -> str:
    """The host of the proxy of the public demo (`llm/proxy-host.js`, empty or `https://<host>` without a path): the placeholder of the provider `mzlab-demo` is replaced by Rust at send time."""
    m = PROXY_HOST.search((static / "llm" / "proxy-host.js").read_text(encoding="utf-8"))
    if not m:
        raise SystemExit("llm/proxy-host.js: PROXY_HOST must be empty or https://<host> with no path")
    return m.group(1) or ""


def transport_csp(html: str, host: str) -> str:
    """The transport document with the proxy host added to its `connect-src` (unchanged while the host is empty): proxy-host.js stays the one place of the host."""
    if not host:
        return html
    out, n = re.subn(r"(connect-src 'self' http://localhost:\* http://127\.0\.0\.1:\*)(;)", lambda m: f"{m.group(1)} {host}{m.group(2)}", html, count=1)
    if n != 1:
        raise SystemExit("llm/trasporto.html: connect-src not found")
    return out


def check_proxy_host(static: Path) -> None:
    """Checks the host and writes it into the CSP of the transport document of the built site."""
    page = static / "llm" / "trasporto.html"
    page.write_text(transport_csp(page.read_text(encoding="utf-8"), proxy_host(static)), encoding="utf-8")


def python_files(out: Path) -> list[str]:
    """The Python the site carries: any `pyodide*` file or folder and any zip with a `.py` inside (there must be none, mzFinder's folder included)."""
    found = []
    for f in sorted(out.rglob("*")):
        rel = f.relative_to(out)
        if "pyodide" in f.name.lower():
            found.append(rel.as_posix())
        elif f.is_file() and f.suffix == ".zip":
            with zipfile.ZipFile(f) as z:
                if any(n.endswith(".py") for n in z.namelist()):
                    found.append(rel.as_posix())
    return found


def pack_mzfinder(static: Path) -> None:
    """mzFinder (sources in TP_Mine/) in plain text in static/mzfinder/: the loader fetches it only after the 5 clicks on the logo."""
    src = ROOT / "TP_Mine"
    if not (src / "js").is_dir():
        return
    dst = static / "mzfinder"
    dst.mkdir()
    js = [f.name for f in sorted((src / "js").glob("*.js"))]
    files = [f.name for f in sorted((src / "files").glob("*"))] if (src / "files").is_dir() else []
    data = [f.name for f in sorted((src / "data").iterdir()) if f.suffix == ".csv" or f.name in ("cancello.json", "regole_tp_3.json")] if (src / "data").is_dir() else []      # curated lists and the gate of quality, read by the scripts through QTOOLS.ctx.files
    for n in data:
        shutil.copy2(src / "data" / n, dst / n)
    # the step/1 descriptors that generate the form of the Pipeline panel (one datum, the Rust side is checked against it)
    shutil.copy2(ROOT / "docs" / "schemi" / "steps-1.json", dst / "steps-1.json")
    data.append("steps-1.json")
    for n in js:
        shutil.copy2(src / "js" / n, dst / n)
    # Flow (administrator page, flow/): its tab is registered by flow/js, the rest is lazy; the lists of descriptors of the other two packages are fetched when the page opens
    flow = ROOT / "flow"
    # the tab script is `early`: the loader runs it before the data files and the other scripts (it needs none of them), so Flow can draw while the rest of Tabui downloads
    early = []
    for n in sorted((flow / "js").glob("*.js")):
        shutil.copy2(n, dst / n.name)
        early.append(n.name)
    for n in ("steps-attributio-1.json", "steps-tabui-1.json", "steps-cli-1.json"):
        shutil.copy2(ROOT / "docs" / "schemi" / n, dst / n)
    lazy = [f.name for f in sorted((src / "lazy").glob("*.js"))] if (src / "lazy").is_dir() else []      # loaded on demand through TPLAZY.load, not at the start of Tabui
    lazy += [f.name for f in sorted((flow / "lazy").glob("*.js"))]
    if lazy:
        (dst / "lazy").mkdir()
        for n in lazy:
            shutil.copy2(src / "lazy" / n if (src / "lazy" / n).exists() else flow / "lazy" / n, dst / "lazy" / n)
    for n in files:
        shutil.copy2(src / "files" / n, dst / n)
    (dst / "indice.json").write_text(json.dumps({"early": early, "js": js, "lazy": lazy, "files": files + data}, indent=1), encoding="utf-8")


def first_view_keys(static: Path, keys: set[str]) -> set[str]:
    """Catalog keys the page can ask for before carica.js runs its first script: the keys written in index.html and in the scripts it loads
    before carica.js (plus the three first-paint.js reads), and every key under a prefix those scripts build at run time ("cmd." + id).
    The e2e tests check that nothing else is asked for that early (I18N.late stays empty)."""
    html = (static / "index.html").read_text(encoding="utf-8")
    heads = [h for h in re.findall(r'src="static/([\w./-]+\.js)"', html) if h != "carica.js"] + ["features.js", "icons-modi.js", "barra.js"]
    src = html + "".join((static / h).read_text(encoding="utf-8") for h in dict.fromkeys(heads) if (static / h).is_file())
    words = set(re.findall(r'["\'`]([a-zA-Z][\w.-]*)["\'`$]', src)) | set(re.findall(r'data-i18n[\w-]*="([^"]+)"', src))
    prefixes = tuple(set(re.findall(r'["\'`]([a-zA-Z][\w-]*(?:\.[\w-]+)*\.)(?:["\'`]\s*\+|\$\{)', src)))
    return {k for k in keys if k in words or k.startswith(prefixes)}


def bundle_lang(static: Path) -> None:
    """lang/<lang>.js of the site is the catalog in two files instead of the loader that writes one <script> per area: lang/<lang>.js holds
    the keys of the first view (render-blocking, before the first paint), lang/<lang>-resto.js the rest, loaded by carica.js before any other
    script (I18N.awaitRest / I18N.done in i18n.js). The area folders stay (tools and tests read them)."""
    for lang in ("en",):
        loader = (static / "lang" / f"{lang}.js").read_text(encoding="utf-8")
        names = re.findall(r'"([^"]+)"', re.search(r"document\.write\(\[([^\]]*)\]", loader).group(1))
        cat: dict = {}
        for n in names:
            rows = (static / "lang" / lang / f"{n}.js").read_text(encoding="utf-8").strip().splitlines()
            cat.update(json.loads("{" + "\n".join(rows[1:-1]) + "}"))
        assert cat, lang
        first = first_view_keys(static, set(cat))
        part = lambda ks: json.dumps({k: cat[k] for k in cat if k in ks}, ensure_ascii=False, indent=0)
        rest = f"lang/{lang}-resto.js"
        (static / "lang" / f"{lang}.js").write_text(f"// Interface catalog ({lang}), keys of the first view (tools/build_site.py bundle_lang)\n"
                                                     f'I18N.add("{lang}", {part(first)});\nI18N.awaitRest("{rest}");\n', encoding="utf-8")
        (static / rest).write_text(f"// Interface catalog ({lang}), the keys after the first view (tools/build_site.py bundle_lang)\n"
                                   f'I18N.add("{lang}", {part(set(cat) - first)});\nI18N.done();\n', encoding="utf-8")


def file_hashes(out: Path) -> dict:
    """SHA-256 and size of every file of the site, by path under `out` (sw.js, the manifest itself, the service worker's manifest and the packs left out)."""
    files = {}
    for f in sorted(out.rglob("*")):
        rel = f.relative_to(out).as_posix()
        if f.is_file() and rel not in ("sw.js", "static/manifest.json", "static/sw-manifest.json") and not rel.startswith(site_packs.DIR):
            data = f.read_bytes()
            files[rel] = {"sha256": hashlib.sha256(data).hexdigest(), "size": len(data)}
    return files


def write_manifest(out: Path, version: str) -> None:
    """static/manifest.json: SHA-256 and size of every file of the site (the desktop app downloads only the ones that changed),
    the commit as `version`, its date as `built` (the app never goes back to an older one) and `desktop_min`, the oldest native desktop binary
    this web part works with (crates/mzlab-desktop/DESKTOP_MIN).
    sw.js is left out (the desktop app has no service worker) and so is the manifest itself, and so are the start-up packs (the app's loader never reads them)."""
    desktop_min = (ROOT / "crates" / "mzlab-desktop" / "DESKTOP_MIN").read_text(encoding="utf-8").strip()
    files = {p: h for p, h in file_hashes(out).items() if not p.startswith("static/" + startup_packs.PREFIX)}
    built = git_commit_time()
    doc = {"version": version, "desktop_min": desktop_min, "files": files} | ({"built": built} if built else {})
    (out / "static" / "manifest.json").write_text(json.dumps(doc, indent=1, sort_keys=True), encoding="utf-8")


# The page reads the texts from the bundles of `bundle_lang`; their sources stay in the site and out of the offline copy
LANG_SOURCES = ("static/lang/en/", "static/lang/contesto/")
# The examples, the in-silico candidates and the suspect index with its CAS sidecar: large packages the page asks for on request, never at start.
# The optional font for dyslexia, and the pictures that no page shows: the browser takes the icons when the site is installed, the chat apps the preview.
ON_REQUEST = ("static/esempi/", "static/insilico/", "static/mzfinder/sospetti/", "static/normative/", "static/fonts/OpenDyslexic-",
              "static/app-icon-512.png", "static/app-icon-maskable-512.png", "static/anteprima.png", "static/logo.png")


def drop_unserved(out: Path) -> None:
    """The regulatory lists as one file: `mzlab-cli db normative pack` writes it beside its compressed pieces and their catalogue, and the page and the app read only those."""
    (out / "static" / "normative" / "normative.mzsus").unlink(missing_ok=True)


def first_visit(out: Path) -> dict[str, str]:
    """What the service worker takes ahead for the page of a first visit (`EARLY` of sw.js), path -> SHA-256: the page and the files it names, the start-up
    packs, the rest of the catalog, the engine, and two packs [[path, text], ...]: the other small files the page asks for while it starts, and the ones it
    asks for when a file opens. They are start-up packs by name, so the app and its manifest leave them out."""
    static, pre, names = out / "static", startup_packs.PREFIX, ("first", "open")
    for n in names:
        for old in static.glob(f"{pre}{n}-*.json"):
            old.unlink()
    packs = [p.relative_to(out).as_posix() for p in static.glob(pre + "*.json")]
    if not packs:
        return {}
    named = re.findall(r'(?:src|href)="(static/[^"?]+\.(?:js|css))"', (out / "index.html").read_text(encoding="utf-8"))
    alone = {"index.html", *named, "static/lang/en.js", "static/lang/en-resto.js", site_packs.ENGINE, *packs}
    start = site_packs.start_files(out) - {"static/" + n for n in startup_packs.members(static)} - alone
    opening = {p for n in site_packs.OPENING if (out / (p := f"static/{n}.js")).is_file()} | {p.relative_to(out).as_posix() for p in static.glob("wasm-*/manifest.json")}
    for n, group in zip(names, (start, opening - start - alone), strict=True):
        data = json.dumps([[p, (out / p).read_text(encoding="utf-8")] for p in sorted(group)], ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        name = f"static/{pre}{n}-{hashlib.sha256(data).hexdigest()[:16]}.json"
        (out / name).write_bytes(data)
        alone.add(name)
    return {p: hashlib.sha256((out / p).read_bytes()).hexdigest() for p in sorted(alone) if (out / p).is_file()}


def seal_sw(out: Path, packs: bool = False, old: Path | None = None) -> None:
    """Names the service worker's cache after the site as it will be published: writes `static/sw-manifest.json` ({app, commit, files: path -> SHA-256,
    nofill: the big ones and the packages a user downloads on request, fetched only when used} of every file the worker may cache) and puts `app`, a hash of those paths and hashes, into sw.js. Runs again after the parts (.wasm,
    packages) are in place (`--build-json`), so a change in any of them is a new cache and a cached file is always the right version.
    `packs`: also writes the packs an empty cache is filled from, and the differences from the modules in `old` (tools/site_packs.py)."""
    early = first_visit(out)
    # .nojekyll: GitHub Pages answers 404 for it, so a manifest listing it left the background fill failing for ever (no `.fill-done`, old caches kept)
    skip = ("sw.js", ".nojekyll", "static/manifest.json", "static/build.json", "static/sw-manifest.json")
    found = {p: h for p, h in file_hashes(out).items() if p not in skip and not p.startswith(("static/vendor/", "static/librerie/"))}
    files = {p: h["sha256"] for p, h in found.items()}
    nofill = sorted(p for p, h in found.items() if p.startswith(ON_REQUEST + LANG_SOURCES) or p in ("THIRD-PARTY-NOTICES.txt", *(p for p in early if "-first-" in p or "-open-" in p)) or h["size"] > 6_000_000)   # cached when used, not fetched ahead
    app = hashlib.sha1("".join(f"{p}\0{h}\n" for p, h in sorted(files.items())).encode()).hexdigest()[:10]
    commit = re.search(r'MZLAB_COMMIT = "([^"]*)"', (out / "static" / "version.js").read_text(encoding="utf-8")) if (out / "static" / "version.js").is_file() else None
    doc = {"app": app, "commit": commit.group(1) if commit else "", "files": files, "nofill": nofill}      # commit: what an open page knows of its own version
    fill = {p: h["size"] for p, h in found.items() if p not in set(nofill)}
    if packs and site_packs.build(out, fill, old):
        doc["packs"] = True
    (out / "static" / "sw-manifest.json").write_text(json.dumps(doc, indent=0, sort_keys=True), encoding="utf-8")
    text = (out / "sw.js").read_text(encoding="utf-8")
    sealed, n = re.subn(r'const APPV ?= ?"[^"]*";', f'const APPV = "{app}";', text)
    sealed, m = re.subn(r"const EARLY ?= ?\{[^}]*\};", f"const EARLY = {json.dumps(early)};", sealed)
    if n != 1 or early and m != 1:
        raise SystemExit("sw.js: no APPV or EARLY to seal")
    (out / "sw.js").write_text(sealed, encoding="utf-8")


def git_commit_date() -> str:
    """The commit date of HEAD as YYYY-MM-DD (not the clock: the same commit gives the same site), or "" outside a checkout."""
    try:
        import subprocess
        d = subprocess.run(["git", "show", "-s", "--format=%cs", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    except Exception:
        d = ""
    return d if re.fullmatch(r"\d{4}-\d{2}-\d{2}", d) else ""


def git_commit_time() -> int | None:
    """The commit time of HEAD in seconds since 1970 (not the clock: the same commit gives the same site), None outside a checkout."""
    try:
        import subprocess
        t = subprocess.run(["git", "show", "-s", "--format=%ct", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    except Exception:
        t = ""
    return int(t) if t.isdigit() else None


def git_commit() -> str:
    """The full 40-character commit of HEAD, or "dev" outside a checkout."""
    try:
        import subprocess
        c = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    except Exception:
        c = ""
    return c if re.fullmatch(r"[0-9a-f]{40}", c) else "dev"


def rustc_version() -> str | None:
    """`rustc -V` of the toolchain that builds the site, None when there is none."""
    try:
        import subprocess
        v = subprocess.run(["rustc", "-V"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    except Exception:
        v = ""
    return v or None


def lock_sha256() -> str | None:
    lock = ROOT / "Cargo.lock"
    return hashlib.sha256(lock.read_bytes()).hexdigest() if lock.is_file() else None


def write_build_json(out: Path, version: str, commit: str | None = None) -> None:
    """static/build.json: the exact build of the site, {commit, version, rustc, cargo_lock_sha256, modules}; `modules` maps the path (under static/) of every
    .wasm to its SHA-256 (the hashes of `file_hashes`), sorted (the third-party ones under vendor/, e.g. Ketcher's Indigo, are not engine modules). The .wasm files are built after this script in pages.yml, so
    `python3 tools/build_site.py --build-json` writes it again once they are in place."""
    static = out / "static"
    modules = {rel[len("static/"):]: h["sha256"] for rel, h in file_hashes(out).items() if rel.startswith("static/") and not rel.startswith("static/vendor/") and rel.endswith(".wasm")}
    doc = {"commit": commit or git_commit(), "version": version, "rustc": rustc_version(), "cargo_lock_sha256": lock_sha256(), "modules": dict(sorted(modules.items()))}
    (static / "build.json").write_text(json.dumps(doc, indent=1), encoding="utf-8")


def write_version_js(static: Path, release: bool) -> tuple[str, str]:
    """version.js (returns the version and the commit): program version, display version (the plain one for a release, else version+commit as the CLI prints it), commit and commit date."""
    commit = git_commit()
    ver_match = re.search(r'__version__\s*=\s*"([^"]+)"', (ROOT / "mzlab" / "__init__.py").read_text(encoding="utf-8"))
    ver = ver_match.group(1) if ver_match else "0.1.0"
    build = ver if release else f"{ver}+{commit[:7] if re.fullmatch('[0-9a-f]{40}', commit) else 'dev'}"
    # the DOI comes from the one place that holds it (cite.rs); the images the site downloads carry it
    doi = re.search(r'pub const DOI: Option<&str> = Some\("([^"]+)"\)', (ROOT / "crates" / "mzlab-core" / "src" / "cite.rs").read_text(encoding="utf-8"))
    (static / "version.js").write_text(f'window.MZLAB_VERSION = "{ver}";\nwindow.MZLAB_BUILD = "{build}";\nwindow.MZLAB_COMMIT = "{commit}";\nwindow.MZLAB_DATE = "{git_commit_date()}";\nwindow.MZLAB_DOI = "{doi.group(1) if doi else ""}";\n', encoding="utf-8")
    return ver, commit


SW_FIRST = '<script>try{if(!window.__TAURI__&&!/[?&]reset=/.test(location.search))navigator.serviceWorker.register("sw.js").catch(function(){})}catch(e){}</script>'


def join_sw(text: str, static: Path) -> str:
    """sw.js with the two scripts it imports inside: on a first visit each `importScripts` is a round trip before the worker can start."""
    for name in ("nomi.js", "sw-packs.js"):
        text, n = re.subn(r'try \{ importScripts\("static/' + re.escape(name) + r'["?][^\n]*\n', lambda m: (static / name).read_text(encoding="utf-8") + "\n", text)
        if n != 1:
            raise SystemExit(f"sw.js: importScripts of {name} not found")
    return text


def write_sw(out: Path) -> None:
    """sw.js at the root of the site, one shrunk file (`join_sw`), with the name of the cache of the big files."""
    static = out / "static"
    sw = (static / "sw.js").read_text(encoding="utf-8")
    (static / "sw.js").unlink()
    big = "v-" + hashlib.sha1(b"".join(f.name.encode() + f.read_bytes() for f in sorted((static / "vendor").rglob("*")) if f.is_file())).hexdigest()[:8]   # the content, not the size: a same-size change must not be served from the old cache
    (out / "sw.js").write_text(js_min.minify(join_sw(sw, static).replace("__BIG__", big)), encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=ROOT / "site")
    ap.add_argument("--release", action="store_true", help="a release build: MZLAB_BUILD is the plain version, else version+commit (X.Y.Z+abc1234, as the CLI and the app print it)")
    ap.add_argument("--build-json", action="store_true", help="only write static/build.json, seal the service worker and write the manifest again, once the .wasm files are in the site")
    ap.add_argument("--packs", action="store_true", help="with --build-json: also write the packs of the offline copy (tools/site_packs.py), for the published site")
    ap.add_argument("--old-modules", type=Path, help="with --packs: the .wasm modules of earlier versions, a folder each (tools/ci_old_modules.py), for the differences")
    a = ap.parse_args()
    out = a.out
    if a.build_json:
        ver = json.loads((out / "static" / "build.json").read_text(encoding="utf-8"))["version"]
        drop_unserved(out)
        write_build_json(out, ver)
        seal_sw(out, a.packs, a.old_modules)
        # LAST: the manifest hashes build.json and the .wasm files that were not there when the first one was written
        write_manifest(out, json.loads((out / "static" / "build.json").read_text(encoding="utf-8"))["commit"])
        return
    if out.exists():
        shutil.rmtree(out)
    static = out / "static"
    shutil.copytree(ROOT / "mzlab" / "web", static)
    bundle_lang(static)
    for lic in ("LICENSE", "THIRD-PARTY-LICENSES.md", "THIRD-PARTY-NOTICES.txt", "LEGAL.md", "llms.txt"):            # the licences travel with the site (Apache-2.0, BSD-3, MPL-2.0 ask for the notices); llms.txt is the summary for AI assistants
        if (ROOT / lic).exists():
            shutil.copy2(ROOT / lic, out / lic)
    # the page: same index.html, plus the bridge that answers api/... without a server
    html = (static / "index.html").read_text(encoding="utf-8")
    # right after telefono.js (it decides whether this is a phone: then the engine is not started at all)
    tel = '<script src="static/telefono.js"></script>'
    assert tel in html
    html = html.replace(tel, tel + '\n<script src="static/browser.js"></script>', 1)
    # and preloaded with the other head scripts: Chrome's early scan does not look past nomi.js, so each head script cost a round trip
    pre = '<link rel="preload" as="script" href="static/sito.js">'
    assert pre in html
    html = html.replace(pre, pre + '<link rel="preload" as="script" href="static/browser.js">', 1)
    # the service worker is asked for before anything else: what it fetches ahead for a first visit then starts two round trips earlier than from browser.js, which
    # does the rest (a second `register` of the same script gives the same registration). Not in a page that is being wiped (reset.js)
    head = '<html lang="en"><head><meta charset="utf-8">'
    assert head in html
    html = html.replace(head, head + SW_FIRST, 1)
    # the name in the title is written here, not by appname.js: the apps that build link previews do not run JavaScript
    html = re.sub(r"<title>[^<]*\{APP\}[^<]*</title>", lambda m: f"<title>{TITLE_TAG} · {APP_NAME}</title>", html, count=1)
    html = html.replace("{APP}", APP_NAME)      # the other placeholders (title attributes, the phone heading) too: crawlers read the page before appname.js runs
    html = html.replace("</head>", preview_tags() + "\n" + json_ld() + "\n</head>", 1)
    # installable app (PWA): manifest at the site root + theme colour; the local program does not use it
    html = html.replace("</head>", '<link rel="manifest" href="manifest.webmanifest"><meta name="theme-color" content="#ffffff"><meta name="apple-mobile-web-app-title" content="' + WEB_APP_NAME + '"></head>', 1)
    (out / "manifest.webmanifest").write_text(json.dumps(MANIFEST, ensure_ascii=False, indent=2), encoding="utf-8")
    (out / "index.html").write_text(html, encoding="utf-8")
    (static / "index.html").unlink()
    print("app style sheet: %d parts joined in static/app.css" % css_join.join_app_css(out))   # one render-blocking request, as before the split
    (out / ".nojekyll").write_text("", encoding="utf-8")
    write_sitemap(out)
    ver, commit = write_version_js(static, a.release)
    pack_mzfinder(static)
    # the catalog of assistant tools beside its page (the module `llm/` reads it on first use)
    shutil.copy2(ROOT / "docs" / "schemi" / "tools-1.json", static / "llm" / "tools-1.json")
    # the subset of the public demo (provider `mzlab-demo`), the catalog the proxy allows; and the one constant of its host
    shutil.copy2(ROOT / "docs" / "schemi" / "tools-demo-1.json", static / "llm" / "tools-demo-1.json")
    check_proxy_host(static)
    # the provider registry beside the transport: its iframe derives the origin each key may reach from it, never from the page
    shutil.copy2(ROOT / "crates" / "mzlab-llm" / "data" / "fornitori-1.json", static / "llm" / "fornitori-1.json")
    # the prompts and roles of the assistant's subagents: data fetched on request, the same bytes as in the crate
    shutil.copytree(ROOT / "crates" / "mzlab-llm" / "data" / "assist", static / "llm" / "assist")
    bad = python_files(out)
    if bad:
        raise SystemExit(f"the site must not carry Python: {bad[:5]}")
    # service worker at the site root (scope = the whole site): offline use after the first visit
    write_sw(out)
    kdir = static / "vendor" / "ketcher"
    if kdir.is_dir():
        kfiles = sorted(p for f in kdir.rglob("*") if f.is_file() and f.suffix.lower() in (".js", ".css", ".wasm")
                        and not (site_packs.DRAW + (p := f.relative_to(kdir).as_posix())).startswith(site_packs.ON_USE))
        (static / "ketcher-files.json").write_text(json.dumps(kfiles), encoding="utf-8")
    # comments and indentation are for the reader of the sources: the visitor downloads the scripts without them (the app copies this site; sw.js, at the root, is sealed by its text)
    before, after = js_min.shrink_site(static)
    print(f"scripts shrunk: {before / 1e6:.2f} MB -> {after / 1e6:.2f} MB")
    before, after = css_min.shrink_site(static)
    print(f"style sheets shrunk: {before / 1e3:.0f} KB -> {after / 1e3:.0f} KB")
    print("start-up packs: %d scripts in %d files, index.html +%d B" % startup_packs.pack_site(out))   # the classic start-up scripts also travel in packs (the files stay)
    seal_sw(out)
    write_build_json(out, ver, commit)
    write_manifest(out, commit)
    size = sum(f.stat().st_size for f in out.rglob("*") if f.is_file())
    print(f"site/ ready: {size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()

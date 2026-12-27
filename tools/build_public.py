"""Builds the public pages of mzLab (home, download, community, legal notes) into the site: static HTML, one stylesheet, one small script.

    python3 tools/build_public.py --out site     # what .github/workflows/pages.yml runs: /about/, /download/, /community/, /legal/ and /public/ beside the app
    python3 tools/build_public.py --check        # only the checks, nothing written

The app stays at the site root and the documentation at /docs/ (tools/build_manual.py); these pages are for people who do not know mzLab yet.
Sources of the look: docs/public/public.css (Slate theme, light and dark) and docs/public/public.js (picks the download card of the visitor's system).
/legal/ is LEGAL.md as a page: its address never changes, so the app and the CLI link to it and the file can move (tests/test_public_site.py).
The checks: no word the public pages never use (build_manual.WORDS), every local link and image exists, one title and one description per page.
"""
from __future__ import annotations

import argparse
import html
import re
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_manual  # noqa: E402
import manual_md  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "docs" / "public"
SITE, REPO, SUMMARY = build_manual.SITE, build_manual.REPO, build_manual.SUMMARY
RELEASE = REPO + "/releases/latest"
DOI = "https://doi.org/10.5281/zenodo.24946752"
# the installer script of the CLI; its name is built, not written, so the CI input filter (tools/ci_inputs.py) does not take the script and its tools as inputs of the site build
INSTALL_URL = "https://raw.githubusercontent.com/mzCommons/mzlab/main/tools/" + "install" + ".sh"
CSP = "default-src 'none'; style-src 'self'; img-src 'self' data:; script-src 'self'; base-uri 'none'; form-action 'none'"
SHOT = ("img/data-overview.png", "The Data view of mzLab with an example file: chromatogram, spectrum and file list.")

# (folder, menu label, <title>, description). The titles carry "mass spectrometry software": the name mzLab is also used by other projects.
PAGES = {
    "about": ("Home", "mzLab · Free mass spectrometry software", SUMMARY),
    "download": ("Download", "Download mzLab · Free mass spectrometry software",
                 "Download the mzLab desktop app for Windows, Mac or Linux, or the command-line tool. Or open mzLab in your browser with nothing to install."),
    "community": ("Community", "Community · mzLab mass spectrometry software",
                  "Ask a question, report a bug, suggest a feature or offer a file that mzLab cannot read. mzLab is free and open source, and it grows with its users."),
    "legal": ("Legal notes", "Legal notes · mzLab mass spectrometry software",
              "What mzLab is for, what it sends over the network, the terms for the files you share, and the trademarks of the instrument makers."),
}
MENU = ["about", "download", "community"]      # the legal notes are in the footer


def urls() -> list[str]:
    """The addresses of the public pages, for sitemap.xml."""
    return [f"{SITE}{name}/" for name in PAGES]


def e(text: str) -> str:
    return html.escape(text, quote=True)


def link(href: str, text: str, cls: str = "") -> str:
    ext = ' rel="noopener"' if href.startswith("http") else ""
    return f'<a{f" class={chr(34)}{cls}{chr(34)}" if cls else ""} href="{e(href)}"{ext}>{text}</a>'


def card(title: str, body: str, *, ident: str = "", extra: str = "") -> str:
    return f'<article class="card"{f" id={chr(34)}{ident}{chr(34)}" if ident else ""}><h3>{title}{extra}</h3>{body}</article>'


def page(name: str, body: str) -> str:
    label, title, desc = PAGES[name]
    nav = "".join(f'<li><a href="../{n}/"{" aria-current=page" if n == name else ""}>{PAGES[n][0]}</a></li>' for n in MENU)
    nav += f'<li><a href="{SITE}docs/">Documentation</a></li>'
    img = SITE + "static/anteprima.png?v=3"
    meta = [("name", "description", desc), ("property", "og:type", "website"), ("property", "og:site_name", "mzLab"), ("property", "og:url", f"{SITE}{name}/"),
            ("property", "og:title", title), ("property", "og:description", desc), ("property", "og:image", img),
            ("name", "twitter:card", "summary_large_image"), ("name", "twitter:title", title), ("name", "twitter:description", desc), ("name", "twitter:image", img)]
    tags = "\n".join(f'<meta {k}="{n}" content="{e(v)}">' for k, n, v in meta)
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="{CSP}">
<title>{e(title)}</title>
{tags}
<link rel="canonical" href="{SITE}{name}/">
<link rel="icon" href="../static/app-icon.svg">
<link rel="stylesheet" href="../public/public.css">
<script src="../public/public.js" defer></script>
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<header class="top">
<a class="brand" href="../about/"><img src="../static/logo-64.png" alt="" width="32" height="32"><span>mzLab</span></a>
<nav aria-label="Main"><ul>{nav}</ul></nav>
<a class="button primary" href="{SITE}">Open mzLab</a>
</header>
<main id="main">
{body}
</main>
<footer>
<p>mzLab is free software under the {link(REPO + "/blob/main/LICENSE", "MIT license")}. It is an independent project, not tied to any instrument maker. <a href="../legal/"{" aria-current=page" if name == "legal" else ""}>Legal notes</a> · {link(SITE + "docs/about/privacy.html", "Privacy")} · {link(REPO, "Source code")}</p>
<p>Please cite mzLab when you use it: {link(DOI, "10.5281/zenodo.24946752")}.</p>
</footer>
</body>
</html>
"""


def home() -> str:
    ways = "".join([
        card("In your browser", "<p>Open the page and drop your files on it. There is nothing to install, and it works offline after the first visit.</p>"
             f"<p>{link(SITE, 'Open mzLab')}</p>"),
        card("As a desktop app", "<p>Windows, Mac and Linux. It opens large files faster and works with no internet.</p>"
             f"<p>{link('../download/', 'Download')}</p>"),
        card("From the command line", "<p><code>mzlab-cli</code> runs every function in a script. It writes JSON and CSV, and AI assistants use the same commands through MCP.</p>"
             f"<p>{link(SITE + 'docs/cli/index.html', 'Command-line guide')}</p>"),
    ])
    what = "".join([
        card("Look at your data", "<p>Chromatograms, mass spectra, extracted ions and the RT-m/z map, for one file or many files side by side.</p>"),
        card("Quantify MRM data", "<p>Integrate peaks of triple-quadrupole runs, build calibration curves and write the tables to Excel.</p>"),
        card("Screen high-resolution data", "<p>Look for features without a target list. Get candidate formulas and isotope patterns for each m/z.</p>"),
        card("Search spectral libraries", "<p>Search MS² spectra in free public libraries that mzLab filters and repacks, or in your own library.</p>"),
        card("Draw molecules", "<p>The built-in Ketcher editor shows the formula and mass under each structure and the Δm above each arrow.</p>"),
        card("Work with scripts and AI assistants", "<p>Every function is also a command with <code>--json</code> output and fixed exit codes. An MCP server gives the same commands to assistants such as Claude.</p>"),
    ])
    makers = ("<tr><th scope=row>Thermo</th><td><code>.raw</code></td></tr><tr><th scope=row>SCIEX</th><td><code>.wiff</code> with <code>.wiff.scan</code></td></tr>"
              "<tr><th scope=row>Agilent</th><td><code>.D</code> folders</td></tr><tr><th scope=row>Waters</th><td><code>.raw</code> folders</td></tr>"
              "<tr><th scope=row>Shimadzu</th><td><code>.lcd</code>, <code>.qgd</code>, <code>.gcd</code></td></tr><tr><th scope=row>Bruker</th><td><code>.d</code> folders</td></tr>"
              "<tr><th scope=row>Open formats</th><td><code>.mzML</code>, <code>.mzXML</code>, <code>.cdf</code></td></tr>")
    return f"""<section class="hero">
<div class="hero-text">
<h1>Free mass spectrometry software</h1>
<p class="lead">mzLab opens the files of LC-MS and GC-MS instruments, and draws, integrates and searches them. It runs in your browser, as a desktop app and from the command line. Your files stay on your computer.</p>
<p class="actions">{link(SITE, "Open mzLab in your browser", "button primary")}{link("../download/", "Download the app", "button")}</p>
<p class="small">Free and open source, MIT license. No account, no tracking.</p>
</div>
<figure><img src="../public/{SHOT[0]}" alt="{e(SHOT[1])}" width="1400" height="900"></figure>
</section>
<section>
<h2>What you can do</h2>
<div class="grid">{what}</div>
</section>
<section>
<h2>Three ways to run it</h2>
<p>One engine, written in Rust, does all the calculation. The three ways give the same results.</p>
<div class="grid three">{ways}</div>
</section>
<section class="split">
<div>
<h2>It opens your files as they are</h2>
<p>mzLab reads the raw files of the main instrument makers with no vendor software and no vendor library. You do not have to convert them first.</p>
<p>{link(REPO + "/blob/main/docs/reader-coverage.md", "Which models were tried, and how well")} · {link(SITE + "docs/files/formats.html", "File formats")}</p>
</div>
<div class="tw"><table><caption class="sr">Files mzLab opens</caption><thead><tr><th scope="col">Maker</th><th scope="col">Files</th></tr></thead><tbody>{makers}</tbody></table></div>
</section>
<section class="split">
<div>
<h2>Your files stay with you</h2>
<p>The browser reads your files and does the calculation on your computer. mzLab sends no file to any server.</p>
</div>
<div>
<h2>You check every result</h2>
<p>Each result shows its parameters, scores and errors. mzLab logs each automatic choice, so you can check it. {link(SITE + "docs/about/limits.html", "Known limits")}</p>
</div>
</section>
<section class="band">
<h2>Start here</h2>
<p class="actions">{link(SITE + "docs/", "Read the documentation", "button")}{link(SITE + "docs/guides/index.html", "Follow a guide", "button")}{link("../community/", "Join the community", "button")}</p>
</section>"""


def asset_names(path: Path | None) -> list[str] | None:
    """The file names of the latest release, one per line (pages.yml writes them); None when there is no list (local build, tests)."""
    if path is None:
        return None
    return [n.strip() for n in path.read_text(encoding="utf-8").splitlines() if n.strip()]


def pick(assets: list[str], tail: str) -> str | None:
    """The release file `mzLab-<version>-<tail>`; None if the release has none."""
    return next((n for n in assets if re.fullmatch(r"mzLab-[0-9][^/]*-" + re.escape(tail), n)), None)


def download(assets: list[str] | None = None) -> str:
    def dl(ident: str, title: str, files: list[str], note: str) -> str:
        if assets is None:
            items = "".join(f"<li><code>{f}</code></li>" for f in files)
            return card(title, f"<ul>{items}</ul><p>{note}</p><p>{link(RELEASE, 'Get the files', 'button')}</p>", ident=ident,
                        extra='<span class="you">Your system</span>')
        # the file names carry the version: with the real list each file is a direct link, and a file the release lacks falls back to the release page
        items = ""
        for f in files:
            real = pick(assets, f.replace("mzLab-VERSION-", ""))
            items += f"<li>{link(f'{REPO}/releases/latest/download/{real}', f'<code>{real}</code>')}</li>" if real else \
                f"<li><code>{f}</code> (see the {link(RELEASE, 'release page')})</li>"
        return card(title, f"<ul>{items}</ul><p>{note}</p>", ident=ident, extra='<span class="you">Your system</span>')
    cards = "".join([
        dl("dl-win", "Windows", ["mzLab-VERSION-Windows.exe", "mzLab-VERSION-Windows-ARM64.exe"],
           "The first file is for Intel and AMD. The second is for ARM PCs such as Snapdragon."),
        dl("dl-mac", "Mac", ["mzLab-VERSION-Mac.dmg"], "One file for Apple silicon and Intel."),
        dl("dl-linux", "Linux", ["mzLab-VERSION-Linux.AppImage", "mzLab-VERSION-Linux.deb"],
           "For Intel and AMD (x86_64). On Linux ARM64 use the browser or the command line."),
    ])
    # the compressed copy (a third of the size) only where the latest release lists it: a link to a missing file answers 404
    systems = [("linux-x86_64", ".tar.xz", "Linux, Intel and AMD"), ("linux-aarch64", ".tar.xz", "Linux, ARM64"), ("macos-aarch64", ".tar.xz", "Mac, Apple silicon"),
               ("macos-x86_64", ".tar.xz", "Mac, Intel"), ("windows-x86_64", ".zip", "Windows, Intel and AMD"), ("windows-aarch64", ".zip", "Windows, ARM64")]
    packed = [f"mzlab-cli-{s}{ext}" in (assets or []) for s, ext, _ in systems]
    cli = ""
    for (s, ext, title), small in zip(systems, packed):
        n = f"mzlab-cli-{s}" + (ext if small else ".exe" if ext == ".zip" else "")
        cli += f"<li>{link(f'{REPO}/releases/latest/download/{n}', f'<code>{n}</code>')}: {title}</li>"
    unpack = "<p>Unpack the file: <code>tar -xf FILE.tar.xz</code> on Linux and Mac, «Extract all» on Windows. You get one program, <code>mzlab-cli</code>.</p>\n" if any(packed) else ""
    return f"""<section>
<h1>Download mzLab</h1>
<p class="lead">You do not have to install anything: {link(SITE, "open mzLab in your browser")}. Install the desktop app to open large files faster and to work with no internet.</p>
<p class="here" data-os-line hidden>Your system looks like <strong data-os-name></strong>. <span data-os-hint></span></p>
</section>
<section>
<h2>Desktop app</h2>
{"<p>Pick the file for your system.</p>" if assets is not None else f'<p>Open the {link(RELEASE, "latest release")} and pick the file for your system. Replace VERSION with the version number you see there.</p>'}
<div class="grid three">{cards}</div>
<p class="small">Each release also lists <code>SHA256SUMS</code>, the checksum of every file.</p>
</section>
<section>
<h2>Command line</h2>
<p><code>mzlab-cli</code> needs no app. On Linux and Mac, one line installs it in <code>~/.local/bin</code> and checks the checksum:</p>
<pre><code>curl -fsSL {INSTALL_URL} | sh</code></pre>
<p>Or download the file for your system:</p>
<ul>{cli}</ul>
{unpack}<p>On Windows, compare the checksum with <code>Get-FileHash</code>. A file saved with a Mac browser needs <code>xattr -d com.apple.quarantine FILE</code> once.</p>
</section>
<section>
<h2>AI assistants</h2>
<p>Each release has one <code>mzlab-mcp-VERSION-SYSTEM.mcpb</code> bundle for Claude Desktop. It gives the assistant the mzLab commands and nothing else: no network, no deletion. {link(SITE + "docs/cli/mcp.html", "How to set it up")}</p>
</section>
<section>
<h2>The first start</h2>
<p>The installers are not signed yet, so the system asks for your confirmation the first time. Do this only for a file from the official release page.</p>
<ul>
<li><strong>Windows:</strong> if you see «Windows protected your PC», choose «More info», then «Run anyway».</li>
<li><strong>Mac:</strong> open the <code>.dmg</code> and drag mzLab to Applications. Open it. If the Mac blocks it, choose «Open Anyway» in System Settings, Privacy &amp; Security. If the Mac says the app is damaged, {link(REPO + "/blob/main/docs/users/download.md#open-the-app-on-a-mac-unsigned", "check the file, then follow step 4")}.</li>
<li><strong>Linux:</strong> run <code>chmod +x</code> on the AppImage, then start it. Or install the <code>.deb</code> with your package manager.</li>
</ul>
<p>The app checks for updates when it starts. Your files never leave your computer. {link(SITE + "docs/start/open.html", "More about opening mzLab")}</p>
</section>"""


def community() -> str:
    d = REPO + "/discussions"
    new = REPO + "/issues/new?template="
    cards = "".join([
        card("Ask or share an idea", f"<p>Questions, ideas and show-and-tell.</p><p>{link(d, 'GitHub Discussions', 'button')}</p>"),
        card("Report a bug", f"<p>Say what you did, what you expected and what happened. The form asks for the rest.</p><p>{link(new + 'bug.yml', 'Report a bug', 'button')}</p>"),
        card("Suggest a feature", f"<p>Tell us the task you cannot do today.</p><p>{link(new + 'suggestion.yml', 'Suggest a feature', 'button')}</p>"),
        card("Offer a file", "<p>mzLab learns a format from real files. If it cannot read your file, or reads it wrong, send it so the next version works for everyone. "
             "A file in the form becomes public under CC0. For a private file, write in the «Offer files» discussion first.</p>"
             f"<p>{link(new + 'file-offer.yml', 'Offer a file', 'button')} {link(REPO + '/blob/main/docs/users/send-files.md', 'What we need')}</p>"),
        card("Try it in your lab", f"<p>Take 30 minutes, one task you know, one of your own files. Then tell us what worked and what did not.</p><p>{link(REPO + '/blob/main/docs/users/trial.md', 'Read the trial', 'button')}</p>"),
        card("Teach with it", f"<p>Short guides for students and for teachers. Nothing to install: it runs in the browser.</p><p>{link(REPO + '/blob/main/docs/users/teachers.md', 'For teachers')} · {link(REPO + '/blob/main/docs/users/students.md', 'For students')}</p>"),
    ])
    return f"""<section>
<h1>Community</h1>
<p class="lead">mzLab is free and open source. It gets better when people tell us what their instruments and their work need. You do not have to write code to help.</p>
<div class="grid">{cards}</div>
</section>
<section class="split">
<div>
<h2>Write code or documentation</h2>
<p>Read {link(REPO + "/blob/main/.github/CONTRIBUTING.md", "how to contribute")} first. We follow a {link(REPO + "/blob/main/.github/CODE_OF_CONDUCT.md", "code of conduct")}. A security problem goes to the {link(REPO + "/security/advisories/new", "private form")}, not to a public issue.</p>
</div>
<div>
<h2>Thanks</h2>
<p>People who shared files are on the {link(REPO + "/blob/main/docs/community/thanks.md", "thanks page")}.</p>
<h2>Cite mzLab</h2>
<p>If you publish results from mzLab, {link(SITE + "docs/about/cite.html", "please cite it")}. DOI: {link(DOI, "10.5281/zenodo.24946752")}.</p>
</div>
</section>"""


def legal() -> str:
    """LEGAL.md as a page. Its links to files of the repository open on GitHub; a missing file stops the build."""
    def repo_link(m: re.Match) -> str:
        path = m[1].partition("#")[0]
        if not (ROOT / path).exists():
            raise FileNotFoundError(f"LEGAL.md links to a missing file: {path}")
        return f"]({REPO}/blob/main/{m[1]})"
    text = (ROOT / "LEGAL.md").read_text(encoding="utf-8")
    _, body, _, _ = manual_md.render(re.sub(r"\]\((?![a-z]+:|#)([^)\s]+)\)", repo_link, text))
    return f'<section class="prose">\n{body}\n</section>'


BODY = {"about": home, "download": download, "community": community, "legal": legal}
FILES = ("public.css", "public.js")


def check(pages: dict[str, str]) -> list[str]:
    problems = []
    for name, text in pages.items():
        for n, line in enumerate(re.sub(r"<[^>]+>", " ", text).splitlines(), 1):
            for rx, why in build_manual.WORDS:
                if rx.search(line):
                    problems.append(f"{name}: {why}: {line.strip()[:80]}")
        if len(PAGES[name][2]) > 200:
            problems.append(f"{name}: description over 200 characters")
        if not re.search(r"<h1[ >]", text):
            problems.append(f"{name}: no h1")
        if len(re.findall(r"<h1[ >]", text)) != 1:
            problems.append(f"{name}: more than one h1")
    for f in FILES:
        if not (SRC / f).is_file():
            problems.append(f"docs/public/{f} is missing")
    if not (build_manual.SRC / SHOT[0]).is_file():
        problems.append(f"docs/manual/{SHOT[0]} is missing")
    return problems


def build(out: Path | None, assets: list[str] | None = None) -> list[str]:
    pages = {name: page(name, download(assets) if name == "download" else BODY[name]()) for name in PAGES}
    problems = check(pages)
    if out is None or problems:
        return problems
    for name, text in pages.items():
        (out / name).mkdir(parents=True, exist_ok=True)
        (out / name / "index.html").write_text(text, encoding="utf-8")
    assets = out / "public"
    if assets.exists():
        shutil.rmtree(assets)
    (assets / "img").mkdir(parents=True)
    for f in FILES:
        shutil.copyfile(SRC / f, assets / f)
    shutil.copyfile(build_manual.SRC / SHOT[0], assets / SHOT[0])
    return []


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", type=Path, help="site folder (e.g. site)")
    ap.add_argument("--assets", type=Path, help="text file with the file names of the latest release, one per line: the download page links straight to them")
    ap.add_argument("--check", action="store_true", help="only check, write nothing")
    a = ap.parse_args()
    if not a.check and a.out is None:
        ap.error("give --out DIR or --check")
    problems = build(None if a.check else a.out, asset_names(a.assets))
    for line in problems:
        print(line, file=sys.stderr)
    if problems:
        print(f"{len(problems)} problem(s) in the public pages", file=sys.stderr)
        return 1
    print("public pages: ok" if a.check else f"public pages written to {a.out}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

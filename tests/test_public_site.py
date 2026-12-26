"""The public pages (tools/build_public.py): they build, carry the words the public site must have and none it must not, are in the sitemap and in the workflow."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_manual  # noqa: E402
import build_public  # noqa: E402

NEVER = re.compile(r"\bunito\b|universit|thermorawfile|mzmine|ms-dial|\bxcms\b|openms|proteowizard|better than|faster than|\bflow\b", re.I)
NEVER_LEGAL = re.compile(r"\bunito\b|thermorawfile|better than|faster than", re.I)      # the legal notes must name the authors and the licenses of the data they credit


def test_sources_are_clean():
    assert build_public.build(None) == []


def test_build_writes_every_page_and_asset(tmp_path):
    assert build_public.build(tmp_path) == []
    for name in build_public.PAGES:
        text = (tmp_path / name / "index.html").read_text(encoding="utf-8")
        assert not re.search(r"<script(?![^>]*\bsrc=)", text) and "script-src 'self'" in text, name
        never = NEVER_LEGAL if name == "legal" else NEVER
        assert not never.search(re.sub(r"<[^>]+>", " ", text)), (name, never.search(text))
        for href in re.findall(r'(?:href|src)="(\.\./[^"#?]+)"', text):
            if href.startswith("../static/"):
                continue          # the program's own files (icon, logo, preview picture): the site build puts them there
            assert (tmp_path / name / href).resolve().is_file() or (tmp_path / name / href).resolve().is_dir(), (name, href)
    for f in ("public/public.css", "public/public.js", "public/img/data-overview.png"):
        assert (tmp_path / f).is_file(), f


def test_titles_and_descriptions():
    for name, (_, title, desc) in build_public.PAGES.items():
        assert "mass spectrometry" in title.lower(), name
        assert 60 <= len(desc) <= 200, (name, len(desc))
    assert build_public.PAGES["about"][2] == build_manual.SUMMARY, "the home page says what the site and the docs home say"
    assert len({t for _, t, _ in build_public.PAGES.values()}) == len(build_public.PAGES)


def test_the_download_page_lists_every_file_the_release_makes():
    text = build_public.download()
    release = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
    for tail in ("Windows.exe", "Windows-ARM64.exe", "Mac.dmg", "Linux.AppImage", "Linux.deb"):
        assert f"mzLab-VERSION-{tail}" in text and f'"${{p}}{tail}"' in release, tail
    for cli in re.findall(r'mzlab-cli-(?:linux|macos|windows)-[a-z0-9_]+(?:\.exe)?', text):
        assert cli in release, cli


def test_the_pages_are_in_the_sitemap_and_the_workflow(tmp_path):
    import build_site
    build_site.write_sitemap(tmp_path)
    xml = (tmp_path / "sitemap.xml").read_text(encoding="utf-8")
    for url in build_public.urls():
        assert f"<loc>{url}</loc>" in xml
    assert "tools/build_public.py --out site" in (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")


def test_the_docs_header_links_the_public_pages():
    html = build_manual.page_html("index.md", "T", "", [], [], [("T", "index.md")])
    for name in build_public.MENU:
        assert f'href="{build_public.SITE}{name}/"' in html


def test_the_legal_page_is_the_whole_of_legal_md_and_every_link_works():
    page = build_public.legal()
    source = (ROOT / "LEGAL.md").read_text(encoding="utf-8")
    heads = re.findall(r"^## (.+)$", source, re.M)
    assert len(heads) >= 7 and re.findall(r"<h2 id=[^>]+>(.+?)</h2>", page) == heads
    assert page.count("<li>") == len(re.findall(r"^- ", source, re.M))
    assert 'id="files-you-share"' in page
    assert all(h.startswith(("https://", "#")) for h in re.findall(r'href="([^"]+)"', page))
    text = re.sub(r"<[^>]+>", "", page)
    assert "](" not in text and "**" not in text and "`" not in text, "Markdown left in the page"


def test_the_app_and_the_cli_link_to_the_legal_page_of_the_site():
    """Never to LEGAL.md on GitHub: an installed version keeps its link for years, and the file may move."""
    url = build_public.SITE + "legal/"
    assert url in build_public.urls()
    assert f'pub const LEGAL: &str = "{url}";' in (ROOT / "crates/mzlab-cli/src/citation.rs").read_text(encoding="utf-8")
    assert f'href="{url}"' in (ROOT / "mzlab/web/help-about.js").read_text(encoding="utf-8")
    assert "blob/main/LEGAL.md" not in "".join(build_public.page(n, "") for n in build_public.PAGES)


ASSETS = ["mzLab-1.2.3-Windows.exe", "mzLab-1.2.3-Mac.dmg", "mzLab-1.2.3-Linux.AppImage", "mzLab-1.2.3-Linux.deb", "SHA256SUMS"]


def test_the_download_page_links_straight_to_the_release_files():
    text = build_public.download(ASSETS)
    base = build_public.REPO + "/releases/latest/download/"
    for name in ASSETS[:4]:
        assert f'href="{base}{name}"' in text, name
    # Windows ARM64 is not in this release: the card names the file and points to the release page
    assert "mzLab-VERSION-Windows-ARM64.exe" in text and "release page" in text
    assert "Replace VERSION" not in text


def test_the_compressed_cli_is_linked_only_when_the_release_has_it():
    base = build_public.REPO + "/releases/latest/download/mzlab-cli-"
    for text in (build_public.download(), build_public.download(ASSETS)):
        assert f'href="{base}linux-x86_64"' in text and f'href="{base}windows-x86_64.exe"' in text
        assert "tar -xf" not in text and ".tar.xz" not in text and f"{base}windows-x86_64.zip" not in text
    text = build_public.download([*ASSETS, "mzlab-cli-linux-x86_64.tar.xz", "mzlab-cli-windows-x86_64.zip"])
    assert f'href="{base}linux-x86_64.tar.xz"' in text and f'href="{base}windows-x86_64.zip"' in text and "tar -xf" in text
    assert f'href="{base}linux-x86_64"' not in text and f'href="{base}windows-x86_64.exe"' not in text
    # a system whose compressed copy is missing keeps the plain file
    assert f'href="{base}macos-aarch64"' in text and f'href="{base}windows-aarch64.exe"' in text


def test_the_download_page_without_a_file_list_keeps_the_release_links():
    text = build_public.download()
    assert text == build_public.download(None) and "Replace VERSION" in text and "/releases/latest/download/mzLab-" not in text


def test_the_workflows_pass_the_file_list_and_rebuild_after_a_release(tmp_path):
    pages = (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")
    assert "--assets" in pages and "releases/latest" in pages
    release = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
    assert "gh workflow run pages.yml" in release
    f = tmp_path / "a.txt"
    f.write_text("\n".join(ASSETS) + "\n", encoding="utf-8")
    assert build_public.asset_names(f) == ASSETS and build_public.asset_names(None) is None
    assert build_public.build(None, ASSETS) == []

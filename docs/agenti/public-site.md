# Public pages (home, download, community, legal notes)

The pages for people who do not know mzLab yet, published beside the app (which stays at the site root) and the documentation (`/docs/`).

## Files
- `tools/build_public.py`: writes `site/about/`, `site/download/`, `site/community/`, `site/legal/` and `site/public/` (CSS, script, one screenshot copied from `docs/manual/img/`). `--check` only checks. The text of the first three pages lives in this file as Python strings; pages.yml runs it after `build_manual.py`.
- `docs/public/public.css`: the Slate theme (light and dark) of the pages. No web font. Buttons and nav links are 44 px tall.
- `docs/public/public.js`: sets `html[data-os]` from the browser's platform text. CSS puts the matching card of the download page first and shows its «Your system» badge; with no script all cards stay in the same order.
- `tools/build_site.py` `write_sitemap`: lists the pages (from `build_public.urls()`); `tools/build_manual.py` puts Home, Download and Community in the docs header.
- `/legal/` is `LEGAL.md` turned into a page (`manual_md.render`), linked from the footer, the About box and `mzlab-cli --version`. Installed versions keep this address: never change it. Versions up to 1.3.0 link to `blob/main/LEGAL.md`, so that file stays where it is too.

## Rules
- Titles end with "mass spectrometry software" (the name mzLab is shared with other projects). No university name, no other software named, no third-party reader crate; `build_manual.WORDS` is checked on every page.
- CSP is a meta tag: `script-src 'self'`, no inline script, no request outside the site. Test: `tests_e2e/e2e_public_site.py` (builds the pages itself; sizes from 360 to 1440 px, tablets in both orientations, four user agents, no script, axe) and `tests/test_public_site.py`.
- File names of the app carry the version (`mzLab-<version>-Windows.exe`), so pages.yml reads the asset names of the latest release (`gh api`, REST) and passes them with `--assets FILE`: each card then links straight to `releases/latest/download/<file>`, and a file the release lacks points to the release page. With no list (local build, tests) the cards link to the release page. release.yml starts pages.yml after it publishes, so the names never lag. The CLI files have fixed names and link straight to `releases/latest/download/`.
- Never change the address of the app or of an indexed page: the pages are new, nothing moves.

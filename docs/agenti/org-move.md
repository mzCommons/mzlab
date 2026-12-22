# The move to the mzCommons organization

The repository moved from `Freeesta/mzlab` to `mzCommons/mzlab` on 14 December 2026. This page says what the code still does for the old address and what must stay.

## What the code does
- **Two sites.** `update.rs` has `SITES = [SITE_NEW, SITE_OLD]`. The first that answers is kept for the whole update. The old address shows the notice page, so the new one is used.
- **Two release APIs.** `release::check_any` asks `mzCommons/mzlab` first, then `Freeesta/mzlab`.
- **Two updater endpoints** in `tauri.conf.json` (new first). The native updater falls back to the next one.
- **Download hosts** allow `mzcommons.github.io`.
- **Notice page** for the old address: `tools/moved_stub/` (see below).

## Known losses (cannot be fixed from this repo)
- **Apps built before the move was prepared** ask `api.github.com/repos/Freeesta/mzlab`. GitHub answers with a redirect they do not follow, so they never see a new release. They keep working with their embedded web part. Users must install the new app by hand.
- **Site data.** OPFS, IndexedDB and localStorage belong to the origin. `mzcommons.github.io` cannot read what `freeesta.github.io` saved. The notice page has "Save a copy of my work" (shown only when that browser holds some): the user drops the file on the new site, which restores it (`export-data.md`). Until 22 December 2026 the notice sent users to a Settings group that no longer existed.
- **Pages is not redirected** by the transfer: the notice page serves the old path `freeesta.github.io/mzlab/`.

## Notice page at the old address
Pages for a user site serves the path `/mzlab/` from the repository `Freeesta/Freeesta.github.io`. The files are a copy of `tools/moved_stub/*` (with `.nojekyll`) in its folder `mzlab/`; `404.html` is the same notice. `sw.js` replaces the old service worker: it unregisters itself and reloads the open pages. After an edit of `tools/moved_stub/`, copy the files there again.

## Do not
- Create `Freeesta/mzlab` again: it deletes the git and web redirects.
- Change the app id `io.github.freeesta.mzlab`: installed apps would lose their data.
- Remove `SITE_OLD`, `API` or the old updater endpoint while old apps are in use.

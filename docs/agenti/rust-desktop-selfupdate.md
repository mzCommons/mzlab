# Desktop app: installing a new version of itself

The app installs a new release with the Tauri updater (`tauri-plugin-updater`, feature `app`), checked with the project's own updater key (minisign, not Apple or Microsoft signing). Owner's choice. The web part has its own update (`update.rs`); this page is about the binary.

## What happens
- **Check** (`selfupdate_check {silent}`, `src/selfupdate_app.rs`): `latest.json` at `releases/latest/download/` (endpoint in `tauri.conf.json`). Answers `newer` + `version`, `none`, `skipped` (a silent check of a version that already failed to start here), `error` + `detail`, or `off`. `off` = no public key compiled in, or a bundle that does not update in place (`.deb`, a binary from `target/`): the page then asks `release_check` and shows the old notice with its download link.
- **Page** (`release()` of `aggiorna.js`, at start and from «Check for updates»): the «New version X available» notice gets «Install and relaunch»; progress from `selfupdate-progress {bytes,total}`. Texts `selfupdate.*`. An older binary has no command: the notice falls back to the link.
- **Background download** (`selfupdate_prefetch`, `src/selfupdate_app.rs`; files `src/selfupdate_pending.rs`): after the check finds a newer version the page asks for it (always, no switch since 9 Dec 2026, an old `qqq.bg.off` is dropped at load; held while Light mode is on, `light-mode.md`, then the install click downloads). One download at a time; the bytes are checked
  with `Update::verify` (same key and signed-version rule) and kept as `selfupdate/pending/<version>.bin` + `.json` (size), written as `.part` and renamed, other versions deleted. Events `selfupdate-progress {bytes,total}` (real bar) and `selfupdate-ready {version}`; each download is logged in
  `selfupdate/log`. An interrupted download restarts from zero at the next check (the updater API has no range request). Closing the box keeps the file. App only: the site updates through its service worker.
- **Install** (`selfupdate_install`): download, signature checked with the compiled key and `requireSignedVersion` (the signature must name the version announced in `latest.json`, so an old signed file cannot be replayed as new), (a valid kept file from the background download is used instead of a
  new download; a bad or partial one is deleted and downloaded again), then the safety net, then the install of the plugin. macOS: the `.app` from `Mac.app.tar.gz` (extracted by the app: no quarantine flag, so no Gatekeeper prompt). Windows: the NSIS `.exe` in passive mode (downloaded by the app: no
  SmartScreen prompt), which closes and restarts the app. Linux: the AppImage file is replaced.
- **macOS keeps the Dock icon** (`src/selfupdate_swap.rs`): only `Contents/` is exchanged inside the installed `.app` (`renamex_np` swap), so the folder keeps its path and file ID. The updater plugin swaps the whole `.app`: the Dock, which follows a bundle by file ID, then lost the icon kept by the user and showed a second one for the new version (issue #6154).
  The archive may hold only folders and plain files; any other entry (a link, a device) or a path that leaves the app stops the update, also for the plugin. A framework in the bundle would bring links: change `unpack` first.
  A new bundle whose `CFBundleIdentifier` differs, or that holds more than `Contents/`, is refused and the plugin installs as before; so does any failure before the swap. The return to the previous version swaps `Contents/` too. `selfupdate/log` notes the identifier and the folder ID before and after. Windows (installer in place) and Linux (AppImage replaced at the same path) keep their path, so they need no such step.
- **Running jobs** (`src/busy.rs`, `src/selfupdate_wait.rs`, `aggiorna-lavori.js`): `selfupdate_busy` counts conversions, index builds,
  Flow runs (`flow/run`) and feature detections (`feat/detect`, `feat/align`, untargeted). With some running the page asks
  «Wait and install when done» (`selfupdate_install_when_idle`: installs by itself when the last ends; `selfupdate_wait_cancel`),
  «Install now (stops N jobs)» (`selfupdate_install_now`) or «Later»; each choice goes to `selfupdate/log`. Open files return through
  the store (`files.json`), as after any restart. Live Flow (`flow/live/*`) is not counted.
- **Install at close** (`src/selfupdate_quit.rs`, on by default, no setting; the file `selfupdate/no-install-on-quit` turns it off):
  on the first exit request, with a verified kept download and no job running, `install(app, true)`
  swaps the unit and writes a trial with `quit: true`; no watcher starts and nothing is downloaded at close. The user starts the new
  version; `setup` asks the old copy (first thing, via `selfupdate::guard_wanted`; `probe` repeats it as a no-op) to run `--selfupdate-guard <dir> <pid>` (`selfupdate::guard`: keep on confirmation, else kill
  the pid, restore, start the previous version, `rolled.json`). Caught: a start that fails in `setup` or while the window is built. Not caught: a binary that dies before `setup` (loader error, panic in `main` before the builder runs): nothing of the new version runs, and a watcher cannot see a launch that ends in milliseconds without a launcher in front of the unit.
- **Safety net** (`src/selfupdate.rs`, data folder `selfupdate/`): the current unit (`.app`, AppImage, `.exe`) is copied to `prev/`; that copy is started as the watcher (`mzlab --selfupdate-watch <dir>`, no window). It waits for the old process to end (its stdin pipe closes), starts the new version (on Windows the installer does) and waits up to 180 s for the confirmation.
- **Confirmation**: the new version's window is asked once a second whether `window.MZLAB_LR` is set (`probe`, script injected from Rust, so any web part works); the page answers with `selfupdate_ok` → `ok`. Confirmed: `prev/` and `trial.json` go.
- **Return**: not confirmed (closed, crashed or out of time) = the new version is stopped, the copy is put back (`<unit>.bad` first, removed after), the previous version starts and `rolled.json` records it; the page says so once (`selfupdate.rolled`) and the silent check skips that version (a manual check still offers it). Every step goes to `selfupdate/watch.log` with a timestamp.
- Network: only the updater (reqwest, rustls, system proxy). No user data in the requests.

## Notice only
Moved from `rust-desktop.md`.
- **New app version notice** (`src/release.rs`, pure logic, test `tests/release.rs`; command `release_check` of `main.rs`; page: `release()` of `aggiorna.js`): without self-update (`rust-desktop-selfupdate.md`), at start, at most once a day (`qqq.rel.last`), the Rust asks `https://api.github.com/repos/mzCommons/mzlab/releases/latest` (5 s in all, no redirect, no user data) and compares `tag_name` with the binary's version (`CARGO_PKG_VERSION`, semver `X.Y.Z`; drafts, prereleases and tags with a suffix ignored). 
  If a newer one exists the page shows `#relbox` ("New version X available", link to `releases/latest`, "Close"; closed = `qqq.rel.seen` for that version). Offline, error or a binary without the command: silence. The CSP does not change (network only in the Rust). Tests: `cargo test -p mzlab-desktop --test release`, "release" steps of `tests_e2e/e2e_aggiorna.py`. Opt-in newer build of main (`build_check`): `release.md`.

## Builds and the key
- `tauri.conf.json` carries `plugins.updater` with an empty `pubkey`: such a binary registers no updater (`prepare` in `selfupdate_app.rs`). The key is added at build time by `desktop.yml` (step «Updater key», `--config updater.ci.json`): the owner's key when the secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` and the variable `TAURI_UPDATER_PUBKEY` exist; else, for installers users get (`published: true` from `release.yml` and `app-main.yml`), no key and a warning; else (pull requests, nightly, by hand) a throwaway key made in the job.
- With a key, `createUpdaterArtifacts` makes the `.sig` files; `release.yml` (job `bozza`) names them (`tools/note_release.py`, `mac_update` = `Mac.app.tar.gz`) and writes `latest.json` with `tools/updater_manifest.py` (exit 3 = no signature, no file; test `tests/test_updater_manifest.py`). `latest.json` is live only once the owner publishes the draft.
- Losing the private key or its password = installed apps can no longer update themselves (they keep the notice, and a manual download installs a build with the new key).
- Test endpoint: `MZLAB_SELFUPDATE_TEST_ENDPOINT=http://127.0.0.1:PORT/latest.json` (only that host, plain http); the signature is still checked with the compiled key.

## Tests
- `cargo test -p mzlab-desktop --lib selfupdate`: the folder ID of the `.app` is the same after install and return, refusals leave the old bundle whole (fake `.app` tree); copy and restore (files, bundle folders with links), confirmation, the watcher's decisions with fake processes (kept, closed at once, hanging).
- `crates/mzlab-desktop/tests/e2e_selfupdate.py` (step of `desktop.yml` `build (Linux)`, after `e2e_window.py`): the real AppImage under xvfb and tauri-driver installs from a local `latest.json`; one signed with another key is refused with nothing changed, a good new version (signed for 99.0.0) is kept in about 3 s, an ELF that exits at once is replaced by the previous AppImage, which starts again.
  Not run for key-less release installers. Windows: the same Rust logic, its install path is the plugin's. macOS: the in-place swap is run only on a fake tree (here by `renameat2`), not on a real Mac in CI.

## The web part uses the same key (SEC-WEB-MANIFEST-SIGN, owner 14 Dec 2026)
- `pages.yml` (`assemble`) signs `static/manifest.json` with this key into `static/manifest.json.sig` (`cargo tauri signer sign`, the pinned CLI); the file is outside the manifest.
- The app checks it with the public key of its updater configuration before it trusts any hash of the manifest (`update_sign.rs`, `update.error.signature`); a stale `.sig` on the CDN is asked once more with a cache buster. A binary with no key compiled in checks nothing, as it has no self-updater.
- Without the secret, `assemble` warns and publishes an unsigned manifest: apps with the key then keep their current web part. Residual: an old signed manifest can be served again (no freshness check).

## Owner's steps (once)
1. On your own computer (never in a chat, a file of the repository or a log), with Node.js installed: `npx @tauri-apps/cli signer generate -w ~/.tauri/mzlab-updater.key`; choose a password when asked. It writes the private key (`mzlab-updater.key`) and the public one (`mzlab-updater.key.pub`).
2. GitHub → the repository → Settings → Secrets and variables → Actions. Tab Secrets, «New repository secret»: `TAURI_SIGNING_PRIVATE_KEY` = the whole text of `mzlab-updater.key`; `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = the password. Tab Variables, «New repository variable»: `TAURI_UPDATER_PUBKEY` = the whole text of `mzlab-updater.key.pub`.
3. Keep `mzlab-updater.key` and the password in a safe place (a password manager): they cannot be recovered.
From the next build of main (`app-prebuilt`) and the next release, the installers carry the key. An app installed before that has no key and keeps the notice: install one version with the key by hand, then the next releases install themselves.

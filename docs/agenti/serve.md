# `mzlab-cli serve`: the site on this PC only

For a PC that cannot run the app (Windows 7/8.1, old Linux). The page needs `.wasm` and OPFS, and `file://` gives neither, so the CLI serves the unzipped release site (`*-sito.zip`) on loopback. Technical limit for the parity rule: a page cannot serve itself.

- `mzlab-cli serve SITE_FOLDER [--port N] [--open] [--check|--dry-run] [--json]`. The code is `crates/mzlab-cli/src/cmd/serve.rs`.
- A row of the command table like the others (`cmd/docs.rs`), so `commands --json`, `commands --find` and the reference pages list it. It is no MCP tool (`NOT_TOOLS` in `cmd/mcp/tools.rs`): it runs until Ctrl+C and a call would never answer.
- Binds `127.0.0.1` only, a free port unless `--port`. GET and HEAD only, no directory listing, a path never leaves the folder (`..`, encoded dots, backslash, symlinks that leave it: 404). A `Host` that is not `127.0.0.1:PORT` or `localhost:PORT` gets 421 (DNS rebinding). It writes nothing and opens no other connection. The CSP is the `<meta>` of `index.html`, so no header is added; `.wasm` gets `application/wasm`.
- One thread per connection, 256 at once: a browser keeps connections open without a request, and one at a time each of them held the page for the 5 s of the read timeout.
- Nothing is opened unless `--open`. The URL is the first line of stdout; `--json` prints `serve/1` instead (`docs/schemi/serve-1.json`; `url`, `port`, `root`, `files`, `listening`; `--check` gives `listening: false` and opens no port). Messages go to stderr. Stop with Ctrl+C.
- Exit codes: 0 stopped or checked, 2 usage, 4 folder or `index.html` missing, 6 the port cannot be opened.
- Not tested on a real stick or a Windows PC (needs hardware); the test binds a real loopback port. Browser floor: page floor 111, see `compat-safari.md`.

## Windows 7 package (trial)
`tools/win7_package.py build`, then `zip EXE SITE OUT`: a portable zip with the CLI, the site, `mzLab.cmd` and `remove.cmd`. The person adds Mozilla's 32-bit installer of Firefox 115 ESR to the folder.
- `mzLab.cmd` unpacks Firefox with its own `/ExtractDir` option: nothing is installed, no administrator, no Windows update needed. The option fails on a quoted folder, so the script gives it a relative one. It then starts the server and opens the page in a private profile (`data/`); when Firefox closes, the server stops. `report.txt` says how far it got.
- Firefox still writes in `AppData`, `ProgramData` and the registry. The first start notes which of those places were new and `remove.cmd` deletes only them.
- One 32-bit program for both kinds of Windows 7. Rust's normal Windows target starts at Windows 10: the prebuilt `.exe` imports `WaitOnAddress` and `ProcessPrng`, which Windows 7 lacks. The tier 3 target `i686-win7-windows-gnu` does not; it has no prebuilt std, hence `-Zbuild-std` with `RUSTC_BOOTSTRAP=1`. `check EXE` reads the import table and fails on a library or a known function newer than Windows 7.
- The port is fixed (8757): the browser keeps settings and opened files by address, port included.
- Tried in Wine set to Windows 7 with the official Firefox 115.47.0 ESR and no network: first start, HRMS example, Drawing, close, `remove.cmd`. Wine does not hide newer functions: `check` covers the imported ones. For those looked up at run time (`WaitOnAddress`, `SetThreadDescription`, `GetSystemTimePreciseAsFileTime`, `GetTempPath2W`) a copy of the program with their names changed gave the same results. A real Windows 7 PC is still needed.
- `release.yml` attaches it as `-Windows7-trial.zip`: `cli-win7` builds and checks the program, `cli-win7-run` starts it on today's Windows, `bozza` packs it with the site. A failure there gives a warning, never a stopped release. The page of the release does not list it; `docs/users/usb.md` does. Releases up to 1.4.3 (cut from `release/1.4`) lack it: check that the next draft from `main` has the file, then update that line of `usb.md`.

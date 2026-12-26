# `mzlab-cli serve`: the site on this PC only

For a PC that cannot run the app (Windows 7/8.1, old Linux). The page needs `.wasm` and OPFS, and `file://` gives neither, so the CLI serves the unzipped release site (`*-sito.zip`) on loopback. Technical limit for the parity rule: a page cannot serve itself.

- `mzlab-cli serve SITE_FOLDER [--port N] [--open] [--check|--dry-run] [--json]`. The code is `crates/mzlab-cli/src/cmd/serve.rs`.
- A row of the command table like the others (`cmd/docs.rs`), so `commands --json`, `commands --find` and the reference pages list it. It is no MCP tool (`NOT_TOOLS` in `cmd/mcp/tools.rs`): it runs until Ctrl+C and a call would never answer.
- Binds `127.0.0.1` only, a free port unless `--port`. GET and HEAD only, no directory listing, a path never leaves the folder (`..`, encoded dots, backslash, symlinks that leave it: 404). A `Host` that is not `127.0.0.1:PORT` or `localhost:PORT` gets 421 (DNS rebinding). It writes nothing and opens no other connection. The CSP is the `<meta>` of `index.html`, so no header is added; `.wasm` gets `application/wasm`.
- One thread per connection, 256 at once: a browser keeps connections open without a request, and one at a time each of them held the page for the 5 s of the read timeout.
- Nothing is opened unless `--open`. The URL is the first line of stdout; `--json` prints `serve/1` instead (`docs/schemi/serve-1.json`; `url`, `port`, `root`, `files`, `listening`; `--check` gives `listening: false` and opens no port). Messages go to stderr. Stop with Ctrl+C.
- Exit codes: 0 stopped or checked, 2 usage, 4 folder or `index.html` missing, 6 the port cannot be opened.
- Not tested on a real stick or a Windows PC (needs hardware); the test binds a real loopback port. Browser floor: page floor 111, see `compat-safari.md`.

## Windows 7 package (prototype)
`tools/win7_package.py build`, then `zip EXE SITE OUT`: a portable zip with the CLI, the site and `mzLab.cmd`, which starts the server and opens the page in a browser placed in `browser/`, in Supermium, in Firefox, or in the default one.
- Rust's normal Windows target starts at Windows 10: the prebuilt `.exe` imports `WaitOnAddress` and `ProcessPrng`, which Windows 7 lacks. The tier 3 target `x86_64-win7-windows-gnu` does not; it has no prebuilt std, hence `-Zbuild-std` with `RUSTC_BOOTSTRAP=1`. `check EXE` reads the import table and fails on a library or a known function newer than Windows 7.
- The port is fixed (8757): the browser keeps settings and opened files by address, port included.
- Tried in Wine set to Windows 7, which does not hide newer functions: `check` covers that part. A real Windows 7 PC is still needed.

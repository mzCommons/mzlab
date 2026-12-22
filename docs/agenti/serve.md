# `mzlab-cli serve`: the site on this PC only

For a PC that cannot run the app (Windows 7/8.1, old Linux). The page needs `.wasm` and OPFS, and `file://` gives neither, so the CLI serves the unzipped release site (`*-sito.zip`) on loopback. Technical limit for the parity rule: a page cannot serve itself.

- `mzlab-cli serve SITE_FOLDER [--port N] [--open] [--check|--dry-run] [--json]`. The code is `crates/mzlab-cli/src/cmd/serve.rs`.
- No row in the command table: the compact catalog is about 1.4 kB under its guard (32.000 B + 5 %, never raised) and any row, even hidden, costs about 40. `top_level` in `cmd/mod.rs` runs it, so `commands --json` does not list it and it is no MCP tool (it never returns). `mzlab-cli serve --help` is its text. Listing it in the catalog needs a slimming PR first.
- Binds `127.0.0.1` only, a free port unless `--port`. GET and HEAD only, no directory listing, a path never leaves the folder (`..`, encoded dots, backslash, symlinks that leave it: 404). A `Host` that is not `127.0.0.1:PORT` or `localhost:PORT` gets 421 (DNS rebinding). It writes nothing and opens no other connection. The CSP is the `<meta>` of `index.html`, so no header is added; `.wasm` gets `application/wasm`.
- Nothing is opened unless `--open`. The URL is the first line of stdout; `--json` prints `serve/1` instead (`url`, `port`, `root`, `files`, `listening`; `--check` gives `listening: false` and opens no port). Messages go to stderr. Stop with Ctrl+C.
- Exit codes: 0 stopped or checked, 2 usage, 4 folder or `index.html` missing, 6 the port cannot be opened.
- Not tested on a real stick or a Windows PC (needs hardware); the test binds a real loopback port. Browser floor: page floor 111, see `compat-safari.md`.

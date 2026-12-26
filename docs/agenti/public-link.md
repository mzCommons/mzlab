# Public files from a link (`file fetch`, "Open link", PUBLIC-LINK-OPEN)

A person gives an address, a DOI, an accession or a USI and gets the files of the record, on the site, in the app and on the command line. ONE module of the core reads the text and the list: `crates/mzlab-core/src/publink.rs` (no network). Document `public-files/1` (`docs/schemi/public-files-1.json`).

## What it reads (`publink/link.rs`)
- Zenodo: `zenodo:N`, record or file address, DOI `10.5281/zenodo.N`. The number of all versions leads to the newest one.
- PRIDE: `PXD…`, `PRD…`, project address, a file or a folder of `ftp.pride.ebi.ac.uk`.
- Metabolomics Workbench: `ST…`. Whole archives (a `.zip` opens, a `.7z` does not): the server's way to take one file out of an archive answered 200 with 0 bytes in four tries.
- MassIVE: `MSV…`, dataset address, `massive-ftp` file address. The list comes from the GNPS2 dataset cache.
- USI `mzspec:COLLECTION:FILE:scan:N` of these archives. The scan is in the document; the page does not go to it yet.
- MetaboLights and Figshare: `err.publink.archive`, not measured yet.

A run is what opens as one item: a file, a `.d` or `.raw` folder, a `.wiff` with its `.wiff.scan`, an `.imzML` with its `.ibd`.

## Who may read what from a web page (CORS, 26 December 2026, Chromium, origin of the published site)
| Archive | List | Files | On the site |
|---|---|---|---|
| Zenodo | yes | yes (`/api/records/N/files/NAME/content` only) | all |
| PRIDE | no (`www.ebi.ac.uk/pride/ws`) | yes (`ftp.pride.ebi.ac.uk`, its folder pages too) | a file or a folder address, not a `PXD` alone |
| Metabolomics Workbench | yes | yes | all |
| MassIVE | no | no | nothing: `err.publink.browser` names the app and the page |

`Record::in_browser` holds this table; the command line and the app use `Record::new` and read all four. No server of ours stands in between. A relay would open MassIVE and the PRIDE list to the site, at the price of hosting and of a third party that sees what people open: the owner decides.

## Rules
- Only GET requests to `HOSTS`, https, no port, no cookie, no referrer; the address a redirect leads to is checked too. A request holds the public code and nothing of the user. Nothing is asked before the button is pressed.
- `docs/users/privacy.md` names every host (`tests/test_parity_public_link.py`).
- A file is kept only when its size and, where the archive gives it, its MD5 match (`publink/check.rs`). MassIVE rewrites line ends of text files, so their size is not compared.
- 429, 503, a server error or a lost connection: three more tries after 2, 8 and 30 s, or the `Retry-After` up to a minute. One file at a time; one second between two files of MassIVE.
- Names with `..`, `\`, `:` or an absolute path are left out of the list.

## Where
- CLI: `mzlab-cli file fetch LINK (--dry-run | --out DIR) [--file NAME]... [--all] [--force] [--json]` (`fetch_cmd.rs`, requests in `fetch_net.rs`). Not an MCP tool: that server opens no network (`docs/agenti/mcp.md`).
- Site: `public-link.js` (dialog, module loaded at the first click on `#linkpick`), `public-link-worker.js` (requests, OPFS), `.wasm` `publink` (`crates/mzlab-publink-wasm`, its own: joined to `pack` it added 48 to 76 kB for everyone who opens a `.zip`). The page's CSP does not cover a worker, whose script brings its own policy: the check of the host is `public_host`. The temporary files are `gz~<page>~<n>~<i>.zip`, removed with those of `zip-open.js`. The files go on as dropped ones (`CartCarica.give`).
- App: `public_cmd.rs` (`public_list`, `public_open`, `public_stop`; event `public-got`) behind `window.MZLAB_PUBLIC` of `desktop-shim.js`. The files stay in Downloads, `mzLab files/<archive> <id>/`; one already there and whole is not asked again.
- Tests: `publink/tests.rs` and `tests/test_parity_public_link.py` on the same invented answers (`tests/data/public_link/`), `fetch_cmd_tests.rs`, `tests_e2e/e2e_public_link.py`.

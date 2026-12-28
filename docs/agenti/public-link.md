# Public files from a link (`file fetch`, "Open link", PUBLIC-LINK-OPEN)

A person gives an address, a DOI, an accession or a USI and gets the files of the record, on the site, in the app and on the command line. ONE module of the core reads the text and the list: `crates/mzlab-core/src/publink.rs` (no network). Document `public-files/1` (`docs/schemi/public-files-1.json`).

## What it reads (`publink/link.rs`)
- Zenodo: `zenodo:N`, record or file address, DOI `10.5281/zenodo.N`. The number of all versions leads to the newest one.
- PRIDE: `PXD…`, `PRD…`, project address, a file of `ftp.pride.ebi.ac.uk` (no list needed); a folder there is the whole project.
- Metabolomics Workbench: `ST…`. Whole archives (a `.zip` opens, a `.7z` does not): the server's way to take one file out of an archive answered 200 with 0 bytes in four tries.
- MassIVE: `MSV…`, dataset address, `massive-ftp` file address. The list comes from the GNPS2 dataset cache.
- USI `mzspec:COLLECTION:FILE:scan:N` of these archives. The page goes to the scan once the file is open (`goScan` of `public-link.js`, then "Go to scan" of the search box: `RICERCA.goScan`).
- MetaboLights: `MTBLS…`, study address, a file of `ftp.ebi.ac.uk`. The list service gives names, no sizes. A study that does not exist answers 400, one not public 401. From our cloud half of the requests to the file server end in a 502 of the cloud's own proxy ("upstream request failed"); the tries below get through.
- Figshare: DOI `10.6084/m9.figshare.N`, article address, the site of an institution too; the newest version. A download is sent on to one of two stores (`STORES`: its own folders there, not the whole hosts). Not read: collections, DOIs with the prefix of an institution.

A run is what opens as one item: a file, a `.d` or `.raw` folder, a `.wiff` with its `.wiff.scan`, an `.imzML` with its `.ibd`.

## One file out of a `.zip`
`publink/inside.rs` and `publink/far.rs`. `Look` reads the directory of the archive from its last 64 kB (one more request when it is longer) and gives a `Record` of what is inside: same runs, same picks, same document, with `inside` naming the archive. Then only the bytes of the chosen files are asked, in the order they lie in the archive; a gap under 1 MB is read through, a larger one starts a new request. A connection lost in the middle is taken up from the byte it stopped at.
- CLI and app (`fetch_zip.rs`): the entries are inflated as they come, by `zipread::extract`, which checks size and CRC. In the app they go to a folder with the name of the archive.
- Site: the worker writes the bytes of one run and a directory of their own (`Far::cut`) as a small `.zip`, and `zip-open.js` unpacks it like a dropped one.
- The server must answer 206 (`err.publink.whole` when it sends the whole file). Measured on 28 December 2026: Zenodo, PRIDE, MetaboLights, Metabolomics Workbench and the stores of Figshare do. MassIVE answered 429, not known.
- A range of the form `bytes=A-B` needs no preflight in the browsers that follow the present Fetch standard. An older one asks first, and Metabolomics Workbench does not allow the header: there the archive is taken whole.
- An archive without a size in the list (Workbench, MetaboLights) is asked once for its `Content-Length`, and the body is dropped.
- Not done: a `.zip` inside a `.zip`, `.7z`, `.tar`.

## Address of the site with `?open=`
`carica.js` loads `public-link.js` at start, which opens the dialog with the text in the field and the focus on "List files". It asks nothing by itself, since anybody can write such an address. The parameter leaves the address when the dialog closes, not before: the first visit may reload the page (`browser.js`).

## Who may read what from a web page (CORS, 26 December 2026, Chromium, origin of the published site)
| Archive | List | Files | On the site |
|---|---|---|---|
| Zenodo | yes | yes (`/api/records/N/files/NAME/content` only) | all |
| PRIDE | yes | yes | all |
| Metabolomics Workbench | yes | yes | all |
| MetaboLights | yes | yes | all |
| Figshare | yes | no: 202 with a challenge (`x-amzn-waf-action`) to every browser, to be passed by a person on its page | nothing: `err.publink.browser` |
| MassIVE | no | no | nothing: `err.publink.browser` names the app and the page |

Measure with an open network: a host that the environment blocks looks like a refusal of the archive (PRIDE was first noted as closed for this).

`Record::in_browser` holds this table; the command line and the app use `Record::new` and read all six. No server of ours stands in between. A relay would open MassIVE to the site, at the price of hosting and of a third party that sees what people open: the owner decides.

## Rules
- Only GET requests to `HOSTS`, https, no port, no cookie, no referrer; the address a redirect leads to is checked too. A request holds the public code and nothing of the user. Nothing is asked before the button is pressed.
- `docs/users/privacy.md` names every host (`tests/test_parity_public_link.py`).
- A file is kept only when its size and, where the archive gives it, its MD5 match (`publink/check.rs`). MassIVE rewrites line ends of text files, so their size is not compared.
- 429, 503, a server error or a lost connection: three more tries after 2, 8 and 30 s, or the `Retry-After` up to a minute. One file at a time; one second between two files of MassIVE.
- Names with `..`, `\`, `:` or an absolute path are left out of the list.

## Where
- CLI: `mzlab-cli file fetch LINK (--dry-run | --out DIR) [--in FILE.zip] [--file NAME]... [--all] [--force] [--json]` (`fetch_cmd.rs`, requests in `fetch_net.rs`). Not an MCP tool: that server opens no network (`docs/agenti/mcp.md`).
- Site: `public-link.js` (dialog, module loaded at the first click on `#linkpick`), `public-link-worker.js` (requests, OPFS), `.wasm` `publink` (`crates/mzlab-publink-wasm`, its own: joined to `pack` it added 48 to 76 kB for everyone who opens a `.zip`). The page's CSP does not cover a worker, whose script brings its own policy: the check of the host is `public_host`. The temporary files are `gz~<page>~<n>~<i>.zip`, removed with those of `zip-open.js`. The files go on as dropped ones (`CartCarica.give`).
- App: `public_cmd.rs` (`public_list`, `public_look`, `public_open`, `public_stop`; event `public-got`) behind `window.MZLAB_PUBLIC` of `desktop-shim.js`. The files stay in Downloads, `mzLab files/<archive> <id>/`; one already there and whole is not asked again.
- Tests: `publink/tests.rs` and `tests/test_parity_public_link.py` on the same invented answers (`tests/data/public_link/`), `fetch_cmd_tests.rs`, `tests_e2e/e2e_public_link.py`. Tried by hand in the real window on Linux (WebKitGTK, 28 Dec 2026): one file out of a public .zip, and a USI down to its MS2 scan. macOS and Windows: only the fake Tauri of `e2e_shim_recent.py`.

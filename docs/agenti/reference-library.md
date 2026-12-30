# Reference library: big and vendor files without the owner's computer

Vendor files of any maker and size (`.raw`, `.wiff` + `.wiff.scan`, `.d` folders, big mzML) and their msconvert conversions live as
release assets (release `library`) of the private `Freeesta/mzlab-dati`, never in git and never in this public repo. Any chat, cloud
container or workflow fetches them with GitHub alone (data sites such as Zenodo, EBI, PRIDE and MassIVE are blocked from the cloud).
Rules and how to add files: `libreria/LEGGIMI.md` of the data repository; human catalog: `libreria/CATALOGO.md` there.

**Need a real vendor file for a test or a check? Start here**, before you search the web or ask the owner: `python3 tools/library.py list
--vendor V --mode M`, then `fetch ID --with-conversions`. Where the files are, how to pick one by maker, instrument and acquisition, and
the larger local archive on the owner's computer: section "Real vendor files for tests" in `AGENTS.md` of private `mzlab-dati`.

## Tool (`tools/library.py`)
- `list [--vendor V] [--mode M] [--kind original|conversion] [--json]`, `fetch ID|NAME... [--with-conversions] [--json]` (prints the
  cached paths), `verify [ID...]`, `catalog [--write FILE]`, `add PATH... --access public|private ... [--of ID --tool --command --variant]`.
- Item = one run (or one conversion of it), metadata `library-item/1` in the asset `<id>.json`: every file's path, size and SHA-256,
  vendor, instrument, mode, polarity, resolution, source, license, access; a conversion has `of` (the original's id), `tool`, `command`,
  `variant` (`msconvert-default` = `--mzML --zlib`, `vendor-centroid` = plus `peakPicking vendor msLevel=1-`).
- Bytes in assets `<id>.00`, `<id>.01`, ... of at most 1.9 GB (GitHub caps an asset at 2 GiB); several files go as one uncompressed
  tar. A fetched copy is accepted only when every file has its catalog SHA-256; nothing is ever rewritten.
- The name of an asset in the release may be a readable one: the tool recognizes it by its SHA-256 (`by_code`) and keeps calling it
  `<id>.00` or `<id>.json`. The metadata in the cache is kept by SHA-256 too. When more than 50 records are missing they come in one request, from the
  copy that the nightly workflow of `mzlab-dati` keeps in a branch.
- A transfer cut halfway leaves a `starter` asset under the part's name: `add` deletes it and tries again (3 times), and checks every
  part is `uploaded` with its size at the end. `verify --remote` lists incomplete items and stray assets without downloading;
  `remove ID|ASSET` deletes an incomplete item or a stray asset (`--force` for a complete one; only where the release is writable).
- GitHub allows 1000 assets per release (an item takes at least two): when `library` has no room, `add` opens `library-2`, then `library-3`.
  Every command reads all of them; nothing to do by hand.
- `add --link URL` keeps no copy: only the record goes up (path, size, SHA-256, source, licence, URL), for a public file whose licence does not
  let us copy it. `fetch` takes it from its source and refuses it when the hash differs.
- `list` and `fetch` save the list of the assets and use it for an hour, because reading it takes some twenty requests of the hourly limit
  that every chat of the account shares. A name or an asset not found with the saved list reads it again by itself; `--fresh` always does.
- Cache: `~/.cache/mzlab-library` or `MZLAB_LIBRARY_CACHE`; repo and tag: `MZLAB_LIBRARY_REPO`, `MZLAB_LIBRARY_TAG`.
- Cloud sessions can download assets (about 25 MB/s) but cannot create releases or upload: `add` runs on the owner's Mac (a Remote
  Control session) or in a workflow. `gh` porcelain needs GraphQL (refused in cloud sessions): the tool uses `gh api` REST only.
- Test: `tests/test_library.py` (a fake `gh` keeps the release in a folder). The files of an item, their hashes and parts are in `tools/library_pack.py`.

## Cold and warm bench (`tools/bench_cold.py`)
- `python3 tools/bench_cold.py FILE|ID... [--steps read,info,index,convert,raw_times] [--mbps 40] [--iops 0] [--runs 3]` (Linux and macOS).
- Cold = the file's own pages dropped from the cache before every run (fadvise on Linux, `msync(MS_INVALIDATE)` on macOS; no root).
  `--mbps`/`--iops` cap the reads of the file's whole disk in a Linux cgroup (v1 `blkio.throttle.read_bps_device`/`read_iops_device`,
  v2 `io.max`) and need root; without it (and always on macOS) the JSON says the run was not capped.
- Cloud container (Firecracker VM, root): both work; measured 9 Dec 2026: uncapped cold read about 2.5 GB/s, a 200 MiB/s cap gives
  208 MB/s. A USB 2 stick is about 30 MiB/s, a USB 3 SSD about 360 MiB/s; `--iops` makes the random reads of an index costly.
- One JSON line per run: seconds, exit code, peak memory, `out_sha256` of the converted mzML (compare two builds byte for byte).
  Only times, sizes, memory and hashes: never a value read from the data.
- Workflow `libreria-banco` of the data repository (manual): `bench` builds `mzlab-cli` at any ref of this repo, fetches the items and
  runs the bench on the runner (summary table + artifact); `verify` fetches every item and checks every hash. Its logs stay private.

## First measure (9 Dec 2026, cloud container, `target/release/mzlab-cli`, a 1.57 GB Exploris DDA `.raw` of the library)
Best of 2 runs, cold with `--mbps 360 --iops 400` / warm: read 4.1 / 1.7 s; `file info` 9.0 / 6.4 s (320 MB peak); `file index`
9.3 / 5.8 s (296 MB); `file convert` 17.4 / 12.1 s (111 MB). Fetching a 4.4 GB mzML in three parts, joined and checked: 3 min.

## Offered files (`file-offer` issues)
Outsiders offer files with `.github/ISSUE_TEMPLATE/file-offer.yml` (page `docs/users/send-files.md`, terms in `LEGAL.md` «Files you share»).
An agent on such an issue never downloads or opens the file in a public place (CI, a public branch, a comment), never copies a value of
it (m/z, RT, areas, sample names) into the issue, a PR or a commit, and never decides the licence: the owner checks the declaration and
adds the file with `tools/library.py add --access public|private` (CC0 → public, private → private). A file found to hold personal or
confidential data is removed at once (`remove ID --force`). A name in the «credit» field goes in `docs/community/thanks.md` only
after the file is in the library.

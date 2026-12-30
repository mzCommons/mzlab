# Contributing to mzLab

mzLab is a free LC-MS and GC-MS analysis program (browser site, desktop app and command line). Reports and proposals are welcome. A reply can take a few weeks.

## Not a developer?
- **A file mzLab cannot read, or reads wrong.** Offer it with the ["Offer a file" form](https://github.com/mzCommons/mzlab/issues/new?template=file-offer.yml). Attach the file (zip it) or paste a link to it: the file is required and becomes public under CC0, so offer only a file you are allowed to release, with no patient, confidential or personal data in it or in its metadata. If you cannot release the file, describe the format only in the public ["Offer files" discussion](https://github.com/mzCommons/mzlab/discussions/new?category=offer-files). Do not attach or link the file. What to send and what happens to it: [docs/users/send-files.md](../docs/users/send-files.md). In mzLab, the "Donate this file" link next to a read error opens the same form, already filled in.
- **An idea.** Use the ["Suggestion" form](https://github.com/mzCommons/mzlab/issues/new?template=suggestion.yml) or [Discussions](https://github.com/mzCommons/mzlab/discussions).
- People who shared files are listed on the [thanks page](../docs/community/thanks.md).

## Reporting
- Errors and questions: [new issue](https://github.com/mzCommons/mzlab/issues/new/choose). **Never share patient, personal or confidential data**, including in file names, metadata, screenshots or links. This also applies to files offered under CC0.
- Questions and ideas: [GitHub Discussions](https://github.com/mzCommons/mzlab/discussions) (forms in `.github/DISCUSSION_TEMPLATE/`). Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).
- Vulnerabilities: not in a public issue, see [SECURITY.md](SECURITY.md).
- Guides for people who use the program: [docs/users/](../docs/users/README.md).

## Folders

| Folder | What it holds |
|---|---|
| `crates/` | The Rust engine: core, file readers, CLI, desktop app, WebAssembly builds; `crates/vendor/` holds two adapted third-party crates |
| `mzlab/` | The web interface (plain HTML and JavaScript in `mzlab/web/`) and the Python reference used only by tests |
| `TP_Mine/`, `flow/` | Web modules for transformation products and for multi-step plans (Flow) |
| `mzlab/data/regulatory/` | Regulatory substance lists with their sources |
| `mzlab/proxy/` | Cloudflare Worker of the optional AI assistant demo |
| `tests/`, `tests_e2e/`, `tests/fuzz/` | Python tests, browser tests (Playwright), fuzz targets |
| `tools/`, `docs/` | Development tools, documentation |

Only the files that Git, GitHub, Cargo, Zenodo and the coding agents look for in the root stay there, with the licenses and the download page. `tests/test_root_layout.py` lists them with the reason of each one.

## Proposing a change
1. Open an issue first to describe the change, above all if it changes the behavior or the interface.
2. Work on a branch `claude/<topic>` or `<your-name>/<topic>` starting from `origin/main` (agent chats always use `claude/<topic>`); one pull request per topic. Pull requests are merged with a *squash merge* after a green CI (no rebase, no force-push on the branch).
3. The rules of the project are in [AGENTS.md](../AGENTS.md) and in [docs/agenti/](../docs/agenti/): the user decides (evidence shown, every automatic choice logged), lightness (no bundler), English-only interface through the catalogs in `mzlab/web/lang/`, accessibility (WCAG 2.2 AA, every chart with its data table), architecture and tests.
4. Before pushing: `python3 tools/pre_pr.py` (fast; `--full` forces every test). For changed browser tests only: `python3 tools/verifica.py --changed` (see `docs/agenti/test.md`).

## Data and content
No laboratory data or personal names go in the repository: they live in a private repository. The public examples are anonymous.

## License
With the pull request you agree that your contribution is released under the project's MIT license ([LICENSE](../LICENSE)).

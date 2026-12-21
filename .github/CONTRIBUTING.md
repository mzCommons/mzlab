# Contributing to mzLab

mzLab is a professional free LC-MS and GC-MS analysis program (browser site plus desktop and CLI app). The project is maintained on a best-effort basis: reports and proposals are welcome, with no guaranteed response time.

## Not a developer?
- **A file mzLab cannot read, or reads wrong.** Offer it with the ["Offer a file" form](https://github.com/mzCommons/mzlab/issues/new?template=file-offer.yml). Attach the file (zip it) or paste a link to it: the file is required and becomes public under CC0, so offer only a file you are allowed to release, with no patient, confidential or personal data in it or in its metadata. For a file that must stay private, write in the ["Offer files" discussion category](https://github.com/mzCommons/mzlab/discussions/new?category=offer-files) instead and do not attach it. What to send and what happens to it: [docs/users/send-files.md](../docs/users/send-files.md). In mzLab, the "Donate this file" link next to a read error opens the same form, already filled in.
- **An idea.** Use the ["Suggestion" form](https://github.com/mzCommons/mzlab/issues/new?template=suggestion.yml) or [Discussions](https://github.com/mzCommons/mzlab/discussions).
- People who shared files are listed on the [thanks page](../docs/community/thanks.md).

## Reporting
- Errors and questions: [new issue](https://github.com/mzCommons/mzlab/issues/new/choose). **Never attach confidential laboratory data or personal data**: the repository is public. The only exception is a file offered with the form above, released under CC0 by someone allowed to release it.
- Questions and ideas: [GitHub Discussions](https://github.com/mzCommons/mzlab/discussions) (forms in `.github/DISCUSSION_TEMPLATE/`). Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).
- Vulnerabilities: not in a public issue, see [SECURITY.md](SECURITY.md).
- Guides for people who use the program: [docs/users/](../docs/users/README.md).

## Proposing a change
1. Open an issue first to describe the change, above all if it changes the behavior or the interface.
2. Work on a branch `claude/<topic>` or `<your-name>/<topic>` starting from `origin/main` (agent chats always use `claude/<topic>`); one pull request per topic. Merging is done with a *merge commit* (no rebase, no force-push) after a green CI.
3. The rules of the project are in [AGENTS.md](../AGENTS.md) and in [docs/agenti/](../docs/agenti/): the user decides (evidence shown, every automatic choice logged), lightness (no bundler), English-only interface through the catalogs in `mzlab/web/lang/`, accessibility (WCAG 2.2 AA, every chart with its data table), architecture and tests.
4. Before pushing: `python3 tools/pre_pr.py` (fast; `--full` forces every test). For changed browser tests only: `python3 tools/verifica.py --changed` (see `docs/agenti/test.md`).

## Data and content
No laboratory data or personal names go in the repository: they live in a private repository. The public examples are anonymous.

## License
With the pull request you agree that your contribution is released under the project's MIT license ([LICENSE](../LICENSE)).

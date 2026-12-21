# Public repo and private repo: what goes where

`mzCommons/mzlab` is public. Anyone can read it, and its git history. `Freeesta/mzlab-dati` is private. Claude, Codex and Gemini can read and write it. Put in the private repo all work that must not be public, and all work that agents share before it is ready.

## Rule
Public means: code, tests, the user manual, the README and LEGAL, and the agent rules that CI or an agent needs to build, test or change the code. Everything else is private.

The roadmap and the studies live in `mzlab-dati` (`ROADMAP.md`).

## Goes in the public repo (yes)
- Code, tests, test data with invented values, schemas, tools.
- `docs/manual/`, `docs/users/`, README, LEGAL, CHANGELOG, SECURITY.
- `docs/agenti/*`: how the code works, limits, commands, rules. A guide that a test or a code comment cites stays here.
- Published facts with a source: a format description, a licence verdict, a public comparison table.

## Goes in the private repo (no in public)
- Studies, audits, evaluations, plans and roadmaps (new files; see below).
- Strategy, funding and grant notes, legal opinions, preprint and paper drafts.
- Competitor studies and notes about other projects, people or organisations.
- Real data, real m/z, retention times, areas or sample names (`docs/agenti/reference-library.md`).
- Personal paths and names: `/Users/<name>/...`, `/Volumes/<disk>/...`, account names, email addresses, owner decisions and private steps.
- Anything about a copy of vendor software that is not official.

## New study or evaluation
1. Write it in `mzlab-dati`, folder `mzlab-dati/strategia/<topic>/` (index `strategia/LEGGIMI.md`). Open a PR there.
2. In the public repo, write only what the code needs: the rule or the contract, in the matching `docs/agenti/` guide. Keep it short and without the study's reasoning.
3. Cite the study by its title only: "study: <title> (private)". Do not link to it. Never copy its numbers.
4. File the follow-up work as a GitHub issue with ID, evidence and acceptance checks (`docs/agenti/issue-workflow.md`).

## Automatic check
`tests/test_public_private.py` fails when a PR adds:
- a file under `docs/studies/`, `docs/strategy/`, `docs/legal/`, `docs/funding/`, `docs/competitors/` or `docs/preprint/`;
- a personal path (`/Users/<name>`, `/Volumes/<disk>`, `/home/<name>`, `C:\Users\<name>`) or a word that names an owner account or machine.

Files that exist today are listed in `tools/public_private_base.txt` and tolerated. The list only shrinks: when you move or clean a file, delete its line. Never add a line to hide a new file; if a hit is a real false alarm, say why in the PR body.

## Old files and history
The git history stays public: a file that was public once can still be read in old commits. Moving a file out only stops showing it on the default branch. Rewriting history is irreversible and breaks clones and open PRs, so only the owner may order it, and only for a real secret or real data.

Audit that applied this rule: issue #5785.

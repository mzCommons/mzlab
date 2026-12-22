# Reference change report (`tools/reference_diff.py`)

Nearby areas: `test.md` (levels, known reds), `reference-lists.md`, `reference-library.md`, `pr-queue.md`. Issue #6071, follow-up of #4797.

A PR that moves an expected answer, loosens a tolerance or excludes a test can turn a red into a green without fixing anything. The report shows those changes to the reviewer. It does not judge them.

## Use

    python3 tools/reference_diff.py [BASE [HEAD]] [--json] [--body FILE|-] [--scope GLOB] [--report-only]

- Default `origin/main...HEAD`, the diff a PR shows. `--json` gives `reference-diff/1` with stable keys; data on stdout, errors on stderr.
- Exit 0: nothing sensitive. Exit 3: sensitive changes (the report lists them). Exit 2: usage or git error. `--report-only` turns 3 into 0.
- It reads git objects as text. It never checks out, imports or runs code from the revision, so an untrusted head is safe to read.

## What it reports

| Kind | Meaning | Sensitive |
|---|---|---|
| `added` | new file in the scope | no |
| `renamed` | same bytes under a new path | no |
| `deleted`, `renamed_changed` | a reference is gone, or moved and edited | yes |
| `changed_value` | before/after per JSON key or text line, with the relative change for numbers | yes |
| `relaxed_tolerance` | a tolerance name now has a larger value | yes |
| `tightened_tolerance` | smaller value | no |
| `computed_threshold` | a tolerance set by an expression, listed and not evaluated | yes |
| `new_exclusion` | skip, skipif, xfail, importorskip, `#[ignore]`, `--ignore`, `--deselect`, `collect_ignore`, a line in `tools/skip_ammessi.txt` | yes |
| `removed_test` | fewer test functions than before | yes |
| `guard_changed` | the tool, its test, the skip guards, workflows | yes |

Scope (`SCOPE` in the tool): `tests/golden/`, `tests_e2e/fixtures/`, `crates/*/tests/data/` (not `help/`), `tools/*_reference.py`, `tools/golden.py`, `tools/external_reference.json`. Tolerances and exclusions are also read in `tests/`, `tests_e2e/`, `crates/*/tests/`, `pyproject.toml`. Add a path for one run with `--scope`.

## Rules

- No exception label. The tool reads no label and has no waiver option; a test pins this. A label cannot approve a change to scientific evidence.
- A sensitive change needs, in the PR text, a `Rationale:` line and an `Independent reference:` line (at least 12 characters each). `--body` checks that they exist. It cannot check that the reference is independent: a person does that on the current head.
- The report gives the before/after values. Do not copy real data into a PR: invent the values in the example, cite the study by title.

## Limits

- A computed threshold (`tol = 3 * sigma`) is listed, not evaluated.
- Tolerances are found by name (tol, eps, ppm, threshold, margin, `rel=`, `abs=`, `.abs() <`).
- A binary or large file (over 5 MB) is reported as changed with no values.
- Rename detection needs 50% similarity; a bigger edit shows as `deleted` plus `added`, which is still sensitive.

## Review step in CI (`tools/pr_reference_review.py`, workflow `reference-review.yml`)

    python3 tools/pr_reference_review.py --repo OWNER/NAME (--sha HEAD | --pr N) [--json] [--summary FILE] [--post] [--enforce] [--report-only]

The step runs the report on a PR to the default branch and writes the commit status `reference-review` on the head it judged. The full report is in the job summary. A sensitive change (table above) is met only when:

1. the PR text has the two lines above;
2. a person approved the current head. The person is an owner, member or collaborator, is not a bot, did not open the PR and did not write or commit any commit in it;
3. no such person has an open request for changes.

| `state` (`reference-review/1`) | Met |
|---|---|
| `not_needed`, `approved` | yes |
| `text_missing`, `changes_requested`, `review_missing` | no |
| `review_stale`: the approval is for an older head | no |
| `authors_unknown`: 250 commits or more, the API lists no more | no |

Exit 0 met or not needed, 3 not met, 2 error. On an error nothing is posted, so a required status stays missing and blocks.

- **Trust.** `workflow_run` takes the workflow and the tools from the default branch. The PR is read through the API and as git objects; its code never runs. The token can write commit statuses and nothing else. `pull_request_target` is not used: GitHub blocks it by default in public repositories since 2 December 2026.
- **When it runs.** After `PR digest` (push, review, dismissal) and `PR issue link` (text edited). Renaming one of them silences the step; a test pins the names. A new push has a new head, so it starts with no status and the old approval is stale.
- **Report mode (now).** An unmet review is a success whose description starts with "Report only. NOT MET". It blocks nothing.
- **To enforce** (owner): give a second person access, set the repository variable `REFERENCE_REVIEW` to `enforce`, then add `reference-review` to the required checks of `main`. Do not enforce with one account: GitHub does not let an author approve their own PR, so every sensitive PR would stay blocked.
- **Limits.** Someone with write access can post a status with the same name from another workflow; such a change shows as `guard_changed`. Commits whose email is not linked to an account do not name their author. A reviewer whose organization membership is private can look like an outsider and then does not count.

Tests: `tests/test_reference_diff.py` (synthetic repositories, invented values, positive and negative cases), `tests/test_pr_reference_review.py`.

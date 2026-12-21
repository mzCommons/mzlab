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

## Not done here

The trusted CI step that requires an independent review on the current head, invalidates a stale approval and treats a change to the guard as sensitive. It needs a workflow that runs from the base branch with read-only credentials and never runs PR code. It stays open in #6071.

Tests: `tests/test_reference_diff.py` (synthetic repositories, invented values, positive and negative cases).

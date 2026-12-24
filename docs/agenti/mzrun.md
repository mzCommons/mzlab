# The `mzrun/2` file (`*.mzrun.json`)

One analysis in one canonical JSON file, in two modes: a `record` replicates a run exactly, a `preset` keeps the parameters only and starts a new analysis. Schema `docs/schemi/mzrun-2.json` (JSON Schema 2020-12, `$id` `mzrun/2`), examples `tests/data/mzrun/` (synthetic, no lab data), test `tests/test_mzrun_schema.py`. `mzlab_core::mzrun` (`crates/mzlab-core/src/mzrun/`) writes and checks it; it is a CLI function (`flow record`, `flow verify`) with no site or app route.

## Build and verify (Rust)
- `build(&Parts)`: the record of a finished run from the `mzflow/2` plan, the `prov/1` and the roles of the files (`samples/1`: the role of each plan input is found by its SHA-256, `pool` is written as `qc`). `resolved` and `seeds` (integer parameters named `seed` or `*_seed`) come from the `prov/1`; `resources`, `decisions` and `limits` are given by the caller.
- `verify(bytes)`: recomputes `self_sha256`, `plan_sha256`, `results_digest` and the hash of every result entity that the `prov/1` also holds; `error.newerFormat` above `min_reader`. `results_digest(entities)` is the digest of "Comparing two records".
- CLI (`flow_mzrun.rs`): `mzlab-cli flow record RUNDIR --roles SAMPLES.json [--decisions LOG] [--out FILE]` reads `plan.json` and `prov.json` of the run folder (the engine commit must be in `prov.json`) and writes empty `resources` and `limits`; `decisions` come from LOG (`actor.md`), else empty; `flow verify FILE [OTHER]` exits 0, or 3 with one line per mismatch (`self_sha256`, `plan_sha256`, `results_digest`, `entity:NAME`; `digest` for a saved `flowrun/1`; OTHER's as `other:NAME`, and `outputs_differ` when the two output digests differ).

## Canonical text and fingerprint
- The canonical text is the one of `flow::value_text` / `Resolved::text()` (`crates/mzlab-core/src/flow/canon.rs`): keys sorted, the shortest number form, UTF-8, LF line ends, no trailing spaces, no spaces between tokens. The number form is that of `canon.rs`; the Python check `json.dumps(sort_keys=True, separators=(",", ":"), ensure_ascii=False)` agrees with it only for integers and strings, so the examples avoid floats with several representations (`5`, not `5.0`).
- `self_sha256` = SHA-256 of the canonical text of the whole object with the key `self_sha256` removed (64 lowercase hex). It is the fingerprint of the file. `plan_sha256` is the SHA-256 of the canonical text of `plan`.
- A file on disk is the canonical text plus one final LF.

## Fields (both modes unless marked)
- `schema` = `mzrun/2`; `kind` = `record|preset`; `min_reader` (integer, 1): the lowest schema version that reads the file.
- `engine`: `name`, `version`, `commit` (40 hex), `platform` (`wasm|native`); optional `target`, `rustc`, `cargo_lock_sha256`, `modules` (module name → SHA-256 of each `.wasm` or native binary). In a preset it is the origin of the parameters.
- `plan`: the `mzflow/2` object verbatim (contract `$defs/mzflow2`) and `plan_sha256`. In a preset the plan inputs are slots: `name` is the slot, `sha256` is 64 zeros and the steps read `file:SLOT`.
- `resolved`: instance → `step` (`id@version`), `algorithm` (`id@version`), `preset`, `params` (EVERY parameter, canonical: `mzflow/2` keeps only the differences from the defaults), `pin` (parameter → `fixed|estimate`), `estimates` (parameter → proof).
- `inputs` (record only): `alias` (`S01`, `BLK_P1`…; letters, digits, `_+.-`, no path, no URL), optional original `name`, `sha256`, `bytes`, `type` (data type of the contract), `role` (`tipo` of `samples/1`), optional `blank_kind` (`solvent|procedure|wash`), `polarity` (`+|-`), `injection_order`, `replicate`, `series`; optional `raw_sha256` (the vendor file) and `converter` `{name, version, image_digest}`.
- `slots` (preset only): `{slot (e.g. blank.procedure), type, role, polarity, min, max}`. `roles_sha256` (record): the `digest` of the `samples/1` document (`samples.md`).
- `resources`: `{kind (library|suspects|adducts|transformations|rules|other), id, version, licence, url, retrieved (YYYY-MM-DD), sha256, bytes, builtin}`. `seeds`: `instance.param` → integer.
- `decisions` (record): the manual acts of the chemist, in order: `{seq, kind (tpdec|feature|role|param), target, before, after, note_sha256, input_sha256, actor}`; the `tpdec/2` decisions of the review are one kind. `actor` (`user|auto|agent`, `actor.md`) is optional: a record with one has `min_reader` 2 (`mzrun::READER`).
- `revisions` (integer) and optional `plan_chain` (the `plan_sha256` of each revision): parameters changed in the middle of a run.
- `runs` (optional): sub-records of a run per polarity (ESI+ and ESI- are two templates merged at the end), each with its own plan, inputs, `prov` and `results`; `merge` `{instance, params, params_sha256}` describes the final step.
- `prov` (record only): the `prov/1` object verbatim. `results` (record only): `entities` (name → SHA-256) and `results_digest` (below).
- `limits`: `{code, detail}`, `code` ∈ `vendor.conversion.external`, `resource.online.unpinned`, `step.nondeterministic`, `engine.differs`, `llm.assisted`, `input.missing`, `preset.param.new`, `preset.param.migrated`.
- `compat`: the report of applying a preset: `{from_engine, changes[{instance, param, kind (new|migrated|removed), value, confirmed}]}`. `related`: `{doi, source_record_sha256}`.
- Mode rules (`if/then`): a record requires `inputs`, `prov`, `results`, `roles_sha256` and `decisions` and has no `slots`; a preset requires `slots` and has no `inputs`, `prov` or `results`.
- Privacy: no absolute path (a name starting with `/`, `\`, `~` or a drive letter such as `C:\` is refused), no URL in an alias. A file carries no lab data and no personal names.

## Record and preset
- `record` replicates a run: same plan, same resolved parameters, same inputs (by SHA-256), same resources, same seeds and decisions. Nothing is a verdict about the chemistry.
- A `preset` (schema contract only: no function builds one) keeps `engine`, `plan` (inputs turned into slots from `role`, `polarity` and the counts), `plan_sha256`, `resolved`, `resources`, `seeds`, `revisions`, `limits`, and drops `inputs` (aliases, hashes, bytes), `roles_sha256`, `decisions`, `prov`, `results`, `runs` and `related`. It is meant to be uploaded to start a new analysis: the user fills each slot with files and the engine checks them against `type`, `role`, `polarity`, `min`, `max`.

## Applying a preset written by another version
- A parameter the running step has and the preset lacks (new): ALWAYS ask for confirmation, never silent; the answer goes in `compat.changes` (`confirmed`) and the limit `preset.param.new` is written.
- A parameter removed, or a new version of a step: a Rust migration or a refusal with `err.flow.step.version`. `mzrun::migrate(bytes)` (`mzrun/migrate.rs`) applies the table of `flow::migrate` to `plan`, `resolved` (with `pin`, `estimates`) and `seeds`: each renamed parameter is a `compat.changes` entry `{kind: migrated, value, confirmed: true}` under the new name, each migrated instance a limit `preset.param.migrated` (`detail`: `g: spectra.msn_graph@1 → @2 (mz_basso → low_mz, …)`), `plan_sha256` and `self_sha256` recomputed; a file with nothing to migrate keeps its content.
- A schema above the reader (`min_reader` greater than the reader's): the file opens read-only with `error.newerFormat` (`new-format.md`), never rewritten.

## Comparing two records
- Verdicts come from `results_digest` only, the SHA-256 of the lines `name<TAB>sha256\n` sorted by name over `results.entities`. It leaves out `ms`, `heap_peak_bytes`, `cached` and the agent.
- `flowrun/1` (`flow run --json`) ends with `digest`: the same `results_digest` over its outputs (`instance.port` → SHA-256), so a run compares to another run or to its record without `flow record` (`flow verify A B`); `report.json` (`run-report/2`, site, app and CLI) carries the same `digest` (over the entities of `prov.json` that are not inputs) and `flow verify` takes it as a file; `prov.json` keeps its `ms` and carries none.
- `identical`: both digests equal. `differs`: same plan and inputs, digests differ (the entities that differ are listed). `not_comparable`: a different plan or other inputs, so the question has no answer.

## Decisions taken
- Storage: OPFS `mzlab/flow/records/`, with an export button; old records are kept.
- No signatures: the fingerprint is `self_sha256`; for a stable public reference the record is deposited and cited with a Zenodo DOI (`related.doi`).
- Raw vendor files are hashed in the background, with progress, so that `raw_sha256` costs no waiting.
- The methods paragraph is English only and generated in Rust from the record.
- Planned, later: RO-Crate (Provenance Run Crate) and mzQC exports.

## Planned
`flow record` and `flow verify` as site (`.wasm` + OPFS) and desktop routes with a parity test (only the CLI has them); browser `prov` for all steps; preset apply; Attributio decisions; UI; ESI+/ESI- merge; exports; e2e replicate.

## From the CLI
- The commit of `engine` comes from `crates/mzlab-cli/build.rs` (`MZLAB_COMMIT`, else `git rev-parse HEAD`); `flow run` writes it in the `prov/1` agent (`build_agent(name, Some(commit))`), the `.wasm` passes `None` and stays commit-free. A run from a build with neither has no commit: `flow record` exits 3 with `err.mzrun.commit` (set `MZLAB_COMMIT` at build time).
- `flow record RUNDIR --roles ROLES.json`: only scan inputs need a role (others are recorded without one; a scan input with none: `err.mzrun.roleMissing`, hint names `--roles`); a role with an empty `sha256` takes it from the run input of the same file name (full name, then last path part), logged on stderr.
  Several: `err.mzrun.roleSeveral`; none while a scan input lacks its role: `err.mzrun.roleNone` (both exit 3, naming the inputs). The same name with another hash: `err.mzrun.roleHash`, with both. `sample table FILE...` hashes real files as `flow run` does (`flow_set::digest_for`: a `.wiff` with its `.wiff.scan`, the files of a `.d` or `.raw` folder).
- The samples of one container (`FILE@ID`) share its hash, so the name decides (`mzrun::ScanName`): the input, the name of the sample (the `label` of `file:FILE@ID` in `prov.json`, which `flow run` writes) or the container, whose role is then the one of all its samples. A run made before the label: name the inputs `FILE@ID` in the roles file.
- `flow verify RECORD [--json]`: mismatches on stderr, exit 3; `--json` writes `{"schema":"verify/1","ok","self_sha256","problems"}` on stdout.

## BP4NTA reporting sheet (`flow bp4nta`, `bp4nta/1`)
- `mzlab-cli flow bp4nta RECORD [--pfas PFAS.json] [--fields FIELDS.json] [--min-fragments N] [--format json|csv] [--out PATH]` (`flow_bp4nta.rs`; engine `mzlab_core::bp4nta`, schema `docs/schemi/bp4nta-1.json`): the 23 fields of the Non-Targeted Analysis Study Reporting Tool (Peter et al., Anal. Chem. 2021, 93, 13870) in its order (Methods: study design, acquisition, processing and analysis; Results: data outputs, QA/QC), each `filled` from the record, `filled_by_note` from `--fields` (field id -> text) or `missing` (listed in `missing`). Not a Flow step: the record exists only after the run.
- With `--pfas` (a `pfas/1` of `table pfas`) every feature gets the PFAS confidence level of Charbonnet et al. (Environ. Sci. Technol. Lett. 2022, 9, 473) beside its Schymanski level, with `reasons` and `next` (what the next level needs). mzLab sets only 5b (at least `min_fragments`, default 2, fluorinated diagnostic fragments: CF3, C2F5, C3F7, C4F9, FSO3) and 4 (5b and one formula left); 1a-3d and 5a need a standard, a library, homologues, a candidate structure or a suspect list and stay the chemist's. `choices` says so.
- Exit 0; 2 usage; 4 `err.bp4nta.input` (unreadable, not `mzrun/2` kind `record`, not `pfas/1`, a bad fields file, or `err.bp4nta.field`: a field id the sheet has not); 6 `--out`. Site: `bp4nta_sheet` of the `.wasm` `flowstat` (same bytes, `tests/test_bp4nta_wasm.py`, JSON and CSV); no page button yet, as the site has no record. Tests: `crates/mzlab-core/src/bp4nta/tests.rs`, `flow_bp4nta_tests.rs`.

## Who gave a value
`Resolved::origin` (`flow/canon.rs`): each activity of `prov/1` has `origin`, parameter -> `user|plan|preset|default`, and each `fixed` parameter of `run-report/2` has the same word. A person's values are the names in the key `user` of the plan's instance: `apply_set` (every `--set`) and `F.setParam` of the page add the name, `F.setParam(..., false)` is for a template or a trial.
Any other written value is `plan`. A measured value has its proof and no `origin`. The key changes neither `params_sha256` nor the cache.

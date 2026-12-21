# Enabling the DOI on Zenodo (once, by the owner)

`CITATION.cff` and `.zenodo.json` are already in the repository. To get a DOI for every release:

1. Go to https://zenodo.org and choose **Log in → Log in with GitHub**; authorise Zenodo's access.
2. Open https://zenodo.org/account/settings/github/ (profile menu → *GitHub*) and press **Sync now**.
3. In the list of repositories find **mzCommons/mzlab** and turn the switch **ON**. (If the repository belongs to an organisation, administrator permission is needed and the Zenodo app must be granted access to the organisation from GitHub → Settings → Applications.)
4. On GitHub create a **release** (Releases → *Draft a new release*, tag for example `v1.0.0`, title and notes, *Publish release*). Zenodo archives it by itself within a few minutes and assigns a DOI to the version and a "concept" DOI that always points to the latest.
5. On Zenodo, on the deposit page, check title, author and license (read from `.zenodo.json`). Copy the **concept DOI**.
6. Fill in `CITATION.cff` the fields `doi`, `date-released` and `orcid` (remove the `#`) and add the same `orcid` to the creator of `.zenodo.json` (Zenodo reads ONLY `.zenodo.json`, GitHub only `CITATION.cff`: `tests/test_citazione.py` checks that title, author, ORCID, license and keywords match), the DOI in the "How to cite" section of the README, and add the DOI badge at the top of the README (Zenodo proposes it on the deposit page).
7. Every later release creates a new version with its own DOI; the concept DOI stays the same.

Note: the content of a release cannot be changed after publication; check `CITATION.cff` before every release.

`codemeta.json` and `docs/biotools.json` (the entry to paste into bio.tools) are generated from `CITATION.cff` by `python3 tools/metadati_software.py`; after changing the version or the keywords, run it again (`--check` fails on drift, `tests/test_metadati_software.py`). The EDAM terms in the bio.tools entry are checked by the bio.tools form when it is submitted.
## Links to the site (related works)

`.zenodo.json` lists the documentation (`/docs/`, *Is documented by*) and the web app (*Is supplemented by*) as related identifiers, and both links are also in the description, so DataCite carries them. Zenodo reads this file only for new releases. For versions already published, edit the record by hand: open the record on Zenodo, press **Edit**, add the two links under **Related works** and the sentence in the description, then **Publish**. Metadata of a published record can be edited without a new version.

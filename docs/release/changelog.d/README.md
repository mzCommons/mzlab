# changelog.d

One file per pull request, for a text of CHANGELOG.md that is longer than the `## Changelog` line of the PR body. Never add lines under «Unreleased» in CHANGELOG.md: two PRs that do it conflict.

```
python3 tools/changelog_fragment.py "Added: **Name of the function** (site, app and CLI): what the user can do now (#123)."
```

It writes `<branch>.md` here. Each entry starts with `Added: `, `Changed: ` or `Fixed: `; further lines of the same entry are indented. A known problem is `Fixed: **Known problem:** ...`, a result to check again `Fixed: **Check again:** ...`.

In the release notes an entry stands for the line of the same kind in the PR body, so the change appears once: the entry says everything that line says. A line of another kind, or with a mark the entry lacks, is listed too. Most PRs need no file: the line is enough. Keep the `## Changelog` line in the body in every case.

At a release `tools/changelog_prs.py` moves the entries into CHANGELOG.md and removes the files. This README stays.

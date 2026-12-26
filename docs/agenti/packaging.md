# Package indexes: MCP registry, Homebrew, winget

`tools/package_indexes.py` builds what package indexes need from a release, and `.github/workflows/packaging.yml` publishes it. Nothing is typed by hand: every checksum comes from `SHA256SUMS` of the release.

## What a release carries
- `release.yml` (job `bozza`) runs `tools/package_indexes.py mcpb` before `SHA256SUMS`: one `mzlab-mcp-<version>-<os>-<arch>.mcpb` per CLI binary. An MCP bundle is a zip with `manifest.json` (MCPB spec 0.3, server type `binary`), `server/mzlab-cli` and the icon. Claude Desktop installs it with a double click and asks once for the work folder (`mzlab-cli mcp --root FOLDER`).
- `packaging.yml` runs after a release is published (called by `release.yml` when it publishes, or on `release: published` when the owner publishes by hand, or by hand with a tag). It writes `server.json`, `Formula/mzlab-cli.rb` and the winget manifests and keeps them as the artifact `packaging-<tag>`.

## Switches (owner)
| Index | Switch | Effect |
|---|---|---|
| MCP registry | repository variable `MCP_REGISTRY_PUBLISH` = `true` | `mcp-publisher` (pinned, Sigstore-verified) logs in with GitHub OIDC and publishes `io.github.mzCommons/mzlab` |
| Homebrew | secret `HOMEBREW_TAP_TOKEN` (write access to `mzCommons/homebrew-tap`) | the formula is pushed to the tap: `brew install mzcommons/tap/mzlab-cli` |
| winget | secret `WINGET_TOKEN` in the environment `stores` | each version after the first goes to `microsoft/winget-pkgs` from the fork of the token's account. One a week at most, and none while one of ours is under review. The first pull request is opened by the owner |

Without a switch the job only writes the files. A refusal of an index is a warning, never a failed release.

What did not go out is in one open issue per channel («winget: a release did not go out by itself»), written by the job `notice` with `tools/publish_channels.py`. The next version that goes out closes it. A channel that the owner has not started yet (no first version in winget, no `HOMEBREW_TAP_TOKEN`) opens none.

## The key of winget
GitHub lets a fine-grained token write only where its account is a member, so it cannot open a pull request on `microsoft/winget-pkgs`. Two ways, same secret:
- **Fork only** (least rights): fine-grained token, repository `winget-pkgs` of the account, Contents read and write. The workflow puts the files on the fork and the issue carries the link that opens the pull request: one click for each version.
- **No click**: a classic token with the scope `public_repo`. It can write to every public repository of its account, so use a second GitHub account that has only the fork, never the owner's. That account accepts Microsoft's contributor agreement on its first pull request.

## winget check
The job `winget manifests` runs `winget validate` on Windows. A warning also counts as a refusal. It then checks that a broken copy is refused.
Then it installs the app from the same files without questions, checks that Windows lists mzLab with the version of the manifest, removes it and checks that it is gone.
- On a release it reads the artifact `packaging-<tag>`, the files that the owner would submit. A refusal does not turn the release red: read the job before you submit.
- On a pull request that changes `tools/package_indexes.py` or the workflow, it writes the files of the latest release with `--only winget`. A refusal is red.
- It sends nothing to Microsoft. The job `winget update` does, on a release, and only if this one passed.
- winget removes the app with `QuietUninstallString`, written by `windows/associations.nsh` since 1.3.0. For 1.2.0 the check writes it by itself.
- The manifest version is `WINGET_SCHEMA`. `microsoft/winget-pkgs` refuses the old ones (`Manifest-Version-Deprecated`): before a submission read the version in its pull request template. The job first updates winget, because the one of the runner may not know that version.
- `ProductCode` in the manifest is the name of the installer's key in Windows (`productName`): without it winget does not find the app that it installed.

## Traps
- The registry checks only that the `.mcpb` address contains "mcp"; clients check `fileSha256`. Rename a bundle and the entry breaks.
- `manifests --tag` reads `SHA256SUMS` from the published release; a draft has no public download address.
- The winget installers are the NSIS `.exe` files (Tauri, per-user). The ARM64 entry uses `mzLab-<version>-Windows-ARM64.exe`.

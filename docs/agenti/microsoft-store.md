# Desktop app in the Microsoft Store

The Windows app is also sent to the Microsoft Store, next to the NSIS installer of every release (that one is unchanged and still installs offline).

## Why an MSIX and not the NSIS `.exe`
- Store policy 10.2.9: an `.exe`/`.msi` listed in the Store must be signed with a certificate of a CA in the Microsoft Trusted Root Program (paid). An **MSIX** is signed by Microsoft when it passes certification, free; the free individual developer account (since Sept 2025, ID + selfie) covers it.
- Tauri makes no MSIX: `tools/store_msix.py` packs the release's own `mzlab.exe` (same bytes as the one inside the NSIS installer) with `AppxManifest.xml` and the tiles of `crates/mzlab-desktop/icons/store/` (made from `icons/icon.png`, Lanczos), using `makeappx.exe` of the Windows SDK of the runner. Version `X.Y.Z` → `X.Y.Z.0` (the Store wants the fourth part 0).
- Manifest: full-trust desktop app (`runFullTrust`, restricted capability: Partner Center asks why; answer «desktop app built with Tauri: reads the user's LC-MS files from any folder and runs its own analysis engine»), the command alias `mzlab.exe` (the CLI and MCP server, `mzlab cli ...`, also from a Store install), the file types of `tauri.conf.json` (`fileAssociations`). WebView2: preinstalled on Windows 11 and pushed to Windows 10; the MSIX carries no WebView2 installer.

## The app knows it came from the Store
`crates/mzlab-desktop/src/msstore.rs`: `GetCurrentPackageFullName` says whether the process has a package identity (run time, so the exe stays identical). In a Store install the Store is the only source of updates: no updater plugin, `selfupdate_check`/`release_check`/`build_check` answer `none`, `update_check`/`update_apply` (web part) answer `{"status":"store"}` and «Check for updates» shows `update.store`.

## Workflows
- `desktop.yml`, Windows build: the step «Microsoft Store package packs» packs the MSIX with a placeholder identity on every build (catches a broken manifest). The step after it (x64, `crates/mzlab-desktop/tests/store_check.py`) signs that package with a certificate made there, installs it, runs `mzlab cli` by its alias, opens a file in the window and checks that the update commands answer `store` and `none`. Called by `release.yml` with `store: true`, it keeps `mzlab.exe` as artifact `mzlab-store-exe-X.Y.Z` (30 days).
- `store.yml`: on `release: published` (not pre-releases) or by hand with a version. Takes the artifact of the same version and tag commit, packs it with the Partner Center identity, uploads it as `mzlab-store-msix-X.Y.Z`, then `msstore publish` (Microsoft Store CLI through `microsoft/microsoft-store-apppublisher`, pinned).
- Certification takes 1-3 days; only one submission at a time, so a refused publish while the last one is in certification is a **warning**, not a red run (the next release sends a newer package). A release published by the `GITHUB_TOKEN` starts no workflow: then run `store.yml` by hand.
- **Off** until all the settings below exist: the job prints which are missing and ends green.

## Owner's steps (once)
1. Partner Center, free individual account: https://storedeveloper.microsoft.com (Microsoft account, ID document and selfie).
2. Apps and games → New product → **MSIX or PWA app**; reserve the name `mzLab` (if taken, another name and the variable `MSSTORE_DISPLAY_NAME`).
3. Product identity page: copy `Package/Identity/Name`, `Package/Identity/Publisher` (`CN=...`), `Package/Properties/PublisherDisplayName` and the Store ID (12 characters).
4. **First submission by hand** (the CLI only updates an app already in the Store): run `store.yml` once by hand with the identity variables set; download the artifact `mzlab-store-msix-X.Y.Z` and upload it in Partner Center → Packages. Fill pricing (free), properties (category Productivity or Education), age rating questionnaire, store listing (description, at least one screenshot), privacy policy URL (`https://github.com/mzCommons/mzlab/blob/main/docs/users/privacy.md`; Win32 apps always need one), the `runFullTrust` justification above. Submit.
5. Microsoft Entra ID app for the automation: Partner Center → Account settings → User management → Microsoft Entra applications → create, role **Manager**; make a client secret. Note tenant ID, client ID, secret and the Seller ID (Account settings → Legal info).
6. GitHub → Settings → Secrets and variables → Actions. Variables: `MSSTORE_PRODUCT_ID`, `MSSTORE_IDENTITY_NAME`, `MSSTORE_PUBLISHER`, `MSSTORE_PUBLISHER_NAME` (optional `MSSTORE_DISPLAY_NAME`). Secrets: `AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`, `AZURE_AD_APPLICATION_SECRET`, `SELLER_ID`. Only the owner types them; never in chat, repo or logs. The client secret expires (at most 24 months): renew it in Entra ID and replace the secret.

Sources (checked 9 Dec 2026): learn.microsoft.com/windows/apps/publish/store-policies (10.2.9, 10.5.1), …/publish/publish-your-app/msi/upload-app-packages, …/publish/msstore-dev-cli/github-actions, …/dev-tools/winapp-cli/guides/tauri, v2.tauri.app/distribute/microsoft-store, blogs.windows.com (free individual registration, 10 Sept 2025).

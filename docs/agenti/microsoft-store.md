# Desktop app in the Microsoft Store

The Windows app is also sent to the Microsoft Store, next to the NSIS installer of every release (that one is unchanged and still installs offline).

## Why an MSIX and not the NSIS `.exe`
- Store policy 10.2.9: an `.exe`/`.msi` listed in the Store must be signed with a certificate of a CA in the Microsoft Trusted Root Program (paid). An **MSIX** is signed by Microsoft when it passes certification, free; the free individual developer account (since Sept 2025, ID + selfie) covers it.
- Tauri makes no MSIX: `tools/store_msix.py` packs the release's own `mzlab.exe` (same bytes as the one inside the NSIS installer) with `AppxManifest.xml` and the tiles of `crates/mzlab-desktop/icons/store/` (made from `icons/icon.png`, Lanczos), using `makeappx.exe` of the Windows SDK of the runner.
- Taskbar, Start and Alt+Tab icons: the pictures of `icons/icon.ico`, written as `Square44x44Logo.targetsize-N.png` with `_altform-unplated` and `_altform-lightunplated`. Without those names Windows shrinks the icon and puts a plate behind it. Windows finds them through `resources.pri`, which `makepri.exe` makes before the packing. A new size goes in `icon.ico`.
- Two names. `Properties/DisplayName` must be the name reserved in Partner Center, letter by letter, or the upload is refused («The name found in the package is not one of your reserved app names»): `STORE_NAME` in `tools/store_msix.py`, next to the identity. `VisualElements/@DisplayName` is what the Start menu and the taskbar show: always `mzLab`. Microsoft ships Windows Terminal this way (`Windows Terminal` and `Terminal`), but no page of Microsoft states the rule for the second name. If the upload refuses it, use the reserved name in both.
- Version `X.Y.Z` → `X.Y.Z.0` (the Store wants the fourth part 0).
- Manifest: full-trust desktop app (`runFullTrust`, a restricted capability: Partner Center asks why, the answer is in the listing file), the command alias `mzlab.exe` (the CLI and MCP server, `mzlab cli ...`, also from a Store install), the file types of `tauri.conf.json` (`fileAssociations`). WebView2: preinstalled on Windows 11 and pushed to Windows 10; the MSIX carries no WebView2 installer.

## The app knows it came from the Store
`crates/mzlab-desktop/src/msstore.rs`: `GetCurrentPackageFullName` says whether the process has a package identity (run time, so the exe stays identical). In a Store install the Store is the only source of updates: no updater plugin, `selfupdate_check`/`release_check`/`build_check` answer `none`, `update_check`/`update_apply` (web part) answer `{"status":"store"}` and «Check for updates» shows `update.store`.

## Workflows
- `desktop.yml`, Windows build: the step «Microsoft Store package packs» packs the MSIX on every build (catches a broken manifest). The step after it (x64, `crates/mzlab-desktop/tests/store_check.py`) signs that package with a certificate made there, installs it, runs `mzlab cli` by its alias, opens a file in the window and checks that the update commands answer `store` and `none`. Called by `release.yml` with `store: true`, it keeps the x64 `mzlab.exe` as artifact `mzlab-store-exe-X.Y.Z` (30 days).
- In 1.3.0 the ARM64 build kept its own program under the same name. `store.yml` reads the processor from the program and takes the x64 one (`--arch x64`).
- By hand from main, the program, the file types and the icons come from the tag of the version. Only the scripts come from main.
- `store.yml`: started by `release.yml` on the tag of the version that it published, by `release: published` when the owner publishes (not pre-releases), or by hand with a version. It is a run of its own: a red one does not touch the release.
  It takes the artifact of the same version and tag commit, packs it with the Partner Center identity, uploads it as `mzlab-store-msix-X.Y.Z`, then installs and starts it and runs the Windows App Certification Kit (`store_check.py --kit`; report in `mzlab-store-report-X.Y.Z`). Last, `msstore publish` (Microsoft Store CLI through `microsoft/microsoft-store-apppublisher`, pinned). A package that fails the checks is not sent.
- The package is always made and tested. It is sent only when the four secrets exist. Without them the job makes the package and ends green: so the package of the first submission can be made before them.
- Before it sends, `tools/publish_channels.py store` asks the Store for the state of the app. `msstore publish` deletes an open submission, so nothing is sent while a version is in certification or a draft waits in Partner Center. The app must be live. After the submission the same command checks that it arrived.
- What did not go out is written in one open issue, «Microsoft Store: a release did not go out by itself», with the reason and what to do. The next version that goes out closes it. The job that writes it (`notice`) sees no key.
- Rehearsal: run `store.yml` by hand with `rehearse` on. It packs and tests, and sends nothing. Do it before a release that changes the package.
- Certification kit, 25 Dec 2026, program of 1.2.0 in the package of today: every required test passes. One optional test fails, «Blocked executables»: the program can start other programs (it opens links and files), which matters only for Windows in S mode. It does not stop a submission.
- `store_check.py` fails with the program of 1.2.0 on one point: that version does not say in its report what the update commands answer. Later versions do.
- Certification takes 1-3 days, one submission at a time. When the last one is through, run `store.yml` by hand with the version that waited, or let the next release send its own.

## Owner's steps (once)
What to write in every field is in [`docs/release/microsoft-store-listing.md`](../release/microsoft-store-listing.md).

### A. Account and name
1. Open https://storedeveloper.microsoft.com and choose an **Individual** account. It is free, for software made outside a business, and asks for a Microsoft account, an identity document and a selfie. The type cannot be changed to Company later. Start from this address: other ways into Partner Center can still ask for a fee.
2. In Partner Center: Apps and games → New product → **MSIX or PWA app**. The name is reserved since 25 Dec 2026: **mzLab Mass Spec** (`mzLab` alone was taken). Microsoft keeps a reserved name for three months: the first submission must arrive before 25 Mar 2027.
3. Product management → Product identity: done on 25 Dec 2026. The values are in every package, so they are not secret: `tools/store_msix.py` holds them, and `PRODUCT_ID` of `store.yml` is the Store ID. `tests/test_store_msix.py` checks them against the Package Family Name.

### B. First submission, by hand
The Store CLI only updates an app that is already in the Store.
1. Actions → store → Run workflow, with the published version. It must end green. Download `mzlab-store-msix-X.Y.Z` and unzip it: inside is `mzLab-X.Y.Z-x64.msix`. No signature is needed, Microsoft signs it. The `mzlab.exe` of a release is kept for 30 days: do this step within that time.
2. Take the screenshots of the same version: `python3 tools/store_shots.py OUTDIR`. Look at each one.
3. Partner Center → the app → Start your submission, then fill the pages in this order: Pricing and availability, Properties, Age ratings, Packages, Store listings (English, United States), Submission options.
4. Packages: wait until the uploaded file shows «Validated». An identity error means that the package does not have the values of step A3.
5. Read the page once more as a visitor would. Then **Submit for certification**. Only the owner presses it.
6. The answer comes by e-mail, in up to three working days. If it is a refusal, the report names the policy: correct that point and submit again. A change of text or pictures needs no new package. A new package needs a higher version number.

### C. Later versions, by themselves
Only after the first version is live. The app must stay free of charge: the Store command does not update paid apps.
1. Partner Center → Account settings → **Tenants**: a Microsoft Entra ID tenant must be linked. «Create Microsoft Entra ID» makes one, free. If the button is grey, a free Azure account (it asks for a phone and a card) makes a tenant. Then «Associate Microsoft Entra ID» wants an administrator of that tenant (`admin@NAME.onmicrosoft.com`, role Global Administrator), not a personal address.
2. Account settings → User management → **Microsoft Entra applications** → create, role **Manager** (the only role that Microsoft names for this; it covers the whole account). Note the tenant ID, the client ID and the Seller ID (Account settings → Legal info).
3. https://entra.microsoft.com → App registrations → the application → Certificates & secrets → New client secret. Copy the **Value**: it is shown once. It lasts at most 24 months.
4. GitHub → Settings → Environments → **stores**. «Deployment branches and tags»: selected, with `main`, `release/*` and the tag `v*`. Then the environment secrets `AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`, `AZURE_AD_APPLICATION_SECRET`, `SELLER_ID`. Only the owner types them; never in chat, repo or logs.
5. `msstore publish` sends the package only. A new text, picture or declaration goes in by hand.

Not certain: Microsoft does not say that an **Individual** account can do this. The pages of the API do not exclude it, and a public guide describes it with one. But the page about users says «Individual accounts do not support multiple users», and one person did not find the tab of step 2 (MicrosoftDocs/windows-dev-docs issue 6153, 2 Oct 2026). The first two steps give the answer.

If the tab is missing, leave the secrets out: every release makes the tested package and the issue says where to upload it.

## Points that a reviewer looks at
- Live generative AI (policy 11.16): the desktop app has the optional assistant (Settings, off by default). So the declaration is **yes**, the description says it, and answers are reported with «Report bug». If the assistant changes, check these three places and `docs/users/privacy.md`.
- Privacy policy (10.5.1): always needed for a Win32 app. It must name what leaves the computer. A new network host goes there in the same PR (`tests/test_privacy_csp.py`).
- The app must work with the network off, and must not update itself (10.2.2): `msstore.rs`.
- Do not declare the app accessible before a test with Narrator and Magnifier on Windows (#6939).

## Sources (checked 25 Dec 2026)
- learn.microsoft.com/windows/apps/publish/store-policies, version 7.20, in force since 22 Oct 2026: 10.1.1, 10.1.3, 10.2.2, 10.2.9, 10.5.1, 11.16.
- …/publish/get-started, …/publish/publish-your-app/msix/ (create-app-submission, categories-and-subcategories, product-declarations, screenshots-and-images, add-and-edit-store-listing-info).
- …/publish/fix-submission-failures, …/publish/publish-your-app/avoid-common-certification-failures, …/publish/msstore-dev-cli/github-actions.
- Names: …/publish/publish-your-app/msix/resolve-submission-errors, …/msix/reserve-your-apps-name; `src/cascadia/CascadiaPackage/Package.appxmanifest` of microsoft/terminal.
- Icons: learn.microsoft.com/windows/apps/design/iconography/app-icon-construction, …/windows/msix/desktop/desktop-to-uwp-manual-conversion. Tauri: v2.tauri.app/distribute/microsoft-store.
- Submission API: …/publish/store-submission-api, …/publish/partner-center/ (create-new-azure-ad-tenant, manage-users-in-partner-center, manage-azure-ad-applications-in-partner-center), learn.microsoft.com/windows/uwp/monetize/manage-app-submissions; steps with an Individual account: nucleusframework.dev/en/docs/microsoft-store/ci.

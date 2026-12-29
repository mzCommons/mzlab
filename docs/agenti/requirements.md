# Minimum computer (site, desktop app, CLI)

The oldest computer mzLab is declared to run on, where each floor comes from, and the measurement that backs it. Lab instrument PCs are often old: the owner wants mzLab to run on them (permacomputing: "care for all hardware"). The user sees no line of it: the closable browser notice (`avviso-browser.js`) appears only when the browser lacks the engine's features or the computer reports under 2 cores or 4 GB.

## Declared floor
| | Site (browser) | Desktop app | CLI (`mzlab-cli`) |
|---|---|---|---|
| Windows | Chrome/Edge 111, Firefox 121 | 64-bit Windows 10 or 11 | prebuilt: 64-bit Windows 10 or 11, Intel/AMD or ARM64 (static C runtime) |
| macOS | Safari 16.4 (macOS 11 Big Sur or later), Chrome 111, Firefox 121 | macOS 11 Big Sur or later, Intel or Apple silicon (`bundle.macOS.minimumSystemVersion`) | prebuilt: macOS 11 on Apple silicon, macOS 10.12 on Intel |
| Linux | Chrome 111, Firefox 121 | glibc 2.35 and WebKitGTK 4.1 (2.42+, as the distributions update it): Ubuntu 22.04, Debian 12 or later | prebuilt: any 64-bit Linux, x86_64 or ARM64 (static musl) |
| CPU | any 64-bit | any 64-bit x86 (no `target-cpu`: baseline SSE2) or Apple silicon | as the app |
| Cores, memory | 2 cores, 4 GB | 2 cores, 4 GB | 2 cores, 4 GB (measured: 2 GB is enough, below) |
| Disk | the browser's storage (OPFS) | 1 GB for the app, plus about 1.5 times the files opened | about 1.5 times the files opened |

The browser floor is fixed in `wasm-potential.md` §8 (the only place that changes it); it is repeated here only to sit beside the others. 32-bit Windows, Windows 7 and 8.1 are below the floor (see Gaps).

## Where each floor comes from
- **Rust 1.97** (`rust-toolchain.toml`) targets: `x86_64-pc-windows-msvc` Windows 10+, `x86_64-unknown-linux-gnu` kernel 3.2+ and glibc 2.17+, `aarch64-apple-darwin` macOS 11.0+, `x86_64-apple-darwin` macOS 10.12+, `*-linux-musl` musl 1.2.5 statically linked ([platform support](https://doc.rust-lang.org/rustc/platform-support.html), [apple-darwin](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html), [musl 1.2.5](https://blog.rust-lang.org/2025/12/05/Updating-musl-1.2.5)). No `target-cpu` or native `target-feature` in `.cargo/config.toml` (only the wasm target has `+simd128`).
- **Tauri 2.12** (`Cargo.lock`): Windows 7+ and macOS 10.15+ for the framework ([prerequisites](https://v2.tauri.app/guides/prerequisites/)); bundle default `LSMinimumSystemVersion` 10.13 ([macOS bundle](https://v2.tauri.app/distribute/macos-application-bundle/)); `tauri.conf.json` sets `bundle.macOS.minimumSystemVersion` `11.0` (test `macos_bundle_declares_macos_11`). WebView2 is preinstalled from Windows 10 1803 (same page).
- **WebView2 on Windows 7/8.1**: the last runtime is 109 ([Microsoft](https://blogs.windows.com/msedgedev/2022/12/09/microsoft-edge-and-webview2-ending-support-for-windows-7-and-windows-8-8-1)), Chromium 109 < the page's floor 111, and Rust's Windows target is 10+: the app floor is Windows 10.
- **macOS**: the page in the app runs in the system WebKit, and part of it is `.wasm` with SIMD (`mzlab-lib-wasm`, `desktop.yml`): it needs Safari 16.4's WebKit, which Apple ships for macOS Big Sur and later ([Safari 16.4](https://support.apple.com/en-gw/102843)). So the app floor is macOS 11, which the bundle declares (`minimumSystemVersion`), and macOS 10.13-10.15 refuses the app with the system's own message.
- **Linux app**: built on `ubuntu-22.04` (`desktop.yml`) against `libwebkit2gtk-4.1`: the AppImage and `.deb` need the build's glibc 2.35 or newer and WebKitGTK 4.1. WebKitGTK ships `navigator.storage` and OPFS off, so the page's engine never started ("this browser is too old"); `webkit_features.rs` turns them on by name, which needs WebKitGTK 2.42 (Sept 2023; both distributions above carry newer security updates). Older: the app logs it and starts as before.
- **Prebuilt CLI** (`release.yml`, `cli-main.yml`): `mzlab-cli-linux-x86_64` and `-linux-aarch64` (static musl: no glibc floor), `mzlab-cli-macos-aarch64` (`macos-latest`) and `mzlab-cli-macos-x86_64` (`macos-15-intel`), with `MACOSX_DEPLOYMENT_TARGET` pinned to Rust's default 11.0 and 10.12 and checked in the Mach-O header; `mzlab-cli-windows-x86_64.exe` (`windows-latest`) and `mzlab-cli-windows-aarch64.exe` (`windows-11-arm`, native), both `+crt-static`: no Visual C++ Redistributable needed, checked. Release and manual runs only; `cli-main.yml` stays Linux x86_64.
- **Memory budget**: the native engine takes a quarter of the RAM, never under 1024 MB (`budget_auto.rs`, `NATIVE_BUDGET_MB`); RAM comes from `/proc/meminfo` or `sysctl hw.memsize`, so on Windows it is unknown and the budget is the 1024 MB floor (`ramUnknown`). On a 4 GB computer the budget is 1024 MB; the chain below peaks far under it.

## Measurement (old computer imitated on Linux)
Tool: `python3 tools/measure_old_pc.py --md OUT.md [--json OUT.json] [--size small|lab] [--configs C:MB:X,...]` (report, not a gate; never fails on a number). It writes synthetic data (`dati_sintetici.full_scan`, `synthetic_data_large.py`; no lab data) and runs a typical chain: `file index` of every file (`--cache`), `trace xic` of three ions per LR file, one `peak table --traces ... --auto`, `sample table` and a Flow run (index, detect@2, align, gap fill, CSV).

Limits per configuration: cores by CPU affinity (`taskset`), memory by `RLIMIT_DATA` (`prlimit --data`: private writable memory, reserved malloc arenas do not count), a slow CPU by SIGSTOP/SIGCONT of the process group (`cpulimit`-style, 4× = 25 % of every 100 ms). Peak = `ru_maxrss` of the child; `≤` means not above the launcher's own peak (exec keeps the old image's high-water mark).

Machine: cloud container, 4 CPUs, 15 GB, release build; `--size lab` (7 LR Full Scan + 6 HR files of 3000 scans, 582 MB). Cells: wall s / peak MB.

| step | 4 cores, no ceiling, 1× | 2 cores, 4 GB, 1× | 2 cores, 2 GB, 1× | 2 cores, 4 GB, 4× slower | 1 core, 2 GB, 4× slower |
|---|---|---|---|---|---|
| file index (13 files, 582 MB) | 5.9 / 152 | 6.5 / 151 | 5.5 / 151 | 23.2 / 152 | 27.4 / 147 |
| trace xic (each of 7 LR files) | 0.01 / ≤ 13 | 0.01 / ≤ 13 | 0.02 / ≤ 13 | 0.01 / ≤ 13 | 0.02 / ≤ 13 |
| peak table --auto (LR) | 0.02 / ≤ 11 | 0.02 / ≤ 11 | 0.02 / ≤ 11 | 0.01 / ≤ 11 | 0.02 / ≤ 11 |
| sample table (HR) | 0.44 / ≤ 11 | 0.51 / ≤ 12 | 0.45 / ≤ 12 | 1.81 / ≤ 12 | 1.73 / ≤ 12 |
| flow run (HR) | 5.8 / 275 | 12.1 / 125 | 11.3 / 123 | 49.2 / 122 | 55.7 / 109 |
| **whole chain** | 12.2 / 275 | 19.2 / 151 | 17.4 / 151 | 74.4 / 152 | 84.9 / 147 |

- Every configuration finished with every step at exit 0; the 2 GB ceiling changes nothing (peak 151 MB). The Flow run's peak follows the cores (275 MB on 4, 109-125 on 1-2): its workers run at once.
- Disk: 824 MB written for 582 MB of data (index cache plus the run's outputs): about 1.4 times the data, hence "1.5 times" above.
- A 3 MB ceiling makes `file index` refuse cleanly (`error.memoryBudget`, exit 2), not crash.
- Limits: one round, one machine; RAM size is not imitated (the budget still reads 15 GB here, so it is less strict than a real 4 GB machine, where it would be 1024 MB: still 4× the peak). The desktop app is measured below.

## CI test
`tests/test_old_pc_limits.py`: the same chain (`--size small`, 3 + 3 files) with 2 cores and a 2048 MB ceiling; fails only if a step exits non-zero or dies (crash, out of memory), never on a time. About 2 s with the prebuilt `mzlab-cli`; Linux only (affinity, rlimit); it calls cargo, so `ci_pytest_aree.py` runs it only when the diff reaches the CLI (and always on push).

## Measurement of the desktop app (Linux)
Tool: `python3 tools/measure_old_pc_app.py --md OUT.md [--json OUT.json] [--size small|lab] [--memory cgroup|rlimit] [--configs ...]` (report, not a gate).
It drives the real window under `xvfb-run` through WebDriver (`tauri-driver` + WebKitWebDriver, package `webkit2gtk-driver`), as a user would, from an empty profile per session: LR session = start, open the 7 LR files (`register_paths`, as a drop), one XIC of three ions over all of them (the XIC dialog); HR session = start, open the 6 HR files, run the default Flow (Import data, Find features).
Same data and limits as above, except memory: a memory cgroup (the RAM the app and its WebKit processes really charge, no swap), because WebKit reserves tens of GB of address space it never touches. Peak = PSS summed over the app and its WebKit processes, sampled every 0.25 s.

Machine: the same container, WebKitGTK 2.52.6, app built with `--profile desktop`; `--size lab`. Cells: wall s / peak MB.

| step | 4 cores, no ceiling, 1× | 2 cores, 4 GB, 1× | 2 cores, 2 GB, 1× | 2 cores, 4 GB, 4× slower | 1 core, 2 GB, 1× |
|---|---|---|---|---|---|
| start (window, page, engine ready) | 2.0 / 441 | 2.4 / 456 | 2.2 / 435 | 6.6 / 428 | 3.2 / 437 |
| open 7 LR files (Full Scan, 18 MB) | 2.2 / 631 | 3.1 / 632 | 2.9 / 603 | 9.0 / 600 | 4.1 / 606 |
| XIC of 3 ions over the 7 files | 0.9 / 712 | 0.8 / 698 | 0.8 / 681 | 2.2 / 648 | 1.2 / 663 |
| open 6 HR files (538 MB, new session) | 5.3 / 1021 | 9.4 / 840 | 8.8 / 904 | 35.5 / 916 | 19.7 / 904 |
| Flow run (detect, align, gap fill) | 7.4 / 1102 | 3.4 / 883 | 2.9 / 899 | 12.2 / 892 | 4.9 / 890 |
| peak of the page's process (WebKitWebProcess) / of the app | 649 / 635 | 654 / 371 | 670 / 393 | 676 / 395 | 654 / 390 |

- Every step finished in every configuration; no process was killed by the 2 GB ceiling. The whole app peaks at 0.9-1.1 GB, about 650 MB of it the page's process (the window, the page and its `.wasm`), so 4 GB leaves room for the system; the native engine follows the cores as in the CLI (635 MB on 4, 370-395 on 1-2).
- The Flow here starts from the indexes the opening already built, so it is faster than the CLI's `flow run`, which indexes first. Disk: 417 MB of profile, indexes and results.
- 1 core with the 4× slow CPU did not finish (stopped after 18 min): a WebKit IPC thread at real-time priority spins on a lock (`pas_lock_lock_slow`, `sched_yield`) while the thread that holds it waits; on 1 of 4 CPUs the kernel lends it the others' real-time budget, so the holder never runs. An effect of the imitation (a real single-core CPU keeps 5 % for others), and 1 core is under the floor.
- `--memory rlimit` (the CLI's `RLIMIT_DATA`): 4 GB passes (20.9 s, the same peaks); with 2 GB the window starts but the files never finish opening: the ceiling counts WebKit's untouched reservations, not memory used.
- The results block under the Flow canvas showed a raw `error.featState` after a run whose nodes all ended done: the app never held the table of a Flow run. Fixed by `feat/table` `hold` (`feat_held.rs`, proof `tests/flow_feattable.rs`); the tool still writes any raw key it sees in the cell.

## Start and open times of the real window, every OS
`e2e_smoke.py` opens 4 synthetic Full Scan files (15 min each) in the real window and prints, as a row of the job summary of `desktop.yml` (not a gate): the page ready (start of the app's setup to the page's engine up), the 4 files open (from ready until they are listed and the TIC is drawn), and the wall time the engine was busy during that (`mzlab://` calls in flight, `smoke.rs`). Polled every 0.1 s.

| System (window) | Page ready | 4 files open | Engine busy in it | Runs |
|---|---|---|---|---|
| Linux, 4 vCPU cloud (WebKitGTK 2.52) | 1.67 s | 1.55 s | 0.13 s | median of 3 |
| Windows runner (WebView2) | 3.29 s | 0.69 s | 0.20 s | 1 (`desktop.yml` run 48086818143) |
| macOS runner (WKWebView) | 5.96 s | 2.98 s | 0.34 s | 1 (same run) |
| Linux runner (WebKitGTK), same run | 5.67 s | 1.10 s | 0.17 s | 1 |

On every system most of the open time is outside the engine (Linux 6.7 times the engine time, Windows 3.4, macOS 8.7): page, files list and drawing, not the transport. One run each on shared runners is too coarse to tell the custom protocol from the page work, so no transport change is proposed; the engine itself never exceeds 0.35 s.

## Gaps (follow-up rows, not raised silently)
- `WIN7-LAB-PCS`: Windows 7/8.1 PCs cannot run the app nor the prebuilt CLI. The page does run there: measured on 26 Dec 2026 (Linux builds of the browsers) in Chromium 109 and Firefox 115.14 ESR: open files, spectra and Drawing in both, a Flow run in Firefox. Differences: colours made with `color-mix()` are missing in Chromium 109, rules with `:has()` in Firefox 115 (the chosen option of Settings and of the new-format card has its own `@supports` rule). `tools/win7_package.py` builds the local server for Windows 7 and the portable package (`serve.md`). Each release has it as a trial. Not tried on a real Windows 7.

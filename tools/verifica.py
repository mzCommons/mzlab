"""One command that checks the whole program and prints a SHORT summary (made to save the reader's time and tokens).
    python3 tools/verifica.py                 # everything: JS syntax, pytest, every e2e that can run here
    python3 tools/verifica.py --quick        # JS syntax + pytest + the e2e smoke test (e2e3): ~2 minutes
    python3 tools/verifica.py --only e2e6,e2e18
    python3 tools/verifica.py --last-failed   # only the e2e that were FAIL in the previous run (.verifica/ultimo.md)
    python3 tools/verifica.py --setup         # first install what is missing (pytest, playwright + chromium), then check
Data, in this order: MZLAB_MZML (or legacy QQQ_MZML); the PRIVATE data repository (Freeesta/mzlab-dati: dati/3200 qtrap/mzML + dam/, real lab files; found by tools/dati_percorsi.py
next to this repository, in a parent folder, in the home or in /workspace, or with MZLAB_DATI=<path> or QQQ_DATI=<path>);
the owner's Mac folders (../Data/mzML); otherwise synthetic look-alikes written by tools/dati_sintetici.py into
.verifica/dati_sintetici/ (then the summary says "sintetici": a pass on synthetic data is weaker than on real data).
Some e2e only make sense with the real data or with a .dam method (MZLAB_DAM or QQQ_DAM): they are reported as SKIP, with why.

Output: one line per check on stdout (OK / FAIL / SKIP, seconds, first error lines), the same summary in
.verifica/ultimo.md, and the full output of every check in .verifica/log/<name>.log. Read the logs only for a FAIL.
Exit code 0 only if nothing failed. `.verifica/` is not committed (.gitignore).
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dati_percorsi import percorso  # the one resolver of the private data repository
from verifica_proc import prepare_feat, run_logged
from verifica_skip import allowed_skips, ci_skips, is_known, known_reds, read_list  # noqa: F401

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / ".verifica"
LOG = OUT / "log"
E2E = ROOT / "tests_e2e"

# What each e2e needs besides a browser. "veri" = the asserts depend on the real lab data (skipped with synthetic data);
# "dam" = needs a .dam method file (QQQ_DAM); "sito" = builds the static site (no network); "wasm" = needs a .wasm the CI builds in its own jobs (never skipped here, left out of `e2e-cambiati`);
# Keep this table up to date when you add an e2e (default: no needs).
NEEDS: dict[str, set[str]] = {
    "e2e9": {"dam"}, "e2e10": {"dam"}, "e2e15": {"dam"}, "e2e_dam_incoerente": {"dam"}, "e2e_load_method": {"dam"}, "e2e_load_meth": {"sito"}, "e2e_cut_copy": {"sito"},
    "e2e_studenti": {"veri"},          # needs the whole series B (7 times, 6 standards): the synthetic files are only a few
    "e2e13": {"sito"}, "e2e_avvio": {"sito"}, "e2e_avvio_shell": {"sito"}, "e2e_budget_avvio": {"sito"}, "e2e_startup_packs": {"sito"}, "e2e_boot_late_modules": {"sito"}, "e2e_panel_shift": {"sito"}, "e2e_pulsante_fermo": {"sito"}, "e2e_drop_libreria": {"sito"}, "e2e_ricerca_centrata": {"sito"}, "e2e_avvio_lingua": {"sito"}, "e2e_corsivo_avvio": {"sito"}, "e2e_mzidx": {"sito"}, "e2e_indice_parallelo": {"sito"}, "e2e_rust": {"sito"}, "e2e_lr": {"sito"}, "e2e_wiff": {"sito"}, "e2e_nat_sul_posto": {"sito"}, "e2e_compressione": {"sito"}, "e2e_name_by": {"sito"}, "e2e_numpress_modulo": {"sito"}, "e2e_agilent": {"sito"}, "e2e_metodo": {"sito"}, "e2e_picchi_qualita": {"sito"}, "e2e_hr_rust": {"sito"}, "e2e_hr_mappa": {"sito"}, "e2e_hr_albero": {"sito"}, "e2e_libreria_wasm": {"sito"}, "e2e_pochi_picchi": {"sito"}, "e2e_libreria_cartella": {"sito"}, "e2e_libreria_scarica": {"sito"},  "e2e_progresso": {"sito"}, "e2e_carico_stabile": {"sito"}, "e2e_pipeline": {"sito"}, "e2e_pipeline_nominal": {"sito"}, "e2e_lettori": {"sito"}, "e2e_lettori_modulo": {"sito"}, "e2e_modulo_irraggiungibile": {"sito"}, "e2e_impronta_opfs": {"sito"}, "e2e_gz_flusso": {"sito"}, "e2e_zip": {"sito"}, "e2e_work_copy": {"sito"}, "e2e_shimadzu": {"sito"}, "e2e_waters": {"sito"}, "e2e_bruker_native": {"sito"}, "e2e_bruker_flex": {"sito"}, "e2e_agilent_ims": {"sito"}, "e2e_uimf": {"sito"}, "e2e_bruker_yep": {"sito"}, "e2e_thermo_modulo": {"sito"}, "e2e_mappa_pda_raw": {"sito"}, "e2e_untarget": {"sito"}, "e2e_identita": {"sito"}, "e2e_source_changed": {"sito"},
    "e2e_flow_web": {"sito"}, "e2e_flow_web_drift": {"sito"}, "e2e_flow_web_estimate": {"sito"}, "e2e_flow_web_export": {"sito"}, "e2e_flow_web_group": {"sito"}, "e2e_flow_web_plausible": {"sito"}, "e2e_flow_web_ident": {"sito"}, "e2e_flow_installed_libs": {"sito"}, "e2e_flow_web_ident2": {"sito"}, "e2e_flow_web_quant": {"sito"}, "e2e_flow_web_lookup": {"sito"}, "e2e_flow_web_rtpredict": {"sito"}, "e2e_flow_web_modelli": {"sito"}, "e2e_flow_web_prov": {"sito"}, "e2e_flow_web_stat": {"sito"}, "e2e_flow_web_struct": {"sito"}, "e2e_flow_web_moiety": {"sito"}, "e2e_flow_web_tabella": {"sito"}, "e2e_flow_centroid_web": {"sito"}, "e2e_flow_motore": {"sito"}, "e2e_flowplan_idle": {"sito"}, "e2e_normative_scarica": {"sito"}, "e2e_zero_egress": {"sito"},      # the Flow tests of «This browser» build every mzFinder .wasm when site/static has none (lib.build_feat): they run where the CI builds it
    "e2e_pannelli_stabili": {"sito"}, "e2e_maker_names": {"sito"}, "e2e_ricerca_dove": {"sito"}, "e2e_ricerca_impostazioni": {"sito"}, "e2e_ricerca_aiuto": {"sito"}, "e2e_memoria_sonda": {"sito"},
    "e2e_sequence": {"sito"},  # the lazy module `sequence` is one of the ROUTES that tools/prepara_sito.py builds
    "e2e_early_files": {"sito"},  # holds back the scripts of the built site
    "e2e_draw_drop_late": {"sito"},  # holds back the editor and a script of the built site
    "e2e_slow_no_word": {"sito"},  # holds back a script of the built site
    "e2e_fondo_poly": {"sito"}, "e2e_mobility_map": {"sito"},
    "e2e_view_layout": {"sito"},  # the engine route lr_layout_check lives in the `rotte` .wasm that tools/prepara_sito.py builds
    "e2e_ms2_annotations": {"wasm"},  # the MS² annotation worker loads the standalone ms2annot module
    "e2e_raw_riaggiunto": {"sito"}, "e2e_raw_recovery": {"sito"}, "e2e_raw_charge": {"sito"}, "e2e_specchio": {"sito"}, "e2e_agilent_riaggiunto": {"sito"},
    "e2e_avvio_lento": {"sito"}, "e2e_righe_subito": {"sito"}, "e2e_flow_transitions": {"sito"}, "e2e_flow_report_live": {"sito"}, "e2e_flow_neg_lr": {"wasm"}, "e2e_llm": {"wasm"}, "e2e_llm_consenso": {"wasm"}, "e2e_struct_ai": {"wasm"}, "e2e6": {"wasm"}, "e2e_decimali": {"wasm"}, "e2e_disegno_chimica": {"wasm"}, "e2e_menu_info": {"wasm"}, "e2e_menu_link": {"wasm"},  # flow_transitions builds the .wasm of mzFinder (lib.py build_feat); wasm: mzFinder built with cargo (over 600 s on a cold runner), the llm module
    # the drawing tests (Ketcher + the drawing engine .wasm): green in the nightly, which has the CI-built .wasm, red in `e2e-cambiati`, which builds the site alone
    "e2e_menu_copia": {"wasm"},  # formula and mass use the selection engine, just like the link menu
    "e2e_draw_summary": {"wasm"},     # the summary of a molecule uses the drawing engine grafo
    "e2e_infusione_grafo": {"wasm"},  # the real cut table needs the msngrafo module
    "e2e_ident_atoms": {"wasm"},      # the atoms behind the peaks come from the msngrafo module
    "e2e_kmd": {"wasm"},              # the PFAS evidence (`pfas-go`) loads wasm-feat/formula, which the site of prepara_sito does not build (tests/test_ci_e2e_cambiati.py guards it)
    "e2e_disegno_schema": {"wasm"},  # reaction mass changes use the drawing engine's calculated labels
    "e2e24": {"wasm"}, "e2e5": {"wasm"}, "e2e_untarget_ecosar": {"wasm"}, "e2e_disegno_appunti_tocco": {"wasm"}, "e2e_disegno_analisi": {"wasm"}, "e2e_disegno_cip": {"wasm"}, "e2e_disegno_esporta": {"wasm"}, "e2e_disegno_verifica": {"wasm"}, "e2e_meccanismo": {"wasm"}, "e2e_parziali": {"wasm"}, "e2e_parentesi_barra": {"wasm"}, "e2e_variable_bond": {"wasm"}, "e2e_disegno_cdxml": {"wasm"}, "e2e_disegno_cdxml_rdkit": {"wasm"}, "e2e_draw_input": {"wasm"}, "e2e_disegno_evidenza": {"wasm"}, "e2e_disegno_sottostruttura": {"wasm"}, "e2e_radicali": {"wasm"}, "e2e_radicali_ms": {"wasm"},
    "e2e_disegno_fukui": {"wasm"},      # the Reactivity tab of the whole site: grafo, molkit and chem
    "e2e_draw_sidebar": {"wasm"},       # the active molecule panel loads molkit
    "e2e_reactivity_worker": {"wasm"},  # the Fukui worker loads molkit and chem from static/wasm-feat, built only by the CI jobs
    "e2e_memoria": {"wasm"},  # its formula and mass labels come from the grafo module, which the site of prepara_sito does not build
    "e2e_memoria_riduzioni": {"wasm"}, "e2e_flow_parent_card": {"wasm"},  # the Pipeline steps, the parent card (molkit, parentcard): static/wasm-feat, built only by the CI jobs
    "e2e_feat_na": {"wasm"}, "e2e_llm_grafici": {"wasm"}, "e2e_msn_un_clic": {"wasm"}, "e2e_flow_msn": {"wasm"}, "e2e_flow_aggiungi_file": {"wasm"}, "e2e_flow_ms2links_ui": {"wasm"}, "e2e_ms2links_slot_page": {"wasm"}, "e2e_pillars_slot_page": {"wasm"}, "e2e_telefono_tabelle": {"wasm"}, "e2e_telefono_tracce_sito": {"wasm"}, "e2e_feat_worker": {"wasm"}, "e2e_feat_run": {"wasm"}, "e2e_frammenti": {"wasm"}, "e2e_integra_base": {"wasm"}, "e2e_ruoli_tempi": {"wasm"}, "e2e_taglio": {"wasm"},   # same: the feature-finder and cut-line tests, found red in `e2e-cambiati` one run at a time
}
# the slowest e2e (seconds, measured in the CI): they start first, so the pool does not end waiting for one of them
SLOW = ["e2e_giro_intestazione", "e2e_giro_intestazione_flow", "e2e_giro_intestazione_campione"]; SOLI = ["e2e_chem_tempo", "e2e_carica_grandi", "e2e_sw_versione", "e2e_disegno_click", "e2e_budget_avvio", "e2e_calc_qui", "e2e_transizioni", "e2e_disegno_longtask", "e2e_apri_subito", "e2e_infusione_albero"]      # SOLI run alone after the pool: carica_grandi fills the browser storage and memory on purpose, sw_versione checks that a deploy shows at the first reload inside the 3 s navigation budget of the worker (a loaded machine spends it), disegno_click times the slowest event of a click at CPU x4 (96-152 ms alone, up to 208 ms beside three busy processes, 216-696 ms on the CI pool); budget_avvio takes the best long task at CPU x4 (113 ms in the pool of a slow CI runner against a 100 ms budget, 10 s test; the rounds of the same run spread 110-164 ms), so it runs alone like disegno_click; calc_qui (30 ms a keystroke), transizioni (150 ms a frame) and disegno_longtask read a ceiling too and went red at random in the pool of the night (18-21 Dec 2026); the tests beside them never starve; chem_tempo builds the chem .wasm (cargo, LTO) when no site is there and starved e2e_integra_hr past its cap beside it; apri_subito (first progress row within 100 ms) takes about 30 ms alone and took 130 ms in the pool of a CI runner; infusione_albero reads a ceiling of 50 ms on the redraw of its table and took 70 ms there (22 Dec 2026)
# A test that is long by construction gets a cap of its own (seconds), never lower than --timeout: e2e_impaginazione sweeps 16 page configurations
# (13 with an MRM panel, 3 full scan) and every menu of each; 179 s on a fast machine (129 + 50), over the 150 s of `e2e-cambiati` on a CI runner.
# The three Flow «This browser» tests build a site, run the native `flow run` and the page for every case: e2e_flow_neg_lr alone is 9 min per case (6 cases),
# e2e_flow_web_group 20 min and e2e_flow_web_modelli 13 min when three run together (measured with the .wasm already built).
# e2e_chem_tempo and e2e_disegno_fukui build the chem .wasm (cdylib + LTO, sci-form) when no site is there: minutes on a CI runner.
# e2e_normative_screen builds the debug test binary of mzlab-cli to write its run folder: over 150 s on a cold CI runner.
# e2e_reset empties the browser storage and starts the page again 18 times: 126-130 s alone on a fast machine, killed at 150 s on a CI runner.
CAP_PROPRIO = {"e2e_chem_tempo": 600, "e2e_disegno_fukui": 600, "e2e_reset": 300, "e2e_impaginazione": 420, "e2e_flow_neg_lr": 3600, "e2e_flow_web_group": 1800, "e2e_flow_web_modelli": 1800, "e2e_normative_screen": 1200}
def cap_of(name: str, timeout: int) -> int:
    return max(timeout, CAP_PROPRIO.get(name, 0))
NOT_TESTS = {"lib", "synth"}          # helpers and measurements, not tests
# e2e3 plus the e2e that were red on main without anybody seeing it (the CI used to run only e2e3): download menu, buttons, settings, axes, spectra.
# About 3 minutes together on a laptop; the whole set (python3 tools/verifica.py) stays the rule before every merge.
SMOKE = ["e2e3", "e2e_opfs_promote", "e2e8", "e2e18", "e2e19", "e2e20", "e2e_spettro", "e2e_hr_nearest", "e2e_hr_composizione", "e2e_pannelli2",
         "e2e_hr_isotopi", "e2e_picchi", "e2e_a11y_dati", "e2e_safari_ipad", "e2e_safari_mac", "e2e_safari_canvas", "e2e_isolamento", "e2e_groups_drag", "e2e_disegno_taglia_incolla"]
# The TP table component, the guided tour, the header walk, the two-part catalog, the integration drags, the start-up budget, the start-up packs and the stable first paint join the smoke round on Chromium Linux only (the PR job): not yet measured on Firefox, WebKit and Windows.
SMOKE_CHROMIUM_LINUX = ["e2e_tabui_tptab", "e2e_tour", "e2e_giro_intestazione", "e2e_giro_intestazione_flow", "e2e_giro_intestazione_campione", "e2e_giro_intestazione_tempo", "e2e_lingua_parti", "e2e_integrazioni", "e2e_budget_avvio", "e2e_groups_for", "e2e_startup_packs", "e2e_primo_disegno"]
# Only on Firefox and WebKit (the night): on Chromium the full round has them.
SMOKE_OTHER_BROWSERS = ["e2e_report_privacy"]
# Console messages that are known and harmless (not counted as browser errors).
BENIGN = [r"allow-scripts and allow-same-origin", r"/api/(ping|bye|live)", r"ERR_ABORTED", r"'reqfail', '[^']*/static/vendor/ketcher/[^']*', 'NS_BINDING_ABORTED'", r"JavaScript Error: \"Failed to load \S*\. A ServiceWorker intercepted the request and encountered an unexpected error\.\" \{file: \"[^\"]*/sw\.js\"", r"api/formula\?f=C2H6Qq", r"status of 400",
          r"Layout was forced before the page was fully loaded", r"cross-world service worker resource mismatch",
          r"IndexedDB transaction that was not yet complete has been aborted due to page navigation"]   # Firefox: notices about styles and about a reload while a write was in flight (the test reloads on purpose), not errors   # aborted requests (Chromium ERR_ABORTED, Firefox NS_BINDING_ABORTED and its service-worker notice) = page reloaded or closed by the test


NOT_RUN = "TIMEOUT budget, not run"      # the marks of a test the --budget kept from running or cut: never read as a known red (NOTO) or as a pass
CARGO_MARKS = ("cargo", "cli_command")      # a test source with one of these starts the CLI or the native example: the binaries are built once before the e2e
CUT = "TIMEOUT budget, cut"
PROGRESS = False                          # a line when each e2e starts and one when it ends, on stderr: only with --budget / --part / --only / --changed (the CI), a normal run stays short
HEARTBEAT = 120                           # seconds between the "still running" lines of a long step
DEADLINE: float | None = None      # --budget: after it nothing starts and what runs is cut, so the report is always written (a CI step killed from outside leaves none)


def sh(cmd, log: Path, timeout: int, env=None, cwd=ROOT) -> tuple[int, str, float]:
    t0, cut = time.time(), False
    if DEADLINE is not None:
        if DEADLINE - t0 < 1:
            out = f"{NOT_RUN}: the time budget of this run (--budget) was spent before it started"
            log.write_text(out, encoding="utf-8")
            return 124, out, 0.0
        if DEADLINE - t0 < timeout:
            timeout, cut = int(DEADLINE - t0), True
    # the tests print m/z, deltas, symbols: on Windows the console is cp1252 and a print of «Δ» or «🔗» stopped the test with UnicodeEncodeError (CI job windows-chromium)
    env = {**(env if env is not None else os.environ), "PYTHONIOENCODING": "utf-8", "PYTHONUTF8": "1"}
    # The child writes into the log file in its own process group and a timeout kills the whole group (verifica_proc.py): one hung script
    # fails after its cap instead of silencing the job (PR #3586: 29 min of nothing).
    try:
        rc, hung = run_logged(cmd, log, timeout, env, cwd, HEARTBEAT, T0 if PROGRESS else None)
        tail = (f"{CUT} after {timeout} s: the run's time (--budget) ended" if cut else f"TIMEOUT after {timeout} s (the script and its child processes were killed)") if hung else ""
        out = log.read_bytes().decode("utf-8", "replace") + (f"\n{tail}" if tail else "")
    except FileNotFoundError as e:
        out, rc = f"command not found: {e}", 127
    log.write_text(out, encoding="utf-8")
    return rc, out, time.time() - t0


def has(mod: str) -> bool:
    return subprocess.run([sys.executable, "-c", f"import {mod}"], capture_output=True).returncode == 0


def get_env(suffix: str, default: str | None = None) -> str | None:
    """Read MZLAB_<suffix> or QQQ_<suffix> (MZLAB_* takes precedence)."""
    return os.environ.get(f"MZLAB_{suffix}", os.environ.get(f"QQQ_{suffix}", default))


def browser_name() -> str:
    """chromium (default), firefox or webkit (the engine of Safari): --browser or MZLAB_BROWSER / QQQ_BROWSER; tests_e2e/lib.py reads the same variable."""
    return get_env("BROWSER", "chromium")


def setup() -> None:
    pip = [sys.executable, "-m", "pip", "install", "-q"]
    for extra in ([], ["--break-system-packages"]):
        if subprocess.run(pip + extra + ["pytest", "playwright", "numpy"], capture_output=True).returncode == 0:
            break
    if has("playwright"):
        subprocess.run([sys.executable, "-m", "playwright", "install", "--with-deps", browser_name()], capture_output=True)
        subprocess.run([sys.executable, "-m", "playwright", "install", browser_name()], capture_output=True)


def browser_ok() -> bool:
    if not has("playwright"):
        return False
    code = "import sys; sys.path.insert(0, %r)\nimport chromium_cloud; chromium_cloud.abilita()\nfrom playwright.sync_api import sync_playwright\nwith sync_playwright() as p: p.%s.launch().close()" % (str(ROOT / "tools"), browser_name())
    return subprocess.run([sys.executable, "-c", code], capture_output=True, timeout=120).returncode == 0


def i18n(results) -> None:
    """Both interface languages: catalogs, keys, static HTML, glossary, no Italian outside the catalogs (tools/controlla_i18n.py)."""
    t0 = time.time()
    p = subprocess.run([sys.executable, str(ROOT / "tools" / "controlla_i18n.py")], capture_output=True, text=True, encoding="utf-8", errors="replace")
    out = (p.stdout or "") + (p.stderr or "")
    (LOG / "i18n.log").write_text(out, encoding="utf-8")
    results.append(("languages (i18n)", "FAIL" if p.returncode else "OK", time.time() - t0, out.strip().splitlines()[:6] if p.returncode else []))


def codice(results) -> None:
    """The index of the code can be generated and covers every source file (tools/indice.py); the size limits do not get worse (tools/controlla.py)."""
    subprocess.run([sys.executable, str(ROOT / "tools" / "indice.py")], capture_output=True)          # refresh the generated docs/agenti/mappa.md
    for name, script, args in (("code map", "indice.py", ["--verify"]), ("size limits", "controlla.py", [])):
        t0 = time.time()
        p = subprocess.run([sys.executable, str(ROOT / "tools" / script)] + args, capture_output=True, text=True, encoding="utf-8", errors="replace")
        out = (p.stdout or "") + (p.stderr or "")
        (LOG / f"{script[:-3]}.log").write_text(out, encoding="utf-8")
        results.append((name, "FAIL" if p.returncode else "OK", time.time() - t0, out.strip().splitlines()[:6] if p.returncode else []))


KNOWN_GREEN_ROUNDS = 3


def known_greens(results, known: dict[str, str]):
    """A line of noti_rossi.txt whose e2e passes for KNOWN_GREEN_ROUNDS runs in a row becomes a FAIL until the line is removed (streaks in .verifica/noti_verdi.json: a local file, CI does not restore it)."""
    f = OUT / "noti_verdi.json"
    try:
        series = json.loads(f.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        series = {}
    stato = {n: st for n, st, _dt, _notes in results}
    series = {n: c for n, c in series.items() if n in known}
    for n in known:
        if stato.get(n) == "OK":
            series[n] = series.get(n, 0) + 1
        elif stato.get(n) == "FAIL":
            series[n] = 0
    try:
        f.write_text(json.dumps(series), encoding="utf-8")
    except OSError:
        pass
    return [(f"noti_rossi: {n}", "FAIL", 0, [f"green for {c} runs in a row: remove the line from tools/noti_rossi.txt"]) for n, c in series.items() if c >= KNOWN_GREEN_ROUNDS]


def js_syntax(results) -> None:
    web = ROOT / "mzlab" / "web"
    tmp = OUT / "js"; tmp.mkdir(parents=True, exist_ok=True)
    if not shutil.which("node"):
        results.append(("JS syntax", "SKIP", 0, ["node not installed"])); return
    t0, errs = time.time(), []
    files = [f for f in web.glob("*.js") if f.name not in ("elements.js",)]
    for f in files:
        src = f
        if f.name in ("browser-worker.js", "archivio.js", "qqq-db.js", "draw.js", "disegno-barra.js", "disegno-font.js", "disegno-cerca.js", "disegno-frammenti.js", "disegno-parziali.js", "disegno-taglio.js", "disegno-meccanismo.js", "disegno-radicale.js", "disegno-indigo.js", "disegno-menu.js", "disegno-pannelli.js", "disegno-selezione.js", "disegno-link.js", "disegno-molfile.js", "disegno-etichette.js", "parentesi.js", "sw.js", "rust-worker.js", "rust-bridge.js", "rust-scans.js", "migra.js", "manifesto.js", "pulizia.js", "rust-recycle.js", "rust-diff.js", "rust-centroidi.js", "rust-opfs.js", "rust-metodo.js", "mappa3d.js", "workflow.js", "fair.js", "perf.js", "xic-spettro.js", "xic-lente.js", "qualita.js", "peaks-worker.js"):        # module-style files: checked as .mjs (as the CI does)
            src = tmp / (f.stem + ".mjs"); shutil.copy(f, src)
        p = subprocess.run(["node", "--check", str(src)], capture_output=True, text=True)
        if p.returncode:
            errs.append(f"{f.relative_to(ROOT)}: " + (p.stderr.strip().splitlines() or ["?"])[-1])
    html = (web / "index.html").read_text(encoding="utf-8")
    inline = "\n".join(re.findall(r"<script(?: type=\"text/plain\" id=\"shell\")?>(.*?)</script>", html, re.S))
    page = tmp / "page.js"; page.write_text("\n".join((web / n).read_text(encoding="utf-8") for n in CORE_JS) + "\n" + inline, encoding="utf-8")
    p = subprocess.run(["node", "--check", str(page)], capture_output=True, text=True)
    if p.returncode:
        errs.append("explore.js e compagni + script inline di index.html: " + (p.stderr.strip().splitlines() or ["?"])[-1])
    (LOG / "sintassi_js.log").write_text("\n".join(errs) or "ok", encoding="utf-8")
    results.append(("JS syntax", "FAIL" if errs else "OK", time.time() - t0, errs[:5]))


def pytest(results, timeout) -> None:
    if not has("pytest"):
        results.append(("pytest", "SKIP", 0, ["pytest not installed: python3 tools/verifica.py --setup"])); return
    # serial pytest needs 20+ min on 4 CPUs (1800 s with xdist); one serial cargo build up front: under xdist the tests that call cargo built together and one worker sat 1800 s on `--example native` (test_valida_hr.py); the cargo shim first in PATH as in test.yml, so no `cargo run` holds the lock for minutes (night 43)
    env = None if os.name == "nt" else {**os.environ, "PATH": str(ROOT / "tools" / "ci_cargo") + os.pathsep + os.environ.get("PATH", "")}; par = ["-n", "auto", "--dist", "loadfile"] if has("xdist") else []
    for pkg in (["-p", "mzlab-feat-wasm", "--example", "native"], ["-p", "mzlab-cli"]) if shutil.which("cargo") else []:
        rc, out, dt = sh(["cargo", "build", "--release", "--locked", *pkg], LOG / "pytest-cargo.log", 1500, env=env)
        if rc: results.append(("pytest (cargo build)", "FAIL", dt, out.strip().splitlines()[-6:])); return
    # faulthandler dumps the stack of a test that runs for over 7 min, so a hang names its test in the log (the dots do not)
    rc, out, dt = sh([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "-o", "faulthandler_timeout=420", "--durations=10", *par, "tests"], LOG / "pytest.log", timeout, env=env)
    last = [l for l in out.strip().splitlines() if re.search(r"passed|failed|error", l)][-1:] or out.strip().splitlines()[-1:]
    fails = [l for l in out.splitlines() if l.startswith(("FAILED", "ERROR"))][:6]
    results.append(("pytest", "OK" if rc == 0 else "FAIL", dt, (fails or []) + last if rc else last))


def data_dir() -> tuple[Path, str]:
    """Real lab mzML if found (MZLAB_MZML / QQQ_MZML, the data repository, the Mac folders), otherwise synthetic look-alikes."""
    for cand in (get_env("MZML"), percorso("dati/3200 qtrap/mzML"), ROOT.parent / "Data" / "mzML",
                 ROOT.parent / "esempio_conversione" / "mzml"):
        if cand and (Path(cand) / "B_FullMass-t0.mzML").exists():
            return Path(cand), "veri"
    return sintetici(), "sintetici"


def sintetici() -> Path:
    """The synthetic look-alikes (tools/dati_sintetici.py), written once into .verifica/dati_sintetici/."""
    syn = OUT / "dati_sintetici"
    if not (syn / "B_FullMass-t0.mzML").exists():
        sys.path.insert(0, str(ROOT / "tools"))
        import dati_sintetici
        dati_sintetici.make(syn)
    return syn


def con_golden(n: str) -> bool:
    """An e2e that answers from committed golden data (tests_e2e/golden_ref.py): they exist only for the synthetic files, never for real lab data."""
    return "golden_ref" in (E2E / f"{n}.py").read_text(encoding="utf-8")


def hrms_dirs() -> list[Path]:
    """Folders with high-resolution Orbitrap files: the two cuttings of the private data repository (HRMS/) and, on the owner's Mac, the whole files."""
    hrms_env = get_env("HRMS")
    c = [percorso("dati/HRMS"), Path(hrms_env) if hrms_env else None, ROOT.parent / "Data" / "HRMS"]
    return [d for d in c if d and d.is_dir() and any(d.glob("*.mzML"))]


def hr_round(results) -> None:
    """Technical numbers of the real Orbitrap files (tools/prova_hr.py); nothing to check, only information."""
    dirs = hrms_dirs()
    if not dirs:
        results.append(("prova_hr", "SKIP", 0, ["no HRMS folder (mzlab-dati/HRMS or ../Data/HRMS)"])); return
    for d in dirs:
        rc, out, dt = sh([sys.executable, str(ROOT / "tools" / "prova_hr.py"), str(d)], LOG / "prova_hr.log", 900)
        results.append((f"prova_hr {d.parent.name}/{d.name}", "OK" if rc == 0 and "ERROR" not in out else "FAIL", dt,
                        [l[:200] for l in out.strip().splitlines()]))


def dam_file() -> Path | None:
    name = "Lab_inq_FullMass_pos_max480.dam"            # e2e15 also wants Lab_inq_MRM_Flufe.dam in the same folder
    for cand in (get_env("DAM"), percorso(f"dati/3200 qtrap/dam/{name}"), ROOT.parent / "Data" / "dam - Metodi" / name,
                 ROOT.parent / "QqQ" / "Metodi inquinanti" / name):
        if cand and Path(cand).exists():
            return Path(cand)
    return None


def judge(out: str, rc: int) -> list[str]:
    """Problems found in an e2e output: failed steps, Python errors, real browser errors."""
    probs = []
    for l in out.splitlines():
        s = l.strip()
        if re.search(r"['\"]FAIL|^FAIL\b|\bFAIL ", s) or s.startswith(("Traceback", "AssertionError", "TimeoutError", "TIMEOUT")):
            probs.append(s[:220])
    m = re.search(r"BROWSER ERRORS (\d+)\n(.*?)(?:\n\S|\Z)", out, re.S)
    if m and int(m.group(1)):
        errs = [e for e in out[m.end(1):].splitlines()[1:int(m.group(1)) + 1] if e.strip() and not any(re.search(b, e) for b in BENIGN)]
        probs += ["browser error: " + e.strip()[:200] for e in errs]
    if rc and not probs:
        probs.append(f"exit with code {rc}: " + (out.strip().splitlines() or [""])[-1][:200])
    return probs


SKIP_LINE = re.compile(r"""^\(?\s*(?:['"][^'"]*['"],\s*)?['"]?SKIP\b""")


def judge_state(out: str, rc: int) -> tuple[str, list[str]]:
    """FAIL (problems of judge()), SKIP (a line starts with SKIP: the checks did not run; the lines are the reasons) or OK."""
    probs, why = judge(out, rc), [l.strip()[:200] for l in out.splitlines() if SKIP_LINE.match(l.strip())]
    return ("FAIL", probs) if probs else ("SKIP", why) if why else ("OK", [])


CORE_JS = ("explore.js", "pannelli.js", "grafici.js", "picchi.js", "eventi.js")       # explore.js split by topic, in the order of index.html


from verifica_alone import second_look  # noqa: E402
from verifica_aree import DOCS, NO_E2E, changed_tests, covers, named_tests  # noqa: E402,F401  (the --changed table lives in verifica_aree.py)


def last_failed() -> set[str]:
    """Names of the e2e that were FAIL in the previous run, read from .verifica/ultimo.md (the lines «- FAIL e2e6 (50 s): ...»)."""
    try:
        text = (OUT / "ultimo.md").read_text(encoding="utf-8")
    except OSError:
        return set()
    return {m.group(1) for m in re.finditer(r"^- FAIL +(e2e\w*)", text, re.M) if (E2E / f"{m.group(1)}.py").exists()}


T0 = time.time()


# measured seconds of the e2e that last more than a few seconds in the smoke round (Chromium/Linux CI); every other test counts WEIGHT_DEFAULT
WEIGHT = {"e2e_giro_intestazione": 123, "e2e_giro_intestazione_flow": 116, "e2e_giro_intestazione_campione": 128, "e2e_giro_intestazione_tempo": 30}
WEIGHT_DEFAULT = 6


def parte_di(names: list[str], k: int, n: int, plain: bool = False) -> list[str]:
    """Part k of n (1-based) of the e2e `names`, the same on every call.
    Night (the CI of notte.yml): the slow ones first, dealt in turn; part 1 also runs syntax, texts and prova_hr, so it gets one slot per two rounds of the others and the slowest e2e (SLOW) go to the other parts.
    plain (--smoke --part): longest first (WEIGHT, else WEIGHT_DEFAULT; ties by name), each test to the part with the least time so far, so the parts take about the same time."""
    if plain:
        load, out = [0] * n, []
        for x in sorted(names, key=lambda x: (-WEIGHT.get(x, WEIGHT_DEFAULT), x)):
            j = load.index(min(load)); load[j] += WEIGHT.get(x, WEIGHT_DEFAULT)
            if j + 1 == k: out.append(x)
        return out
    rank = [x for x in SLOW if x in names] + [x for x in names if x not in SLOW]
    wheel = [*range(2, n + 1), 1, *range(2, n + 1)] if n > 1 else [1]
    return [x for i, x in enumerate(rank) if wheel[i % len(wheel)] == k]


def skip_why(need: set[str], *, dam: bool, src: str, only: bool, sito_pronto: bool) -> str:
    """Why an e2e with these NEEDS is skipped ("" = it runs). The `sito` ones run only when named (--only) or when the CI says the full site is in place (--site-ready)."""
    return ("needs a .dam file (MZLAB_DAM / QQQ_DAM)" if "dam" in need and not dam else
            "only with the real lab data" if "veri" in need and src != "veri" else
            "builds the site with Pyodide: run it apart (--only)" if "sito" in need and not only and not sito_pronto else "")


def e2e(results, only, timeout, kind, jobs: int = 1, parte: tuple[int, int] | None = None, sito_pronto: bool = False, plain: bool = False) -> None:
    names = sorted(p.stem for p in E2E.glob("e2e*.py") if p.stem not in NOT_TESTS)
    if only:
        names = [n for n in names if n in only]
    if parte:
        keep = set(parte_di(names, *parte, plain=plain))
        names = [n for n in names if n in keep]
    if not browser_ok():
        results.append(("e2e (no browser)", "SKIP", 0, ["no browser: Playwright/Chromium not available (python3 tools/verifica.py --setup); every e2e was dropped"])); return
    mz, src = data_dir()
    dam = dam_file()
    env = dict(os.environ, MZLAB_MZML=str(mz), QQQ_MZML=str(mz), PYTHONUNBUFFERED="1", RUSTUP_AUTO_INSTALL="0")  # tools/prepara_sito.py installs the toolchain once; a test may not
    if dam:
        env["MZLAB_DAM"] = str(dam)
        env["QQQ_DAM"] = str(dam)
    if jobs > 1:
        env["MZLAB_E2E_PARALLEL"] = "1"
        env["QQQ_E2E_PARALLEL"] = "1"          # tests_e2e/lib.py: every test takes a free port and its own work folder
    todo, out_by = [], {}
    for n in names:
        need = NEEDS.get(n, set())
        why = skip_why(need, dam=bool(dam), src=src, only=bool(only), sito_pronto=sito_pronto)
        if why:
            out_by[n] = (n, "SKIP", 0, [why])
        else:
            todo.append(n)
    env_sint = dict(env, MZLAB_MZML=str(sintetici()), QQQ_MZML=str(sintetici())) if src == "veri" and any(con_golden(n) for n in names) else env
    def one(n, log=""):
        rc, out, dt = sh([sys.executable, str(E2E / f"{n}.py")], LOG / f"{n}{log}.log", cap_of(n, timeout), env=env_sint if con_golden(n) else env, cwd=ROOT)
        state, probs = ("FAIL", [NOT_RUN]) if out.startswith(NOT_RUN) else judge_state(out, rc)
        probs = [x for x in probs if x.startswith(CUT)] + [x for x in probs if not x.startswith(CUT)]      # the mark of a cut test comes first
        if PROGRESS:
            print(f"[{time.time() - T0:5.0f} s] {state:4} {n} ({dt:.0f} s)", file=sys.stderr, flush=True)      # a hang shows in the CI log
        return (n, state, dt, probs[:4])
    if todo:           # the page the tests open is the built site with the Rust engine (tests_e2e/lib.py Run)
        rc, _out, dt = sh([sys.executable, str(ROOT / "tools" / "prepara_sito.py")], LOG / "prepara_sito.log", 3600, env=env)   # cold cache: engine, libraries, 9 reader families
        if rc:
            results.append(("site for the e2e (tools/prepara_sito.py)", "FAIL", dt, ["see .verifica/log/prepara_sito.log"])); return
    if shutil.which("cargo") and any(any(m in (E2E / f"{n}.py").read_text(encoding="utf-8") for m in CARGO_MARKS) for n in todo):      # the tests that call `cargo run` would each wait on cargo's build-folder lock, or rebuild a stale tree, inside the timeout of their own: build the two binaries once
        for pkg in (["-p", "mzlab-cli"], ["-p", "mzlab-feat-wasm", "--example", "native"], *([["-p", "mzlab-lettori", "--example", "thermo_synthetic"]] if any("thermo_synthetic" in (E2E / f"{n}.py").read_text(encoding="utf-8") for n in todo) else [])):      # the generator of the synthetic .raw only for the tests that run it
            rc, _out, dt = sh(["cargo", "build", "--release", "-q", *pkg], LOG / "precompila.log", 3000, env=env)
            print(f"[{time.time() - T0:5.0f} s] cargo build {' '.join(pkg)} before the e2e: rc {rc}, {dt:.0f} s", file=sys.stderr, flush=True)      # the CI log shows what the build cost
            if rc:
                results.append((f"cargo build {' '.join(pkg)} (before the e2e)", "FAIL", dt, ["see .verifica/log/precompila.log"])); return
        exe = ROOT / "target" / "release" / ("mzlab-cli.exe" if os.name == "nt" else "mzlab-cli")
        if exe.is_file():      # the tests start this binary (tests_e2e/cli_cmd.py cli_command) instead of a `cargo run` each
            env["MZLAB_CLI"] = env_sint["MZLAB_CLI"] = str(exe)
    man = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
    if shutil.which("cargo") and shutil.which("wasm-bindgen") and any("build_feat(" in (E2E / f"{n}.py").read_text(encoding="utf-8") for n in todo) and not (man.is_file() and '"feat"' in man.read_text(encoding="utf-8")):
        failure = prepare_feat(ROOT, LOG, env, sh)
        if failure:
            results.append(failure)
            return
    # every test takes a free port and its own work folder (tests_e2e/lib.py), the site tests too: they all run in the same pool, the slowest first
    from concurrent.futures import ThreadPoolExecutor
    slow = [n for n in SLOW if n in todo]
    with ThreadPoolExecutor(max_workers=max(1, jobs)) as ex:
        for r in ex.map(one, slow + [n for n in todo if n not in slow and n not in SOLI]):
            out_by[r[0]] = r
    out_by.update({n: one(n) for n in SOLI if n in todo})
    done = [out_by[n] for n in names]
    results.extend(second_look(done, lambda n: one(n, ".alone"), DEADLINE) if parte else done)
    results.append(("data used by the e2e", "INFO", 0, [f"{src}: {mz}" + (f" · .dam: {dam.name}" if dam else " · no .dam")]))


def checks_first(results, rapida: bool, night: bool) -> None:
    """Syntax, texts, limits, pytest and prova_hr. The night (--part) skips pytest: its own jobs run it, and a second serial one took 1800 s of part 1 (50 e2e not run)."""
    js_syntax(results)
    i18n(results)
    codice(results)
    if not night:
        pytest(results, 1800)
    if not rapida:
        hr_round(results)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--quick", action="store_true", help="syntax + pytest + e2e3")
    ap.add_argument("--only", default="", help="only these e2e, comma-separated (e.g. e2e6,e2e18)")
    ap.add_argument("--no-e2e", action="store_true")
    ap.add_argument("--browser", choices=("chromium", "firefox", "webkit"), help="browser of the e2e tests (default chromium; webkit = the Safari engine)")
    ap.add_argument("--smoke", action="store_true", help="only the smoke e2e (SMOKE), without JS syntax and pytest: it is the round of the CI «browser» job")
    ap.add_argument("--setup", action="store_true", help="install pytest, playwright and chromium if missing")
    ap.add_argument("--timeout", type=int, default=600, help="seconds per e2e (default 600)")
    ap.add_argument("--parallel", type=int, default=max(1, min(6, (os.cpu_count() or 2) - 1)),
                    help="e2e run together (default: CPU - 1, at most 6; 1 = one at a time)")
    ap.add_argument("--last-failed", action="store_true", help="rerun only the e2e that were FAIL in the previous round (.verifica/ultimo.md)")
    ap.add_argument("--part", default="", metavar="K/N", help="only part K of N of the complete run (the CI of notte.yml): part 1 also does syntax, texts and prova_hr (pytest has its own jobs in the night), every part a share of the e2e")
    ap.add_argument("--budget", type=int, default=0, metavar="S", help="seconds for the whole run (notte.yml): when spent, no test starts, the running one is cut and the report is written (the tests not run are FAIL)")
    ap.add_argument("--site-ready", action="store_true", help="the built site with every .wasm is in place (notte.yml): the e2e that need `sito` run in --part mode too")
    ap.add_argument("--changed", action="store_true", help="only the e2e that concern the files changed against origin/main (see AREE); with core files it runs them all")
    ap.add_argument("--show-ok", dest="show_ok", action="store_true", help="also print the OK lines (otherwise only FAIL/SKIP and the count)")
    a = ap.parse_args()
    if a.browser:
        os.environ["MZLAB_BROWSER"] = a.browser
        os.environ["QQQ_BROWSER"] = a.browser
    LOG.mkdir(parents=True, exist_ok=True)
    if a.setup:
        setup()
    results: list = []
    t0 = time.time()
    global DEADLINE, PROGRESS
    DEADLINE = t0 + a.budget if a.budget else None
    PROGRESS = bool(a.budget or a.part or a.only or a.changed)
    parte = tuple(int(x) for x in a.part.split("/")) if a.part else None
    if parte and not (len(parte) == 2 and 1 <= parte[0] <= parte[1]):
        ap.error("--part wants K/N with 1 <= K <= N")
    if not a.smoke and not a.last_failed and not a.only and (not parte or parte[0] == 1):      # --only = e2e only: `--only e2e_rust` after part 5 ran a second pytest past 1800 s
        checks_first(results, a.quick, bool(parte))
    if not a.no_e2e:
        only = {s.strip().removesuffix(".py") for s in a.only.split(",") if s.strip()} or (set(SMOKE) | (set(SMOKE_OTHER_BROWSERS) if browser_name() != "chromium" else set(SMOKE_CHROMIUM_LINUX) if sys.platform.startswith("linux") else set()) if a.quick or a.smoke else set())
        if a.last_failed and not only:
            only = last_failed()
            if not only:
                results.append(("e2e", "INFO", 0, ["no e2e FAIL in the previous round (.verifica/ultimo.md)"]))
        run = True
        if a.changed and not only:
            sel, why = changed_tests()
            results.append(("e2e scelti da --changed", "INFO", 0, [why]))
            run, only = sel != {"-"}, (sel if sel not in (None, {"-"}) else set())
        if run and not (a.last_failed and not only):
            e2e(results, only, a.timeout, "", a.parallel, parte, a.site_ready, plain=a.smoke)
    known = known_reds()
    extra = known_greens(results, known)
    results = ci_skips(results, allowed_skips(), bool(os.environ.get("GITHUB_ACTIONS")))
    results = [(n, "NOTO", dt, ["known: " + known[n]] + notes[:1]) if st == "FAIL" and is_known(n, notes, known, browser_name()) else
               (n, "FAIL", dt, (["NUOVO"] if n.startswith("e2e") else []) + notes) if st == "FAIL" else (n, st, dt, notes)
               for n, st, dt, notes in results] + extra
    fails = [r for r in results if r[1] == "FAIL"]
    lines = [f"# Verifica QqQ lab ({time.strftime('%Y-%m-%d %H:%M')}, {time.time() - t0:.0f} s, browser {browser_name()}): "
             + ("TUTTO OK" if not fails else f"{len(fails)} FAIL"), ""]
    for name, st, dt, notes in results:
        lines.append(f"- {st:4} {name}" + (f" ({dt:.0f} s)" if dt else "") + (": " + " | ".join(notes) if notes and (st != "OK" or name.startswith("prova_hr")) else ""))
    skips = [f"{r[0]} ({(r[3] or ['?'])[0][:60]})" for r in results if r[1] == "SKIP" and r[0].startswith("e2e")]
    lines += ["", f"SKIP: {len(skips)} e2e did not run their checks (not OK): " + ", ".join(skips)] if skips else []
    timed = sorted((r for r in results if r[0].startswith("e2e") and r[1] in ("OK", "FAIL") and r[2]), key=lambda r: -r[2])[:5]
    if timed:
        lines += ["", "The 5 slowest e2e: " + ", ".join(f"{r[0]} {r[2]:.0f} s" for r in timed)]
    lines += ["", "Full logs: .verifica/log/<name>.log (read them only for the FAIL ones)."]
    text = "\n".join(lines)
    (OUT / "ultimo.md").write_text(text + "\n", encoding="utf-8")
    if a.show_ok:
        print(text)
    else:          # fewer tokens for whoever reads it: only what is not OK, plus how many are OK (the full list is in .verifica/ultimo.md)
        ok = [r for r in results if r[1] == "OK"]
        print("\n".join([lines[0], ""] + [l for l in lines[2:] if not l.startswith("- OK")] +
                         [f"OK: {len(ok)} checks (list in .verifica/ultimo.md)"]))
    if fails:      # the last lines of the log name the failing checks, whoever reads only the tail of the job log
        names = ", ".join(r[0] for r in fails)
        print(f"FAILED: {len(fails)} check(s): {names}")
        if os.environ.get("GITHUB_ACTIONS"):
            print(f"::error title=verifica::{len(fails)} check(s) failed: {names}")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()

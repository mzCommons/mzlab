"""The renamed families keep their English names: the old Italian ones must not come back. One `Family` per rename (what is searched, where, which files name the old words on purpose);
each file is read once and searched whole, and only a file with a hit is read by line. A word that is Italian on purpose goes in `skip` of its family, never out of the pattern."""
import re
import subprocess
from dataclasses import dataclass
from functools import cache
from pathlib import Path
from typing import Callable

import pytest

ROOT = Path(__file__).resolve().parent.parent
SELF = "tests/test_no_old_names.py"
CODE = (".py", ".rs", ".md", ".yml", ".json", ".sh", ".js", ".toml")
PAGE = (".js", ".mjs", ".py", ".md", ".html", ".json")
RENAME = {"tests/test_controlla_inglese.py", "tools/english_rename_map.py"}   # the rename tool and its test name the old words
REMAINING = "docs/agenti/english-remaining.md"


@cache
def tracked() -> tuple[str, ...]:
    """The files of the repository, the new ones not yet added included."""
    out = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=ROOT, capture_output=True, encoding="utf-8", check=True).stdout
    return tuple(f for f in sorted(set(out.split("\0"))) if f and f != SELF and not f.startswith(("mzlab/web/vendor/", "mzlab/web/esempi/", "graphify-out/", "site/")) and (ROOT / f).is_file())


@cache
def text(f: str) -> str:
    data = (ROOT / f).read_bytes()
    return "" if b"\0" in data else data.decode("utf-8", errors="ignore")


@dataclass(frozen=True)
class Family:
    name: str
    old: re.Pattern
    where: Callable[[str], bool]
    skip: frozenset | set = frozenset()
    line_ok: Callable[[str], bool] = lambda line: False   # a line that may keep the old word
    clean: Callable[[str], str] = lambda line: line       # what is taken off a line before the search


def kinds(*suffixes: str) -> Callable[[str], bool]:
    return lambda f: f.endswith(suffixes)


def code(f: str) -> bool:
    return f.endswith(CODE) and "/vendor/" not in f


# the registry files and their tests; other files use these words for other things (data groups, benchmark columns)
ACTION_FILES = re.compile(r"mzlab/web/(azioni[\w-]*|eventi|spettro|visualizza|dda|uv-azioni|liste|libreria|arrange|workflow|metodo-incl|integra-estremi|fair-azioni|elementare|dad-mrm|composizione|area-copia|xic-spettro|sim-ui|picchi|mappa|grafici|gradiente|etichette-picchi|paletta|barra|explore|pannelli)\.js|tests/test_azioni[\w]*\.py|tests_e2e/e2e_(menu_coerenti|ms2_clic|scorciatoie|sim_wiff|fair)\.py|docs/agenti/actions\.md")
CALC_FILES = {"docs/agenti/data-3200.md", *(f"mzlab/web/{f}" for f in ("index.html", "calc-addotti.js", "calc-qui.js", "calc-qui-html.js", "calc-qui-ui.js", "calc-qui-pannello.js", "lang/en/calcqui.js"))}
LOADER_AREAS = ("mzlab/web/", "TP_Mine/", "flow/", "tools/", "tests/", "tests_e2e/", "docs/agenti/")
RUST_WORDS = ["apri", "scrivi", "chiave", "lunghezza", "percorso", "nodo", "nome", "dati", "membri"]   # whole snake_case / CamelCase segments; each rename slice adds its words
# not Rust identifiers: the file-name family (tools/dati_*.rs), repository paths (`tests/dati/`, `dati/HRMS/`), the private repo name and JSON keys named in comments
RUST_KEEP = re.compile(r"mzlab-dati|scansione_dati|(?<=[a-z\]])\.nome\b|dati_percorsi|dati_sintetici|[A-Za-z0-9_.-]*/dati(?=/)|(?<![A-Za-z0-9_])dati/")
RUST_STRING = re.compile(r'r(#*)"(?s:.*?)"\1|"(?:\\.|[^"\\])*"')   # string contents (JSON keys, labels) follow their own families
TABLE_FILES = (
    "crates/mzlab-feat/src/view.rs", "crates/mzlab-feat/src/qc.rs", "crates/mzlab-feat/src/report.rs", "crates/mzlab-feat/src/norm.rs",
    "crates/mzlab-feat/src/filters.rs", "crates/mzlab-feat/src/filters_blank.rs", "crates/mzlab-ops/src/run/table/", "crates/mzlab-feat-table-wasm/",
    "TP_Mine/js/36_feature_qc.js", "TP_Mine/js/37_feature_table.js", "TP_Mine/js/38_feature_export.js", "mzlab/web/rapporto-flow.js",
    "tests/test_pipeline_contract.py", "tests/test_feat_table_wasm.py", "crates/mzlab-cli/src/flow_table", "crates/mzlab-cli/src/flow_view_tests.rs",
)
TABLE_SKIP = {"crates/mzlab-feat/src/view.rs", "crates/mzlab-feat/tests/view.rs"} | RENAME
TABLE_KINDS = kinds(*PAGE, ".css", ".rs", ".yml")
# the code that refuses an old registry or pipeline record, and its tests, name the old id
REFUSAL = {"crates/mzlab-feat/tests/hypo_registry_format.rs", "crates/mzlab-feat/src/hypo.rs"}
RECORD_FILES = re.compile(r"tests_e2e/e2e_(attributio_pipeline|pipeline|tabui_rapporto)\.py|TP_Mine/js/3[2-5][^/]*\.js")

FAMILIES = [
    # the fields of an action of the registry (actions/1) and its API (AZIONI.register, get, list, ...); the layout engine still has its own `voci` (a later rename)
    Family("action fields", re.compile(r"\b(gruppo|viste|visibile|disponibile|scorciatoia|doppioOrd|scarico|pulisciMenu|conTasto|inCampo|pannelloDi|contestoGrafico|premuto|TASTI|Contesto|Azione|Scorciatoia|VoceAzione)\b"
                 r"|\b(nome|esegui|ordine|icona|sotto|attiva|voci|voce|vista)\s*:"
                 r"|(?<!LAYOUT)(?<!STATO)(?<!scorc)(?<!ESP)\.(nome|esegui|ordine|icona|sotto|attiva|voci|voce|vista)\b"),
           lambda f: bool(ACTION_FILES.fullmatch(f)), line_ok=lambda line: "LAYOUT.geometria" in line),
    Family("action API", re.compile(r"\bAZIONI\.(registra|voce|voci|per|elenco|scarichi|pulisci|esegui|mostra|pronta|icona|testo|premuto|conTasto|inCampo|pannelloDi|contestoGrafico|formato)\b|azioni/1"),
           lambda f: f.endswith((".js", ".py", ".md", ".html")) and "vendor/" not in f, {REMAINING}),
    # CALCQUI.groups/lists/losses, ids lists/losses/adducts
    Family("calculator", re.compile(r"\bgruppi\b|[\"'](liste|perdite|addotti)[\"']|cq\.g\.(liste|perdite|addotti)|\bfunction (liste|perdite|addotti)\b|\blisteRows\b|CALCQUI\.(apri|cerca|apriAddotti|apriPerdite)\b|\bapriAddotti\b|\bapriPerdite\b|\bgruppo\b"),
           CALC_FILES.__contains__),
    # the action registry, the side-by-side arrangement and the panel-undo module
    Family("commands", re.compile(
    r"\b(COMANDI|COMANDI_TAB|AFFIANCA|chiudiPannello|riapriPannello|apriAnnullabile|senzaGestore)\b"
    r"|(?<![/\w-])(comandi|affianca)\.js|pannelli-annulla|tolto-box|\baff-(sep|menu|grip|prev|live|drag|bar)\b|[\"']aff\.|disp\.affianca"
), kinds(*PAGE, ".css"), RENAME),
    # the folders and files of docs/; `documenti/studi/` is a folder of the private data repository, not of this one
    Family("docs cited", re.compile(r"(?<![\w/])docs/(inventari|letteratura_cc|rilascio|studi|utenti)\b|TOOLTIP-(disegno|liste|pannelli|spettri)|SCHEDA_[A-Z]+\.md|SCHEDE\.md|WORKFLOW_NOTTE|PROVE_SU_CARTA|coppie_isomeri_rt|siti_sperimentali|\btp_noti\b"),
           lambda f: True, RENAME | {"tools/italian_words.tsv"}),
    # command-line flags of the tools (no aliases); `msn rules --lista` is the refusal test of the old CLI flag; the `cancello` flags follow their own family
    Family("flags", re.compile(r"(?<![\w-])--(uscita-esportazione|timsdata-versione|uscita-sorbenti|senza-controlli|ultimi-falliti|trfp-versione|altezza-min|sito-pronto|senza-disco|rt-genitore|elimina-raw|mz-genitore|senza-wasm|robustezza|controlla|sintetico|sintetici|senza-e2e|paralleli|pacchetto|mostra-ok|minimizza|etichetta|dettaglio|aggiorna|completo|cambiati|peggiori|varianti|rapporto|versione|tetto-gb|sospetti|solo-fmt|sorbenti|serie-lr|rinomine|registri|registra|librerie|genitore|composti|campioni|campione|campagna|aggiungi|profilo|scenari|tabelle|oracolo|massimo|elimina|cursore|analisi|maquina|scrivi|elenco|tutto|misura|uscita|verita|nativo|lavoro|giorni|veloce|ultimi|taglio|rapida|minimo|ignora|gruppo|gruppi|genera|evento|esteso|debole|bracci|atteso|prova|lista|fonte|vista|togli|tetto|stato|serie|scala|reale|passi|parte|nuovi|lotto|denso|ciclo|cicli|altri|aiuti|solo|seme|semi|giri|dati|tipo|sito|riga|nota|fumo|crea|oro)(?![\w-])"),
           code, {"crates/mzlab-cli/src/msn_rules/tests.rs"}),
    # the side-list groups: GROUPS, GROUPSFOR, GROUPSTAB, groups*.js, TPGROUPS_VIEW, groups/1
    Family("groups", re.compile(r"\b(GRUPPI|GRUPPIPER|GRUPPI_ETI|GRUTAB|TPGRUPPI_VIEW|GRUPPI_FIXTURE_WRITE)\b|(?<![/\w-])gruppi(-nome|-per|-tab|-dnd|-vista)?\.js|gruppi/1|gruppi-1|gruppi-vista|gruppi_(vista|fixture)|e2e_gruppi|test_gruppi|data/gruppi"),
           lambda f: f.endswith(PAGE) and not f.startswith("mzlab/web/lang/"), RENAME),
    # HISTORY, HistoryStack, history.js, pushFields, history.* keys
    Family("history", re.compile(r"\b(STORIA|StoriaPila|pushCampi)\b|(?<![/\w-])storia\.js|[\"'`]storia\.[a-z]"), kinds(*PAGE), RENAME),
    # lang/en/errors-*.js, draw-*.js, ...: no Italian area name in a path, a loader list or a doc
    Family("lang areas", re.compile(r"lang/(?:en|<L>|\*)/(?:grafo-msn|librerie|canali|comandi|mappe|tabpicchi|valida|disegno(?:-cip|-evidenza|-sottostruttura|-verifica)?)\.js|errori-|altre-(?:a11y|feat|lv|press|xicbtn|\*)|grafo-msn|lang/(?:en|<L>|\*)/errori"),
           lambda f: code(f) or f.endswith(".html") and "/vendor/" not in f, {REMAINING}),
    # the lazy script loader is `loadScript`: a call left behind throws in the page the first time it runs
    Family("script loader", re.compile(r"(?<![\w/-])carica(?![\w-])(?!\.js)"),
           lambda f: f.startswith(LOADER_AREAS) and f.endswith((".js", ".mjs", ".cjs", ".py", ".md", ".html")) and "/vendor/" not in f, {"tools/controlla_i18n.py", "tools/english_rename_map.py"}),
    Family("Rust identifiers", re.compile(r"(?<![A-Za-z0-9])(" + "|".join(RUST_WORDS) + r")(?![a-z0-9])"), kinds(".rs"), clean=lambda line: RUST_KEEP.sub("", RUST_STRING.sub('""', line))),
    Family("Rust names in the docs", re.compile(r"::(" + "|".join(RUST_WORDS) + r")(?![a-z0-9])|(" + "|".join(RUST_WORDS) + r")_(solo|indicizzato)"),
           lambda f: f.startswith("docs/agenti/") and f.endswith(".md")),
    # saved-format ids, English and versioned: an old record is refused, never converted
    Family("format ids", re.compile(
    r"(?<![\w-])(livelli/1|ipotesi/1|riga/1|feature_pipeline-2\.json)(?![\w])"
    r"|riga_tracce|(?<![\w-])riga\.json"  # bare names too: output file names, ids, prose
    r"|\"sources\"\s*:\s*\[[^\]]*\"(regola|sospetti|rottura|rete|famiglia|importata)\""  # old hypothesis source labels in fixtures
    r"|\"rottura\+"  # the old label of a cleavage product
    r"|(?<![\w-])hypotheses/2(?![\w])|(?<![\w-])(non_cercata|non_trovata)(?![\w])"  # the registry with Italian outcomes
    r"|Q3_osservato|Q3_consigliato|RT_attesa_min|finestra_RT_min|scansioni_ms2|intensita_rel_%"  # the Italian keys of the Dig transitions
), lambda f: code(f) and not f.startswith("docs/studies/"), REFUSAL | {REMAINING}),
    Family("feature_pipeline version", re.compile(r"feature_pipeline/[12](?!\d)"), lambda f: code(f) and not f.startswith("docs/studies/"),
           REFUSAL | {REMAINING, "mzlab/web/workflow.js", "tests/test_pipeline_recipe.py"}),
    # the JSON of the table engine (view spec, view, qc/2, report/2); the common words only in its own files, the TP family keeps its keys until its own rename
    Family("table keys", re.compile(r"\b(normalizza|filtra|min_rilevati|min_altezza|bianco_larga|repliche_min|celle_bianco|istd_esente|bianco_ripiego|area_totale|cv_mediano|m1_su_m|righe_con_picco)\b"),
           TABLE_KINDS, TABLE_SKIP, line_ok=lambda line: "error.viewSpecOld" in line),
    Family("table words", re.compile(r"\b(etichette|scartate|tenute|fattori|bianchi|rilevate|mirate|riempite|assenti|conteggi|regola|valore|righe)\b"),
           lambda f: f.startswith(TABLE_FILES) and TABLE_KINDS(f), TABLE_SKIP, line_ok=lambda line: "error.viewSpecOld" in line),
    # keys of regole_tp/2 and feature_pipeline/1 that no other format uses, quoted; the readers of an old file and their tests name them
    Family("TP rules", re.compile(r'"(passi_max|livello_previsione|direzione_rt|gruppi_almeno_uno|almeno_uno|piu_polare|meno_polare|fotocatalisi|ozono_cloro|metabolismo_I_II|registro_sha256|congelato|eredita|richiede)"'),
           lambda f: f.endswith((*PAGE, ".rs", ".yml")) and not f.startswith(("tests/golden/attributio/", "tools/valida/")), RENAME | {"crates/mzlab-feat/tests/hypo.rs", "crates/mzlab-feat/tests/hypo_rules2.rs"}),
    # common words elsewhere, checked only where the pipeline record is read or written
    Family("pipeline record", re.compile(r'(\.|\[")(parametri|prove|padre|ingressi|sospetti|esecuzioni)\b'), lambda f: bool(RECORD_FILES.fullmatch(f))),
]


# without its lookarounds and word borders a pattern matches more and runs several times faster: it only picks the files to read by line
BORDERS = re.compile(r"\(\?<?[!=][^()]*\)|\\b")


@cache
def loose(old: re.Pattern) -> re.Pattern:
    return re.compile(BORDERS.sub("", old.pattern))


def hits(family: Family, name: str, body: str) -> list[str]:
    if not loose(family.old).search(body):
        return []
    return [f"{name}:{n}" for n, line in enumerate(body.splitlines(), 1) if family.old.search(family.clean(line)) and not family.line_ok(line)]


@pytest.mark.parametrize("family", FAMILIES, ids=lambda f: f.name.replace(" ", "-"))
def test_the_old_names_are_gone(family):
    files = [f for f in tracked() if family.where(f) and f not in family.skip]
    assert files, "the family searches no file: its paths moved"
    found = [h for f in files for h in hits(family, f, text(f))]
    assert not found, found[:20]


def test_the_old_paths_are_gone():
    docs = re.compile(
    r"^docs/(inventari|letteratura_cc|rilascio|studi|utenti)/"
    r"|^docs/inventories/TOOLTIP-(disegno|liste|pannelli|spettri)"
    r"|^docs/studies/rosina/(FONTI|SCHEDE|SCHEDA_\w+|WORKFLOW_NOTTE)\.md$|^docs/studies/workflow/PROVE_SU_CARTA\.md$"
    r"|^docs/literature_cc/(RAPPORTO\.md|coppie_isomeri_rt|siti_sperimentali|tp_noti)")
    assert [f for f in tracked() if docs.search(f)] == []
    assert not (ROOT / "docs/schemi/feature_pipeline-2.json").exists() and (ROOT / "docs/schemi/feature_pipeline-3.json").exists()


def test_the_lang_areas_are_the_english_ones():
    names = {p.stem for p in (ROOT / "mzlab/web/lang/en").glob("*.js")}
    assert not names & {"errori-flow", "altre-lv-predef", "disegno", "librerie", "canali", "comandi", "mappe", "tabpicchi", "valida", "grafo-msn"}
    loader = text("mzlab/web/lang/en.js")
    assert all(f'"{n}"' in loader for n in names), sorted(n for n in names if f'"{n}"' not in loader)

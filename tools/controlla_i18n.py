"""Checks the interface texts of mzLab (English only: mzlab/web/lang/en/<area>.js). Part of `python3 tools/verifica.py --quick`.

    python3 tools/controlla_i18n.py            # checks; exit code 1 if something is wrong
    python3 tools/controlla_i18n.py --list   # also lists, file by file, Italian words still found outside the catalog

What is checked:
 1. every key used (`t("..")`, `data-i18n*="..")`, keys of Python messages) exists in the catalog; no orphan key;
 2. ICU braces and placeholders are well formed; a `t("key")` without parameters never asks for a placeholder;
 3. the text written in the static HTML (elements with data-i18n*) equals the catalog;
 4. no Italian left: no frequent Italian word in the string literals of the browser code, nor in the catalog itself
    (motivated exceptions are in tools/i18n_eccezioni.txt);
 5. the glossary (lang/glossario.json): no text uses a form the glossary says to avoid (`evita_en`, e.g. "parent ion");
 6. lang/contesto/<area>.json (same stem as lang/en/<area>.js) describes every key that has parameters, each in the file of its key's area;
 7. every `err.*` / `error.*` / `warn.*` / `note.*` key a crate can send (literals in crates/, see CRATE_*) has a text, app, CLI and assistant too (same catalog, else the key appears raw); the allow list CRATES_WITHOUT_TEXT says why a key never reaches a student;
 8. names of other programs, vendors and people stay out of the texts; 9. menu labels and Flow buttons have no articles (tools/controlla_menu.py).
The catalog is plain JSON inside `I18N.add("en", { ... });`: the first and the last line are cut off and the rest is parsed as JSON.
"""
from __future__ import annotations

import html
import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

import controlla_menu
import lang_catalog

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"
LANG = WEB / "lang"
EXCEPTIONS = ROOT / "tools" / "i18n_eccezioni.txt"

# JS files whose strings must already be free of Italian (grows as the parts of the work migrate files)
MIGRATED = {"mzlab/web/elementare.js", "mzlab/web/elementare-pannello.js", "mzlab/web/visualizza.js", "mzlab/web/barra.js", "mzlab/web/paletta.js", "mzlab/web/browser.js", "mzlab/web/calcola.js", "mzlab/web/calc-addotti.js", "mzlab/web/calc-addotti-html.js", "mzlab/web/draw.js", "mzlab/web/mappa3d.js", "mzlab/web/explore.js", "mzlab/web/ordine.js", "mzlab/web/conversione.js", "mzlab/web/cartella-carica.js", "mzlab/web/cartella-puntata.js", "mzlab/web/cartella-puntata-desktop.js", "mzlab/web/pannelli.js", "mzlab/web/grafici.js", "mzlab/web/picchi.js", "mzlab/web/eventi.js", "mzlab/web/tooltip.js", "mzlab/web/i18n.js", "mzlab/web/icons-modi.js", "mzlab/web/index.html", "mzlab/web/modi.js", "mzlab/web/perdite.js", "mzlab/web/perf.js", "mzlab/web/scroll.js", "mzlab/web/settings.js", "mzlab/web/spettro.js", "mzlab/web/tables.js", "mzlab/web/help.js", "mzlab/web/liste.js", "mzlab/web/libreria.js", "mzlab/web/livelli.js", "mzlab/web/dda.js", "mzlab/web/composizione.js", "mzlab/web/origine.js", "mzlab/web/banco.js", "mzlab/web/libreria-worker.js", "mzlab/web/hr.js", "mzlab/web/tabs.js", "mzlab/web/touch.js", "mzlab/web/xlsx.js", "mzlab/web/xic-spettro.js", "mzlab/web/xic-lente.js"}
# not checked for Italian words: third-party code, TP Mine, the catalogs themselves
SKIP_DIRS = ("mzlab/web/vendor/", "mzlab/web/lang/", "mzlab/web/esempi/", "TP_Mine/", "flow/", "target/", "pkg/", "crates/")
SKIP_FILES = {"mzlab/web/elements.js"}

# frequent Italian words (those that are also English words are left out: a, e, per, in, ...)
ITALIAN_WORDS = set("""il lo la le gli dei del della delle degli dello nel nella nelle nei negli sul sulla sulle sui con una uno
che non sono è più può puoi hai hanno ogni tutti tutto tutte nessun nessuna nessuno questo questa questi queste quello quella
carica caricare scegli scegliere apri aprire chiudi chiudere annulla salva salvare scarica scaricare elimina cancella
mostra nascondi seleziona trascina rilascia aggiungi rimuovi copia incolla nuovo nuova nuovi vecchio file-non
dati spettro spettri picco picchi errore errori attendi attendere caricamento prova esempio esempi aiuto
perché quando dove come anche ancora già ora poi solo senza dopo prima fra tra dalla dallo dalle dagli sia siamo
cromatogramma cromatogrammi traccia tracce tempi picco segnale intensità asse assi fondo scheda schede pannello pannelli grafico grafici
campione campioni bianco bianchi integrazione integrare aree tabella tabelle riga righe colonna colonne valore valori nome nomi tipo tipi
esperimento esperimenti precursore precursori ione ioni frammenti frammento perdita perdite neutra neutre massa masse formule addotto addotti
libreria librerie contaminante contaminanti risoluzione bassa alta ingrandisce ingrandire ingrandito riduci allarga vista intera barra
laterale voce voci clic destro sinistro doppio rotella tasto tasti premi premere selezionato selezionati selezione scelta attivo attiva attivi
acceso spento spenta accesa vuoto vuota mancano manca serve servono puoi possono vedere vedi guarda leggi scrivi scrivere scritto copiato
salvato esporta esportare immagine sovrapposti impilati cascata sottrai sottrazione sottratto livello retta curva mediana massimo minimo
intervallo larghezza altezza lunghezza unità secondi minuti ore giorni avviso attenzione alcuni alcune almeno oltre sopra sotto accanto
dentro fuori quale quali cui mentre però quindi invece infatti ormai sempre mai meno molto poco troppo bene male durante fino verso circa
tramite nell nella sull sugli dall dell nello sullo dagli negli quel quella quelli numero numeri picchi cosa cose modo modi
nessuno scheda chiaro scuro rilevamento rilevato rilevati tolto tolti toglie togliere aggiunge aggiungere aggiunto trovato trova trovare
mostrare mostrato nascosto nascondere cambia cambiare cambiato cerca cercare ricerca risultato risultati fonte fonti didascalia titolo
etichetta etichette decimali decimale lingua testo colori colore tema impostazioni strumento strumenti metodo metodi acquisizione
sovrapporre disegna disegnare disegnato disegni struttura strutture molecola molecole carica cariche positivo negativo positiva negativa
vuol dire significa significato esempio esempi spiegazione guida aiuto domanda domande risposta risposte
scansione scansioni madre sconosciuto sconosciuta vicina vicino
""".split())

# Italian function words that are never English words: two of them in one catalog text mean untranslated Italian
STRONG_ITALIAN = set("""il lo gli dei del della delle degli dello nel nella nelle nei negli sul sulla sulle sui una uno che non sono più può puoi hai hanno
ogni tutti tutto tutte questo questa questi queste quello quella perché quando dove come anche già poi senza dopo prima dalla dallo dalle dagli
carica caricare scegli apri chiudi annulla salva scarica elimina mostra nascondi seleziona trascina""".split())

# crates that never serve the page, and the keys a student never sees (one reason per key)
EXCLUDED_CRATES = ("mzlab-cli", "mzlab-desktop", "mzlab-llm")
MODEL_ONLY = "answer to the model's tool call, never shown to a person"
CRATES_WITHOUT_TEXT = {"err.test": "placeholder error of a unit test inside a src file", "err.test.interned": "string used by a unit test of the interner",
    "error.x": "key of a unit test of the JSON escaping", "error.memory": "prefix tested with starts_with in the CLI's error text, not a key of its own",
    "err.llm.tool.declined": MODEL_ONLY, "err.llm.tool.skipped": MODEL_ONLY, "err.llm.tool.args": MODEL_ONLY,
    "warn.file.damagedTrace": "cause of the loading row, shown as conv.row.damagedTrace (mzlab/web/lr.js)",
    "warn.file.cutEnd": "cause of the loading row, shown as conv.row.cutEnd (mzlab/web/lr.js)"}
CRATE_KEY = re.compile(r"""\"((?:err|error|warn|note)\.[A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*)\"""")


def crate_keys(cli: bool = False) -> dict[str, str]:
    """Literal message keys of the Rust the page reaches (`cli`: also the CLI and the app, whose errors reach the page as keys): key -> first file."""
    out: dict[str, str] = {}
    for p in sorted((ROOT / "crates").rglob("*.rs")):
        rel = p.relative_to(ROOT).as_posix()
        parts = rel.split("/")
        if (parts[1] in EXCLUDED_CRATES and not cli) or "tests" in parts or "examples" in parts or "benches" in parts or p.stem.endswith("_tests") or p.stem.startswith("tests"):
            continue
        for k in CRATE_KEY.findall(p.read_text(encoding="utf-8", errors="replace")):
            out.setdefault(k, rel)
    return out


PARAM_RE = re.compile(r"\{([A-Za-z_][\w]*)")


# ---------------------------------------------------------------- catalogs
def load_catalog(lang: str) -> dict[str, str]:
    return lang_catalog.catalog(lang)


def icu_signature(msg: str) -> tuple[list, list]:
    """(sorted (name, type) of the arguments, sorted plural categories) of a message; raises on unbalanced braces."""
    depth = 0
    for ch in msg:
        depth += (ch == "{") - (ch == "}")
        if depth < 0:
            raise ValueError("unbalanced }")
    if depth:
        raise ValueError("unbalanced {")
    args, cats = [], []

    def walk(s: str) -> None:
        i = 0
        while i < len(s):
            if s[i] != "{":
                i += 1
                continue
            d, j = 0, i
            while j < len(s):
                d += (s[j] == "{") - (s[j] == "}")
                if d == 0:
                    break
                j += 1
            inner = s[i + 1:j]
            parts = [x.strip() for x in inner.split(",", 2)]
            kind = parts[1] if len(parts) > 1 else "plain"
            if re.fullmatch(r"[A-Za-z_]\w*", parts[0]):
                args.append((parts[0], kind))
            if kind == "plural" and len(parts) > 2:
                rest = parts[2]
                for m in re.finditer(r"(=\d+|zero|one|two|few|many|other)\s*\{", rest):
                    cats.append(m.group(1))
                for m in re.finditer(r"\{((?:[^{}]|\{[^{}]*\})*)\}", rest):
                    walk(m.group(1))
            i = j + 1

    walk(msg)
    return sorted(set(args)), sorted(set(cats))


# ---------------------------------------------------------------- usage in the sources
def source_files(exts: tuple[str, ...]) -> list[Path]:
    out = []
    for p in sorted(list((ROOT / "mzlab").rglob("*")) + list((ROOT / "tools").glob("*"))):
        if not p.is_file() or p.suffix not in exts:
            continue
        rel = p.relative_to(ROOT).as_posix()
        if rel.startswith(SKIP_DIRS) or rel in SKIP_FILES or "__pycache__" in rel or rel.startswith("mzlab/web/lang/"):
            continue
        out.append(p)
    return out


T_CALL = re.compile(r"""(?<![\w$.])(?:I18N\.)?t\(\s*(["'`])([A-Za-z][\w]*(?:\.[\w]+)+)\1""")
T_DYN = re.compile(r"""(?<![\w$.])(?:I18N\.)?t\(\s*`([A-Za-z][\w]*(?:\.[\w]+)*\.)\$\{""")     # t(`prefix.${x}`): keeps every key with that prefix
DATA_ATTR = re.compile(r"""data-i18n(?:-[a-z-]+)?=["']([A-Za-z][\w]*(?:\.[\w]+)+)["']""")
PY_KEY = re.compile(r"""(?:UserError\(\s*|["'](?:error_key|label_key)["']\s*:\s*|["']key["']\s*:\s*|message\(\s*)["']([a-z][\w]*(?:\.[\w]+)+)["']""")


KEY_LITERAL = re.compile(r"""["'`]([a-z][A-Za-z0-9]*(?:\.[A-Za-z0-9]+)+)["'`]""")


def used_keys(catalog_keys: set[str] = frozenset()) -> tuple[dict[str, set[str]], set[str]]:
    keys: dict[str, set[str]] = {}
    prefixes: set[str] = set()
    extra = sorted((ROOT / "TP_Mine" / "js").glob("*.js")) + sorted((ROOT / "TP_Mine" / "files").glob("*.js")) + sorted((ROOT / "flow").rglob("*.js")) + sorted((ROOT / "crates" / "mzlab-desktop" / "shim").glob("*.js"))      # mzFinder shows its worker messages through the catalogs; the Flow files (the Pair view, the quant.targets card) read catalog keys of their own
    for p in [(sb := ROOT / "crates" / "mzlab-core" / "src") / "search_box.rs", *sorted((sb / "search_box").glob("*.rs"))]:   # search/1 answers with catalog keys the page draws: its literals count as used
        keys.update({k: keys.get(k, set()) | {p.relative_to(ROOT).as_posix()} for k in KEY_LITERAL.findall(p.read_text(encoding="utf-8")) if k in catalog_keys})
    for p in source_files((".js", ".html", ".py")) + extra:
        rel = p.relative_to(ROOT).as_posix()
        text = p.read_text(encoding="utf-8", errors="replace")
        found = set()
        if p.suffix == ".py":
            if rel.startswith("tools/"):
                continue
            found |= set(PY_KEY.findall(text))
        else:
            found |= {m.group(2) for m in T_CALL.finditer(text)} | set(DATA_ATTR.findall(text))
            found |= {k for k in KEY_LITERAL.findall(text) if k in catalog_keys}          # t(cond ? "a.b" : "c.d"), keys in tables
            prefixes |= set(T_DYN.findall(text))
        for k in found:
            keys.setdefault(k, set()).add(rel)
    return keys, prefixes


# ---------------------------------------------------------------- placeholders that nobody fills
T_NOPARAM = re.compile(r"""(?<![\w$.])(?:I18N\.)?t\(\s*(["'`])([A-Za-z][\w]*(?:\.[\w]+)+)\1\s*\)""")


def check_paramless_calls(cat: dict, errs: list) -> None:
    """`t("key")` with no parameters on a message that has {placeholders} other than {app} would show the braces to the user ({app} is filled in by i18n.js)."""
    for p in source_files((".js", ".html")):
        rel = p.relative_to(ROOT).as_posix()
        for m in T_NOPARAM.finditer(p.read_text(encoding="utf-8", errors="replace")):
            key = m.group(2)
            if key in cat:
                names = {a for a, _ in icu_signature(cat[key])[0]} - {"app"}
                if names:
                    errs.append(f"{rel}: t(\"{key}\") without parameters but the message needs {sorted(names)}")


# ---------------------------------------------------------------- static HTML = the catalog
class _Static(HTMLParser):
    """Collects (key, attribute or None, text) for each element with data-i18n*."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.stack: list[list] = []
        self.found: list[tuple[str, str | None, str]] = []

    def handle_starttag(self, tag, attrs):
        d = dict(attrs)
        for a, target in (("data-i18n-title", "title"), ("data-i18n-placeholder", "placeholder"), ("data-i18n-aria-label", "aria-label")):
            if a in d:
                self.found.append((d[a], target, d.get(target, "")))
        if tag in ("br", "img", "input", "meta", "link", "hr"):
            return
        key = d.get("data-i18n") or d.get("data-i18n-html")
        self.stack.append([tag, key, [], "data-i18n-html" in d])

    def handle_data(self, data):
        for fr in self.stack:
            if fr[1]:
                fr[2].append(data)

    def handle_endtag(self, tag):
        for i in range(len(self.stack) - 1, -1, -1):
            if self.stack[i][0] == tag:
                fr = self.stack[i]
                del self.stack[i:]
                if fr[1]:
                    self.found.append((fr[1], "html" if fr[3] else None, "".join(fr[2])))
                return


def check_static_html(cat: dict, errs: list) -> None:
    for p in source_files((".html",)):
        ps = _Static()
        ps.feed(p.read_text(encoding="utf-8"))
        for key, attr, text in ps.found:
            if key not in cat:
                continue
            want = cat[key]
            if attr == "html":                       # data-i18n-html: compare the visible text (tags and entities removed)
                want = html.unescape(re.sub(r"<[^>]+>", "", want))
            norm = lambda x: re.sub(r"\s+", " ", x.replace("{APP}", "{app}")).strip()      # {APP} in the page is {app} in the catalog
            if norm(text) != norm(want):
                errs.append(f"HTML {p.name}: «{key}»{' (' + attr + ')' if attr else ''} shows «{text.strip()[:50]}» but the catalog has «{cat[key][:50]}»")


# ---------------------------------------------------------------- Italian outside the catalogs
def js_strings(src: str):
    """Yields (line, text) for every string literal outside comments. Template literals are split: the static text between the ${...} is one
    string, and the code inside each ${...} is scanned again (nested strings and templates). Tolerant: regex literals can confuse it (see the
    exceptions file)."""
    n = len(src)

    def scan(i: int, line: int, stop_at_brace: bool):
        depth = 0
        while i < n:
            c = src[i]
            if c == "\n":
                line += 1
            if src.startswith("//", i):
                j = src.find("\n", i)
                i = n if j < 0 else j
                continue
            if src.startswith("/*", i):
                j = src.find("*/", i + 2)
                j = n if j < 0 else j + 2
                line += src.count("\n", i, j)
                i = j
                continue
            if stop_at_brace:
                if c == "{":
                    depth += 1
                elif c == "}":
                    if depth == 0:
                        return i + 1, line
                    depth -= 1
            if c in "\"'":
                j = i + 1
                while j < n and src[j] != c:
                    if src[j] == "\\":
                        j += 1
                    elif src[j] == "\n":
                        break
                    j += 1
                yield line, src[i + 1:j]
                i = j + 1
                continue
            if c == "`":
                i += 1
                start, ln0 = i, line
                while i < n and src[i] != "`":
                    if src[i] == "\\":
                        i += 2
                        continue
                    if src.startswith("${", i):
                        yield ln0, src[start:i]
                        line += src.count("\n", start, i)
                        sub = scan(i + 2, line, True)
                        while True:
                            try:
                                item = next(sub)
                                yield item
                            except StopIteration as stop:
                                i, line = stop.value
                                break
                        start, ln0 = i, line
                        continue
                    i += 1
                yield ln0, src[start:i]
                line += src.count("\n", start, i)
                i += 1
                continue
            i += 1
        return i, line

    gen = scan(0, 1, False)
    while True:
        try:
            yield next(gen)
        except StopIteration:
            return


def load_exceptions() -> set[tuple[str, str]]:
    out = set()
    if EXCEPTIONS.exists():
        for ln in EXCEPTIONS.read_text(encoding="utf-8").splitlines():
            ln = ln.strip()
            if ln and not ln.startswith("#"):
                f, _, snippet = ln.partition("\t")
                out.add((f.strip(), snippet.strip()))
    return out


def italian_in(text: str) -> list[str]:
    words = re.findall(r"(?<![\w.\-#&])[A-Za-zÀ-ÿ]+(?!\w|-|\.\w)", text)      # not the pieces of identifiers: data-del, int.menu.del, #np-liste
    return [w for w in words if w.lower() in ITALIAN_WORDS]


# regex literals applied to text (`/più vicina/.test(t)`) and number formatting that bypasses NF (thin-space grouping, locale-less toLocaleString)
REGEX_TEXT = re.compile(r"/((?:[^/\\\n]|\\.)+)/[a-z]*\s*\.test\(|\.(?:match|replace|search)\(\s*/((?:[^/\\\n]|\\.)+)/")
BAD_FORMAT = re.compile(r"toLocaleString\(\s*\)|Intl\.NumberFormat|\\u2009|\.replace\(\s*\"\.\"\s*,\s*\",\"\s*\)")
FORMAT_OK = {"mzlab/web/i18n.js"}       # the one place that owns number formatting


def check_leaks_in_code(rel: str, text: str, exc: set, errs: list) -> None:
    for n, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("//"):
            continue
        for m in REGEX_TEXT.finditer(line):
            rx = m.group(1) or m.group(2)
            if italian_in(rx) and not any(f == rel and sn in line for f, sn in exc):
                errs.append(f"Italian in a regular expression on text: {rel}:{n} «{rx[:40]}» (test the key or a flag, not the translated text)")
        if rel not in FORMAT_OK and BAD_FORMAT.search(line) and not any(f == rel and sn in line for f, sn in exc):
            errs.append(f"number formatting outside NF: {rel}:{n} (use I18N.num / I18N.fix; see docs/agenti/languages.md)")


def check_italian(errs: list, listing: bool) -> None:
    exc = load_exceptions()
    summary = []
    for p in source_files((".js", ".py")):
        rel = p.relative_to(ROOT).as_posix()
        if p.suffix == ".py" and not rel.startswith("mzlab/"):
            continue
        strict = rel in MIGRATED
        if not strict and not listing:
            continue
        hits = []
        if p.suffix == ".js" and strict:
            check_leaks_in_code(rel, p.read_text(encoding="utf-8", errors="replace"), exc, errs)
        if p.suffix == ".js":
            for ln, s in js_strings(p.read_text(encoding="utf-8", errors="replace")):
                w = italian_in(s)
                if w and not any(f == rel and sn in s for f, sn in exc):
                    hits.append((ln, w[0], s[:60]))
        if hits and strict:
            for ln, w, s in hits[:8]:
                errs.append(f"Italian outside the catalogs: {rel}:{ln} «{w}» in «{s}»")
        elif hits:
            summary.append((len(hits), rel))
    for p in source_files((".html",)):                     # inline <script> blocks of the pages
        rel = p.relative_to(ROOT).as_posix()
        if rel not in MIGRATED:
            continue
        for m in re.finditer(r"<script(?![^>]*\bsrc=)[^>]*>(.*?)</script>", p.read_text(encoding="utf-8"), re.S):
            base = p.read_text(encoding="utf-8")[:m.start(1)].count("\n")
            for ln, s in js_strings(m.group(1)):
                w = italian_in(s)
                if w and not any(f == rel and sn in s for f, sn in exc):
                    errs.append(f"Italian outside the catalogs: {rel}:{base + ln} «{w[0]}» in «{s[:60]}»")
    if listing:
        print("Files not yet migrated (strings with Italian words):")
        for n, rel in sorted(summary, reverse=True):
            print(f"  {n:5d}  {rel}")


# ---------------------------------------------------------------- glossary
def has_form(text: str, forms: list[str]) -> bool:
    for f in forms:
        if re.search(r"(?<![\wÀ-ÿ])" + re.escape(f) + r"(?:s|es)?(?![\wÀ-ÿ])", text, re.I):          # plural of the English forms too
            return True
    return False


def check_glossary(en: dict, errs: list) -> None:
    g = json.loads((LANG / "glossario.json").read_text(encoding="utf-8"))
    sources = g.get("fonti", {})
    for v in g["voci"]:
        if v.get("fonte") not in sources:
            errs.append(f"glossary: entry «{v['id']}» without a known source")
        for k, etxt in en.items():
            if k not in v.get("chiavi_ok", []) and has_form(etxt, v.get("evita_en", [])):
                errs.append(f"glossary «{v['id']}»: {k}: uses a form to avoid {v['evita_en']}; use one of {v['en']}  («{etxt[:60]}»)")


def check_catalog_italian(cat: dict, errs: list) -> None:
    """The catalog must not hold Italian text (a leftover of the old language). Only strong cues: an Italian-only word list, 2+ words in one text."""
    exc = load_exceptions()
    for k, v in sorted(cat.items()):
        plain = re.sub(r"\{[^{}]*\}|<[^>]+>", " ", v)
        w = [x for x in italian_in(plain) if x.lower() in STRONG_ITALIAN]
        if len(w) >= 2 and not any(f.startswith("mzlab/web/lang/") and sn in v for f, sn in exc):
            errs.append(f"Italian text in the catalog: {k}: «{v[:60]}» ({', '.join(w[:3])})")


# ---------------------------------------------------------------- main
# Names of other programs, vendors and people never appear in the texts of the interface. NEVER: no exception. FORMAT_OK: instrument-vendor names that
# only identify a file format (".raw (Thermo)", "Agilent .D"). TOOL_OK: tools the student is sent to by the conversion / drawing / lookup workflows and by the exchange of files with SIRIUS and GNPS2 (Flow page).
NEVER_RE = re.compile(r"FreeStyle|Xcalibur|Analyst|MassHunter|Skyline|mzmine|MS-DIAL|XCMS|Keller|MoNA|DataAnalysis", re.I)
VENDOR_RE = re.compile(r"Thermo|Agilent|Bruker|Waters|Shimadzu|SCIEX", re.I)
TOOL_RE = re.compile(r"MSConvert|ProteoWizard|PubChem|BioTransformer|Ketcher|OpenChemLib|MassBank|GNPS", re.I)
NAME_FORMAT_OK = {"cart.method", "cart.method.one", "cart.none", "help.convert.body", "err.file.agilent", "err.file.agilentCalibration", "err.file.agilentNoEngine", "err.file.brukerCalibration", "err.file.brukerDamaged", "err.file.brukerFlex", "err.file.brukerFtms",
             "err.file.brukerNoBin", "err.file.raw", "err.file.rawDamaged", "err.file.rawTruncated", "err.file.rawUnfinished", "err.file.rawVersion", "err.file.shimadzu", "err.file.wiff",
             "help.filegrandi.body", "help.start.body", "method.m.title", "predef.folders", "predef.g.bruker", "predef.g.sciex", "predef.g.shimadzu", "predef.g.thermo", "uv.none",
             "wiff2.how.win.1", "wiff2.how.win.2", "wiff2.how.win.note", "wiff2.how.mac.1", "wiff2.how.other"}
NAME_TOOL_OK = {"wiff2.app.button", "wiff2.app.missing", "wiff2.app.working", "pal.go.bio", "pal.go.pubchem", "pal.act.pubchem", "error.biot.columns", "flow.card.biot.inputTip", "flow.card.biot.label", "flow.card.biot.pick", "error.biot.empty", "error.biot.format", "error.biot.smiles", "cmd.bio.kw", "cmd.bio.lab", "cmd.bio.name", "cmd.bio.tip", "cmd.pubchem.kw", "cmd.pubchem.lab", "cmd.pubchem.name",
           "cmd.pubchem.tip", "help.convert.body", "ctx.spec.exportMassbank", "draw.error.ketcherNotStarted", "draw.tools.file",
           "err.file.notAccepted", "wiff2.how.win.note", "err.file.wiff", "err.file.wiffMassRange", "err.file.wiffNeeds2", "err.file.wiffPeriods", "err.file.wiffScanType", "err.memory.tooBig",
           "fair.mb.note", "fair.mb.title", "flow.programs.add", "flow.programs.areas", "flow.programs.card", "flow.programs.how", "flow.programs.title", "help.filegrandi.body", "help.prop.body", "help.start.body", "lib.avail.intro", "lib.intro", "load.hrnote", "draw.link.pubchem", "draw.link.pubchem.title", "bn.idn.pubchem", "bn.idn.pubchemL", "draw.link.other.title", "draw.link.pubchem-exact", "draw.link.pubchem-similar", "draw.link.pubchem-sub", "draw.link.biotransformer", "draw.link.copied.pubchem-exact", "draw.link.copied.pubchem-similar", "draw.link.copied.pubchem-sub"}


def check_names(cats: dict[str, dict[str, str]], errs: list) -> None:
    for lang, cat in cats.items():
        for k, v in sorted(cat.items()):
            for rx, ok, what in ((NEVER_RE, set(), "a name of another program or person"), (VENDOR_RE, NAME_FORMAT_OK, "a vendor name outside a file-format identifier"),
                                 (TOOL_RE, NAME_TOOL_OK, "a tool name outside the workflow texts")):
                m = rx.search(v)
                if m and k not in ok:
                    errs.append(f"{lang}.js {k}: {what} ({m.group(0)}): reword it, or list the key in tools/controlla_i18n.py if it is a file format / workflow tool")


def run(listing: bool = False) -> list[str]:
    errs: list[str] = []
    try:
        cat = load_catalog("en")
    except Exception as e:  # noqa: BLE001
        return [f"catalog: {e}"]
    for k in sorted(cat):
        try:
            icu_signature(cat[k])
        except ValueError as e:
            errs.append(f"{k}: {e}")
    used, prefixes = used_keys(set(cat))
    for k, files in sorted(used.items()):
        if k not in cat:
            errs.append(f"key used but not in the catalog: {k}  ({', '.join(sorted(files))})")
    sent = set(crate_keys(cli=True))
    for k in sorted(cat):
        if k not in used and k not in sent and not any(k.startswith(p) for p in prefixes):
            errs.append(f"orphan key (nobody uses it): {k}")
    for k, rel in sorted(crate_keys(cli=True).items()):
        if k not in CRATES_WITHOUT_TEXT and k not in cat:
            errs.append(f"engine message without a text: {k}  ({rel})")
    check_paramless_calls(cat, errs)
    check_static_html(cat, errs)
    check_italian(errs, listing)
    check_catalog_italian(cat, errs)
    check_glossary(cat, errs)
    check_names({"en": cat}, errs)
    controlla_menu.check(cat, errs)
    errs += lang_catalog.contesto_problems(cat)
    return errs


def main() -> None:
    errs = run("--list" in sys.argv)
    if errs:
        print(f"i18n: {len(errs)} problems")
        for e in errs[:60]:
            print("  -", e)
        sys.exit(1)
    print("i18n: OK (catalog, keys, HTML, glossary)")


if __name__ == "__main__":
    main()

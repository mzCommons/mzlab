"""Which pytest files a pull request needs: the tests that call cargo (the slow ones: they build or install Rust and .wasm) are left out when the diff cannot reach them.
`python3 tools/ci_pytest_aree.py <base sha>` writes `ignore=--ignore=tests/a.py ...` (what to leave out) and `cargo=true|false` (is any cargo test left) to $GITHUB_OUTPUT; `--build <base sha>` writes `solo=true` when no test that calls
cargo is selected, so the `prebuilt` jobs have nothing to build. Only a `pull_request` is reduced: push, merge_group, no base or a git failure keep every test.
The table is derived from the sources, so it cannot go stale: a test calls cargo when it (or a tests/ or tools/ module it imports) names cargo_util, build_example, the prebuilt helpers or
"cargo" as a string (a command); it depends on RUST_INPUTS, on the files the crates embed (include_str!/include_bytes!) and on the area of every path-like word its source or its helpers (node scripts, imported modules) mention (AREAS). A new test therefore
selects itself by default. A test whose cargo calls all name their packages literally (`-p X`, `example("X", ...)`, the cli helpers) counts a file
under crates/ only when that crate is in the dependency closure of its packages (path dependencies of every table of the manifests), and an
embedded file only when one of those crates embeds it; a non-literal call keeps every Rust input. `--build BASE --group NAME` (a prebuilt job)
writes `solo=true` also when no selected test builds a package of that group of tools/ci_prebuilt.py. The native sources of the desktop app (DESKTOP_NATIVE: no crate depends on it) select only the tests whose sources name the app or walk the crates. Any changed file outside KNOWN and RUST_INPUTS (workflows, the Python package, tools/ ...) or any non-test file under tests/ selects everything; a changed test selects itself."""
import ast
import os
import re
import subprocess
import sys
import tomllib
from functools import lru_cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# what a Rust build reads besides the files the crates embed: the crates, lockfile, toolchain, vendored sources and cargo config
RUST_INPUTS = [re.compile(p) for p in (r"crates/", r"Cargo\.(toml|lock)$", r"rust-toolchain\.toml$", r"\.cargo/")]
# path-like word in a test source -> the changed files that can alter that test (a test that never names an area is independent of it)
AREAS = {
    r"mzlab/web|[\"']web[\"']|\bWEB\b|build_site|prepara_sito|\bsite/|esempi": re.compile(r"mzlab/web/"),
    r"TP_Mine": re.compile(r"TP_Mine/"),
    r"\bdocs/|[\"']docs[\"']": re.compile(r"docs/"),
    r"tests_e2e": re.compile(r"tests_e2e/"),
    r"\.claude": re.compile(r"\.claude/"),
    r"\.md\b|CLAUDE|CHANGELOG": re.compile(r".*\.md$"),
}
# areas that, changed alone, reduce the selection (everything else selects all)
KNOWN = [re.compile(p) for p in (r"mzlab/web/", r"TP_Mine/", r"docs/", r"tests_e2e/", r"\.claude/", r"[^/]+\.md$")]
# the app is a leaf of the workspace (tests/test_ci_inputs.py checks cargo's graph): these files change no other build, so only a test that names its crate, walks crates/ or builds the workspace reads them
DESKTOP_NATIVE = re.compile(r"crates/mzlab-desktop/((src|tests|examples|capabilities|icons)/|build\.rs$)")
DESKTOP_WORDS = re.compile(r"mzlab[-_]desktop|crates[\"']\s*\)?\s*\.(?:rglob|glob|iterdir)|crates/\*|[\"']crates[\"']|--workspace")
CARGO = re.compile(r"cargo_util|build_example|ci_prebuilt|MZLAB_PREBUILT|[\"']cargo[\"']|\bcu\.(build|cli|example|installed)\b")
EMBED = re.compile(r"include(?:_str|_bytes)?!\(\s*\"([^\"]+)\"")


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""


def calls_cargo(path: Path, seen: frozenset = frozenset()) -> bool:
    """True when the file names cargo, or imports a local module (tests/ or tools/) that does."""
    text = read(path)
    if CARGO.search(text):
        return True
    for mod in re.findall(r"^\s*(?:from|import)\s+(\w+)", text, re.M):
        for d in ("tests", "tools"):
            dep = ROOT / d / f"{mod}.py"
            if dep.is_file() and dep != path and dep not in seen and calls_cargo(dep, seen | {path}):
                return True
    return False


@lru_cache(maxsize=None)
def helpers(path: Path) -> tuple[tuple[Path, str], ...]:
    """(path, text) of a test, of the node scripts it names (`tests/*_node.js|mjs`) and of the tests/ and tools/ modules it imports, transitively."""
    seen: set[Path] = set()
    todo = [path]
    out = []
    while todo:
        p = todo.pop()
        if p in seen:
            continue
        seen.add(p)
        text = read(p)
        out.append((p, text))
        names = set(re.findall(r"\b[\w-]+_node\.m?js\b", text)) | {f"{m}.py" for m in re.findall(r"^\s*(?:from|import)\s+(\w+)", text, re.M)}
        for d in (ROOT / "tests", ROOT / "tools"):
            for n in names:
                pkg = d / n[:-3] if n.endswith(".py") else None
                if pkg is not None and (pkg / "__init__.py").is_file():      # a package wins over a module of the same name (tools/bench/ over tools/bench.py)
                    todo += sorted(pkg.rglob("*.py"))
                elif (d / n).is_file():
                    todo.append(d / n)
    return tuple(out)


def helpers_text(path: Path) -> str:
    """The text of a test and of its helpers (`helpers`): the paths a helper loads count as the test's own."""
    return "\n".join(t for _, t in helpers(path))


def embedded(under: str = "crates") -> set[str]:
    """Files outside crates/ that a crate embeds at compile time (the repository-relative paths); `under` narrows the scan to one crate folder."""
    out = set()
    for rs in (ROOT / under).rglob("*.rs"):
        for rel in EMBED.findall(read(rs)):
            p = (rs.parent / rel).resolve()
            try:
                r = p.relative_to(ROOT).as_posix()
            except ValueError:
                continue
            if not r.startswith("crates/"):
                out.add(r)
    return out


@lru_cache(maxsize=1)
def workspace() -> dict[str, tuple[str, frozenset[str]]]:
    """package name -> (its folder under crates/, the names of the path packages it depends on: every dependency table, target ones included)."""
    out: dict[str, tuple[str, frozenset[str]]] = {}
    for toml in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        d = tomllib.loads(read(toml))
        tables = [d.get(k, {}) for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        tables += [t.get(k, {}) for t in d.get("target", {}).values() for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        deps = {v.get("package", k) for t in tables for k, v in t.items() if isinstance(v, dict) and "path" in v}
        out[d["package"]["name"]] = (toml.parent.name, frozenset(deps))
    return out


def closure(packages: set[str]) -> set[str] | None:
    """The crate folders (under crates/) a build of these packages reads, or None when one is not a workspace package (then every Rust input counts)."""
    ws, dirs, todo = workspace(), set(), list(packages)
    while todo:
        p = todo.pop()
        if p not in ws:
            return None
        if ws[p][0] in dirs:
            continue
        dirs.add(ws[p][0])
        todo += [q for q in ws[p][1] if q in ws]          # a path dependency outside crates/ (crates/vendor/) is a Rust input of every test anyway
    return dirs


HELPERS_P = {"build": None, "installed": None, "wasm_module": None, "example": 0, "example_argv": 0, "build_example": 0}
CLI_HELPERS = {"cli", "cli_argv", "cli_bin"}
PLUMBING = {"cargo_util.py", "ci_prebuilt.py"}      # the helpers themselves: their calls pass the arguments of the test's own calls on


VALUE_FLAGS = {"--test", "--example", "--bin", "--bench", "--features", "-F", "--target", "--profile", "--out-dir"}      # a flag whose next argument is a value, never a package


OTHER_SELECTORS = {"--package", "--workspace", "--all", "--exclude", "--manifest-path"}      # package selectors besides -p: not read, so the packages stay unknown
ATTACHED = ("-p", "--package", "--exclude", "--manifest-path")      # `-ppa`, `-p=pa`, `--package=pa`: a selector written in one token


def attached_selector(tok: str | None) -> bool:
    return bool(tok) and tok != "-p" and tok.startswith(ATTACHED)


class Constants:
    """The literal values a name can hold in one source. A name counts only when every binding of it is a literal (`NAME = "x"`, `for p in ("a", "b")`,
    `for crate, pkg in (("a", "b"), ...)`); a parameter, an import, an unpacking or any other binding makes it unknown. A value is a string or a tuple of strings."""

    def __init__(self, tree: ast.AST):
        self.values: dict[str, set] = {}
        self.unknown: set[str] = set()
        unpacked = {id(n.target): n.iter.elts for n in ast.walk(tree) if isinstance(n, ast.For) and isinstance(n.target, ast.Tuple) and isinstance(n.iter, (ast.Tuple, ast.List))}
        for parent in ast.walk(tree):
            for child in ast.iter_child_nodes(parent):
                if isinstance(child, ast.Name) and isinstance(child.ctx, ast.Store):
                    self.bind(child, parent, unpacked)
            if isinstance(parent, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                self.unknown.add(parent.name)
            elif isinstance(parent, ast.arg):
                self.unknown.add(parent.arg)
            elif isinstance(parent, (ast.Import, ast.ImportFrom)):
                self.unknown.update((a.asname or a.name).split(".")[0] for a in parent.names)
            elif isinstance(parent, ast.ExceptHandler) and parent.name:
                self.unknown.add(parent.name)
            elif isinstance(parent, (ast.MatchAs, ast.MatchStar)) and parent.name:
                self.unknown.add(parent.name)
            elif isinstance(parent, ast.MatchMapping) and parent.rest:
                self.unknown.add(parent.rest)
        self.lists_stay_whole(tree)

    @staticmethod
    def literal(node: ast.expr):
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            return node.value
        if isinstance(node, (ast.Tuple, ast.List)) and all(isinstance(e, ast.Constant) and isinstance(e.value, str) for e in node.elts):
            return tuple(e.value for e in node.elts)
        return None

    def bind(self, name: ast.Name, parent: ast.AST, unpacked: dict[int, list[ast.expr]]) -> None:
        got = None
        if isinstance(parent, ast.Assign) and parent.targets == [name]:
            got = [self.literal(parent.value)]
        elif isinstance(parent, ast.For) and parent.target is name and isinstance(parent.iter, (ast.Tuple, ast.List)):
            got = [self.literal(e) for e in parent.iter.elts]
        elif isinstance(parent, ast.Tuple) and id(parent) in unpacked and isinstance(parent.ctx, ast.Store):      # `for a, b in ((..), ..)`: this position of every item
            i, rows = parent.elts.index(name), unpacked[id(parent)]
            got = [self.literal(r.elts[i]) if isinstance(r, (ast.Tuple, ast.List)) and len(r.elts) == len(parent.elts) else None for r in rows]
        if got and None not in got:
            self.values.setdefault(name.id, set()).update(got)
        else:
            self.unknown.add(name.id)

    def lists_stay_whole(self, tree: ast.AST) -> None:
        """A name bound to a list is read only when its single use is `*name` in a call: any other use (`.extend`, `+=`, an alias, a call) could change it. A list bound at module level stays unknown."""
        lists = {n for n, vals in self.values.items() if any(isinstance(v, tuple) for v in vals)}
        todo = list(getattr(tree, "body", ()))      # another module can import a module-level list and extend it, also one bound inside an if/try/for/while/with block
        while todo:
            stmt = todo.pop()
            if isinstance(stmt, ast.Assign) and isinstance(stmt.value, ast.List):
                self.unknown.update(t.id for t in stmt.targets if isinstance(t, ast.Name))
            elif isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                continue
            else:
                todo.extend(c for c in ast.iter_child_nodes(stmt) if isinstance(c, ast.stmt))
        star = {id(c.value) for c in ast.walk(tree) if isinstance(c, ast.Starred)}
        for n in ast.walk(tree):
            if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load) and n.id in lists and id(n) not in star:
                self.unknown.add(n.id)

    def get(self, name: str) -> set | None:
        return None if name in self.unknown else self.values.get(name)


MAX_CASES = 64


def cases(elts: list[ast.expr], consts: Constants) -> list[list[str | None]] | None:
    """Every argument list the arguments can be once the names that only literals bind are replaced by those literals: a string for each argument, None for one that
    cannot be read. None when a `*args` is not such a name or a literal tuple, or when there are more than MAX_CASES lists."""
    out: list[list[str | None]] = [[]]
    for a in elts:
        star = isinstance(a, ast.Starred)
        node = a.value if star else a
        if isinstance(node, ast.Name):
            vals = consts.get(node.id) or set()
        else:
            vals = {Constants.literal(node)} - {None}
        if star:
            options = [list(v) for v in vals if isinstance(v, tuple)] if vals and all(isinstance(v, tuple) for v in vals) else None
        else:
            options = [[v] for v in vals if isinstance(v, str)] if vals and all(isinstance(v, str) for v in vals) else [[None]]
        if options is None:
            return None
        out = [o + opt for o in out for opt in options]
        if len(out) > MAX_CASES:
            return None
    return out


def scan(strs: list[str | None]) -> set[str] | None:
    """The `-p` values of one argument list. A variable is allowed only after a flag that takes a value (`--test NAME`) or after `--` (the
    arguments of the program); anywhere else it could hold `-p` or a package, so the packages stay unknown. None also for no `-p`, a `-p` not
    followed by a string, or another package selector before `--`."""
    out: set[str] = set()
    after_dd = False
    for i, s in enumerate(strs):
        if s == "--":
            after_dd = True
        elif (s in OTHER_SELECTORS or attached_selector(s)) and not after_dd:
            return None
        elif s is None and not after_dd and not (i and strs[i - 1] in VALUE_FLAGS):
            return None
        elif s == "-p" and not after_dd:
            if i + 1 >= len(strs) or strs[i + 1] is None:
                return None
            out.add(strs[i + 1])
    return out or None


def literal_packages(elts: list[ast.expr], consts: Constants | None = None) -> set[str] | None:
    """The packages of one argument list (see `scan`); a name bound only to literals counts as that literal (`Constants`), a `*args` only when it is one."""
    got = cases(elts, consts or Constants(ast.Module(body=[], type_ignores=[])))
    if got is None:
        return None
    out: set[str] = set()
    for strs in got:
        one = scan(strs)
        if one is None:
            return None
        out |= one
    return out or None


PREBUILD = {"build", "build_lane"}      # the functions of tools/ci_prebuilt.py that run cargo for the groups it lists


def reexports(module: str) -> bool:
    """A test helper or tool of the repository that imports cargo_util, so a name taken from it may be a cargo_util helper."""
    return any("cargo_util" in read(f) for d in ("tests", "tools") if (f := ROOT / d / f"{module}.py").is_file())


def helper_names(tree: ast.AST) -> tuple[dict[str, str], set[str], set[str], set[str], set[str], dict[str, str]]:
    """How a source reaches the cargo helpers: (local name -> cargo_util helper, names of cargo_util itself, names of ci_prebuilt itself, local names of its building functions,
    local names that another module may re-export from cargo_util). A call counts as a helper call only through the first four: a function of another module
    with the same name (`build(work, 8)`) is no helper. A call through the last set hides its packages, so the test stays unknown."""
    names: dict[str, str] = {}
    util, prebuilt, prebuild, foreign = set(), set(), set(), set()
    original: dict[str, str] = {}
    for n in ast.walk(tree):
        if isinstance(n, ast.ImportFrom):
            last = (n.module or "").split(".")[-1]
            for a in n.names:
                if last == "cargo_util":
                    names.update({k: k for k in (*HELPERS_P, *CLI_HELPERS)} if a.name == "*" else {a.asname or a.name: a.name})
                elif last == "ci_prebuilt" and (a.name in PREBUILD or a.name == "*"):
                    prebuild.update(PREBUILD if a.name == "*" else {a.asname or a.name})
                (util if a.name == "cargo_util" else prebuilt if a.name == "ci_prebuilt" else set()).add(a.asname or a.name)
                if last not in ("cargo_util", "ci_prebuilt") and (reexports(last) if a.name in HELPERS_P or a.name in CLI_HELPERS else reexports(a.name)):
                    foreign.add(a.asname or a.name)      # a helper (or a module) of a file that itself imports cargo_util
                    original[a.asname or a.name] = a.name      # `import build as cargo_build`: the alias still names the helper
        elif isinstance(n, ast.Import):
            for a in n.names:
                last = a.name.split(".")[-1]
                (util if last == "cargo_util" else prebuilt if last == "ci_prebuilt" else set()).add(a.asname or a.name)      # `import tools.ci_prebuilt` is called as `tools.ci_prebuilt.build`
                if last not in ("cargo_util", "ci_prebuilt") and reexports(last):
                    foreign.add(a.asname or a.name)
    return names, util, prebuilt, prebuild, foreign, original


def packages_in(text: str) -> set[str] | None:
    """The packages the cargo calls of one source name with literal packages; None when one call hides its packages (see scan)."""
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return None
    consts, (aliases, mods, prebuilt, prebuild, foreign, original) = Constants(tree), helper_names(tree)
    rebound = {n.id for n in ast.walk(tree) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)} | {n.name for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef))}
    if rebound & (set(aliases) | foreign | prebuild):
        return None                                       # a test that rebinds an imported helper name may call anything under it
    out: set[str] = set()
    looped = {id(n.iter) for n in ast.walk(tree) if isinstance(n, (ast.For, ast.comprehension))}      # `for x in ("cargo", "node")` lists tools, it runs nothing
    for n in ast.walk(tree):
        if isinstance(n, ast.Call):
            f = n.func
            if (isinstance(f, ast.Name) and f.id in prebuild) or (isinstance(f, ast.Attribute) and ast.unparse(f.value) in prebuilt and f.attr in PREBUILD):
                return None                                   # builds the groups of tools/ci_prebuilt.py, not the packages named here
            if isinstance(f, ast.Name):
                fn = aliases.get(f.id, "")
                if not fn and f.id in foreign and (original.get(f.id, f.id) in HELPERS_P or original.get(f.id, f.id) in CLI_HELPERS):
                    return None                               # a re-export of a cargo_util helper: its arguments are not readable here
            elif isinstance(f, ast.Attribute) and ast.unparse(f.value) in mods:
                fn = f.attr
            else:
                fn = ""
                if isinstance(f, ast.Attribute) and isinstance(f.value, ast.Name) and f.value.id in foreign and (f.attr in HELPERS_P or f.attr in CLI_HELPERS):
                    return None
            first = n.args[0] if n.args else None
            named = isinstance(first, ast.Constant) and first.value == "cargo" or isinstance(first, ast.Name) and "cargo" in (consts.get(first.id) or ())
            if fn in CLI_HELPERS:                             # a recognised helper keeps its meaning whatever its first argument is
                out.add("mzlab-cli")
            elif len(n.args) > 1 and named:      # `run("cargo", "test", "-p", ...)` or `run(tool, ...)` with `tool` bound to "cargo", not `which("cargo")`
                got = literal_packages(n.args, consts)
                if got is None:
                    return None
                out |= got
            elif fn in HELPERS_P:
                at = HELPERS_P[fn]
                if at is None:
                    got = literal_packages(n.args, consts)
                else:
                    pk = cases(n.args[at:at + 1], consts) if len(n.args) > at and not isinstance(n.args[at], ast.Starred) else None
                    got = {c[0] for c in pk} if pk and all(c and c[0] is not None for c in pk) else None
                if got is None:
                    return None
                out |= got
        elif isinstance(n, (ast.List, ast.Tuple)) and n.elts and isinstance(n.elts[0], ast.Constant) and n.elts[0].value == "cargo" and id(n) not in looped:
            got = literal_packages(n.elts, consts)
            if got is None:
                return None
            out |= got
    return out


@lru_cache(maxsize=None)
def test_packages(test: Path) -> frozenset[str] | None:
    """The packages a cargo-calling test builds (its own calls and those of the tests/ and tools/ modules it imports), or None when they cannot
    be read: a non-literal call, a cargo string with no `-p`, or no call found at all (the test then counts every Rust input, as before)."""
    pk: set[str] = set()
    for p, text in helpers(test):
        if p.name in PLUMBING or p.suffix != ".py" or not CARGO.search(text):
            continue
        got = packages_in(text)
        if got is None:
            return None
        pk |= got
    return frozenset(pk) if pk else None


@lru_cache(maxsize=None)
def crate_dirs(test: Path) -> frozenset[str] | None:
    """The crate folders `test` reads: the closure of its packages, plus a crate it names by path; None when its packages are unknown."""
    pk = test_packages(test)
    dirs = closure(set(pk)) if pk else None
    if dirs is None:
        return None
    named = set(re.findall(r"crates/([\w-]+)", helpers_text(test))) & set(embedded_by_dir())      # a crate whose sources the test reads by path
    return frozenset(dirs | named)


@lru_cache(maxsize=1)
def embedded_by_dir() -> dict[str, set[str]]:
    """crate folder -> the files outside crates/ it embeds."""
    return {d.name: embedded(f"crates/{d.name}") for d in sorted((ROOT / "crates").iterdir()) if (d / "Cargo.toml").is_file()}


CRATE_FILE = re.compile(r"crates/([^/]+)/")


def selected(test: Path, files: list[str], embed: set[str], by_dir: dict[str, set[str]] | None = None) -> bool:
    """Does this diff need `test`? Only the tests that call cargo are ever left out. A test whose builds are known (crate_dirs) counts a crate
    file or an embedded file only when it belongs to one of the crates it builds; the other Rust inputs (lockfile, toolchain, vendor) always count."""
    if not calls_cargo(test):
        return True
    rel = test.relative_to(ROOT).as_posix()
    text = helpers_text(test)
    prefixes = [rx for words, rx in AREAS.items() if re.search(words, text)]
    app = bool(DESKTOP_WORDS.search(text))
    dirs = crate_dirs(test) if by_dir is not None else None
    if dirs is not None and not app:
        mine = set().union(*(by_dir.get(d, set()) for d in dirs))
        def rust(f: str) -> bool:
            m = CRATE_FILE.match(f)
            return m.group(1) in dirs if m else (f in mine or any(rx.match(f) for rx in RUST_INPUTS))
        return any(f == rel or rust(f) or any(rx.match(f) for rx in prefixes) for f in files)
    return any(f == rel or f in embed or rust_input(f, app) or any(rx.match(f) for rx in prefixes) for f in files)


def rust_input(f: str, app: bool) -> bool:
    """A Rust input of a test: any of RUST_INPUTS, except the native sources of the desktop app for a test that never names it."""
    return any(rx.match(f) for rx in RUST_INPUTS) and (app or not DESKTOP_NATIVE.match(f))


def tests() -> list[Path]:
    return sorted((ROOT / "tests").glob("test_*.py"))


def reduces(files: list[str]) -> bool:
    """False (select everything) for no file, a file outside the known areas and Rust inputs, or a non-test file of tests/ (conftest, helpers, golden data)."""
    for f in files:
        if f.startswith("tests/") and not re.fullmatch(r"tests/test_[^/]+\.py", f):
            return False
        if not (any(rx.match(f) for rx in KNOWN) or any(rx.match(f) for rx in RUST_INPUTS) or re.fullmatch(r"tests/test_[^/]+\.py", f)):
            return False
    return bool(files)


def left_out(files: list[str]) -> list[str]:
    for f in (helpers, test_packages, crate_dirs, workspace, embedded_by_dir):
        f.cache_clear()                               # ROOT may have changed (the tests point it at a fake repository)
    if not reduces(files):
        return []
    embed, by_dir = embedded(), embedded_by_dir()
    return [t.relative_to(ROOT).as_posix() for t in tests() if not selected(t, files, embed, by_dir)]


def changed(base: str) -> list[str]:
    out = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", base, "HEAD"], check=True, capture_output=True, encoding="utf-8").stdout
    return [f for f in out.split("\0") if f]


def emit(**kv: str) -> None:
    for k, v in kv.items():
        print(f"{k}={v}")
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.writelines(f"{k}={v}\n" for k, v in kv.items())


def group_needed(group: str, out: list[str]) -> bool:
    """Does a selected cargo test need a build of this prebuilt group? A test whose packages are unknown needs every group."""
    import ci_prebuilt
    want = {k.split("|")[1] for line in ci_prebuilt.GROUPS.get(group, []) for k in ci_prebuilt.canon(line.split())}
    for t in tests():
        if not calls_cargo(t) or t.relative_to(ROOT).as_posix() in out:
            continue
        pk = test_packages(t)
        if pk is None or pk & want or not want:
            return True
    return False


def browser_tests_need_programs(files: set[str]) -> bool:
    """True when a browser test of the job `e2e-cambiati` starts mzlab-cli or an example: without the native group that job compiles them for about 15 minutes."""
    import ci_e2e_cambiati as e2e
    return any(mark in (e2e.verifica.E2E / f"{n}.py").read_text(encoding="utf-8") for n in e2e.pick(files)[0] for mark in e2e.verifica.CARGO_MARKS)


def main(argv: list[str]) -> int:
    group = ""
    if "--group" in argv:
        i = argv.index("--group")
        group, argv = (argv[i + 1] if i + 1 < len(argv) else ""), argv[:i] + argv[i + 2:]
    build = argv[:1] == ["--build"]
    base = (argv[1:] if build else argv)[:1]
    out: list[str] = []
    every = True  # no cargo test is selected -> prebuilt has nothing to do
    try:
        if os.environ.get("GITHUB_EVENT_NAME") == "pull_request" and base and base[0] and not re.fullmatch(r"0+", base[0]):
            files = changed(base[0])
            out = left_out(files)
            every = not reduces(files) or any(calls_cargo(t) and t.relative_to(ROOT).as_posix() not in out for t in tests())
            if build and group and every and reduces(files):
                every = group_needed(group, out)
            if build and group == "native" and not every:
                every = browser_tests_need_programs(set(files))
    except (subprocess.CalledProcessError, OSError):
        out, every = [], True
    if build:
        if not every:
            emit(solo="true")
        return 0
    emit(ignore=" ".join(f"--ignore={f}" for f in out), cargo="true" if every else "false")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

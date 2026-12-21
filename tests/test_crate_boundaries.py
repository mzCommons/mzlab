"""Crate boundaries, read from Cargo.lock (BOUNDARY-CHECK, #6087): the offline promise and the layers of the engine.
Only the CLI and the desktop app reach a network crate; the core uses only leaf crates; the apps are the top layer.
A new line in an allow list below needs a reason that a reviewer accepts (the core must stay usable in every wasm)."""
import tomllib
from collections import deque
from pathlib import Path

LOCK = Path(__file__).resolve().parents[1] / "Cargo.lock"
# Crates that open sockets or speak HTTP/TLS. Names as in Cargo.lock.
NETWORK = {
    "reqwest", "hyper", "hyper-util", "h2", "ureq", "attohttpc", "minreq", "isahc", "surf", "curl", "curl-sys", "tokio", "mio",
    "socket2", "rustls", "rustls-webpki", "native-tls", "openssl", "openssl-sys", "tungstenite", "tiny_http", "tauri-plugin-updater",
}
# workspace crate -> why it may reach the network (the update check and the library download)
NETWORK_OK = {
    "mzlab-cli": "library download and update check (ureq + rustls)",
    "mzlab-desktop": "app self-update and downloads",
}
# workspace crates the core may depend on (all leaves): the core is compiled into every wasm
CORE_MAY_USE = {"mzlab-picchi": "peak picking", "mzlab-rawsynth": "synthetic raw files for tests", "opentfraw": "Thermo raw reader"}
CORE = "mzlab-core"
CLI, DESKTOP = "mzlab-cli", "mzlab-desktop"


def graph(lock):
    """({name: set of direct dependency names}, set of workspace crate names) from a parsed Cargo.lock."""
    edges, workspace = {}, set()
    for p in lock["package"]:
        edges.setdefault(p["name"], set()).update(d.split()[0] for d in p.get("dependencies", []))
        if "source" not in p:
            workspace.add(p["name"])
    return edges, workspace


def path_to(edges, start, targets):
    """Shortest dependency chain from `start` to any name in `targets`, or None."""
    queue, seen = deque([[start]]), {start}
    while queue:
        chain = queue.popleft()
        if chain[-1] in targets and len(chain) > 1:
            return chain
        for d in sorted(edges.get(chain[-1], ())):
            if d not in seen:
                seen.add(d)
                queue.append(chain + [d])
    return None


def reaches(edges, start):
    seen, stack = set(), [start]
    while stack:
        n = stack.pop()
        if n not in seen:
            seen.add(n)
            stack += edges.get(n, ())
    return seen - {start}


def network_leaks(edges, workspace):
    bad = []
    for crate in sorted(workspace - set(NETWORK_OK)):
        chain = path_to(edges, crate, NETWORK)
        if chain:
            bad.append(f"{crate} reaches the network crate {chain[-1]} ({' -> '.join(chain)})")
    return bad


def core_leaks(edges, workspace):
    extra = (reaches(edges, CORE) & workspace) - set(CORE_MAY_USE)
    return [f"{CORE} depends on the workspace crate {c} ({' -> '.join(path_to(edges, CORE, {c}))})" for c in sorted(extra)]


def layer_leaks(edges, workspace):
    bad = []
    for crate in sorted(workspace):
        direct = edges.get(crate, set())
        if DESKTOP in direct:
            bad.append(f"{crate} depends on {DESKTOP}: nothing sits above the desktop app")
        if CLI in direct and crate != DESKTOP:
            bad.append(f"{crate} depends on {CLI}: only {DESKTOP} may build on the CLI")
    return bad


def lock():
    return graph(tomllib.loads(LOCK.read_text(encoding="utf-8")))


def test_only_the_cli_and_the_desktop_app_reach_the_network():
    bad = network_leaks(*lock())
    assert not bad, "\n" + "\n".join(bad) + "\nFiles never leave the computer: move the network code into mzlab-cli or mzlab-desktop."


def test_the_core_uses_only_leaf_crates():
    bad = core_leaks(*lock())
    assert not bad, "\n" + "\n".join(bad) + "\nThe core is in every .wasm: keep the shared code in a leaf crate, not above the core."


def test_nothing_is_built_on_the_apps():
    assert not layer_leaks(*lock())


def test_the_allow_lists_name_real_crates_with_a_reason():
    edges, workspace = lock()
    assert set(NETWORK_OK) <= workspace and set(CORE_MAY_USE) <= workspace and CORE in workspace
    assert all(NETWORK_OK.values()) and all(CORE_MAY_USE.values())
    assert not set(NETWORK) & workspace, "a workspace crate is not a network crate"


def synthetic():
    lk = {"package": [
        {"name": "mzlab-core", "dependencies": ["mzlab-picchi", "mzlab-bad", "serde 1.0.0"]},
        {"name": "mzlab-picchi"},
        {"name": "mzlab-bad", "dependencies": ["mzlab-cli"]},
        {"name": "mzlab-cli", "dependencies": ["ureq 2.0.0"]},
        {"name": "mzlab-reader", "dependencies": ["helper"]},
        {"name": "mzlab-desktop", "dependencies": ["mzlab-cli", "reqwest 0.12.0"]},
        {"name": "helper", "source": "registry+x", "dependencies": ["reqwest 0.12.0"]},
        {"name": "reqwest", "source": "registry+x"}, {"name": "ureq", "source": "registry+x"}, {"name": "serde", "source": "registry+x"},
    ]}
    return graph(lk)


def test_the_check_names_the_chain_that_breaks_a_boundary():
    edges, ws = synthetic()
    assert ws == {"mzlab-core", "mzlab-picchi", "mzlab-bad", "mzlab-cli", "mzlab-reader", "mzlab-desktop"}
    leaks = network_leaks(edges, ws)
    assert any("mzlab-reader reaches the network crate reqwest (mzlab-reader -> helper -> reqwest)" in x for x in leaks), leaks
    assert any(x.startswith("mzlab-bad reaches") for x in leaks) and not any(x.startswith(("mzlab-cli", "mzlab-desktop")) for x in leaks)
    assert core_leaks(edges, ws) == ["mzlab-core depends on the workspace crate mzlab-bad (mzlab-core -> mzlab-bad)",
                                     "mzlab-core depends on the workspace crate mzlab-cli (mzlab-core -> mzlab-bad -> mzlab-cli)"]
    assert layer_leaks(edges, ws) == ["mzlab-bad depends on mzlab-cli: only mzlab-desktop may build on the CLI"]

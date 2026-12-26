"""The CLI behind a proxy that signs HTTPS again, as in many universities and companies (`crates/mzlab-cli/src/network.rs`, which the app uses too). The proxy is a thread
here and the address does not exist, so nothing leaves the computer."""
import json
import os
import shutil
import socket
import ssl
import subprocess
import threading
from pathlib import Path

import pytest
from cargo_util import cli_bin

HOST = "data.example.invalid"
CATALOG = {"format": "libraries/2", "piece": 4194304, "sources": [],
           "libraries": [{"id": "std", "name": "Standards", "polarity": 0, "size": 40000}]}

pytestmark = pytest.mark.skipif(shutil.which("openssl") is None and not os.environ.get("CI"), reason="openssl is not installed")


def openssl(*args):
    subprocess.run(["openssl", *map(str, args)], check=True, capture_output=True, timeout=60)


@pytest.fixture(scope="module")
def signer(tmp_path_factory):
    """A certificate authority of a made-up company and what it signed for HOST: (authority, certificate, key)."""
    d = tmp_path_factory.mktemp("signer")
    conf = d / "c.cnf"
    conf.write_text("[req]\ndistinguished_name=n\nprompt=no\n[n]\nCN=Test\n"
                    "[ca]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign\nsubjectKeyIdentifier=hash\n"
                    f"[leaf]\nbasicConstraints=CA:FALSE\nsubjectAltName=DNS:{HOST}\n")
    ca, ca_key, leaf, key, req = (d / n for n in ("ca.pem", "ca.key", "leaf.pem", "leaf.key", "leaf.csr"))
    new = ("req", "-config", conf, "-newkey", "rsa:2048", "-nodes")
    openssl(*new, "-x509", "-days", "2", "-subj", "/CN=Company authority", "-extensions", "ca", "-keyout", ca_key, "-out", ca)
    openssl(*new, "-subj", f"/CN={HOST}", "-keyout", key, "-out", req)
    openssl("x509", "-req", "-in", req, "-CA", ca, "-CAkey", ca_key, "-set_serial", "7", "-days", "2",
            "-extfile", conf, "-extensions", "leaf", "-out", leaf)
    return ca, leaf, key


@pytest.fixture
def proxy(signer):
    """The proxy: its address and the list of the hosts it was asked for."""
    _, leaf, key = signer
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(leaf, key)
    body = json.dumps(CATALOG).encode()
    asked = []
    srv = socket.create_server(("127.0.0.1", 0))

    def head(s):
        got = b""
        while b"\r\n\r\n" not in got and (more := s.recv(4096)):
            got += more
        return got.decode()

    def serve():
        while True:
            try:
                s, _ = srv.accept()
            except OSError:
                return                      # closed: the test is over
            with s:
                s.settimeout(20)
                asked.append(head(s).split("\r\n")[0])
                s.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
                try:
                    with tls.wrap_socket(s, server_side=True) as t:
                        head(t)
                        t.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body) + body)
                except OSError:
                    pass                    # the program refused the certificate

    threading.Thread(target=serve, daemon=True).start()
    yield f"http://127.0.0.1:{srv.getsockname()[1]}", asked
    srv.close()


def ask(**env):
    clean = {k: v for k, v in os.environ.items() if not k.lower().endswith("_proxy") and not k.startswith("SSL_CERT")}
    return subprocess.run([str(cli_bin()), "lib", "default", "--catalog", f"https://{HOST}/c.json"], capture_output=True, text=True,
                          timeout=120, env={**clean, **{k: str(v) for k, v in env.items()}})


def test_the_proxy_and_the_certificate_of_the_system_are_used(proxy, signer):
    address, asked = proxy
    r = ask(HTTPS_PROXY=address, SSL_CERT_FILE=signer[0])
    assert r.returncode == 0, r.stderr
    assert [p["id"] for p in json.loads(r.stdout)["packages"]] == ["std"]
    assert asked == [f"CONNECT {HOST}:443 HTTP/1.1"]


def test_an_unknown_signer_is_refused(proxy):
    address, asked = proxy
    r = ask(HTTPS_PROXY=address)
    assert r.returncode == 4 and "UnknownIssuer" in r.stderr, r.stderr
    assert len(asked) == 1


def test_a_host_of_no_proxy_is_reached_directly(proxy, signer):
    address, asked = proxy
    r = ask(HTTPS_PROXY=address, SSL_CERT_FILE=signer[0], NO_PROXY="example.invalid")
    assert r.returncode == 4, r.stderr
    assert asked == []


def test_every_request_starts_from_the_same_client():
    crates = Path(__file__).resolve().parents[1] / "crates"
    own = [p.name for p in crates.glob("*/src/**/*.rs") if "ureq::AgentBuilder::new()" in p.read_text(encoding="utf-8")]
    assert own == ["network.rs"]

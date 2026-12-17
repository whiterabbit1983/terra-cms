"""Pull signed Operator artifacts over local TLS; no live host, secrets or production data."""

import json
import ssl
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)

    def cli(*args, ok=True):
        p = subprocess.run(
            [exe, *args, "--json"],
            env={"PATH": "", "TERRA_TOKEN": "not-for-delivery"},
            cwd=root,
            text=True,
            capture_output=True,
            timeout=60,
            check=False,
        )
        assert (p.returncode == 0) == ok, (args, p.stderr, p.stdout)
        if ok:
            return json.loads(p.stdout)["data"]

    def openssl(*args):
        subprocess.run(
            ["openssl", *args], cwd=root, capture_output=True, timeout=15, check=True
        )

    openssl(
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-days",
        "1",
        "-subj",
        "/CN=TemporaryTestCA",
        "-keyout",
        "ca.key",
        "-out",
        "ca.pem",
    )
    openssl(
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-subj",
        "/CN=localhost",
        "-keyout",
        "server.key",
        "-out",
        "server.csr",
    )
    (root / "ext").write_text(
        "subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\n"
    )
    openssl(
        "x509",
        "-req",
        "-in",
        "server.csr",
        "-CA",
        "ca.pem",
        "-CAkey",
        "ca.key",
        "-CAcreateserial",
        "-days",
        "1",
        "-extfile",
        "ext",
        "-out",
        "server.pem",
    )
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(root / "server.pem", root / "server.key")
    cli("new", "site")
    pin = cli("release", "keygen", "--key", "sign.key")["verify_key"]
    for seq in [1, 2]:
        cli(
            "build",
            "--directory",
            "site",
            "--profile",
            "operator",
            "--site",
            "company",
            "--key",
            "sign.key",
            "--sequence",
            str(seq),
            "--output",
            str(seq),
        )
    (root / "slots").mkdir(mode=0o700)

    class Host(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            assert "not-for-delivery" not in str(self.headers)
            if self.path == "/redirect":
                self.send_response(302)
                self.send_header("Location", "/app")
                self.end_headers()
                return
            self.send_response(200)
            if self.path == "/oversize":
                self.send_header("Content-Length", str(512 * 1024 * 1024))
                self.end_headers()
                return
            self.send_header("Content-Length", str(len(self.server.artifact)))
            self.end_headers()
            self.wfile.write(self.server.artifact)

    with ThreadingHTTPServer(("127.0.0.1", 0), Host) as server:
        server.socket = context.wrap_socket(server.socket, server_side=True)
        server.artifact = (root / "1").read_bytes()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        origin = f"https://127.0.0.1:{server.server_port}"
        trust = ["--site", "company", "--verify-key", pin]
        opts = [*trust, "--profile", "operator", "--directory", "slots"]
        https = [*opts, "--ca", "ca.pem", "--app", origin + "/app"]
        try:
            cli("release", "verify", *trust, "--app", origin + "/app", ok=False)
            for url in [
                origin + "/redirect",
                origin + "/oversize",
                origin + "/app?token=bad",
                origin.replace("https:", "http:") + "/app",
            ]:
                cli("release", "plan", *opts, "--ca", "ca.pem", "--app", url, ok=False)
            first = cli("release", "plan", *https)["candidate"]
            activate = [
                "release",
                "activate",
                *https,
                "--expect",
                "none",
                "--sha256",
                first["sha256"],
                "--stopped",
                "--confirm",
            ]
            server.artifact = (root / "2").read_bytes()
            cli(*activate, ok=False)
            assert not (root / "slots/current").exists()
            server.artifact = b"broken"
            cli("release", "plan", *https, ok=False)
            server.artifact = (root / "1").read_bytes()
            assert cli(*activate)["current"] == first["sha256"]
            assert (root / "slots/current/app").read_bytes() == server.artifact
        finally:
            server.shutdown()
print(
    "HTTPS Operator pull: local CA, no redirects or ambient credentials, signed plan/apply and changed artifact refusal OK"
)

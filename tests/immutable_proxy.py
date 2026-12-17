"""Verified TLS/SNI routing to two disposable Operators via the actual Nginx template."""

import gzip
import http.client
import json
import os
import secrets
import socket
import ssl
import subprocess
import tempfile
import time
from pathlib import Path

from replica import ROOT

IMAGE = "nginx:stable-alpine@sha256:83cc137be6094da4a311e2882a048eb15d463ff06250f4c05dd611d27468bdce"
exe = ROOT / "target/debug/terra-cms"
template = (ROOT / "deploy/immutable.nginx.conf").read_text()


def docker(*args):
    return subprocess.run(
        ["docker", *args], capture_output=True, check=True, text=True, timeout=120
    ).stdout.strip()


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    public = root / "proxy"
    public.mkdir()

    def cli(*args):
        return json.loads(
            subprocess.run(
                [exe, *args, "--json"],
                env={"PATH": ""},
                cwd=root,
                capture_output=True,
                text=True,
                check=True,
                timeout=60,
            ).stdout
        )["data"]

    config = """worker_processes 1;
pid /tmp/nginx.pid;
error_log stderr warn;
events { worker_connections 128; }
http {
access_log off;
client_body_temp_path /tmp/body;
proxy_temp_path /tmp/proxy;
fastcgi_temp_path /tmp/fastcgi;
uwsgi_temp_path /tmp/uwsgi;
scgi_temp_path /tmp/scgi;
"""
    trust = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    apps = []
    container = None
    try:
        for site in ("north", "south"):
            host = site + ".example.test"
            directory = public / site
            directory.mkdir()
            pem = directory / "fullchain.pem"
            subprocess.run(
                [
                    "openssl",
                    "req",
                    "-x509",
                    "-newkey",
                    "rsa:2048",
                    "-nodes",
                    "-days",
                    "1",
                    "-subj",
                    "/CN=" + host,
                    "-addext",
                    "subjectAltName=DNS:" + host,
                    "-keyout",
                    directory / "privkey.pem",
                    "-out",
                    pem,
                ],
                check=True,
                capture_output=True,
                timeout=20,
            )
            trust.load_verify_locations(cafile=pem)
            config += (
                template.replace("example.org", host)
                .replace("company", site)
                .replace("listen 443", "listen 8443")
                .replace("/etc/letsencrypt/live/" + host, "/fixture/" + site)
                .replace("/run/terra-" + site, "/fixture/" + site)
                + "\n"
            )
            cli("new", site)
            (root / site / "assets").mkdir()
            (root / site / "assets/site.css").write_text(site * 1024)
            pin = cli("release", "keygen", "--key", site + ".key")["verify_key"]
            cli(
                "build",
                "--directory",
                site,
                "--profile",
                "operator",
                "--key",
                site + ".key",
                "--site",
                site,
                "--sequence",
                "1",
                "--output",
                site + ".app",
            )
            app = subprocess.Popen(
                [root / (site + ".app")],
                cwd=root,
                env={
                    "TERRA_SITE_ID": site,
                    "TERRA_VERIFY_KEY": pin,
                    "TERRA_STATE_URL": f"sqlite://{root}/{site}.sqlite?mode=rwc",
                    "TERRA_SOCKET": str(directory / "http.sock"),
                    "TERRA_OFFICE_TOKEN": secrets.token_hex(32),
                },
                stderr=subprocess.PIPE,
                text=True,
            )
            apps.append(app)
            assert "unix:" in app.stderr.readline()
        (public / "nginx.conf").write_text(config + "}\n")
        container = docker(
            "run",
            "--rm",
            "-d",
            "--read-only",
            "--tmpfs",
            "/tmp:rw,noexec,nosuid,size=16m",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--user",
            f"{os.getuid()}:{os.getgid()}",
            "--volume",
            f"{public}:/fixture:ro",
            "-p",
            "127.0.0.1::8443",
            "--entrypoint",
            "nginx",
            IMAGE,
            "-g",
            "daemon off;",
            "-c",
            "/fixture/nginx.conf",
        )
        port = int(docker("port", container, "8443/tcp").rsplit(":", 1)[1])

        def request(site, path, host=None, body=None):
            name = site + ".example.test"
            method = "GET" if body is None else "POST"
            body = body or b""
            with (
                socket.create_connection(("127.0.0.1", port), timeout=5) as conn,
                trust.wrap_socket(conn, server_hostname=name) as tls,
            ):
                tls.sendall(
                    f"{method} {path} HTTP/1.1\r\nHost: {host or name}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {len(body)}\r\nAccept-Encoding: gzip\r\n\r\n".encode()
                    + body
                )
                with http.client.HTTPResponse(tls) as response:
                    response.begin()
                    return response.status, response.headers, response.read()

        for attempt in range(50):
            try:
                assert request("north", "/")[0] == 200
                break
            except (ConnectionError, ssl.SSLEOFError):
                if attempt == 49:
                    raise
                time.sleep(0.1)
        for site, other in (("north", "south"), ("south", "north")):
            code, headers, data = request(site, "/assets/site.css")
            assert code == 200 and gzip.decompress(data) == site.encode() * 1024
            assert headers["Strict-Transport-Security"] == "max-age=31536000"
            assert request(site, "/", other + ".example.test")[0] == 421
            assert request(site, "/", "unknown.example.test")[0] == 421
            for path, status in [
                ("/office", 403),
                ("/office/inbox", 403),
                ("/admin", 404),
                ("/healthz", 404),
            ]:
                assert request(site, path)[0] == status
            assert request(site, "/api/contact", body=b"x" * 17000)[0] == 413
            codes = [
                request(
                    site, "/api/contact", body=b'{"contact":"test","message":"Hello"}'
                )[0]
                for _ in range(6)
            ]
            assert codes == [201] * 4 + [429] * 2, codes
        print(
            "Two TLS virtual hosts: validated certificates, SNI binding, Unix routing, gzip, private paths, body and rate limits OK"
        )
    finally:
        if container:
            subprocess.run(
                ["docker", "rm", "-f", container],
                check=False,
                capture_output=True,
                timeout=30,
            )
        for app in apps:
            app.terminate()
            app.wait(timeout=10)

"""Build, verify and run a sealed application with no development environment."""

import json
from pathlib import Path
import subprocess
import tempfile
import requests
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)

    def run(*args, ok=True):
        p = subprocess.run(
            [exe, *args, "--json"],
            env={"HOME": tmp},
            cwd=root,
            text=True,
            capture_output=True,
            check=False,
            timeout=45,
        )
        assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
        if ok:
            return json.loads(p.stdout)["data"]

    key = run("release", "keygen", "--key", "key")["verify_key"]
    run("new", "project", "--starter", "business")
    project = root / "project"
    (project / "assets").mkdir()
    (project / "assets/style.css").write_text("p{color:red}")
    (project / "pages/secret.md").write_text(
        '---\n{"id":42,"parent":1,"slug":"draft","title":"Draft","template":"Base","fields":{},"published":false,"menu":false}\n---\nsecret-draft-42'
    )

    def build(name, sequence=1, profile="strict", ok=True):
        return run(
            "build",
            "--directory",
            "project",
            "--site",
            "company",
            "--sequence",
            str(sequence),
            "--profile",
            profile,
            "--key",
            "key",
            "--output",
            name,
            ok=ok,
        )

    app = build("app")
    assert app == build("copy")
    verify = ["--site", "company", "--verify-key", key]
    assert run("release", "verify", "--app", "app", *verify) == app
    run(
        "release",
        "verify",
        "--app",
        "app",
        "--site",
        "wrong",
        "--verify-key",
        key,
        ok=False,
    )
    altered = bytearray((root / "copy").read_bytes())
    for i in [512, -90, -50, -1]:
        tamper = altered.copy()
        tamper[i] ^= 1
        (root / "bad").write_bytes(tamper)
        run("release", "verify", "--app", "bad", *verify, ok=False)

    def serve(name, **env):
        return subprocess.Popen(
            [root / name],
            cwd=root,
            env={
                "TERRA_SITE_ID": "company",
                "TERRA_VERIFY_KEY": key,
                "TERRA_PORT": "0",
                "APP_ENV": "development",
                **env,
            },
            stderr=subprocess.PIPE,
            text=True,
        )

    proc = serve("app")
    try:
        addr = proc.stderr.readline().strip().split()[-1]
        assert addr.startswith("http://127.0.0.1:"), addr

        def get(path):
            return requests.get(addr + path, timeout=5)

        assert get("/healthz").status_code == 204
        for path in ["/", "/services", "/contact", "/about"]:
            page = get(path)
            assert page.ok and "secret-draft-42" not in page.text
            assert "frame-ancestors 'none'" in page.headers["Content-Security-Policy"]
        assert get("/assets/style.css").text == "p{color:red}"
        for path in [
            "/office",
            "/admin",
            "/account",
            "/admin/v1/pages",
            "/_terra/page/42",
            "/draft",
            "/site.json",
            "/.env",
            "/key",
        ]:
            assert get(path).status_code == 404, path
        assert requests.post(addr + "/", timeout=5).status_code == 405
    finally:
        proc.terminate()
        proc.wait(timeout=10)
    print(
        "Signed deterministic build, prefix/payload verification and isolated HTTP routes OK"
    )

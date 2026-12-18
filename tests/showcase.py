"""Offline owner trial: four projects, two builds each, live data and code rollback."""

import json
import secrets
import subprocess
import sys
import tempfile
from contextlib import ExitStack, contextmanager
from pathlib import Path

import requests
from replica import ROOT

exe = (
    ROOT / "target" / ("release" if "--packaged" in sys.argv else "debug") / "terra-cms"
)
names = ("business", "portal", "shop", "members")


def cli(*args, ok=True):
    p = subprocess.run(
        [exe, *args, "--json"],
        env={"PATH": ""},
        cwd=root,
        capture_output=True,
        check=False,
        text=True,
        timeout=60,
    )
    assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
    if ok:
        return json.loads(p.stdout)["data"]


@contextmanager
def serve(cmd, env):
    p = subprocess.Popen(
        cmd,
        cwd=root,
        env={"PATH": "", **env},
        stderr=subprocess.PIPE,
        stdout=subprocess.DEVNULL,
        text=True,
    )
    try:
        log = p.stderr.readline().strip()
        assert "http://127.0.0.1:" in log, log
        yield log.split()[-1].rstrip("/")
    finally:
        p.terminate()
        p.wait(timeout=12)


def check(name, url, initial):
    page = requests.get(url + "/", timeout=10)
    assert page.ok and ("VERSION_TWO" in page.text) == (revision == 2)
    assert requests.get(url + "/admin", timeout=5).status_code == 404
    assert requests.get(url + "/_terra/revision", timeout=5).status_code == 404
    if name == "business":
        assert requests.get(url + "/services", timeout=5).ok
        assert requests.get(url + "/office", timeout=5).status_code == 404
        return
    auth = {"Authorization": "Bearer " + envs[name]["TERRA_OFFICE_TOKEN"]}

    def post(path, data, private=True):
        response = requests.post(
            url + path, json=data, headers=auth if private else {}, timeout=10
        )
        assert response.ok, (name, path, response.status_code, response.text)
        return response

    if name == "portal":
        assert 'data-terra-model="news"' in page.text
        if initial:
            post(
                "/office/records/news",
                {
                    "fields": {
                        "title": "First",
                        "summary": "Day one",
                        "internal": "PRIVATE",
                    },
                    "version": 0,
                    "published": True,
                },
            )
        public = requests.get(url + "/api/records/news", timeout=5)
        assert (
            public.json()["items"] == [["First", "Day one"]]
            and "PRIVATE" not in public.text
        )
    if name == "shop":
        assert requests.get(url + "/shop", timeout=5).ok
        if initial:
            version = requests.get(url + "/api/catalog", timeout=5).json()["version"]
            order = post(
                "/api/orders",
                {
                    "request_key": secrets.token_hex(16),
                    "contact": "trial",
                    "items": {"tea": 2},
                    "version": version,
                },
                False,
            ).json()
            state["order"] = order["id"]
            assert order["quote"]["total_minor"] == 90000
        orders = requests.get(url + "/office/orders", headers=auth, timeout=5).json()
        assert [x["id"] for x in orders] == [state["order"]]
        other = {"Authorization": "Bearer " + envs["members"]["TERRA_OFFICE_TOKEN"]}
        assert (
            requests.get(url + "/office/orders", headers=other, timeout=5).status_code
            == 401
        )
    if name == "members":
        assert (
            "data-terra-gallery" in page.text and "data-terra-discussion" in page.text
        )
        assert requests.get(url + "/account", timeout=5).ok
        if initial:
            invite = post("/office/invitations", {}).json()["invitation"]
            state["key"] = post(
                "/api/member/register",
                {"invitation": invite, "display": "Trial"},
                False,
            ).json()["key"]
        assert (
            post("/api/member/login", {"key": state["key"]}, False).status_code == 204
        )


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    envs = {}
    hashes = {}
    state = {}
    for name in names:
        cli("new", name, "--starter", name, "--language", "ru")
        with serve([exe, "dev", "--directory", name, "--port", "0"], {}) as preview:
            page = requests.get(preview + "/", timeout=5)
            assert (
                page.ok
                and "[[Records" not in page.text
                and "[[Gallery" not in page.text
            )
            if name == "shop":
                assert requests.get(preview + "/api/catalog", timeout=5).json()[
                    "preview"
                ]
        pin = cli("release", "keygen", "--key", name + ".key")["verify_key"]
        profile = "strict" if name == "business" else "operator"
        envs[name] = {
            "TERRA_SITE_ID": name,
            "TERRA_VERIFY_KEY": pin,
            "TERRA_PROFILE": profile,
            "TERRA_PORT": "0",
        }
        if profile == "operator":
            envs[name].update(
                TERRA_STATE_URL=f"sqlite://{root}/{name}.sqlite?mode=rwc",
                TERRA_OFFICE_TOKEN=secrets.token_hex(32),
            )
        (root / (name + "-slots")).mkdir(mode=0o700)

    for step, revision in enumerate([1, 2, 1]):
        with ExitStack() as processes:
            urls = {}
            for name in names:
                env = envs[name]
                app = f"{name}-{revision}"
                slots = root / (name + "-slots")
                args = [
                    "--site",
                    name,
                    "--profile",
                    env["TERRA_PROFILE"],
                    "--verify-key",
                    env["TERRA_VERIFY_KEY"],
                    "--directory",
                    slots,
                ]
                if step != 2:
                    if step == 1:
                        with (root / name / "pages/index.md").open("a") as out:
                            out.write("\n\nVERSION_TWO\n")
                    cli("validate", "--directory", name)
                    build = [
                        "build",
                        "--directory",
                        name,
                        "--site",
                        name,
                        "--key",
                        name + ".key",
                        "--sequence",
                        str(revision),
                        "--output",
                        app,
                    ]
                    if step == 0 and name != "business":
                        cli(*build, ok=False)
                    report = cli(*build, "--profile", env["TERRA_PROFILE"])
                    hashes[app] = report["sha256"]
                plan = cli("release", "plan", "--app", app, *args)
                assert plan["candidate"]["sha256"] == hashes[app]
                expected = "none" if not step else hashes[f"{name}-{3 - revision}"]
                cli(
                    "release",
                    "rollback" if step == 2 else "activate",
                    *args,
                    "--app",
                    app,
                    "--expect",
                    expected,
                    "--sha256",
                    hashes[app],
                    "--stopped",
                    "--confirm",
                )
                urls[name] = processes.enter_context(
                    serve([slots / "current/app"], env)
                )
            for name, url in urls.items():
                check(name, url, step == 0)
            print(
                "Four signed sites live:",
                "rollback" if step == 2 else f"build {revision}",
                "OK",
            )

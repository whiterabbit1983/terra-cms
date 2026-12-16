"""Fresh home-only site -> design, agent drafts, human release, public restart."""

import json
import os
import subprocess
import tempfile
from pathlib import Path
import requests
from mcp import call, data, session
from replica import ROOT, serve


def cli(*args, token=None, error=None):
    cmd = subprocess.run(
        [ROOT / "terra", *map(str, args), "--json"],
        env=env | {"TERRA_TOKEN": token or owner},
        cwd=home,
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    result = json.loads(cmd.stdout)
    if error:
        assert result["error"]["code"] == error, result
        return None
    assert result["ok"], result
    return result["data"]


def public():
    for path, text in [
        ("/", "North Studio"),
        ("/work", "Portfolio"),
        ("/contact", "Visit us"),
    ]:
        res = requests.get(url + path, timeout=5)
        assert (
            res.status_code == 200
            and text in res.text
            and "Independent design" in res.text
        ), (path, res.status_code, res.text[:300])


with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    env = {"PATH": os.environ["PATH"], "HOME": tmp, "LANG": "C.UTF-8"}
    subprocess.run(
        [ROOT / "target/debug/terra-cms", "init"], cwd=home, env=env, check=True
    )
    owner = (home / "storage/admin.key").read_text().strip()
    seed = {
        "version": 1,
        "templates": {"Base": "[[*content]]"},
        "chunks": {},
        "pages": [
            {
                "id": 1,
                "title": "Home",
                "parent": 0,
                "slug": "",
                "fields": {},
                "content": "",
                "published": True,
                "template": "Base",
                "menu": True,
            }
        ],
    }
    (home / "storage/site.json").write_text(json.dumps(seed))
    with serve(home) as url:
        env["TERRA_URL"] = url
        cli(
            "chunk", "create", "Mark", "--source", "<header>Independent design</header>"
        )
        cli(
            "template",
            "create",
            "Studio",
            "--source",
            '<!doctype html><html lang="en">[[Seo]][[$Mark]]<nav>[[Menu]]</nav><main>[[*content]]</main></html>',
        )
        v = cli("page", "get", 1)["version"]
        v = cli(
            "page",
            "update",
            1,
            v,
            json.dumps({"template": "Studio", "content": "North Studio"}),
        )
        agent = cli("agent", "create", "studio", "--role", "editor", "--confirm")[
            "token"
        ]
        worker = env | {"TERRA_TOKEN": agent}
        for slug, body in [("work", "Portfolio"), ("contact", "Visit us")]:
            _, rows = session(
                [
                    call("doctor"),
                    call(
                        "draft.create",
                        title=slug.title(),
                        slug=slug,
                        version=v,
                        template="Studio",
                        content=body,
                    ),
                ],
                "doctor,draft.create",
                env=worker,
                cwd=home,
            )
            assert data(rows[0])["ready"]
            draft = data(rows[1])
            pid = draft["id"]
            assert requests.get(url + "/" + slug, timeout=5).status_code == 404
            assert body in cli("page", "preview", pid)["html"]
            v = cli(
                "page",
                "update",
                pid,
                draft["version"],
                '{"menu":true,"published":true}',
                "--confirm",
            )
        public()
        # concurrency
    with serve(home) as url:
        public()
    print("New site, MCP drafts, operator publication and restart OK")

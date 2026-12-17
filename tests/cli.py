"""Acceptance harness: no inherited CMS configuration, database or credentials."""

import json
import os
import sqlite3
import subprocess
import tempfile
from pathlib import Path

from replica import ROOT, serve


def run(*args, token=None, error=None, body=None, cwd=None):
    result = subprocess.run(
        [ROOT / "target/debug/terra-cms", *map(str, args), "--json"],
        env=env | {"TERRA_TOKEN": token or owner},
        cwd=cwd or home,
        input=json.dumps(body) if body is not None else None,
        text=True,
        capture_output=True,
        timeout=40,
        check=False,
    )
    assert result.stdout, (args[:2], result.stderr)
    parsed = json.loads(result.stdout)
    assert parsed["ok"] == (result.returncode == 0)
    if error:
        assert parsed["error"]["code"] == error, parsed
        return
    assert parsed["ok"], (args[:2], parsed.get("error"))
    return parsed["data"]


with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    env = {"PATH": os.environ["PATH"], "HOME": tmp, "LANG": "C.UTF-8"}
    subprocess.run(
        [ROOT / "target/debug/terra-cms", "init"], cwd=home, env=env, check=True
    )
    owner = (home / "storage/admin.key").read_text().strip()
    with serve(home) as url:
        env["TERRA_URL"] = url
        assert run("whoami")["name"] == "root"
        run("agent", "create", "a", error="CONFIRM_REQUIRED")
        run(
            "agent",
            "create",
            "a",
            "--role",
            "admin",
            "--confirm",
            error="VALIDATION_FAILED",
        )
        guest = run("agent", "create", "a", "--confirm")["token"]
        assert run("whoami", token=guest)["role"] == "viewer"
        run("agent", "access", token=guest, error="FORBIDDEN")
        directory = run("agent", "access")
        run(
            "agent",
            "restrict",
            "agent:a",
            '["direct"]',
            directory["token"],
            "--confirm",
        )
        with sqlite3.connect(home / "storage/terra.sqlite") as db:
            assert (
                db.execute(
                    "SELECT COUNT(*) FROM admin_audit WHERE action='manager.cli_intent' AND target='whoami'"
                ).fetchone()[0]
                >= 2
            )
            db.execute("UPDATE agent_expiry SET expires=0")
        db.close()
        run("whoami", token=guest, error="UNAUTHENTICATED")
        assert run("agent", "revoke", "agent:a", "--confirm") == 1
        run("whoami", token=guest, error="UNAUTHENTICATED")
        draft = run("page", "create", "Sample", "sample")
        pid = draft["id"]
        assert not run("page", "get", pid)["page"]["published"]
        v = run("page", "update", pid, draft["version"], '{"content":"body"}')
        run(
            "page",
            "update",
            pid,
            draft["version"],
            '{"title":"stale"}',
            error="VERSION_CONFLICT",
        )
        assert run("page", "list", "--limit", 1)["next"] == 1
        assert run("tree", "show", "--depth", 2)["pages"]
        copy = run("tree", "copy", pid, 1, v)
        assert copy["approval"]
        v = run("page", "delete", pid, v, "--confirm")
        assert run("trash", "list", v)["total"] == 1
        review = run("trash", "restore", pid, v)
        assert run("trash", "purge", pid, v)["approval"]
        v = run(
            "bulk",
            "apply",
            "--input",
            "-",
            "--confirm",
            body={k: review[k] for k in ("request", "approval")},
        )
        assert run("trash", "list", v)["total"] == 0
        assert run("context", "list")["version"] == v
        v = run("translation", "link", pid, v, "en", "sample")
        v = run("seo", "update", pid, v, "--title", "SEO")
        assert run("page", "get", pid)["page"]["seo"]["title"] == "SEO"
        assert run("revision", "list", "--id", pid)
        state = run("review", "read", 2)
        run("review", "save", 2, state["live"]["base"], "Review title", "Draft only")
        assert run("review", "read", 2)["draft"]["title"] == "Review title"
        run("schedule", "calendar", 1700000000, 1700003600)
        from grid_scale import login

        browser = login(url, owner)
        site = browser.get(url + "/admin/site", timeout=10).json()
        current = next(p for p in site["pages"] if p["id"] == pid)
        assert current["fields"]["translation"] == "sample"
        assert current["seo"]["title"] == "SEO"
        assert not current["deleted"] and not current["published"]
        assert site["pages"][1]["title"] != "Review title"
        run("seo", "audit")
        (home / "card.html").write_text("<b>Card</b>")
        v = run("chunk", "create", "Card", "--file", "card.html")
        assert run("chunk", "get", "Card")["source"] == "<b>Card</b>"
        v = run(
            "template", "create", "Landing", "--source", "<main>[[*content]]</main>"
        )
        assert "templates:Landing" in run("template", "list")["keys"]
        run("plugin", "list")
        run("snippet", "list")
        v = run(
            "tv",
            "set",
            "story",
            v,
            json.dumps(
                {"kind": "blocks", "options": [], "template": "", "fallback": ""}
            ),
        )
        block = {"type": "paragraph", "text": "Block one"}
        v = run("block", "add", pid, "story", v, json.dumps(block))
        assert run("block", "list", pid, "story")["blocks"] == [block]
        v = run(
            "section",
            "set",
            "Promo",
            v,
            json.dumps({"field": "story", "data": json.dumps([block])}),
        )
        assert "Promo" in run("section", "list")["keys"]
        assert run("theme", "gallery", v)
        from PIL import Image

        Image.new("RGB", (20, 20), "red").save(home / "sample.png")
        mid = run("media", "upload", "sample.png")
        assert run("media", "list")["items"][0]["id"] == mid
        assert "items" in run("files", "list", "local")
        assert "keys" in run("form", "list")
        assert "pages" not in run("config", "export")
        assert "body" in run("page", "preview", pid)["html"]
        run("page", "preview", pid, "--output", "preview.html")
        assert "body" in (home / "preview.html").read_text()
        run("staff", "list")
        run("desk", "read")
        run("draft", "list")
        run("workspace", "list")
        run("policy", "list")
        run("policy", "inspect", "editor", 2)
        run("registration", "list")
        run("visitor", "list")
        run("download", "list")
        run("submission", "list", 0)
        run("comment", "list", 0, "false")
        run("delivery", "summary")
        assert run("site", "info")["version"] == v
        run("setting", "list")
        run("package", "list")
        run("extension", "sections")
        run("job", "list")
        run("search", "pages", "sample")
        run("index", "status")
        run("audit", "list", "--actor", "root")
        run("diagnostic", "list")
        assert run("doctor")["role"] == "writer"
        run("backup", "create", "never", error="CONFIRM_REQUIRED")
        (home / "slots").mkdir(mode=0o700)
        assert run("upgrade", "status", "slots", "--confirm")["active"] == "none"
        assets = run("media", "pull")
        assert assets["items"][0]["id"] == mid
        assert not run(
            "media", "sync", mid, "media/" + assets["items"][0]["file"], "--confirm"
        )["changed"]
        project = home / "project"
        run("pull", "--directory", project)
        assert not run("status", cwd=project)["changes"]
        page = project / f"pages/{pid}.md"
        page.write_text(page.read_text() + "\nLocal edit")
        assert "Local edit" in run("diff", cwd=project)
        receipt = run("plan", "--output", "changes.plan", cwd=project)
        assert receipt["approval"]["signature"] and receipt["count"] >= 1
        original = page.read_text()
        page.write_text(original + "changed")
        run("apply", "changes.plan", "--confirm", cwd=project, error="PLAN_CHANGED")
        page.write_text(original)
        v = run("apply", "changes.plan", "--confirm", cwd=project)["version"]
        run("apply", "changes.plan", "--confirm", cwd=project, error="VERSION_CONFLICT")
        assert run("page", "get", pid)["page"]["content"].endswith("Local edit")
        page.write_text(original + " competing text")
        run("rebase", home / "conflict", cwd=project, error="MERGE_CONFLICT")
        assert not (home / "conflict").exists()
        second = home / "second"
        run("pull", "--directory", second)
        (second / "chunks" / "Card.html").write_text("<b>Updated</b>")
        (second / "pages" / "extra.md").write_text(
            '---\n{"title":"Another draft","slug":"another"}\n---\nArticle body'
        )
        run("push", "--file", "approved.plan", "--dry-run", cwd=second)
        bound = json.loads((second / "approved.plan").read_text())
        signature = bound["approval"]["signature"]
        bound["approval"]["signature"] = "0" * len(signature)
        (second / "bad.plan").write_text(json.dumps(bound))
        run("apply", "bad.plan", "--confirm", cwd=second, error="VERSION_CONFLICT")
        run("push", "--file", "approved.plan", "--confirm", cwd=second)
        fresh = run("site", "snapshot")
        assert fresh["chunks"]["Card"] == "<b>Updated</b>"
        assert fresh["pages"][-1]["content"] == "Article body"
        assert not fresh["pages"][-1]["published"]
        assert run("agent", "init", cwd=second)["schemas"] > 100
        assert owner not in (second / "AGENTS.md").read_text()
        assert (second / ".terra/schema/page.create.json").exists()
        assert run("docs", "search", "терра") or run("docs", "search", "шаблон")
        assert "studio" in run("examples", "list")
        assert list(
            run("page", "list", "--limit", 1, "--fields", "id")["pages"][0]
        ) == ["id"]
        assert "content" not in run("page", "get", 1, "--fields", "title")["page"]
        run("changes", "list", 0)
        assert run("site", "summary")["version"] == fresh["version"]
        run("checkpoint", "save", "handoff", "Verify changes", cwd=second)
        assert run("checkpoint", "resume", "handoff", cwd=second)["server_changed"]
        # feature checks
print("Terra CLI OK")

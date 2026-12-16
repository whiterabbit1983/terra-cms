"""Resource properties and discovery on a separate temporary site."""

import json
import os
import shutil
import subprocess
import tempfile
from copy import deepcopy
from pathlib import Path

import requests
from replica import ROOT, serve


def login(password, status=204):
    client = requests.Session()
    api = base + "/admin/v1"

    def csrf():
        client.headers["X-CSRF-TOKEN"] = client.get(
            api + "/session", timeout=10
        ).json()["csrf"]

    csrf()
    response = client.post(api + "/login", json={"password": password}, timeout=10)
    assert response.status_code == status, response.status_code
    csrf()
    return client


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
    legacy = None
    if old := os.environ.get("TERRA_TEST_PREVIOUS_BINARY"):
        assert not extra, (
            "Use only a fresh disposable SQLite installation for the upgrade check"
        )
        with serve(folder, binary=Path(old).resolve()) as base:
            owner = login(password)
            snap = owner.get(base + "/admin/site", timeout=10).json()
            snap["templates"]["Base"] = "[[Seo]] [[Menu]] [[*title]] [[*content]]"
            snap["pages"][1]["seo"].update(
                title="Legacy", description="Previous metadata"
            )
            owner.post(base + "/admin/site", json=snap, timeout=10).raise_for_status()
            legacy = requests.get(base + "/about", timeout=10).content
            assert b"<title>Legacy</title>" in legacy
    with serve(folder, extra=extra) as base:
        owner = login(password)

        def snapshot():
            r = owner.get(base + "/admin/site", timeout=10)
            r.raise_for_status()
            return r.json()

        site = snapshot()

        def save(status=200):
            r = owner.post(base + "/admin/site", json=site, timeout=10)
            assert r.status_code == status, (r.status_code, r.text[:200])
            if status == 200:
                site["version"] = snapshot()["version"]

        def html(path="/about"):
            r = requests.get(base + path, timeout=10)
            r.raise_for_status()
            return r.content.decode()

        home, about, routes, pines = site["pages"][:4]
        meta = about["seo"]
        if legacy:
            assert html().encode() == legacy
            print("Earlier binary: identical saved public page OK")
            meta["title"] = ""
            meta["description"] = ""
        site["templates"]["Base"] = (
            "[[Seo]] [[*longtitle]] · [[*description]] · [[*introtext]]"
        )
        meta.update(longtitle="L" * 257, summary="Summary", introtext="A < B [[Menu]]")
        save(422)
        meta.update(longtitle="Extended")
        plan = owner.post(base + "/admin/preflight", json=site, timeout=10).json()
        assert ["resource.seo", "#2"] in plan["changes"] and snapshot()[
            "version"
        ] == site["version"]
        save()
        assert "Extended · Summary · A &lt; B [[Menu]]" in html()
        about["fields"]["description"] = "Legacy"
        save()
        assert "Extended · Legacy" in html()
        site["templates"]["Base"] += " [[Menu]] [[Menu? &depth=`2`]]"
        meta["menutitle"] = "A & B"
        save()
        assert html().count(">A &amp; B</a>") == 2
        assert "<title>" + about["title"] + "</title>" in html()
        routes["seo"]["container"] = True
        site["chunks"]["Folder"] = "FOLDER[[+id]]:[[+isfolder]]"
        site["templates"]["Base"] += (
            " [[Resources? &parent=`1` &isfolder=`1` &tpl=`Folder`]]"
        )
        save()
        assert "FOLDER3:1" in html() and "FOLDER2:" not in html()
        assert "FOLDER3:1" in html("/routes/pines")
        routes["title"] = "ForestToken"
        site["templates"]["Base"] += " [[Search]] [[Search? &mode=`stem`]]"
        save()
        assert html("/about?q=ForestToken").count("<article>") == 2
        routes["seo"].update(hide_search=True, hide_list=True)
        save()
        assert "<article>" not in html("/about?q=ForestToken")
        assert "FOLDER3:" not in html() and ">ForestToken</a>" in html()
        assert "ForestToken" in html("/routes")
        site["slug_rules"] = {
            "enabled": True,
            "separator": "/",
            "append_id": True,
            "length": 32,
        }
        save(422)
        site["slug_rules"]["separator"] = "_"
        save()
        assert snapshot()["slug_rules"] == site["slug_rules"]
        site["slug_rules"]["remember"] = True
        routes["slug"] = "forest"
        save()
        site["redirects"] = snapshot()["redirects"]
        for path in ("/routes", "/routes/pines"):
            r = requests.get(base + path, allow_redirects=False, timeout=10)
            assert r.status_code == 301 and r.headers["Location"] == path.replace(
                "routes", "forest"
            )
        routes["published"] = False
        save()
        assert (
            requests.get(
                base + "/routes/pines", allow_redirects=False, timeout=10
            ).status_code
            == 404
        )
        routes["published"] = True
        save()

        proposed = deepcopy(site)
        proposed["pages"][1]["seo"]["title"] = "X" * 181
        assert (
            owner.post(base + "/admin/preflight", json=proposed, timeout=10).status_code
            == 422
        )
        assert snapshot()["version"] == site["version"]
        assert "twitter:card" not in html()
        meta.update(
            social_title='Social & "A"',
            social_description="Card",
            og_type="article",
            card="invalid",
            image="https://example.test/image.jpg",
            image_alt="A > B",
        )
        save(422)
        meta["card"] = "summary_large_image"
        save()
        assert 'property="og:title" content="Social &amp; &quot;A&quot;"' in html()
        assert 'name="twitter:image:alt" content="A &gt; B"' in html()
        meta.update(schema_type="Unknown")
        save(422)
        meta.update(
            schema_type="Article", title="</script><em> & [[Menu]]", description="About"
        )
        save()
        data = (
            html().split('<script type="application/ld+json">')[1].split("</script>")[0]
        )
        assert "<" not in data and json.loads(data)["headline"] == meta["title"]
        assert json.loads(data)["@type"] == "Article"
        site["crawlers"] = {
            "1": {"origin": "https://demo.test", "robots": "User-agent: *"}
        }
        meta.update(lastmod="2025-02-29", changefreq="weekly", priority="0.8")
        save(422)
        meta["lastmod"] = "2024-02-29"
        save()

        def sitemap():
            r = requests.get(
                base + "/sitemap.xml", headers={"Host": "demo.test"}, timeout=10
            )
            r.raise_for_status()
            return r.text

        assert (
            "<lastmod>2024-02-29</lastmod><changefreq>weekly</changefreq><priority>0.8</priority>"
            in sitemap()
        )
        meta["omit_sitemap"] = True
        save()
        assert "/about" not in sitemap() and "/forest" in sitemap()
        site["templates"]["Base"] += " [[*content]]"
        save()
        before = html()
        limited = owner.post(
            base + "/admin/action",
            json={"action": "create", "name": "writer", "role": "editor"},
            timeout=10,
        ).json()
        writer = login(limited["key"])
        denied = writer.get(base + "/admin/site", timeout=10).json()
        denied["slug_rules"]["remember"] = False
        assert (
            writer.post(base + "/admin/site", json=denied, timeout=10).status_code
            == 403
        )
        assert (
            writer.post(base + "/admin/preflight", json=denied, timeout=10).status_code
            == 403
        )
    with serve(folder, extra={**extra, "TERRA_SCHEMA_MODE": "check"}) as base:
        owner = login(password)
        assert before == html()
        assert snapshot()["pages"][1]["seo"]["schema_type"] == "Article"
        assert (
            requests.get(
                base + "/routes/pines", allow_redirects=False, timeout=10
            ).status_code
            == 301
        )
        assert "/about" not in sitemap()
        print("SEO restart and permissions OK")
print("SEO OK")

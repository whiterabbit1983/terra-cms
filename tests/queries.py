"""Query and template workflows on a separate temporary site."""

import os
import shutil
import subprocess
import tempfile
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

        def html(path="/"):
            r = requests.get(base + path, timeout=10)
            r.raise_for_status()
            return r.content.decode()

        pages = site["pages"]
        templates = site["templates"]
        chunks = site["chunks"]
        templates.update(
            Layout="Start[[Slot? &name=`main` &fallback=`Default`]]End",
            Mid="[[Extends? &base=`Layout` &main=`Middle`]]",
            Base="[[Extends? &base=`Mid` &main=`Local`]]",
        )
        chunks.update(Default="default", Middle="middle", Local="local")
        pages[1]["template"] = "Mid"
        pages[2]["template"] = "Layout"
        save()
        assert html() == "StartlocalEnd"
        assert html("/about") == "StartmiddleEnd"
        assert html("/routes") == "StartdefaultEnd"
        templates["Mid"] = "[[Extends? &base=`Base`]]"
        save(422)
        templates["Mid"] = "[[Extends? &base=`Layout`]]"
        templates["Base"] = "[[Extends? &base=`Missing`]]"
        save(422)
        templates["Base"] = "[[*title]]"

        def preview(status=200):
            r = owner.post(
                base + "/admin/preview", json={"id": 1, "site": site}, timeout=10
            )
            assert r.status_code == status, (r.status_code, r.text[:160])
            return r.content.decode()

        chunks["Offer"] = (
            "[[Params? &amount=`number` &label=`text` &sale=`bool?`]][[+label]]:[[+amount:money=`RUB`]]"
        )
        pages[0]["fields"]["price"] = "999.995"
        templates["Base"] = "[[$Offer? &label=`A < B` &amount=`[[*price]]`]]"
        assert "A &lt; B:1 000.00 RUB" in preview()
        pages[0]["fields"]["price"] = "NaN"
        preview(422)
        templates["Base"] = "[[$Offer? &amount=`1`]]"
        preview(422)
        pages[0]["fields"]["price"] = "10"
        chunks["Prices"] = "[[Properties? &label=`Standard` &amount=`[[*price]]`]]"
        templates["Base"] = "[[$Offer:use=`Prices`? &label=`Special`]]"
        save()
        assert html() == "Special:10.00 RUB"
        templates["Base"] = "[[$Offer:use=`Missing`]]"
        preview(422)
        templates["Base"] = "[[Resources:use=`List`]]"
        chunks["List"] = "[[Properties? &parent=`1` &tpl=`Result` &limit=`1`]]"
        chunks["Result"] = "ID[[+id]];"
        save()
        assert html() == "ID2;"
        templates["Base"] = (
            "[[Resources? &parent=`1` &tpl=`Result` &depth=`2` &limit=`10`]]"
        )
        assert preview() == "ID2;ID3;ID4;"
        assert html() == "ID2;"
        site["variables"]["price"] = {
            "template": "",
            "kind": "number",
            "fallback": "0",
            "options": [],
        }
        for p, price in zip(pages[1:4], ["10", "2", "2"], strict=True):
            p["fields"]["price"] = price
        templates["Base"] = (
            "[[Resources? &parent=`1` &depth=`2` &tpl=`Result` &sort=`tv.price,-id`]]"
        )
        save()
        assert html() == "ID4;ID3;ID2;"
        templates["Base"] = templates["Base"].replace("tv.price", "tv.missing")
        preview(422)
        site["variables"]["topic"] = {
            "template": "",
            "kind": "text",
            "fallback": "",
            "options": [],
        }
        for p, topic in zip(pages[1:4], ["B", "A & C", "A & C"], strict=True):
            p["fields"]["topic"] = topic
        chunks["Heading"] = "([[+group]])"
        templates["Base"] = (
            "[[Resources? &parent=`1` &depth=`2` &tpl=`Result` &group=`topic` &groupTpl=`Heading` &sort=`-id`]]"
        )
        save()
        assert html() == "(A &amp; C)ID4;ID3;(B)ID2;"
        templates["Base"] = templates["Base"].replace(
            " &sort=", " &limit=`1` &paginate=`1` &sort="
        )
        save()
        assert html("/?page=2").startswith("(A &amp; C)ID3;")
        site["variables"]["related"] = {
            "template": "",
            "kind": "resource",
            "fallback": "",
            "options": [],
        }
        pages[0]["fields"]["related"] = "4"
        for p in pages[1:4]:
            p["fields"]["related"] = "1"
        templates["Base"] = "[[Resources? &relation=`related` &tpl=`Result`]]"
        save()
        assert html() == "ID4;"
        pages[3]["audience"] = ["*"]
        save()
        assert html() == ""
        templates["Base"] = templates["Base"].replace("&tpl=", "&direction=`in` &tpl=")
        save()
        assert html() == "ID2;ID3;"
        pages[3]["audience"] = []
        pages[0]["fields"].update(topic="A & C", price="2")
        pages[2]["fields"]["price"] = "3"
        chunks["Rank"] = "[[+id]]:[[+score]];"
        templates["Base"] = "[[Resources? &similar=`topic,price` &tpl=`Rank`]]"
        save()
        assert html() == "4:2;3:1;"
        pages[3]["seo"]["hide_list"] = True
        save()
        assert html() == "3:1;"
        pages[3]["seo"]["hide_list"] = False
        templates["Base"] = templates["Base"].replace("topic,price", "topic,topic")
        preview(422)
        templates["Base"] = (
            "[[Catalog? &filters=`price` &parent=`1` &tpl=`Result` &depth=`2` &limit=`1` &paginate=`1` &radius=`1` &arrows=`1`]]"
        )
        save()
        result = html("/?min=2&max=10&page=2")
        assert 'rel="prev" href="?page=1&amp;min=2&amp;max=10"' in result
        assert 'rel="next" href="?page=3&amp;min=2&amp;max=10"' in result
        assert "ID3;" in result and "ID4;" not in result
        assert "ID2;" not in html("/?max=3")
        site["variables"]["labels"] = {
            "kind": "multiselect",
            "template": "",
            "fallback": "",
            "options": ["One", "Two", "Three"],
        }
        pages[0]["fields"]["labels"] = "One|Two"
        pages[1]["fields"]["labels"] = "Two|Three"
        pages[2]["fields"]["labels"] = "Three"
        pages[3]["fields"]["labels"] = "One|Two"
        pages[3]["audience"] = ["*"]
        templates["Base"] = "[[Resources? &similar=`labels` &tpl=`Rank`]]"
        save()
        assert html() == "2:1;"
        # Exercise the actual documented example with resource 2 as the catalog root.
        examples = (ROOT / "docs/queries.md").read_text().split("```html\n")
        definitions = examples[1].split("\n```")[0].split("\n\n")
        for key, definition in zip(
            ("Card", "Section", "Browse"), definitions, strict=True
        ):
            chunks[key] = definition.split("\n", 1)[1]
        templates["Base"] = examples[2].split("\n```")[0]
        site["variables"]["topic"].update(kind="select", options=["A & C", "B"])
        pages[3].update(parent=2, audience=[])
        save()
        actual = html("/?f1=A%20%26%20C")
        assert "<h2>A &amp; C</h2>" in actual and "2.00 RUB" in actual
        assert 'href="/about/pines"' in actual
        print("Documented catalog example OK")
        chunks["Local"] = "[[Params? &sale=`bool`]]"
        templates["Base"] = "[[$Local? &sale=`true`]]"
        preview(422)
        templates["Base"] = "[[Extends? &base=`Layout` &main=`OfferPage`]]"
        chunks["OfferPage"] = "[[$Offer:use=`Prices`]]"
        pages[0]["fields"]["price"] = "12.50"
        save()
        assert html() == "StartStandard:12.50 RUBEnd"
    with serve(folder, extra={**extra, "TERRA_SCHEMA_MODE": "check"}) as base:
        assert html() == "StartStandard:12.50 RUBEnd"
        print("Query restart and inherited property sets OK")
print("Queries OK")

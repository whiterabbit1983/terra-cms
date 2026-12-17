"""Run against a disposable Terra instance: python3 tests/smoke.py (requires requests)."""
import base64
import hmac
import http.server
import threading
import functools
import os
import json
import re
import shutil
import socket
import subprocess
import tempfile
import time
from pathlib import Path

import requests
import mailbox_fixture

ROOT = Path(__file__).resolve().parents[1]
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    PORT = sock.getsockname()[1]
BASE = f"http://127.0.0.1:{PORT}"


def login(password):
    client = requests.Session()
    for attempt in range(2):
        html = client.get(BASE + "/admin", timeout=5).text
        token = re.search(r'"X-CSRF-TOKEN": "([^"]+)"', html)[1]
        client.headers.update({"X-CSRF-TOKEN": token})
        if attempt == 0:
            res = client.post(BASE + "/admin/login", json={"password": password}, timeout=5)
            assert res.status_code == 204, res.status_code
    return client


def action(client, operation, **args):
    res = client.post(BASE + "/admin/action", json=dict(action=operation, **args), timeout=5)
    assert res.status_code == 200, (operation, res.status_code)
    return res.json()


def import_check(root, folder):
    fixture = {
        "site_content": [
            dict(id=5, pagetitle="Start", template=8, published=1),
            dict(id=1, parent=5, alias="other", pagetitle="Other", template=8, published=1),
            dict(id=2, alias="alias", pagetitle="Alias", published=1, class_key="modSymLink", content="1"),
            dict(id=3, alias="link", pagetitle="Link", published=1, class_key="modWebLink", content="[[~1]]"),
            dict(id=4, alias="file", pagetitle="File", published=1, class_key="modStaticResource", content="article.md"),
            dict(id=6, alias="outside", pagetitle="Outside", published=1, class_key="modWebLink", content="https://example.org/docs"),
        ],
        "content_type":[dict(id=3,mime_type="text/plain")],
        "site_templates": [dict(id=8, templatename="Original", content="[[$Header]] [[*price]] [[~1]]")],
        "site_htmlsnippets": [dict(id=7, name="Header", snippet="[[*pagetitle]]")],
        "site_tmplvars": [dict(id=3, name="price"),dict(id=4,name="banner",default_text="@INHERIT")],
        "site_tmplvar_contentvalues": [dict(tmplvarid=3, contentid=5, value="19")],
    }
    fixture["site_content"].append(dict(id=9,parent=5,alias="plain",pagetitle="Plain",content_type=3,content="TEXT_MARKER",published=1))
    source = folder / "export.json"
    dest = folder / "imported.json"
    source.write_text(json.dumps(fixture))
    subprocess.run([ROOT / "target/debug/terra-cms", "import", "tables", source, dest,
                    "--home", "5"], check=True)
    preview = root.post(BASE + "/admin/preview", json=dict(id=1, site=json.loads(dest.read_text())))
    assert preview.text == "Start 19 /other", preview.text[:100]
    url = BASE + "/admin/site"
    original = root.get(url).json()
    preview_site = root.get(url).json()
    preview_site["variables"]["banner"] = dict(template="",kind="text",binding="inherit",fallback="none",options=[])
    preview_site["templates"]["Base"] = "Banner:[[*banner]]"
    def banner(value):
        preview_site["pages"][0]["fields"]["banner"]=value
        return root.post(BASE+"/admin/preview",json=dict(site=preview_site,id=2)).text
    assert banner("First")=="Banner:First"
    assert banner("Next")=="Banner:Next"
    preview_site["pages"][1]["fields"]["banner"]=""
    assert banner("Next")=="Banner:"
    del preview_site["pages"][1]["fields"]["banner"]
    assert banner("Next")=="Banner:Next"
    bound = preview_site["variables"]["banner"]
    bound["binding"]="setting:label"
    preview_site["settings"]["label"]="Global"
    assert banner("ignored")=="Banner:Global"
    preview_site["context_settings"]={"1":{"label":"<branch> [[*id]]"}}
    assert banner("ignored")=="Banner:&lt;branch&gt; [[*id]]"
    bound["binding"]="title"
    assert banner("ignored")=="Banner:"+preview_site["pages"][1]["title"]
    bound["binding"]="slug"
    assert banner("ignored")=="Banner:about"
    bound["output"]="upper"
    assert banner("ignored")=="Banner:ABOUT"
    bound["output"]="thumbnail"
    assert root.post(BASE+"/admin/preview",json=dict(site=preview_site,id=2)).status_code==422
    del bound["output"]
    bound["binding"]="unknown"
    assert root.post(BASE+"/admin/preview",json=dict(site=preview_site,id=2)).status_code==422
    for kind, raw, output, formatted in [
        ("date","2028-02-29","dmy","29.02.2028"),("image","/media/1","thumbnail","/media/1/thumb"),
        ("checkbox","0","yesno","Нет"),("multiselect","A|B","commas","A, B"),
        ("resource","1","title",preview_site["pages"][0]["title"])]:
        bound.update(binding="",kind=kind,fallback=raw,output=output,options=["A","B"] if kind=="multiselect" else [])
        assert banner(raw)=="Banner:"+formatted
    formats=root.get(url).json()
    formats["chunks"]["Card"]="[[+idx]]:[[+id]]:[[+title]]:[[+tv_badge]];"
    formats["variables"]["badge"]=dict(kind="text",template="",options=[],fallback="ok")
    formats["pages"][1]["fields"]["badge"]="<tag>"
    formats["templates"]["Base"]="[[Resources? &parent=`1` &depth=`2` &tpl=`Card` &include=`badge` &sort=`id` &limit=`1`]]"
    def preview_list():
        return root.post(BASE+"/admin/preview",json=dict(site=formats,id=1))
    assert preview_list().text=="1:2:О проекте:&lt;tag&gt;;"
    formats["templates"]["Base"]="[[Resources? &tpl=`Card` &field=`badge` &equals=`ok`]]"
    assert "1:3:" in preview_list().text and "1:2:" not in preview_list().text
    formats["templates"]["Base"]="[[Resources? &tpl=`Card` &limit=`101`]]"
    assert preview_list().status_code==422
    formats["templates"]["Base"]="[[Menu? &parent=`1` &depth=`2` &tpl=`Entry` &activeTpl=`Active`]]"
    formats["chunks"].update(Entry="[[+level]]:[[+id]]",Active="active:[[+id]]")
    formats["pages"][3]["menu"]=True
    assert root.post(BASE+"/admin/preview",json=dict(site=formats,id=4)).text=="<ul><li>1:2</li><li>1:3<ul><li>active:4</li></ul></li></ul>"
    formats["pages"][3]["menu"]=False
    assert "active:4" not in preview_list().text
    formats["templates"]["Base"]="[[Breadcrumbs]][[Resources? &parent=`1` &limit=`1` &paginate=`1` &tpl=`Entry`]]"
    formats["version"]=root.post(url,json=formats).json()
    first_page=requests.get(BASE+"/routes/pines").text
    second_page=requests.get(BASE+"/routes/pines?page=2").text
    assert 'href="/routes"' in first_page and ':2<nav' in first_page and '?page=2' in first_page
    assert ':3<nav' in second_page and '?page=1' in second_page
    assert requests.get(BASE+"/routes/pines").text==first_page
    formats["variables"].update(tone=dict(kind="select",options=["A&B","B"],template="",fallback="A&B"),cost=dict(kind="number",options=[],template="",fallback="12"))
    formats["pages"][1]["fields"]["cost"]="6"
    formats["templates"]["Base"]="[[Catalog? &tpl=`Entry` &filters=`tone,cost` &limit=`1` &paginate=`1`]]"
    formats["version"]=root.post(url,json=formats).json()
    assert "page=2&amp;f1=A%26B" in requests.get(BASE+"/?f1=A%26B").text
    assert requests.get(BASE+"/?min=10").text.endswith(":3")
    assert "Нет подходящих" in requests.get(BASE+"/?f1=B").text
    formats["chunks"]["Fragment"]="X[[*title]]"
    formats["templates"]["Base"]="[[Cache? &chunk=`Fragment`]][[!*title]]"
    formats["version"]=root.post(url,json=formats).json()
    hits=action(root,"dashboard")["fragment_hits"]
    for _ in range(2):
        assert requests.get(BASE+"/").text.startswith("XГлавная")
    assert action(root,"dashboard")["fragment_hits"]==hits+1
    assert requests.get(BASE+"/?preview=no").text.startswith("XГлавная")
    assert action(root,"dashboard")["fragment_hits"]==hits+1
    formats["chunks"]["Fragment"]="Y[[*title]]"
    formats["version"]=root.post(url,json=formats).json()
    assert requests.get(BASE+"/").text.startswith("YГлавная")
    formats["templates"]["Base"]="[[Cache? &chunk=`Fragment`]]"
    home=formats["pages"][0]
    home["cache_seconds"]=86401
    assert preview_list().status_code==422
    for ttl in [0,60]:
        home["cache_seconds"]=ttl
        formats["version"]=root.post(url,json=formats).json()
        stats=action(root,"dashboard")
        for _ in range(2):
            assert requests.get(BASE+"/").text.startswith("YГлавная")
        current=action(root,"dashboard")
        assert current["hits"]==stats["hits"]+int(ttl>0)
        assert current["fragment_hits"]==stats["fragment_hits"]
    del home["cache_seconds"]
    formats["models"]={"Product":dict(label="Product",template="Base",required=["cost"])}
    formats["pages"][1]["model"]="Product"
    formats["templates"]["Base"]="[[Resources? &tpl=`Entry` &model=`Product`]]"
    assert preview_list().text==":2"
    formats["pages"][1]["fields"]["cost"]=""
    assert preview_list().status_code==422
    formats["pages"][1]["fields"]["cost"]="6"
    formats["templates"]["Base"]="[[Search]]"
    sample=formats["pages"][1]
    sample["content"]="Уникальная фраза [[Menu]]"
    formats["version"]=root.post(url,json=formats).json()
    def search(query):
        return requests.get(BASE+"/",params={"q":query}).text
    found=search("ФРАЗА проект")
    assert 'href="/about"' in found and "Уникальная" in found and "<nav>" not in found, found[:500]
    assert "&quot;&gt;&lt;" in search('"><')
    formats["templates"]["Base"]="[[Search? &mode=`stem`]]"
    formats["version"]=root.post(url,json=formats).json()
    assert "/about" in search("уникальными фразами")
    sample["content"]="Лесными тропами"
    formats["version"]=root.post(url,json=formats).json()
    assert "/about" not in search("уникальная") and "/about" in search("лесная тропа")
    sample["audience"]=["*"]
    formats["version"]=root.post(url,json=formats).json()
    assert "/about" not in search("лесная тропа")
    sample["audience"]=[]
    formats["webforms"]={"contact":dict(title="Contact",message="Received",enabled=True,fields=[
        dict(key="email",label="Email",kind="email",required=True)])}
    formats["chunks"]["Contact"]="[[Form? &name=`contact`]]"
    formats["templates"]["Base"]="[[Cache? &chunk=`Contact`]]"
    formats["version"]=root.post(url,json=formats).json()
    guest=requests.Session()
    html=guest.get(BASE+"/").text
    fields=dict(re.findall(r'name="(_[a-z]+)" value="([^"]+)"',html))
    assert len(fields)==3 and fields["_token"] not in requests.get(BASE+"/").text
    endpoint=BASE+"/account/forms/contact"
    assert guest.post(endpoint,data=fields|{"email":"bad"}).status_code==422
    fields["email"]="demo@example.test"
    assert guest.post(endpoint,data=fields|{"unknown":"test"}).status_code==422
    assert guest.post(endpoint,data=fields).status_code==201
    assert guest.post(endpoint,data=fields).status_code==409
    fields["_receipt"]="f"*32
    result=guest.post(endpoint,data=fields,headers={"Accept":"application/json"})
    assert result.status_code==201 and result.json()==dict(message="Received")
    inbox_url=BASE+"/admin/inbox"
    def inbox(action,**kw):
        return root.post(inbox_url,json=dict(action=action,**kw))
    assert guest.post(inbox_url,json=dict(action="list",offset=0)).status_code==403
    entries=inbox("list",offset=0,unread=True,form="contact").json()["entries"]
    assert len(entries)==2 and "values" not in entries[0]
    entry=entries[0]["id"]
    assert inbox("read",id=entry).json()["values"]==dict(email="demo@example.test")
    assert len(inbox("list",offset=0,unread=True).json()["entries"])==1
    assert inbox("delete",id=entry).ok and inbox("read",id=entry).status_code==404
    formats["webforms"]={}
    formats["templates"]["Base"]="[[Alternates]]"
    formats["crawlers"]={"1":dict(origin="https://main.test",robots="User-agent: *")}
    formats["pages"][0]["fields"]["translation"]="main"
    sample["fields"]["translation"]="main"
    sample["lang"]="en_US"
    assert 'hreflang="en-us" href="https://main.test/about"' in preview_list().text
    sample["published"]=False
    assert "en-us" not in preview_list().text
    sample["published"]=True
    sample["lang"]=""
    formats["setting_specs"]={"accent":dict(group="Brand",label="Color",kind="color",required=True)}
    formats["settings"]["accent"]="#dc5612"
    formats["templates"]["Base"]="[[++accent]]"
    assert preview_list().text=="#dc5612"
    formats["context_settings"].setdefault("1",{})["accent"]="invalid"
    assert preview_list().status_code==422
    del formats["context_settings"]["1"]["accent"]
    formats["variables"]["story"]=dict(kind="blocks",options=[],template="",fallback="")
    formats["templates"]["Base"]="[[Blocks? &field=`story`]]"
    def blocks(*rows):
        formats["pages"][0]["fields"]["story"]=json.dumps(rows)
        return preview_list()
    formats["variables"]["story"]["options"]=["Offer=title,cost:number"]
    assert blocks(dict(type="Offer",title="x")).status_code==422
    formats["chunks"]["Offer"]="<section>[[+title]]:[[+cost]]</section>"
    assert blocks(dict(type="Offer",title="<x>",cost="23")).text=="<section>&lt;x&gt;:23</section>"
    def columns(*children):
        return dict(type="columns",left=json.dumps(children),right="[]")
    pair=columns(dict(type="Offer",cost="42"))
    formats["block_library"]={"Offer kit":dict(field="story",data=json.dumps([pair]))}
    assert preview_list().status_code==200
    formats["block_library"]["Offer kit"]["field"]="badge"
    assert preview_list().status_code==422
    formats["block_library"]["Offer kit"]["field"]="story"
    assert "<section>:42</section>" in blocks(columns(pair)).text
    assert blocks(columns(columns(pair))).status_code==422
    assert blocks(columns(*[dict(type="paragraph",text="x")]*100)).status_code==422
    assert blocks(dict(type="Offer",cost="free")).status_code==422
    assert blocks(dict(type="Offer",extra="x")).status_code==422
    assert blocks(dict(type="raw",text="bad")).status_code==422
    assert blocks(dict(type="image",alt="",photo="/other")).status_code==422
    assert blocks(dict(type="heading",text="<title>"),dict(type="quote",text="[[Menu]]")).text=="<h2>&lt;title&gt;</h2><blockquote>[[Menu]]</blockquote>"
    formats["contexts"]={"3":{"name":"News","isolated":True}}
    assert root.post(url,json=formats).status_code==422
    formats["pages"][2]["domain"]="section.test"
    formats["crawlers"]={"1":dict(origin="https://main.test",robots="User-agent: *"),"3":dict(origin="https://section.test",robots="User-agent: *")}
    formats["pages"][1]["seo"]={"noindex":True}
    formats["settings"]["brand"]="Main"
    formats["templates"]["Base"]="Brand:[[++brand]]"
    formats["version"]=root.post(url,json=formats).json()
    branch={"Host":"section.test"}
    assert requests.get(BASE+"/",headers=branch).text=="Brand:"
    sitemap=requests.get(BASE+"/sitemap.xml",headers=branch).text
    assert "https://section.test/pines" in sitemap and "main.test" not in sitemap
    main_map=requests.get(BASE+"/sitemap.xml",headers={"Host":"main.test"}).text
    assert "https://main.test/" in main_map and "/about" not in main_map and "/pines" not in main_map
    assert requests.get(BASE+"/robots.txt",headers=branch).text.endswith("Sitemap: https://section.test/sitemap.xml\n")
    assert requests.get(BASE+"/sitemap.xml",headers={"Host":"spoof.test"}).status_code==404
    assert requests.get(BASE+"/").text=="Brand:Main"
    formats["context_settings"]={"3":{"brand":"Local"}}
    formats["version"]=root.post(url,json=formats).json()
    assert requests.get(BASE+"/pines",headers=branch).text=="Brand:Local"
    formats["pages"][3]["audience"]=["*"]
    formats["version"]=root.post(url,json=formats).json()
    assert "/pines" not in root.get(BASE+"/sitemap.xml",headers=branch).text
    formats["contexts"]["3"]["disabled"]=True
    formats["version"]=root.post(url,json=formats).json()
    assert requests.get(BASE+"/pines",headers=branch).status_code==404
    assert requests.get(BASE+"/").text=="Brand:Main"
    formats["templates"]["Base"]="[[Seo]]"
    seo=dict(title='Title <test>',description='A" [[*id]]',canonical="javascript:bad",noindex=True)
    formats["pages"][0]["seo"]=seo
    assert root.post(url,json=formats).status_code==422
    seo["canonical"]="https://example.test/"
    meta=root.post(BASE+"/admin/preview",json=dict(site=formats,id=1)).text
    assert "<title>Title &lt;test&gt;</title>" in meta and 'A&quot; [[*id]]' in meta
    assert 'content="noindex,follow"' in meta and 'rel="canonical"' in meta
    formats["pages"][0]["format"]="txt"
    assert root.post(url,json=formats).status_code==422
    formats["pages"][0]["format"]="default"
    formats["pages"][1]["format"]="json"
    formats["templates"]["Base"]='{"id":[[*id]]}'
    formats["version"]=root.post(url,json=formats).json()
    for _ in range(2):
        data=requests.get(BASE+"/about.json")
        assert data.headers["Content-Type"]=="application/json" and data.json()=={"id":2}
        assert data.headers["X-Content-Type-Options"]=="nosniff"
    assert requests.get(BASE+"/about").status_code==404
    custom=formats["pages"][1]
    custom.update(mime="text/html",suffix=".api")
    assert root.post(url,json=formats).status_code==422
    custom.update(mime="application/vnd.terra+json",suffix="../bad")
    assert root.post(url,json=formats).status_code==422
    custom["suffix"]=".api"
    formats["version"]=root.post(url,json=formats).json()
    for _ in range(2):
        data=requests.get(BASE+"/about.api")
        assert data.json()=={"id":2} and data.headers["Content-Type"]==custom["mime"]
        assert "sandbox" in data.headers["Content-Security-Policy"]
    del custom["mime"],custom["suffix"]
    formats["templates"]["Base"]="[[~2]]"
    formats["pages"][1]["format"]="xml"
    formats["version"]=root.post(url,json=formats).json()
    xml=requests.get(BASE+"/about.xml")
    assert xml.headers["Content-Type"].startswith("application/xml") and xml.text=="/about.xml"
    assert "sandbox" in xml.headers["Content-Security-Policy"]
    formats["pages"][1]["format"]="json"
    original["version"]=root.post(url,json=formats).json()
    assert requests.get(BASE+"/about.json").status_code==500
    migrated = json.loads(dest.read_text())
    assert migrated["variables"]["banner"]["binding"]=="inherit"
    migrated["version"] = original["version"]

    def save():
        result = root.post(url, json=migrated)
        assert result.ok, result.text
        migrated["version"] = result.json()

    save()
    assert requests.get(BASE + "/alias").text == "Other  /other"
    mirror=next(p for p in migrated["pages"] if p["slug"]=="alias")
    mirror["mirror_local"]=True
    mirror["fields"]["price"]="99"
    migrated["templates"]["Local"]="[[*pagetitle]] [[*price]] [[*url]] [[*content]]"
    mirror["template"]="Local"
    save()
    assert requests.get(BASE+"/alias").text.startswith("Alias 99 /alias")
    mirror["mirror_local"]=False
    save()
    assert requests.get(BASE+"/alias").text=="Other  /other"
    plain=requests.get(BASE+"/plain.txt")
    assert plain.text=="TEXT_MARKER" and plain.headers["Content-Type"].startswith("text/plain")
    stats = action(root,"dashboard")
    again = requests.get(BASE+"/alias")
    assert again.text=="Other  /other" and "no-store" in again.headers["Cache-Control"]
    assert action(root,"dashboard")["hits"]==stats["hits"]+1
    assert requests.get(BASE+"/alias",headers={"Host":"another.test"}).ok
    assert action(root,"dashboard")["hits"]==stats["hits"]+1
    migrated["redirects"] = {"/admin/foo":dict(status=301,target=1)}
    assert root.post(url,json=migrated).status_code == 422
    migrated["redirects"] = {"/old.html":dict(status=301,target=5),"/other":dict(status=302,target=1)}
    migrated["error_pages"] = {"404":1}
    save()
    assert requests.get(BASE + "/other",allow_redirects=False).status_code == 200
    missing = requests.get(BASE + "/nothing")
    assert missing.status_code == 404 and "Start 19" in missing.text
    moved = requests.get(BASE + "/old.html", allow_redirects=False)
    assert moved.status_code == 301 and moved.headers["Location"] == "/other"
    elements = folder / "storage/elements"
    (elements / "layout.html").write_text("From file: [[$Header]] [[Code]]")
    (elements / "header.html").write_text("One")
    (elements / "code.rhai").write_text('"script"')
    migrated["snippets"] = {"Code":'"inactive"'}
    migrated["element_files"] = {"templates:Original":"../layout.html"}
    assert root.post(url,json=migrated).status_code == 422
    migrated["element_files"] = {"templates:Original":"missing.html"}
    assert root.post(url,json=migrated).status_code == 422
    migrated["element_files"] = {"templates:Original":"layout.html","chunks:Header":"header.html","snippets:Code":"code.rhai"}
    save()
    assert requests.get(BASE + "/alias").text == "From file: One script"
    endpoint=BASE+"/admin/element"
    read=dict(action="read",reference="chunks:Header")
    assert root.post(endpoint,json=dict(action="read",reference="../header.html")).status_code==404
    staff=login(action(root,"create",name="filetest",role="editor")["key"])
    assert staff.post(endpoint,json=read).status_code==403
    assert staff.post(endpoint,json=read|dict(action="history")).status_code==403
    action(root,"revoke",name="filetest")
    write=root.post(endpoint,json=read).json() | dict(action="write",reference="chunks:Header",source="Saved")
    assert root.post(endpoint,json=write).ok
    assert (elements/"header.html").read_text()=="Saved"
    file_history=root.post(endpoint,json=read|dict(action="history")).json()
    archive=read|dict(action="revision",id=file_history[0][0])
    assert root.post(endpoint,json=archive).json()["source"]=="One"
    assert root.post(endpoint,json=archive|dict(reference="snippets:Code")).status_code==404
    assert requests.get(BASE+"/alias").text=="From file: Saved script"
    assert root.post(endpoint,json=write).status_code==409
    script=root.post(endpoint,json=dict(action="read",reference="snippets:Code")).json()
    assert root.post(endpoint,json=script | dict(action="write",reference="snippets:Code",source="let =")).status_code==422
    (elements / "header.html").write_text("Two")
    assert requests.get(BASE + "/alias").text == "From file: Two script"
    assert requests.get(BASE + "/files/local/header.html").status_code == 404
    migrated["element_files"] = {}
    save()
    assert root.post(endpoint,json=archive).status_code==404
    for path, target in [("/link", "/other"), ("/outside", "https://example.org/docs")]:
        result = requests.get(BASE + path, allow_redirects=False)
        assert result.status_code == 302 and result.headers["Location"] == target
    link=next(p for p in migrated["pages"] if p["slug"]=="link")
    link["redirect_status"]=303
    assert root.post(url,json=migrated).status_code==422
    for status in (301,307,308,302):
        link["redirect_status"]=status
        save()
        res=requests.get(BASE+"/link",allow_redirects=False)
        assert res.status_code==status and res.headers["Location"]=="/other"
    assert requests.get(BASE + "/file").status_code == 404
    assert requests.get(BASE + "/file?private=not-for-log").status_code == 404
    diag = BASE + "/admin/diagnostics"
    entries = root.post(diag,json={"action":"list"}).json()
    assert "not-for-log" not in str(entries)
    event = next(e for e in entries if e["area"] == "render" and e["page"] == 4)
    assert event["hits"] == 2 and event["page"] == 4
    resolve = dict(action="resolve",id=event["id"],hits=2)
    assert root.post(diag,json=resolve | {"hits":1}).status_code == 409
    assert root.post(diag,json=resolve).ok
    file = folder / "storage/public/article.md"
    file.write_text("**First**")
    assert "<strong>First</strong>" in requests.get(BASE + "/file").text
    file.write_text("Second")
    assert "Second" in requests.get(BASE + "/file").text
    source_page = next(p for p in migrated["pages"] if p["slug"] == "other")
    source_page.update(title="Updated", slug="changed")
    save()
    assert requests.get(BASE + "/alias").text == "Updated  /changed"
    assert requests.get(BASE + "/old.html",allow_redirects=False).headers["Location"] == "/changed"
    assert requests.get(BASE + "/link", allow_redirects=False).headers["Location"] == "/changed"
    source_page["published"] = False
    save()
    for path in ["/alias", "/link","/old.html"]:
        assert requests.get(BASE + path, allow_redirects=False).status_code == 404
    original["version"] = migrated["version"]
    assert root.post(url, json=original).ok


def extras(root, editor):
    url = BASE + "/admin/site"
    snapshot = root.get(url).json()
    snapshot["groups"] = {"news": [3]}
    snapshot["policies"] = {"writer": {"groups": ["news"], "grants": ["edit", "publish"]}}
    snapshot["categories"] = {"templates:Base": "Layout"}
    snapshot["category_parents"] = {"Layout":"Design", "Design":"Layout"}
    assert root.post(url, json=snapshot).status_code == 422
    snapshot["category_parents"]["Design"] = ""
    snapshot["category_access"] = {"Design":{"writer":"edit", "editor":"deny"}, "Layout":{"writer":"read"}}
    snapshot["chunks"]["Delegated"] = "old"
    snapshot["categories"]["chunks:Delegated"] = "Design"
    snapshot["dashboards"]={"writer":["users"]}
    assert root.post(url,json=snapshot).status_code==422
    snapshot["dashboards"]={"writer":["content"]}
    snapshot["settings"]["PrivateSource"] = "masked"
    snapshot["categories"]["settings:PrivateSource"] = "Design"
    snapshot["policies"]["writer"].update(contexts=[3],grants=["edit","publish","read_all"])
    assert root.post(url,json=snapshot).status_code==422
    snapshot["pages"][2]["domain"] = "news.test"
    snapshot["pages"][3]["slug"] = "pines"
    assert root.post(url, json=snapshot).ok
    assert requests.get(BASE + "/pines", headers={"Host": "news.test"}).ok
    assert requests.get(BASE + "/pines", headers={"Host": "other.test"}).status_code == 404
    writer = login(action(root, "create", name="custom", role="writer")["key"])
    site = writer.get(url).json()
    assert site["pages"][0]["restricted"] and site["pages"][0]["content"] == ""
    stats=action(writer,"dashboard")
    assert set(stats)=={"widgets","content","version","now"}
    assert "schedule" not in stats["content"]
    assert stats["content"]["total"]==sum(not p.get("restricted") for p in site["pages"])
    assert writer.post(url,json=site | {"dashboards":{}}).status_code==403
    api = BASE+"/admin/v1/pages"
    assert writer.get(api+"/1").status_code == 404
    assert writer.get(api+"/4").ok
    tree=BASE+"/admin/v1/tree"
    top=writer.get(tree).json()["pages"]
    assert [r["id"] for r in top]==[3] and top[0]["children"]
    assert writer.get(tree,params={"q":"#1"}).json()["pages"]==[]
    assert writer.get(tree,params={"parent":3}).json()["pages"][0]["id"]==4
    assert writer.get(tree,params={"version":0}).status_code==409
    assert writer.post(api,json=dict(action="batch",version=site["version"],ids=[4],parent=1,command="move")).status_code==403
    assert all(p["id"] != 1 for p in writer.get(api).json()["pages"])
    assert writer.post(api,json=dict(action="batch",version=site["version"],ids=[1],command="trash")).status_code == 403
    assert site["pages"][3]["content"]
    assert site["categories"]["templates:Base"] == "Layout"
    assert site["category_parents"]["Layout"] == "Design"
    assert writer.post(url, json=site | {"category_parents":{}}).status_code == 403
    masked = editor.get(url).json()
    assert masked["templates"]["Base"] == masked["settings"]["PrivateSource"] == ""
    assert editor.post(BASE + "/admin/preview", json=dict(site=masked, id=1)).ok
    assert editor.post(url, json=masked).ok
    assert root.get(url).json()["settings"]["PrivateSource"] == "masked"
    masked = editor.get(url).json()
    masked["templates"]["Base"] = "forged"
    assert editor.post(url, json=masked).status_code == 403
    assert editor.post(BASE + "/admin/preview", json=dict(site=masked, id=1)).status_code == 403
    site = writer.get(url).json()
    assert site["element_access"]["templates:Base"] == "read"
    assert site["element_access"]["chunks:Delegated"] == "edit"
    assert writer.post(url, json=site | {"category_access":{}}).status_code == 403
    for kind, name in [("templates","Base"),("settings","PrivateSource"),("chunks","new")]:
        assert writer.post(url, json=site | {kind:site[kind] | {name:"no"}}).status_code == 403
    site["chunks"]["Delegated"] = "new source"
    assert writer.post(url, json=site).ok
    assert root.get(url).json()["chunks"]["Delegated"] == "new source"
    site = writer.get(url).json()
    res = writer.post(BASE + "/admin/resources", json=dict(version=site["version"], action="batch",
                                                          command="unpublish", ids=[2, 4]))
    assert res.status_code == 403
    assert root.get(url).json()["version"] == site["version"]
    site["pages"][3]["title"] = "Allowed"
    assert writer.post(url, json=site).ok
    assert root.get(url).json()["pages"][0]["content"] == snapshot["pages"][0]["content"]
    site = writer.get(url).json()
    site["pages"][1]["title"] = "Denied"
    assert writer.post(url, json=site).status_code == 403
    files = BASE + "/admin/files"

    def local(op, path, **args):
        return root.post(files, json=dict(source="local", path=path, action=op, **args))

    assert local("mkdir", "manuals").ok
    assert local("upload", "manuals/read.txt", data="b2s=").ok
    assert local("list", "manuals").json()["items"][0]["name"] == "read.txt"
    assert local("move", "manuals/read.txt", dest="read.txt").ok
    assert requests.get(BASE + "/files/local/read.txt").content == b"ok"
    assert not local("list", "../").ok
    assert local("delete", "read.txt").ok
    assert requests.get(BASE + "/files/external/test.txt").content == b"mount"
    press = dict(source="press",path="report.txt",action="upload",data="b2s=")
    assert editor.post(files,json=press).ok
    assert requests.get(BASE + "/files/press/report.txt").content == b"ok"
    assert requests.get(BASE + "/files/local/report.txt").status_code == 404
    assert writer.post(files,json=dict(source="press",path="",action="list")).ok
    assert writer.post(files,json=press | {"action":"delete"}).status_code == 403
    assert editor.post(files,json=press | {"source":"archive"}).status_code == 403
    assert editor.post(files,json=press | {"source":"local"}).status_code == 403
    assert editor.post(files,json=press | {"path":"../archive/new.txt"}).status_code == 400
    assert editor.post(files,json=press | {"action":"delete"}).ok
    assert not root.post(files, json=dict(source="external", path="test.txt", action="delete")).ok
    packages = BASE + "/admin/packages"
    assert editor.post(packages, json={"action": "list"}).status_code == 403
    if os.getenv("TERRA_TEST_WASM"):
        pkg = json.loads((ROOT / "target/packages/stamp.json").read_text())
        def package(op, **args):
            res = root.post(packages, json=dict(action=op, **args))
            assert res.ok, (op, res.text)
            return res.json()
        bundle=dict(templates={"StampView":"[[$StampBox]]"},chunks={"StampBox":"[[++stampLabel]]"},settings={"stampLabel":"Ready"})
        package("install", package=pkg|{"bundle":bundle})
        provision=packages+"/provision"
        plan=dict(name="Stamp",version=root.get(url).json()["version"])
        assert editor.post(provision,json=plan).status_code==403
        review=root.post(provision,json=plan).json()
        assert review["bundle"]==bundle
        assert root.post(provision,json=plan|{"approval":"bad"}).status_code==409
        plan["approval"]=review["approval"]
        plan["version"]=root.post(provision,json=plan).json()
        assert root.get(url).json()["settings"]["stampLabel"]=="Ready"
        assert root.post(provision,json=plan).status_code==409
        assert not package("list")[0]["enabled"]
        assert not action(root,"dashboard")["extensions"]
        package("enable", name="Stamp", enabled=True)
        assert requests.get(BASE + "/about").text.endswith("<!-- Stamp -->")
        package("install",package=pkg|dict(name="Observer",events=["after_commit"],form={}))
        package("enable",name="Observer",enabled=True)
        change=root.get(url).json()
        change["settings"]["notification"]="yes"
        committed=root.post(url,json=change).json()
        assert root.post(url,json=change).status_code==409
        for _ in range(50):
            deliveries=root.post(BASE+"/admin/audit",json=dict(category="delivery",text="Observer")).json()["events"]
            if deliveries:
                break
            time.sleep(.1)
        assert [(d["action"],d["version"]) for d in deliveries]==[("delivery.done",committed)]
        queue=BASE+"/admin/deliveries"
        assert editor.post(queue,json=dict(action="list")).status_code==403
        empty=root.get(url).json()
        v=root.post(url,json=empty).json()
        for _ in range(90):
            notices=root.post(queue,json=dict(action="list")).json()
            if notices and notices[0]["state"]=="failed":
                break
            time.sleep(.1)
        assert notices[0]["version"]==v and notices[0]["attempts"]==3 and notices[0]["state"]=="failed", notices
        assert root.post(queue,json=dict(action="retry",id=notices[0]["id"])).ok
        assert root.post(queue,json=dict(action="discard",id=notices[0]["id"])).status_code==409
        package("remove",name="Observer")
        tv_site=root.get(url).json()
        tv_site["variables"]["stock_code"]=dict(kind="custom",options=["text","Stamp"],fallback="",template="")
        tv_site["pages"][0]["fields"]["stock_code"]="bad"
        assert root.post(url,json=tv_site).status_code==422
        tv_site["pages"][0]["fields"]["stock_code"]="SKU-123"
        tv_site["version"]=root.post(url,json=tv_site).json()
        tv_site["variables"]["stock_code"]["options"][1]="Missing"
        assert root.post(url,json=tv_site).status_code==422
        del tv_site["variables"]["stock_code"]
        del tv_site["pages"][0]["fields"]["stock_code"]
        assert root.post(url,json=tv_site).ok
        model_site=root.get(url).json()
        model_site["models"]["Stamped"]=dict(label="Stamp",template="Base",required=[],handler="Stamp")
        home=next(p for p in model_site["pages"] if p["id"]==1)
        home.update(model="Stamped",template="Base")
        model_site["templates"]["Base"]="[[*content]]"
        check_model=lambda: root.post(BASE+"/admin/preview",json=dict(site=model_site,id=1))
        assert "<strong>Stamp document</strong>" in check_model().text
        model_site["models"]["Stamped"]["handler"]="Unknown"
        assert check_model().status_code==422
        for hook,fields in [("move_resource",dict(slug="move-event")),("schedule",dict(start=123)),("update",dict(title="Veto edit"))]:
            package("install",package=pkg|dict(name="Freeze",form={},events=[hook]))
            package("enable",name="Freeze",enabled=True)
            original=root.get(url).json()
            proposed=json.loads(json.dumps(original))
            next(p for p in proposed["pages"] if p["id"]==2).update(fields)
            rejected=root.post(url,json=proposed)
            assert rejected.status_code==422 and "расширением" in rejected.text, rejected.text[:150]
            assert root.get(url).json()==original
            package("remove",name="Freeze")
        assert action(root,"suggestions",title="Test",content="draft")[0]["items"][0]["value"]=="Example from Stamp"
        assert editor.post(BASE+"/admin/action",json=dict(action="suggestions",title="X",content="Y")).status_code==403
        assert root.post(BASE+"/admin/action",json=dict(action="suggestions",title="X"*4097,content="Y")).status_code==422
        assert action(root,"sections")==["Stamp"]
        assert editor.get(BASE+"/admin?sections").status_code==403
        standalone=root.get(BASE+"/admin?sections")
        assert "function renderSection" in standalone.text and "/admin/site" not in standalone.text
        assert "__TOKEN__" not in standalone.text and "no-store" in standalone.headers["Cache-Control"]
        assert editor.post(BASE+"/admin/action",json=dict(action="sections")).status_code==403
        assert action(root,"section",name="Stamp",query="")["rows"][0]==["render","<!-- Stamp -->"]
        assert root.post(BASE+"/admin/action",json=dict(action="section",name="Stamp",query="A"*257)).status_code==422
        report=action(root,"section",name="Stamp",query="",values={"hook":"snippet"})
        assert report["rows"]==[["snippet","Hello from Stamp"]] and report["form"]["hook"]["required"]
        persist=dict(action="section",name="Stamp",query="",values={"hook":"snippet"},commit=report["token"])
        assert root.post(BASE+"/admin/action",json=persist).ok
        assert root.post(BASE+"/admin/action",json=persist).status_code==422
        assert action(root,"section",name="Stamp",query="")["rows"]==[["snippet"]]
        for values in [{},{"other":"bad"},{"hook":"unknown"}]:
            assert root.post(BASE+"/admin/action",json=dict(action="section",name="Stamp",query="",values=values)).status_code==422
        cards=action(root,"dashboard")["extensions"]
        assert cards[0]["name"]=="Stamp" and cards[0]["lines"][0]=="Stamp is enabled."
        assert "extensions" not in action(writer,"dashboard")
        site = root.get(url).json()
        site["templates"]["Base"] = "[[@Stamp:upper]]"
        res = root.post(BASE + "/admin/preview", json=dict(site=site, id=1))
        assert res.text == "HELLO FROM STAMPHOOK<!-- Stamp -->", res.text[-100:]
        available = package("catalog")
        assert available[0]["signed"] == bool(os.getenv("TERRA_TEST_REMOTE"))
        assert len(available)==4 and "wasm" not in available[0]
        if os.getenv("TERRA_TEST_REMOTE"):
            assert {p["repository"] for p in available}=={"core","addons"}
        stamp=next(p for p in available if p["name"]=="Stamp")
        assert stamp["newer"]
        assert root.post(packages,json=dict(action="select",digest="stale")).status_code == 422
        package("select", digest=stamp["digest"])
        updated = package("list")[0]
        assert updated["version"] == "1.1.0" and updated["previous"] == "1.0.0" and not updated["enabled"]
        package("rollback",name="Stamp")
        assert package("list")[0]["version"] == "1.0.0"
        dependent = pkg | dict(name="Dependent",requires={"Stamp":"^1.0"},events=["snippet"],form={})
        package("install", package=dependent)
        assert root.post(packages,json=dict(action="enable",name="Dependent",enabled=True)).status_code == 422
        package("enable", name="Stamp", enabled=True)
        package("enable", name="Dependent", enabled=True)
        for op in [dict(action="remove",name="Stamp"),dict(action="rollback",name="Stamp"),
                   dict(action="enable",name="Stamp",enabled=False)]:
            assert root.post(packages,json=op).status_code == 422
        assert all(p["enabled"] for p in package("list"))
        assert requests.get(BASE + "/about").text.endswith("<!-- Stamp -->")
        package("remove",name="Dependent")
        package("remove", name="Stamp")
        assert package("list") == []
        package("install",package=pkg)
        package("install",package=dependent|dict(name="Bridge",version="0.9.0"))
        for name in ("Stamp","Bridge"):
            package("enable", name=name, enabled=True)
        pair=[stamp["digest"],next(p["digest"] for p in available if p["name"]=="Bridge" and p["version"]=="1.0.0")]
        invalid=next(p["digest"] for p in available if p["name"]=="Bridge" and p["version"]=="1.2.0")
        assert root.post(packages,json=dict(action="upgrade",digests=[pair[0],invalid])).status_code==422
        review=package("upgrade",digests=pair)
        assert [p["version"] for p in package("list")]==["0.9.0","1.0.0"]
        assert root.post(packages,json=dict(action="upgrade",digests=pair,approval="stale")).status_code==422
        package("upgrade",digests=pair,approval=review["approval"])
        assert [p["version"] for p in package("list") if p["enabled"]]==["1.0.0","1.1.0"]
        names=["Stamp","Bridge"]
        undo=package("rollback_group",names=names)
        assert [p["to"] for p in undo["plan"]]==["1.0.0","0.9.0"]
        assert root.post(packages,json=dict(action="rollback_group",names=names,approval=review["approval"])).status_code==422
        assert root.post(packages,json=dict(action="rollback_group",names=["Bridge","Bridge"])).status_code==422
        package("rollback_group",names=names,approval=undo["approval"])
        assert [p["version"] for p in package("list") if p["enabled"]]==["0.9.0","1.0.0"]
        assert root.post(packages,json=dict(action="rollback_group",names=names,approval=undo["approval"])).status_code==422
        for name in ("Bridge","Stamp"):
            package("remove",name=name)
        bundle=next(p for p in available if p["name"]=="Bundle")
        plan=package("resolve",digest=bundle["digest"])
        assert [p["name"] for p in plan["plan"]]==["Stamp","Bridge","Bundle"]
        assert plan["plan"][1]["version"]=="1.0.0"
        assert root.post(packages,json=dict(action="resolve",digest=bundle["digest"],approval="stale")).status_code==422
        assert package("list")==[]
        package("resolve",digest=bundle["digest"],approval=plan["approval"])
        assert len(package("list"))==3 and not any(p["enabled"] for p in package("list"))
        for name in ("Stamp","Bridge","Bundle"):
            package("enable",name=name,enabled=True)
        for name in ("Bundle","Bridge","Stamp"):
            package("remove",name=name)


def resource_writes(root, editor, viewer):
    url = BASE + "/admin/resources"
    snapshot = BASE + "/admin/site"
    original = root.get(snapshot).json()
    base = original["version"]

    def change(client, version, status=200, **values):
        res = client.post(url, json=dict(version=version, **values), timeout=5)
        assert res.status_code == status, (res.status_code, res.text[:200])
        if status == 200:
            return res.json()

    first = dict(original["pages"][1], title="Editorial A")
    second = dict(original["pages"][2], title="Editorial B")
    change(viewer, base, 403, action="save", page=first)
    a = change(editor, base, action="save", page=first)
    assert a["pages"][2] == original["pages"][2]
    change(editor, base, 409, action="save", page=second)
    both = change(root, base, action="save", page=second, allow_rebase=True)
    assert both["pages"][1]["title"] == "Editorial A"
    assert both["pages"][2]["title"] == "Editorial B"
    assert editor.post(BASE + "/admin/action", json=dict(action="page_history", id=2)).status_code == 403
    versions = action(root, "page_history", id=2)
    assert versions[0]["version"] == a["version"] and versions[0]["author"] == "writer"
    prior = action(root, "page_revision", id=2, version=versions[1]["version"])
    assert prior["title"] == original["pages"][1]["title"]
    both = change(root, both["version"], action="save", page=prior)
    assert both["pages"][2]["title"] == "Editorial B"
    change(editor, base, 409, action="save", page=second, allow_rebase=True)
    v = both["version"]
    change(editor, v, 422, action="batch", command="move", ids=[2, 3], parent=4)
    change(viewer, v, 403, action="batch", command="trash", ids=[2, 3])
    assert root.get(snapshot).json() == both
    trashed = change(root, v, action="batch", command="trash", ids=[2, 3])
    assert all(p["deleted"] for p in trashed["pages"] if p["id"] in [2, 3, 4])
    change(editor, v, 409, action="batch", command="restore", ids=[2, 3])
    restored = change(editor, v+1, action="batch", command="restore", ids=[2, 3])
    assert restored["pages"] == both["pages"]
    hidden = change(editor, v+2, action="batch", command="unpublish", ids=[2, 3])
    assert not any(p["published"] for p in hidden["pages"] if p["id"] in [2, 3])
    assert requests.get(BASE + "/routes/pines").status_code == 404
    shown = change(root, v+3, action="batch", command="publish", ids=[2, 3])
    assert requests.get(BASE + "/routes/pines").ok
    extra = dict(first, id=6, slug="new", title="New")
    created = change(editor, shown["version"], action="save", page=extra)
    assert created["pages"][-1] == extra
    v = created["version"]
    change(editor, v, 422, action="place", id=3, target=4, position="inside")
    change(viewer, v, 403, action="place", id=3, target=2, position="after")
    placed = change(editor, v, action="place", id=3, target=2, position="inside")
    assert requests.get(BASE + "/about/routes/pines").ok
    change(editor, v, 409, action="place", id=3, target=2, position="before")
    ordered = change(root, placed["version"], action="place", id=3, target=2, position="before")
    assert [p["id"] for p in ordered["pages"] if p["parent"] == 1][:2] == [3,2]
    original["version"] = ordered["version"]
    assert root.post(snapshot, json=original).ok
    # Exercise both former snapshot limits, then return to the original site.
    large = root.get(snapshot).json()
    large["pages"].extend(dict(first, id=i, slug=f"article-{i}", content="x"*4100)
                          for i in range(10, 515))
    saved = root.post(snapshot, json=large, timeout=30)
    assert saved.ok, saved.text[:200]
    assert len(root.get(snapshot).json()["pages"]) > 500
    original["version"] = saved.json()
    assert root.post(snapshot, json=original).ok


def registration(root, editor):
    admin = BASE + "/admin/registration"
    submit = BASE + "/account/register"
    assert editor.post(admin, json={"action": "list"}).status_code == 403
    client = requests.Session()
    def account():
        text = client.get(BASE + "/account").text
        client.headers.update({"X-CSRF-TOKEN": re.search(r'"X-CSRF-TOKEN": "([^"]+)"', text)[1]})
        return text
    def configure(enabled):
        assert root.post(admin, json=dict(action="configure", enabled=enabled)).ok
    name = "Клиент"
    assert 'id="signup"' not in account()
    assert client.post(submit, json=dict(name=name)).status_code == 403
    configure(True)
    assert 'id="signup"' in account()
    assert client.post(submit, json=dict(name=name, groups=["team"])).status_code == 422
    assert client.post(submit, json=dict(name="a")).status_code == 400
    res = client.post(submit, json=dict(name=name))
    assert res.status_code == 201 and "no-store" in res.headers["Cache-Control"]
    creds = dict(name=name, password=res.json()["key"])
    assert client.post(submit, json=dict(name="another")).status_code == 429
    assert client.post(BASE + "/account/login", json=creds).status_code == 401
    configure(False)
    pending = root.post(admin, json=dict(action="list")).json()
    assert len(pending["items"]) == 1 and creds["password"] not in str(pending)
    item = pending["items"][0]["id"]
    assert root.post(admin, json=dict(action="approve", id=item, groups=["*"])).status_code == 400
    assert root.post(admin, json=dict(action="approve", id=item, groups=["team"])).ok
    assert root.post(admin, json=dict(action="reject", id=item)).status_code == 409
    assert client.post(BASE + "/account/login", json=creds).status_code == 204
    assert name in account()
    assert client.get(BASE + "/admin/site").status_code == 401
    assert root.post(BASE + "/admin/visitors", json=dict(action="revoke", name=name)).ok


def team_access(root, editor):
    url = BASE + "/admin/site"
    manage = BASE + "/admin/visitors"
    assert editor.post(manage, json={"action": "list"}).status_code == 403
    original = root.get(url).json()
    site = root.get(url).json()
    site["settings"]["brand"] = "Default"
    site["context_settings"] = {"3":{"brand":"Section"}}
    site["dictionaries"] = {"ru":{"hello":"Привет {id}","fallback":"<test>"},"en":{"hello":"Hello {id}"}}
    site["pages"][2]["lang"] = "en-GB"
    site["templates"]["Base"] += "Brand:[[++brand]] [[%hello? &id=`[[*id]]`]] [[%fallback]]"
    site["variables"]["byline"] = dict(template="Base", kind="text", fallback="", options=[])
    site["forms"]["editor:Base"] = dict(hidden=["menu", "published"], required=["byline"],
                                        labels={"title": "Headline"}, defaults={"byline": "Staff"})
    form = site["forms"]["editor:Base"]
    form["layout"] = {"missing":{"tab":"Details"}}
    assert root.post(url,json=site).status_code == 422
    form["layout"] = {"byline":dict(tab="Details",label="Author",order=2)}
    site["redirects"] = {"/members":dict(status=307,target=4)}
    site["error_pages"] = {"403":1}
    site["pages"][2]["audience"] = ["team"]
    site["pages"][3]["audience"] = ["premium"]
    site["pages"][1]["resource"] = {"type": "symlink", "target": "4"}
    site["pages"][4].update(published=True, resource={"type": "weblink", "target": "3"})
    site["templates"]["Base"] += "URL:[[~3]] TV:[[*related]] CHOICE:[[*topics]]"
    site["templates"]["Base"] += "[[Each? &field=`topics` &tpl=`Topic`]]"
    site["chunks"]["Topic"] = "[[If? &value=`[[+value]]` &is=`A` &then=`Selected` &else=`Simple`]]"
    site["chunks"]["Selected"] = "[[$Simple? &value=`[[+value:lower]]`]]"
    site["chunks"]["Simple"] = "topic:[[!+value]];"
    site["variables"]["photos"] = dict(template="", kind="gallery", fallback="", options=[])
    site["chunks"]["Photo"] = '<img src="[[+thumb]]" alt="[[+alt]]">'
    site["templates"]["Base"] += "[[Comments]]"
    site["templates"]["Base"] += "[[Rows? &field=`photos` &tpl=`Photo`]]"
    site["pages"][0]["fields"]["photos"] = json.dumps([{"photo":"https://example.org"}])
    assert root.post(url, json=site).status_code == 422
    site["pages"][0]["fields"]["photos"] = json.dumps([{"photo":"/media/42","alt":"<Photo>"}])
    site["variables"]["cards"] = dict(template="", kind="repeater", fallback="", options=["title","price:number"])
    site["chunks"]["Card"] = "<b>[[+idx]]:[[+title]]:[[+price]]</b>"
    site["templates"]["Base"] += "[[Rows? &field=`cards` &tpl=`Card`]]"
    site["pages"][0]["fields"]["cards"] = json.dumps([{"price":"invalid"}])
    assert root.post(url, json=site).status_code == 422
    site["pages"][0]["fields"]["cards"] = json.dumps([{"title":"<red>", "price":"1"},{"title":"Blue","price":"2"}])
    site["templates"]["Base"]+="SORT:[[Rows? &field=`cards` &tpl=`Card` &sort=`price` &numeric=`1` &order=`desc` &limit=`1`]]|FILTER:[[Rows? &field=`cards` &tpl=`Card` &where=`price` &equals=`1`]]|"
    assert "SORT:<b>2:Blue:2</b>|FILTER:<b>1:&lt;red&gt;:1</b>|" in root.post(BASE+"/admin/preview",json=dict(site=site,id=1)).text
    for name, kind, value in [("related","resource","3"), ("topics","multiselect","A|B"),
                             ("swatch","color","#abcdef"), ("day","date","2024-02-29"),
                             ("hour","time","09:30"), ("featured","checkbox","1"), ("pick","radio","A")]:
        site["variables"][name] = dict(template="", kind=kind, fallback=value, options=["A","B"])
    for name, invalid in [("related","/bad"),("topics","A|A"),("pick","C"),("featured","yes"),
                          ("swatch","#aaa"),("day","2023-02-29"),("hour","99:00")]:
        site["pages"][0]["fields"][name] = invalid
        assert root.post(url, json=site).status_code == 422
        del site["pages"][0]["fields"][name]
    res = root.post(url, json=site)
    assert res.ok, res.text
    version = res.json()
    protected = BASE + "/routes/pines"
    assert root.get(protected).status_code == 401
    assert root.get(BASE + "/members",allow_redirects=False).status_code == 404
    assert requests.get(BASE + "/notes", allow_redirects=False).status_code == 401
    assert requests.get(BASE + "/about").status_code == 401
    homepage = requests.get(BASE + "/").text
    assert "Brand:Default" in homepage and "Привет 1 &lt;test&gt;" in homepage
    masked = editor.get(url).json()
    assert masked["context_settings"] == {}
    assert editor.post(url,json=masked | {"context_settings":{"1":{"brand":"forged"}}}).status_code == 403
    # Body copy may contain a manually authored sign-in link. Generated navigation must not.
    assert "topic:a;topic:B;" in homepage
    assert '<img src="/media/42/thumb" alt="&lt;Photo&gt;">' in homepage
    assert "<b>1:&lt;red&gt;:1</b><b>2:Blue:2</b>" in homepage
    assert "TV:/routes" not in homepage and "CHOICE:A|B" in homepage
    nav = homepage.split("<nav>", 1)[1].split("</nav>", 1)[0]
    assert 'href="/routes"' not in nav and 'URL:/routes' not in homepage

    def visitor(op, **args):
        reply = root.post(manage, json=dict(action=op, **args))
        assert reply.ok, reply.text
        return reply.json()

    password = visitor("create", name="subscriber", groups=["team"])["key"]
    assert password not in json.dumps(visitor("list"))
    client = requests.Session()
    def account():
        text = client.get(BASE + "/account").text
        client.headers.update({"X-CSRF-TOKEN": re.search(r'"X-CSRF-TOKEN": "([^"]+)"', text)[1]})
        return text
    def sign_in():
        account()
        assert client.post(BASE + "/account/login", json=dict(name="subscriber", password=password)).status_code == 204
        assert "subscriber" in account()

    downloads = BASE + "/admin/downloads"
    assert editor.post(downloads, json={"action": "list"}).status_code == 403
    upload = dict(action="upload", name="Отчёт.pdf", data="AAEC/w==", groups=["premium"])
    for bad in (dict(groups=[]), dict(groups=["*"]), dict(name="../test.txt")):
        assert root.post(downloads, json=upload | bad).status_code == 400
    item = root.post(downloads, json=upload).json()["id"]
    link = BASE + "/account/download/" + item
    assert requests.get(link).status_code == root.get(link).status_code == 404
    assert upload["data"] not in root.post(downloads, json={"action":"list"}).text
    sign_in()
    assert client.get(link).status_code == 404
    assert client.get(url).status_code == 401
    assert client.get(BASE + "/routes").ok
    assert client.get(protected).status_code == 403
    post_comment=BASE+"/account/comment"
    msg=dict(page=4,body="<comment>[[Menu]]")
    assert client.post(post_comment,data=msg).status_code==404
    assert client.get(BASE + "/about").status_code == 403
    assert "Brand:Default" in client.get(BASE + "/about").text
    assert 'URL:/routes' in client.get(BASE + "/").text
    assert 'TV:/routes' in client.get(BASE + "/").text
    visitor("assign", name="subscriber", groups=["premium", "team"])
    file = client.get(link)
    assert file.ok and file.content == bytes([0,1,2,255])
    assert "no-store" in file.headers["Cache-Control"]
    assert file.headers["Content-Disposition"].startswith("attachment; filename*=UTF-8")
    assert root.post(downloads, json=dict(action="assign", id=item, groups=["team"])).ok
    assert client.get(BASE + "/members",allow_redirects=False).status_code == 307
    allowed = client.get(protected)
    assert allowed.ok and "no-store" in allowed.headers["Cache-Control"]
    assert client.post(post_comment,data=msg).status_code==202
    moderation=BASE+"/admin/comments"
    pending=dict(action="list",offset=0,public=False)
    assert editor.post(moderation,json=pending).status_code==403
    entry=root.post(moderation,json=pending).json()[0]
    assert entry["author"]=="subscriber" and "&lt;comment&gt;" not in client.get(protected).text
    assert root.post(moderation,json=dict(action="approve",id=entry["id"])).ok
    assert "&lt;comment&gt;[[Menu]]" in client.get(protected).text
    assert root.post(moderation,json=dict(action="delete",id=entry["id"])).ok
    assert "&lt;comment&gt;" not in client.get(protected).text
    assert "Brand:Section" in allowed.text and "Hello 4 &lt;test&gt;" in allowed.text
    assert "Brand:Default" in client.get(BASE + "/about").text
    assert client.get(BASE + "/about").ok
    assert requests.get(protected).status_code == 401
    assert 'URL:/routes' not in requests.get(BASE + "/").text
    visitor("assign", name="subscriber", groups=["premium"])
    assert client.get(link).status_code == 404
    assert root.post(downloads, json=dict(action="assign", id=item, groups=["premium"])).ok
    assert client.get(link).ok
    assert client.get(protected).status_code == 403
    assert client.post(BASE + "/account/logout", json={}).status_code == 204
    assert client.get(protected).status_code == 401
    sign_in()
    assert client.get(link).ok
    sessions = BASE + "/admin/sessions"
    rows = root.post(sessions, json={"action":"list"}).json()
    active = [r for r in rows if r["kind"] == "visitor" and r["name"] == "subscriber"]
    assert len(active) == 1
    assert root.post(sessions, json=dict(action="revoke", id=active[0]["id"])).ok
    assert client.get(link).status_code == 404
    sign_in()
    rotate = BASE + "/account/password"
    assert client.post(rotate, json={"password":"wrong"}).status_code == 409
    new = client.post(rotate, json={"password":password})
    assert new.ok and "no-store" in new.headers["Cache-Control"]
    assert client.get(link).status_code == 404
    assert client.post(BASE + "/account/login", json=dict(name="subscriber", password=password)).status_code == 401
    password = new.json()["key"]
    sign_in()
    password = root.post(BASE + "/admin/reset", json=dict(kind="visitor", name="subscriber")).json()["key"]
    assert client.get(link).status_code == 404
    sign_in()
    assert client.get(link).ok
    visitor("revoke", name="subscriber")
    assert client.get(link).status_code == 404
    assert root.post(downloads, json=dict(action="delete", id=item)).ok
    assert root.post(downloads, json=dict(action="list")).json() == []
    assert client.get(BASE + "/routes").status_code == 401

    assert editor.get(url).json()["forms"]["editor:Base"]["layout"] == form["layout"]
    page = editor.get(url).json()["pages"][3]
    updates = BASE + "/admin/resources"
    def save(status, **props):
        res = editor.post(updates, json=dict(action="save", version=version, page=dict(page, **props)))
        assert res.status_code == status, (status, res.status_code, res.text[:100])
        return res
    save(403, audience=[])
    save(403, parent=1)
    save(422, title="Missing byline")
    save(422, fields={"byline": "Present"}, menu=not page["menu"])
    assert editor.post(updates, json=dict(action="batch", command="unpublish", ids=[4],
                                          version=version)).status_code == 422
    saved = save(200, fields={"byline": "Staff"})
    original["version"] = saved.json()["version"]
    assert root.post(url, json=original).ok


def run(root):
    url = BASE + "/admin/site"
    assert requests.get(url).status_code == 401
    site = root.get(url).json()
    viewer = login(action(root, "create", name="reader", role="viewer")["key"])
    writer_key = action(root, "create", name="writer", role="editor")["key"]
    editor = login(writer_key)
    other = login(writer_key)
    endpoint = BASE + "/admin/sessions"
    assert editor.post(endpoint, json={"action":"list"}).status_code == 403
    rows = root.post(endpoint, json={"action":"list"}).json()
    current = next(r for r in rows if r["current"])
    assert root.post(endpoint, json=dict(action="revoke", id=current["id"])).status_code == 409
    writers = [r for r in rows if r["name"] == "writer"]
    assert len(writers) == 2 and writer_key not in str(rows)
    assert root.post(endpoint, json=dict(action="revoke", id=writers[0]["id"])).ok
    if editor.get(BASE + "/admin/site").status_code == 401:
        editor, other = other, editor
    assert editor.get(BASE + "/admin/site").ok
    drafts = BASE + "/admin/drafts"
    version = editor.get(BASE + "/admin/site").json()["version"]
    copy = dict(title="Unsaved draft", content="Private recovery text", fields={"color":"blue"})
    draft = dict(id=1, tab="a"*32)
    assert viewer.post(drafts,json={"action":"list"}).status_code == 403
    for tab in ("a"*32,"b"*32):
        assert editor.post(drafts,json=dict(action="store", base=version, id=1, tab=tab, copy=copy)).ok
    assert root.post(drafts,json=dict(action="read",**draft)).status_code == 404
    assert len(editor.post(drafts,json={"action":"list"}).json()) == 2
    assert editor.post(drafts,json=dict(action="read",**draft)).json() == copy
    assert editor.post(drafts,json=dict(action="delete",**draft)).ok
    assert len(editor.post(drafts,json={"action":"list"}).json()) == 1
    assert editor.get(BASE + "/admin/site").json()["version"] == version
    assert "Private recovery text" not in requests.get(BASE + "/").text
    assert other.get(BASE + "/admin/site").status_code == 401
    registration(root, editor)
    team_access(root, editor)
    resource_writes(root, editor, viewer)
    site = root.get(url).json()
    assert viewer.post(url, json=site).status_code == 403
    assert editor.post(BASE + "/admin/action", json={"action": "users"}).status_code == 403
    assert editor.post(url, json=dict(site, templates={})).status_code == 403
    assert requests.get(BASE + "/about").status_code == 200
    site["pages"][1]["deleted"] = True
    assert editor.post(url, json=site).ok
    assert requests.get(BASE + "/about").status_code == 404
    assert root.post(url, json=site).status_code == 409
    history = action(root, "history")
    assert history[0]["author"] == "writer"
    old = action(root, "revision", version=history[1]["version"])
    old["version"] = history[0]["version"]
    old["snippets"]["Hello"] = 'title + "!"'
    old["plugins"]["Marker"] = 'html + "HOOK"'
    old["templates"]["Base"] += "[[Hello]]"
    assert root.post(url, json=old).ok
    assert requests.get(BASE + "/about").text.endswith("О проекте!HOOK")
    image = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC"
    image_id = action(editor, "upload", name="dot.png", data=image)
    formatted=action(editor,"format",content='<h3>Title</h3><blockquote>Quote</blockquote><img src="/media/1" alt="Photo" onerror="bad"><ol><li>Item</li></ol>')
    assert all(t in formatted for t in ['<h3>', '<blockquote>', 'alt="Photo"', '<ol>']) and 'onerror' not in formatted
    media_url = BASE + f"/media/{image_id}"
    assert requests.get(media_url).content == base64.b64decode(image)
    assert requests.get(media_url + "/thumb").content.startswith(b"\x89PNG")
    assert editor.post(BASE + "/admin/action", json=dict(action="upload",name="bad.gif",data="R0lGODlh")).status_code == 422
    config=root.get(BASE+"/admin/site").json()
    config["crop_presets"]={"banner":[65535,65535]}
    assert root.post(BASE+"/admin/site",json=config).status_code==422
    config["crop_presets"]={"banner":[800,400]}
    assert root.post(BASE+"/admin/site",json=config).ok
    crop=dict(action="crop",id=image_id,x=75,y=20)
    assert editor.post(BASE+"/admin/action",json=crop).status_code==403
    assert root.post(BASE+"/admin/action",json=crop | {"x":101}).status_code==422
    assert root.post(BASE+"/admin/action",json=crop).ok
    assert action(root,"media")[0]["x"]==75
    assert action(root,"media")[0]["webp"]==[1]
    converted=requests.get(media_url+"/webp/1")
    assert converted.headers["Content-Type"]=="image/webp" and converted.content[8:12]==b"WEBP"
    assert requests.get(media_url+"/webp/480").status_code==404
    for kind in ("wide","square","banner"):
        assert requests.get(media_url+"/crop/"+kind).content.startswith(b"\x89PNG")
    assert requests.get(media_url).content==base64.b64decode(image)
    config=root.get(url).json()
    config["crop_presets"]={"cover":[100,100]}
    assert root.post(url,json=config).ok
    assert requests.get(media_url+"/crop/banner").status_code==404
    for _ in range(80):
        if requests.get(media_url+"/crop/cover").content.startswith(b"\x89PNG"):
            break
        time.sleep(.1)
    else:
        raise AssertionError("Named crop was not rebuilt")
    assert action(root,"media")[0]["x"]==75
    action(root, "delete", id=image_id)
    assert requests.get(media_url+"/crop/wide").status_code==404
    assert requests.get(media_url+"/crop/banner").status_code==404
    assert requests.get(media_url+"/webp/1").status_code==404
    assert requests.get(media_url).status_code == 404
    assert requests.get(media_url + "/thumb").status_code == 404
    extras(root, editor)
    audit = BASE + "/admin/audit"
    assert editor.post(audit, json={}).status_code == 403
    assert viewer.post(audit, json={}).status_code == 403
    assert requests.post(audit, json={}).status_code != 200

    def journal(**filters):
        res = root.post(audit, json=filters, timeout=5)
        assert res.ok, (res.status_code, res.text[:100])
        return res.json()

    assert editor.post(BASE + "/admin/action",json=dict(action="dashboard")).status_code == 403
    assert editor.post(BASE + "/admin/diagnostics",json={"action":"list"}).status_code == 403
    jobs = BASE + "/admin/jobs"
    assert editor.post(jobs,json={"action":"list"}).status_code == 403
    args = dict(action="schedule",due=0,period=0)
    assert root.post(jobs,json=args | {"kind":"unknown"}).status_code == 422
    assert root.post(jobs,json=args | {"kind":"bindings"}).ok
    assert root.post(jobs,json=args | {"kind":"prune"}).ok
    before = action(root,"dashboard")
    requests.get(BASE + "/unknown-route")
    after = action(root,"dashboard")
    assert after["requests"] == before["requests"] + 1 and after["missing"] == before["missing"] + 1
    assert after["history"][0]["version"] == after["version"]
    latest = journal()
    finished=journal(outcome="done")["events"]
    assert finished and all(e["outcome"]=="done" for e in finished)
    assert root.post(audit,json=dict(outcome="bad")).status_code==400
    assert latest["more"] and len(latest["events"]) == 50
    last_id = latest["events"][-1]["id"]
    assert journal(before=last_id)["events"][0]["id"] < last_id
    assert not journal(until=1)["events"]
    assert not journal(text=writer_key)["events"]
    assert not journal(text="Editorial A")["events"]
    uploads = journal(actor="writer", category="media", text="DOT.PNG")["events"]
    assert len(uploads) == 1 and uploads[0]["action"] == "media.upload"
    assert any(e["action"] == "access.policy" for e in journal(category="access")["events"])
    assert any(e["action"] == "resource.update" and e["version"] for e in
               journal(category="resource", actor="writer")["events"])
    assert any(e["action"] == "file.move" and e["outcome"] == "done" for e in
               journal(category="file")["events"])
    assert any(e["action"] == "download.delete" for e in journal(category="download")["events"])
    assert any(e["action"] == "visitor.revoke" for e in journal(category="visitor")["events"])
    if os.getenv("TERRA_TEST_S3"):
        files = BASE + "/admin/files"
        dest = dict(source="objects", path="articles/news.md")
        put = dict(**dest, action="upload", data="U1MgdGVzdA==")
        assert editor.post(files,json=put).status_code == 403
        assert root.post(files,json=put).ok
        assert not root.post(files,json=put | {"data":"b2s="}).ok
        assert editor.post(files,json=dict(source="objects",path="",action="list")).json()["items"] == [dict(name="articles",folder=True)]
        assert root.post(files,json=dict(source="objects",path="articles",action="list")).json()["items"] == [dict(name="news.md",folder=False)]
        object_url = BASE + "/files/objects/articles/news.md"
        assert requests.get(object_url).content == b"SS test"
        assert not root.post(files,json=put | {"path":"../other.txt"}).ok
        move=dict(**dest,action="move",dest="archive/news.md")
        assert editor.post(files,json=move).status_code==403
        assert not root.post(files,json=move|dict(dest="bad.jpg")).ok
        assert root.post(files,json=put|dict(path="archive/news.md",data="b2s=")).ok
        assert not root.post(files,json=move).ok
        moved=BASE+"/files/objects/archive/news.md"
        assert requests.get(moved).content==b"ok" and requests.get(object_url).content==b"SS test"
        assert root.post(files,json=dict(source="objects",action="delete",path="archive/news.md")).ok
        assert root.post(files,json=move).ok
        assert requests.get(moved).content==b"SS test" and requests.get(object_url).status_code==404
        assert root.post(files,json=dict(source="objects",action="delete",path="archive/news.md")).ok
        assert requests.get(object_url).status_code == 404
    if os.getenv("TERRA_TEST_WASM"):
        assert any(e["action"] == "package.install" for e in journal(category="package")["events"])
    reset = BASE + "/admin/reset"
    change_key = BASE + "/admin/password"
    assert root.post(reset, json=dict(kind="manager", name="root")).status_code == 403
    assert editor.post(reset, json=dict(kind="manager", name="reader")).status_code == 403
    assert editor.post(change_key, json={"password":"wrong"}).status_code == 409
    second = login(writer_key)
    rotated = editor.post(change_key, json={"password":writer_key}).json()["key"]
    assert editor.get(url).status_code == second.get(url).status_code == 401
    assert second.post(BASE + "/admin/login", json={"password":writer_key}).status_code == 401
    editor = login(rotated)
    recovered = root.post(reset, json=dict(kind="manager", name="writer")).json()["key"]
    assert editor.get(url).status_code == 401
    assert editor.post(BASE + "/admin/login", json={"password":rotated}).status_code == 401
    editor = login(recovered)
    assert not journal(text=recovered)["events"]
    action(root, "revoke", name="writer")
    assert editor.get(url).status_code == 401


def mfa(root):
    endpoint=BASE+"/account/mfa"
    def totp(seed,step):
        mac=hmac.digest(base64.b32decode(seed),step.to_bytes(8,"big"),"sha1")
        pos=mac[-1]&15
        return f"{(int.from_bytes(mac[pos:pos+4],'big')&0x7fffffff)%1000000:06}"
    state=root.get(BASE+"/admin/site").json()
    state["policies"]["secure"]=dict(groups=["*"],grants=["edit"])
    assert root.post(BASE+"/admin/site",json=state).ok
    for kind in ("manager","visitor"):
        if kind=="manager":
            password=action(root,"create",name="factor",role="editor")["key"]
            owner=login(password)
            url=BASE+"/admin/v1/login"
        else:
            password=root.post(BASE+"/admin/visitors",json=dict(action="create",name="factor",groups=[])).json()["key"]
            owner=requests.Session()
            owner.headers["X-CSRF-TOKEN"]=owner.get(BASE+"/admin/v1/session").json()["csrf"]
            url=BASE+"/account/login"
            assert owner.post(url,json=dict(name="factor",password=password)).ok
        owner.headers["X-CSRF-TOKEN"]=owner.get(BASE+"/admin/v1/session").json()["csrf"]
        def call(action,code=""):
            return owner.post(endpoint,json=dict(kind=kind,action=action,password=password,code=code))
        seed=call("begin").json()["secret"]
        assert call("confirm","invalid").status_code==403
        step=int(time.time())//30
        first=totp(seed,step)
        backup=call("confirm",first).json()["backup"]
        assert len(backup)==32 and call("begin").status_code==401
        def attempt(code):
            client=requests.Session()
            client.headers["X-CSRF-TOKEN"]=client.get(BASE+"/admin/v1/session").json()["csrf"]
            return client.post(url,json=dict(password=password,name="factor",code=code)).status_code
        assert attempt("")==401 and attempt(first)==401
        current=totp(seed,step+1)
        assert attempt(current)==204 and attempt(current)==401
        password=root.post(BASE+"/admin/reset",json=dict(kind=kind,name="factor")).json()["key"]
        assert attempt("")==401
        assert attempt(backup)==204 and attempt("")==204
        if kind=="manager":
            action(root,"revoke",name="factor")
        else:
            assert root.post(BASE+"/admin/visitors",json=dict(action="revoke",name="factor")).ok


    key=action(root,"create",name="required-factor",role="secure")["key"]
    api=BASE+"/admin/v1"
    client=requests.Session()
    def refresh():
        data=client.get(api+"/session").json()
        client.headers.update({"X-CSRF-TOKEN":data["csrf"]})
        return data["user"]
    refresh()
    assert client.post(api+"/login",json=dict(password=key)).status_code==202
    assert refresh() is None and client.get(api+"/pages").status_code==401
    payload=dict(kind="manager",password=key)
    seed=client.post(endpoint,json=payload|{"action":"begin"}).json()["secret"]
    step=int(time.time())//30
    backup=client.post(endpoint,json=payload|dict(action="confirm",code=totp(seed,step))).json()["backup"]
    assert client.post(api+"/login",json=dict(password=key,code=totp(seed,step+1))).status_code==204
    assert refresh()["name"]=="required-factor"
    assert client.post(endpoint,json=payload|dict(action="disable",code=backup)).status_code==403
    assert client.post(api+"/login",json=dict(password=key,code=backup)).status_code==202
    assert refresh() is None and client.get(BASE+"/admin/site").status_code==401
    action(root,"revoke",name="required-factor")


def management(root):
    base = BASE + "/admin/v1"
    client = requests.Session()
    def session():
        info = client.get(base+"/session").json()
        client.headers.update({"X-CSRF-TOKEN":info["csrf"]})
        return info["user"]
    assert session() is None
    assert client.get(base+"/pages").status_code == 401
    key = action(root,"create",name="integration",role="editor")["key"]
    assert client.post(base+"/login",json={"password":key}).status_code==204
    assert session()=={"name":"integration","role":"editor"}
    url = base+"/pages"
    transfer=base+"/transfer"
    assert client.post(transfer,json=dict(action="export")).status_code==403
    bundle=root.post(transfer,json=dict(action="export")).json()
    assert bundle["format"]==1 and not {"pages","policies","plugins","snippets","element_files"}&bundle.keys()
    baseline=root.get(BASE+"/admin/site").json()
    proposed=dict(action="merge",version=baseline["version"],bundle=dict(format=1,settings={"shipment":"yes"}))
    assert root.post(transfer,json=proposed|dict(bundle={"format":1,"pages":[]})).status_code==422
    review=root.post(transfer,json=proposed).json()
    assert review["plan"]==["+ settings:shipment"]
    assert root.post(transfer,json=proposed|dict(approval="stale")).status_code==409
    assert root.get(BASE+"/admin/site").json()==baseline
    proposed.update(approval=review["approval"])
    assert root.post(transfer,json=proposed).ok
    assert root.post(transfer,json=proposed).status_code==409
    applied=root.get(BASE+"/admin/site").json()
    assert applied["pages"]==baseline["pages"] and applied["settings"]["shipment"]=="yes"
    assert root.post(BASE+"/admin/site",json=baseline|dict(version=applied["version"])).ok
    config=base+"/config"
    before=root.get(BASE+"/admin/site").json()
    updates=[dict(key="settings:patch_test",source="sample"),dict(key="templates:Base",source=before["templates"]["Base"]+"<!--patched-->")]
    patch=dict(version=before["version"],changes=updates)
    assert client.post(config,json=patch).status_code==403
    assert root.post(config,json=patch|dict(changes=updates*2)).status_code==400
    assert root.post(config,json=patch|dict(changes=updates+[dict(key="chunks:MissingPatch",source="bad")])).status_code==404
    assert root.get(BASE+"/admin/site").json()==before
    assert root.post(config,json=patch).json()==before["version"]+1
    assert root.post(config,json=patch).status_code==409
    after=root.get(BASE+"/admin/site").json()
    assert after["settings"]["patch_test"]=="sample" and after["pages"]==before["pages"]
    assert "<!--patched-->" in requests.get(BASE+"/").text
    assert root.post(BASE+"/admin/site",json=before|dict(version=after["version"])).ok
    elements=base+"/elements"
    listing=root.post(elements,json=dict(action="list",offset=0,query="templates:")).json()
    assert "templates:Base" in listing["keys"] and "source" not in listing
    item=root.post(elements,json=dict(action="read",key="templates:Base")).json()
    change=dict(action="save",key=item["key"],version=item["version"],source=item["source"]+"<!--element edit-->")
    assert client.post(elements,json=change).status_code==404
    assert client.post(elements,json=dict(action="read",key="templates:Base")).status_code==404
    assert "templates:Base" not in client.post(elements,json=dict(action="list",query="Base",offset=0)).json()["keys"]
    assert root.post(elements,json=change).ok and "<!--element edit-->" in requests.get(BASE+"/").text
    assert root.post(elements,json=change).status_code==409
    history=dict(action="history",key="templates:Base")
    versions=root.post(elements,json=history).json()
    assert versions[0]["version"]==change["version"]+1
    assert client.post(elements,json=history).status_code==404
    assert root.post(elements,json=history|dict(before=versions[0]["version"])).json()[0]==versions[1]
    revision=dict(action="revision",key=history["key"],version=versions[1]["version"])
    assert root.post(elements,json=revision).json()["source"]==item["source"]
    assert client.post(elements,json=revision).status_code==404
    stored=root.post(elements,json=revision).json()
    assert root.post(elements,json=change|dict(version=stored["version"],source=stored["source"])).status_code==409
    assert root.post(elements,json=change|dict(version=change["version"]+1,source=stored["source"])).ok
    assert root.post(elements,json=history).json()[0]["version"]==change["version"]+2
    first = client.get(url, params={"limit":1}).json()
    assert first["next"]==1 and "content" not in first["pages"][0]
    tree=base+"/tree"
    branch=client.get(tree,params=dict(parent=1,limit=1)).json()
    assert branch["next"]==1 and branch["total"]>=2
    assert client.get(tree,params=dict(parent=1,limit=1,offset=1)).json()["pages"][0]!=branch["pages"][0]
    assert client.get(tree,params=dict(limit=101)).status_code==400
    assert client.get(url,params={"limit":101}).status_code==400
    detail = client.get(url+"/1").json()
    assert detail["editable"] and "pages" not in detail
    payload = dict(detail,action="save",allow_rebase=True)
    original = payload["page"]["title"]
    assert client.post(url,json=payload|{"page":payload["page"]|{"title":"  "}}).status_code==422
    payload["page"]["title"] = "Temporary API title"
    assert client.post(url,json=payload).json()==first["version"]+1
    assert client.post(url,json=payload).status_code==409
    assert client.get(url,params={"version":first["version"],"offset":1}).status_code==409
    detail = client.get(url+"/1").json()
    assert detail["page"]["title"]=="Temporary API title"
    detail["page"]["title"]=original
    assert client.post(url,json=dict(detail,action="save")).ok
    original_site=root.get(BASE+"/admin/site").json()
    for invalid in [["unknown"],["media","media"]]:
        assert root.post(BASE+"/admin/site",json=original_site|dict(workspaces={"editor":invalid})).status_code==422
    original_site["workspaces"]={"editor":["media","audit","drafts"]}
    matrix={"3":{"editor":["read"]},"2":{"editor":["publish"]}}
    version=root.post(BASE+"/admin/site",json=original_site|{"object_denials":matrix}).json()
    assert client.get(url+"/4").status_code==404
    assert client.get(base+"/tree",params={"q":"#4"}).json()["total"]==0
    assert client.post(url,json=dict(action="batch",version=version,command="unpublish",ids=[3])).status_code==403
    entry=client.get(url+"/2").json()
    entry["page"]["published"]=not entry["page"]["published"]
    assert client.post(url,json=entry|{"action":"save"}).status_code==403
    original_site["version"]=version
    forms=original_site["forms"] | {"create/editor":{"hidden":["published"]},"update/editor":{"hidden":["menu"]}}
    for invalid in [["title","title"],["script"]]:
        forms["update/editor"]["core"]=invalid
        assert root.post(BASE+"/admin/site",json=original_site | {"forms":forms}).status_code==422
    forms["update/editor"]["core"]=["published","title","menu","template"]
    version=root.post(BASE+"/admin/site",json=original_site | {"forms":forms}).json()
    new=dict(detail["page"],id=123456,parent=1,slug="action-profile",published=True,menu=False)
    req=dict(action="save",version=version,page=new)
    assert client.post(url,json=req).status_code==422
    new["published"]=False
    req["version"]=client.post(url,json=req).json()
    new["format"]="txt"
    assert client.post(url,json=req).status_code==403
    new["format"]="default"
    new["menu"]=True
    assert client.post(url,json=req).status_code==422
    original_site["version"]=req["version"]
    assert root.post(BASE+"/admin/site",json=original_site).ok
    assert client.post(base+"/logout",json={}).ok
    assert client.get(url).status_code == 401
    action(root,"revoke",name="integration")


def recovery(root, sink):
    url = BASE + "/account/recovery"

    def csrf(client):
        html = client.get(url).text
        client.headers.update({"X-CSRF-TOKEN":re.search(r'"X-CSRF-TOKEN": "([^"]+)"',html)[1]})

    guest = requests.Session()
    csrf(guest)
    assert guest.post(url,json=dict(action="request",kind="manager",name="root")).status_code == 400
    for kind in ("manager","visitor"):
        contact = dict(kind=kind, name="mailtest", email=kind+"@example.test")
        if kind=="manager":
            password = action(root,"create",name="mailtest",role="viewer")["key"]
            owner = login(password)
        else:
            password = root.post(BASE + "/admin/visitors", json=dict(action="create",name="mailtest",groups=[])).json()["key"]
            owner = requests.Session()
            csrf(owner)
            assert owner.post(BASE+"/account/login", json=dict(name="mailtest",password=password)).ok
        csrf(owner)
        bind = dict(contact, action="bind",password=password)
        assert guest.post(url,json=bind).status_code == 403
        assert owner.post(url,json=bind | {"password":"wrong"}).status_code == 400
        assert owner.post(url,json=bind).ok
        verify = mailbox_fixture.code(sink,contact["email"])
        assert owner.post(url,json=bind).status_code == 429
        assert owner.post(url,json=dict(contact,action="verify",code=verify)).ok
        assert guest.post(url,json=dict(contact,action="request",name="nonexistent")).status_code == 202
        assert guest.post(url,json=dict(contact,action="request")).status_code == 202
        code = mailbox_fixture.code(sink,contact["email"])
        assert guest.post(url,json=dict(contact,action="reset",code=verify)).status_code == 400
        reset = dict(contact,action="reset",code=code)
        response = guest.post(url,json=reset)
        assert response.ok and "no-store" in response.headers["Cache-Control"]
        key = response.json()["key"]
        assert key!=password and guest.post(url,json=reset).status_code == 400
        if kind=="manager":
            assert owner.get(BASE + "/admin/site").status_code == 401
            assert login(key).get(BASE + "/admin/site").ok
            action(root,"revoke",name="mailtest")
        else:
            assert "mailtest" not in owner.get(BASE + "/account").text
            assert owner.post(BASE+"/account/login",json=dict(name="mailtest",password=key)).ok
            assert root.post(BASE+"/admin/visitors",json=dict(action="revoke",name="mailtest")).ok
    assert sink.messages.empty()


def backup_check(folder, env):
    pg = env["TERRA_DATABASE_URL"].startswith("postgres")
    if pg and not env.get("TERRA_TEST_PG_BACKUP"):
        return
    env = env.copy()
    tool = ["python3", ROOT/"tests/reference/scripts/backup.py"]
    def run(*args, fail=False):
        result = subprocess.run(tool + list(args), cwd=folder, env=env,
                                stderr=subprocess.PIPE if fail else None)
        assert bool(result.returncode) == fail, args

    (folder/"press"/"backup.txt").write_text("independent")
    (folder/"scheduled").mkdir(mode=0o700)
    for _ in range(2):
        run("scheduled","scheduled",*(["--postgres"] if pg else []))
    daily=list((folder/"scheduled").iterdir())
    assert len(daily)==1 and (daily[0]/"manifest.json").is_file()
    run("verify",daily[0])
    run("create", "bundle", *(["--postgres"] if pg else []))
    run("verify", "bundle")
    if not pg:
        scratch=folder/"scratch"
        scratch.mkdir()
        run("rehearse","bundle","--scratch",scratch)
        assert not list(scratch.iterdir())
        run("verify","bundle")
        import sqlite3
        import hashlib
        broken=folder/"bad-order"
        shutil.copytree(folder/"bundle",broken)
        db=broken/"data/storage/terra.sqlite"
        with sqlite3.connect(db) as conn:
            conn.execute("UPDATE site_commits SET page_order='[1,1]'")
        conn.close()
        manifest=broken/"manifest.json"
        data=json.loads(manifest.read_text())
        data["files"]["storage/terra.sqlite"]=hashlib.sha256(db.read_bytes()).hexdigest()
        manifest.write_text(json.dumps(data))
        run("verify",broken)
        run("rehearse",broken,"--scratch",scratch,fail=True)
        assert not list(scratch.iterdir())
    if not pg:
        slots=folder/"releases"
        slots.mkdir(mode=0o755)
        def release(*args, fail=False):
            r=subprocess.run(["python3",ROOT/"tests/reference/scripts/release.py",slots,*args],cwd=folder,
                             stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
            assert bool(r.returncode)==fail, r.stderr
            if not fail:
                return json.loads(r.stdout)
        candidate=folder/"candidate"
        def stage(label):
            candidate.write_text(label)
            digest=hashlib.sha256(candidate.read_bytes()).hexdigest()
            release("stage",candidate,label,"--sha256","bad",fail=True)
            release("stage",candidate,label,"--sha256",digest)
            release("stage",candidate,label,"--sha256",digest,fail=True)
            return digest
        one,two=stage("v1"),stage("v2")
        def activate(label,digest,expected,fail=False):
            release("activate",label,"--sha256",digest,"--expect",expected,"--backup","bundle","--stopped",fail=fail)
        activate("v1",one,"none")
        activate("v2",two,"none",True)
        activate("v2",one,"v1",True)
        assert release("status")["active"]=="v1"
        activate("v2",two,"v1")
        activate("v1",one,"v2")
        assert (slots/"current").read_text()=="v1"
    run("restore","bundle","storage",fail=True)
    if pg:
        run("restore","bundle","existing",fail=True)
        env["PGDATABASE"] = "terra_restored"
        env["TERRA_DATABASE_URL"] = env["TERRA_DATABASE_URL"].rsplit("/",1)[0]+"/terra_restored"
    run("restore","bundle","restored")
    dest = folder/"restored"
    assert (dest/"sources/press/backup.txt").read_text()=="independent"
    assert not (dest/"storage/admin.key").exists() and not (dest/".env").exists()
    (folder/"bundle/data/sources/press/backup.txt").write_text("corrupt")
    run("verify","bundle",fail=True)
    run("restore","bundle","broken",fail=True)
    assert not (folder/"broken").exists()
    for file in ("setup.sh","demo.json"):
        shutil.copy(ROOT/file,dest)
    subprocess.run(["sh","setup.sh"],cwd=dest,check=True)
    env.update(TERRA_FILE_SOURCES=json.dumps({"press":{"path":"sources/press"}}),
               TERRA_MEDIA_MOUNT="sources/external",TERRA_ELEMENT_ROOT="storage/elements",
               TERRA_PACKAGE_CATALOG="catalog")
    proc = subprocess.Popen([ROOT/"target/debug/terra-cms","serve","--port",str(PORT)],
                            cwd=dest,env=env,stdout=subprocess.DEVNULL)
    try:
        for _ in range(100):
            try:
                assert requests.get(BASE+"/about",timeout=2).text.endswith("О проекте!HOOK")
                break
            except requests.ConnectionError:
                time.sleep(.05)
        else:
            raise RuntimeError("restore startup failed")
        owner = login((dest/"storage/admin.key").read_text().strip())
        assert owner.post(BASE+"/admin/jobs",json={"action":"list"}).json()
    finally:
        proc.terminate()
        proc.wait(timeout=10)


def repository(folder,env):
    directory = folder/"repository"
    directory.mkdir()
    key = folder/"signing.pem"
    subprocess.run(["openssl","genpkey","-algorithm","ED25519","-out",key],check=True)
    env["TERRA_REPOSITORY_KEY"] = subprocess.check_output([
        "python3",ROOT/"tests/reference/scripts/sign_catalog.py",key,directory/"index.json",
        folder/"catalog/update.json"],text=True).strip()
    other=folder/"second.pem"
    subprocess.run(["openssl","genpkey","-algorithm","ED25519","-out",other],check=True)
    second=subprocess.check_output(["python3",ROOT/"tests/reference/scripts/sign_catalog.py",other,directory/"addons.json",
        *sorted((folder/"catalog").glob("?.json"))],text=True).strip()
    handler = functools.partial(http.server.SimpleHTTPRequestHandler,directory=directory)
    server = http.server.ThreadingHTTPServer(("127.0.0.1",0),handler)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    origin=f"http://127.0.0.1:{server.server_port}"
    env["TERRA_REPOSITORIES"]=json.dumps([dict(name="core",url=origin+"/index.json",key=env.pop("TERRA_REPOSITORY_KEY")),dict(name="addons",url=origin+"/addons.json",key=second)])
    return server


def main():
    subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        for file in ("setup.sh", "demo.json"):
            shutil.copy(ROOT / file, folder)
        subprocess.run(["sh", "setup.sh"], cwd=tmp, check=True)
        mount = folder / "mount"
        mount.mkdir()
        (mount / "test.txt").write_text("mount")
        env = os.environ.copy()
        sink = mailbox_fixture.start(env)
        env["TERRA_FORM_NOTIFY"]="notify@example.test"
        env["TERRA_SEARCH_WARM"]="1"
        env["TERRA_MFA_ROLES"]="secure"
        env["TERRA_MFA_KEY"]=base64.b64encode(os.urandom(32)).decode()
        catalog = folder / "catalog"
        catalog.mkdir()
        if os.getenv("TERRA_TEST_WASM"):
            pkg = json.loads((ROOT / "target/packages/stamp.json").read_text())
            (catalog / "update.json").write_text(json.dumps(pkg | {"version":"1.1.0"}))
            for filename,name,version,req in [
                ("a","Bundle","1.0.0",{"Bridge":"^1"}),
                ("b","Bridge","1.0.0",{"Stamp":"^1"}),
                ("c","Bridge","1.2.0",{"Stamp":"^2"})]:
                (catalog/(filename+".json")).write_text(json.dumps(pkg | dict(name=name,version=version,requires=req,events=["snippet"],form={})))
        env.pop("TERRA_REPOSITORY_URL",None)
        env.pop("TERRA_REPOSITORIES",None)
        remote = repository(folder,env) if os.getenv("TERRA_TEST_REMOTE") else None
        env["TERRA_PACKAGE_CATALOG"] = str(catalog)
        env["TERRA_ELEMENT_ROOT"] = str(folder / "storage/elements")
        env["TERRA_ELEMENT_WRITE"]="1"
        env["TERRA_MEDIA_MOUNT"] = str(mount)
        (folder / "press").mkdir()
        (folder / "archive").mkdir()
        env["TERRA_FILE_SOURCES"] = json.dumps({
            "press":dict(path="press",writable=True,writers=["editor"],readers=["writer"]),
            "archive":dict(path="archive",readers=["editor"])
        })
        if endpoint := env.get("TERRA_TEST_S3"):
            assert endpoint.startswith("http://127.0.0.1:")
            sources = json.loads(env["TERRA_FILE_SOURCES"])
            sources["objects"] = dict(writable=True, readers=["editor"], s3=dict(
                endpoint=endpoint, bucket="terra-smoke", region="us-east-1",
                access_key_env="AWS_ACCESS_KEY_ID", secret_key_env="AWS_SECRET_ACCESS_KEY"))
            env["TERRA_FILE_SOURCES"] = json.dumps(sources)
        env["TERRA_DATABASE_URL"] = env.get("TERRA_TEST_DATABASE_URL", "sqlite://storage/terra.sqlite?mode=rwc")
        def schema(mode,fail=False):
            r=subprocess.run([ROOT/"target/debug/terra-cms","schema",mode],env=env,cwd=tmp,capture_output=True,timeout=15)
            assert bool(r.returncode)==fail, r.stderr
            if not fail:
                return json.loads(r.stdout)["steps"]
        steps=schema("plan")
        assert "archive-lookup" in steps
        schema("check",fail=True)
        assert schema("apply")==steps
        assert schema("check")==schema("apply")==[]
        env["TERRA_SCHEMA_MODE"]="check"
        for first in (True, False):
            if not first:
                env.pop("TERRA_ELEMENT_WRITE")
            proc = subprocess.Popen(
                [ROOT / "target/debug/terra-cms", "serve", "--port", str(PORT)],
                cwd=tmp, stdout=subprocess.DEVNULL, env=env,
            )
            try:
                for _ in range(100):
                    if proc.poll() is not None:
                        raise RuntimeError("server exited")
                    try:
                        requests.get(BASE, timeout=1)
                        break
                    except requests.ConnectionError:
                        time.sleep(0.05)
                if first:
                    root = login((folder / "storage/admin.key").read_text().strip())
                    for _ in range(50):
                        if action(root,"dashboard")["search_index"]=="ready":
                            break
                        time.sleep(.1)
                    else:
                        raise AssertionError("Search index not warmed before first search")
                    import_check(root, folder)
                    for _ in range(2):
                        addr,body=sink.messages.get(timeout=5)
                        assert addr=="notify@example.test" and "Form: contact" in body and "demo@example" not in body
                    import fcntl
                    with (folder/"storage/.backup.lock").open("ab") as lock:
                        fcntl.flock(lock,fcntl.LOCK_EX)
                        assert root.post(BASE+"/admin/files",json=dict(action="mkdir",path="blocked",source="local")).status_code==503
                        assert root.get(BASE+"/admin/site").ok
                    run(root)
                    recovery(root,sink)
                    management(root)
                    mfa(root)
                    if remote:
                        entry = folder/"repository/index.json"
                        entry.write_text(entry.read_text().replace("1.1.0","1.1.1"))
                        assert root.post(BASE+"/admin/packages",json={"action":"catalog"}).status_code==422
                        remote.shutdown()
                        remote.server_close()
                    jobs = BASE + "/admin/jobs"
                    later = root.post(jobs,json=dict(action="schedule",kind="clear",due=int(time.time())+600,period=3600)).json()["id"]
                else:
                    root = login((folder / "storage/admin.key").read_text().strip())
                    assert root.post(BASE+"/admin/element",json=dict(action="read",reference="chunks:Header")).status_code==403
                    for _ in range(25):
                        queue = root.post(BASE + "/admin/jobs",json={"action":"list"}).json()
                        if sum(job["state"]=="done" for job in queue)==2:
                            break
                        time.sleep(.2)
                    assert sum(job["state"]=="done" for job in queue)==2
                    assert any(job["id"]==later and job["state"]=="queued" for job in queue)
                    assert root.post(BASE + "/admin/jobs",json=dict(action="cancel",id=later)).ok
                    assert root.post(BASE + "/admin/jobs",json=dict(action="cancel",id=later)).status_code==409
                    assert requests.get(BASE + "/about").text.endswith("О проекте!HOOK")
            finally:
                proc.terminate()
                proc.wait(timeout=10)
        if not env.get("TERRA_TEST_S3"):
            backup_check(folder,env)
        sink.shutdown()
        sink.server_close()
    print("Terra HTTP smoke OK")


if __name__ == "__main__":
    main()

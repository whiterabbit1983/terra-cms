"""An unreachable body may be collected; any revision keeps its own source."""

import json
import runpy
import sqlite3
import tempfile
from pathlib import Path
from unittest import TestCase

from replica import ROOT

api = runpy.run_path(str(ROOT / "tests/reference/scripts/archive_check.py"))
inspect, digest = api["inspect"], api["digest"]
with tempfile.TemporaryDirectory() as work:
    db = Path(work) / "test.sqlite"
    with sqlite3.connect(db) as c:
        c.executescript("""CREATE TABLE resource_versions(data TEXT); CREATE TABLE document_bodies(hash TEXT PRIMARY KEY,source TEXT);
        CREATE TABLE media_blobs(checksum TEXT PRIMARY KEY,bytes BLOB); CREATE TABLE media_history(checksum TEXT,bytes BLOB);CREATE TABLE media(id INTEGER,bytes BLOB);CREATE TABLE media_info(id INTEGER,checksum TEXT);""")
        for value in ("old", "new", "unused"):
            key = digest(value.encode())
            c.execute("INSERT INTO document_bodies VALUES(?,?)", (key, value))
            if value != "unused":
                c.execute(
                    "INSERT INTO resource_versions VALUES(?)",
                    (json.dumps({"body_hash": key}),),
                )
        c.execute("INSERT INTO media_history VALUES(?,?)", (digest(b"abc"), b"abc"))
        c.commit()
        plan = inspect(db)
        assert plan["candidates"] == 1
        c.execute("UPDATE media_history SET bytes=?", (b"bad",))
        c.commit()
        with TestCase().assertRaises(ValueError):
            inspect(db, plan["approval"])
        c.execute("UPDATE media_history SET bytes=?", (b"abc",))
        c.commit()
        with TestCase().assertRaises(ValueError):
            inspect(db, "bad")
        assert inspect(db, plan["approval"])["deleted"] == 1
        assert inspect(db)["candidates"] == 0
        assert c.execute("SELECT COUNT(*) FROM document_bodies").fetchone() == (2,)
print("Archive checks and reviewed cleanup OK")

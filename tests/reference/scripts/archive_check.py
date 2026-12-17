"""Offline SQLite archive verification. Stop all nodes and back up first."""

import argparse
import base64
import hashlib
import json
import sqlite3
from pathlib import Path


def digest(data):
    return base64.b64encode(hashlib.sha256(data).digest()).decode()


def inspect(db, approval=None):
    with sqlite3.connect(
        Path(db).resolve(strict=True).as_uri() + "?mode=rw", uri=True
    ) as conn:
        conn.execute("BEGIN EXCLUSIVE")
        conn.execute("CREATE TEMP TABLE refs(hash TEXT PRIMARY KEY NOT NULL)")
        for (raw,) in conn.execute("SELECT data FROM resource_versions WHERE data<>''"):
            page = json.loads(raw)
            if "body_hash" in page:
                conn.execute(
                    "INSERT OR IGNORE INTO refs VALUES(?)", (page["body_hash"],)
                )
        if conn.execute(
            "SELECT hash FROM refs EXCEPT SELECT hash FROM document_bodies LIMIT 1"
        ).fetchone():
            raise ValueError("Missing historical document")
        for key, text in conn.execute("SELECT hash,source FROM document_bodies"):
            if digest(text.encode()) != key:
                raise ValueError("Document checksum")
        for key, data in conn.execute(
            "SELECT h.checksum,CASE WHEN length(h.bytes)>0 THEN h.bytes ELSE b.bytes END "
            "FROM media_history h LEFT JOIN media_blobs b ON b.checksum=h.checksum "
            "UNION ALL SELECT checksum,bytes FROM media_blobs "
            "UNION ALL SELECT i.checksum,m.bytes FROM media_info i JOIN media m ON m.id=i.id WHERE i.checksum<>''"
        ):
            if not data or digest(data) != key:
                raise ValueError("Image checksum")
        keys = [
            key
            for (key,) in conn.execute(
                "SELECT hash FROM document_bodies EXCEPT SELECT hash FROM refs ORDER BY hash LIMIT 100"
            )
        ]
        token = digest(json.dumps(keys).encode())
        if approval is not None:
            if token != approval or not keys:
                raise ValueError("Changed or empty selection")
            conn.executemany(
                "DELETE FROM document_bodies WHERE hash=?", ((k,) for k in keys)
            )
        return {
            "candidates": len(keys),
            "approval": token,
            "deleted": len(keys) if approval else 0,
        }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--delete-reviewed")
    args = parser.parse_args()
    print(json.dumps(inspect(args.database, args.delete_reviewed)))

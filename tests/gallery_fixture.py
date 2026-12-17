"""Submit PNGs without external libraries, verify pixel-only rendering and moderation."""

import struct
import zlib

import requests


def png(width=1):
    def chunk(key, payload):
        return (
            struct.pack(">I", len(payload))
            + key
            + payload
            + struct.pack(">I", zlib.crc32(key + payload))
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, 1, 8, 2, 0, 0, 0))
        + chunk(b"tEXt", b"Author\0private-metadata")
        + chunk(b"IDAT", zlib.compress(b"\0" + b"\x01\x02\x03" * width))
        + chunk(b"IEND", b"")
    )


def submit(addr, auth, get, post):
    def upload(raw, extra=None):
        return requests.post(
            addr + "/api/member/gallery",
            data=raw,
            headers={**auth["alice"], "Content-Type": "image/png", **(extra or {})},
            timeout=5,
        )

    assert upload(b"<svg/>").status_code == 422
    assert upload(png(513)).status_code == 422
    assert upload(png(), {"Sec-Fetch-Site": "cross-site"}).status_code == 403
    assert upload(png(), {"Content-Type": "text/html"}).status_code == 415
    assert upload(b"x" * 262145).status_code == 413
    result = upload(png() + b"private-trailer")
    assert result.status_code == 201, result.text
    ident = result.json()["id"]
    url = "/office/gallery/" + ident
    assert get("/api/gallery") == []
    assert requests.get(addr + "/api/gallery/" + ident, timeout=5).status_code == 404
    assert get("/api/member/gallery", "bob") == []
    assert (
        requests.delete(
            addr + "/api/member/gallery/" + ident, headers=auth["bob"], timeout=5
        ).status_code
        == 404
    )
    assert (
        requests.get(addr + url, headers=auth["reader"], timeout=5).status_code == 403
    )
    raw = requests.get(addr + url, headers=auth["agent"], timeout=5)
    assert raw.content.startswith(b"\x89PNG") and b"private-" not in raw.content
    approve = {"version": 1, "status": "published"}
    assert post(url, approve, "reader").status_code == 403
    assert post(url, approve, "agent").status_code == 204
    assert post(url, approve, "agent").status_code == 409
    assert get("/api/gallery") == [ident]
    extra = [upload(png()).json()["id"] for _ in range(7)]
    assert upload(png()).status_code == 507
    for other in extra:
        assert (
            requests.delete(
                addr + "/api/member/gallery/" + other, headers=auth["alice"], timeout=5
            ).status_code
            == 204
        )
    return ident, raw.content


def remove(addr, auth, post, entry):
    ident, raw = entry
    public = addr + "/api/gallery/" + ident
    image = requests.get(public, timeout=5)
    assert image.content == raw and image.headers["Content-Type"] == "image/png"
    assert "no-store" in image.headers["Cache-Control"]
    assert (
        post(
            "/office/gallery/" + ident, {"version": 2, "status": "hidden"}, "agent"
        ).status_code
        == 204
    )
    assert requests.get(public, timeout=5).status_code == 404
    assert (
        requests.delete(
            addr + "/api/member/gallery/" + ident, headers=auth["alice"], timeout=5
        ).status_code
        == 204
    )
    print(
        "Gallery: bounded PNG re-encoding, quota, access, moderation and withdrawal OK"
    )

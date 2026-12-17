"""Mixed concurrent anonymous orders, retries and catalog reads on a disposable shop."""

import secrets
import time
from concurrent.futures import ThreadPoolExecutor

import requests


def exercise(addr, headers, count):
    assert addr.startswith("http://127.0.0.1:") and 201 <= count <= 10000
    version = requests.get(addr + "/api/catalog", timeout=10).json()["version"]

    def buyer(_):
        start = time.monotonic()
        body = {
            "request_key": secrets.token_hex(16),
            "version": version,
            "items": {"a": 1},
            "contact": "load",
        }
        with requests.Session() as client:
            client.trust_env = False
            response = client.post(addr + "/api/orders", json=body, timeout=15)
            assert response.status_code == 201, response.text
            retry = client.post(addr + "/api/orders", json=body, timeout=15)
            assert retry.status_code == 200 and retry.json() == response.json()
            assert (
                client.get(addr + "/api/catalog", timeout=15).json()["version"]
                == version
            )
            return response.json()["id"], time.monotonic() - start

    start = time.monotonic()
    with ThreadPoolExecutor(max_workers=12) as clients:
        results = list(clients.map(buyer, range(count)))
    elapsed = time.monotonic() - start
    latency = sorted(t for _, t in results)
    ids = {key for key, _ in results}
    assert len(ids) == count
    url = addr + "/office/orders"
    cursor = ""
    rows = []
    for _ in range(count // 100 + 2):
        response = requests.get(
            url,
            params={"before": cursor, "status": "pending"},
            headers=headers,
            timeout=10,
        )
        response.raise_for_status()
        page = response.json()
        assert 0 < len(page) <= 100
        assert all(item["status"] == "pending" for item in page)
        rows.extend((item["created"], item["id"]) for item in page)
        cursor = response.headers.get("x-terra-before")
        if not cursor:
            break
    assert len(rows) == count and {key for _, key in rows} == ids
    assert rows == sorted(rows, reverse=True)
    oldest = rows[-1][1]
    matches = requests.get(
        url, params={"order": oldest}, headers=headers, timeout=10
    ).json()
    assert [r["id"] for r in matches] == [oldest]
    for query in ["before=123:invalid", "status=missing", "order=x", "order=x&order=y"]:
        assert (
            requests.get(url + "?" + query, headers=headers, timeout=10).status_code
            == 400
        )
    print(
        f"{count} buyers, 12 clients, {count * 3} requests in {elapsed:.2f}s; p95 three-request flow {latency[int(0.95 * count)] * 1000:.1f}ms; all pending IDs exactly once"
    )

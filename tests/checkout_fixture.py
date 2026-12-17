"""Local Stripe protocol double: no network requests leave the disposable loopback test."""

import atexit
import hashlib
import hmac
import json
import os
import secrets
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs

import requests


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def refund(self):
        assert self.headers["Authorization"] == "Bearer sk_test_terra_fixture_only"
        params = parse_qs(self.rfile.read(int(self.headers["Content-Length"])).decode())
        assert params == {"amount": ["3400"], "charge": ["ch_fixture"]}
        assert self.headers["Idempotency-Key"] == self.server.references[0].replace(
            "terra:", "terra:refund:"
        )
        self.server.refunds += 1
        self.send_response(200)
        self.end_headers()
        self.wfile.write(
            json.dumps(
                {
                    "id": "re_test",
                    "object": "refund",
                    "charge": "ch_fixture",
                    "amount": 3400
                    if "TERRA_TEST_DATABASE_URL" not in os.environ
                    else 10,
                    "currency": "rub",
                    "status": "pending",
                }
            ).encode()
        )

    def do_GET(self):
        path, query = self.path.split("?")
        if path == "/v1/disputes":
            assert self.headers["Authorization"] == "Bearer sk_test_terra_fixture_only"
            assert parse_qs(query) == {"charge": ["ch_fixture"], "limit": ["10"]}
            self.send_response(200)
            self.end_headers()
            self.wfile.write(json.dumps(self.server.disputes).encode())
            return
        assert path == "/v1/checkout/sessions/cs_test_fixture"
        assert parse_qs(query) == {"expand[]": ["payment_intent.latest_charge"]}
        assert self.headers["Authorization"] == "Bearer sk_test_terra_fixture_only"
        self.send_response(200)
        self.end_headers()
        self.wfile.write(
            json.dumps(
                {
                    "id": "cs_test_fixture",
                    "mode": "payment",
                    "livemode": False,
                    "status": "complete",
                    "client_reference_id": self.server.references[0],
                    "currency": "rub",
                    "amount_total": 3400,
                    "payment_status": "paid",
                    "payment_intent": {
                        "id": "pi_example",
                        "livemode": False,
                        "status": "succeeded",
                        "latest_charge": {
                            "id": "ch_fixture",
                            "livemode": False,
                            "payment_intent": "pi_example",
                            "amount_captured": 3400,
                            "currency": "rub",
                            "paid": True,
                            "captured": True,
                            "amount_refunded": 0,
                            "disputed": False,
                            **self.server.charge,
                        },
                    },
                    **self.server.override,
                }
            ).encode()
        )

    def do_POST(self):
        if self.path == "/v1/refunds":
            return self.refund()
        assert self.path == "/v1/checkout/sessions"
        assert self.headers["Authorization"] == "Bearer sk_test_terra_fixture_only"
        params = parse_qs(self.rfile.read(int(self.headers["Content-Length"])).decode())
        assert params["line_items[0][price_data][unit_amount]"] == ["3400"]
        assert params["line_items[0][price_data][currency]"] == ["rub"]
        assert params["client_reference_id"] == [self.headers["Idempotency-Key"]]
        self.server.references.append(self.headers["Idempotency-Key"])
        self.send_response(200)
        self.end_headers()
        self.wfile.write(
            b'{"id":"cs_test_fixture","url":"https://checkout.stripe.com/c/pay/cs_test_fixture"}'
        )


def start():
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.references = []
    server.refunds = 0
    server.charge = {}
    threading.Thread(target=server.serve_forever, daemon=True).start()
    atexit.register(server.server_close)
    atexit.register(server.shutdown)
    secret = "whsec_" + secrets.token_hex(32)
    return server, {
        "TERRA_ALLOW_REFUNDS": "full",
        "TERRA_STRIPE_KEY": "sk_test_terra_fixture_only",
        "TERRA_STRIPE_WEBHOOK_SECRET": secret,
        "TERRA_TEST_CHECKOUT_PORT": str(server.server_port),
        "TERRA_CHECKOUT_ORIGIN": "https://shop.example.test",
    }


def exercise(server, env, addr, order, post, get):
    checkout = "/api/member/checkout/" + order
    assert post(checkout, {}, "bob").status_code == 404
    for _ in range(2):
        response = post(checkout, {}, "alice")
        assert response.ok, response.text
        assert response.json()["url"].startswith("https://checkout.stripe.com/")
    assert server.references == ["terra:shop:" + order]
    assert not get("/api/member", "alice")["orders"][0]["paid"]

    def deliver(amount, secret=None, delay=0):
        obj = {
            "id": "cs_test_fixture",
            "payment_status": "paid",
            "mode": "payment",
            "client_reference_id": server.references[0],
            "amount_total": amount,
            "currency": "rub",
        }
        payload = json.dumps(
            {
                "livemode": False,
                "id": "evt_test",
                "type": "checkout.session.completed",
                "data": {"object": obj},
            }
        ).encode()
        ts = int(time.time()) - delay
        sig = hmac.new(
            (secret or env["TERRA_STRIPE_WEBHOOK_SECRET"]).encode(),
            str(ts).encode() + b"." + payload,
            hashlib.sha256,
        ).hexdigest()
        return requests.post(
            addr + "/api/payments/stripe",
            data=payload,
            headers={"Stripe-Signature": f"t={ts},v1={sig}"},
            timeout=5,
        ).status_code

    assert deliver(3400, "wrong") == 401
    assert deliver(3400, delay=3600) == 401
    assert deliver(1) == 409
    assert not get("/office/orders", "reader")[0]["paid"]
    path = "/office/payments/" + order + "/reconcile"
    assert post(path, {}, "agent").status_code == 403
    assert get("/office/orders", "owner")[0]["reconcile"]
    for field, value in [
        ("amount_total", 1),
        ("currency", "usd"),
        ("livemode", True),
        ("payment_status", "unpaid"),
        ("id", "cs_other"),
        ("client_reference_id", "terra:other:" + order),
    ]:
        server.override = {field: value}
        assert post(path, {}, "owner").status_code == 409
    assert not get("/office/orders", "reader")[0]["paid"]
    server.override = {}
    if "TERRA_TEST_DATABASE_URL" in os.environ:
        assert deliver(3400) == 204
        assert get("/office/orders", "reader")[0]["paid"]
    assert post(path, {"amount": 1}, "owner").status_code == 204
    assert get("/office/orders", "reader")[0]["paid"]
    assert post(path, {}, "owner").status_code == 204
    assert deliver(3400) == 204
    assert deliver(3400) == 204
    assert get("/office/orders", "reader")[0]["paid"]
    assert post(checkout, {}, "alice").status_code == 409
    for field, value in [
        ("id", "ch_different"),
        ("amount_refunded", 3500),
        ("payment_intent", "pi_other"),
        ("currency", "usd"),
        ("amount_captured", 2000),
    ]:
        server.charge = {field: value}
        assert post(path, {}, "owner").status_code == 409
    server.charge = {"amount_refunded": 500, "disputed": True}
    assert post(path, {}, "owner").status_code == 204
    row = get("/office/orders", "reader")[0]
    assert row["disputed"] and row["refunded_minor"] == 500 and row["observed"] > 0
    assert get("/api/member", "alice")["orders"][0]["refunded_minor"] == 500
    disputes = "/office/payments/" + order + "/disputes"
    details = {
        "has_evidence": False,
        "submission_count": 0,
        "due_by": 1893456000,
        "past_due": False,
    }
    case = {
        "object": "dispute",
        "id": "dp_sample",
        "charge": "ch_fixture",
        "amount": 2900,
        "currency": "rub",
        "livemode": False,
        "reason": "fraudulent",
        "status": "needs_response",
        "evidence_details": details,
        "evidence": {"customer_name": "never-store-this"},
    }
    server.disputes = {"object": "list", "has_more": False, "data": [case]}
    assert post(disputes, {}, "agent").status_code == 403
    assert post(disputes, {"charge": "other"}, "owner").status_code == 422
    assert requests.get(addr + disputes, timeout=5).status_code == 401
    for bad in [
        {"charge": "ch_wrong"},
        {"currency": "eur"},
        {"amount": 3401},
        {"livemode": True},
        {"evidence_details": {}},
        {"status": "unexpected"},
    ]:
        server.disputes["data"] = [dict(case, **bad)]
        assert post(disputes, {}, "owner").status_code == 409
    server.disputes["data"] = [case, case]
    assert post(disputes, {}, "owner").status_code == 409
    server.disputes.update(data=[case], has_more=True)
    assert post(disputes, {}, "owner").status_code == 409
    assert get(disputes, "owner") == []
    server.disputes["has_more"] = False
    reviewed = post(disputes, {}, "owner")
    assert reviewed.ok and "never-store-this" not in reviewed.text
    assert reviewed.json()["cases"][0]["due_by"] == 1893456000
    details.update(has_evidence=True, submission_count=1, due_by=None)
    case.update(status="under_review")
    assert post(disputes, {}, "owner").json()["revision"] == 2
    checks = get(disputes, "owner")
    assert [r["cases"][0]["submission_count"] for r in checks] == [1, 0]
    assert "never-store-this" not in json.dumps(checks)
    print(
        "Provider dispute history, evidence deadlines, malformed case refusal and redaction OK"
    )
    refund = "/office/payments/" + order + "/refund"
    approval = {"confirm_order": order, "amount_minor": 3400, "currency": "RUB"}
    assert post(refund, approval, "agent").status_code == 403
    assert post(refund, approval, "owner").status_code == 409
    server.charge = {}
    assert post(refund, dict(approval, amount_minor=1), "owner").status_code == 409
    assert (
        post(refund, dict(approval, confirm_order="other"), "owner").status_code == 409
    )
    assert server.refunds == 0
    ambiguous = "TERRA_TEST_DATABASE_URL" in os.environ
    assert post(refund, approval, "owner").status_code == (502 if ambiguous else 202)
    row = get("/office/orders", "owner")[0]
    assert not row["refundable"] and row["refund_request"] == (
        "unconfirmed" if ambiguous else "pending"
    )
    assert post(refund, approval, "owner").status_code == 409
    assert server.refunds == 1
    server.charge = {"amount_refunded": 3400, "disputed": False}
    print("Mock checkout: replay, amount, linked charge, refund and dispute checks OK")


def scheduled(get):
    for _ in range(100):
        row = get("/office/orders", "owner")[0]
        if row["refunded_minor"] == 3400 and not row["disputed"]:
            print("Scheduled charge refresh after restart OK")
            return
        time.sleep(0.05)
    raise AssertionError("Scheduled reconciliation did not update refund")

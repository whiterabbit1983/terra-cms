"""Named origins live outside the site checkout; credentials never follow a redirect."""

import json
import os
import re
import tempfile
from pathlib import Path
from urllib.parse import urlsplit

import requests

from .errors import Failure, http_error
from .registry import command

CONFIG = (
    Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
    / "terra"
    / "remotes.json"
)


def origin(url):
    u = urlsplit(url)
    if (
        not u.hostname
        or u.username is not None
        or u.password is not None
        or u.query
        or u.fragment
        or u.path not in ("", "/")
        or not re.fullmatch(r"[a-zA-Z0-9.\[\]:-]+", u.netloc)
        or (
            u.scheme != "https"
            and not (
                u.scheme == "http" and u.hostname in ("localhost", "127.0.0.1", "::1")
            )
        )
    ):
        raise ValueError("Expected HTTPS origin or loopback HTTP")
    return f"{u.scheme}://{u.netloc}"


def config():
    if CONFIG.exists():
        return json.loads(CONFIG.read_text())
    return {"profiles": {}, "active": None}


def save(data):
    CONFIG.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.NamedTemporaryFile(mode="w", dir=CONFIG.parent, delete=False) as f:
        json.dump(data, f)
    os.replace(f.name, CONFIG)
    return data


@command("remote.add", "local")
def add(client, name: str, url: str, production: bool = False):
    data = config()
    if not re.fullmatch("[a-z][a-z0-9_-]{0,40}", name) or name in data["profiles"]:
        raise ValueError("Invalid or duplicate remote")
    data["profiles"][name] = {
        "url": origin(url),
        "production": production or name == "production",
    }
    return save(data)


@command("remote.use", "local")
def use(client, name: str):
    data = config()
    if name not in data["profiles"]:
        raise ValueError("Unknown remote")
    data["active"] = name
    return save(data)


@command("remote.list", "local")
def listing(client):
    return config()


class Client:
    def __init__(self, remote=None, confirm=False):
        self.remote = remote
        self.confirm = confirm
        self.http = requests.Session()
        self.http.trust_env = False
        self.user = None
        self.bound = None

    def login(self):
        if self.user:
            return self.user
        dest = self.bound or self.target()
        token = os.getenv("TERRA_TOKEN")
        if (
            not token
            or origin(os.getenv("TERRA_TOKEN_ORIGIN") or os.getenv("TERRA_URL", ""))
            != dest["url"]
        ):
            raise Failure(
                "CREDENTIAL_REQUIRED",
                "Set TERRA_TOKEN and bind TERRA_TOKEN_ORIGIN to the selected URL",
            )
        self.bound = dest

        def session():
            data = self.request("v1/session")
            self.http.headers["X-CSRF-TOKEN"] = data["csrf"]
            return data["user"]

        session()
        self.request(
            "v1/login",
            {
                "password": token,
                "code": os.getenv("TERRA_MFA_CODE", ""),
                "client_command": getattr(self, "operation", None),
            },
        )
        self.user = session()
        if not self.user:
            raise Failure("MFA_REQUIRED", "Complete enrollment in the manager")
        return self.user

    def get(self, path, **query):
        self.login()
        return self.request(path, params=query)

    def post(self, path, /, **body):
        self.login()
        return self.request(path, body)

    def target(self):
        data = config()
        name = self.remote or data["active"]
        if not self.remote and os.getenv("TERRA_URL"):
            url = origin(os.environ["TERRA_URL"])
            return {"url": url, "production": url.startswith("https:")}
        if name not in data["profiles"]:
            raise ValueError("Set TERRA_URL or select a remote")
        return data["profiles"][name]

    def request(self, path, body=None, params=None):
        target = self.bound or self.target()
        try:
            r = self.http.request(
                "GET" if body is None else "POST",
                origin(target["url"]) + "/admin/" + path,
                params=params,
                json=body,
                timeout=(6, 75),
                allow_redirects=False,
            )
        except requests.RequestException:
            raise Failure(
                "NETWORK_ERROR", "Request failed; check state before retrying"
            ) from None
        if not 200 <= r.status_code < 300:
            raise http_error(r.status_code)
        if not r.content:
            return None
        try:
            return r.json()
        except ValueError:
            return r.text

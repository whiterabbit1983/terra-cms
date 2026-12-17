"""Disposable two-UID Linux boundary test. No host paths, ports or production data mounted."""

import json
import secrets
import subprocess
import tempfile
import time
from pathlib import Path

from replica import ROOT

IMAGE = "ubuntu:24.04@sha256:534baea6a22c03a63003dbc8dbe78fe34bc0d7e595d9a9dc9834884ff530eb55"
EXE = ROOT / "target/debug/terra-cms"


def docker(*args, check=True):
    return subprocess.run(
        ["docker", *args], check=check, capture_output=True, text=True, timeout=90
    )


with tempfile.TemporaryDirectory() as temp:

    def cli(*args):
        p = subprocess.run(
            [EXE, *args, "--json"],
            env={"PATH": ""},
            cwd=temp,
            timeout=45,
            check=True,
            capture_output=True,
            text=True,
        )
        return json.loads(p.stdout)["data"]

    names = {"north": "11001", "south": "11002"}
    pins = {}
    for site in names:
        cli("new", site)
        pins[site] = cli("release", "keygen", "--key", site + ".key")["verify_key"]
        cli(
            "build",
            "--directory",
            site,
            "--profile",
            "operator",
            "--key",
            site + ".key",
            "--site",
            site,
            "--sequence",
            "1",
            "--output",
            site + ".app",
        )

    container = docker(
        "run",
        "--rm",
        "--detach",
        "--network",
        "none",
        "--security-opt",
        "no-new-privileges",
        "--cap-drop",
        "ALL",
        "--cap-add",
        "CHOWN",
        "--cap-add",
        "FOWNER",
        "--cap-add",
        "DAC_OVERRIDE",
        "--memory",
        "768m",
        "--pids-limit",
        "96",
        IMAGE,
        "sleep",
        "240",
    ).stdout.strip()
    try:

        def execute(*args, check=True):
            result = docker("exec", container, *args, check=False)
            if check and result.returncode:
                raise AssertionError((args[0], result.stderr, result.stdout[:250]))
            return result

        docker("cp", str(EXE), container + ":/root/terra")
        execute("chown", "0:0", "/root/terra")
        execute("chmod", "700", "/root/terra")
        for site, uid in names.items():
            dest = f"/opt/terra/{site}"
            state = f"/var/lib/terra-{site}"
            sock = f"/run/terra-{site}"
            execute("install", "-d", "-m", "0750", "-g", uid, dest)
            execute("install", "-d", "-m", "0700", "-o", uid, "-g", uid, state)
            execute("install", "-d", "-m", "0750", "-o", uid, "-g", uid, sock)
            docker(
                "cp", str(Path(temp) / (site + ".app")), container + ":/root/" + site
            )
            opts = [
                "--profile",
                "operator",
                "--site",
                site,
                "--verify-key",
                pins[site],
                "--directory",
                dest,
            ]
            plan = json.loads(
                execute(
                    "/root/terra",
                    "release",
                    "plan",
                    "--app",
                    "/root/" + site,
                    *opts,
                    "--json",
                ).stdout
            )["data"]
            execute(
                "/root/terra",
                "release",
                "activate",
                "--app",
                "/root/" + site,
                *opts,
                "--expect",
                "none",
                "--sha256",
                plan["candidate"]["sha256"],
                "--stopped",
                "--confirm",
            )
            env = {
                "TERRA_SITE_ID": site,
                "TERRA_VERIFY_KEY": pins[site],
                "TERRA_PROFILE": "operator",
                "TERRA_SOCKET": sock + "/http.sock",
                "TOKIO_WORKER_THREADS": "2",
                "TERRA_STATE_URL": "sqlite://" + state + "/state.sqlite?mode=rwc",
                "TERRA_OFFICE_TOKEN": secrets.token_hex(32),
            }
            docker(
                "exec",
                "--detach",
                "--user",
                uid + ":" + uid,
                *(x for k in env for x in ["-e", k + "=" + env[k]]),
                container,
                "sh",
                "-ec",
                'umask 077; echo $$ > "$1/pid"; exec "$2/current/app"',
                "sh",
                state,
                dest,
            )
            for _ in range(25):
                if (
                    execute(
                        "/root/terra",
                        "release",
                        "probe",
                        *opts,
                        "--socket",
                        sock + "/http.sock",
                        check=False,
                    ).returncode
                    == 0
                ):
                    break
                time.sleep(0.2)
            else:
                raise AssertionError(f"{site}: signed socket probe failed")
        for site, uid in names.items():
            other = next(k for k in names if k != site)
            pid = execute(
                "sh",
                "-ec",
                'read -r pid < "$1"; printf "%s" "$pid"',
                "sh",
                f"/var/lib/terra-{other}/pid",
            ).stdout
            assert pid.isdecimal()
            checks = docker(
                "exec",
                "--user",
                uid + ":" + uid,
                container,
                "sh",
                "-ec",
                """
                set -eu
                grep -q '^CapEff:[[:space:]]*0000000000000000$' /proc/self/status
                test -x "/opt/terra/$1/current/app"
                test ! -w "/opt/terra/$1/current/app"
                test ! -w "/opt/terra/$1"
                test -w "/var/lib/terra-$1/state.sqlite"
                test -S "/run/terra-$1/http.sock"
                test ! -r "/opt/terra/$2/current/app"
                test ! -r "/var/lib/terra-$2/state.sqlite"
                test ! -w "/var/lib/terra-$2"
                test ! -w "/run/terra-$2/http.sock"
                test ! -r "/proc/$3/environ"
                test ! -x /root/terra
                if kill -0 "$3" 2>/dev/null; then exit 1; fi
            """,
                "sh",
                site,
                other,
                pid,
                check=False,
            )
            assert checks.returncode == 0, (site, checks.stderr)
    finally:
        docker("rm", "-f", container, check=False)
print(
    "Two live Operator sites: separate UIDs, private SQLite, sockets, processes and immutable app files OK"
)

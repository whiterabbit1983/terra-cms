"""Compile two isolated policies without installing or loading a kernel policy."""

import subprocess
import tempfile
from pathlib import Path

from replica import ROOT

profile = (ROOT / "deploy/immutable.apparmor").read_text()
dropin = (ROOT / "deploy/immutable-apparmor.conf").read_text()
assert "AssertSecurity=apparmor" in dropin and "AppArmorProfile=terra-%i" in dropin
with tempfile.TemporaryDirectory() as tmp:
    for site, other in [("alpha", "beta"), ("beta", "alpha")]:
        source = profile.replace("company", site)
        assert f"/opt/terra/{site}/releases/*/app mr," in source
        assert f"/var/lib/terra-{site}/inbox.sqlite" in source
        assert f"terra-{other}" not in source
        assert "/etc/terra" not in source and "network inet" not in source
        assert "/opt/terra/*" not in source and "/var/lib/terra-*" not in source
        for strict in [True, False]:
            body = "\n".join(
                line
                for line in source.splitlines()
                if not strict or "/var/lib/" not in line
            )
            path = Path(tmp) / site
            path.write_text(body + "\n")
            result = subprocess.run(
                ["apparmor_parser", "-K", "-S", path],
                capture_output=True,
                check=False,
                timeout=10,
            )
            assert result.returncode == 0 and result.stdout, result.stderr.decode()
print(
    "AppArmor: two isolated Strict and SQLite Operator profiles compiled; no kernel policy loaded"
)

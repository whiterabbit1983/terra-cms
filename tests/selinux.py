"""Compile standalone reference-policy modules, never install or relabel anything."""

import os
import subprocess
import tempfile
from pathlib import Path

deploy = Path(__file__).resolve().parents[1] / "deploy"
prefix = Path(os.environ.get("TERRA_POLICY_PREFIX", "/usr")).resolve()
share = prefix / "share/selinux"
with tempfile.TemporaryDirectory() as tmp:
    for site in ("company", "second"):
        for profile in ("strict", "operator"):
            module = "terra_" + site
            work = Path(tmp) / site / profile
            work.mkdir(parents=True)
            for ext in (".te", ".fc"):
                source = (
                    (deploy / ("terra_company" + ext))
                    .read_text()
                    .replace("company", site)
                )
                if profile == "strict":
                    source = source.split("# SQLite Operator only")[0]
                    assert "_state_t" not in source and "/var/lib/" not in source
                assert module + "_exec_t" in source and module + "_run_t" in source
                (work / (module + ext)).write_text(source)
            subprocess.run(
                [
                    "make",
                    "-f",
                    share / "devel/Makefile",
                    "NAME=default",
                    "AWK=awk",
                    f"PREFIX={prefix}",
                    f"SHAREDIR={share}",
                    module + ".pp",
                ],
                cwd=work,
                check=True,
                timeout=60,
            )
            assert (work / (module + ".pp")).stat().st_size > 0
print("Four per-site SELinux modules compiled; no policy loaded")

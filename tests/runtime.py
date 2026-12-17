"""Check the production crate boundary, not just HTTP route configuration."""

from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
for profile in ("strict", "operator"):
    exe = ROOT / "target/debug" / f"terra-{profile}"
    image = exe.read_bytes()
    if profile == "strict":
        for tag in [
            b"terra_inbox",
            b"TERRA_OFFICE_TOKEN",
            b"/office/inbox",
            b"/api/contact",
        ]:
            assert tag not in image, tag
    for marker in (
        b"/admin/v1/pages",
        b"/admin/site",
        b"/admin/packages",
        b"mcp.serve",
        b"TERRA_TOKEN_ORIGIN",
        b"storage/admin.key",
        b"terra_cms::manager",
        b"terra_cms::cli",
        b"TERRA_FILE_SOURCES",
        b"include_str!",
    ):
        assert marker not in image, (profile, marker)
    with tempfile.TemporaryDirectory() as home:
        for arguments in ([], ["serve"], ["mcp", "serve"], ["init"], ["--help"]):
            result = subprocess.run(
                [exe, *arguments],
                cwd=home,
                env={
                    "TERRA_VERIFY_KEY": "00" * 32,
                    "TERRA_SITE_ID": "demo",
                    "APP_ENV": "development",
                },
                capture_output=True,
                timeout=5,
                check=False,
            )
            assert result.returncode != 0
        assert not list(Path(home).iterdir())
print("Isolated runtime crates: unsigned startup and development commands refused")

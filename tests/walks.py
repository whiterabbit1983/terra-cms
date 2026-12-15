"""Exercise the optional showcase on a disposable, loopback-only installation."""
import os
import re
import shutil
import socket
import subprocess
import tempfile
import time
from pathlib import Path
import requests

ROOT = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    shutil.copy(ROOT / "examples/walks.json", folder / "demo.json")
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    base = f"http://127.0.0.1:{port}"
    env = {k:v for k,v in os.environ.items() if not k.startswith(("TERRA_", "APP_"))}
    proc = subprocess.Popen([ROOT / "target/debug/terra-cms","serve","--port",str(port)],
                            cwd=folder,env=env)
    try:
        session = requests.Session()
        def get(path):
            headers = {"Host":"walks.example"} if path in ("/robots.txt","/sitemap.xml") else {}
            result = session.get(base+path,timeout=5,headers=headers)
            result.raise_for_status()
            return result.text
        for _ in range(120):
            try:
                home = get("/")
                break
            except requests.ConnectionError:
                assert proc.poll() is None
                time.sleep(.1)
        else:
            raise TimeoutError("showcase startup")
        assert "Как проходит день" in home and "Мхи — выходные" in home
        assert 'href="/walks/shore"' in home and "7 км" in home
        assert "Мшистый лес" in get("/walks?page=2")
        trip = get("/walks/shore")
        assert trip.index("900 ₽") < trip.index("2200 ₽")
        assert "причала" in get("/weekend") and "<h1>Маршрут недели" in get("/weekend")
        assert session.get(base+"/go",allow_redirects=False).status_code==301
        assert "Тихая бухта" in get("/search?q=причала")
        assert "https://walks.example/walks/forest" in get("/sitemap.xml")
        assert "/search" not in get("/sitemap.xml") and "Disallow: /admin" in get("/robots.txt")
        fields=dict(re.findall(r'name="(_[a-z]+)" value="([^"]+)"',get("/contact")))
        fields.update(email="visitor@example.test",question="Выходные")
        result=session.post(base+"/account/forms/booking",data=fields,headers={"Accept":"application/json"})
        assert result.status_code==201 and "принята" in result.json()["message"]
        print("Walks showcase OK")
    finally:
        proc.terminate()
        proc.wait(timeout=25)

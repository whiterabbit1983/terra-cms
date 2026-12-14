#!/bin/sh
set -eu
cd "$(dirname "$0")"
name=${1:-stamp}
mkdir -p ../target/packages
rustc --edition 2024 --target wasm32-unknown-unknown -C opt-level=s -C panic=abort -C strip=symbols --crate-type cdylib "$name.rs" -o "../target/packages/$name.wasm"
python3 - "$name" <<'PY'
import base64, json, pathlib, sys
name=sys.argv[1]
output=pathlib.Path("../target/packages")/name
manifest=json.loads(pathlib.Path(name+".json").read_text())
manifest["wasm"]=base64.b64encode(output.with_suffix(".wasm").read_bytes()).decode()
output.with_suffix(".json").write_text(json.dumps(manifest))
PY
echo "target/packages/$name.json"

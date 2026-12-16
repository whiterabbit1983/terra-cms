#!/usr/bin/env bash
# Creates and destroys only this fixture's own database container.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
work=$(mktemp -d)
pw=$(openssl rand -hex 24)
container=$(docker run --rm -d -e POSTGRES_PASSWORD="$pw" -p 127.0.0.1::5432 postgres:17-alpine)
trap 'docker stop "$container" >/dev/null; rm -rf "$work"' EXIT
port=$(docker port "$container" 5432/tcp | cut -d: -f2)
for i in {1..30}; do docker exec "$container" pg_isready -h 127.0.0.1 -U postgres >/dev/null && break; sleep .5; done
cp setup.sh demo.json "$work"
for suite in body_store media;do
docker exec "$container" createdb -U postgres "$suite"
export TERRA_TEST_DATABASE_URL="postgres://postgres:$pw@127.0.0.1:$port/$suite"
python3 "tests/$suite.py"
(
cd "$work"
sh setup.sh
export TERRA_DATABASE_URL="$TERRA_TEST_DATABASE_URL"
sql(){ docker exec "$container" psql -v ON_ERROR_STOP=1 -U postgres -d "$suite" -c "$1"; }
check(){ "$root/target/debug/terra-cms" archive "$@"; }
check | grep '"candidates":0'
sql "INSERT INTO document_bodies VALUES(encode(sha256('orphan'::bytea),'base64'),'orphan')"
approval=$(check | python3 -c 'import json,sys;r=json.load(sys.stdin);assert r["candidates"]==1;print(r["approval"])')
if check invalid;then exit 1;fi
sql "UPDATE document_bodies SET source='bad' WHERE source='orphan'"
if check "$approval";then exit 1;fi
sql "UPDATE document_bodies SET source='orphan' WHERE source='bad'"
check "$approval" | grep '"deleted":1'
check | grep '"candidates":0'
)
done
echo 'PostgreSQL offline archive OK'

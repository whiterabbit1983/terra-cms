#!/usr/bin/env bash
# Private ephemeral PostgreSQL; never use caller-supplied database URLs.
set -euo pipefail
cd "$(dirname "$0")/.."
unset TERRA_TEST_PREVIOUS_BINARY
pw=$(openssl rand -hex 24)
id=$(docker run --rm -d -e POSTGRES_PASSWORD="$pw" -p 127.0.0.1::5432 postgres:17-alpine)
trap 'docker stop "$id" >/dev/null' EXIT
port=$(docker port "$id" 5432/tcp | cut -d: -f2)
for _ in {1..60}; do
    docker exec "$id" pg_isready -h 127.0.0.1 -U postgres >/dev/null && break
    sleep .5
done
for suite in commerce immutable tree table seo; do
    docker exec "$id" createdb -U postgres "$suite"
    TERRA_TEST_DATABASE_URL="postgres://postgres:$pw@127.0.0.1:$port/$suite" python3 "tests/$suite.py"
done

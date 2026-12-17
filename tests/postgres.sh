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
    if [[ $suite == commerce ]]; then
        docker exec "$id" createdb -U postgres recovery
        (
            dir=$(mktemp -d)
            trap 'rm -rf "$dir"' EXIT
            export TERRA_SNAPSHOT_URL="postgres://postgres:$pw@127.0.0.1:$port/commerce"
            export TERRA_RESTORE_URL="postgres://postgres:$pw@127.0.0.1:$port/recovery"
            transfer() { PATH='' target/debug/terra-cms release "$@" --stopped --confirm --json; }
            snapshot() { transfer snapshot --database postgres:commerce --output "$dir/state.pg" --site shop; }
            restore() { transfer restore --database "$dir/state.pg" --output postgres:recovery --site "$1" --sha256 "$2"; }
            hash=$(snapshot | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"]["sha256"])')
            if snapshot || restore shop "$(printf '%064d' 0)" || restore wrong "$hash"; then exit 1; fi
            restore shop "$hash"
            if restore shop "$hash"; then exit 1; fi
            for db in commerce recovery; do
                result=$(docker exec "$id" psql -U postgres -d "$db" -Atc 'SELECT (SELECT count(*) FROM terra_members),(SELECT count(*) FROM terra_member_orders),(SELECT count(*) FROM terra_checkouts WHERE paid=1),(SELECT count(*) FROM terra_member_sessions),(SELECT count(*) FROM terra_member_proofs),(SELECT count(*) FROM terra_invites)')
                if [[ $db == recovery ]]; then
                    [[ "$result" == '2|1|1|0|0|0' ]]
                else
                    [[ "$result" == '2|1|1|1|'* ]]
                fi
            done
            echo "Native PostgreSQL recovery: hash, transactional rollback, credential filtering, no overwrite OK"
        )
    fi
done

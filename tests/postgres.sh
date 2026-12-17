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
# Operator accounts own only their schema objects. Neither database ownership nor
# the bootstrap superuser credentials are passed to either application.
shop_pw=$(openssl rand -hex 24)
site_pw=$(openssl rand -hex 24)
trial_pw=$(openssl rand -hex 24)
provision() {
    local db=$1 role=$2 password=$3
    docker exec "$id" createdb -U postgres "$db"
    docker exec -i "$id" psql -X -q -v ON_ERROR_STOP=1 -U postgres -d "$db" <<SQL
CREATE ROLE $role LOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '$password';
REVOKE ALL ON DATABASE $db FROM PUBLIC;
GRANT CONNECT ON DATABASE $db TO $role;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE,CREATE ON SCHEMA public TO $role;
SQL
}
provision commerce shop_app "$shop_pw"
provision immutable site_app "$site_pw"
provision recovery trial_app "$trial_pw"
drill_pw=$(openssl rand -hex 24)
provision drill drill_app "$drill_pw"
export TERRA_TEST_DRILL_URL="postgres://drill_app:$drill_pw@127.0.0.1:$port/drill"
sql_as() {
    docker exec -e PGPASSWORD="$2" "$id" psql -X -w -v ON_ERROR_STOP=1 -h 127.0.0.1 -U "$1" -d "$3" -Atc "$4"
}
check_boundary() {
    local role=$1 password=$2 db=$3 other=$4 result
    [[ $(sql_as "$role" "$password" "$db" 'SELECT current_user') == "$role" ]]
    if result=$(sql_as "$role" "$password" "$other" 'SELECT 1' 2>&1); then exit 1; fi
    [[ $result == *'permission denied for database'* ]]
    if result=$(sql_as "$role" "$password" "$db" 'SET ROLE postgres' 2>&1); then exit 1; fi
    [[ $result == *'permission denied'* ]]
}
check_boundary shop_app "$shop_pw" commerce immutable
check_boundary site_app "$site_pw" immutable commerce
check_boundary shop_app "$shop_pw" commerce recovery
check_boundary trial_app "$trial_pw" recovery commerce
check_boundary drill_app "$drill_pw" drill commerce
echo "Dedicated Operator roles: own login, neighboring database and role escalation checks OK"
for suite in commerce immutable tree table seo; do
    case "$suite" in
        commerce) credentials="shop_app:$shop_pw" ;;
        immutable) credentials="site_app:$site_pw" ;;
        *) docker exec "$id" createdb -U postgres "$suite"; credentials="postgres:$pw" ;;
    esac
    TERRA_TEST_DATABASE_URL="postgres://$credentials@127.0.0.1:$port/$suite" python3 "tests/$suite.py"
    if [[ $suite == commerce ]]; then
        (
            dir=$(mktemp -d)
            trap 'rm -rf "$dir"' EXIT
            export TERRA_SNAPSHOT_URL="postgres://shop_app:$shop_pw@127.0.0.1:$port/commerce"
            export TERRA_RESTORE_URL="postgres://trial_app:$trial_pw@127.0.0.1:$port/recovery"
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
            # A restricted snapshot must fail rather than silently omit rows.
            sql_as shop_app "$shop_pw" commerce 'ALTER TABLE terra_orders ENABLE ROW LEVEL SECURITY; ALTER TABLE terra_orders FORCE ROW LEVEL SECURITY' >/dev/null
            [[ $(sql_as shop_app "$shop_pw" commerce 'SELECT count(*) FROM terra_orders') == 0 ]]
            if transfer snapshot --database postgres:commerce --output "$dir/incomplete.pg" --site shop >"$dir/result"; then exit 1; fi
            grep -q 'row-level security' "$dir/result"
            [[ ! -e "$dir/incomplete.pg" ]]
            echo "Native PostgreSQL recovery: hash, transactional rollback, credential filtering, RLS refusal, no overwrite OK"
        )
    fi
done

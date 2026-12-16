#!/usr/bin/env bash
# No production env files, fixed host ports, pre-existing volumes or real certificates.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
project=terracheck$(openssl rand -hex 8)
export TERRA_PORT=0
compose(){ docker compose --env-file /dev/null -f compose.yaml -p "$project" "$@"; }
cleanup(){
    compose down -v --rmi local --remove-orphans
    rm -rf "$work"
}
trap cleanup EXIT
compose config -q
compose build
compose run --rm cms init https://example.org
compose run --rm cms schema apply
compose up --no-build -d --wait --wait-timeout 90
compose exec -T cms terra-cms probe
port=$(compose port cms 8000)
curl --fail --silent --show-error -H "Host: example.org" "http://$port/account/ready"
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=example.org -addext subjectAltName=DNS:example.org \
    -keyout "$work/privkey.pem" -out "$work/fullchain.pem" 2>/dev/null
docker run --rm --network "container:$(compose ps -q cms)" \
    -v "$work:/etc/terra/tls:ro" -v "$PWD/deploy/nginx.conf:/etc/nginx/conf.d/default.conf:ro" \
    nginx:stable-alpine sh -ec '
      nginx -t
      nginx
      curl -fsS --cacert /etc/terra/tls/fullchain.pem --resolve example.org:443:127.0.0.1 https://example.org/admin | grep -q TERRA
      test "$(curl -s --cacert /etc/terra/tls/fullchain.pem --resolve example.org:443:127.0.0.1 -o /dev/null -w "%{http_code}" https://example.org/account/ready)" = 404
    '
compose restart cms
compose up --no-build -d --wait --wait-timeout 90
compose exec -T cms terra-cms probe
echo "Isolated Compose, TLS proxy and restart OK"

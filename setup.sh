#!/bin/sh
set -eu
cd "$(dirname "$0")"
umask 077
mkdir -p storage
if [ ! -f .env ]; then
  printf 'APP_NAME=Terra\nAPP_ENV=local\nAPP_URL=http://127.0.0.1:8000\nAPP_DEBUG=false\nAPP_KEY=base64:%s\nSESSION_DRIVER=memory\n' "$(openssl rand -base64 32)" > .env
fi
test -f storage/admin.key || openssl rand -hex 24 > storage/admin.key
test -f storage/site.json || cp demo.json storage/site.json
echo 'Пароль для /admin находится в storage/admin.key'

#!/bin/sh
set -eu
umask 077
if [ "$1" = serve ]; then
    terra-cms doctor --production
    exec terra-cms serve --host 0.0.0.0 --port 8000
fi
exec terra-cms "$@"

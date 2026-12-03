#!/bin/sh
set -eu

mkdir -p storage/app storage/logs storage/framework/sessions

# Apply migrations before the first request, unless the deployment runs them
# separately (set RUN_MIGRATIONS=false when several replicas share one database).
if [ "${RUN_MIGRATIONS:-true}" != "false" ] && [ "${1:-}" = "serve" ]; then
    /app/artifoster migrate --force
fi

exec /app/artifoster "$@"

#!/bin/sh
set -eu

mkdir -p storage/app storage/logs storage/framework/sessions

# A container runtime may mount secrets as files under /run/secrets. Export the
# application key before the framework starts, so it stays out of the image, the
# compose file and `docker inspect`. A missing file is simply ignored. Add a line
# here when the app starts reading another secret.
load_secret() {
    if [ -f "/run/secrets/$2" ]; then
        value="$(cat "/run/secrets/$2")"
        if [ -n "$value" ]; then
            export "$1=$value"
        fi
    fi
}

load_secret APP_KEY app_key

# Apply migrations before the first request, unless the supervisor runs them
# separately (set RUN_MIGRATIONS=false when several replicas share one database).
if [ "${RUN_MIGRATIONS:-true}" != "false" ] && [ "${1:-}" = "serve" ]; then
    /app/artifoster migrate --force
fi

exec /app/artifoster "$@"

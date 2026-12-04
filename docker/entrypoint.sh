#!/bin/sh
set -eu

mkdir -p storage/app storage/logs storage/framework/sessions

# A container runtime may mount secrets as files under /run/secrets. Export the
# ones the framework reads before it starts, so their values stay out of the
# image, the compose file and `docker inspect`. A missing file is simply ignored.
load_secret() {
    if [ -f "/run/secrets/$2" ]; then
        value="$(cat "/run/secrets/$2")"
        if [ -n "$value" ]; then
            export "$1=$value"
        fi
    fi
}

load_secret APP_KEY app_key
load_secret SENTRY_DSN sentry_dsn
load_secret RESEND_API_KEY resend_api_key
load_secret TELNYX_KEY telnyx_key
load_secret SLACK_BOT_TOKEN slack_bot_token
load_secret SLACK_SIGNING_SECRET slack_signing_secret
load_secret AWS_SECRET_ACCESS_KEY aws_secret_access_key

# Apply migrations before the first request, unless the supervisor runs them
# separately (set RUN_MIGRATIONS=false when several replicas share one database).
if [ "${RUN_MIGRATIONS:-true}" != "false" ] && [ "${1:-}" = "serve" ]; then
    /app/artifoster migrate --force
fi

exec /app/artifoster "$@"

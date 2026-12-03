# syntax=docker/dockerfile:1

# Build the frontend assets that the server reads from public/build.
FROM node:26.14.0-bookworm-slim AS assets

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY . .
RUN npm run build

# Build the release binary. Dependencies compile in an earlier layer so source
# changes only rebuild the application crates.
FROM rust:1.100.1-bookworm AS builder

WORKDIR /app
ENV CARGO_TARGET_DIR=/app/target \
    CARGO_INCREMENTAL=0

COPY Cargo.toml Cargo.lock build.rs ./
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && printf '\n' > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf target/release/artifoster target/release/deps/artifoster-*

# Discard the dummy crate's artifacts and fingerprints too, or Cargo may
# consider the real sources fresh because Docker preserves older modification
# times.
RUN rm -rf target/release/artifoster \
    target/release/artifoster.d \
    target/release/libapp.* \
    target/release/build/artifoster \
    target/release/deps/artifoster-* \
    target/release/.fingerprint/artifoster-*

COPY . .
RUN cargo build --release --locked \
    && target/release/artifoster --help | grep -q serve

# Run the binary next to the directories it reads at runtime: public,
# resources/views and a writable storage.
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 artifoster \
    && useradd --system --uid 10001 --gid artifoster --home-dir /app --shell /usr/sbin/nologin artifoster

WORKDIR /app

# Database sessions: the cookie driver's 4 KB browser limit is too small for the
# passkey login state once an instance has more than a few dozen credentials.
ENV APP_ENV=production \
    APP_DEBUG=false \
    APP_NAME=Artifoster \
    SESSION_DRIVER=database \
    SESSION_TABLE=sessions \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    DB_CONNECTION=sqlite \
    DATABASE_URL="sqlite://storage/app/database.sqlite?mode=rwc" \
    LOG_CHANNEL=stderr \
    RUN_MIGRATIONS=true

COPY --from=builder --chown=artifoster:artifoster /app/target/release/artifoster ./artifoster
COPY --from=assets --chown=artifoster:artifoster /app/public ./public
COPY --chown=artifoster:artifoster resources/views ./resources/views
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh

RUN chmod +x /usr/local/bin/entrypoint.sh ./artifoster \
    && mkdir -p storage/app storage/logs storage/framework/sessions \
    && chown -R artifoster:artifoster storage

USER artifoster

EXPOSE 8000
VOLUME ["/app/storage"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
    CMD curl --fail --silent --show-error --max-time 4 "http://127.0.0.1:${SERVER_PORT}/up" || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
CMD ["serve"]

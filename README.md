# Artifoster

A self-hosted home for the small web apps your AI agents build. Publish a page,
give the user a URL, and update it in place when they ask for changes.

Artifacts are driven by agents, not by a web form. A user points their agent at
`/skill.md`; the agent signs in with an SSH key, or starts a device login the user
approves, and then publishes with a bearer token. Accounts use passkeys and SSH
keys, with no OAuth app and no API key to copy.

Built with [Laravel Rust](https://laravel.com/rust) and server-rendered
[MiniJinja](https://docs.rs/minijinja) templates on a SQLite database. Tailwind
and Vite Plus build the stylesheet; the server is a single Axum/Tokio binary.

## Requirements

- [mise](https://mise.jdx.dev) (installs Rust, Node and the Laravel CLI)
- Git

## Setup

```sh
mise install
cp .env.example .env   # first checkout only
mise run key           # first checkout only
mise run setup
mise run dev
```

The console is then available at <http://localhost:8000>. Published artifacts
default to <http://127.0.0.1:8000>, a separate origin on the same server.
`laravel new` generated the `APP_KEY` for the original checkout; `mise run key`
writes one for a fresh one.

## Signing in

There are no OAuth apps to create. An account can be created with a passkey or
with an SSH key, and any number of sign-in methods can be attached to it.

- **Passkeys** use WebAuthn. On `localhost` the browser allows WebAuthn over
  HTTP; in production the site must be served over HTTPS. The relying party
  defaults to `APP_URL`; set `WEBAUTHN_RP_ID`, `WEBAUTHN_RP_ORIGIN`, and
  `WEBAUTHN_RP_NAME` when the public origin differs from the internal one.
  Registration requires a discoverable (resident) credential, so the
  usernameless picker can find it. Use an authenticator that supports passkeys;
  a plain security key that cannot store resident credentials will be rejected.
- **SSH keys** log in on their own; a new key creates an account. To attach a key
  to an existing account, the agent runs the helper with `--bootstrap`; the user
  only opens the approval URL and approves with their passkey, and the key is
  linked at the same time. The Account page still offers a one-time code as a
  manual fallback. After that, `scripts/artifoster-login.py` signs a challenge,
  returns an agent token, and prints a one-time URL that signs the browser in.

Every method resolves to the same `users.id`, so adding a passkey or SSH key
never creates a second account. The account page lists all credentials and lets
you revoke them.

Public sign-ups are open by default. Set `SIGNUPS_ENABLED=false` on a private
instance to stop a passkey or an unlinked SSH key from creating an account after
the first user exists. An instance with no users still allows one sign-up, so you
can close sign-ups before creating the first account instead of turning them on
and restarting. Existing passkeys and SSH keys keep signing in, and signed-in
users can still add credentials.

The older device-code flow is still available for agents that cannot use an SSH
key: the user approves the agent while signed in with a passkey or SSH key.

## Artifact origin

Artifacts are untrusted HTML and JavaScript, so they must not share an origin with
the console. Set `ARTIFACTS_URL` to a different origin:

```ini
APP_URL=https://artifoster.example.com
ARTIFACTS_URL=https://artifacts.artifoster.example.com
```

Both hosts point at the same server. In production Laravel trusts `APP_URL` and
its subdomains, so an `artifacts.` subdomain works without extra host config; a
completely different domain must be added to the trusted hosts in `src/app.rs`.
Local development already uses two origins (`localhost` and `127.0.0.1`). The
app refuses to start when the two URLs share a host: cookies ignore ports, so a
same-host setup would let any published artifact read the console session.

Artifacts are stored in the database as files, up to 5 MB and 200 files each. A
`PUT /api/artifacts/{slug}` creates the artifact or publishes a new version when
the request includes `files`. Slugs are unique per account; the public URL
combines a random public id with the slug, such as
`/a/7Kd2qLm4xR8vN1cP/inches-to-cm/`.

The main URL always serves the latest version. Every previous version stays
available at `/a/{public_id}/{slug}/v/{version}/`, including its own entry point
and files, so an old link never changes underneath the person using it. Public
responses ask browsers and caches to revalidate (`max-age=0`); unlisted and
private responses are `no-store`. Versioned URLs are stable, not immutable, so
switching an artifact to private takes effect on the next request. Updates that
only change a title, description or visibility do not create a new version.

## Sharing private artifacts

A private artifact stays out of the public index and cannot be opened from its
plain URL. Its page in the console offers **Share privately**: create a link that
grants anyone holding it access without an account. Choose a 24-hour, 7-day,
30-day or non-expiring link, and revoke any link later from the same page.

Share links are stored only as a hash; the link is shown once when it is created
and cannot be displayed again. It is bound to the artifact origin. Opening one
redirects to a `/_p/{token}/{slug}/` capability URL. The server re-checks the
share on every request, so revoking the link returns 404 on the next request.
No ambient cookie is used, so one artifact cannot read another artifact's private
content. Share links survive new versions, and changing an artifact's visibility
does not silently create one.

## Agent login

The preferred path is an SSH key:

1. The user links a key once from **Account** → **Link an SSH key**, which gives a
   one-time code.
2. The agent runs `scripts/artifoster-login.py --link-code CODE`. The server
   verifies an `ssh-keygen -Y sign` signature, stores the key's fingerprint, and
   binds it to the account.
3. Later logins run the same script without `--link-code`. It returns a bearer
   token and a one-time browser URL. Tokens appear under **Connected agents** and
   can be revoked.

Agents without SSH access can still use the device-code flow: `POST
/api/agent/login`, the user approves the code while signed in, and the agent
polls `POST /api/agent/login/token`. Tokens are stored hashed and expire after
90 days; reconnect to mint a new one.

The full API, including file formats and visibility rules, is served at
`/skill.md` and in [`resources/skill.md`](resources/skill.md). The helper script is
served at `/artifoster-login.py`.

## Tasks

| Task | What it does |
| --- | --- |
| `mise run setup` | Install frontend dependencies and migrate the database |
| `mise run key` | Generate the application key in `.env` |
| `mise run dev` | Run the server, queue worker and Vite together |
| `mise run migrate` | Apply pending migrations |
| `mise run build` | Build frontend assets and a release binary |
| `mise run docker-build` | Build the production container image |
| `mise run test` | Run the Rust test suite |
| `mise run lint` | Check Rust formatting, Clippy and the frontend |
| `mise run check` | Run everything CI runs |
| `mise run fmt` | Format Rust and frontend code |

## Deployment

`mise run docker-build` builds a production image with the frontend assets and a
release binary. It serves on port 8000, runs as an unprivileged user, and keeps
its SQLite database and logs in the `/app/storage` volume:

```sh
mise run docker-build
docker run --detach --name artifoster --publish 8000:8000 \
  --env-file .env.production \
  --volume artifoster-storage:/app/storage \
  --restart unless-stopped \
  artifoster
```

Put `APP_KEY`, `APP_URL`, and `ARTIFACTS_URL` in `.env.production` rather than on
the command line so they stay out of shell history and the process list. Docker
still records the container environment in `docker inspect`; use Docker secrets or
restrict access to the Docker socket if that matters. Generate `APP_KEY` once and
reuse it; a new key makes existing encrypted data unreadable. `APP_URL` and
`ARTIFACTS_URL` must use different hosts in production, and passkeys require
HTTPS. If you start the file from `.env.example`, change `APP_ENV` to
`production`, set `APP_DEBUG=false`, and replace the local URLs.

The image sets `APP_ENV=production`, `APP_DEBUG=false`, `SESSION_DRIVER=database`,
and the SQLite defaults. Database sessions matter: the passkey login state can
exceed the 4 KB browser cookie limit. If you put a reverse proxy in front of the
container, set `TRUSTED_PROXIES` to the proxy's IPs or CIDRs (for example
`TRUSTED_PROXIES=10.0.0.0/8`). Otherwise every request looks like it came from the
proxy and the per-IP throttles collapse into one global bucket. Never use `*`
unless the proxy overwrites `X-Forwarded-For` itself.

The entrypoint applies pending migrations (`migrate --force`) before serving.
When several replicas share a database, set `RUN_MIGRATIONS=false` and run
migrations once per deploy instead. Run that migration before switching an
existing deployment to the database session driver: the `sessions` table must
exist, and existing cookie sessions are invalidated by the switch.

```sh
docker run --rm --env-file .env.production --volume artifoster-storage:/app/storage \
  artifoster migrate --force
```

The image answers `/up` for health checks. Run queued jobs and the scheduler as
separate containers with `artifoster queue:work` and `artifoster schedule:run`
(once a minute). A shared PostgreSQL or MySQL database works by setting
`DB_CONNECTION` and `DATABASE_URL`; build with the matching `laravel-rust`
database feature as described under [Database](#database).

## Database

SQLite is the default for local development and small self-hosted installs:
`storage/app/database.sqlite`. To use PostgreSQL or MySQL, swap the
`database-sqlite` feature on `laravel-rust` in `Cargo.toml` and point
`DATABASE_URL` at the server.

## Architecture

[![Artifoster system architecture](docs/architecture.png)](docs/architecture.svg)

One process serves three HTTP surfaces: the signed-in console, the bearer-token
agent API, and a separate artifact origin so published JavaScript cannot reach
the console's session. The vector source is
[docs/architecture.svg](docs/architecture.svg).

## Project layout

See [AGENTS.md](AGENTS.md) for the layout, conventions and framework guidance.
Framework docs are bundled with the installed crate; the skills under
`.agents/skills/` explain how to find the version-matched guides.

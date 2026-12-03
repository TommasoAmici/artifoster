# Artifoster

A self-hosted home for the small web apps your AI agents build. Publish a page,
give the user a URL, and update it in place when they ask for changes.

Artifacts are driven by agents, not by a web form. A user points their agent at
`/skill.md`; the agent starts a device login, the user approves it in the browser,
and the agent publishes with a bearer token. No account form, no API key to copy.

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

Add `GITHUB_CLIENT_ID` / `GITHUB_CLIENT_SECRET` or `GOOGLE_CLIENT_ID` /
`GOOGLE_CLIENT_SECRET` to `.env`, with `/auth/{provider}/callback` registered as
the callback URL. In `local` only, the login page also offers an email-only form
so the app is usable before OAuth is configured.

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
Local development already uses two origins (`localhost` and `127.0.0.1`).

Artifacts are stored in the database as files, up to 5 MB and 200 files each. A
`PUT /api/artifacts/{slug}` creates the artifact or publishes a new version.

## Agent login

1. The agent calls `POST /api/agent/login` with its name and receives a device
   code and a verification URL.
2. The user opens the URL, signs in if needed, and approves the agent.
3. The agent polls `POST /api/agent/login/token` and receives a bearer token,
   shown under **Connected agents** where it can be revoked.

Tokens are stored hashed. The full API, including file formats and visibility
rules, is served at `/skill.md` and in [`resources/skill.md`](resources/skill.md).

## Tasks

| Task | What it does |
| --- | --- |
| `mise run setup` | Install frontend dependencies and migrate the database |
| `mise run key` | Generate the application key in `.env` |
| `mise run dev` | Run the server, queue worker and Vite together |
| `mise run migrate` | Apply pending migrations |
| `mise run build` | Build frontend assets and a release binary |
| `mise run test` | Run the Rust test suite |
| `mise run lint` | Check Rust formatting, Clippy and the frontend |
| `mise run check` | Run everything CI runs |
| `mise run fmt` | Format Rust and frontend code |

## Database

SQLite is the default for local development and small self-hosted installs:
`storage/app/database.sqlite`. To use PostgreSQL or MySQL, swap the
`database-sqlite` feature on `laravel-rust` in `Cargo.toml` and point
`DATABASE_URL` at the server.

## Project layout

See [AGENTS.md](AGENTS.md) for the layout, conventions and framework guidance.
Framework docs are bundled with the installed crate; the skills under
`.agents/skills/` explain how to find the version-matched guides.

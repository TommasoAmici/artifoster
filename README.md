# Artifoster

A self-hosted alternative to Claude artifacts: save, render and share small
self-contained web documents.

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

The app is then available at <http://127.0.0.1:8000>. `laravel new` generated the
`APP_KEY` for the original checkout; `mise run key` writes one for a fresh one.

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

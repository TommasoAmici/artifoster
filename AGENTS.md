# Working on artifoster

## Ground rules

These apply to every change in this repository, including agents.

### Commits are atomic

- One logical change per commit. A commit should be reviewable, revertible and
  testable on its own: it compiles, it passes its own tests, and its message
  explains why it exists.
- Do not mix refactors, formatting, dependency bumps and behavior changes in the
  same commit. If a change needs a rename first, commit the rename, then the
  behavior.
- Keep the tree green at every commit. Never commit work that leaves `main`
  broken in order to reach a later commit that fixes it.
- Commit as you go. Do not batch a day of work into one "progress" commit, and do
  not leave finished work uncommitted at the end of a task.
- Message format: a short imperative subject (`Add artwork search endpoint`),
  a blank line, then a body that states what changed and why. Mention the
  verification you ran when it is not obvious.

### Always work in a worktree

- Every task starts in its own worktree, created with `git twig new`, never with
  `git worktree add` and never by editing `main` directly.
- `git twig new -b <branch> ../<name> HEAD` from the main checkout, then work in
  the new path.
- When a change is finished and verified, land it on `main` and delete the
  worktree without asking. Merge from the main checkout (`git merge --ff-only
  <branch>` when it fast-forwards), rerun `mise run check` if the merge was not a
  fast-forward, then remove the worktree with `git twig remove <path>`. Leave the
  merged branch in place unless its deletion is explicitly requested.
- Branch names are prefixed by intent: `feat/`, `fix/`, `refactor/`, `docs/`,
  `chore/`.
- Do not use a worktree someone else created without confirming it is yours to
  use. Inspect with `git twig list` before creating or removing anything.

### Tools come from mise

- Every tool the project needs is declared in `mise.toml` and installed with
  `mise use` / `mise install`. No Homebrew, `npm -g`, `pip install --user`, or
  downloaded installers.
- Pin versions in `mise.toml`. Tool versions are part of the build: bumping one
  is its own commit.
- Run tools through mise (`mise exec -- <tool>`) when the shell does not already
  have the shim on `PATH`. Do not fall back to a globally installed copy.

### Tasks live in mise, not make

- Every repeatable workflow — build, test, lint, format, typecheck, dev server,
  migrations, release — is a task in `mise.toml`'s `[tasks]` table, run with
  `mise run <name>`.
- There is no `Makefile`, `justfile`, `Taskfile`, or task-runner dependency.
  mise already provides dependency resolution, task dependencies, environment
  and tool setup; a second runner would duplicate it and drift from it.
- Tasks call the pinned tools directly (`cargo test`, `pytest`, `pnpm build`),
  not a script that re-implements the tool's CLI. Keep the task body to the
  invocation plus the few lines that genuinely coordinate it.
- Name tasks by what a person wants (`test`, `lint`, `check`, `dev`), and give
  them `description`, `depends`, and `sources`/`outputs` where caching or
  ordering matters. `mise tasks` must remain an accurate map of the workflow.
- `check` is the one task that runs everything CI runs. If a workflow matters
  enough to run by hand, it is a task; if it matters enough to trust, it is in
  `check`.

### Scripts are code

- Prefer a short command or a `mise` task over a one-off shell incantation.
- When logic grows past a couple of lines — loops, parsing, conditionals, JSON
  handling — write a Python script in `scripts/` and commit it. Python is the
  default language for glue, checks and generators.
- Scripts must be readable, take arguments or flags instead of hardcoded paths,
  exit non-zero on failure, and be usable by the next person without editing
  them.

### Be ambitious

- Aim at the real problem, not a demo of it. Prefer the design that will still be
  right when the project is ten times larger.
- Build the whole thing: the implementation, the tests, the tooling, and the
  docs that make it usable. Half-finished is not a milestone.
- When a requirement is ambiguous, pick the interpretation that produces the most
  useful working system, state the assumption in the commit or plan, and move.
- Keep the ambition honest: every ambitious change still lands as small atomic
  commits, in a worktree, with the tools pinned.

## Verification

- Run the narrowest check that can fail while iterating; run `mise run check`
  before committing.
- Do not commit with failing tests, and do not skip a check because it was slow
  last time.

## Laravel Rust

This is a full-stack Laravel for Rust application with server-rendered
MiniJinja templates and Tailwind, built with Vite Plus. The stack-specific
guidance below comes from the scaffold and applies alongside the rules above.

### Layout

- `src/app.rs` — Application configuration, migrations, auth, routing and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/models/` — Database models, factories and policies.
- `src/config/` — Configuration structs.
- `database/migrations/` — Migrations compiled into the binary.
- `resources/views/` — MiniJinja templates; page views at the root, shared layouts under `layouts/`.
- `resources/css/` — Tailwind entry point.
- `tests/` — HTTP feature tests (`#[laravel::test]`).

### Commands

- Apply migrations: `mise run migrate`
- Run the app, queue worker and Vite: `mise run dev`
- Run tests: `cargo test` (filter with a name, e.g. `cargo test artifacts`)
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build`
- Run everything CI runs: `mise run check`

### Conventions

- Read the framework docs bundled with the installed `laravel-rust` version before
  using or changing a framework API. Never guess Laravel Rust APIs from Laravel
  PHP or other Rust frameworks; the `writing-laravel-rust-apps` skill explains how
  to locate them.
- Match sibling files before adding code. Keep a model, its policy and its factory
  in one file; group small sets of events or listeners together.
- Keep handlers lean and resource-oriented (`index`, `show`, `create`, `store`,
  `edit`, `update`, `destroy`). Add a focused sub-resource handler for operations
  outside those verbs.
- Write expressive, direct, idiomatic Rust. Prefer concrete types and visible
  control flow over speculative abstractions. Comment only a non-obvious *why*.
- Test behavior through the HTTP stack with `#[laravel::test]` and subsystem fakes.
  Do not test framework behavior itself.
- Render pages with `view("name", data! { .. })` and return a `View`. Keep markup
  in `resources/views`, use `{% extends "layouts.app" %}` for shared structure, and
  remember that `{{ .. }}` escapes output; use `|safe` or `with_html` only for
  trusted HTML.
- Styles come from `resources/css/app.css` through the `vite(..)` helper; there is
  no client-side framework or bundler entry point for application code.

### Skills

Load the relevant skill under `.agents/skills/` for framework work:

- `writing-laravel-rust-apps` — version-matched docs, structure, handlers, style
- `database-and-models` — models, typed queries, relationships, migrations
- `validation-and-input` — typed request bodies, query structs, authorization
- `auth-and-authorization` — sessions, auth pages, policies, permissions
- `queues-and-workflows` — jobs, workflows, events, listeners, scheduling
- `testing-laravel-rust-apps` — feature tests, factories, fakes

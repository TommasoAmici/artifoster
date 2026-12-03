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
  the new path. Keep the worktree for the life of the task; remove it with
  `git twig remove <path>` only after its branch is merged and the user agrees.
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

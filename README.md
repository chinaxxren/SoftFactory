# Software Factory

A Rust + GPUI desktop control plane inspired by the captured `@0xCodez` post.

## Current MVP

- Decide: project principles, goals, and empirical research cards
- Enforce: executable checks, mutation checks, and cross-platform gates
- Split: two builders + two anonymous reviewers, capped at two rounds
- Land: one queue, batches of at most three changes, Windows/macOS/Linux gates
- Improve: daily A/B experiment queue and durable decision memory
- Local “source post” documentation and eight downloaded slide images under `docs/`
- Development roadmap: [`docs/development-plan.md`](docs/development-plan.md)
- Persistent local state for tickets, factory progress, the latest notice, and the run journal
- Local workspace gate that runs `cargo +nightly check --quiet` from `FORGEFLOW_WORKSPACE` or the current directory
- Git land-check summary with branch name, changed-file count, and clean/dirty state
- Truncated unstaged diff preview for land review
- Split-stage builder workspace provisioning through detached Git worktrees
- Per-builder `cargo +nightly check` verification with independent status badges
- Split completion gate that advances a ticket only after both builders are green
- Enforce gate pipeline with background `cargo check`, `cargo test`, and `cargo fmt` checks

## Run

```powershell
cargo run
```

GPUI 0.3 currently uses nightly-only standard-library APIs, so the repository pins the Rust toolchain through `rust-toolchain.toml`. The first run may download the nightly toolchain automatically.

## Build targets

The UI is implemented with GPUI and is intended to build on Windows, macOS, and Linux using the normal Rust toolchain for each platform:

```bash
cargo build --release
```

For CI, use the workflow in `.github/workflows/build.yml`.

## Local state

ForgeFlow stores the current ticket queue and factory progress in `state.json` so the
control plane resumes after restart. The location follows each platform convention:

- Windows: `%LOCALAPPDATA%\ForgeFlow\state.json`
- macOS: `~/Library/Application Support/ForgeFlow/state.json`
- Linux: `$XDG_DATA_HOME/ForgeFlow/state.json`, or `~/.local/share/ForgeFlow/state.json`

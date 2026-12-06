# Questline: notes for coding agents

## Layout
- `crates/core` is pure: no IO, no async, no UI. All domain rules live here, with unit tests next to the code. Data files in `data/` are embedded with `include_str!`.
- `crates/llm` talks to Claude. `ClaudePlanner` does raw HTTP; `ResilientPlanner` validates and falls back to `questline-core`. Tests use fixtures in `crates/llm/tests/fixtures/`, never the network.
- `crates/app` is the Dioxus 0.7 desktop UI and the SQLite store. Screens live in `src/screens/`, shared components in `src/components/`, shared state and async helpers in `src/state.rs`.

## Rules
- Never store, log or print a secret. `ANTHROPIC_API_KEY` is read from the environment only. The settings struct has no key field on purpose.
- The LLM never produces URLs. Lessons reference a resource id from `data/resources.json`.
- Every AI call must still produce a usable result when it fails: add the fallback when you add the call.
- Write the failing test first for any change in `core` or `llm`.

## Commands
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` must pass before every commit.
- `cargo run -p questline-app` (`QUESTLINE_DB=/tmp/x.db` for a fresh database, `QUESTLINE_LLM=off` for offline mode).
- Manual UI checks with seeded data: `QUESTLINE_SEED=/tmp/q.db cargo test -p questline-app seed -- --ignored`, then `QUESTLINE_DB=/tmp/q.db cargo run -p questline-app`.

## Commits and decisions
- Conventional subjects. Trailers, in order: `Co-Authored-By`, `Claude-Session`, then one `Decision: Dn` line per decision the commit carries out.
- Log a new decision in `.worklog/README.md` in the same commit as its first code. Never squash, rebase or force-push.

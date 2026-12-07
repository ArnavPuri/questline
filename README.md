# Questline

**Built in Rust** (Dioxus desktop). A Duolingo-style learning path for developers who want to go beyond their stack.

You tell Questline what you already know and where you want to go: a role, a stack or a project. Claude turns the skill gap into a winding path of bite-size lessons. Each lesson is a few short teaching cards that build on what you already know ("From Python: …"), then a quick quiz. Lessons you can skip because of your background are marked with the reason. XP, levels, a daily goal ring and forgiving streaks with freezes keep the habit going. When Claude is unavailable, slow, refuses, or answers with something unusable, a deterministic offline planner and hand-written lessons take over, and the app says so.

## Run it

Prerequisites:
- Rust 1.95+
- macOS: nothing extra.
- Linux: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev`
- Windows: the WebView2 runtime (preinstalled on Windows 11).
- Optional: the Dioxus CLI, `cargo install dioxus-cli --version 0.7.10 --locked`

```sh
export ANTHROPIC_API_KEY=...       # optional: without it the app runs in offline mode
cargo run -p questline-app
# or, with the Dioxus CLI:
cd crates/app && dx serve --platform desktop
```

| Env var | Effect |
|---|---|
| `ANTHROPIC_API_KEY` | Enables Claude. Read from the environment only; never stored, logged or shown. |
| `QUESTLINE_LLM=off` | Starts with AI switched off (the Settings toggle can turn it back on unless this is set). |
| `QUESTLINE_DB=<path>` | Uses a different SQLite file, e.g. a fresh one for a demo. Default: the platform data directory. |

Tests, lints and a live API check:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
ANTHROPIC_API_KEY=... cargo run -p questline-llm --example smoke   # plans a roadmap, writes a lesson and explains a wrong answer
```

## The five capabilities

| Capability | Where | What you see |
|---|---|---|
| Skill profile | `crates/core/src/profile.rs`, `crates/core/src/growth.rs`, `screens/onboarding.rs` | Search the skill graph, add skills with level and years, or type your own. The home screen lists your skills, and each one grows as you finish its unit. |
| Gap analysis | `crates/core/src/gap.rs`, `screens/gap_review.rs` | Gaps from `skills.json` (plus custom skills), prerequisites pulled in first; remove what you know, add what you want. |
| Learning path | `crates/core/src/roadmap.rs`, `crates/llm`, `screens/path.rs` | Units of 5–20 minute lessons with time per unit, total time left and a finish date at your daily pace. |
| Progress check | `crates/core/src/progress.rs`, `crates/core/src/diff.rs` | Done, current and locked nodes, percent complete, ETA, today's minutes and the last seven days; changing the goal or skills shows a plan diff (added, removed, moved, time and ETA change) before anything is applied, and finished lessons are kept. |
| Agent feature | `crates/llm` | Claude plans the roadmap around your background, writes each lesson and quiz, explains a wrong answer another way, and maps a free-text goal to skills. Every answer is validated, and every failure falls back offline. |

## How the AI works, and how it fails

```
questline-app (Dioxus UI, SQLite)
    │ uses
    ▼
ResilientPlanner ──► ClaudePlanner ──► Messages API (JSON-schema structured outputs)
    │  validates every answer; on any failure:
    ▼
questline-core: offline_roadmap, hand-written fallback lessons, keyword skill matching,
                best-matching lesson card
```

- **Four Claude calls**, each with its own prompt (`crates/llm/src/prompts/`) and JSON schema: plan the roadmap (effort medium, 60 s), write a lesson (effort low, 30 s), suggest skills for a free-text goal (effort low, 20 s), explain a wrong answer (effort low, 20 s).
- **Structured outputs** fix the shape; Rust then checks what a schema can't: unit skill keys must be real gaps, minutes are clamped to 5–20, missing gaps get offline units, prerequisites are reordered first, quiz answers must be in range, and resource ids must come from the curated list. Claude never writes URLs.
- **Failures**: no key, AI switched off, timeout, HTTP errors (429/5xx retried twice), refusal, truncated output, invalid JSON and unusable content all produce a working result from the offline planner, with the reason shown in an "Offline mode" banner and a **Retry with AI** button.
- **The tutor** gets the answer you picked, the correct one, the lesson's cards and your skills. If it fails, you see the lesson card that fits the question best, with the reason and a retry. You can always continue without waiting.
- **Skills you learn here** reach Claude too, so later lessons can build on them ("From Rust: …").
- **Lessons** Claude wrote are cached in SQLite and the next lesson is prefetched, so opening it is instant and works offline later.

## Extensions

- Gamification: XP, levels, a daily goal ring, streaks with automatic freezes and a kind welcome-back screen after missed days.
- AI-written bite-size lessons with "From {your skill}:" bridges and quizzes, cached and prefetched.
- "Explain it differently": a tutor for wrong answers.
- A home panel with a seven-day history, skills that grow, and what Claude skipped and why.
- Free-text goals mapped to skills by Claude.
- A custom icon and badge set, embedded as SVG.
- Plan diff before applying a re-plan, with time and finish-date deltas.
- Curated, link-checked documentation for every template skill.
- Fully offline mode with hand-written lessons for Rust, Tokio and Axum.
- A standalone desktop app with local persistence.

## Repository map

- `crates/core`: pure domain logic, no IO (skills, gaps, roadmap, progress, skill growth, plan diff, game rules, lesson content).
- `crates/llm`: `Planner` trait, `ClaudePlanner` (raw HTTP), `ResilientPlanner` (validation and fallback), prompts, fixtures.
- `crates/app`: the Dioxus desktop UI and the SQLite store.
- `data/`: the starter `skills.json`, custom skills, goal templates, curated resources, fallback lessons.
- `docs/`: the challenge, design spec, implementation plan and demo script.
- `.worklog/README.md`: the decision log.

# Work log

Record the decisions that shaped your solution, and why you made them. Pick real choices you had to weigh, not every small step. Judges and reviewers read this alongside your code, demo and agent files.

Keep it short: a few lines per field is enough. Don't put your name or other personal details in this file.

## Linking decisions to your git history

Every decision must be traceable in your commits. Follow these three rules:

1. **Give each decision an ID**: `D1`, `D2`, `D3`, and so on, in the order you make them.
2. **Log it when you make it.** Add the entry to this file in the same commit as the first code that carries the decision out, or in an earlier commit. Don't write the log at the end.
3. **Tag every commit that carries the decision out** with a trailer on the last line of the commit message:

   ```
   Add retry wrapper for outbound HTTP calls

   Decision: D4
   ```

   A commit that carries out more than one decision gets one trailer line per decision.

Don't squash, rebase or force-push your history, because that removes the link between this log and your code.

Check your links before you submit:

```
git log --grep="Decision: D4" --oneline
git log --oneline -- .worklog/README.md
```

The first command should list the commits for that decision. The second should show this file growing over the five days, not appearing in one commit at the end.

## About your build

| | |
|---|---|
| Stack you built in | Rust (Dioxus desktop, Tokio, reqwest, rusqlite) |
| Interface (API, CLI, UI, other) | Desktop UI |
| Coding agent(s) and model(s) | Claude Code with Claude Opus 5.5 |
| LLM used in the agent feature | Claude (claude-opus-5-5) via the Messages API |
| Extensions built, if any | Gamification (XP, levels, daily ring, streak freezes, welcome-back), AI-written lessons with quizzes, free-text goals mapped by Claude, plan diff before re-plans, a tutor for wrong answers, a home panel with growing skills and history, curated link-checked resources, full offline mode |

## Decisions

### D1. Dioxus desktop for an all-Rust, CSS-styled UI

- **When:** day 1
- **Area:** interface
- **Context:** the challenge requires Rust, I wanted a standalone app rather than a web service, and the Duolingo-style UI and habit-building UX are the core of the product.
- **Options considered:** a terminal UI (ratatui); egui/iced immediate or retained native GUIs; Tauri with a JS frontend; Dioxus desktop (Rust components rendered in a webview, styled with CSS).
- **Choice:** Dioxus 0.7 desktop with the router. Screens are Rust components; the look comes from one CSS file inlined into the window head, so `cargo run` works without the `dx` CLI.
- **Why:** CSS gives the chunky, animated, game-like look quickly, while every line of logic stays in Rust. Signals plus a shared `AppState` context keep the screens simple. Trade-off: a webview-based app is heavier than a native GUI.
- **Agent's role:** the agent laid out the UI options in brainstorming; I picked Dioxus desktop and the winding-path layout from mockups the agent showed in a browser.
- **Commits:** `c541556`
- **Looking back:** Same choice. The webview made the game feel (animations, the winding path) cheap to build. I'd add screenshot tests with more time.

### D2. A pure `core` crate plus a `Planner` trait with a resilient Claude/offline split

- **When:** day 1
- **Area:** architecture
- **Context:** the agent feature is judged on what happens when the LLM call fails, and the domain rules (gaps, progress, XP, streaks) must be testable without a network or a UI.
- **Options considered:** one app crate that calls Claude inline; a workspace with a pure domain crate, an LLM crate behind a trait, and a UI crate.
- **Choice:** three crates: `questline-core` (no IO), `questline-llm` (`Planner` trait, Claude client, resilient wrapper with offline fallback), `questline-app` (Dioxus UI and SQLite).
- **Why:** every rule is unit-tested in isolation, the fallback path is just another `Planner`, and the UI never knows which planner answered except through a `source` field. Trade-off: more crates and wiring for a small app.
- **Agent's role:** the agent proposed the split during design; I approved the design and the plan, and the agent built the crates task by task with tests first.
- **Commits:** `e35e385`, `6ab8370`, `b86ab16`, `90c9d83`, `e5f31b7`
- **Looking back:** Same choice; it made the failure modes easy to test with a mock planner. With more time I'd share one `Planned` result type across the UI too.

### D6. Support custom and free-form skills beyond the starter graph

- **When:** day 1
- **Area:** data
- **Context:** the starter `skills.json` has 100 skills but no Rust, Tokio, Axum or Elixir, so the headline demo goal (a Python dev becoming a Rust backend dev) could not be expressed with graph skills alone.
- **Options considered:** only graph skills; edit `skills.json`; a separate `custom_skills.json` plus free-form skills the user types.
- **Choice:** `SkillRef::{Graph, Custom, FreeForm}`. Custom skills live in `data/custom_skills.json` with a parent key, so ancestor rules still work. Typed names resolve case-insensitively to an existing skill before becoming free-form.
- **Why:** the starter data stays untouched and the gap analysis treats all three kinds the same. Trade-off: free-form skills have no parents, so no prerequisite chain is inferred for them.
- **Agent's role:** the agent found the missing skills while reading the data and proposed the three-kind reference; I approved it in the design review.
- **Commits:** `664f88c`
- **Looking back:** Same choice. Free-form skills could get parents by asking Claude where they fit in the graph.

### D7. Kind streaks: freezes, no hearts, missed days never lose progress

- **When:** day 1
- **Area:** interface
- **Context:** the app is built around a daily habit, and harsh streak rules (losing everything after one missed day, hearts that block lessons) push learners away exactly when they need to come back.
- **Options considered:** strict streaks with hearts like Duolingo; no streaks at all; streaks with automatic freezes and no hearts.
- **Choice:** start with 1 freeze, hold at most 2, earn one at every 7-day multiple. A freeze covers one missed day automatically. A lost streak resets to 0 but never touches XP or progress. No hearts: a failed quiz can simply be retried.
- **Why:** keeps the pull of a streak while making a return after a missed day feel welcome (the app shows a welcome-back screen). Trade-off: less pressure than a strict streak.
- **Agent's role:** the agent proposed the freeze rules and wrote them test-first, including a clock that moves backwards; I asked for habit-building UX to be core.
- **Commits:** `2d5a6a8`, `8829cfb`, `082cf64`, `e5f31b7`
- **Looking back:** Same choice; the welcome-back screen is the part I'd user-test first.

### D4. Curated resource ids only: the LLM never writes URLs

- **When:** day 1
- **Area:** agent setup
- **Context:** every lesson links to a resource for going deeper, and LLMs readily invent plausible but dead or wrong links.
- **Options considered:** let Claude write links; let Claude write links and check them at runtime; a curated list of official docs that Claude picks from by id.
- **Choice:** `data/resources.json` holds 1–2 official-documentation links for every template skill and its ancestors. Claude's lesson schema has a `resource_id` field, not a URL, and an unknown id simply shows no link.
- **Why:** no hallucinated links can reach the learner, and the curated list was checked with curl (all 200). Trade-off: free-form skills have no curated resource, so their lessons show none.
- **Agent's role:** the agent proposed the id-only rule, wrote the list and checked every URL; one URL that returned 403 was replaced.
- **Commits:** `8c8415c`
- **Looking back:** Same choice. Next step would be letting Claude suggest new resources that a human approves before they join the list.

### D3. Raw HTTP to Claude with JSON-schema structured outputs, then validate in Rust

- **When:** day 1
- **Area:** agent setup
- **Context:** Claude has to return a roadmap and lessons the app can render without crashing, and there is no official Anthropic SDK for Rust.
- **Options considered:** an unofficial community crate; asking for JSON in the prompt and parsing whatever comes back; raw HTTP with `output_config.format` set to a JSON schema, plus Rust-side validation.
- **Choice:** `reqwest` straight to the Messages API with a JSON schema per call (`additionalProperties: false`, all fields required). The schema guarantees the shape; Rust checks what a schema can't (lesson minutes, quiz answer index in range, skill keys that are real gaps, resource ids from the curated list). Refusals and truncated answers count as failures, 429/5xx/connect errors retry twice, and every failure falls back offline (D2).
- **Why:** no extra dependency to trust, full control over timeouts and retries, and invalid output is caught before the UI sees it. Trade-off: request and response types are hand-written.
- **Agent's role:** the agent wrote the client, prompts and fixtures test-first; I chose Claude as the LLM and supplied a key for the live smoke run.
- **Commits:** `ef6ca66`
- **Looking back:** Same choice. A live smoke example (`cargo run -p questline-llm --example smoke`) checks the real API shape; I'd add response streaming for the roadmap call to show units as they arrive.

### D5. Local SQLite, storing domain types as JSON documents plus a lesson cache and XP log

- **When:** day 1
- **Area:** data
- **Context:** a standalone desktop app needs progress, streaks and generated lessons to survive restarts, with no server.
- **Options considered:** JSON files in the data directory; a fully normalized SQLite schema; SQLite with one JSON document per domain type plus two real tables.
- **Choice:** bundled SQLite (`rusqlite`) with a `doc` table (profile, roadmap, progress, game, settings as JSON), a `lesson_cache` table keyed by stable lesson id, and an `xp_event` log. `QUESTLINE_DB` overrides the path for demos.
- **Why:** the domain types already derive serde, so documents keep the store tiny; caching lessons means a lesson Claude wrote once opens instantly and offline. A corrupt document returns an error the UI turns into "Start over" instead of a crash. A test scans every stored text for an API key. Trade-off: no SQL queries across documents, which this app doesn't need.
- **Agent's role:** the agent proposed the document-plus-cache layout and wrote it test-first.
- **Commits:** `3e533c0`
- **Looking back:** Same choice for a single-user desktop app. I'd add schema versioning before shipping updates to real users.

### D8. Calculate skill growth from progress instead of saving it in the profile

- **When:** day 2
- **Area:** architecture
- **Context:** finishing a unit never changed the learner's profile, so the app didn't show growth and Claude didn't know about newly learned skills.
- **Options considered:** write the skill into the saved profile when a unit is finished; keep a separate table of learned skills; calculate it from the roadmap and progress.
- **Choice:** pure functions in `core` calculate the grown profile. A finished unit raises its skill to the level the goal needed when the unit was planned, and never lowers one. A skill is saved to the profile only when a re-plan removes its finished unit.
- **Why:** a saved skill counts as known, so gap analysis would drop the finished unit and its progress from the path. Calculating it can't get out of step and needs no migration. Trade-off: it is recalculated on every render, which is cheap at this size.
- **Agent's role:** the agent reviewed the product, found the gap and proposed options; I picked the home panel with growing skills. The agent found the goal-change case while planning. A second agent reviewed the branch and found that cancelling a goal change still saved it, so edits are now a draft until the plan diff is applied.
- **Commits:** see `git log --grep="Decision: D8"`

### D9. A tutor call on wrong answers, with the lesson itself as the fallback

- **When:** day 2
- **Area:** agent setup
- **Context:** Claude stopped adapting once the path was built: everyone who got a question wrong saw the same fixed explanation.
- **Options considered:** a free chat box; AI-written review lessons after a failed quiz; one "Explain it differently" call per wrong answer.
- **Choice:** a fourth structured call that gets the option picked, the correct one, the lesson's cards and the learner's skills. If it fails, the app shows the lesson card that shares the most words with the question, says why, and offers a retry.
- **Why:** it helps at the moment of confusion, it is small enough to validate, and the fallback is useful and needs no network. Review lessons would have changed the roadmap and progress rules two days before the deadline. Trade-off: no follow-up questions.
- **Agent's role:** the agent proposed three directions and recommended this one with the home panel; I chose it. The agent wrote it test-first.
- **Commits:** see `git log --grep="Decision: D9"`

### D10. Our own icons as embedded SVG instead of emojis

- **When:** day 2
- **Area:** UI
- **Context:** the UI used emojis for icons. They looked informal and can't take the app's colours.
- **Options considered:** an icon library crate; the generated sheets as PNG sprites; the sheets traced to SVG.
- **Choice:** 16 icons and 6 badges in `crates/app/assets/icons/`, embedded with `include_str!` behind two enums, so a missing file is a compile error. Single-colour icons use `currentColor`.
- **Why:** sharp at any size, about 55 KB in total, and no new dependency. Trade-off: changing an icon means tracing it again.
- **Agent's role:** I asked for a professional look without emojis and generated both sheets in ChatGPT from prompts the agent wrote. The agent traced them, matched the colours to the app's palette and replaced every emoji.
- **Commits:** see `git log --grep="Decision: D10"`

## Anything else

- **Limitations:** macOS was the main test platform. Hand-written fallback lessons exist only for Rust, Tokio and Axum; other skills get a checkpoint lesson with a curated link when Claude is unavailable. Free-form skills have no curated resources.
- **Shortcuts:** UI flows were checked by running the app; the domain and LLM layers carry the automated tests.
- **Next:** stream the roadmap so units appear as Claude writes them; spaced-repetition review lessons; let Claude explain a plan diff in one sentence.

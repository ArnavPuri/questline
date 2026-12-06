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
| Coding agent(s) and model(s) | |
| LLM used in the agent feature | Claude (claude-opus-5-5) via the Messages API |
| Extensions built, if any | |

## Decisions

### D2. A pure `core` crate plus a `Planner` trait with a resilient Claude/offline split

- **When:** day 1
- **Area:** architecture
- **Context:** the agent feature is judged on what happens when the LLM call fails, and the domain rules (gaps, progress, XP, streaks) must be testable without a network or a UI.
- **Options considered:** one app crate that calls Claude inline; a workspace with a pure domain crate, an LLM crate behind a trait, and a UI crate.
- **Choice:** three crates: `questline-core` (no IO), `questline-llm` (`Planner` trait, Claude client, resilient wrapper with offline fallback), `questline-app` (Dioxus UI and SQLite).
- **Why:** every rule is unit-tested in isolation, the fallback path is just another `Planner`, and the UI never knows which planner answered except through a `source` field. Trade-off: more crates and wiring for a small app.
- **Agent's role:** the agent proposed the split during design; I approved the design and the plan, and the agent built the crates task by task with tests first.
- **Commits:** filled in as they land
- **Looking back:**

### D6. Support custom and free-form skills beyond the starter graph

- **When:** day 1
- **Area:** data
- **Context:** the starter `skills.json` has 100 skills but no Rust, Tokio, Axum or Elixir, so the headline demo goal (a Python dev becoming a Rust backend dev) could not be expressed with graph skills alone.
- **Options considered:** only graph skills; edit `skills.json`; a separate `custom_skills.json` plus free-form skills the user types.
- **Choice:** `SkillRef::{Graph, Custom, FreeForm}`. Custom skills live in `data/custom_skills.json` with a parent key, so ancestor rules still work. Typed names resolve case-insensitively to an existing skill before becoming free-form.
- **Why:** the starter data stays untouched and the gap analysis treats all three kinds the same. Trade-off: free-form skills have no parents, so no prerequisite chain is inferred for them.
- **Agent's role:** the agent found the missing skills while reading the data and proposed the three-kind reference; I approved it in the design review.
- **Commits:** filled in as they land
- **Looking back:**

### D7. Kind streaks: freezes, no hearts, missed days never lose progress

- **When:** day 1
- **Area:** interface
- **Context:** the app is built around a daily habit, and harsh streak rules (losing everything after one missed day, hearts that block lessons) push learners away exactly when they need to come back.
- **Options considered:** strict streaks with hearts like Duolingo; no streaks at all; streaks with automatic freezes and no hearts.
- **Choice:** start with 1 freeze, hold at most 2, earn one at every 7-day multiple. A freeze covers one missed day automatically. A lost streak resets to 0 but never touches XP or progress. No hearts: a failed quiz can simply be retried.
- **Why:** keeps the pull of a streak while making a return after a missed day feel welcome (the app shows a welcome-back screen). Trade-off: less pressure than a strict streak.
- **Agent's role:** the agent proposed the freeze rules and wrote them test-first, including a clock that moves backwards; I asked for habit-building UX to be core.
- **Commits:** filled in as they land
- **Looking back:**

### D4. Curated resource ids only: the LLM never writes URLs

- **When:** day 1
- **Area:** agent setup
- **Context:** every lesson links to a resource for going deeper, and LLMs readily invent plausible but dead or wrong links.
- **Options considered:** let Claude write links; let Claude write links and check them at runtime; a curated list of official docs that Claude picks from by id.
- **Choice:** `data/resources.json` holds 1–2 official-documentation links for every template skill and its ancestors. Claude's lesson schema has a `resource_id` field, not a URL, and an unknown id simply shows no link.
- **Why:** no hallucinated links can reach the learner, and the curated list was checked with curl (all 200). Trade-off: free-form skills have no curated resource, so their lessons show none.
- **Agent's role:** the agent proposed the id-only rule, wrote the list and checked every URL; one URL that returned 403 was replaced.
- **Commits:** filled in as they land
- **Looking back:**

### D3. Raw HTTP to Claude with JSON-schema structured outputs, then validate in Rust

- **When:** day 1
- **Area:** agent setup
- **Context:** Claude has to return a roadmap and lessons the app can render without crashing, and there is no official Anthropic SDK for Rust.
- **Options considered:** an unofficial community crate; asking for JSON in the prompt and parsing whatever comes back; raw HTTP with `output_config.format` set to a JSON schema, plus Rust-side validation.
- **Choice:** `reqwest` straight to the Messages API with a JSON schema per call (`additionalProperties: false`, all fields required). The schema guarantees the shape; Rust checks what a schema can't (lesson minutes, quiz answer index in range, skill keys that are real gaps, resource ids from the curated list). Refusals and truncated answers count as failures, 429/5xx/connect errors retry twice, and every failure falls back offline (D2).
- **Why:** no extra dependency to trust, full control over timeouts and retries, and invalid output is caught before the UI sees it. Trade-off: request and response types are hand-written.
- **Agent's role:** the agent wrote the client, prompts and fixtures test-first; I chose Claude as the LLM and supplied a key for the live smoke run.
- **Commits:** filled in as they land
- **Looking back:**

## Anything else

Optional: known limitations, shortcuts you took because of the five-day window, or what you'd build next.

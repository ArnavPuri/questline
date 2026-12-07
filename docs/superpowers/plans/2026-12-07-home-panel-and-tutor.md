# Home Panel and Tutor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A home side panel (today, growing skills, Claude's plan) and an "Explain it differently" tutor call after a wrong answer.

**Architecture:** Skill growth, history and fallback explanations are pure functions in `questline-core`. `Planner` gains one method, `explain`, wrapped by `ResilientPlanner` like the others. The app adds two components and turns the path screen into a two-column grid.

**Tech Stack:** Rust 2024, Dioxus 0.7.10 desktop, serde, chrono, reqwest. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-07-home-panel-and-tutor-design.md`

## Global Constraints

- Failing test first in `core` and `llm`; tests never use the network.
- Every AI call has an offline result. The LLM never produces URLs.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` pass before every commit.
- Commit trailers in order: `Co-Authored-By`, `Claude-Session`, `Decision: Dn`. A decision is logged in the commit with its first code. The log stays under 200 lines.
- Old save files must still load.

## Review Focus

1. Finish a unit, then change goal so the unit leaves the path: the learned skill stays in the profile (Task 1, `bank_removed_skills`).
2. Edit skills with a free-text goal: the goal is kept, with no retyping and no new Claude call (Task 3).
3. Continue, then a late explanation arrives: it never shows under another question (Task 4, `ExplainSlot`).
4. A unit Claude skipped entirely: it doesn't count as learned (Task 1).
5. A save file from before this change: it loads with no frozen days (Task 1).

---

### Task 1: Growth, history and skips (`core`)

**Files:** Create `crates/core/src/growth.rs`, `crates/core/src/history.rs`. Modify `game.rs`, `progress.rs`, `lib.rs`, `.worklog/README.md` (D8).

**Produces:**
- `enum SkillStatus { Learning { done: usize, total: usize }, Learned, Known }`
- `struct SkillRow { skill: SkillRef, level: Option<Level>, status: SkillStatus }`
- `fn skill_rows(&Profile, &Roadmap, &Progress) -> Vec<SkillRow>`: learning, then learned, then known. Learning means started, or holding the current lesson. `total` leaves out skipped lessons. One row per skill.
- `fn grown_profile(&Profile, &Roadmap, &Progress) -> Profile`: a learned skill gets `max(current, goal min_level or Beginner)`.
- `fn bank_removed_skills(&Profile, before: &Roadmap, after: &Roadmap, &Progress) -> Profile`: keeps learned skills whose unit is in `before` but not in `after`.
- `GameState.frozen: BTreeSet<NaiveDate>` with `#[serde(default)]`, filled by `on_app_open`.
- `enum DayMark { Active, Frozen, Today, Empty }`, `fn last_week(NaiveDate, &Progress, &GameState) -> [(NaiveDate, DayMark); 7]`, oldest first.
- `Progress::skipped(&self, &Roadmap) -> impl Iterator<Item = &LessonPlan>`

- [ ] Write failing tests: unit done reaches the goal's level; an added skill reaches Beginner; Expert is never lowered; an all-skipped unit isn't learned; a half-done unit isn't learned; row order and counts; no duplicate row for a known skill being learned; banking on removal only; a freeze records the missed day; an old `GameState` JSON loads; the week shows active, frozen, today and empty; `skipped` leaves out done and unskipped lessons.
- [ ] Run `cargo test -p questline-core`; expect failures for missing items.
- [ ] Implement, re-run, expect all to pass. Commit with D8.

### Task 2: The explain call (`core`, `llm`)

**Files:** Modify `core/src/lesson.rs`, `core/src/lib.rs`, `llm/src/{planner,claude,schema,resilient,lib}.rs`, `llm/examples/smoke.rs`, `.worklog/README.md` (D9). Create `llm/src/prompts/explain.txt`, `llm/tests/fixtures/explain_ok.json`.

**Produces:**
- `struct Explanation { text: String, code: Option<String> }`, `Explanation::validate() -> Result<(), ExplanationError>` (`Empty`, `Url`)
- `fn fallback_explanation(cards: &[Card], q: &QuizQuestion) -> Explanation`: the card sharing the most words of 4 or more letters with the prompt, correct option and explanation. Ties go to the earlier card. With no cards, the question's own explanation.
- `struct ExplainRequest { profile: Profile, skill: SkillRef, lesson_title: String, cards: Vec<Card>, question: QuizQuestion, picked: usize }`
- `Planner::explain(&self, &ExplainRequest) -> Result<Explanation, PlanError>` and `ResilientPlanner::explain(&self, ExplainRequest) -> Planned<Explanation>`
- Call settings: effort low, 2,000 tokens, 20 s.

- [ ] Write failing tests: best card, tie and no cards; empty and URL text rejected; schema is closed with both fields required; the fixture parses; the request names the picked and correct options; each failure kind, a URL answer and AI off all fall back; AI off makes no call.
- [ ] Run `cargo test --workspace`; expect failures. Implement, expect passes. Commit with D9.

### Task 3: The side panel (`app`)

**Files:** Create `components/side_panel.rs`. Modify `components/mod.rs`, `screens/path.rs`, `screens/gap_review.rs`, `screens/onboarding.rs`, `screens/settings.rs`, `screens/home.rs`, `routes.rs`, `state.rs`, `assets/main.css`.

**Consumes:** everything from Task 1.

- [ ] `AppState::grown_profile()`, used by `lesson_request` and `rebuild_from`.
- [ ] Gap review's Apply calls `bank_removed_skills` before saving the new roadmap.
- [ ] `Route::Onboarding { start: usize }`: 0 new learner, 1 skills, 2 goal. A free-text goal is prefilled, and unchanged text reuses the saved goal. While editing, a "Back to path" button leaves without changes.
- [ ] `SidePanel {}` with the three cards from the spec; the rationale leaves the path header.
- [ ] Grid: path column up to 680px, panel 300px and sticky; below 1000px the panel sits between "Up next" and the path.
- [ ] Run all checks, look at it in the app with seeded data, commit.

### Task 4: Explain in the quiz (`app`)

**Files:** Create `components/explain.rs`. Modify `components/mod.rs`, `screens/lesson.rs`, `assets/main.css`.

**Consumes:** `ResilientPlanner::explain`, `ExplainRequest`, `Planned<Explanation>`.

**Produces:** `ExplainSlot` with `begin() -> u64`, `finish(token, Planned<Explanation>)` (ignored when stale), `clear()`, `is_asking()`, `result()`.

- [ ] Write failing tests: a stale token is ignored after `clear` and after a newer `begin`.
- [ ] Implement the slot, the button in the wrong-answer bar, and the explanation under the options with its source, reason and retry. Continue and Try again call `clear`.
- [ ] Run all checks, commit.

### Task 5: Docs, rehearsal, review

- [ ] Update `README.md` (capabilities, four Claude calls, extensions), `docs/demo-script.md` (under 3 minutes) and the work log's commit lists.
- [ ] Rehearse in the app: live, AI off, rejected key; default and minimum window sizes.
- [ ] One fresh reviewer reads the whole branch; fix what's real; commit.

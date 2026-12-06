# Questline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Dioxus desktop app that turns a developer's skills and goal into a Duolingo-style learning path. Claude builds the roadmap and writes bite-size lessons with quizzes, a deterministic offline mode takes over whenever Claude fails, and XP, levels and streaks reward daily practice.

**Architecture:** A Cargo workspace with three crates:
- `questline-core`: pure domain logic, no IO, unit-tested.
- `questline-llm`: a `Planner` trait, a raw-HTTP `ClaudePlanner`, and a `ResilientPlanner` that validates responses and falls back to offline logic.
- `questline-app`: the Dioxus 0.7 desktop UI plus SQLite persistence.

Data files in `data/` are embedded with `include_str!`.

**Tech Stack:** Rust 1.95, Dioxus 0.7.10 (desktop, router), Tokio, reqwest 0.13 (rustls, json), serde/serde_json, rusqlite 0.43 (bundled), chrono 0.4, thiserror 2, directories 6.

**Spec:** `docs/superpowers/specs/2026-12-06-questline-design.md`. Read it before starting any task. The mockups are in `docs/superpowers/specs/mockups/`.

## Global Constraints

- All code is Rust. No TypeScript or JavaScript files. CSS is allowed (`crates/app/assets/main.css`).
- **Never store a secret.** `ANTHROPIC_API_KEY` is read from the env only. It is never written to SQLite, logs, files or the repo.
- **The LLM never produces URLs.** Lessons reference a resource **id** from `data/resources.json`, and an unknown id means no link is shown.
- Model `claude-opus-5-5`. Endpoint `POST https://api.anthropic.com/v1/messages`. Headers:
  - `x-api-key`
  - `anthropic-version: 2026-10-21`
  - `anthropic-beta: server-side-fallback-2026-07-01`
  - `content-type: application/json`
- Request body fields:
  - `"fallbacks": "default"`
  - `output_config: { effort, format: { type: "json_schema", schema } }`
  - no `thinking` field (adaptive is the default)
- Effort levels:
  - roadmap: `medium` (raise to `high` only if a plan still arrives in ~30 s)
  - lesson: `low`
  - skill suggestion: `low`
- Timeouts: roadmap 60 s, lesson 30 s, skill suggestion 20 s. Retries: 2, with 1 s then 2 s backoff, only on 429, 5xx or a connect error.
- `stop_reason` of `refusal` or `max_tokens` is a failure.
- Lesson minutes are within `5..=20`. AI units have 3–6 lessons. Quiz pass mark: ≥ 60%.
- XP rules:
  - lesson completed: +10
  - perfect quiz: +5
  - unit completed: +25
  - first time the daily goal is reached each day: +5
- Level n starts at `50·(n−1)·n/2` XP. L1 = 0, L2 = 50, L3 = 150, L4 = 300.
- Streaks: new users start with 1 freeze, can hold at most 2, and earn +1 at every 7-day streak multiple. Each freeze covers one missed day.
- Daily minutes choices: 10, 20 or 30. The ETA counts only lessons that are neither done nor skipped.
- `QUESTLINE_LLM=off` sets the startup default of the live Settings AI toggle to off. `QUESTLINE_DB=<path>` overrides the database location.
- **Every commit:**
  - **Message:** conventional subject, with trailers in this order: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, then `Claude-Session: https://claude.ai/code/session_01QNpMs42E8vvj8KGzsR3ghN`, then one `Decision: Dn` line per decision the commit carries out, **last**.
  - **History:** never squash, rebase or force-push.
- **Decision log** (`.worklog/README.md`, kept under 200 lines): each `Dn` entry is added in the **same commit** as the first code carrying it out, using the template's fields. Delete the template's example block in Task 1.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` must pass at the end of every task.

## Review Focus

1. **Daily minutes of 0, or a missing value from an old profile.** The ETA must never divide by zero. Treat any value below 5 as 10. Test: Task 4, `eta_with_zero_daily_minutes_uses_default`.
2. **A free-form skill typed with different case or spacing than an existing skill** ("rust ", "DOCKER"). It must resolve to the existing graph or custom skill, not create a duplicate. Test: Task 2, `free_form_resolves_to_existing_skill_case_insensitively`.
3. **The local clock or simulated day moving backwards** (today earlier than `last_active`). No panic and no streak change, treated as the same day. Test: Task 5, `clock_moving_backwards_is_same_day`.
4. **A goal already met, or every gap removed in gap review.** This gives an empty roadmap, which is valid and shows the "goal reached" state, not an error or a fallback. Test: Task 3, `empty_gaps_give_valid_empty_roadmap`.
5. **AI lesson JSON that parses but is unusable:** a quiz `correct` index out of range, fewer than 2 options, or zero cards. It must be rejected so the fallback runs. Test: Task 8, `lesson_with_bad_quiz_is_rejected`.

---

## File Structure

```
Cargo.toml                         # [workspace] members = crates/*
data/
  skills.json                      # starter kit (exists)
  custom_skills.json               # Task 2
  goals.json                       # Task 2
  resources.json                   # Task 6
  fallback_lessons.json            # Task 6
crates/core/src/
  lib.rs                           # pub mod + re-exports
  skill.rs                         # SkillRef, SkillCatalog            (T1)
  profile.rs                       # Level, KnownSkill, Goal, Profile, GoalTemplate (T2)
  gap.rs                           # Gap, GapOrigin, analyze, match_keywords (T2)
  roadmap.rs                       # LessonId, LessonPlan, Unit, Roadmap, Source, offline_roadmap, validate_and_repair, merge_new_units (T3)
  progress.rs                      # Progress, LessonStatus, eta       (T4)
  diff.rs                          # PlanDiff, diff                    (T4)
  game.rs                          # GameState, DayCheck, LessonReward (T5)
  lesson.rs                        # LessonContent, Card, QuizQuestion, Resource, fallbacks (T6)
crates/llm/src/
  lib.rs
  planner.rs                       # Planner trait, PlanError, PlanRequest, LessonRequest (T7)
  resilient.rs                     # ResilientPlanner, Planned<T>      (T7)
  claude.rs                        # ClaudePlanner, request/response   (T8)
  schema.rs                        # JSON schemas + wire types         (T8)
  prompts/roadmap.txt, lesson.txt, skills.txt                          (T8)
crates/llm/examples/smoke.rs       # live API smoke run                (T8)
crates/app/src/
  main.rs                          # launch, window config
  store.rs                         # SQLite Store                      (T9)
  state.rs                         # AppState context, Clock, Settings (T10)
  routes.rs                        # Route enum                        (T10)
  screens/onboarding.rs            (T10)
  screens/gap_review.rs, building.rs (T11)
  screens/path.rs, components/top_bar.rs (T12)
  screens/lesson.rs                (T13)
  screens/settings.rs, components/plan_diff.rs, screens/welcome_back.rs (T14)
crates/app/assets/main.css
```

---

### Task 1: Workspace and skill catalog

**Files:**
- Create: `Cargo.toml`, `crates/core/Cargo.toml`, `crates/core/src/lib.rs`, `crates/core/src/skill.rs`, `data/custom_skills.json` (initial content: see Task 2; create with just `[]` here)
- Modify: `.worklog/README.md` (delete the example and add **D2**: "Pure `core` crate plus a `Planner` trait with resilient Claude/offline split")

**Interfaces:**
- Produces:
  - `enum SkillRef { Graph(u32), Custom(String), FreeForm(String) }`: derives `Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize`, serde-tagged `#[serde(tag = "kind", content = "value")]`.
  - `struct SkillCatalog` with:
    - `fn builtin() -> SkillCatalog`, which panics only if the embedded data is invalid (tests guard this).
    - `fn from_json(skills: &str, custom: &str) -> Result<Self, CatalogError>`
    - `fn name(&self, r: &SkillRef) -> Option<&str>`
    - `fn parent(&self, r: &SkillRef) -> Option<SkillRef>`
    - `fn ancestors(&self, r: &SkillRef) -> Vec<SkillRef>`, nearest first
    - `fn depth(&self, r: &SkillRef) -> usize`, 0 for roots and free-form skills
    - `fn search(&self, q: &str) -> Vec<SkillRef>`: case-insensitive substring over graph and custom names, exact matches first, then alphabetical
    - `fn key(&self, r: &SkillRef) -> String`: `"g{id}"`, `"c-…"` (the custom key as is), or `"f-{slug}"`
    - `fn resolve_key(&self, key: &str) -> Option<SkillRef>`
    - `fn resolve_name(&self, name: &str) -> Option<SkillRef>`: trimmed, case-insensitive exact match over graph and custom names
  - `CatalogError` (thiserror): `Json(serde_json::Error)`, `UnknownParent(String)`.
  - Custom skill JSON shape: `{ "key": "c-rust", "name": "Rust", "parent": "c-rust" | "g14" | null }`, where the parent is a key string.

- [ ] **Step 1:** Create the workspace `Cargo.toml` (`resolver = "3"`, members `crates/*`, `[workspace.dependencies]` pinning every crate in the Tech Stack), and `crates/core` depending on `serde`, `serde_json`, `thiserror`, `chrono` (with `serde`).
- [ ] **Step 2: Write failing tests** in `skill.rs` `#[cfg(test)]`:
```rust
#[test] fn builtin_catalog_loads_all_graph_skills() { let c = SkillCatalog::builtin(); assert_eq!(c.name(&SkillRef::Graph(14)), Some("PostgreSQL")); }
#[test] fn ancestors_nearest_first() { let c = SkillCatalog::builtin(); assert_eq!(c.ancestors(&SkillRef::Graph(113)), vec![SkillRef::Graph(33), SkillRef::Graph(7)]); } // Next.js → Node.js → JavaScript
#[test] fn depth_of_root_is_zero() { let c = SkillCatalog::builtin(); assert_eq!(c.depth(&SkillRef::Graph(7)), 0); assert_eq!(c.depth(&SkillRef::Graph(113)), 2); }
#[test] fn keys_round_trip() { let c = SkillCatalog::builtin(); for r in [SkillRef::Graph(14)] { assert_eq!(c.resolve_key(&c.key(&r)), Some(r)); } }
#[test] fn search_is_case_insensitive_exact_first() { let c = SkillCatalog::builtin(); let r = c.search("sql"); assert_eq!(r[0], SkillRef::Graph(92)); assert!(r.contains(&SkillRef::Graph(14))); }
#[test] fn custom_with_unknown_parent_is_error() { let e = SkillCatalog::from_json("[]", r#"[{"key":"c-x","name":"X","parent":"c-missing"}]"#); assert!(matches!(e, Err(CatalogError::UnknownParent(_)))); }
```
- [ ] **Step 3:** Run `cargo test -p questline-core`. Expected: compile FAIL (the types don't exist yet).
- [ ] **Step 4:** Implement `skill.rs`. Use `include_str!("../../../data/skills.json")`. Store graph skills in a `BTreeMap<u32, GraphSkill>` and custom skills in a `BTreeMap<String, CustomSkill>`. Slugs are lowercase ASCII alphanumerics joined by `-`.
- [ ] **Step 5:** Run `cargo test -p questline-core`. Expected: PASS. Then run the clippy and fmt checks.
- [ ] **Step 6:** Commit `feat(core): workspace and skill catalog` with the D2 worklog entry and the `Decision: D2` trailer.

---

### Task 2: Profile, goal templates, custom skills and gap analysis

**Files:**
- Create: `crates/core/src/profile.rs`, `crates/core/src/gap.rs`, `data/goals.json`
- Modify: `data/custom_skills.json`, `crates/core/src/lib.rs`, `.worklog/README.md` (**D6**: "Support custom and free-form skills beyond the graph")

**Interfaces:**
- Consumes: `SkillRef`, `SkillCatalog` (T1).
- Produces:
  - `enum Level { Beginner, Intermediate, Advanced, Expert }`: `Ord`, serde, `fn label(self) -> &'static str`.
  - `struct KnownSkill { skill: SkillRef, level: Level, years: f32 }`
  - `enum GoalKind { Role, Project, Stack }`
  - `struct RequiredSkill { skill: SkillRef, min_level: Level }`
  - `struct Goal { kind: GoalKind, title: String, template_id: Option<String>, required: Vec<RequiredSkill> }`
  - `struct Profile { name: String, known: Vec<KnownSkill>, goal: Option<Goal>, daily_minutes: u32 }`
  - `struct GoalTemplate { id: String, kind: GoalKind, title: String, required: Vec<RequiredSkill> }` and `fn builtin_templates(catalog: &SkillCatalog) -> Vec<GoalTemplate>`. In JSON, `required` items are `{ "skill": "<key>", "min_level": "Intermediate" }`, with keys resolved through `resolve_key`.
  - `enum GapOrigin { Goal, Ancestor, AiSuggested, UserAdded }`
  - `struct Gap { skill: SkillRef, origin: GapOrigin }`
  - `fn analyze(catalog: &SkillCatalog, profile: &Profile, goal: &Goal) -> Vec<Gap>`
  - `fn match_keywords(catalog: &SkillCatalog, text: &str) -> Vec<SkillRef>`
  - `fn free_form(catalog: &SkillCatalog, name: &str) -> SkillRef`: returns `resolve_name` if it matches, else `SkillRef::FreeForm(name.trim().to_string())`.
  - All structs derive `Clone, Debug, PartialEq, Serialize, Deserialize`.

**Data content (exact):**
- `custom_skills.json`:
  - `c-rust` Rust (no parent)
  - `c-serde` Serde (parent `c-rust`)
  - `c-tokio` Tokio (parent `c-rust`)
  - `c-axum` Axum (parent `c-tokio`)
  - `c-sqlx` SQLx (parent `c-rust`)
  - `c-elixir` Elixir (no parent)
- `goals.json`: at least these 4 templates. `min_level` is Intermediate unless noted.
  - `rust-backend`, "Rust backend developer", Stack: `c-rust`, `c-serde`, `c-tokio`, `c-axum`, `c-sqlx`, `g14`, `g13`
  - `devops`, "DevOps engineer", Role: `g13`, `g88`, `g152`, `g1183`, `g204`, `g97`, `g17`
  - `fullstack-ts`, "Full-stack TypeScript", Stack: `g26`, `g9`, `g33`, `g113`, `g14`, `g129`
  - `ai-engineer`, "AI engineer", Role: `g75`, `g558`, `g559`, `g1319`, `g612`, `g1574`

**`analyze` algorithm:**
1. For each required skill in order, push it if it isn't covered, where covered means a known skill with `level >= min_level`. Then push its uncovered ancestors (required level Beginner) with origin `Ancestor`.
2. Dedup, keeping the first occurrence.
3. Stable-reorder so every skill comes after all of its ancestors that are in the list. Otherwise keep the original order: repeatedly move any skill that appears after one of its descendants to just before that descendant, until nothing moves.

- [ ] **Step 1: Write failing tests** (`gap.rs`, `profile.rs`):
```rust
fn python_dev() -> Profile { /* known: Python(75) Expert 6y, SQL(92) Intermediate 3y, Docker(13) Beginner 1y; daily 20 */ }
#[test] fn rust_backend_gaps_for_python_dev() {
    let c = SkillCatalog::builtin(); let t = builtin_templates(&c).into_iter().find(|t| t.id=="rust-backend").unwrap();
    let goal = Goal{ kind: t.kind, title: t.title.clone(), template_id: Some(t.id.clone()), required: t.required.clone() };
    let keys: Vec<_> = analyze(&c, &python_dev(), &goal).iter().map(|g| c.key(&g.skill)).collect();
    assert_eq!(keys, ["c-rust","c-serde","c-tokio","c-axum","c-sqlx","g14","g13"]); // SQL known ⇒ PostgreSQL's parent not added; Docker Beginner < Intermediate ⇒ gap
}
#[test] fn ancestors_pulled_in_before_child() { /* empty profile, goal requires g113 ⇒ ["g7","g33","g113"], g7 & g33 origin Ancestor */ }
#[test] fn covered_at_level_is_not_a_gap() { /* known g14 Advanced, required g14 Intermediate ⇒ no g14 gap */ }
#[test] fn free_form_resolves_to_existing_skill_case_insensitively() { let c = SkillCatalog::builtin(); assert_eq!(free_form(&c, "  rust "), SkillRef::Custom("c-rust".into())); assert_eq!(free_form(&c, "DOCKER"), SkillRef::Graph(13)); assert_eq!(free_form(&c, "Zig"), SkillRef::FreeForm("Zig".into())); }
#[test] fn keyword_match_finds_graph_skills_in_text() { let c = SkillCatalog::builtin(); let m = match_keywords(&c, "I want to build Next.js apps on AWS"); assert!(m.contains(&SkillRef::Graph(113)) && m.contains(&SkillRef::Graph(17))); }
#[test] fn all_templates_resolve() { let c = SkillCatalog::builtin(); assert!(builtin_templates(&c).len() >= 4); }
```
- [ ] **Step 2:** Run `cargo test -p questline-core`. Expected: FAIL (compile).
- [ ] **Step 3:** Implement the data files, `profile.rs` and `gap.rs`. `match_keywords` does a case-insensitive whole-word match (word boundaries are non-alphanumeric characters, excluding `.`, `#` and `+`) of every graph and custom name against the text.
- [ ] **Step 4:** Run `cargo test -p questline-core`. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Commit `feat(core): profile, goal templates and gap analysis` with the D6 entry and the `Decision: D6` trailer.

---

### Task 3: Roadmap model, offline planner, validation and merge

**Files:**
- Create: `crates/core/src/roadmap.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: T1 and T2 types.
- Produces:
  - `struct LessonId(pub String)`: `Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize`, `Display`. Format: `"{skill_key}/{slug}"`.
  - `enum LessonKind { Ai, CoreConcepts, HandsOn, Checkpoint }`
  - `struct LessonPlan { id: LessonId, title: String, objective: String, minutes: u32, skip_reason: Option<String>, kind: LessonKind }`
  - `struct Unit { skill: SkillRef, title: String, lessons: Vec<LessonPlan> }`
  - `enum Source { Ai, Offline }`
  - `struct Roadmap { units: Vec<Unit>, rationale: Option<String>, source: Source }`, with:
    - `fn lessons(&self) -> impl Iterator<Item = (usize, &Unit, &LessonPlan)>` (unit index, unit, lesson)
    - `fn find(&self, id: &LessonId) -> Option<(usize, &LessonPlan)>`
  - `fn offline_roadmap(catalog: &SkillCatalog, goal: &Goal, gaps: &[Gap]) -> Roadmap`
  - `enum RoadmapError { Empty, EmptyUnit(String), DuplicateLesson(LessonId) }` (thiserror)
  - `fn validate_and_repair(catalog: &SkillCatalog, goal: &Goal, gaps: &[Gap], draft: Roadmap) -> Result<Roadmap, RoadmapError>`
  - `fn merge_new_units(catalog: &SkillCatalog, existing: &Roadmap, gaps: &[Gap], new_units: Vec<Unit>) -> Roadmap`
  - `fn new_gap_skills(existing: &Roadmap, gaps: &[Gap]) -> Vec<Gap>`: gaps with no unit yet.

**Rules (from the spec):**
- **Offline roadmap:** one unit per gap, in gap order (already ancestor-first). Each unit has three lessons:
  - `CoreConcepts` "Core concepts of {name}"
  - `HandsOn` "Hands-on with {name}"
  - `Checkpoint` "{name} checkpoint"

  Slugs are `core-concepts`, `hands-on` and `checkpoint`. Minutes are 15/20/10 when the gap's required `min_level` is ≤ Intermediate, and 20/20/15 when it's Advanced or above. Ancestor gaps use the Beginner minutes. The unit title is the skill name. No lessons are skipped. `source = Offline`.
- **Validation and repair, in order:**
  1. Drop units whose skill isn't in `gaps`.
  2. Clamp minutes into `5..=20`.
  3. Reject an empty unit (`EmptyUnit`) or a duplicate lesson id.
  4. Append offline units for gaps that no unit covers.
  5. Reorder units so ancestors come before descendants (stable).
  6. Reject a result with zero units **only when `gaps` is non-empty**.
- **Merge:** keep the existing units whose skill is still in `gaps`, in their current order. Insert each new unit right after the last existing unit that is one of its ancestors, or at the end if there is none.

- [ ] **Step 1: Write failing tests:**
```rust
#[test] fn offline_roadmap_one_unit_per_gap_three_lessons() { /* python_dev rust-backend gaps ⇒ 7 units, each 3 lessons, ids like "c-rust/core-concepts", minutes 15/20/10, source Offline */ }
#[test] fn empty_gaps_give_valid_empty_roadmap() { let r = validate_and_repair(&c, &goal, &[], Roadmap{ units: vec![], rationale: None, source: Source::Ai }); assert!(r.unwrap().units.is_empty()); }
#[test] fn repair_drops_unknown_unit_and_fills_missing_gap() { /* draft has a unit for g88 (not a gap) and lacks c-sqlx ⇒ g88 gone, c-sqlx offline unit present */ }
#[test] fn repair_clamps_minutes() { /* lesson minutes 45 ⇒ 20, 1 ⇒ 5 */ }
#[test] fn repair_reorders_child_after_parent() { /* draft order [c-axum, c-tokio, c-rust] ⇒ [c-rust, c-tokio, c-axum] */ }
#[test] fn duplicate_lesson_id_rejected() { /* ⇒ Err(DuplicateLesson) */ }
#[test] fn merge_keeps_existing_and_inserts_after_ancestor() { /* existing [c-rust, g14]; new unit c-serde ⇒ [c-rust, c-serde, g14]; existing lessons byte-identical */ }
#[test] fn merge_removes_units_for_removed_gaps() { /* gaps without g14 ⇒ g14 unit gone */ }
```
- [ ] **Step 2:** Run `cargo test -p questline-core roadmap`. Expected: FAIL.
- [ ] **Step 3:** Implement `roadmap.rs`.
- [ ] **Step 4:** Run `cargo test -p questline-core`. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Commit `feat(core): roadmap model, offline planner, validation and merge`.

---

### Task 4: Progress, ETA and plan diff

**Files:**
- Create: `crates/core/src/progress.rs`, `crates/core/src/diff.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `Roadmap`, `LessonId`, `LessonPlan` (T3).
- Produces:
  - `pub const PASS_PCT: u8 = 60;`
  - `struct Completion { score_pct: u8, on: chrono::NaiveDate }`
  - `struct Progress { done: BTreeMap<LessonId, Completion>, unskipped: BTreeSet<LessonId> }` (Default, serde), with:
    - `fn status(&self, r: &Roadmap, id: &LessonId) -> LessonStatus`
    - `fn current(&self, r: &Roadmap) -> Option<LessonId>`
    - `fn complete(&mut self, id: LessonId, score_pct: u8, on: NaiveDate) -> bool`: returns whether the lesson passed. It records a completion only if `score_pct >= PASS_PCT`, or when the lesson has no quiz, which the caller signals with `score_pct = 100`.
    - `fn unskip(&mut self, id: LessonId)`
    - `fn unit_complete(&self, r: &Roadmap, unit_idx: usize) -> bool`
    - `fn remaining_minutes(&self, r: &Roadmap) -> u32`
    - `fn percent(&self, r: &Roadmap) -> u8`
    - `fn eta(&self, r: &Roadmap, daily_minutes: u32, today: NaiveDate) -> NaiveDate`
  - `enum LessonStatus { Done, Current, Skipped, Locked }`
  - `struct PlanDiff { added_units: Vec<String>, removed_units: Vec<String>, moved_units: Vec<String>, kept_done: usize, minutes_before: u32, minutes_after: u32, eta_before: NaiveDate, eta_after: NaiveDate }`, with `fn is_empty(&self) -> bool`.
  - `fn diff(catalog: &SkillCatalog, before: &Roadmap, after: &Roadmap, p: &Progress, daily_minutes: u32, today: NaiveDate) -> PlanDiff`. Unit names come from `catalog.name`.

**Rules:**
- **Status:**
  - `Done` if the lesson is in `done`.
  - else `Skipped` if `skip_reason.is_some()` and it isn't in `unskipped`.
  - else `Current` if it's the first lesson in roadmap order that is neither done nor skipped.
  - else `Locked`.
- **Percent** = done minutes ÷ (all non-skipped minutes, plus done skipped ones), rounded down. An empty roadmap counts as 100.
- **ETA** = `today + ceil(remaining / d)` days, where `d = daily_minutes`, or 10 if `daily_minutes < 5`.
- **`kept_done`** = completions whose id is present in `after`.
- **`moved_units`** = skills present in both roadmaps whose relative order changed, ignoring added and removed units.

- [ ] **Step 1: Write failing tests:**
```rust
#[test] fn first_unfinished_lesson_is_current_rest_locked() {}
#[test] fn skipped_lesson_is_not_current_until_unskipped() {}
#[test] fn failing_score_does_not_complete() { assert!(!p.complete(id, 40, today)); assert_eq!(p.status(&r,&id), LessonStatus::Current); }
#[test] fn remaining_excludes_done_and_skipped() {}
#[test] fn eta_rounds_up_days() { /* remaining 45, daily 20 ⇒ today+3 */ }
#[test] fn eta_with_zero_daily_minutes_uses_default() { /* remaining 45, daily 0 ⇒ today+5 */ }
#[test] fn completions_for_removed_unit_kept_in_history_but_not_percent() {}
#[test] fn diff_reports_added_removed_and_time_delta() { /* before [c-rust,g14], after [c-rust,c-serde]; ⇒ added ["Serde"], removed ["PostgreSQL"], minutes and etas match */ }
#[test] fn identical_roadmaps_give_empty_diff() {}
```
- [ ] **Step 2:** Run `cargo test -p questline-core`. Expected: FAIL.
- [ ] **Step 3:** Implement `progress.rs` and `diff.rs`.
- [ ] **Step 4:** Run `cargo test -p questline-core`. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Commit `feat(core): progress, ETA and plan diff`.

---

### Task 5: Gamification (XP, levels, streaks, freezes)

**Files:**
- Create: `crates/core/src/game.rs`
- Modify: `crates/core/src/lib.rs`, `.worklog/README.md` (**D7**: "Kind streaks: freezes, no hearts, missed days never lose progress")

**Interfaces:**
- Produces:
  - Constants: `LESSON_XP = 10`, `PERFECT_BONUS = 5`, `UNIT_XP = 25`, `DAILY_GOAL_XP = 5`, `START_FREEZES = 1`, `MAX_FREEZES = 2`.
  - `fn level_for(xp: u32) -> u32`
  - `fn level_floor(level: u32) -> u32` (`50·(n−1)·n/2`)
  - `struct GameState { xp: u32, streak: u32, freezes: u8, last_active: Option<NaiveDate>, minutes_today: u32, minutes_on: Option<NaiveDate>, goal_hit_on: Option<NaiveDate> }` (serde), with `GameState::new()` (freezes = 1).
  - `enum DayCheck { FirstRun, SameDay, Continued, FreezeUsed { missed: u32 }, StreakLost { missed: u32 } }`
  - `fn on_app_open(&mut self, today: NaiveDate) -> DayCheck`
  - `struct LessonReward { xp_gained: u32, new_level: Option<u32>, daily_goal_hit: bool, streak: u32 }`
  - `fn record_lesson(&mut self, today: NaiveDate, minutes: u32, perfect: bool, unit_complete: bool, daily_minutes: u32) -> LessonReward`

**Rules:**
- **`on_app_open`:** let `gap = today − last_active` in days.
  - `gap ≤ 0` → `SameDay` (this covers a clock moving backwards).
  - `gap == 1` → `Continued`.
  - `gap > 1`: let `missed = gap − 1`.
    - If `missed ≤ freezes`: subtract `missed` from `freezes`, set `last_active = today − 1`, and return `FreezeUsed`.
    - Otherwise set `streak = 0` and return `StreakLost`. Progress is untouched, since it isn't in this struct.
  - `last_active == None` → `FirstRun`.
- **`record_lesson`:**
  1. If `last_active != Some(today)`: when `last_active == Some(today − 1)`, increment the streak (or set it to 1 when the streak is 0); otherwise set the streak to 1. Then set `last_active = today`. If the new streak is a multiple of 7, set `freezes = min(freezes + 1, MAX_FREEZES)`.
  2. Reset `minutes_today` when `minutes_on != Some(today)`, then add `minutes`.
  3. XP = `LESSON_XP`, plus `PERFECT_BONUS` if the quiz was perfect, plus `UNIT_XP` if the unit is complete. Add `DAILY_GOAL_XP` once per day when `minutes_today ≥ daily_minutes` first becomes true, and record `goal_hit_on`.
  4. Set `new_level` if `level_for` increased.

- [ ] **Step 1: Write failing tests:**
```rust
#[test] fn level_thresholds() { assert_eq!((level_for(0),level_for(49),level_for(50),level_for(150),level_for(300)), (1,1,2,3,4)); }
#[test] fn first_lesson_starts_streak_and_gives_xp() {}
#[test] fn consecutive_days_extend_streak() {}
#[test] fn one_missed_day_uses_freeze() { /* freezes 1, last_active d0, open d2 ⇒ FreezeUsed{missed:1}, freezes 0; lesson on d2 ⇒ streak +1 */ }
#[test] fn too_many_missed_days_reset_streak() { /* freezes 1, open d4 ⇒ StreakLost{missed:3}, streak 0 */ }
#[test] fn clock_moving_backwards_is_same_day() { /* last_active d5, open d3 ⇒ SameDay, nothing changes */ }
#[test] fn seven_day_streak_earns_freeze_capped() {}
#[test] fn daily_goal_bonus_once_per_day() { /* daily 20: lesson 15m no bonus; next 10m +5; next lesson no bonus */ }
#[test] fn perfect_quiz_and_unit_complete_bonus() { /* 10+5+25 = 40 */ }
#[test] fn level_up_reported() {}
```
- [ ] **Step 2:** Run the tests. Expected: FAIL.
- [ ] **Step 3:** Implement `game.rs`.
- [ ] **Step 4:** Run the tests. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Commit `feat(core): XP, levels and kind streaks` with the D7 entry and the `Decision: D7` trailer.

---

### Task 6: Lesson content types, curated resources and fallback lessons

**Files:**
- Create: `crates/core/src/lesson.rs`, `data/resources.json`, `data/fallback_lessons.json`
- Modify: `crates/core/src/lib.rs`, `.worklog/README.md` (**D4**: "Curated resource ids only; the LLM never writes URLs")

**Interfaces:**
- Produces:
  - `struct Card { heading: String, body: String, bridge: Option<String>, code: Option<String> }`
  - `struct QuizQuestion { prompt: String, options: Vec<String>, correct: usize, explanation: String }`
  - `struct LessonContent { cards: Vec<Card>, quiz: Vec<QuizQuestion>, resource_id: Option<String> }`, with `fn is_checkpoint(&self) -> bool` (quiz empty)
  - `struct Resource { id: String, skill: String /* skill key */, title: String, url: String, minutes: u32 }`
  - `fn builtin_resources() -> Vec<Resource>` and `fn resources_for(skill_key: &str) -> Vec<Resource>`
  - `fn fallback_lesson(skill_key: &str, kind: LessonKind) -> Option<LessonContent>`
  - `fn generic_checkpoint(lesson: &LessonPlan, resource: Option<&Resource>) -> LessonContent`: one card with heading = lesson title, body = objective plus "Work through the resource below, then mark this lesson done.", an empty quiz, and `resource_id` = the resource id.
  - All types derive serde.

**Data content:**
- **`resources.json`:** 1–2 entries for **every skill referenced by any template in `goals.json` and its ancestors**.
  - Official documentation only, e.g. `https://doc.rust-lang.org/book/`, `https://tokio.rs/tokio/tutorial`, `https://docs.rs/axum/latest/axum/`, `https://serde.rs/`, `https://github.com/launchbadge/sqlx`, `https://www.postgresql.org/docs/current/tutorial.html`, `https://docs.docker.com/get-started/`.
  - `id` = `"{skill_key}-{n}"`.
- **`fallback_lessons.json`:** `[{ "skill": "<key>", "kind": "CoreConcepts" | "HandsOn" | "Checkpoint", "content": LessonContent }]`. Hand-write accurate content for:
  - `c-rust`: all three kinds
  - `c-tokio`: CoreConcepts and HandsOn
  - `c-axum`: CoreConcepts

  Each has 3–4 cards and 3–5 quiz questions, except Checkpoint, which may have an empty quiz.

- [ ] **Step 1: Write failing tests:**
```rust
#[test] fn every_template_skill_has_a_resource() { /* for each template required skill + ancestors: !resources_for(key).is_empty() */ }
#[test] fn resource_urls_are_https_and_ids_unique() {}
#[test] fn fallback_lessons_are_valid() { /* every quiz: 2..=4 options, correct < len; cards non-empty */ }
#[test] fn rust_core_concepts_fallback_exists() { assert!(fallback_lesson("c-rust", LessonKind::CoreConcepts).is_some()); }
#[test] fn generic_checkpoint_uses_lesson_title_and_has_no_quiz() {}
```
- [ ] **Step 2:** Run `cargo test -p questline-core lesson`. Expected: FAIL.
- [ ] **Step 3:** Implement `lesson.rs` and the data files.
- [ ] **Step 4:** Run `cargo test -p questline-core`. Expected: PASS. Check every URL with `for u in $(jq -r '.[].url' data/resources.json); do curl -sI -o /dev/null -w "%{http_code} $u\n" -L "$u"; done`. Expected: every line shows `200`. Replace any that don't.
- [ ] **Step 5:** Run clippy and fmt. Commit `feat(core): lesson content, curated resources, fallback lessons` with the D4 entry and the `Decision: D4` trailer.

---

### Task 7: Planner trait and ResilientPlanner

**Files:**
- Create: `crates/llm/Cargo.toml` (deps: `questline-core`, `tokio` (rt, time, macros), `reqwest`, `serde`, `serde_json`, `thiserror`), `crates/llm/src/lib.rs`, `crates/llm/src/planner.rs`, `crates/llm/src/resilient.rs`
- Modify: `.worklog/README.md`: extend D2's **Commits** field.

**Interfaces:**
- Consumes: `SkillCatalog`, `Profile`, `Goal`, `Gap`, `Roadmap`, `Unit`, `LessonPlan`, `Source`, `offline_roadmap`, `validate_and_repair`, `match_keywords` (T1–T3); `LessonContent`, `Resource`, `fallback_lesson`, `generic_checkpoint` (T6).
- Produces:
  - `PlanError` (thiserror): `Disabled`, `MissingKey`, `Timeout`, `Http(String)`, `Status(u16)`, `Refusal`, `Truncated`, `Parse(String)`, `Invalid(String)`.
  - `struct PlanRequest { profile: Profile, goal: Goal, gaps: Vec<Gap> }`
  - `struct LessonRequest { profile: Profile, unit: Unit, lesson: LessonPlan, roadmap_source: Source, resources: Vec<Resource> }` (owned, `Clone`)
  - The trait:
    ```rust
    pub trait Planner: Send + Sync {
        fn plan_roadmap(&self, req: &PlanRequest) -> impl Future<Output = Result<Roadmap, PlanError>> + Send;
        fn write_lesson(&self, req: &LessonRequest) -> impl Future<Output = Result<LessonContent, PlanError>> + Send;
        fn suggest_skills(&self, goal_text: &str) -> impl Future<Output = Result<Vec<SkillRef>, PlanError>> + Send;
    }
    ```
  - `struct Planned<T> { value: T, source: Source, error: Option<String> }`
  - `struct ResilientPlanner<P: Planner> { primary: Option<P>, catalog: Arc<SkillCatalog>, ai_enabled: Arc<AtomicBool> }`, with:
    - `fn new(primary: Option<P>, catalog: Arc<SkillCatalog>, ai_enabled: bool) -> Self`
    - `fn set_ai_enabled(&self, on: bool)`, `fn ai_enabled(&self) -> bool`, `fn has_key(&self) -> bool`
    - `async fn plan_roadmap(&self, req: PlanRequest) -> Planned<Roadmap>`: primary, then `validate_and_repair`. On any error it returns `offline_roadmap` with `error: Some(msg)`.
    - `async fn write_lesson(&self, req: LessonRequest) -> Planned<LessonContent>`. On error: if `roadmap_source == Offline`, use `fallback_lesson(skill_key, kind)` or else `generic_checkpoint`; if it's `Ai`, always use `generic_checkpoint(&lesson, resource)`.
    - `async fn suggest_skills(&self, goal_text: &str) -> Planned<Vec<SkillRef>>`. On error it uses `match_keywords`.
  - When AI is disabled or `primary` is `None`, the planner never calls the primary and sets `error = Some("AI is off")` or `Some("No API key")`.

- [ ] **Step 1: Write failing tests** in `resilient.rs`, using a `MockPlanner { mode: MockMode }` where `enum MockMode { Ok, Fail(PlanError), InvalidRoadmap }` and an `AtomicUsize` call counter:
```rust
#[tokio::test] async fn ok_primary_returns_ai_source() {}
#[tokio::test] async fn each_failure_kind_falls_back_to_offline() { for e in [PlanError::Timeout, PlanError::Status(529), PlanError::Refusal, PlanError::Truncated, PlanError::Parse("x".into())] { let p = planned(e).await; assert_eq!(p.source, Source::Offline); assert!(p.error.is_some()); assert_eq!(p.value.units.len(), 7); } }
#[tokio::test] async fn invalid_ai_roadmap_falls_back() {}
#[tokio::test] async fn disabled_ai_never_calls_primary() { /* counter stays 0 */ }
#[tokio::test] async fn ai_lesson_failure_gives_generic_checkpoint_with_ai_title() { /* content.cards[0].heading == lesson.title, quiz empty */ }
#[tokio::test] async fn offline_lesson_failure_uses_prewritten_when_available() { /* c-rust CoreConcepts ⇒ prewritten quiz non-empty */ }
#[tokio::test] async fn suggest_skills_falls_back_to_keywords() {}
```
- [ ] **Step 2:** Run `cargo test -p questline-llm`. Expected: FAIL.
- [ ] **Step 3:** Implement `planner.rs` and `resilient.rs`.
- [ ] **Step 4:** Run `cargo test -p questline-llm`. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Commit `feat(llm): planner trait and resilient fallback` with the `Decision: D2` trailer.

---

### Task 8: ClaudePlanner (raw HTTP, structured outputs, prompts)

**Files:**
- Create: `crates/llm/src/claude.rs`, `crates/llm/src/schema.rs`, `crates/llm/src/prompts/{roadmap,lesson,skills}.txt`, `crates/llm/tests/fixtures/{roadmap_ok,roadmap_bad_skill,lesson_ok,lesson_bad_quiz,refusal,max_tokens}.json`, `crates/llm/examples/smoke.rs`
- Modify: `.worklog/README.md` (**D3**: "Raw HTTP to Claude with JSON-schema structured outputs, then validate in Rust")

**Interfaces:**
- Consumes: `Planner`, `PlanError`, `PlanRequest`, `LessonRequest` (T7), `LessonContent` (T6), `SkillCatalog` (T1).
- Produces:
  - `struct ClaudePlanner { http: reqwest::Client, api_key: String, catalog: Arc<SkillCatalog> }`, `impl Planner`.
  - `fn ClaudePlanner::from_env(catalog: Arc<SkillCatalog>) -> Result<Self, PlanError>`: returns `MissingKey` if `ANTHROPIC_API_KEY` is unset or empty.
  - `pub(crate) fn build_body(system: &str, user: &str, schema: serde_json::Value, effort: &str, max_tokens: u32) -> serde_json::Value`
  - `pub(crate) fn extract_json_text(body: &str) -> Result<String, PlanError>`
  - Wire types in `schema.rs`:
    - `AiRoadmap { rationale: String, units: Vec<AiUnit> }`
    - `AiUnit { skill_key, title, lessons: Vec<AiLesson> }`
    - `AiLesson { slug, title, objective, minutes: u32, skip_reason: Option<String> }`
    - `AiLessonContent { cards, quiz, resource_id: Option<String> }`, with fields identical to `LessonContent` (T6), which you can deserialize into directly
    - `AiSkills { skill_keys: Vec<String> }`
    - `fn roadmap_schema() -> Value`, `fn lesson_schema() -> Value`, `fn skills_schema() -> Value`. Every object has `additionalProperties: false` and all properties listed in `required`. Nullable fields are `{"type": ["string","null"]}`.
  - `fn AiRoadmap::into_roadmap(self, catalog: &SkillCatalog, gaps: &[Gap]) -> Roadmap`:
    - `skill_key` resolves through a key→`SkillRef` map built from `gaps` with `catalog.key`, and unknown keys are dropped.
    - Lesson ids are `"{skill_key}/{slug}"`, kind `Ai`, `source Ai`.
  - `fn validate_lesson(c: &LessonContent) -> Result<(), PlanError>`, which rejects with `Invalid` when:
    - there are 0 cards or more than 6
    - the quiz has more than 6 questions
    - any question has fewer than 2 or more than 4 options
    - `correct >= options.len()`
    - a `resource_id` isn't in the request's resources (the id is set to `None` instead of rejecting)

**Behavior:**
- **Request:** POST with the headers and body from Global Constraints and a per-request `timeout`.
- **Retry:** on 429, 5xx or `is_connect()`, retry up to 2 times (sleep 1 s, then 2 s).
- **Other statuses** → `Status(code)`. A timeout → `Timeout`.
- **`extract_json_text`:**
  - parse `stop_reason`: `"refusal"` → `Refusal`, `"max_tokens"` → `Truncated`
  - otherwise concatenate the `content[]` blocks with `type == "text"`
  - no text → `Parse`
- **`max_tokens`:** roadmap 16000, lesson 8000, skills 2000.
- **User message content:** a JSON object serialized with `serde_json`:
  - **Roadmap:** the profile's known skills (name, level, years), goal title and kind, the gaps as `[{skill_key, name, parent_name, origin}]`, and daily_minutes.
  - **Lesson:** known skills, unit name, lesson title and objective, and resources as `[{id, title}]`.
  - **Skills:** goal text, plus the catalog as `[{key, name}]` for graph and custom skills.
- **Prompts** (plain text, `include_str!`). Each states the role, the output rules and the quality bar:
  - `roadmap.txt`: one unit per gap, using its exact `skill_key`; 3–6 lessons per unit, each 5–20 minutes; set `skip_reason` only when a specific known skill already covers the lesson, naming that skill in the reason; ancestors before descendants; the rationale is at most 2 sentences.
  - `lesson.txt`: 3–5 cards of at most 60 words each; when there's a real analogy, write a `bridge` starting "From {known skill}:"; code snippets of at most 8 lines in the target technology; 3–5 multiple-choice questions with 3–4 options and a one-sentence explanation; `resource_id` must be one of the given ids or null; **never output URLs**.
  - `skills.txt`: return 3–8 keys from the given list only.

- [ ] **Step 1: Write failing tests** (unit tests in `claude.rs` and `schema.rs`, using fixtures through `include_str!`):
```rust
#[test] fn body_has_model_fallbacks_effort_and_schema() { let b = build_body("s","u",json!({"type":"object"}),"low",8000); assert_eq!(b["model"],"claude-opus-5-5"); assert_eq!(b["fallbacks"],"default"); assert_eq!(b["output_config"]["effort"],"low"); assert_eq!(b["output_config"]["format"]["type"],"json_schema"); assert!(b.get("thinking").is_none()); }
#[test] fn refusal_stop_reason_is_error() { assert!(matches!(extract_json_text(REFUSAL), Err(PlanError::Refusal))); }
#[test] fn max_tokens_stop_reason_is_error() {}
#[test] fn roadmap_fixture_converts_with_ai_ids() { /* ids "c-rust/ownership" etc., source Ai, skip_reason preserved */ }
#[test] fn roadmap_unknown_skill_key_dropped() {}
#[test] fn lesson_fixture_parses_and_validates() {}
#[test] fn lesson_with_bad_quiz_is_rejected() { /* correct=3 with 3 options ⇒ Invalid; options len 1 ⇒ Invalid; 0 cards ⇒ Invalid */ }
#[test] fn unknown_resource_id_is_cleared_not_rejected() {}
#[test] fn schemas_forbid_additional_properties() { /* walk roadmap_schema(): every "object" has additionalProperties == false */ }
```
- [ ] **Step 2:** Run `cargo test -p questline-llm`. Expected: FAIL.
- [ ] **Step 3:** Implement `schema.rs`, `claude.rs` and the prompts.
- [ ] **Step 4:** Run `cargo test -p questline-llm`. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Implement `examples/smoke.rs`. It builds the python-dev / rust-backend request (Task 2's test profile), calls `plan_roadmap`, then `write_lesson` for the first non-skipped lesson, and prints units, minutes, skip reasons, elapsed time and the card headings.
- [ ] **Step 6:** Ask the user to run `! ANTHROPIC_API_KEY=… cargo run -p questline-llm --example smoke`. Expected:
  - a roadmap with 7 units, at least 1 skip reason that names Python or SQL
  - a lesson with 3–5 cards and 3–5 quiz questions
  - roadmap elapsed under ~30 s, otherwise lower the effort and note it in D3

  If the API rejects the schema (`["string","null"]`), switch nullable fields to `anyOf` and re-run.
- [ ] **Step 7:** Commit `feat(llm): Claude planner with structured outputs` with the D3 entry and the `Decision: D3` trailer.

---

### Task 9: SQLite store

**Files:**
- Create: `crates/app/Cargo.toml` (deps: `questline-core`, `questline-llm`, `dioxus` 0.7 with features `desktop` and `router`, `rusqlite` (bundled), `serde`, `serde_json`, `chrono`, `directories`, `thiserror`, `tokio`), `crates/app/src/main.rs` (a temporary `fn main() {}`), `crates/app/src/store.rs`
- Modify: `.worklog/README.md` (**D5**: "Local SQLite, storing domain types as JSON documents plus a lesson cache and XP log")

**Interfaces:**
- Consumes: `Profile`, `Roadmap`, `Progress`, `GameState`, `LessonContent`, `LessonId`, `Source`.
- Produces:
  - `enum DocKey { Profile, Roadmap, Progress, Game, Settings }`, with `fn as_str(self) -> &'static str`.
  - `struct Store { conn: rusqlite::Connection }`, with:
    - `fn open(path: &Path) -> Result<Self, StoreError>`
    - `fn open_in_memory() -> Result<Self, StoreError>`
    - `fn default_path() -> PathBuf`: `QUESTLINE_DB` env, else `ProjectDirs::from("dev","questline","Questline").data_dir()/questline.db`, creating the directory.
    - `fn load<T: DeserializeOwned>(&self, key: DocKey) -> Result<Option<T>, StoreError>`
    - `fn save<T: Serialize>(&self, key: DocKey, value: &T) -> Result<(), StoreError>`
    - `fn cached_lesson(&self, id: &LessonId) -> Result<Option<(LessonContent, Source)>, StoreError>`
    - `fn cache_lesson(&self, id: &LessonId, c: &LessonContent, s: Source) -> Result<(), StoreError>`
    - `fn clear_lesson_cache_for_skill(&self, skill_key: &str) -> Result<(), StoreError>`
    - `fn log_xp(&self, on: NaiveDate, reason: &str, xp: u32) -> Result<(), StoreError>`
    - `fn reset(&self) -> Result<(), StoreError>`
  - `StoreError` (thiserror): `Sql(rusqlite::Error)`, `Json(serde_json::Error)`.
- Schema (created on open):
  - `doc(key TEXT PRIMARY KEY, json TEXT NOT NULL, updated_at TEXT NOT NULL)`
  - `lesson_cache(lesson_id TEXT PRIMARY KEY, json TEXT NOT NULL, source TEXT NOT NULL)`
  - `xp_event(id INTEGER PRIMARY KEY, on_date TEXT NOT NULL, reason TEXT NOT NULL, xp INTEGER NOT NULL)`
- **A doc that fails to deserialize** returns `Err(Json)`. The app shows a "Start over" prompt and never crashes.

- [ ] **Step 1: Write failing tests** (in-memory):
```rust
#[test] fn save_then_load_round_trips_profile() {}
#[test] fn load_missing_is_none() {}
#[test] fn lesson_cache_round_trip_and_clear_by_skill() { /* clear "c-rust" removes "c-rust/…" only */ }
#[test] fn corrupt_doc_is_json_error_not_panic() {}
#[test] fn reset_clears_everything() {}
#[test] fn no_api_key_ever_written() { /* save all docs, then scan every TEXT column for "sk-ant" ⇒ none (guards accidental settings serialization) */ }
```
- [ ] **Step 2:** Run `cargo test -p questline-app store`. Expected: FAIL.
- [ ] **Step 3:** Implement `store.rs`. Clearing by skill uses `DELETE … WHERE lesson_id LIKE ?1 || '/%'`.
- [ ] **Step 4:** Run `cargo test -p questline-app`. Expected: PASS. Then run clippy and fmt.
- [ ] **Step 5:** Commit `feat(app): SQLite store` with the D5 entry and the `Decision: D5` trailer.

---

### Task 10: App shell, state and onboarding (skill profile)

**Files:**
- Create: `crates/app/src/state.rs`, `crates/app/src/routes.rs`, `crates/app/src/screens/mod.rs`, `crates/app/src/screens/onboarding.rs`, `crates/app/assets/main.css`, `crates/app/Dioxus.toml` (app name "Questline", default platform desktop)
- Modify: `crates/app/src/main.rs`, `.worklog/README.md` (**D1**: "Dioxus desktop for an all-Rust, CSS-styled UI")

**Interfaces:**
- Consumes: everything from T1–T9.
- Produces:
  - `struct Settings { ai_enabled: bool, day_offset: i64 }` (serde). It **does not** contain the API key.
  - `struct AppState` (provided once with `use_context_provider` in `App`, `Clone`):
    - `profile: Signal<Option<Profile>>`
    - `gaps: Signal<Vec<Gap>>`
    - `roadmap: Signal<Option<Roadmap>>`
    - `progress: Signal<Progress>`
    - `game: Signal<GameState>`
    - `settings: Signal<Settings>`
    - `store: Rc<Store>`
    - `planner: Arc<ResilientPlanner<ClaudePlanner>>`
    - `catalog: Arc<SkillCatalog>`
    - `last_error: Signal<Option<String>>`
  - `AppState` methods:
    - `fn today(&self) -> NaiveDate`: local today plus `settings.day_offset`
    - `fn persist(&self)`: saves all docs; logs and sets `last_error` on failure
  - `fn use_app() -> AppState` (wraps `use_context`).
  - `#[derive(Routable, Clone, PartialEq)] enum Route`:
    - `#[route("/")] Home {}`: redirects to `Onboarding`, `Path` or `WelcomeBack`
    - `#[route("/onboarding")] Onboarding {}`
    - `#[route("/gaps")] GapReview {}`
    - `#[route("/building")] Building {}`
    - `#[route("/path")] Path {}`
    - `#[route("/lesson/:unit/:lesson")] Lesson { unit: usize, lesson: usize }`
    - `#[route("/settings")] Settings {}`
    - `#[route("/welcome-back")] WelcomeBack {}`
- **Startup:**
  1. Open the store and load the docs. On `Err(Json)`, show a full-screen "Saved data couldn't be read: Start over" button that calls `store.reset()`.
  2. Build `ClaudePlanner::from_env` as an `Option` (`MissingKey` → `None`).
  3. Set `ai_enabled` from the saved settings, else `std::env::var("QUESTLINE_LLM") != Ok("off")`.
- **Onboarding** has 4 steps in one component, with a step indicator, following the mockup's chunky style:
  1. Name.
  2. Skills: a search box using `catalog.search`, chips you can add, and for each chip a level select (Level labels) and a years number input.
  3. Goal: GoalKind tabs, template cards filtered by kind, plus a "Describe your own" textarea. Free text calls `planner.suggest_skills` and turns the result into `RequiredSkill { min_level: Intermediate }` with `GapOrigin::AiSuggested`, shown with a spinner and then the gap review.
  4. Daily minutes: 10, 20 or 30 buttons.
- **Finishing onboarding:** compute `gaps = analyze(...)`, save the profile, then navigate to `GapReview`.
- `main.rs`: `dioxus::LaunchBuilder::desktop().with_cfg(Config::new().with_window(WindowBuilder::new().with_title("Questline").with_inner_size(LogicalSize::new(1100.0, 800.0)))).launch(App)`. CSS is loaded with `const MAIN_CSS: Asset = asset!("/assets/main.css");` and `document::Stylesheet { href: MAIN_CSS }`.

- [ ] **Step 1:** Install the CLI: `cargo install dioxus-cli --version 0.7.10 --locked` (or `cargo binstall dioxus-cli@0.7.10`). Verify: `dx --version` prints 0.7.x.
- [ ] **Step 2:** Implement `state.rs`, `routes.rs`, `main.rs`, the onboarding screen and a base `main.css`:
  - **Design tokens** from the mockups: green `#22c55e`/`#15803d`, blue `#3b82f6`, purple `#a855f7`, gray locked `#d1d5db`, dark bar `#1f2937`, gold XP `#facc15`.
  - **Rounded 12px buttons** with a 3–4px bottom shadow and `:active` translateY.
  - **A system font stack.**
- [ ] **Step 3:** Run `cd crates/app && QUESTLINE_DB=/tmp/q1.db dx serve --platform desktop`. Expected:
  - The window opens on Onboarding.
  - Searching "sql" lists SQL first.
  - Adding Python/Expert/6, SQL/Intermediate/3 and Docker/Beginner/1, then picking "Rust backend developer" and 20 min, lands on the GapReview route (a placeholder is fine).
  - After a restart with the same DB, Home goes past onboarding.
- [ ] **Step 4:** Run `cargo build --workspace`, clippy and fmt. Commit `feat(app): shell, state and onboarding` with the D1 entry and the `Decision: D1` trailer.

---

### Task 11: Gap review and roadmap building

**Files:**
- Create: `crates/app/src/screens/gap_review.rs`, `crates/app/src/screens/building.rs`
- Modify: `crates/app/src/screens/mod.rs`, `crates/app/assets/main.css`

**Interfaces:**
- Consumes: `AppState`, `Gap`, `GapOrigin`, `free_form`, `catalog.search`, `ResilientPlanner::plan_roadmap`, `merge_new_units`, `new_gap_skills`, `diff`.
- Produces: `fn rebuild_roadmap(app: AppState, gaps: Vec<Gap>) -> impl Future<Output = Planned<Roadmap>>`, shared with Task 14:
  - **No roadmap yet:** plan all gaps.
  - **A roadmap exists:** plan only `new_gap_skills` (skipping the call when there are none), then `merge_new_units`.

**Behavior:**
- **Gap review:** one chip per gap, showing the name plus a tag: *from graph*, *custom*, *AI-suggested*, *added by you* or *prerequisite* (for an Ancestor origin). Each chip has a × to remove it ("I know this").
  - **Add:** a search box over `catalog.search`, plus "Add '<text>' as custom skill", which uses `free_form`. Duplicates are ignored.
  - **Confirm:** "Build my path". Navigates to `Building`.
  - **When a roadmap already exists** (the user came from Settings or Profile), Confirm computes the new roadmap and shows Task 14's `PlanDiffModal` instead of navigating to Building directly.
- **Building:** a full-screen animated mascot or spinner with staged messages that rotate every 2.5 s: "Reading your profile…", "Finding what you can skip…", "Ordering units…", "Sizing lessons…".
  - It spawns `rebuild_roadmap`. On completion it saves the roadmap and navigates to `Path`.
  - If `Planned.error` is set, it shows the offline toast at the next screen (it sets `last_error`).

- [ ] **Step 1:** Implement both screens.
- [ ] **Step 2:** Run the app with a key set. Expected:
  - Gap review shows Rust, Serde, Tokio, Axum, SQLx, PostgreSQL and Docker with the correct tags.
  - Removing Docker and adding "Kubernetes" works.
  - Building shows the rotating messages, then the Path route is reached (a placeholder is fine).
- [ ] **Step 3:** Run with `QUESTLINE_LLM=off` and a fresh DB. Expected: Building finishes in under 1 s with an offline roadmap, and `last_error` = "AI is off".
- [ ] **Step 4:** Run clippy and fmt. Commit `feat(app): gap review and roadmap building`.

---

### Task 12: Winding path home screen and top bar

**Files:**
- Create: `crates/app/src/screens/path.rs`, `crates/app/src/components/mod.rs`, `crates/app/src/components/top_bar.rs`
- Modify: `crates/app/assets/main.css`

**Interfaces:**
- Consumes: `Progress::{status, current, percent, remaining_minutes, eta}`, `level_for`, `level_floor`, `Roadmap::lessons`.
- Produces: `#[component] fn TopBar() -> Element`, reused by Lesson and Settings.

**Behavior** (match mockup `home-layout.html` option A):
- **Top bar:** "🔥 {streak}-day streak", "⚡ {xp} XP", "Lv {level}" with a thin progress bar toward the next level, the daily goal ring (minutes today ÷ daily minutes), and a ⚙ Settings link.
- **Goal header:** the goal title, then "{percent}% · ~{h}h {m}m left · on track for {eta:%b %-d}", then a goal progress bar.
- **Up next card:** "Up next: {current lesson title} · {minutes} min" with a START button. When nothing is current, it reads "All caught up!"
- **Offline banner:** shown when `roadmap.source == Offline` or `last_error` is set: "Offline mode, using built-in plan", with a **Retry with AI** button.
  - Retry re-plans the units that have no completed lessons: drop those units, then use `rebuild_roadmap`.
  - The button is disabled when there's no key or AI is off, with a tooltip explaining why.
- **The path:**
  - **Unit banners:** "Unit {n} · {title} · {total min} min".
  - **Lesson nodes:** circles 64px in diameter, horizontally offset along a sine curve (`offset_px = (i as f32 * 0.9).sin() * 90.0`).
  - **Node colors by status:** Done green ✓, Current blue with a pulsing ring and a "START" bubble, Skipped purple, Locked gray 🔒.
  - **Clicks:**
    - Current or Done → `Lesson{unit, lesson}`.
    - Skipped → a popover with `skip_reason` and a "Do it anyway" button, which calls `progress.unskip`, persists, and lets the node become current in order.
    - Locked → a short shake animation.
  - **Auto-scroll:** the current node scrolls into view on mount (`onmounted` + `scroll_to`).
- **Empty roadmap:** a "🏁 Goal reached!" state with the goal title and total XP.
- **Background prefetch:** on mount, if the current lesson has no cached content, spawn a background `write_lesson` for it and cache the result.

- [ ] **Step 1:** Implement the screen and the top bar.
- [ ] **Step 2:** Run the app with the AI roadmap from Task 11. Expected:
  - The winding path renders with unit banners.
  - Purple skipped nodes show the AI's reason, and "Do it anyway" works.
  - The header numbers match: remaining minutes equal the sum of non-skipped lessons.
  - Offline mode shows the banner.
- [ ] **Step 3:** Run clippy and fmt. Commit `feat(app): winding path and top bar`.

---

### Task 13: Lesson screen, quiz, rewards and next-lesson prefetch

**Files:**
- Create: `crates/app/src/screens/lesson.rs`, `crates/app/src/components/celebrate.rs`
- Modify: `crates/app/assets/main.css`

**Interfaces:**
- Consumes: `Store::{cached_lesson, cache_lesson}`, `ResilientPlanner::write_lesson`, `resources_for`, `Progress::{complete, unit_complete}`, `GameState::record_lesson`, `Store::log_xp`.
- Produces: `#[component] fn Celebrate(kind: CelebrateKind) -> Element` with `enum CelebrateKind { UnitComplete { title: String }, LevelUp(u32), GoalReached }`, which Task 14 reuses.

**Behavior** (match mockup `lesson-style.html` option A):
- **Loading:** use cached content if present. Otherwise show "✨ Writing your lesson…" while calling `write_lesson`, then cache the result with its source.
- **Prefetch:** immediately spawn a prefetch for the **next** lesson that isn't done and isn't skipped.
- **Layout:**
  - A header with ✕ (back to Path) and a progress bar across cards and questions.
  - A source badge: "✨ AI" or "Offline".
- **Flow:** the cards come first, one per screen, with a CONTINUE button.
  - A card shows the heading, body, and a `bridge` callout in a purple tag style. Code goes in a dark monospace block.
  - Then the quiz, one question per screen: tap an option, then CHECK. The feedback panel is green or red with the explanation, then CONTINUE.
- **Go deeper:** a "📖 Go deeper: {title} ↗" link opens the resource URL in the system browser with `open::that(url)` (dependency `open = "5"`).
- **Checkpoint lessons** (empty quiz): the cards, the resource link, and a "Mark done" button. This counts as score 100.
- **Finishing:**
  1. `score = correct*100/total`.
  2. `passed = progress.complete(...)`.
  3. If it passed: `record_lesson(today, minutes, perfect, unit_complete, daily_minutes)`, `log_xp`, persist, then show a results screen with "+{xp} XP", the streak flame, and the `Celebrate` overlay when there's a unit completion, a level-up or the goal is reached.
  4. If it failed: "Almost! {score}%. Need 60%", with **Try again** (resets the quiz only) and **Back to path**.
- **Error:** if `write_lesson` returns a fallback with an error on an AI roadmap, a small banner "AI couldn't write this lesson. Showing a checkpoint" with **Retry with AI**. Retry clears this lesson's cache entry and refetches.

- [ ] **Step 1:** Add the `open` dependency and implement the screen and `Celebrate`.
- [ ] **Step 2:** Run with a key. Expected:
  - The first lesson writes in a few seconds.
  - The bridge card mentions Python.
  - Passing the quiz gives +10 (or +15) XP, and the next node becomes current.
  - Opening the next lesson is instant (prefetched).
  - The resource link opens the browser.
- [ ] **Step 3:** Run with `QUESTLINE_LLM=off` on an offline roadmap. Expected:
  - `c-rust` Core concepts shows the pre-written lesson with a quiz.
  - Serde Core concepts shows a generic checkpoint with Mark done.
- [ ] **Step 4:** Run clippy and fmt. Commit `feat(app): lessons, quizzes and rewards`.

---

### Task 14: Plan changes, settings, missed days

**Files:**
- Create: `crates/app/src/components/plan_diff.rs`, `crates/app/src/screens/settings.rs`, `crates/app/src/screens/welcome_back.rs`
- Modify: `crates/app/src/screens/mod.rs`, `crates/app/src/routes.rs` (if needed), `crates/app/assets/main.css`

**Interfaces:**
- Consumes: `rebuild_roadmap` (T11), `diff`, `PlanDiff` (T4), `GameState::on_app_open`, `DayCheck` (T5), `Celebrate` (T13).
- Produces:
  - `#[component] fn PlanDiffModal(before: Roadmap, after: Roadmap, on_apply: EventHandler<()>, on_cancel: EventHandler<()>) -> Element`
  - An "Edit goal & skills" entry point (from Settings) into Onboarding step 3 and Gap review, with the existing roadmap kept for diffing.

**Behavior:**
- **Plan diff modal:**
  - Lines: "+ Added: Serde", "− Removed: PostgreSQL", "↕ Moved: …", "✓ {kept_done} completed lessons kept".
  - Time: "Time: 18h 20m → 21h 40m (+3h 20m)", "ETA: Dec 20 → Dec 23".
  - Buttons: **Apply** and **Cancel**.
  - Apply: saves the roadmap and gaps, clears the lesson cache for removed skills, and returns to Path.
  - An empty diff shows "No changes to your path."
- **Settings:**
  - **AI toggle:** calls `planner.set_ai_enabled` and saves settings. It shows "API key: found / not found (set ANTHROPIC_API_KEY)" and never shows the key.
  - **Daily minutes** select.
  - **Edit goal & skills.**
  - A **Developer** section: "Simulate next day" (`day_offset += 1`, then run the day check), "Simulate missed day" (`day_offset += 2`, then run the day check), and "Reset all data" (with a confirm).
- **Day check:** runs at startup (from `Home`) and after the simulate buttons: `game.on_app_open(app.today())`.
  - `FreezeUsed` or `StreakLost` → navigate to `WelcomeBack`.
  - `Continued` or `SameDay` → nothing.
  - Then persist.
- **WelcomeBack:**
  - `FreezeUsed`: "🧊 A streak freeze saved your {streak}-day streak", with the freezes left.
  - `StreakLost`: "Welcome back! Your progress is safe. Let's start a new streak", with no shaming.
  - Both show the recalculated ETA and a **Continue** button to Path.

- [ ] **Step 1:** Implement the modal, Settings and WelcomeBack, and wire up the day check.
- [ ] **Step 2:** Run the app. Expected:
  - Edit goal: adding Kubernetes shows the diff with "+ Added: Kubernetes", correct time and ETA deltas, and completed lessons kept. Apply updates the path.
  - Simulate missed day → the freeze screen. Simulate missed day twice more → the streak-lost screen. XP and progress are unchanged.
  - Toggling AI off → re-plan → the offline banner.
- [ ] **Step 3:** Run clippy and fmt. Commit `feat(app): plan diff, settings and missed-day handling`.

---

### Task 15: README, agent files, worklog finish and demo rehearsal

**Files:**
- Create: `README.md`, `CLAUDE.md` (project conventions for coding agents: crate boundaries, test commands, commit trailers, the no-secrets rule), `docs/demo-script.md` (the spec's §11 steps with exact clicks)
- Modify: `.worklog/README.md` (fill in "About your build": Rust / Dioxus desktop UI / Claude Code with Claude Opus 5.5 / `claude-opus-5-5` / extensions; fill in every decision's **Commits** and **Looking back**)

**README contents:**
- **What it is:** one paragraph and a screenshot.
- **Stack:** "Built in **Rust** (Dioxus desktop)".
- **Prerequisites:**
  - Rust 1.95+.
  - macOS needs nothing extra.
  - Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libxdo-dev`.
  - Windows: WebView2.
  - Optional: `dx`.
- **Run:**
  - `export ANTHROPIC_API_KEY=…` (optional; without it the app runs in offline mode)
  - `cargo run -p questline-app`, or `cd crates/app && dx serve --platform desktop`
- **Env vars:** `QUESTLINE_LLM=off`, `QUESTLINE_DB`.
- **Tests:** `cargo test --workspace`.
- **Architecture:** the crate diagram, and how the AI and its fallback work.
- **The five capabilities:** where each lives.
- **Extensions:** the list.

- [ ] **Step 1:** Write the README, `CLAUDE.md` and `docs/demo-script.md`.
- [ ] **Step 2:** Run `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`. Expected: all pass.
- [ ] **Step 3:** Run `git grep -n -I -E 'sk-ant|ANTHROPIC_API_KEY=.+[A-Za-z0-9]{20}'`. Expected: no matches.
- [ ] **Step 4:** Rehearse `docs/demo-script.md` end to end on a fresh DB (`QUESTLINE_DB=/tmp/demo.db`), twice: once with AI, once switching AI off at step 7. Note any step that takes over 10 s and fix it, or plan to cut it in the edit.
- [ ] **Step 5:** Fill in the worklog's Commits fields from `git log --grep="Decision: Dn" --oneline`, and keep it under 200 lines (`wc -l`).
- [ ] **Step 6:** Commit `docs: README, agent conventions, demo script, worklog`.
- [ ] **Step 7:** Tell the user the manual steps that remain:
  - Create the public GitHub repo and push (the user decides the name).
  - Record the video.
  - Export session logs from `~/.claude/projects/` with paths, emails and account IDs removed into `agent-logs/`, then commit them.
  - Submit before **Wed 9 Dec 09:00 CET**.

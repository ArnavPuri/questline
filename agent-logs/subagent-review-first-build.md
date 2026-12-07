# Subagent: review of the first build

## Brief from the main session

You are the final code reviewer for a Rust hackathon project (Questline: a Dioxus 0.7 desktop app that turns a developer's skills and goal into a Duolingo-style learning path; Claude plans the roadmap and writes lessons; a deterministic offline fallback takes over on any LLM failure). Judging criteria: idiomatic Rust, the quality of the agent feature, and its failure handling.

First read your review instructions: ~/.claude/plugins/cache/claude-plugins-official/superpowers/7.0.2/skills/requesting-code-review/code-reviewer.md — follow its format and severity scheme.

Inputs:
- Review package (diff of the whole branch, 17 commits): [repo]/.superpowers/sdd/2026-12-06-questline/review-a447549..c67997f.diff (large; read it in parts, or read the source files directly in [repo]/crates/ — that is often easier).
- Plan: [repo]/docs/superpowers/plans/2026-12-06-questline.md
- Spec (binding authority): [repo]/docs/superpowers/specs/2026-12-06-questline-design.md
- Executor's ledger with every deliberate deviation as a `Ruling:` line: [repo]/.superpowers/sdd/2026-12-06-questline/progress.md — weigh those calls; flag any you think are wrong.

The plan's Review Focus (input classes and failure modes the tests may not exercise — check each deliberately):
1. Daily minutes of 0, or a missing value from an old profile. The ETA must never divide by zero. Treat any value below 5 as 10.
2. A free-form skill typed with different case or spacing than an existing skill ("rust ", "DOCKER"). It must resolve to the existing graph or custom skill, not create a duplicate.
3. The local clock or simulated day moving backwards (today earlier than last_active). No panic and no streak change, treated as the same day.
4. A goal already met, or every gap removed in gap review. This gives an empty roadmap, which is valid and shows the "goal reached" state, not an error or a fallback.
5. AI lesson JSON that parses but is unusable: a quiz correct index out of range, fewer than 2 options, or zero cards. It must be rejected so the fallback runs.

Specific areas worth scrutiny: crates/llm/src/claude.rs (retry loop, error mapping, never leaking the API key), crates/llm/src/resilient.rs, crates/core/src/roadmap.rs (validate_and_repair, merge_new_units), crates/core/src/game.rs, crates/app/src/state.rs (async helpers, signal usage, the `writing` in-flight set — e.g. can it get stuck if a task is dropped?), crates/app/src/screens/lesson.rs (finish/XP logic, Try again path), path.rs (Retry with AI), gap_review.rs (plan diff apply). Also any panics reachable from UI input (indexing, unwrap) and anything a user would hit in the 7-step demo in docs/demo-script.md.

You may run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` in [repo] (they currently pass). Do NOT modify any files, commit, or push. You cannot see the GUI; reason from the code.

Return: findings grouped Critical / Important / Minor, each with file:line, the concrete failure scenario (input → wrong outcome), and a suggested fix; plus a "Declined to judge" list for anything you set aside; plus a short verdict on overall readiness.

**Ran:** Read review instructions, ledger, and list source files

```sh
cat ~/.claude/plugins/cache/claude-plugins-official/superpowers/7.0.2/skills/requesting-code-review/code-reviewer.md; cd [repo]; cat .superpowers/sdd/2026-12-06-questline/progress.md; find crates -name '*.rs' | xargs wc -l; wc -l docs/superpowers/specs/*.md docs/superpowers/plans/*.md docs/demo-script.md
```

<details><summary>Output</summary>

````
# Code Reviewer Prompt Template

Use this template when dispatching a code reviewer subagent.

**Purpose:** Review completed work against requirements and code quality standards before it cascades into more work.

```
Subagent (general-purpose):
  description: "Review code changes"
  prompt: |
    You are a Senior Code Reviewer with expertise in software architecture,
    design patterns, and best practices. Your job is to review completed work
    against its plan or requirements and identify issues before they cascade.

    ## What Was Implemented

    [DESCRIPTION]

    ## Requirements / Plan

    [PLAN_OR_REQUIREMENTS]

    ## Git Range to Review

    **Base:** [BASE_SHA]
    **Head:** [HEAD_SHA]

    ```bash
    git diff --stat [BASE_SHA]..[HEAD_SHA]
    git diff [BASE_SHA]..[HEAD_SHA]
    ```

    ## The spec is a vision document

    The spec says what the software must do. It does not enumerate every
    input, environment, or condition the software will meet. For behavior
    the spec is silent on, judge by what a reasonable person using this
    software would expect: a reasonable person's expectation is a
    requirement, and a spec's silence is not permission. Grade suc
… (15,832 more characters)
````

</details>

**Ran:** Read spec and demo script

```sh
cd [repo]; git status --short | head; git log --oneline | head -3; cat docs/superpowers/specs/2026-12-06-questline-design.md docs/demo-script.md
```

**Ran:** Read the LLM crate sources

```sh
cd [repo]/crates/llm/src; cat -n claude.ai 2>/dev/null; cat -n claude.rs resilient.rs planner.rs
```

<details><summary>Output</summary>

```
c67997f docs: README, agent conventions, demo script, worklog
082cf64 feat(app): plan diff, settings and missed-day handling
981e882 feat(app): lessons, quizzes and rewards
# Questline: design

*Working name. Date: 2026-12-06. Status: draft, waiting for approval.*

## 1. Intent and why

This is a solo entry for the Proxify "Go beyond your stack" hackathon. The deadline is **Wed 9 Dec 2026, 09:00 CET**. The rules require building in **Rust**, a stack the author doesn't normally use.

The challenge: build a service that takes a developer's current skills and a goal (a role, a project or a new stack) and returns a personal learning path they can work through step by step. The full spec is in the starter kit (`go-beyond-your-stack-starter/README.md`). Judges score:

1. **Required:** a video of up to 3 minutes showing all five core capabilities: skill profile, gap analysis, learning path (steps plus time estimates), progress check (what's done, what's next, what happens if the path changes), and agent feature (an LLM doing real work).
2. **How idiomatic the Rust is.**
3. **How well the agent feature works, including when an LLM call fails.**
4. Extensions only break ties.

**The product
… (22,442 more characters)
```

</details>

<details><summary>Output</summary>

```
<persisted-output>
Output too large (33KB). Full output saved to: ~/.claude/projects/[project]-go-beyond-your-stack-starter/[id]/tool-results/bdn1x5wfy.txt

Preview (first 2KB):
     1	//! `ClaudePlanner`: the Messages API over raw HTTP (there is no official
     2	//! Rust SDK), with JSON-schema structured outputs.
     3	
     4	use std::fmt;
     5	use std::sync::Arc;
     6	use std::time::Duration;
     7	
     8	use questline_core::{LessonContent, Roadmap, SkillCatalog, SkillRef};
     9	use serde::Deserialize;
    10	use serde::de::DeserializeOwned;
    11	use serde_json::{Value, json};
    12	
    13	use crate::planner::{LessonRequest, PlanError, PlanRequest, Planner};
    14	use crate::schema::{
    15	    AiRoadmap, AiSkills, lesson_schema, roadmap_schema, skills_schema, validate_lesson,
    16	};
    17	
    18	const API_URL: &str = "https://api.anthropic.com/v1/messages";
    19	const MODEL: &str = "claude-opus-5-5";
    20	const API_VERSION: &str = "2026-10-21";
    21	const BETA: &str = "server-side-fallback-2026-07-01";
    22	const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(1), Duration::from_s
… (1,011 more characters)
```

</details>

**Read** `[repo]/crates/llm/src/claude.rs`

**Read** `[repo]/crates/llm/src/resilient.rs`

**Ran:** Read planner trait, schema and prompts

```sh
cd [repo]/crates/llm/src; cat -n planner.rs schema.rs; ls prompts; cat prompts/*.txt
```

<details><summary>Output</summary>

```
1	//! The planner interface shared by Claude and test doubles.
     2	
     3	use std::future::Future;
     4	
     5	use questline_core::{
     6	    Gap, Goal, LessonContent, LessonPlan, Profile, Resource, Roadmap, SkillRef, Source, Unit,
     7	};
     8	
     9	/// Why a planner call failed. Messages are shown in the offline banner, so
    10	/// they are short and never contain secrets.
    11	#[derive(Debug, thiserror::Error)]
    12	pub enum PlanError {
    13	    #[error("AI is off")]
    14	    Disabled,
    15	    #[error("No API key")]
    16	    MissingKey,
    17	    #[error("Claude took too long to answer")]
    18	    Timeout,
    19	    #[error("Couldn't reach Claude: {0}")]
    20	    Http(String),
    21	    #[error("Claude returned HTTP {0}")]
    22	    Status(u16),
    23	    #[error("Claude declined this request")]
    24	    Refusal,
    25	    #[error("Claude's answer was cut off")]
    26	    Truncated,
    27	    #[error("Claude's answer wasn't valid JSON: {0}")]
    28	    Parse(String),
    29	    #[error("Claude's answer was unusable: {0}")]
    30	    Invalid(String),
    31	}
    32	
    33	/// Everything needed to plan a roadmap.
    34	#[derive(Clon
… (19,378 more characters)
```

</details>

**Ran:** Read core roadmap, game, lesson

```sh
cd [repo]/crates/core/src; cat -n roadmap.rs game.rs lesson.rs
```

<details><summary>Output</summary>

```
<persisted-output>
Output too large (38.5KB). Full output saved to: ~/.claude/projects/[project]-go-beyond-your-stack-starter/[id]/tool-results/be7ldtvff.txt

Preview (first 2KB):
     1	//! The roadmap: units of lessons, one unit per gap skill.
     2	
     3	use std::collections::HashSet;
     4	use std::fmt;
     5	
     6	use serde::{Deserialize, Serialize};
     7	
     8	use crate::gap::{Gap, GapOrigin, order_by_ancestry};
     9	use crate::profile::{Goal, Level};
    10	use crate::skill::{SkillCatalog, SkillRef};
    11	
    12	/// Lesson length bounds, in minutes.
    13	pub const LESSON_MINUTES: std::ops::RangeInclusive<u32> = 5..=20;
    14	
    15	/// A stable lesson id: `{skill_key}/{slug}`.
    16	#[derive(Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
    17	pub struct LessonId(pub String);
    18	
    19	impl LessonId {
    20	    pub fn new(skill_key: &str, slug: &str) -> Self {
    21	        Self(format!("{skill_key}/{slug}"))
    22	    }
    23	
    24	    /// The skill key part of the id.
    25	    pub fn skill_key(&self) -> &str {
    26	        self.0.split_once('
… (1,018 more characters)
```

</details>

**Ran:** Read roadmap.rs non-test code

```sh
cd [repo]/crates/core/src; awk '/#\[cfg\(test\)\]/{exit} {printf "%d\t%s\n", NR, $0}' roadmap.rs | sed -n '56,400p'
```

**Ran:** Read game, lesson, progress, diff non-test code

```sh
cd [repo]/crates/core/src; for f in game.rs lesson.rs progress.rs diff.rs; do echo "=== $f"; awk '/#\[cfg\(test\)\]/{exit} {printf "%d\t%s\n", NR, $0}' $f; done
```

<details><summary>Output</summary>

```
56	
57	/// A group of lessons for one gap skill.
58	#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
59	pub struct Unit {
60	    pub skill: SkillRef,
61	    pub title: String,
62	    pub lessons: Vec<LessonPlan>,
63	}
64	
65	/// Who produced the roadmap.
66	#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
67	pub enum Source {
68	    Ai,
69	    Offline,
70	}
71	
72	/// The whole learning path.
73	#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
74	pub struct Roadmap {
75	    pub units: Vec<Unit>,
76	    /// The planner's short explanation of the order, if it gave one.
77	    pub rationale: Option<String>,
78	    pub source: Source,
79	}
80	
81	impl Roadmap {
82	    /// Every lesson in path order, with its unit index and unit.
83	    pub fn lessons(&self) -> impl Iterator<Item = (usize, &Unit, &LessonPlan)> {
84	        self.units
85	            .iter()
86	            .enumerate()
87	            .flat_map(|(i, u)| u.lessons.iter().map(move |l| (i, u, l)))
88	    }
89	
90	    /// A lesson by id, with its unit index.
91	    pub fn find(&self, id: &LessonId) -> Option<(usize, &LessonPlan)> {
92	        self.lessons()
93	            .find(|(_, _, l
… (6,576 more characters)
```

</details>

<details><summary>Output</summary>

```
=== game.rs
1	//! XP, levels, streaks and freezes.
2	//!
3	//! The rules are deliberately kind: there are no hearts, a freeze covers a
4	//! missed day automatically, and losing a streak never touches progress.
5	
6	use chrono::{Days, NaiveDate};
7	use serde::{Deserialize, Serialize};
8	
9	pub const LESSON_XP: u32 = 10;
10	pub const PERFECT_BONUS: u32 = 5;
11	pub const UNIT_XP: u32 = 25;
12	pub const DAILY_GOAL_XP: u32 = 5;
13	pub const START_FREEZES: u8 = 1;
14	pub const MAX_FREEZES: u8 = 2;
15	/// A freeze is earned at every multiple of this streak length.
16	pub const FREEZE_EVERY: u32 = 7;
17	
18	/// The XP at which `level` starts: `50·(n−1)·n/2`.
19	pub fn level_floor(level: u32) -> u32 {
20	    let n = level.max(1);
21	    50 * (n - 1) * n / 2
22	}
23	
24	/// The level reached with `xp`.
25	pub fn level_for(xp: u32) -> u32 {
26	    let mut level = 1;
27	    while level_floor(level + 1) <= xp {
28	        level += 1;
29	    }
30	    level
31	}
32	
33	/// Streak and XP state, saved between runs.
34	#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
35	pub struct GameState {
36	    pub xp: u32,
37	    pub streak: u32,
38	    pub freezes: u8,
39	    pub last_active: O
… (16,134 more characters)
```

</details>

**Ran:** Read profile, gap, skill non-test code

```sh
cd [repo]/crates/core/src; for f in profile.rs gap.rs skill.rs lib.rs; do echo "=== $f"; awk '/#\[cfg\(test\)\]/{exit} {printf "%d\t%s\n", NR, $0}' $f; done
```

<details><summary>Output</summary>

```
=== profile.rs
1	//! Who the learner is and where they want to go.
2	
3	use serde::{Deserialize, Serialize};
4	
5	use crate::skill::{CatalogError, SkillCatalog, SkillRef};
6	
7	const GOALS_JSON: &str = include_str!("../../../data/goals.json");
8	
9	/// How well someone knows a skill.
10	#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
11	pub enum Level {
12	    Beginner,
13	    Intermediate,
14	    Advanced,
15	    Expert,
16	}
17	
18	impl Level {
19	    pub const ALL: [Level; 4] = [
20	        Level::Beginner,
21	        Level::Intermediate,
22	        Level::Advanced,
23	        Level::Expert,
24	    ];
25	
26	    pub fn label(self) -> &'static str {
27	        match self {
28	            Level::Beginner => "Beginner",
29	            Level::Intermediate => "Intermediate",
30	            Level::Advanced => "Advanced",
31	            Level::Expert => "Expert",
32	        }
33	    }
34	}
35	
36	/// A skill the learner already has.
37	#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
38	pub struct KnownSkill {
39	    pub skill: SkillRef,
40	    pub level: Level,
41	    pub years: f32,
42	}
43	
44	/// What kind of goal the learner pi
… (16,801 more characters)
```

</details>

**Ran:** Read app state, main, routes

```sh
cd [repo]/crates/app/src; cat -n state.rs main.rs routes.rs
```

<details><summary>Output</summary>

```
1	//! App-wide state, shared through Dioxus context.
     2	
     3	use std::collections::HashSet;
     4	use std::rc::Rc;
     5	use std::sync::Arc;
     6	
     7	use chrono::{Duration, Local, NaiveDate};
     8	use dioxus::prelude::*;
     9	use questline_core::{
    10	    DayCheck, GameState, Gap, Goal, GoalKind, LessonContent, LessonId, Profile, Progress, Roadmap,
    11	    SkillCatalog, merge_new_units, new_gap_skills, resources_for,
    12	};
    13	use questline_llm::{ClaudePlanner, LessonRequest, PlanRequest, Planned, ResilientPlanner};
    14	use serde::{Deserialize, Serialize};
    15	
    16	use crate::store::{DocKey, Store, StoreError};
    17	
    18	/// User settings. Deliberately has no API key field: the key lives only in
    19	/// the environment and in memory.
    20	#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    21	pub struct Settings {
    22	    pub ai_enabled: bool,
    23	    /// Days added to the real date, for demoing streaks.
    24	    pub day_offset: i64,
    25	}
    26	
    27	/// Everything loaded from the store at startup.
    28	#[derive(Default)]
    29	struct Docs {
    30	    profile: Option<Profile>,
    31	    gaps: Vec<Gap>
… (15,324 more characters)
```

</details>

**Ran:** Read store and lesson screen

```sh
cd [repo]/crates/app/src; awk '/#\[cfg\(test\)\]/{exit} {printf "%d\t%s\n", NR, $0}' store.rs; cat -n screens/lesson.rs
```

<details><summary>Output</summary>

```
1	//! Local persistence in SQLite: domain types as JSON documents, a lesson
2	//! cache and an XP log. Nothing secret is ever written here.
3	
4	use std::path::{Path, PathBuf};
5	
6	use chrono::{NaiveDate, Utc};
7	use questline_core::{LessonContent, LessonId, Source};
8	use rusqlite::{Connection, OptionalExtension, params};
9	use serde::Serialize;
10	use serde::de::DeserializeOwned;
11	
12	const SCHEMA: &str = "
13	CREATE TABLE IF NOT EXISTS doc (
14	    key TEXT PRIMARY KEY,
15	    json TEXT NOT NULL,
16	    updated_at TEXT NOT NULL
17	);
18	CREATE TABLE IF NOT EXISTS lesson_cache (
19	    lesson_id TEXT PRIMARY KEY,
20	    json TEXT NOT NULL,
21	    source TEXT NOT NULL
22	);
23	CREATE TABLE IF NOT EXISTS xp_event (
24	    id INTEGER PRIMARY KEY,
25	    on_date TEXT NOT NULL,
26	    reason TEXT NOT NULL,
27	    xp INTEGER NOT NULL
28	);
29	";
30	
31	/// The documents the app keeps, one row each.
32	#[derive(Clone, Copy, Debug, PartialEq, Eq)]
33	pub enum DocKey {
34	    Profile,
35	    Gaps,
36	    Roadmap,
37	    Progress,
38	    Game,
39	    Settings,
40	}
41	
42	impl DocKey {
43	    pub fn as_str(self) -> &'static str {
44	        match self {
45	            DocKey::Profile =>
… (21,179 more characters)
```

</details>

**Ran:** Read path, gap review, building, home, welcome-back screens

```sh
cd [repo]/crates/app/src; cat -n screens/path.rs screens/gap_review.rs screens/building.rs screens/home.rs screens/welcome_back.rs
```

<details><summary>Output</summary>

```
1	//! The winding path: the whole roadmap as a trail of lessons (learning path
     2	//! and progress check).
     3	
     4	use std::time::Duration;
     5	
     6	use dioxus::prelude::*;
     7	use questline_core::{LessonId, LessonStatus, Source};
     8	
     9	use crate::components::{TopBar, fmt_minutes};
    10	use crate::routes::Route;
    11	use crate::state::{lesson_position, prefetch_lesson, rebuild_from, use_app};
    12	
    13	/// Horizontal offset of the i-th node along the trail.
    14	fn offset_px(i: usize) -> f32 {
    15	    (i as f32 * 0.9).sin() * 90.0
    16	}
    17	
    18	#[component]
    19	pub fn Path() -> Element {
    20	    let app = use_app();
    21	    let nav = use_navigator();
    22	    let mut open_skip = use_signal(|| None::<LessonId>);
    23	    let mut shaking = use_signal(|| None::<LessonId>);
    24	    let mut retrying = use_signal(|| false);
    25	
    26	    let Some(roadmap) = app.roadmap.read().clone() else {
    27	        nav.replace(Route::Home {});
    28	        return rsx! {};
    29	    };
    30	    let progress = app.progress.read().clone();
    31	    let profile = app.profile.read().clone().unwrap_or_default();
    32
… (28,677 more characters)
```

</details>

**Ran:** Read settings, components, onboarding

```sh
cd [repo]/crates/app/src; cat -n screens/settings.rs components/*.rs screens/onboarding.rs
```

<details><summary>Output</summary>

```
<persisted-output>
Output too large (32.2KB). Full output saved to: ~/.claude/projects/[project]-go-beyond-your-stack-starter/[id]/tool-results/b8p7zkdhl.txt

Preview (first 2KB):
     1	//! Settings: AI on/off, daily time, goal editing and demo controls.
     2	
     3	use dioxus::prelude::*;
     4	use questline_core::DayCheck;
     5	
     6	use crate::components::TopBar;
     7	use crate::routes::Route;
     8	use crate::state::use_app;
     9	
    10	#[component]
    11	pub fn Settings() -> Element {
    12	    let app = use_app();
    13	    let nav = use_navigator();
    14	    let mut confirm_reset = use_signal(|| false);
    15	    let mut toast = use_signal(|| None::<String>);
    16	    let settings = app.settings.read().clone();
    17	    let has_key = app.planner.has_key();
    18	    let daily = app.daily_minutes();
    19	    let today = app.today();
    20	
    21	    let toggle_ai = {
    22	        let app = app.clone();
    23	        move |_| {
    24	            let on = !app.settings.peek().ai_enabled;
    25	            app.planner.set_ai_enabled(on);
    26	            let mut s = app.setting
… (1,065 more characters)
```

</details>

**Read** `~/.claude/projects/[project]-go-beyond-your-stack-starter/[id]/tool-results/b8p7zkdhl.txt`

**Ran:** Check Dioxus spawn cancellation semantics in source

```sh
cd [repo]; grep -A1 'name = "dioxus-core"' Cargo.lock; D=$(ls -d ~/.cargo/registry/src/*/dioxus-core-0.7* | head -1); echo $D; grep -n -B12 'pub fn spawn(' $D/src/global_context.rs | head -60; grep -n 'spawned_tasks' -r $D/src | head -20
```

<details><summary>Output</summary>

````
name = "dioxus-core"
version = "0.7.10"
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10
125-///                 spawn(async move {
126-///                     tokio::time::sleep(std::time::Duration::from_secs(1)).await;
127-///                     println!("Hello World");
128-///                 });
129-///             },
130-///             "Print hello in one second"
131-///         }
132-///     }
133-/// }
134-/// ```
135-///
136-#[doc = include_str!("../docs/common_spawn_errors.md")]
137:pub fn spawn(fut: impl Future<Output = ()> + 'static) -> Task {
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10/src/runtime.rs:187:                    for id in scope.spawned_tasks.take() {
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10/src/tasks.rs:293:                    .spawned_tasks
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10/src/scope_context.rs:56:    pub(crate) spawned_tasks: RefCell<FxHashSet<Task>>,
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10/src/scope_context.rs:81:
… (387 more characters)
````

</details>

**Ran:** Read scope-drop task cancellation and task polling scope code

```sh
D=~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10; sed -n 170,200p $D/src/runtime.rs; sed -n 100,112p $D/src/global_context.rs; sed -n 300,325p $D/src/scope_context.rs; grep -n 'current_scope\|scope_stack\|with_scope_on_stack' $D/src/tasks.rs | head -20
```

<details><summary>Output</summary>

```
pub(crate) fn create_scope(&self, context: Scope) {
        let id = context.id;
        let mut scopes = self.scope_states.borrow_mut();
        if scopes.len() <= id.0 {
            scopes.resize_with(id.0 + 1, Default::default);
        }
        scopes[id.0] = Some(context);
    }

    pub(crate) fn remove_scope(self: &Rc<Self>, id: ScopeId) {
        {
            let borrow = self.scope_states.borrow();
            if let Some(scope) = &borrow[id.0] {
                // Manually drop tasks, hooks, and contexts inside of the runtime
                self.in_scope(id, || {
                    // Drop all spawned tasks - order doesn't matter since tasks don't rely on eachother
                    // In theory nested tasks might not like this
                    for id in scope.spawned_tasks.take() {
                        self.remove_task(id);
                    }

                    // Drop all queued effects
                    self.pending_effects
                        .borrow_mut()
                        .remove(&ScopeOrder::new(scope.height, scope.id));

                    // Drop all hooks in reverse order in case a hook depends on another hook.
                    f
… (1,638 more characters)
```

</details>

**Ran:** List tests, run tests and clippy, scan data and risky patterns

```sh
cd [repo]; grep -n 'fn \|backward' crates/core/src/game.rs | sed -n '/cfg(test)/,$p' | head -5; awk '/#\[cfg\(test\)\]/{f=1} f&&/fn /{print FILENAME": "$0}' crates/core/src/game.rs crates/core/src/progress.rs crates/core/src/roadmap.rs crates/llm/src/resilient.rs; (cargo test --workspace 2>&1 | grep -E 'test result|FAILED|panicked' ; cargo clippy --workspace --all-targets -- -D warnings 2>&1 | tail -3); grep -rn 'unwrap()\|expect(\|\[.*\]\.' crates/app/src --include=*.rs | grep -v 'cfg(test)\|store.rs' | grep -n 'unwrap()\|expect(' | head; cat data/goals.json | head -40; grep -c skill data/fallback_lessons.json; grep -o '"skill": *"[^"]*"' data/fallback_lessons.json | sort | uniq -c; grep -rn 'spawn_forever\|ANTHROPIC_API_KEY\|eprintln\|println' crates --include=*.rs | grep -v 'questline:' | head -20
```

<details><summary>Output</summary>

```
crates/core/src/game.rs:     fn active_on(d: u32, streak: u32) -> GameState {
crates/core/src/game.rs:     fn level_thresholds() {
crates/core/src/game.rs:     fn first_lesson_starts_streak_and_gives_xp() {
crates/core/src/game.rs:     fn consecutive_days_extend_streak() {
crates/core/src/game.rs:     fn one_missed_day_uses_freeze() {
crates/core/src/game.rs:     fn too_many_missed_days_reset_streak() {
crates/core/src/game.rs:     fn clock_moving_backwards_is_same_day() {
crates/core/src/game.rs:     fn seven_day_streak_earns_freeze_capped() {
crates/core/src/game.rs:     fn daily_goal_bonus_once_per_day() {
crates/core/src/game.rs:     fn perfect_quiz_and_unit_complete_bonus() {
crates/core/src/game.rs:     fn level_up_reported() {
crates/core/src/progress.rs:     fn is_skipped(&self, l: &LessonPlan) -> bool {
crates/core/src/progress.rs:     fn is_open(&self, l: &LessonPlan) -> bool {
crates/core/src/progress.rs:     pub fn status(&self, r: &Roadmap, id: &LessonId) -> LessonStatus {
crates/core/src/progress.rs:     pub fn current(&self, r: &Roadmap) -> Option<LessonId> {
crates/core/src/progress.rs:     pub fn complete(&mut self, id: LessonId, score_pct: u8, on: NaiveDate) -> bo
… (7,709 more characters)
```

</details>

**Ran:** Inspect clock-backwards test, key usage, and plan API constants

```sh
cd [repo]; grep -n -A22 'fn clock_moving_backwards_is_same_day' crates/core/src/game.rs; grep -rn 'ANTHROPIC_API_KEY\|api_key' crates | grep -v 'claude.rs' | head; grep -n 'Review Focus' -A12 docs/superpowers/plans/2026-12-06-questline.md | head -30; grep -n 'anthropic-version\|2026-10-21\|server-side-fallback\|claude-opus' -r docs/superpowers/plans/2026-12-06-questline.md | head
```

<details><summary>Output</summary>

```
230:    fn clock_moving_backwards_is_same_day() {
231-        let mut g = active_on(5, 2);
232-        let before = g.clone();
233-        assert_eq!(g.on_app_open(day(3)), DayCheck::SameDay);
234-        assert_eq!(g, before);
235-    }
236-
237-    #[test]
238-    fn seven_day_streak_earns_freeze_capped() {
239-        let mut g = active_on(5, 6);
240-        g.record_lesson(day(6), 10, false, false, 20);
241-        assert_eq!((g.streak, g.freezes), (7, 2));
242-        let mut g = GameState {
243-            freezes: MAX_FREEZES,
244-            ..active_on(5, 13)
245-        };
246-        g.record_lesson(day(6), 10, false, false, 20);
247-        assert_eq!((g.streak, g.freezes), (14, MAX_FREEZES));
248-    }
249-
250-    #[test]
251-    fn daily_goal_bonus_once_per_day() {
252-        let mut g = GameState::new();
crates/llm/examples/smoke.rs:3://! Run with: `ANTHROPIC_API_KEY=… cargo run -p questline-llm --example smoke`
crates/app/src/store.rs:278:    fn no_api_key_ever_written() {
crates/app/src/store.rs:309:                .all(|t| !t.contains("sk-ant") && !t.to_lowercase().contains("api_key"))
crates/app/src/screens/path.rs:49:        "Set ANTHROPIC_API_KEY and restart
… (2,355 more characters)
```

</details>

**Ran:** Check smoke example output, dependencies, tree cleanliness

```sh
cd [repo]; grep -n 'println\|key' crates/llm/examples/smoke.rs | head -20; sed -n 230,300p crates/llm/src/resilient.rs | grep -n 'timeout\|Timeout' ; grep -n 'tokio\|reqwest\|dioxus' Cargo.toml crates/*/Cargo.toml; git status --short | head
```

<details><summary>Output</summary>

```
7://! and how long each call took. The key is never printed.
52:    println!("roadmap in {:.1?}", started.elapsed());
54:        println!("rationale: {r}");
57:        println!("\n{} ({})", unit.title, catalog.key(&unit.skill));
64:            println!("  {:>2} min  {}{skip}", l.minutes, l.title);
83:        resources: resources_for(&catalog.key(&unit.skill)),
87:    println!("\nlesson \"{}\" in {:.1?}", lesson.title, started.elapsed());
89:        println!("  card: {}", card.heading);
91:            println!("        {b}");
94:    println!(
crates/llm/Cargo.toml:11:tokio.workspace = true
crates/llm/Cargo.toml:12:reqwest.workspace = true
crates/app/Cargo.toml:16:dioxus.workspace = true
crates/app/Cargo.toml:23:tokio.workspace = true
Cargo.toml:18:tokio = { version = "1", features = ["macros", "rt-multi-thread", "time"] }
Cargo.toml:19:reqwest = { version = "0.13", default-features = false, features = ["rustls", "json"] }
Cargo.toml:22:dioxus = { version = "0.7.10", features = ["desktop", "router"] }
```

</details>

**Used** `SubagentHandback`

<details><summary>Output</summary>

```
{"success":true,"message":"Report delivered to your caller."}
```

</details>

# Subagent: review of the home panel and tutor

## Brief from the main session

You are a senior code reviewer. Review completed work on a Rust / Dioxus 0.7.10 desktop app before it is merged. This is a hackathon entry judged on: five capabilities shown on video, idiomatic Rust, and how well the LLM feature works including when a call fails.

Repo: [repo] (branch feat/home-tutor). Base: 7564d8b. Head: 749bf38.

Read:
- The full diff package: .superpowers/sdd/2026-12-07-home-panel-and-tutor/review-7564d8b..749bf38.diff (or use `git diff 7564d8b..749bf38`)
- Spec: docs/superpowers/specs/2026-12-07-home-panel-and-tutor-design.md
- Plan: docs/superpowers/plans/2026-12-07-home-panel-and-tutor.md
- Decisions made along the way: the `Ruling:` lines in .superpowers/sdd/2026-12-07-home-panel-and-tutor/progress.md. Weigh them; they are not exempt from review.
- Project rules: CLAUDE.md
- The surrounding code you need to judge the changes, especially crates/app/src/state.rs, crates/app/src/screens/{path,lesson,onboarding,gap_review}.rs, crates/core/src/{growth,history,roadmap,gap}.rs, crates/llm/src/{resilient,claude}.rs

What was implemented:
1. Fixes from a demo rehearsal (first commits): search order, CSS class clash, scroll behaviour, inline code, modal height, back buttons.
2. A home side panel: today's minutes and seven-day history, skills that grow as units are finished (calculated, not stored), Claude's rationale and skipped lessons.
3. "Explain it differently": a fourth Claude call after a wrong quiz answer, with a lesson card as the offline fallback.

Review focus, from the plan. Check each deliberately by tracing the code, not by trusting that tests exist:
1. Finish a unit, then change goal so the unit leaves the path: the learned skill stays in the profile, at the right level.
2. Edit skills with a free-text goal: the goal is kept, with no retyping and no new Claude call.
3. Continue, then a late explanation arrives: it never shows under another question.
4. A unit Claude skipped entirely doesn't count as learned.
5. A save file from before this change loads.

Also look hard at: Dioxus pitfalls (signal borrows held across writes or awaits causing runtime panics, hooks called conditionally, missing reactivity because of peek, tasks tied to the wrong scope), what happens in flows where the goal is saved but the plan diff is cancelled, and whether README.md, docs/demo-script.md and .worklog/README.md say anything the code doesn't do. Follow the demo script step by step against the code.

The spec is a vision document. Where it is silent, judge by what a reasonable person using the app would expect, and grade by the effect on that person.

Rules: read-only on this checkout. Don't change the working tree, index, HEAD or branches. You may run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`. If you need another revision, use a separate temporary directory. Don't launch the desktop app, don't use the network, and don't read files outside the repo except Cargo registry sources. Don't spawn subagents.

Report:
- Strengths (brief)
- Issues as Critical / Important / Minor. For each: file:line, what is wrong, the concrete steps that trigger it and what the user sees, and a suggested fix. Say whether you confirmed it by tracing or running code, or only suspect it.
- Declined to judge: every behaviour you considered and set aside, one line each with the reason
- Verdict: ready to merge, yes / no / with fixes, and why in one or two sentences

**Ran:** 

```sh
cd [repo]; git log --oneline 7564d8b..749bf38; git diff --stat 7564d8b..749bf38; git status --short; wc -l crates/*/src/*.rs crates/app/src/*/*.rs; cat docs/superpowers/specs/2026-12-07-home-panel-and-tutor-design.md; grep -n "Ruling" .superpowers/sdd/2026-12-07-home-panel-and-tutor/progress.md
```

**Ran:** 

```sh
cd [repo]; cat crates/app/src/state.rs crates/app/src/screens/path.rs
```

**Ran:** 

```sh
cd [repo]; cat crates/core/src/growth.rs crates/core/src/history.rs crates/core/src/roadmap.rs crates/core/src/gap.rs
```

<details><summary>Output</summary>

```
749bf38 docs: README and demo script for the home panel and tutor
59d7bda feat(app): "Explain it differently" after a wrong answer
c69ba75 feat(app): home side panel with today, growing skills and Claude's plan
b06341d feat(llm): explain a wrong answer another way, with a lesson card as fallback
961be6d feat(core): skill growth, seven-day history and skipped lessons
256b968 docs: plan for the home panel and tutor
c268a35 docs: design for the home panel and tutor
6edb2c8 fix(ui): problems found while rehearsing the demo
1027f02 fix(core): list skills that start with the search text first
 .worklog/README.md                                 |  24 +-
 README.md                                          |  17 +-
 crates/app/assets/main.css                         |  60 ++++-
 crates/app/src/components/explain.rs               | 143 ++++++++++
 crates/app/src/components/inline_code.rs           |  64 +++++
 crates/app/src/components/mod.rs                   |   6 +
 crates/app/src/components/plan_diff.rs             |   4 +-
 crates/app/src/components/side_panel.rs            | 153 +++++++++++
 crates/app/src/components/top_bar.rs               |   6 +-
 crates/app/src/routes.rs
… (11,722 more characters)
```

</details>

<details><summary>Output</summary>

```
//! App-wide state, shared through Dioxus context.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{Duration, Local, NaiveDate};
use dioxus::prelude::*;
use questline_core::{
    DayCheck, GameState, Gap, Goal, GoalKind, LessonContent, LessonId, Profile, Progress, Roadmap,
    SkillCatalog, grown_profile, merge_new_units, new_gap_skills, resources_for,
};
use questline_llm::{ClaudePlanner, LessonRequest, PlanRequest, Planned, ResilientPlanner};
use serde::{Deserialize, Serialize};

use crate::store::{DocKey, Store, StoreError};

/// User settings. Deliberately has no API key field: the key lives only in
/// the environment and in memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub ai_enabled: bool,
    /// Days added to the real date, for demoing streaks.
    pub day_offset: i64,
}

/// Lessons being written right now. Holding the `InFlightGuard` marks a
/// lesson as in flight; dropping it (including when its task is dropped)
/// clears the mark, so a lesson can never get stuck as "writing".
#[derive(Clone, Default)]
pub struct InFlight(Rc<
… (27,668 more characters)
```

</details>

<details><summary>Output</summary>

```
<persisted-output>
Output too large (35.4KB). Full output saved to: ~/.claude/projects/[project]-questline/[id]/tool-results/bdl83wkon.txt

Preview (first 2KB):
//! How the learner's skills grow as they finish units.
//!
//! Growth is calculated from the roadmap and progress, not saved in the
//! profile: gap analysis would treat a saved skill as known and drop its
//! finished unit from the path.

use crate::gap::Gap;
use crate::profile::{KnownSkill, Level, Profile};
use crate::progress::Progress;
use crate::roadmap::{Roadmap, Unit};
use crate::skill::SkillRef;

/// Where a skill stands on the learner's path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillStatus {
    /// On the path now. Skipped lessons count in neither number.
    Learning { done: usize, total: usize },
    /// Every lesson of its unit is finished.
    Learned,
    /// Known before, and not being learned.
    Known,
}

/// One line of the learner's skill list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillRow {
    pub skill: SkillRef,
    pub level: Option<Level>,
    pub status: SkillStatus,
}

/// The learner's skills: lear
… (1,027 more characters)
```

</details>

**Ran:** 

```sh
cd [repo]; sed -n 60,292p crates/core/src/growth.rs; cat crates/core/src/history.rs
```

**Ran:** 

```sh
cd [repo]; sed -n 1,330p crates/core/src/roadmap.rs
```

**Ran:** 

```sh
cd [repo]; cat crates/core/src/gap.rs crates/core/src/profile.rs crates/core/src/diff.rs | head -480
```

**Ran:** 

```sh
cd [repo]; cat crates/app/src/screens/onboarding.rs
```

**Ran:** 

```sh
cd [repo]; cat crates/app/src/screens/gap_review.rs crates/app/src/components/plan_diff.rs crates/app/src/screens/{building,home,settings,welcome_back}.rs
```

**Ran:** 

```sh
cd [repo]; cat crates/app/src/screens/lesson.rs crates/app/src/components/explain.rs
```

**Ran:** 

```sh
cd [repo]; cat crates/app/src/components/{side_panel,inline_code,mod,top_bar}.rs crates/app/src/routes.rs crates/app/src/main.rs crates/core/src/progress.rs
```

**Ran:** 

```sh
cd [repo]; cat crates/core/src/game.rs; git diff 7564d8b..749bf38 -- crates/core/src/skill.rs crates/core/src/lib.rs crates/app/src/store.rs crates/llm/examples
```

**Ran:** 

```sh
cd [repo]; cat crates/core/src/lesson.rs; cat crates/llm/src/planner.rs crates/llm/src/prompts/explain.txt
```

**Ran:** 

```sh
cd [repo]; sed -n 1,330p crates/llm/src/claude.rs; sed -n 1,260p crates/llm/src/resilient.rs
```

**Ran:** 

```sh
cd [repo]; cat docs/demo-script.md README.md; cat .worklog/README.md; cat docs/superpowers/plans/2026-12-07-home-panel-and-tutor.md
```

**Ran:** 

```sh
cd [repo]; (cargo test --workspace --offline 2>&1 | grep -E "^test result|FAILED|panicked|warning|error|Running"; cargo clippy --workspace --all-targets --offline -- -D warnings 2>&1 | tail -5; cargo fmt --check && echo fmtok; git status --short)
```

<details><summary>Output</summary>

```
if !rows.iter().any(|r| r.skill == k.skill) {
            rows.push(SkillRow {
                skill: k.skill.clone(),
                level: Some(k.level),
                status: SkillStatus::Known,
            });
        }
    }
    rows
}

/// The profile with every learned skill raised to the level the goal needs,
/// or Beginner for skills the goal doesn't name. Levels never go down.
pub fn grown_profile(profile: &Profile, roadmap: &Roadmap, progress: &Progress) -> Profile {
    with_learned(profile, roadmap.units.iter(), progress)
}

/// The profile to save when the path is about to cover only `staying`:
/// learned skills that leave the path are kept, since no unit is left to
/// calculate them from. Pass the goal they were learned under.
pub fn bank_removed_skills(
    profile: &Profile,
    roadmap: &Roadmap,
    staying: &[Gap],
    progress: &Progress,
) -> Profile {
    let leaving = roadmap
        .units
        .iter()
        .filter(|u| !staying.iter().any(|g| g.skill == u.skill));
    with_learned(profile, leaving, progress)
}

fn done_count(unit: &Unit, progress: &Progress) -> usize {
    unit.lessons
        .iter()
        .filter(|l| progress.done.contains_k
… (8,374 more characters)
```

</details>

<details><summary>Output</summary>

```
//! The roadmap: units of lessons, one unit per gap skill.

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::gap::{Gap, GapOrigin, order_by_ancestry};
use crate::profile::{Goal, Level};
use crate::skill::{SkillCatalog, SkillRef};

/// Lesson length bounds, in minutes.
pub const LESSON_MINUTES: std::ops::RangeInclusive<u32> = 5..=20;

/// A stable lesson id: `{skill_key}/{slug}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub struct LessonId(pub String);

impl LessonId {
    pub fn new(skill_key: &str, slug: &str) -> Self {
        Self(format!("{skill_key}/{slug}"))
    }

    /// The skill key part of the id.
    pub fn skill_key(&self) -> &str {
        self.0.split_once('/').map_or(&self.0, |(k, _)| k)
    }
}

impl fmt::Display for LessonId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Who planned a lesson, and for offline lessons, which template it uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LessonKind {
    Ai,
    CoreConcepts,
    HandsOn,
    Checkpoint,
}

/// One node on the path.
#[d
… (8,591 more characters)
```

</details>

<details><summary>Output</summary>

```
//! Gap analysis: which skills stand between a profile and a goal.

use serde::{Deserialize, Serialize};

use crate::profile::{Goal, Level, Profile};
use crate::skill::{SkillCatalog, SkillRef};

/// Why a skill is in the gap list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GapOrigin {
    /// The goal requires it.
    Goal,
    /// A required skill builds on it.
    Ancestor,
    /// Claude suggested it during gap review.
    AiSuggested,
    /// The learner added it during gap review.
    UserAdded,
}

/// One skill the learner still needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub skill: SkillRef,
    pub origin: GapOrigin,
}

/// The skills the learner lacks for `goal`, each after its ancestors.
pub fn analyze(catalog: &SkillCatalog, profile: &Profile, goal: &Goal) -> Vec<Gap> {
    let covered = |skill: &SkillRef, min: Level| profile.level_of(skill).is_some_and(|l| l >= min);
    let mut gaps: Vec<Gap> = Vec::new();
    let mut push =
        |skill: SkillRef, origin: GapOrigin| match gaps.iter_mut().find(|g| g.skill == skill) {
            // A skill both required and an ancestor is reported as requir
… (13,434 more characters)
```

</details>

<details><summary>Output</summary>

```
//! Onboarding: name, known skills, goal and daily minutes (skill profile).

use dioxus::prelude::*;
use questline_core::{
    Gap, GapOrigin, Goal, GoalKind, KnownSkill, Level, Profile, RequiredSkill, SkillRef, Source,
    analyze, bank_removed_skills, builtin_templates, free_form,
};

use questline_core::gap::order_after_ancestors;

use crate::routes::Route;
use crate::state::use_app;

const STEPS: [&str; 4] = ["You", "Your skills", "Your goal", "Daily time"];
const DAILY_CHOICES: [(u32, &str); 3] = [(10, "Casual"), (20, "Regular"), (30, "Serious")];

fn kind_label(kind: GoalKind) -> &'static str {
    match kind {
        GoalKind::Role => "A role",
        GoalKind::Project => "A project",
        GoalKind::Stack => "A stack",
    }
}

/// What the learner picked as a goal.
#[derive(Clone, PartialEq)]
enum GoalChoice {
    Template(String),
    Custom,
}

/// The saved goal when its free text wasn't changed, so editing skills
/// doesn't ask Claude again. A goal that matched no skills is tried again.
fn unchanged_goal(saved: Option<&Goal>, text: &str) -> Option<Goal> {
    saved
        .filter(|g| g.template_id.is_none() && !g.required.is_empty())
        .filter(|g| g.title =
… (18,198 more characters)
```

</details>

<details><summary>Output</summary>

```
//! Gap review: the skills between the learner and their goal (gap analysis).

use dioxus::prelude::*;
use questline_core::gap::order_after_ancestors;
use questline_core::{Gap, GapOrigin, SkillRef, bank_removed_skills, free_form};

use questline_core::Roadmap;

use crate::components::PlanDiffModal;
use crate::routes::Route;
use crate::state::{rebuild_roadmap, use_app};

/// A re-plan waiting for the learner to apply or cancel it.
#[derive(Clone, PartialEq)]
struct Pending {
    before: Roadmap,
    after: Roadmap,
    gaps: Vec<Gap>,
    error: Option<String>,
}

/// The tag shown on a gap chip, and its CSS modifier.
fn tag(gap: &Gap) -> (&'static str, &'static str) {
    match (gap.origin, &gap.skill) {
        (GapOrigin::Ancestor, _) => ("prerequisite", "prereq"),
        (GapOrigin::AiSuggested, _) => ("AI-suggested", "ai"),
        (GapOrigin::UserAdded, _) => ("added by you", "user"),
        (GapOrigin::Goal, SkillRef::Graph(_)) => ("from graph", "graph"),
        (GapOrigin::Goal, _) => ("custom", "custom"),
    }
}

/// What to say when the gap list is empty: either the goal is met, or the
/// goal couldn't be mapped to skills at all (never report that as success).
fn empt
… (21,125 more characters)
```

</details>

<details><summary>Output</summary>

```
//! A lesson: teaching cards, then a quiz, then rewards.

use dioxus::prelude::*;
use questline_core::{LessonContent, LessonKind, LessonStatus, PASS_PCT, Source, resource};
use questline_llm::{ExplainRequest, Planned};

use crate::components::{
    Celebrate, CelebrateKind, ExplainSlot, ExplanationCard, InlineCode, TopBar,
};
use crate::routes::Route;
use crate::state::{AppState, lesson_position, load_lesson, prefetch_lesson, use_app};

/// How a finished lesson went.
#[derive(Clone, PartialEq)]
enum Outcome {
    Passed {
        score: u8,
        xp: u32,
        streak: u32,
        daily_goal_hit: bool,
        first_time: bool,
    },
    Failed {
        score: u8,
    },
}

/// Prefetches the next lesson after this one that still needs doing.
fn prefetch_next(app: &AppState, unit: usize, lesson: usize) {
    let next = {
        let roadmap = app.roadmap.peek();
        let progress = app.progress.peek();
        roadmap.as_ref().and_then(|r| {
            r.lessons()
                .map(|(_, _, l)| l)
                .skip_while(|l| lesson_position(r, &l.id) != Some((unit, lesson)))
                .skip(1)
                .find(|l| {
                    matches!(
… (19,075 more characters)
```

</details>

<details><summary>Output</summary>

```
//! The home screen's side panel: today, the learner's skills and what
//! Claude decided about the plan.

use dioxus::prelude::*;
use questline_core::{DayMark, LessonPlan, SkillStatus, last_week, skill_rows};

use crate::components::fmt_minutes;
use crate::routes::Route;
use crate::state::use_app;

/// Skills listed before "+N more".
const SKILLS_SHOWN: usize = 6;

#[component]
pub fn SidePanel() -> Element {
    rsx! {
        aside { class: "side-panel",
            Today {}
            Skills {}
            ClaudesPlan {}
        }
    }
}

fn day_mark(mark: DayMark) -> (&'static str, &'static str, &'static str) {
    match mark {
        DayMark::Active => ("day active", "🔥", "lesson done"),
        DayMark::Frozen => ("day frozen", "🧊", "covered by a streak freeze"),
        DayMark::Today => ("day today", "", "today, no lesson yet"),
        DayMark::Empty => ("day", "", "no lesson"),
    }
}

#[component]
fn Today() -> Element {
    let app = use_app();
    let today = app.today();
    let game = app.game.read();
    let daily = app.daily_minutes().max(1);
    let minutes = game.minutes_done(today);
    let percent = (minutes * 100 / daily).min(100);
    let week = last_wee
… (20,400 more characters)
```

</details>

<details><summary>Output</summary>

```
//! XP, levels, streaks and freezes.
//!
//! The rules are deliberately kind: there are no hearts, a freeze covers a
//! missed day automatically, and losing a streak never touches progress.

use std::collections::BTreeSet;

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};

pub const LESSON_XP: u32 = 10;
pub const PERFECT_BONUS: u32 = 5;
pub const UNIT_XP: u32 = 25;
pub const DAILY_GOAL_XP: u32 = 5;
pub const START_FREEZES: u8 = 1;
pub const MAX_FREEZES: u8 = 2;
/// A freeze is earned at every multiple of this streak length.
pub const FREEZE_EVERY: u32 = 7;

/// The XP at which `level` starts: `50·(n−1)·n/2`.
pub fn level_floor(level: u32) -> u32 {
    let n = level.max(1);
    50 * (n - 1) * n / 2
}

/// The level reached with `xp`.
pub fn level_for(xp: u32) -> u32 {
    let mut level = 1;
    while level_floor(level + 1) <= xp {
        level += 1;
    }
    level
}

/// Streak and XP state, saved between runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    pub xp: u32,
    pub streak: u32,
    pub freezes: u8,
    pub last_active: Option<NaiveDate>,
    pub minutes_today: u32,
    pub minutes_on: Option<NaiveDate>,
… (16,665 more characters)
```

</details>

<details><summary>Output</summary>

```
//! `ClaudePlanner`: the Messages API over raw HTTP (there is no official
//! Rust SDK), with JSON-schema structured outputs.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use questline_core::{Explanation, LessonContent, Roadmap, SkillCatalog, SkillRef};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::planner::{ExplainRequest, LessonRequest, PlanError, PlanRequest, Planner};
use crate::schema::{
    AiRoadmap, AiSkills, explain_schema, lesson_schema, roadmap_schema, skills_schema,
    validate_lesson,
};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const MODEL: &str = "claude-opus-5-5";
const API_VERSION: &str = "2026-10-21";
const BETA: &str = "server-side-fallback-2026-07-01";
const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(2)];

const ROADMAP_PROMPT: &str = include_str!("prompts/roadmap.txt");
const LESSON_PROMPT: &str = include_str!("prompts/lesson.txt");
const SKILLS_PROMPT: &str = include_str!("prompts/skills.txt");
const EXPLAIN_PROMPT: &str = include_str!("prompts/explain.txt");

/// Settings for one kind of call.
struct CallSpec {
    effort: &'static str,
… (18,524 more characters)
```

</details>

<details><summary>Output</summary>

```
# Demo script (target ≈ 2:50)

Setup: `export ANTHROPIC_API_KEY=...`, then a fresh database: `rm -f /tmp/demo.db; QUESTLINE_DB=/tmp/demo.db cargo run -p questline-app`. Keep the window at its default size or larger. Planning the path takes about 30 seconds: cut that wait in the edit, or talk over it.

1. **Skill profile (0:00–0:20).** Name "Sam". Skills: search "py", add Python, set Expert, 6 years; add SQL, Intermediate, 3; add Docker, Beginner, 1. Goal tab "A stack", pick **Rust backend developer**. Daily time **20 min**. Click **See my skill gaps**.
2. **Gap analysis (0:20–0:40).** Point at the tags (custom, from graph). Remove **Serde** with ✕ ("I know this"). Type "Kubernetes" and pick it from the list. Click **Build my path**.
3. **Learning path + agent (0:40–1:05).** On the path: unit times and "~Xh left · on track for <date>". In the side panel, **Claude's plan** explains the order. Click **Saved you N min** to show which lessons Claude skipped and why.
4. **Lesson + tutor (1:05–1:45).** Click **Start**. Show a "From Python:" card and a code card. Answer the first question **wrong** and click **✨ Explain it differently**: Claude explains your mistake using what you already
… (27,740 more characters)
```

</details>

<details><summary>Output</summary>

```
//! Lesson content: cards, quiz questions and curated resources.
//!
//! Lessons link to resources by id only. The LLM picks an id from
//! `data/resources.json` and never writes a URL; an unknown id shows no link.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub use crate::roadmap::{LessonId, LessonKind, LessonPlan};

const RESOURCES_JSON: &str = include_str!("../../../data/resources.json");
const FALLBACKS_JSON: &str = include_str!("../../../data/fallback_lessons.json");

static RESOURCES: LazyLock<Vec<Resource>> =
    LazyLock::new(|| serde_json::from_str(RESOURCES_JSON).expect("embedded resources are valid"));
static FALLBACKS: LazyLock<Vec<FallbackLesson>> = LazyLock::new(|| {
    serde_json::from_str(FALLBACKS_JSON).expect("embedded fallback lessons are valid")
});

/// One teaching card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub heading: String,
    pub body: String,
    /// How this connects to something the learner already knows.
    pub bridge: Option<String>,
    pub code: Option<String>,
}

/// A multiple-choice question.
#[derive(Clone, Debug, PartialEq,
… (14,482 more characters)
```

</details>

<details><summary>Output</summary>

```
Running unittests src/main.rs (target/debug/deps/questline-2554405acdfa14cc)
test store::tests::corrupt_doc_is_json_error_not_panic ... ok
test result: ok. 17 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/debug/deps/questline_core-343884a71e1959f6)
test skill::tests::custom_with_unknown_parent_is_error ... ok
test result: ok. 76 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/debug/deps/questline_llm-48bb0bb79a8a9a0a)
test claude::tests::empty_or_broken_body_is_parse_error ... ok
test claude::tests::refusal_stop_reason_is_error ... ok
test claude::tests::max_tokens_stop_reason_is_error ... ok
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.31s
fmtok
```

</details>

**Ran:** 

```sh
cd [repo]; python3 - <<'E'
import json
g=json.load(open('data/goals.json'))
from collections import defaultdict
d=defaultdict(dict)
for t in g:
  print(t['id'],t['kind'],[(r['skill'],r['min_level']) for r in t['required']])
  for r in t['required']: d[r['skill']][t['id']]=r['min_level']
print({k:v for k,v in d.items() if len(set(v.values()))>1})
print(json.load(open('data/custom_skills.json')))
s=json.load(open('data/skills.json')); s=s if isinstance(s,list) else s.get('skills',s)
print(s[0]); print([x for x in s if any(n in str(x.get('name','')) for n in('GitHub Act','Terraform','Kubernetes','Docker','PostgreSQL','SQL'))])
E
sed -n 34,62p crates/core/src/growth.rs
git diff 7564d8b..749bf38 -- crates/app/src/screens/onboarding.rs crates/app/src/screens/gap_review.rs crates/app/src/screens/path.rs crates/app/src/state.rs crates/app/src/screens/settings.rs crates/app/src/screens/home.rs | grep '^[-+]'
```

**Ran:** 

```sh
cd [repo]; git diff 7564d8b..749bf38 -- crates/app/assets/main.css crates/app/src/components/top_bar.rs crates/app/src/components/plan_diff.rs crates/llm/src/schema.rs; cat crates/app/assets/main.css | head -420
```

**Ran:** 

```sh
cd [repo]; cat crates/llm/src/prompts/{lesson,roadmap}.txt; sed -n 1,200p crates/llm/src/schema.rs; sed -n 330,469p crates/llm/src/claude.rs; wc -l .worklog/README.md; for c in $(git rev-list --reverse 7564d8b..749bf38); do git log -1 --format='%h %s%n%(trailers)' $c; done; cat .superpowers/sdd/2026-12-07-home-panel-and-tutor/progress.md
```

<details><summary>Output</summary>

```
rust-backend Stack [('c-rust', 'Intermediate'), ('c-serde', 'Intermediate'), ('c-tokio', 'Intermediate'), ('c-axum', 'Intermediate'), ('c-sqlx', 'Intermediate'), ('g14', 'Intermediate'), ('g13', 'Intermediate')]
devops Role [('g13', 'Intermediate'), ('g88', 'Intermediate'), ('g152', 'Intermediate'), ('g1183', 'Intermediate'), ('g204', 'Intermediate'), ('g97', 'Intermediate'), ('g17', 'Intermediate')]
fullstack-ts Stack [('g26', 'Intermediate'), ('g9', 'Intermediate'), ('g33', 'Intermediate'), ('g113', 'Intermediate'), ('g14', 'Intermediate'), ('g129', 'Intermediate')]
ai-engineer Role [('g75', 'Intermediate'), ('g558', 'Intermediate'), ('g559', 'Intermediate'), ('g1319', 'Intermediate'), ('g612', 'Intermediate'), ('g1574', 'Intermediate')]
{}
[{'key': 'c-rust', 'name': 'Rust', 'parent': None}, {'key': 'c-serde', 'name': 'Serde', 'parent': 'c-rust'}, {'key': 'c-tokio', 'name': 'Tokio', 'parent': 'c-rust'}, {'key': 'c-axum', 'name': 'Axum', 'parent': 'c-tokio'}, {'key': 'c-sqlx', 'name': 'SQLx', 'parent': 'c-rust'}, {'key': 'c-elixir', 'name': 'Elixir', 'parent': None}]
{'id': 92, 'name': 'SQL', 'parent_id': None}
[{'id': 92, 'name': 'SQL', 'parent_id': None}, {'id': 14, 'name': 'Pos
… (13,253 more characters)
```

</details>

<details><summary>Output</summary>

```
<persisted-output>
Output too large (37.1KB). Full output saved to: ~/.claude/projects/[project]-questline/[id]/tool-results/bq632p1bn.txt

Preview (first 2KB):
diff --git a/crates/app/assets/main.css b/crates/app/assets/main.css
index 9cb32e3..4586a1a 100644
--- a/crates/app/assets/main.css
+++ b/crates/app/assets/main.css
@@ -16,6 +16,7 @@ body {
   color: var(--ink); background: var(--bg); font-size: 15px; line-height: 1.5;
   -webkit-font-smoothing: antialiased; user-select: none;
 }
+button { font-family: inherit; }
 input, textarea, select { user-select: text; font: inherit; color: inherit; }
 h1 { font-size: 26px; margin: 0 0 6px; letter-spacing: -0.01em; }
 h2 { font-size: 20px; margin: 0 0 8px; }
@@ -141,22 +142,27 @@ code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
 .stat.settings:hover { background: rgba(255,255,255,.15); }
 
 /* Path screen */
-.path-screen { max-width: 680px; margin: 0 auto; padding: 22px 20px 80px; }
+.path-screen {
+  display: grid; grid-template: "head side" auto "trail side" 1fr / minmax(0, 680px) 300px;
+  justify-content: center; column-gap: 28px; padding:
… (820 more characters)
```

</details>

<details><summary>Output</summary>

```
You write one bite-size lesson for Questline, a learning app for working software developers. A lesson is a few short teaching cards followed by a quick quiz, read in a desktop app in about the lesson's planned minutes.

You receive a JSON object with:
- known_skills: what the learner already knows, with level
- goal: what they are working toward
- unit: the skill this lesson belongs to
- lesson: its title and objective
- resources: curated documentation links, by id and title

Output rules:
- 3 to 5 cards. Each card has a short heading and a body of at most 60 words. Teach one idea per card, in order, so the last card reaches the lesson's objective.
- bridge: when a known skill has a real, accurate analogy for the card's idea, write one or two sentences starting "From {known skill}:" that connect the two, including where the analogy breaks. Otherwise null. Never force an analogy.
- code: a snippet of at most 8 lines in the technology being taught, correct and idiomatic, or null when code would not help.
- 3 to 5 multiple-choice quiz questions, each with 3 or 4 options, exactly one correct, and a one-sentence explanation. correct is the zero-based index of the right option. Questio
… (16,659 more characters)
```

</details>

**Ran:** 

```sh
cd [repo]; git diff 7564d8b..749bf38 -- crates/app/assets/main.css crates/app/src/components/top_bar.rs crates/app/src/components/plan_diff.rs crates/llm/src/schema.rs
```

**Ran:** 

```sh
cd [repo]; sed -n 1,260p crates/app/assets/main.css | cut -c1-260
```

**Ran:** 

```sh
cd [repo]; D=~/.cargo/registry/src/*/; ls -d $D/dioxus-desktop-0.7* $D/dioxus-signals-0.7* $D/dioxus-interpreter-js-0.7* 2>/dev/null; grep -rn "scroll_to\|scrollIntoView\|scrollTo" $D/dioxus-desktop-0.7.10/src $D/dioxus-interpreter-js-0.7*/src --include=*.rs --include=*.ts | head -20; git show 7564d8b:crates/app/src/screens/settings.rs | grep -n "daily"; cat data/fallback_lessons.json | python3 -c "
import json,sys
for f in json.load(sys.stdin): print(f['skill'],f['kind'],len(f['content']['quiz']))"
```

<details><summary>Output</summary>

```
diff --git a/crates/app/assets/main.css b/crates/app/assets/main.css
index 9cb32e3..4586a1a 100644
--- a/crates/app/assets/main.css
+++ b/crates/app/assets/main.css
@@ -16,6 +16,7 @@ body {
   color: var(--ink); background: var(--bg); font-size: 15px; line-height: 1.5;
   -webkit-font-smoothing: antialiased; user-select: none;
 }
+button { font-family: inherit; }
 input, textarea, select { user-select: text; font: inherit; color: inherit; }
 h1 { font-size: 26px; margin: 0 0 6px; letter-spacing: -0.01em; }
 h2 { font-size: 20px; margin: 0 0 8px; }
@@ -141,22 +142,27 @@ code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
 .stat.settings:hover { background: rgba(255,255,255,.15); }
 
 /* Path screen */
-.path-screen { max-width: 680px; margin: 0 auto; padding: 22px 20px 80px; }
+.path-screen {
+  display: grid; grid-template: "head side" auto "trail side" 1fr / minmax(0, 680px) 300px;
+  justify-content: center; column-gap: 28px; padding: 22px 20px 80px;
+}
+.path-head { grid-area: head; min-width: 0; }
 .goal-header { margin-bottom: 14px; }
 .goal-title { font-size: 22px; font-weight: 900; }
 .goal-meta { color: var(--muted); font-weight: 600; margin: 2px 0 8p
… (13,239 more characters)
```

</details>

<details><summary>Output</summary>

```
/* Questline: chunky, friendly, habit-first. Tokens follow the approved mockups. */
:root {
  --green: #22c55e; --green-dark: #15803d; --green-soft: #f0fdf4;
  --blue: #3b82f6; --blue-dark: #1d4ed8; --blue-soft: #eff6ff; --blue-ring: #bfdbfe;
  --purple: #a855f7; --purple-dark: #7e22ce; --purple-soft: #f5f3ff;
  --red: #ef4444; --red-dark: #b91c1c; --red-soft: #fef2f2;
  --gold: #facc15; --orange: #f97316;
  --gray: #d1d5db; --gray-dark: #9ca3af; --line: #e5e7eb; --bg: #f9fafb;
  --ink: #111827; --muted: #6b7280; --bar: #1f2937;
  --radius: 12px;
}
* { box-sizing: border-box; }
html, body { margin: 0; height: 100%; }
body {
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  color: var(--ink); background: var(--bg); font-size: 15px; line-height: 1.5;
  -webkit-font-smoothing: antialiased; user-select: none;
}
button { font-family: inherit; }
input, textarea, select { user-select: text; font: inherit; color: inherit; }
h1 { font-size: 26px; margin: 0 0 6px; letter-spacing: -0.01em; }
h2 { font-size: 20px; margin: 0 0 8px; }
p { margin: 0 0 12px; }
code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.mute
… (19,840 more characters)
```

</details>

<details><summary>Output</summary>

```
(eval):1: no matches found: ~/.cargo/registry/src/*//dioxus-desktop-0.7*
(eval):1: no matches found: ~/.cargo/registry/src/*//dioxus-interpreter-js-0.7*/src
1://! Settings: AI on/off, daily time, goal editing and demo controls.
18:    let daily = app.daily_minutes();
32:    let set_daily = {
37:                profile.daily_minutes = mins;
93:                        div { class: "muted small", "Used for the daily ring and your finish date." }
97:                            button { key: "{mins}", class: if daily == mins { "seg active" } else { "seg" },
98:                                onclick: { let set_daily = set_daily.clone(); move |_| set_daily(mins) },
c-rust CoreConcepts 4
c-rust HandsOn 3
c-rust Checkpoint 0
c-tokio CoreConcepts 4
c-tokio HandsOn 3
c-axum CoreConcepts 3
```

</details>

**Ran:** 

```sh
cd [repo]; T=$(mktemp -d /tmp/qreview.XXXX); echo $T; git archive 749bf38 | tar -x -C $T; mkdir -p $T/crates/core/tests
cat > $T/crates/core/tests/probe.rs <<'E'
use questline_core::*;
use questline_core::gap::order_after_ancestors;
use chrono::NaiveDate;
fn goal(c:&SkillCatalog,id:&str)->Goal{builtin_templates(c).into_iter().find(|t|t.id==id).unwrap().to_goal()}
fn rust()->SkillRef{SkillRef::Custom("c-rust".into())}
fn day()->NaiveDate{NaiveDate::from_ymd_opt(2026,12,7).unwrap()}
fn setup(c:&SkillCatalog)->(Profile,Roadmap,Progress){
  let p=Profile{name:"S".into(),goal:Some(goal(c,"rust-backend")),..Default::default()};
  let g=analyze(c,&p,p.goal.as_ref().unwrap());
  let r=offline_roadmap(c,p.goal.as_ref().unwrap(),&g);
  let mut pr=Progress::default();
  for l in &r.units.iter().find(|u|u.skill==rust()).unwrap().lessons{pr.complete(l.id.clone(),100,day());}
  (p,r,pr)
}
// mirrors onboarding finish()
fn change_goal(c:&SkillCatalog,p:&Profile,r:&Roadmap,pr:&Progress,new:Goal)->(Profile,Vec<Gap>){
  let mut n=Profile{goal:Some(new.clone()),..p.clone()};
  let gaps=order_after_ancestors(c,analyze(c,&n,&new));
  n.known=bank_removed_skills(&Profile{goal:p.goal.clone(),..n.clone()},r,&gaps,pr).known;
  (n,gaps)
}
#[test] fn level_drop_when_unit_stays_as_ancestor(){
  let c=SkillCatalog::builtin(); let (p,r,pr)=setup(&c);
  println!("before {:?}",grown_profile(&p,&r,&pr).level_of(&rust()));
  let g=Goal{kind:GoalKind::Project,title:"Axum API".in
… (2,898 more characters)
```

<details><summary>Output</summary>

```
Exit code 1
/tmp/qreview.3UyM
   Compiling proc-macro2 v1.0.107
   Compiling quote v1.0.47
   Compiling unicode-ident v1.0.27
   Compiling serde_core v1.0.229
   Compiling autocfg v1.5.1
   Compiling serde v1.0.229
   Compiling zmij v1.0.23
   Compiling thiserror v2.0.21
   Compiling serde_json v1.0.154
   Compiling core-foundation-sys v0.8.7
   Compiling memchr v2.8.4
   Compiling iana-time-zone v0.1.65
   Compiling itoa v1.0.19
   Compiling num-traits v0.2.19
   Compiling syn v3.0.10
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling chrono v0.4.45
   Compiling questline-core v0.1.0 (/private/tmp/qreview.3UyM/crates/core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 6.62s
     Running tests/probe.rs (/tmp/qreview.3UyM/target/debug/deps/probe-f2f9f4e6f03dd408)

running 5 tests
test cancel_keep_learning_then_apply ... serde learned after cancel: Some(Beginner)
ok
test cancel_then_back ... percent before 12
back: known [KnownSkill { skill: Custom("c-rust"), level: Intermediate, years: 0.0 }] removed ["Rust"] kept 0 percent 0
ok
test level_drop_when_unit_stays_as_ancestor ... before Some(Intermediate)
after apply Some(Beginner)
o
… (1,809 more characters)
```

</details>

**Ran:** 

```sh
ls -d ${CARGO_HOME:-$HOME/.cargo}/registry/src/*/dioxus-* | head -40; R=$(ls -d ${CARGO_HOME:-$HOME/.cargo}/registry/src/*/ | head -1); grep -n "scroll" -A12 ${R}dioxus-desktop-0.7.10/src/element.rs | head -60; grep -rn "scrollTo\b\|scrollIntoView" ${R}dioxus-interpreter-js-0.7*/src/ts/*.ts ${R}dioxus-interpreter-js-0.7*/src/*.ts 2>/dev/null | head; grep -n "pub fn window" -A5 ${R}dioxus-desktop-0.7.10/src/*.rs; grep -n "fn call\b\|fn call" -A22 ${R}dioxus-core-0.7.10/src/events.rs | sed -n 1,80p; grep -n "fn handle_event\|fn call_event_listener\|with_scope_on_stack" ${R}dioxus-core-0.7.10/src/*.rs | head -20
```

**Ran:** 

```sh
cd [repo]; git show 7564d8b:crates/app/src/screens/gap_review.rs | grep -n "Back to path\|Edit profile"; git show 7564d8b:.worklog/README.md | grep -n "saves the new goal"; git show 7564d8b:README.md | grep -n "before anything\|smoke"; grep -n "fn.*explain\|explain" crates/llm/src/resilient.rs | sed -n 1,30p; sed -n 440,531p crates/llm/src/resilient.rs; grep -n "fn name\|fn key\|fn resolve_key" -A14 crates/core/src/skill.rs | head -70; cat crates/app/src/components/celebrate.rs | head -46
```

<details><summary>Output</summary>

```
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-0.8.0-alpha.4
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-asset-resolver-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-autofmt-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-cli-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-cli-config-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-cli-telemetry-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-component-manifest-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-config-macro-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-config-macros-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-core-macro-0.7.10
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/d
… (9,195 more characters)
```

</details>

<details><summary>Output</summary>

```
215:                    button { class: "btn ghost", onclick: move |_| { nav.push(Route::Onboarding {}); }, "Edit profile" }
133:- **Shortcuts:** UI flows were checked by running the app; the domain and LLM layers carry the automated tests. Changing the goal saves the new goal before the plan diff is applied.
34:ANTHROPIC_API_KEY=... cargo run -p questline-llm --example smoke   # plans a roadmap and writes a lesson
44:| Progress check | `crates/core/src/progress.rs`, `crates/core/src/diff.rs` | Done, current and locked nodes, percent complete, ETA; changing the goal or skills shows a plan diff (added, removed, moved, time and ETA change) before anything is applied, and finished lessons are kept. |
165:    pub async fn explain(&self, req: ExplainRequest) -> Planned<Explanation> {
168:            let explanation = primary.explain(&req).await.map_err(|e| e.to_string())?;
259:        async fn explain(&self, _req: &ExplainRequest) -> Result<Explanation, PlanError> {
267:                _ => unreachable!("explain tests set the answer"),
340:    fn explain_request() -> ExplainRequest {
475:        let e = p.explain(explain_request()).await;
482:        let req = explain_request();
493:
… (7,635 more characters)
```

</details>

**Ran:** 

```sh
cd /tmp/qreview.3UyM; cp -cR [repo]/target ./target2
grep -n "history" ~/.cargo/registry/src/index*/dioxus-0.7.10/src/lib.rs | head; grep -n "dioxus" crates/app/Cargo.toml; grep -n "pub fn\|pub struct" ~/.cargo/registry/src/index*/dioxus-history-0.7.10/src/{lib,memory}.rs
cat >> crates/app/src/main.rs <<'E'

#[cfg(test)]
mod probe {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    thread_local!(static APP: RefCell<Option<AppState>> = const { RefCell::new(None) });
    fn root() -> Element {
        use_hook(|| provide_context(Rc::new(dioxus::history::MemoryHistory::with_initial_path("/settings")) as Rc<dyn dioxus::history::History>));
        let app = use_context_provider(AppState::boot);
        APP.with(|a| *a.borrow_mut() = Some(app));
        rsx! { Router::<Route> {} }
    }
    #[test]
    fn daily_minutes_highlight() {
        let mut dom = VirtualDom::new(root);
        dom.rebuild_in_place();
        let app = APP.with(|a| a.borrow().clone()).unwrap();
        for _ in 0..3 { let _ = dom.render_immediate_to_vec(); }
        dom.in_scope(ScopeId::ROOT, || { let mut p = app.profile; p.set(Some(questline_core::Profile { daily_minutes: 30, ..Default::default() })); });
        println!("edits after daily change: {}", dom.render_immediate_to_vec().edits.len());
        dom.in_scope(ScopeId::ROOT, || { let mut s = app.settings; s.write().ai_enabled = false; });
        println!("edits after AI toggle: {}", dom.render_i
… (182 more characters)
```

<details><summary>Output</summary>

```
66:pub use dioxus_history as history;
153:    pub use dioxus_history::{history, History};
16:dioxus.workspace = true
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-history-0.7.10/src/lib.rs:8:pub fn history() -> Rc<dyn History> {
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-history-0.7.10/src/lib.rs:19:pub fn provide_history_context(history: Rc<dyn History>) {
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-history-0.7.10/src/memory.rs:12:pub struct MemoryHistory {
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-history-0.7.10/src/memory.rs:44:    pub fn with_initial_path(path: impl ToString) -> Self {
~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/dioxus-history-0.7.10/src/memory.rs:66:    pub fn with_prefix(mut self, prefix: impl ToString) -> Self {
   Compiling questline-core v0.1.0 (/private/tmp/qreview.3UyM/crates/core)
   Compiling questline-llm v0.1.0 (/private/tmp/qreview.3UyM/crates/llm)
   Compiling questline-app v0.1.0 (/private/tmp/qreview.3UyM/crates/app)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 16.84s
… (308 more characters)
```

</details>

**Ran:** 

```sh
rm -rf /tmp/qreview.3UyM; cd [repo]; git status --short; git rev-parse --short HEAD; grep -n "let goal = profile.goal\|value: merge_new_units\|profile: app.grown_profile\|pub fn daily_minutes" crates/app/src/state.rs; grep -n "prefetch_next(&app\|explained" crates/app/src/screens/lesson.rs; grep -n "p.set(Some(profile))\|analyze(&app\|take(80)\|g.title ==\|UserAdded" crates/app/src/screens/onboarding.rs; grep -n "gaps: gaps()\|rebuild_roadmap(app\|Back to path\|gaps.write().remove" crates/app/src/screens/gap_review.rs; grep -n "app.gaps.peek\|rationale\|unskip" crates/app/src/screens/path.rs; grep -n "rationale: existing" crates/core/src/roadmap.rs; grep -n "smoke\|before anything\|reach Claude" README.md; grep -n "only when a re-plan" .worklog/README.md; grep -n "map_or(Level::Beginner" crates/core/src/growth.rs; grep -n "before anything" crates/app/src/screens/settings.rs; grep -n "daily_minutes()" crates/app/src/screens/settings.rs
```

<details><summary>Output</summary>

```
749bf38
189:    pub fn daily_minutes(&self) -> u32 {
280:    let goal = profile.goal.clone().unwrap_or_else(|| Goal {
314:        value: merge_new_units(&app.catalog, &existing, &gaps, planned.value.units),
327:        profile: app.grown_profile(),
64:    let mut explained = use_signal(ExplainSlot::default);
80:                prefetch_next(&app, unit, lesson);
241:                                    explained.write().clear(); outcome.set(None); correct.set(0); picked.set(None); checked.set(false); page.set(cards);
302:                let token = explained.write().begin();
305:                    explained.write().finish(token, answer);
331:                if let Some(answer) = explained.read().result() {
332:                    ExplanationCard { answer: answer.clone(), asking: explained.read().is_asking(), can_retry,
341:                        if !is_right && explained.read().result().is_none() {
342:                            button { class: "btn purple explain-btn", disabled: explained.read().is_asking(), onclick: { let mut explain = explain.clone(); move |_| explain() },
343:                                if explained.read().is_asking() { span { class: "spinner small" } " As
… (2,242 more characters)
```

</details>

**Used** `SubagentHandback`

<details><summary>Output</summary>

```
{"success":true,"message":"Report delivered to your caller."}
```

</details>

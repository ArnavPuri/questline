# Questline: design

*Working name. Date: 2026-12-06. Status: draft, waiting for approval.*

## 1. Intent and why

This is a solo entry for the Proxify "Go beyond your stack" hackathon. The deadline is **Wed 9 Dec 2026, 09:00 CET**. The rules require building in **Rust**, a stack the author doesn't normally use.

The challenge: build a service that takes a developer's current skills and a goal (a role, a project or a new stack) and returns a personal learning path they can work through step by step. The full spec is in the starter kit (`go-beyond-your-stack-starter/README.md`). Judges score:

1. **Required:** a video of up to 3 minutes showing all five core capabilities: skill profile, gap analysis, learning path (steps plus time estimates), progress check (what's done, what's next, what happens if the path changes), and agent feature (an LLM doing real work).
2. **How idiomatic the Rust is.**
3. **How well the agent feature works, including when an LLM call fails.**
4. Extensions only break ties.

**The product:** a **standalone desktop app** that turns your goal into a **Duolingo-style learning journey**:

- A winding path of units, one per missing skill, each made of short lessons.
- Each lesson has bite-size cards that build on what you already know, a short quiz, and a link to a trusted resource.
- XP, levels and streaks reward you for coming back every day.

The author named two things as core:

- **The UI and the habit-building experience.**
- **The LLM has to be smart and do real work** creating the roadmap.

## 2. Goals, non-goals, anti-goals

**Goals**
- All five core capabilities run on screen, smoothly, within one 3-minute demo.
- The app feels like a game: a winding path, celebratory feedback, XP, levels, streaks and a daily goal.
- The LLM builds the roadmap and writes the lessons. Its work is visible: it skips lessons for things you already know, says why, and explains concepts by analogy to your known languages.
- When the LLM fails, the app still works with a deterministic plan and built-in content, and the UI says clearly that it's running in offline mode.
- The codebase reads as idiomatic Rust: clear types, `Result`/`?` error handling, traits at the boundaries, pure tested core logic.

**Non-goals**
- Accounts, login, multiple users per install, or cloud sync. The app has one local user.
- Mobile or web builds.
- A large hand-curated content library. A small curated resource list is enough.
- Content authoring or admin tools.

**Anti-goals** (failures even if everything technically works)
- **Hallucinated links.** The LLM never makes up URLs. Resources come only from our curated list.
- **A blank screen or crash when the LLM is down.** Every LLM path has a fallback.
- **Non-Rust UI code.** No TypeScript or JavaScript framework in the repo. CSS is fine.
- **A stored secret.** The API key is read from the environment only. It is never written to disk, SQLite, logs or the repo.
- **A demo that needs fiddly manual setup.**
- **Punishing gamification** (hearts, lost progress). Missing a day is handled kindly.

## 3. Constraints

- **Stack:** Rust (stable 1.95 is installed) with **Dioxus desktop**.
- **Time:** about 2.5 days of build time, including the demo video and the decision log.
- **Submission requirements** (from the starter kit):
  - A public repo of your own, with the first commit after kick-off.
  - A README that names the stack and explains how to run the app locally.
  - A decision log in `.worklog/README.md` under 200 lines, with IDs `D1, D2…`. Each entry is added in the same commit as its first code, and commits are tagged with a `Decision: Dn` trailer.
  - Agent files and session logs, with paths, emails and account IDs removed.
  - Git history kept as it is: no squash, rebase or force-push.
- **Skill graph data:** `skills.json` has 100 skills shaped as `{id, name, parent_id}`, in a shallow tree. **It contains no Rust, Tokio or Elixir**, and no prerequisites, time estimates or level definitions. The app must support skills that aren't in the graph (see §6.2).
- **LLM:** the Anthropic Claude API. The author has a key. There is no official Rust SDK, so we call the HTTP API with `reqwest`.

## 4. Approaches considered

**App framework** (picked: **Dioxus desktop**)
- **Dioxus desktop (picked):** React-style components written in Rust (`rsx!`), styled with CSS, in a native window with a system webview. All the code is Rust, CSS gives the game-like look, async runs on Tokio, and hot reload speeds up UI work. Trade-off: it's a younger ecosystem with fewer examples.
- **Tauri with a TypeScript/React frontend:** the fastest path to a polished UI. Rejected because about half the code, including the "core" UI, would be TypeScript, which hurts both the idiomatic-Rust score and the stack rule.
- **Iced or egui:** very idiomatic native Rust. Rejected because game-like visuals and animation would be too slow to build in the time available.

**Home screen** (picked: **A, winding path**). The alternatives were (B) an RPG skill tree, which gives freedom but a weaker "do the next thing" pull, and (C) a single "today" card, which is great for habit but less impressive on first look.

**Lesson style** (picked: **A, bite-size lessons inside the app**). The AI writes 3–5 short cards that build on what you know, with quiz questions mixed in and a curated "go deeper" link. The alternative (B), reading elsewhere and coming back for a quiz, was simpler but takes you out of the app and feels less like a game.

**LLM provider** (picked: **Claude API**). The alternative, a local Ollama model, is free but produces noticeably weaker roadmaps and quizzes, which goes against "the LLM must be smart".

## 5. Architecture

A Cargo workspace with three crates:

```
questline/
├── Cargo.toml                 # workspace
├── crates/
│   ├── core/                  # pure domain logic: no IO, no UI, unit-tested
│   ├── llm/                   # Claude client, prompts, response validation, fallback
│   └── app/                   # Dioxus desktop UI, SQLite persistence, wiring
├── data/
│   ├── skills.json            # copied from the starter kit
│   ├── goals.json             # goal templates (role/stack → required skills)
│   ├── resources.json         # curated trusted links per skill
│   └── fallback_lessons.json  # pre-written lessons for offline mode
└── .worklog/README.md
```

- **`core`** owns the types and rules: the skill graph, profile, goal, gap analysis, roadmap, plan diff, progress, XP, levels and streak. It has no async code and no IO, which makes it easy to test and an idiomatic showcase. The data files are embedded with `include_str!` and parsed with `serde`.
- **`llm`** defines a `Planner` trait with two implementations: `ClaudePlanner` (HTTP) and `OfflinePlanner` (deterministic). The trait has two operations:
  - `plan_roadmap(profile, goal, gaps) -> Result<Roadmap, PlanError>`
  - `write_lesson(lesson_ctx) -> Result<Lesson, PlanError>`

  A `ResilientPlanner` wraps the two. It tries Claude, validates the response, falls back to offline on any error, and reports which source was used, so the UI can show it.
- **`app`** holds the Dioxus components and the screens. It saves state to a local SQLite file (`rusqlite` with the bundled feature) in the platform's app-data directory.

## 6. The five capabilities: behavior

### 6.1 Skill profile
- **Onboarding flow:**
  1. Your name.
  2. **Your skills:** search the skill graph, add a skill, set its level (Beginner / Intermediate / Advanced / Expert) and years of experience.
  3. **Your goal:** pick a type (role, project or stack), then pick a template ("Rust backend developer", "DevOps engineer", "Full-stack TypeScript", …) or describe it in free text.
  4. **Daily time:** 10, 20 or 30 minutes.
- Everything is saved to SQLite and can be edited later from a Profile screen.

### 6.2 Gap analysis
- **Required skills:**
  - From a goal template, they come from `goals.json`. Each template lists graph skill IDs plus **custom skills** that aren't in the graph (e.g. "Rust", "Tokio", "Axum").
  - From a free-text goal, the LLM proposes the required skills. It is limited to graph skill IDs plus clearly marked custom skills. Offline, the app falls back to keyword matching against graph skill names, and the user picks the rest.
- **Tree expansion:** required graph skills pull in their ancestors through `parent_id`. For example, Next.js brings in Node.js and JavaScript. Ancestors serve as basic prerequisites.
- **Custom skills** *(builder's call)*:
  - Defined in `data/custom_skills.json` with a stable key, a name and an optional parent, e.g. `c-tokio` under `c-rust`, or `c-rust` with no parent. Curated resources and fallback lessons can attach to them like graph skills.
  - In gap review the user can also type a **free-form** skill. It becomes a leaf with no parent, no resources and no fallback lesson. The AI still plans and writes lessons for it, and offline it gets generic Checkpoints.
  - In `core`, the skill reference is an enum: `SkillRef::Graph(id) | SkillRef::Custom(key) | SkillRef::FreeForm(name)`.
- **Gap = required − known.** A known skill counts as covered if its level is at least the level the goal needs (default: Intermediate).
- **Gap review screen:** a list of missing-skill chips, each tagged *from graph*, *custom*, or *AI-suggested*. The user can **remove** skills ("I know this already") or **add** any graph or custom skill. Confirming produces the roadmap.

### 6.3 Learning path (the winding path)
- **The LLM roadmap (`ClaudePlanner::plan_roadmap`):**
  - **Input:** profile, goal, confirmed gaps, the relevant subset of the graph, and the user's daily minutes.
  - **Output:** structured JSON, enforced with a JSON schema through the API's structured outputs. It contains ordered **units** (one per gap skill), each with 3–6 **lessons**. Each lesson has a title, a one-line objective and estimated minutes (5–20). The output also includes:
    - **Skip flags with a reason** that names a known skill, e.g. "You know Python's `for`/iterators; Rust iterators work the same, so skipped."
    - A short rationale for the ordering.
- **Validation** happens before the roadmap is accepted:
  - every unit's skill must be in the confirmed gaps
  - minutes must be within range
  - lesson IDs must be unique
  - no unit may be empty
  - parent skills must come before their children

  A violation either gets repaired, for example by reordering to respect parents, or rejected, which triggers the offline fallback.
- **The offline roadmap:** units are ordered by tree depth (ancestors first) and then by the template's order. Each unit gets three template lessons ("Core concepts", "Hands-on", "Checkpoint") with default minutes by level. Nothing is skipped.
- **On screen:**
  - **The winding path:** done lessons are green, the current lesson glows blue, upcoming lessons are locked, and skipped lessons are purple. Tapping a skipped node shows the AI's reason, and you can choose to "do it anyway".
  - **Unit banners** show the unit's total minutes.
  - **The top bar** shows the streak, XP and level, plus a goal progress bar with "% done · ~Xh left · on track for <date>". The date comes from remaining minutes ÷ daily minutes.

### 6.4 Progress check
- **Lessons:** a lesson is **done** when its quiz is passed (≥ 60% correct) or, for an offline "Checkpoint" lesson, when it's marked done. Finishing a lesson unlocks the next one, awards XP and advances the "What's next" card.
- **When the path changes:** this happens when you edit the goal, add or remove gap skills, or un-skip a lesson. The app re-plans and shows a **plan diff before you apply it**:
  - completed lessons are kept
  - units are added or removed
  - lessons move
  - the total time and ETA change, e.g. "+3h 20m, ETA moves Dec 20 → Dec 23"

  The diff is computed in `core`, deterministically. The LLM adds only an optional one-paragraph explanation.
- **How re-planning works** *(builder's call)*:
  - **Lesson IDs are stable.** Each ID is `<skill_key>/<slug>`, where `<skill_key>` is the graph ID (`g14`) or the custom key (`c-rust`).
  - **A re-plan never regenerates units already in the roadmap.** Units that are done or in progress are frozen. The LLM (or the offline planner) is asked only to plan **new** gap skills and to place them in the order. The existing order is kept, apart from inserting new units so that parents still come before children.
  - **This keeps re-planning fast** (one small call) and lets the diff match lessons by ID.
  - **When a skill is removed,** its completed lessons stay in history and the XP they earned is kept. The unit disappears from the path and from the progress percentage.
  - **"Retry with AI" over an offline roadmap** regenerates only units that have no completed lessons.
- **When you miss days:** on the next launch the app compares the local date with the last active date. A **streak freeze** covers one missed day; you hold up to 2 freezes and earn one per 7-day streak. Beyond that, the streak resets, but no progress is lost. You get a "Welcome back" screen and the ETA is recalculated. The challenge page's "still works after a day you missed" is covered here.

### 6.5 Agent feature: the LLM doing real work
1. **Building the roadmap** (§6.3): ordering, sizing, time estimates, and skips with reasons.
2. **Writing lessons on demand** (`write_lesson`): this runs the first time a lesson is opened, and the result is cached in SQLite so it's instant afterwards. The output is structured JSON:
   - **3–5 cards.** Each has a heading, a short explanation, an optional "you know this from <known skill>" bridge, and an optional code snippet.
   - **3–5 quiz questions.** Each is multiple choice with 3–4 options, one correct answer and a one-line explanation shown after answering.
   - **A resource pick:** the ID of one item from `resources.json` for the unit's skill, never a URL. If no curated resource exists, no link is shown.
3. **Proposing skills for free-text goals** (§6.2).
4. **Explaining the plan diff** (§6.4), optional.

**Failure handling** (the scored part):
- **Every LLM call has:**
  - a timeout (60 s for the roadmap, 30 s for a lesson)
  - SDK-style retries (2, for 429, 5xx and connection errors)
  - a parse-and-validate step

  Any failure, including no key, an HTTP error, a refusal, invalid JSON or a schema violation, falls back:
  - **The roadmap** falls back to the offline roadmap.
  - **A lesson in an offline roadmap** uses its pre-written content from `fallback_lessons.json` (keyed by skill and slot: "Core concepts", "Hands-on" or "Checkpoint"), or the generic Checkpoint if none exists.
  - **A lesson in an AI roadmap** whose writing fails falls back to a **generic Checkpoint** *(builder's call)*. It keeps the lesson's own title and objective from the roadmap and offers the curated resource link, a "mark done" button and **Retry with AI**. Pre-written slot content is never shown under an AI title, because the topics wouldn't match.
- **Latency** *(builder's call)*. Speed matters for the UX as well as for the demo:
  - **While the roadmap is being built,** a progress screen shows staged messages ("Reading your profile… Finding what you can skip… Sizing lessons…").
  - **The next lesson is written in the background** as soon as the current one opens, so opening a lesson is normally instant.
  - **Roadmap effort starts at `medium`.** Raise it to `high` only if quality clearly improves and a plan still arrives within ~30 s.
  - The demo video may be edited, but the app shouldn't depend on edits to look fast.
- **The UI shows the source:** content generated by the AI gets a small "✨ AI" badge. Fallback content shows an "Offline mode, using built-in plan" banner with a **Retry with AI** button.
- **A failure switch for the demo:** a live toggle in Settings ("AI: on / off"), with the env var `QUESTLINE_LLM=off` as its startup default, forces offline mode. The video can show the fallback on purpose without restarting the app.

## 7. Gamification and habit loop

- **XP:**
  - +10 per lesson completed
  - +5 bonus for a perfect quiz
  - +25 for completing a unit
  - +5 the first time you reach the daily goal each day
- **Levels:** thresholds follow a simple curve, e.g. Lv n needs `50·n·(n+1)/2` XP. A level-up modal plays a celebration animation.
- **Daily goal:** the user's daily minutes, shown as a ring that fills toward the goal.
- **Streak:** counts consecutive local days on which at least one lesson was completed, with freezes as in §6.4. New users start with **1 freeze** *(builder's call)*.
- **The ETA counts only lessons that aren't skipped and aren't done.**
- **Feedback:**
  - bouncy, chunky buttons
  - green and red answer feedback with a short explanation
  - a confetti/CSS animation when a unit is completed
  - a "goal reached" end state when the whole path is done
- **Debug controls** (dev settings, used for the demo): "simulate next day" and "simulate missed day", so the streak and re-planning can be shown without waiting real days.

## 8. Data and persistence

- **SQLite tables:**
  - `profile`, `profile_skill`, `goal`
  - `roadmap` (JSON blob plus metadata: source = ai or offline, created_at)
  - `lesson_cache` (lesson_id → lesson JSON, source)
  - `progress` (lesson_id, status, score, completed_at)
  - `xp_event`, `streak_state`
- **Serialization:** domain types implement `serde` and are stored as JSON where nesting is natural (roadmap, lessons).
- **Secrets:** no secrets in the database. `ANTHROPIC_API_KEY` is read from the environment at startup. A missing key means offline mode, with a hint in Settings.

## 9. LLM integration details

- `reqwest` with `rustls`, `serde_json`, `tokio`. We call `POST https://api.anthropic.com/v1/messages` directly. The exact request shapes come from the claude-api skill's `curl/` reference, checked at implementation time.
- **Model:** `claude-opus-5-5`.
  - **Roadmap:** effort `high`.
  - **Lessons:** effort `low` or `medium`, tuned for speed.
- Adaptive thinking (the default).
- **Structured outputs** (`output_config.format` with a JSON schema) for both calls, so responses deserialize straight into Rust types.
- **Server-side refusal fallback** (`fallbacks: "default"` with the matching beta header) is on by default.
- **Check `stop_reason`** before reading content. A `refusal` or `max_tokens` stop reason counts as a failure, which triggers the fallback.
- **Prompts** live in `crates/llm/src/prompts/` as plain text templates.

## 10. Testing

- **`core` unit tests:**
  - gap analysis (including ancestor expansion and level thresholds)
  - offline ordering
  - roadmap validation and repair
  - plan diff
  - XP, levels, streaks and freezes (with an injected clock)
- **`llm` tests:**
  - response parsing and validation against JSON fixtures, both good and malformed
  - `ResilientPlanner` behavior with a mock planner that fails in each way, checking that the fallback triggers and the source is reported
- **No live API calls in tests.** A separate manual smoke command (`cargo run -p questline-llm --example smoke`) can call the real API.
- **No automated UI tests.** The UI is verified by running the app.

## 11. Demo script (target ≈ 2:45)

1. Onboarding: a Python dev, goal "Rust backend developer", 20 min/day. **(profile)**
2. Gap review: remove one skill, add one. **(gap analysis)**
3. The AI builds the winding path. Point out skipped lessons with reasons, unit time estimates and the ETA. **(learning path + agent)**
4. Open a lesson: a Python→Rust bridge card, then a quiz, a correct answer, XP, and the next node unlocking. **(progress + agent)**
5. Change the goal or add a skill: the plan diff appears and is applied. **(progress: path changes)**
6. "Simulate missed day": a streak freeze is used and the welcome-back screen shows. **(habit)**
7. Turn off the LLM (`QUESTLINE_LLM=off`) and re-plan: the offline banner appears and the app keeps working. **(failure handling)**

## 12. Decision log seeds

These are the decisions to record as `D1…` in `.worklog/README.md` when their code lands:

- **D1:** Dioxus desktop for the UI
- **D2:** a pure `core` crate plus a `Planner` trait with the resilient Claude/offline split
- **D3:** raw HTTP to Claude with structured outputs, plus validation
- **D4:** curated resource IDs only, no LLM-made URLs
- **D5:** SQLite for local persistence
- **D6:** supporting custom (non-graph) skills
- **D7:** kind streak/freeze rules

## 13. Left to the builder

- The Dioxus version: the latest stable. Install `dioxus-cli` (`dx`), which isn't installed yet.
- Visual styling details: palette, fonts, exact animations. Follow the approved mockups in `docs/superpowers/specs/mockups/`:
  - `home-layout.html`: option **A, winding path**
  - `lesson-style.html`: option **A, bite-size lesson inside the app**
- **Platforms** *(builder's call)*: macOS is the primary platform, run with `cargo run` or `dx serve`. The README lists the Linux (webkit2gtk) and Windows (WebView2) prerequisites. There are no CI builds or packaged installers. Judges mainly watch the video.
- Exact prompt wording, and effort tuning for lesson speed.
- Which goal templates to include. At least 4, including "Rust backend developer".
- Which skills get curated resources and fallback lessons. At minimum, every skill on the demo path.
- The exact XP and level numbers, within §7's shape.

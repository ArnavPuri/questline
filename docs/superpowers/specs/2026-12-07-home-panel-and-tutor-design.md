# Home panel and tutor: design

*Date: 2026-12-07. Status: approved. Builds on `2026-12-06-questline-design.md`.*

## Intent and why

The five capabilities work, but three things undersell them:

- **Claude stops adapting once the path is built.** A wrong answer gets the same fixed explanation for everyone.
- **The profile never grows.** Finishing the Rust unit doesn't add Rust to the learner's skills, and the profile isn't visible outside onboarding.
- **The home screen hides the best parts.** The path is a 680px column in an 1100px window, and Claude's skips sit thousands of pixels down the page.

Judges score the capabilities shown on video, idiomatic Rust, and the agent feature including its failures. Each part below serves one of those.

## Goals, non-goals, anti-goals

**Goals**
- The profile, today's progress and Claude's planning choices are visible on the home screen without scrolling.
- Finishing a unit visibly raises a skill, and Claude builds on that skill in later lessons.
- A learner who answers wrong can get an explanation written for their mistake and background.

**Non-goals:** streaming the roadmap, AI review lessons, a chat box, a separate profile screen, new dependencies, changes to the crate structure.

**Anti-goals**
- The panel pushing the path or the offline banner out of view.
- A learner stuck waiting for Claude in the middle of a quiz.
- Any AI call without an offline result.

## Constraints

- Submission is due Wed 9 Dec, 09:00 CET. **Features stop Tue 8 Dec in the evening.** The repo, video and logs still have to be done.
- Failing test first for every change in `core` and `llm`. Decisions are logged in the same commit as their first code.

## Approaches

| Approach | Trade-off |
|---|---|
| **A. Claude as tutor:** new explanations plus AI review lessons | Strongest for the agent score. Review lessons change the roadmap and progress rules. |
| **B. Home panel with growing skills** | Makes the profile and progress obvious on video. Mostly UI and pure logic, so low risk. |
| **C. Stream the plan as Claude writes it** | Most impressive on video. Changes every planning call, and a failure halfway needs new rules. |

**Picked: B plus the explanation half of A.** It improves each scored area at low risk.

## Part 1: the home panel

```
┌ Questline ───────────── 🔥 2   ⚡ 35   Lv 1   ⚙ ┐
│ 🎯 Rust backend dev       │ TODAY                │
│ 4% · ~10h left · Jan 9    │ ◔ 10 of 20 min       │
│ ▓░░░░░░░░░░░░░░░░░        │ ·  ·  ·  ·  🔥 🧊 ○  │
│ [Offline banner, if any]  │ T  F  S  S  M  T  W  │
│ ┌ UP NEXT ───── START ┐   ├──────────────────────┤
│ └─────────────────────┘   │ YOUR SKILLS     Edit │
│ Unit 1 · Rust             │ Rust    2 of 6 ▓▓░░  │
│      ✓ Cargo              │ Python  Expert       │
│         ★ Ownership       │ SQL     Intermediate │
│       🔒 Structs          ├──────────────────────┤
│                           │ ✨ CLAUDE'S PLAN     │
│                           │ Core Rust first, …   │
│                           │ Saved you 20 min ›   │
└───────────────────────────┴──────────────────────┘
```

- **Today:** minutes done against the daily goal, and the last 7 days ending today. A day is *active* (a lesson was finished), *frozen* (a freeze covered it), *today* or *empty*.
- **Your skills:** skills being learned come first, with lessons done out of the unit's total, then learned skills, then the rest of the profile with their levels. Six are shown, and "+N more" expands the list. **Edit** opens the profile steps in onboarding. A free-text goal is kept, so it never has to be typed again.
- **Claude's plan:** the rationale moves here from the header. "Saved you N min" expands to the skipped lessons, each with Claude's reason. "Do it anyway" stays on the path node. The card is hidden when there is neither a rationale nor a skip.
- **Layout:** the panel is 300px wide and stays in view while the path scrolls. In windows narrower than 1000px it moves between "Up next" and the path.

**How skills grow**
- Finishing a unit closes that gap, so the skill reaches the level the goal asks for. Prerequisites and skills the learner added reach Beginner. A level is never lowered.
- A unit counts only if at least one of its lessons was done, not if everything was skipped.
- This is **calculated from the roadmap and progress, never written into the saved profile**. Writing it there would make gap analysis treat the skill as known and drop the finished unit from the path at the next re-plan.
- The one exception, added while planning: when a re-plan removes a finished unit, its skill is saved into the profile, because there is no longer a unit to calculate it from.
- Claude receives the grown profile for new plans and lessons, so a Tokio lesson can say "From Rust: …".

**Data:** the active days come from saved completion dates. `GameState` gains a set of frozen days that defaults to empty, so existing saves still load.

## Part 2: "Explain it differently"

```
│ ✗ Runtime panic            ← your answer         │
│ ✓ Compile error: s was moved                     │
│ ┌ ✨ Claude ───────────────────────────────────┐ │
│ │ You expected a crash while running, as in    │ │
│ │ Python. Rust catches this earlier: …         │ │
│ └──────────────────────────────────────────────┘ │
├──────────────────────────────────────────────────┤
│ ✗ Not quite   [✨ Explain it differently] [CONTINUE]
```

- The button appears only after a wrong answer. **Continue** always works, and moving on discards a late reply.
- **Claude receives** the question, all options, the answer picked, the correct one, the lesson's cards and the grown profile. It returns at most 80 words and an optional snippet of up to 8 lines, as structured output. It uses low effort and a 20-second timeout, with the existing retry rules.
- **Validation:** empty text, or text containing a URL, is rejected.
- **When Claude fails or is off:** the app shows the lesson card that best matches the question, chosen by shared words, with the reason and a **Retry with AI** button. Retry is disabled when AI is off or there's no key, as elsewhere.
- Explanations aren't cached, and they don't change the score.

## Where the code goes

| Crate | Change |
|---|---|
| `core` | Grown profile and per-skill progress; the 7-day history; frozen days; currently skipped lessons; the `Explanation` type and best-matching card. All pure. |
| `llm` | `Planner::explain`, its prompt, schema and fixture; the fallback in `ResilientPlanner`. |
| `app` | A `SidePanel` component, the two-column path layout, the explanation in the quiz, and the grown profile in Claude requests. |

## Also in this change

- **Decision log:** D8, skill growth is calculated rather than stored. D9, a tutor call with a local fallback. The log stays under 200 lines.
- **README and demo script.** The script drops the hunt for a purple node and uses the panel instead, and gains one wrong answer with an explanation. It stays under 3 minutes.

## How we'll know it works

- Unit tests for every rule above, including old saves loading, an all-skipped unit, a late reply and each fallback.
- A run through the demo script in the real app: live, with AI off, and with a rejected key, at the default and minimum window sizes.

## Left to the builder

Names, exact colours and spacing (following the existing CSS tokens), and the prompt wording.

**If time runs short,** cut in this order: the expandable skills list, then the 7-day history. The explanation and the skills card stay.

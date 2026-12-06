# Demo script (target ≈ 2:45)

Setup: `export ANTHROPIC_API_KEY=...`, then a fresh database: `QUESTLINE_DB=/tmp/demo.db cargo run -p questline-app`. Warm up once before recording (the first Claude call is the slowest).

1. **Skill profile (0:00–0:25).** Name "Sam". Skills: search "py", add Python, set Expert, 6 years; add SQL, Intermediate, 3; add Docker, Beginner, 1. Goal tab "A stack", pick **Rust backend developer**. Daily time **20 min**. Click **See my skill gaps**.
2. **Gap analysis (0:25–0:45).** Point at the tags (custom, from graph). Remove **Docker** with ✕ ("I know this"). Type "Kubernetes" and pick it from the list. Click **Build my path**.
3. **Learning path + agent (0:45–1:15).** The building screen rotates its messages while Claude plans. On the path: the ✨ rationale, unit time totals, "~Xh left · on track for <date>". Click a purple node to show Claude's skip reason ("You already know … from Python"), and mention **Do it anyway**.
4. **Lesson + progress (1:15–1:50).** Click **Start** on the up-next card. Show the "From Python:" bridge card and a code card, answer the quiz (one right answer shows the green panel). Results: +XP, streak 🔥 1. Back on the path the next node is current and the goal bar moved. Open the next lesson: instant, because it was prefetched.
5. **Path changes (1:50–2:10).** ⚙ Settings → **Edit skill gaps** → add a skill (e.g. "GitHub Actions") → **Update my path**. The plan diff shows "+ Added", the time and ETA change and "completed lessons kept". **Apply**.
6. **Habit (2:10–2:25).** ⚙ Settings → **Simulate missed day**: "🧊 A streak freeze saved your streak". Continue.
7. **Failure handling (2:25–2:45).** ⚙ Settings → switch **AI planning** off → **Edit skill gaps** → add a skill (e.g. "Terraform") → **Update my path**: the diff notes Claude was unavailable, and after Apply the path shows the **Offline mode** banner with the reason, and everything keeps working. Optionally restart with `QUESTLINE_LLM=off` to show a whole offline roadmap with hand-written Rust lessons.

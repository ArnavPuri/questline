# Demo script (target ≈ 2:50)

Setup: `export ANTHROPIC_API_KEY=...`, then a fresh database: `rm -f /tmp/demo.db; QUESTLINE_DB=/tmp/demo.db cargo run -p questline-app`. Keep the window at its default size or larger. Planning the path takes about 30 seconds: cut that wait in the edit, or talk over it.

1. **Skill profile (0:00–0:20).** Name "Sam". Skills: search "py", add Python, set Expert, 6 years; add SQL, Intermediate, 3; add Docker, Beginner, 1. Goal tab "A stack", pick **Rust backend developer**. Daily time **20 min**. Click **See my skill gaps**.
2. **Gap analysis (0:20–0:40).** Point at the tags (custom, from graph). Remove **Serde** with its X ("I know this"). Type "Kubernetes" and pick it from the list. Click **Build my path**.
3. **Learning path + agent (0:40–1:05).** On the path: unit times and "~Xh left · on track for <date>". In the side panel, **Claude's plan** explains the order. Click **Saved you N min** to show which lessons Claude skipped and why.
4. **Lesson + tutor (1:05–1:45).** Click **Start**. Show a "From Python:" card and a code card. Answer the first question **wrong** and click **Explain it differently**: Claude explains your mistake using what you already know. Answer the rest right. Results: the badge, XP and a 1-day streak.
5. **Progress (1:45–1:55).** Back on the path: the next lesson is unlocked, Rust moves up under **Your skills**, and today shows a flame.
6. **Path changes (1:55–2:15).** Settings → **Edit skill gaps** → add a skill (e.g. "GitHub Actions") → **Update my path**. The plan diff shows "+ Added", the time and ETA change and that finished lessons are kept. **Apply**.
7. **Habit (2:15–2:25).** Settings → **Simulate missed day**: "A streak freeze saved your 1-day streak". Continue: the missed day shows a snowflake in the side panel.
8. **Failure handling (2:25–2:50).** Settings → switch **AI planning** off → **Edit skill gaps** → add "Terraform" → **Update my path** → **Apply**: the diff and the **Offline mode** banner say why, and everything keeps working. If there is time, open a lesson, answer wrong and click **Explain it differently**: the matching lesson card appears instead.

If Claude skips nothing on a take, "Saved you" doesn't appear: rebuild the path, or set SQL to Advanced.

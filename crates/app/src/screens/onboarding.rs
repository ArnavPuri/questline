//! Onboarding: name, known skills, goal and daily minutes (skill profile).

use dioxus::prelude::*;
use questline_core::{
    Gap, GapOrigin, Goal, GoalKind, KnownSkill, Level, Profile, RequiredSkill, SkillRef, Source,
    analyze, builtin_templates, free_form,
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

#[component]
pub fn Onboarding() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let existing = app.profile.peek().clone();
    let editing = existing.is_some();

    let mut step = use_signal(|| if editing { 2 } else { 0 });
    let mut name = use_signal(|| {
        existing
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default()
    });
    let mut known = use_signal(|| {
        existing
            .as_ref()
            .map(|p| p.known.clone())
            .unwrap_or_default()
    });
    let mut query = use_signal(String::new);
    let mut kind = use_signal(|| GoalKind::Stack);
    let mut choice = use_signal(|| {
        existing
            .as_ref()
            .and_then(|p| p.goal.as_ref())
            .and_then(|g| g.template_id.clone())
            .map(GoalChoice::Template)
    });
    let mut custom_text = use_signal(String::new);
    let mut daily = use_signal(|| existing.as_ref().map_or(20, |p| p.daily_minutes));
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<String>);

    let catalog = app.catalog.clone();
    let templates = use_hook(|| builtin_templates(&app.catalog));

    let can_continue = match step() {
        0 => !name().trim().is_empty(),
        1 => true,
        2 => match choice() {
            Some(GoalChoice::Template(_)) => true,
            Some(GoalChoice::Custom) => custom_text().trim().len() >= 3,
            None => false,
        },
        _ => true,
    };

    let finish = {
        let app = app.clone();
        let templates = templates.clone();
        move || {
            let app = app.clone();
            let templates = templates.clone();
            spawn(async move {
                busy.set(true);
                let (goal, ai_suggested) = match choice() {
                    Some(GoalChoice::Template(id)) => {
                        let t = templates.iter().find(|t| t.id == id).cloned();
                        (t.map(|t| t.to_goal()), false)
                    }
                    Some(GoalChoice::Custom) => {
                        let text = custom_text().trim().to_string();
                        let planned = app.planner.suggest_skills(&text).await;
                        if let Some(e) = &planned.error {
                            let mut last_error = app.last_error;
                            last_error.set(Some(e.clone()));
                        }
                        if planned.value.is_empty() {
                            note.set(Some(
                                "We couldn't match that goal to skills. Add them on the next screen.".into(),
                            ));
                        }
                        let required = planned
                            .value
                            .into_iter()
                            .map(|skill| RequiredSkill {
                                skill,
                                min_level: Level::Intermediate,
                            })
                            .collect();
                        let title: String = text.chars().take(80).collect();
                        let goal = Goal {
                            kind: kind(),
                            title,
                            template_id: None,
                            required,
                        };
                        (Some(goal), planned.source == Source::Ai)
                    }
                    None => (None, false),
                };
                let Some(goal) = goal else {
                    busy.set(false);
                    return;
                };
                let profile = Profile {
                    name: name().trim().to_string(),
                    known: known(),
                    goal: Some(goal.clone()),
                    daily_minutes: daily(),
                };
                let mut gaps: Vec<Gap> = analyze(&app.catalog, &profile, &goal)
                    .into_iter()
                    .map(|mut g| {
                        if ai_suggested && g.origin == GapOrigin::Goal {
                            g.origin = GapOrigin::AiSuggested;
                        }
                        g
                    })
                    .collect();
                // Skills the learner added by hand stay on the path.
                for added in app
                    .gaps
                    .peek()
                    .iter()
                    .filter(|g| g.origin == GapOrigin::UserAdded)
                {
                    if !gaps.iter().any(|g| g.skill == added.skill) {
                        gaps.push(added.clone());
                    }
                }
                let gaps = order_after_ancestors(&app.catalog, gaps);
                let mut p = app.profile;
                p.set(Some(profile));
                let mut gs = app.gaps;
                gs.set(gaps);
                app.persist();
                busy.set(false);
                nav.push(Route::GapReview {});
            });
        }
    };

    let results: Vec<SkillRef> = {
        let q = query();
        let taken: Vec<SkillRef> = known().iter().map(|k| k.skill.clone()).collect();
        catalog
            .search(&q)
            .into_iter()
            .filter(|r| !taken.contains(r))
            .take(8)
            .collect()
    };
    let typed = query().trim().to_string();
    let typed_is_new = !typed.is_empty() && catalog.resolve_name(&typed).is_none();

    let mut add_skill = move |skill: SkillRef| {
        if !known.peek().iter().any(|k| k.skill == skill) {
            known.write().push(KnownSkill {
                skill,
                level: Level::Intermediate,
                years: 1.0,
            });
        }
        query.set(String::new());
    };

    rsx! {
        div { class: "screen onboarding",
            div { class: "steps",
                for (i, label) in STEPS.iter().enumerate() {
                    div { key: "{i}", class: if i < step() { "step done" } else if i == step() { "step current" } else { "step" },
                        span { class: "dot", if i < step() { "✓" } else { "{i + 1}" } }
                        span { class: "label", "{label}" }
                    }
                }
            }

            div { class: "card wide",
                match step() {
                    0 => rsx! {
                        h1 { "Welcome to Questline 👋" }
                        p { class: "muted", "Tell us what you know and where you want to go. Claude turns it into a path of bite-size lessons you can finish in a few minutes a day." }
                        label { class: "field-label", "What should we call you?" }
                        input { class: "input big", placeholder: "Your name", autofocus: true, value: "{name}",
                            oninput: move |e| name.set(e.value()) }
                    },
                    1 => rsx! {
                        h1 { "What do you already know?" }
                        p { class: "muted", "Add languages, frameworks and tools you've used. Your path skips what you know and builds on it." }
                        div { class: "search",
                            input { class: "input", placeholder: "Search skills, e.g. Python, SQL, Docker", value: "{query}",
                                oninput: move |e| query.set(e.value()),
                                onkeydown: move |e: KeyboardEvent| {
                                    if e.key() == Key::Enter {
                                        let q = query.peek().trim().to_string();
                                        if !q.is_empty() {
                                            add_skill(free_form(&app.catalog, &q));
                                        }
                                    }
                                }
                            }
                            if !typed.is_empty() {
                                div { class: "results",
                                    for r in results {
                                        button { key: "{catalog.key(&r)}", class: "result",
                                            onclick: { let r = r.clone(); move |_| add_skill(r.clone()) },
                                            "{catalog.name(&r).unwrap_or_default()}"
                                        }
                                    }
                                    if typed_is_new {
                                        button { class: "result custom",
                                            onclick: { let t = typed.clone(); move |_| add_skill(SkillRef::FreeForm(t.clone())) },
                                            "＋ Add \"{typed}\" as a custom skill"
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "skill-rows",
                            if known().is_empty() {
                                p { class: "muted small", "No skills yet. It's fine to start from zero." }
                            }
                            for (i, k) in known().into_iter().enumerate() {
                                div { key: "{catalog.key(&k.skill)}", class: "skill-row",
                                    span { class: "chip", "{catalog.name(&k.skill).unwrap_or_default()}" }
                                    select { class: "select",
                                        onchange: move |e| {
                                            if let Some(l) = Level::ALL.iter().find(|l| l.label() == e.value()) {
                                                known.write()[i].level = *l;
                                            }
                                        },
                                        for l in Level::ALL {
                                            option { value: l.label(), selected: l == k.level, "{l.label()}" }
                                        }
                                    }
                                    input { class: "input years", r#type: "number", min: "0", max: "40", step: "0.5",
                                        value: "{k.years}",
                                        oninput: move |e| {
                                            if let Ok(y) = e.value().parse::<f32>() {
                                                known.write()[i].years = y.clamp(0.0, 40.0);
                                            }
                                        }
                                    }
                                    span { class: "muted small", "years" }
                                    button { class: "icon-btn", title: "Remove", onclick: move |_| { known.write().remove(i); }, "✕" }
                                }
                            }
                        }
                    },
                    2 => rsx! {
                        h1 { "Where do you want to go?" }
                        div { class: "tabs",
                            for k in [GoalKind::Role, GoalKind::Stack, GoalKind::Project] {
                                button { key: "{kind_label(k)}", class: if kind() == k { "tab active" } else { "tab" },
                                    onclick: move |_| kind.set(k), "{kind_label(k)}" }
                            }
                        }
                        div { class: "template-grid",
                            for t in templates.iter().filter(|t| t.kind == kind()).cloned() {
                                button { key: "{t.id}",
                                    class: if choice() == Some(GoalChoice::Template(t.id.clone())) { "template selected" } else { "template" },
                                    onclick: { let id = t.id.clone(); move |_| choice.set(Some(GoalChoice::Template(id.clone()))) },
                                    div { class: "template-title", "{t.title}" }
                                    div { class: "muted small",
                                        {t.required.iter().filter_map(|r| catalog.name(&r.skill)).collect::<Vec<_>>().join(" · ")}
                                    }
                                }
                            }
                            button { class: if choice() == Some(GoalChoice::Custom) { "template selected" } else { "template" },
                                onclick: move |_| choice.set(Some(GoalChoice::Custom)),
                                div { class: "template-title", "✨ Describe your own" }
                                div { class: "muted small", "Claude maps it to skills" }
                            }
                        }
                        if choice() == Some(GoalChoice::Custom) {
                            textarea { class: "input textarea", rows: "3",
                                placeholder: "e.g. Build a realtime chat backend in Elixir, or ship a RAG app on AWS",
                                value: "{custom_text}", oninput: move |e| custom_text.set(e.value()) }
                        }
                    },
                    _ => rsx! {
                        h1 { "How much time per day?" }
                        p { class: "muted", "Short daily sessions build the habit. You can change this later." }
                        div { class: "daily-grid",
                            for (mins, label) in DAILY_CHOICES {
                                button { key: "{mins}", class: if daily() == mins { "daily selected" } else { "daily" },
                                    onclick: move |_| daily.set(mins),
                                    div { class: "daily-mins", "{mins} min" }
                                    div { class: "muted small", "{label}" }
                                }
                            }
                        }
                    },
                }

                if let Some(n) = note() {
                    p { class: "note", "{n}" }
                }

                div { class: "actions",
                    if step() > 0 {
                        button { class: "btn ghost", disabled: busy(), onclick: move |_| step -= 1, "Back" }
                    } else {
                        span {}
                    }
                    if step() < 3 {
                        button { class: "btn primary", disabled: !can_continue, onclick: move |_| step += 1, "Continue" }
                    } else {
                        button { class: "btn primary", disabled: busy() || !can_continue,
                            onclick: { let finish = finish.clone(); move |_| finish() },
                            if busy() { span { class: "spinner small" } " Finding your skills…" } else { "See my skill gaps" }
                        }
                    }
                }
            }
        }
    }
}

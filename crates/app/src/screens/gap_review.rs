//! Gap review: the skills between the learner and their goal (gap analysis).

use dioxus::prelude::*;
use questline_core::gap::order_after_ancestors;
use questline_core::{Gap, GapOrigin, SkillRef, free_form};

use crate::routes::Route;
use crate::state::use_app;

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

#[component]
pub fn GapReview() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let mut gaps = use_signal(|| app.gaps.peek().clone());
    let mut query = use_signal(String::new);
    let catalog = app.catalog.clone();

    let goal_title = app
        .profile
        .read()
        .as_ref()
        .and_then(|p| p.goal.as_ref())
        .map(|g| g.title.clone())
        .unwrap_or_else(|| "your goal".into());
    let has_roadmap = app.roadmap.read().is_some();

    let add = {
        let catalog = catalog.clone();
        move |skill: SkillRef| {
            if !gaps.peek().iter().any(|g| g.skill == skill) {
                let mut next = gaps.peek().clone();
                next.push(Gap {
                    skill,
                    origin: GapOrigin::UserAdded,
                });
                gaps.set(order_after_ancestors(&catalog, next));
            }
            query.set(String::new());
        }
    };

    let typed = query().trim().to_string();
    let results: Vec<SkillRef> = catalog
        .search(&typed)
        .into_iter()
        .filter(|r| !gaps.read().iter().any(|g| &g.skill == r))
        .take(8)
        .collect();
    let typed_is_new = !typed.is_empty() && catalog.resolve_name(&typed).is_none();
    let count = gaps.read().len();

    let confirm = {
        let app = app.clone();
        move |_| {
            let mut stored = app.gaps;
            stored.set(gaps());
            app.persist();
            nav.push(Route::Building {});
        }
    };

    rsx! {
        div { class: "screen",
            div { class: "card wide",
                h1 { "Your skill gaps" }
                p { class: "muted",
                    "To reach "
                    b { "{goal_title}" }
                    if count == 0 {
                        ", you already have everything you need."
                    } else {
                        ", you have {count} skills to learn. Remove any you already know."
                    }
                }
                div { class: "gap-list",
                    for (i, g) in gaps().into_iter().enumerate() {
                        div { key: "{catalog.key(&g.skill)}", class: "gap-chip",
                            span { class: "gap-index", "{i + 1}" }
                            span { class: "gap-name", "{catalog.name(&g.skill).unwrap_or_default()}" }
                            span { class: "tag {tag(&g).1}", "{tag(&g).0}" }
                            button { class: "icon-btn", title: "I know this",
                                onclick: move |_| { gaps.write().remove(i); },
                                "✕"
                            }
                        }
                    }
                    if count == 0 {
                        div { class: "empty-gaps", "🏁 Nothing to learn for this goal. Build your path to celebrate, or add a skill below." }
                    }
                }
                div { class: "search",
                    input { class: "input", placeholder: "Add a skill you want on the path", value: "{query}",
                        oninput: move |e| query.set(e.value()),
                        onkeydown: {
                            let catalog = catalog.clone();
                            let mut add = add.clone();
                            move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    let q = query.peek().trim().to_string();
                                    if !q.is_empty() {
                                        add(free_form(&catalog, &q));
                                    }
                                }
                            }
                        }
                    }
                    if !typed.is_empty() {
                        div { class: "results",
                            for r in results {
                                button { key: "{catalog.key(&r)}", class: "result",
                                    onclick: { let r = r.clone(); let mut add = add.clone(); move |_| add(r.clone()) },
                                    "{catalog.name(&r).unwrap_or_default()}"
                                }
                            }
                            if typed_is_new {
                                button { class: "result custom",
                                    onclick: { let t = typed.clone(); let mut add = add.clone(); move |_| add(SkillRef::FreeForm(t.clone())) },
                                    "＋ Add \"{typed}\" as a custom skill"
                                }
                            }
                        }
                    }
                }
                div { class: "actions",
                    button { class: "btn ghost", onclick: move |_| { nav.push(Route::Onboarding {}); }, "Edit profile" }
                    button { class: "btn primary big", onclick: confirm,
                        if has_roadmap { "Update my path" } else { "Build my path" }
                    }
                }
            }
        }
    }
}

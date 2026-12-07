//! Gap review: the skills between the learner and their goal (gap analysis).

use dioxus::prelude::*;
use questline_core::gap::order_after_ancestors;
use questline_core::{Gap, GapOrigin, SkillRef, free_form};

use questline_core::Roadmap;

use crate::components::{Glyph, Icon, PlanDiffModal};
use crate::routes::Route;
use crate::state::{Draft, rebuild_roadmap, use_app};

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
fn empty_gaps_message(goal_mapped: bool) -> &'static str {
    if goal_mapped {
        "Nothing to learn for this goal. Build your path to celebrate, or add a skill below."
    } else {
        "We couldn't map your goal to skills. Add the skills you want to learn below."
    }
}

#[component]
pub fn GapReview() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let editing = app.editing();
    let mut gaps = use_signal(|| editing.gaps.clone());
    let mut query = use_signal(String::new);
    let mut pending = use_signal(|| None::<Pending>);
    let mut computing = use_signal(|| false);
    let catalog = app.catalog.clone();

    let goal_title = editing
        .profile
        .goal
        .as_ref()
        .map(|g| g.title.clone())
        .unwrap_or_else(|| "your goal".into());
    let has_roadmap = app.roadmap.read().is_some();
    let goal_mapped = editing
        .profile
        .goal
        .as_ref()
        .is_some_and(|g| !g.required.is_empty());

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
            let before = app.roadmap.peek().clone();
            let Some(before) = before else {
                let mut stored = app.gaps;
                stored.set(gaps());
                app.persist();
                nav.push(Route::Building {});
                return;
            };
            let app = app.clone();
            spawn(async move {
                computing.set(true);
                let planned_for = gaps();
                let planned = rebuild_roadmap(app.clone(), planned_for.clone()).await;
                computing.set(false);
                pending.set(Some(Pending {
                    before,
                    after: planned.value,
                    gaps: planned_for,
                    error: planned.error.map(|e| {
                        format!("Claude was unavailable ({e}), so new units use the built-in plan.")
                    }),
                }));
            });
        }
    };

    let apply = {
        let app = app.clone();
        move |_| {
            let Some(p) = pending() else { return };
            for unit in p
                .before
                .units
                .iter()
                .filter(|u| !p.after.units.iter().any(|a| a.skill == u.skill))
            {
                if let Err(e) = app
                    .store
                    .clear_lesson_cache_for_skill(&app.catalog.key(&unit.skill))
                {
                    eprintln!("questline: couldn't clear lesson cache: {e}");
                }
            }
            app.apply(p.after, p.gaps, p.error);
            pending.set(None);
            nav.push(Route::Path {});
        }
    };

    rsx! {
        div { class: "screen",
            div { class: "card wide",
                h1 { "Your skill gaps" }
                p { class: "muted",
                    "To reach "
                    b { "{goal_title}" }
                    if count == 0 && goal_mapped {
                        ", you already have everything you need."
                    } else if count == 0 {
                        ", add the skills you want to learn."
                    } else {
                        ", you have {count} skills to learn. Remove any you already know."
                    }
                }
                if let Some(e) = editing.error.as_ref() {
                    p { class: "note", "Claude was unavailable ({e}), so your goal was matched to skills by name." }
                }
                div { class: "gap-list",
                    for (i, g) in gaps().into_iter().enumerate() {
                        div { key: "{catalog.key(&g.skill)}", class: "gap-chip",
                            span { class: "gap-index", "{i + 1}" }
                            span { class: "gap-name", "{catalog.name(&g.skill).unwrap_or_default()}" }
                            span { class: "tag {tag(&g).1}", "{tag(&g).0}" }
                            button { class: "icon-btn", title: "I know this",
                                onclick: move |_| { gaps.write().remove(i); },
                                Icon { glyph: Glyph::Cross }
                            }
                        }
                    }
                    if count == 0 {
                        div { class: "empty-gaps", "{empty_gaps_message(goal_mapped)}" }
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
                                    Icon { glyph: Glyph::Plus } " Add \"{typed}\" as a custom skill"
                                }
                            }
                        }
                    }
                }
                div { class: "actions",
                    div {
                        if has_roadmap {
                            button { class: "btn ghost", onclick: move |_| { nav.push(Route::Path {}); }, "Back to path" }
                        }
                        button { class: "btn ghost", onclick: {
                            let app = app.clone();
                            move |_| {
                                app.propose(Draft { gaps: gaps(), ..app.editing() });
                                nav.push(Route::Onboarding { start: 1 });
                            }
                        }, "Edit profile" }
                    }
                    button { class: "btn primary big", disabled: computing(), onclick: confirm,
                        if computing() { span { class: "spinner small" } " Planning changes…" }
                        else if has_roadmap { "Update my path" } else { "Build my path" }
                    }
                }
            }
        }
        if let Some(p) = pending() {
            PlanDiffModal { before: p.before, after: p.after, note: p.error,
                on_apply: apply, on_cancel: move |_| pending.set(None) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmapped_goal_is_not_reported_as_complete() {
        assert_ne!(empty_gaps_message(false), empty_gaps_message(true));
        assert!(empty_gaps_message(false).contains("couldn't"));
    }
}

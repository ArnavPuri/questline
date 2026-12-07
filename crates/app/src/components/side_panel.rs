//! The home screen's side panel: today, the learner's skills and what
//! Claude decided about the plan.

use dioxus::prelude::*;
use questline_core::{DayMark, LessonPlan, SkillStatus, last_week, skill_rows};

use crate::components::{Glyph, Icon, fmt_minutes};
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

fn day_mark(mark: DayMark) -> (&'static str, Option<Glyph>, &'static str) {
    match mark {
        DayMark::Active => ("day active", Some(Glyph::Flame), "lesson done"),
        DayMark::Frozen => (
            "day frozen",
            Some(Glyph::Freeze),
            "covered by a streak freeze",
        ),
        DayMark::Today => ("day today", None, "today, no lesson yet"),
        DayMark::Empty => ("day", None, "no lesson"),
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
    let week = last_week(today, &app.progress.read(), &game);
    rsx! {
        section { class: "panel-card",
            div { class: "panel-head",
                h3 { "Today" }
                span { class: "muted small", if minutes >= daily { Icon { glyph: Glyph::Check } " {minutes} min, goal reached" } else { "{minutes} of {daily} min" } }
            }
            div { class: "progress thin", div { class: "progress-fill", style: "width: {percent}%" } }
            div { class: "week",
                for (date, mark) in week {
                    div { key: "{date}", class: "week-day", title: "{date.format(\"%a %b %-d\")}: {day_mark(mark).2}",
                        span { class: day_mark(mark).0,
                            if let Some(glyph) = day_mark(mark).1 { Icon { glyph } }
                        }
                        span { class: "week-letter", {date.format("%a").to_string().chars().take(1).collect::<String>()} }
                    }
                }
            }
        }
    }
}

#[component]
fn Skills() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let mut expanded = use_signal(|| false);
    let rows = match (app.profile.read().as_ref(), app.roadmap.read().as_ref()) {
        (Some(p), Some(r)) => skill_rows(p, r, &app.progress.read()),
        _ => Vec::new(),
    };
    let hidden = rows.len().saturating_sub(SKILLS_SHOWN);
    let shown = if expanded() { rows.len() } else { SKILLS_SHOWN };
    rsx! {
        section { class: "panel-card",
            div { class: "panel-head",
                h3 { "Your skills" }
                button { class: "link-btn small", onclick: move |_| { nav.push(Route::Onboarding { start: 1 }); }, "Edit" }
            }
            if rows.is_empty() {
                p { class: "muted small", "Finish your first unit to add a skill." }
            }
            for row in rows.into_iter().take(shown) {
                div { key: "{app.catalog.key(&row.skill)}", class: "skill-line",
                    span { class: "skill-name", {app.catalog.name(&row.skill).unwrap_or_default()} }
                    match row.status {
                        SkillStatus::Learning { done, total } => rsx! {
                            span { class: "muted small", "{done} of {total}" }
                            div { class: "progress thin skill-bar",
                                div { class: "progress-fill", style: "width: {done * 100 / total.max(1)}%" }
                            }
                        },
                        SkillStatus::Learned => rsx! {
                            span { class: "tag user", Icon { glyph: Glyph::Check } " {row.level.map_or(\"Learned\", |l| l.label())}" }
                        },
                        SkillStatus::Known => rsx! {
                            span { class: "muted small", {row.level.map_or("", |l| l.label())} }
                        },
                    }
                }
            }
            if hidden > 0 {
                button { class: "link-btn small", onclick: move |_| expanded.toggle(),
                    if expanded() { "Show fewer" } else { "+{hidden} more" }
                }
            }
        }
    }
}

#[component]
fn ClaudesPlan() -> Element {
    let app = use_app();
    let mut open = use_signal(|| false);
    let roadmap = app.roadmap.read();
    let Some(roadmap) = roadmap.as_ref() else {
        return rsx! {};
    };
    let progress = app.progress.read();
    let skipped: Vec<&LessonPlan> = progress.skipped(roadmap).collect();
    if roadmap.rationale.is_none() && skipped.is_empty() {
        return rsx! {};
    }
    let saved: u32 = skipped.iter().map(|l| l.minutes).sum();
    let lessons = if skipped.len() == 1 {
        "lesson"
    } else {
        "lessons"
    };
    rsx! {
        section { class: "panel-card claude",
            h3 { Icon { glyph: Glyph::Sparkle } " Claude's plan" }
            if !skipped.is_empty() {
                button { class: "saved", aria_expanded: open(), onclick: move |_| open.toggle(),
                    b { "Saved you {fmt_minutes(saved)}" }
                    span { class: "small", "{skipped.len()} {lessons} you can skip " if open() { "▾" } else { "▸" } }
                }
            }
            if open() {
                ul { class: "skips",
                    for l in skipped {
                        li { key: "{l.id}",
                            b { "{l.title}" }
                            div { class: "small", {l.skip_reason.as_deref().unwrap_or_default()} }
                        }
                    }
                }
            }
            if let Some(r) = roadmap.rationale.as_ref() {
                p { class: "small", "{r}" }
            }
        }
    }
}

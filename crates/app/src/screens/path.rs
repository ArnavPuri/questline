//! The winding path: the whole roadmap as a trail of lessons (learning path
//! and progress check).

use std::time::Duration;

use dioxus::prelude::*;
use questline_core::{LessonId, LessonStatus, Source};

use crate::components::{Badge, Glyph, Icon, Medal, SidePanel, TopBar, fmt_minutes};
use crate::routes::Route;
use crate::state::{lesson_position, prefetch_lesson, rebuild_from, use_app};

/// Horizontal offset of the i-th node along the trail.
fn offset_px(i: usize) -> f32 {
    (i as f32 * 0.9).sin() * 90.0
}

/// Height of the sticky top bar.
const TOP_BAR_PX: f64 = 56.0;

/// Whether an element is fully visible below the top bar. The path only scrolls
/// to the current lesson when it isn't, so a new path opens on its goal and
/// side panel. (Dioxus 0.7.10 ignores `ScrollLogicalPosition`.)
async fn in_view(e: &MountedEvent) -> bool {
    let window = dioxus::desktop::window();
    let height = window
        .inner_size()
        .to_logical::<f64>(window.scale_factor())
        .height;
    match e.data().get_client_rect().await {
        Ok(rect) => rect.min_y() >= TOP_BAR_PX && rect.max_y() <= height,
        Err(_) => true,
    }
}

#[component]
pub fn Path() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let mut open_skip = use_signal(|| None::<LessonId>);
    let mut shaking = use_signal(|| None::<LessonId>);
    let mut retrying = use_signal(|| false);
    // Coming back here without applying an edit cancels it.
    use_hook(|| app.discard_draft());

    let Some(roadmap) = app.roadmap.read().clone() else {
        nav.replace(Route::Home {});
        return rsx! {};
    };
    let progress = app.progress.read().clone();
    let profile = app.profile.read().clone().unwrap_or_default();
    let goal_title = profile
        .goal
        .as_ref()
        .map(|g| g.title.clone())
        .unwrap_or_default();
    let today = app.today();
    let percent = progress.percent(&roadmap);
    let remaining = progress.remaining_minutes(&roadmap);
    let eta = progress.eta(&roadmap, profile.daily_minutes, today);
    let current = progress.current(&roadmap);
    let current_pos = current
        .as_ref()
        .and_then(|id| lesson_position(&roadmap, id));
    let last_error = app.last_error.read().clone();
    // An empty roadmap is a finished goal, never "offline".
    let offline =
        !roadmap.units.is_empty() && (roadmap.has_offline_units() || last_error.is_some());
    let can_retry = app.planner.has_key() && app.planner.ai_enabled();
    let retry_hint = if !app.planner.has_key() {
        "Set ANTHROPIC_API_KEY and restart to use Claude"
    } else if !app.planner.ai_enabled() {
        "Turn AI on in Settings first"
    } else {
        "Ask Claude to plan the units you haven't started"
    };

    // Prefetch the current lesson so opening it is instant.
    use_hook({
        let app = app.clone();
        move || {
            if let Some((u, l)) = current_pos {
                prefetch_lesson(&app, u, l, None);
            }
        }
    });

    let retry = {
        let app = app.clone();
        move |_| {
            let app = app.clone();
            spawn(async move {
                let Some(roadmap) = app.roadmap.peek().clone() else {
                    return;
                };
                let progress = app.progress.peek().clone();
                // Re-plan only offline units nobody has started; Claude's units
                // and anything with progress stay exactly as they are.
                let (replanned, kept): (Vec<_>, Vec<_>) =
                    roadmap.units.into_iter().partition(|u| {
                        u.is_offline()
                            && !u.lessons.iter().any(|l| progress.done.contains_key(&l.id))
                    });
                let mut last_error = app.last_error;
                if replanned.is_empty() {
                    last_error.set(None);
                    return;
                }
                retrying.set(true);
                let existing = (!kept.is_empty()).then(|| questline_core::Roadmap {
                    units: kept,
                    rationale: roadmap.rationale.clone(),
                    source: roadmap.source,
                });
                let gaps = app.gaps.peek().clone();
                let mut planned = rebuild_from(app.clone(), existing, gaps).await;
                if planned.error.is_none() {
                    if planned.value.rationale.is_none() {
                        planned.value.rationale = roadmap.rationale;
                    }
                    planned.value.source = Source::Ai;
                    for unit in &replanned {
                        let key = app.catalog.key(&unit.skill);
                        if let Err(e) = app.store.clear_lesson_cache_for_skill(&key) {
                            eprintln!("questline: couldn't clear lesson cache: {e}");
                        }
                    }
                    let mut r = app.roadmap;
                    r.set(Some(planned.value));
                }
                last_error.set(planned.error);
                app.persist();
                retrying.set(false);
            });
        }
    };

    let mut global = 0usize;
    rsx! {
        TopBar {}
        div { class: "path-screen",
            div { class: "path-head",
            div { class: "goal-header",
                div { class: "goal-title", Icon { glyph: Glyph::Target } " {goal_title}" }
                div { class: "goal-meta",
                    "{percent}% · ~{fmt_minutes(remaining)} left · on track for {eta.format(\"%b %-d\")}"
                }
                div { class: "progress", div { class: "progress-fill", style: "width: {percent}%" } }
            }

            if offline {
                div { class: "offline-banner",
                    div {
                        b { "Offline mode, using built-in plan" }
                        if let Some(e) = last_error.as_ref() {
                            div { class: "small", "{e}" }
                        }
                    }
                    button { class: "btn blue", disabled: !can_retry || retrying(), title: retry_hint,
                        onclick: retry,
                        if retrying() { span { class: "spinner small" } " Asking Claude…" } else { "Retry with AI" }
                    }
                }
            }

            if roadmap.units.is_empty() {
                div { class: "goal-reached",
                    Badge { medal: Medal::Goal }
                    h1 { "Goal reached!" }
                    p { class: "muted", "You have every skill for {goal_title}. Total: {app.game.read().xp} XP." }
                    button { class: "btn primary", onclick: move |_| { nav.push(Route::Settings {}); }, "Set a new goal" }
                }
            } else {
                match current_pos {
                    Some((u, l)) => {
                        let lesson = &roadmap.units[u].lessons[l];
                        rsx! {
                            div { class: "up-next",
                                div {
                                    div { class: "muted small", "UP NEXT · {roadmap.units[u].title}" }
                                    div { class: "up-next-title", "{lesson.title} · {lesson.minutes} min" }
                                }
                                button { class: "btn primary", onclick: move |_| { nav.push(Route::Lesson { unit: u, lesson: l }); }, "Start" }
                            }
                        }
                    }
                    None => rsx! {
                        div { class: "up-next done", div { class: "up-next-title", Icon { glyph: Glyph::Flag } " All caught up! Every lesson is done." } }
                    },
                }
            }
            }
            SidePanel {}
            if !roadmap.units.is_empty() {
                div { class: "trail-path",
                    for (u, unit) in roadmap.units.iter().enumerate() {
                        div { key: "unit-{u}", class: "unit-banner",
                            span { "Unit {u + 1} · {unit.title}" }
                            span { class: "unit-mins",
                                {
                                    let mins: u32 = unit.lessons.iter()
                                        .filter(|l| progress.status(&roadmap, &l.id) != LessonStatus::Skipped)
                                        .map(|l| l.minutes).sum();
                                    format!("{mins} min")
                                }
                            }
                        }
                        for (l, lesson) in unit.lessons.iter().enumerate() {
                            {
                                let i = global;
                                global += 1;
                                let status = progress.status(&roadmap, &lesson.id);
                                let id = lesson.id.clone();
                                let (class, glyph) = match status {
                                    LessonStatus::Done => ("node done", Glyph::Check),
                                    LessonStatus::Current => ("node current", Glyph::Star),
                                    LessonStatus::Skipped => ("node skipped", Glyph::Skip),
                                    LessonStatus::Locked => ("node locked", Glyph::Lock),
                                };
                                let shake = if shaking() == Some(id.clone()) { " shake" } else { "" };
                                let side = if offset_px(i) > 0.0 { "label left" } else { "label right" };
                                let reason = lesson.skip_reason.clone().unwrap_or_default();
                                let title = lesson.title.clone();
                                let minutes = lesson.minutes;
                                let is_open = open_skip() == Some(id.clone());
                                let app2 = app.clone();
                                rsx! {
                                    div { key: "{id}", class: "node-row", style: "transform: translateX({offset_px(i)}px)",
                                        if status == LessonStatus::Current {
                                            div { class: "start-bubble", "START" }
                                        }
                                        button { class: "{class}{shake}", title: "{title}",
                                            onmounted: move |e| async move {
                                                if status == LessonStatus::Current && !offline && !in_view(&e).await {
                                                    let _ = e.data().scroll_to(ScrollBehavior::Smooth).await;
                                                }
                                            },
                                            onclick: {
                                                let id = id.clone();
                                                move |_| match status {
                                                    LessonStatus::Done | LessonStatus::Current => {
                                                        nav.push(Route::Lesson { unit: u, lesson: l });
                                                    }
                                                    LessonStatus::Skipped => {
                                                        let next = if open_skip.peek().as_ref() == Some(&id) { None } else { Some(id.clone()) };
                                                        open_skip.set(next);
                                                    }
                                                    LessonStatus::Locked => {
                                                        shaking.set(Some(id.clone()));
                                                        spawn(async move {
                                                            tokio::time::sleep(Duration::from_millis(500)).await;
                                                            shaking.set(None);
                                                        });
                                                    }
                                                }
                                            },
                                            Icon { glyph }
                                        }
                                        div { class: "{side}",
                                            div { class: "node-title", "{title}" }
                                            div { class: "muted small",
                                                if status == LessonStatus::Skipped { "skipped · {minutes} min" } else { "{minutes} min" }
                                            }
                                        }
                                        if is_open {
                                            div { class: "skip-pop",
                                                div { class: "skip-pop-title", "Skipped: you already know this" }
                                                p { "{reason}" }
                                                button { class: "btn purple",
                                                    onclick: {
                                                        let id = id.clone();
                                                        move |_| {
                                                            let mut progress = app2.progress;
                                                            progress.write().unskip(id.clone());
                                                            open_skip.set(None);
                                                            app2.persist();
                                                        }
                                                    },
                                                    "Do it anyway"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "finish-flag", Icon { glyph: Glyph::Flag } }
                }
            }
        }
    }
}

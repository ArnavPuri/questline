//! A lesson: teaching cards, then a quiz, then rewards.

use dioxus::prelude::*;
use questline_core::{LessonContent, LessonKind, LessonStatus, PASS_PCT, Source, resource};
use questline_llm::{ExplainRequest, Planned};

use crate::components::{
    Badge, Celebrate, CelebrateKind, ExplainSlot, ExplanationCard, Glyph, Icon, InlineCode, Medal,
    TopBar,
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
            let this = r.units.get(unit)?.lessons.get(lesson)?.id.clone();
            r.lessons()
                .map(|(_, _, l)| l)
                .skip_while(|l| lesson_position(r, &l.id) != Some((unit, lesson)))
                .skip(1)
                .find(|l| {
                    matches!(
                        progress.status(r, &l.id),
                        LessonStatus::Current | LessonStatus::Locked
                    )
                })
                .and_then(|l| lesson_position(r, &l.id))
                .map(|next| (next, this))
        })
    };
    if let Some(((u, l), this)) = next {
        prefetch_lesson(app, u, l, Some(&this));
    }
}

#[component]
pub fn Lesson(unit: usize, lesson: usize) -> Element {
    let app = use_app();
    let nav = use_navigator();
    let mut content = use_signal(|| None::<Planned<LessonContent>>);
    let mut page = use_signal(|| 0usize);
    let mut picked = use_signal(|| None::<usize>);
    let mut checked = use_signal(|| false);
    let mut correct = use_signal(|| 0usize);
    let mut outcome = use_signal(|| None::<Outcome>);
    let mut celebrate = use_signal(|| None::<CelebrateKind>);
    let mut reload = use_signal(|| 0u32);
    let mut explained = use_signal(ExplainSlot::default);

    // Load (or reload after "Retry with AI"), and prefetch the next lesson.
    use_effect({
        let app = app.clone();
        move || {
            let _ = reload();
            let app = app.clone();
            spawn(async move {
                content.set(None);
                let loaded = load_lesson(app.clone(), unit, lesson).await;
                if loaded.is_none() {
                    nav.replace(Route::Path {});
                    return;
                }
                content.set(loaded);
                prefetch_next(&app, unit, lesson);
            });
        }
    });

    let plan = app.roadmap.read().as_ref().and_then(|r| {
        r.units
            .get(unit)
            .and_then(|u| Some((u.skill.clone(), u.lessons.get(lesson)?.clone())))
    });
    let Some((skill, plan)) = plan else {
        return rsx! { TopBar {} div { class: "screen center", p { "This lesson isn't on your path any more." } } };
    };

    let Some(planned) = content() else {
        return rsx! {
            TopBar {}
            div { class: "screen center lesson-loading",
                div { class: "mascot sparkle", Icon { glyph: Glyph::Sparkle } }
                h2 { "Writing your lesson…" }
                p { class: "muted", "{plan.title}" }
            }
        };
    };
    let c = planned.value.clone();
    let cards = c.cards.len();
    let total = cards + c.quiz.len();
    let res = c.resource_id.as_deref().and_then(resource);

    let finish = {
        let app = app.clone();
        let plan = plan.clone();
        let quiz_len = c.quiz.len();
        move |score: u8| {
            let today = app.today();
            let first_time = !app.progress.peek().done.contains_key(&plan.id);
            let mut progress = app.progress;
            let passed = progress.write().complete(plan.id.clone(), score, today);
            if !passed {
                outcome.set(Some(Outcome::Failed { score }));
                return;
            }
            let (mut xp, mut streak, mut daily_goal_hit) = (0, app.game.peek().streak, false);
            if first_time {
                let roadmap =
                    app.roadmap
                        .peek()
                        .clone()
                        .unwrap_or_else(|| questline_core::Roadmap {
                            units: vec![],
                            rationale: None,
                            source: Source::Offline,
                        });
                let p = app.progress.peek().clone();
                let unit_complete = p.unit_complete(&roadmap, unit);
                let perfect = quiz_len > 0 && score == 100;
                let mut game = app.game;
                let reward = game.write().record_lesson(
                    today,
                    plan.minutes,
                    perfect,
                    unit_complete,
                    app.daily_minutes(),
                );
                (xp, streak, daily_goal_hit) =
                    (reward.xp_gained, reward.streak, reward.daily_goal_hit);
                if let Err(e) = app.store.log_xp(today, &format!("lesson {}", plan.id), xp) {
                    eprintln!("questline: couldn't log XP: {e}");
                }
                let next = if p.current(&roadmap).is_none() {
                    Some(CelebrateKind::GoalReached)
                } else if unit_complete {
                    Some(CelebrateKind::UnitComplete {
                        title: roadmap.units[unit].title.clone(),
                    })
                } else {
                    reward.new_level.map(CelebrateKind::LevelUp)
                };
                celebrate.set(next);
            }
            app.persist();
            outcome.set(Some(Outcome::Passed {
                score,
                xp,
                streak,
                daily_goal_hit,
                first_time,
            }));
        }
    };

    let header = rsx! {
        div { class: "lesson-header",
            button { class: "icon-btn close", title: "Back to path", onclick: move |_| { nav.push(Route::Path {}); }, Icon { glyph: Glyph::Cross } }
            div { class: "progress lesson-progress",
                div { class: "progress-fill", style: "width: {(page().min(total) * 100) / total.max(1)}%" }
            }
            span { class: if planned.source == Source::Ai { "badge ai" } else { "badge offline" },
                if planned.source == Source::Ai { Icon { glyph: Glyph::Sparkle } " AI" } else { "Offline" }
            }
        }
    };

    let error_banner = if planned.error.is_some() && plan.kind == LessonKind::Ai {
        rsx! {
            div { class: "offline-banner",
                div {
                    b { "AI couldn't write this lesson. Showing a checkpoint." }
                    div { class: "small", "{planned.error.clone().unwrap_or_default()}" }
                }
                button { class: "btn blue", disabled: !app.planner.ai_enabled() || !app.planner.has_key(),
                    onclick: move |_| reload += 1, "Retry with AI" }
            }
        }
    } else {
        rsx! {}
    };

    let deeper = res.map(|r| {
        let url = r.url.clone();
        rsx! {
            button { class: "go-deeper", title: "{r.url}",
                onclick: move |_| {
                    if let Err(e) = open::that(&url) {
                        eprintln!("questline: couldn't open browser: {e}");
                    }
                },
                Icon { glyph: Glyph::Book } " Go deeper: {r.title} " Icon { glyph: Glyph::External }
            }
        }
    });

    // Results screen.
    if let Some(o) = outcome() {
        return rsx! {
            TopBar {}
            div { class: "screen center",
                match o {
                    Outcome::Passed { score, xp, streak, daily_goal_hit, first_time } => rsx! {
                        div { class: "card narrow lesson-results",
                            Badge { medal: Medal::Passed }
                            h1 { "Lesson complete!" }
                            if first_time {
                                div { class: "xp-gain", "+{xp} XP" }
                                div { class: "streak-flame", Icon { glyph: Glyph::Flame } " {streak}-day streak" }
                                if daily_goal_hit { div { class: "daily-hit", "Daily goal reached! +5 XP included" } }
                            } else {
                                p { class: "muted", "Nice review. XP is earned the first time you finish a lesson." }
                            }
                            if c.quiz.is_empty() { p { class: "muted", "Checkpoint done." } } else { p { class: "muted", "Quiz score: {score}%" } }
                            button { class: "btn primary big full", onclick: move |_| { nav.push(Route::Path {}); }, "Continue" }
                        }
                    },
                    Outcome::Failed { score } => rsx! {
                        div { class: "card narrow lesson-results",
                            Badge { medal: Medal::Retry }
                            h1 { "Almost!" }
                            p { class: "muted", "{score}%. You need {PASS_PCT}% to pass. Have another go: no hearts lost." }
                            div { class: "actions",
                                button { class: "btn ghost", onclick: move |_| { nav.push(Route::Path {}); }, "Back to path" }
                                button { class: "btn primary", onclick: move |_| {
                                    explained.write().clear(); outcome.set(None); correct.set(0); picked.set(None); checked.set(false); page.set(cards);
                                }, "Try again" }
                            }
                        }
                    },
                }
            }
            if let Some(kind) = celebrate() {
                Celebrate { kind, on_close: move |_| celebrate.set(None) }
            }
        };
    }

    let p = page();
    let body = if p < cards {
        let card = c.cards[p].clone();
        let last_card_of_checkpoint = c.quiz.is_empty() && p + 1 == cards;
        let mut finish = finish.clone();
        rsx! {
            div { class: "lesson-card",
                if p == 0 { div { class: "lesson-title muted small", "{plan.title} · {plan.minutes} min" } }
                h1 { "{card.heading}" }
                if let Some(bridge) = card.bridge.as_ref() {
                    div { class: "bridge", InlineCode { text: bridge.clone() } }
                }
                p { class: "card-body", InlineCode { text: card.body.clone() } }
                if let Some(code) = card.code.as_ref() {
                    pre { class: "code", code { "{code}" } }
                }
                if last_card_of_checkpoint { {deeper.clone()} }
            }
            div { class: "lesson-footer",
                if last_card_of_checkpoint {
                    button { class: "btn primary big", onclick: move |_| finish(100), "Mark done" }
                } else {
                    button { class: "btn primary big", onclick: move |_| page += 1, "Continue" }
                }
            }
        }
    } else {
        let qi = p - cards;
        let q = c.quiz[qi].clone();
        let is_right = picked() == Some(q.correct);
        let can_retry = app.planner.ai_enabled() && app.planner.has_key();
        let explain = {
            let app = app.clone();
            let skill = skill.clone();
            let lesson_title = plan.title.clone();
            let cards = c.cards.clone();
            let question = q.clone();
            move || {
                let Some(picked) = picked() else { return };
                let req = ExplainRequest {
                    profile: app.grown_profile(),
                    skill: skill.clone(),
                    lesson_title: lesson_title.clone(),
                    cards: cards.clone(),
                    question: question.clone(),
                    picked,
                };
                let planner = app.planner.clone();
                let token = explained.write().begin();
                spawn(async move {
                    let answer = planner.explain(req).await;
                    explained.write().finish(token, answer);
                });
            }
        };
        let quiz_len = c.quiz.len();
        let mut finish = finish.clone();
        rsx! {
            div { class: "lesson-card",
                div { class: "muted small", "QUESTION {qi + 1} OF {quiz_len}" }
                h2 { class: "question", InlineCode { text: q.prompt.clone() } }
                div { class: "options",
                    for (i, opt) in q.options.iter().enumerate() {
                        button { key: "{i}",
                            class: {
                                let mut cls = String::from("option");
                                if picked() == Some(i) { cls.push_str(" picked"); }
                                if checked() && i == q.correct { cls.push_str(" right"); }
                                if checked() && picked() == Some(i) && i != q.correct { cls.push_str(" wrong"); }
                                cls
                            },
                            disabled: checked(),
                            onclick: move |_| picked.set(Some(i)),
                            InlineCode { text: opt.clone() }
                        }
                    }
                }
                if let Some(answer) = explained.read().result() {
                    ExplanationCard { answer: answer.clone(), asking: explained.read().is_asking(), can_retry,
                        on_retry: { let mut explain = explain.clone(); move |()| explain() } }
                }
            }
            if checked() {
                div { class: if is_right { "feedback right" } else { "feedback wrong" },
                    div {
                        b {
                            if is_right { Icon { glyph: Glyph::Check } " Correct!" } else { Icon { glyph: Glyph::Cross } " Not quite" }
                        }
                        p { InlineCode { text: q.explanation.clone() } }
                        if !is_right && explained.read().result().is_none() {
                            button { class: "btn purple explain-btn", disabled: explained.read().is_asking(), onclick: { let mut explain = explain.clone(); move |_| explain() },
                                if explained.read().is_asking() { span { class: "spinner small" } " Asking Claude…" } else { Icon { glyph: Glyph::Sparkle } " Explain it differently" }
                            }
                        }
                        if qi + 1 == quiz_len { {deeper.clone()} }
                    }
                    button { class: if is_right { "btn primary big" } else { "btn danger big" },
                        onclick: move |_| {
                            explained.write().clear();
                            checked.set(false);
                            picked.set(None);
                            if qi + 1 == quiz_len {
                                let score = u8::try_from(correct() * 100 / quiz_len.max(1)).unwrap_or(100);
                                finish(score);
                            } else {
                                page += 1;
                            }
                        },
                        "Continue"
                    }
                }
            } else {
                div { class: "lesson-footer",
                    button { class: "btn primary big", disabled: picked().is_none(),
                        onclick: move |_| {
                            if picked() == Some(q.correct) { correct += 1; }
                            checked.set(true);
                        },
                        "Check"
                    }
                }
            }
        }
    };

    rsx! {
        TopBar {}
        div { class: "lesson-screen",
            {header}
            {error_banner}
            {body}
        }
    }
}

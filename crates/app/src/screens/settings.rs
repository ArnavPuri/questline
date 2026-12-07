//! Settings: AI on/off, daily time, goal editing and demo controls.

use dioxus::prelude::*;
use questline_core::DayCheck;

use crate::components::TopBar;
use crate::routes::Route;
use crate::state::use_app;

#[component]
pub fn Settings() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let mut confirm_reset = use_signal(|| false);
    let mut toast = use_signal(|| None::<String>);
    let settings = app.settings.read().clone();
    let has_key = app.planner.has_key();
    let daily = app.daily_minutes();
    let today = app.today();

    let toggle_ai = {
        let app = app.clone();
        move |_| {
            let on = !app.settings.peek().ai_enabled;
            app.planner.set_ai_enabled(on);
            let mut s = app.settings;
            s.write().ai_enabled = on;
            app.persist();
        }
    };

    let set_daily = {
        let app = app.clone();
        move |mins: u32| {
            let mut p = app.profile;
            if let Some(profile) = p.write().as_mut() {
                profile.daily_minutes = mins;
            }
            app.persist();
        }
    };

    let simulate = {
        let app = app.clone();
        move |days: i64| {
            let mut s = app.settings;
            s.write().day_offset += days;
            match app.run_day_check() {
                DayCheck::FreezeUsed { .. } | DayCheck::StreakLost { .. } => {
                    nav.push(Route::WelcomeBack {});
                }
                _ => toast.set(Some(format!(
                    "It's now {}",
                    app.today().format("%a %b %-d")
                ))),
            }
        }
    };

    let reset = {
        let app = app.clone();
        move |_| {
            app.reset_all();
            confirm_reset.set(false);
            nav.replace(Route::Home {});
        }
    };

    rsx! {
        TopBar {}
        div { class: "screen",
            div { class: "card wide settings",
                h1 { "Settings" }

                section { class: "setting",
                    div {
                        div { class: "setting-title", "AI planning with Claude" }
                        div { class: "muted small",
                            if has_key { "API key: found" } else { "API key: not found (set ANTHROPIC_API_KEY and restart)" }
                        }
                        div { class: "muted small", "When off, or when Claude fails, Questline uses its built-in planner and lessons." }
                    }
                    button { class: if settings.ai_enabled { "toggle on" } else { "toggle" }, onclick: toggle_ai,
                        disabled: app.forced_off_saved.is_some(),
                        title: if app.forced_off_saved.is_some() { "Off because QUESTLINE_LLM=off is set" } else { "" },
                        span { class: "knob" }
                    }
                }

                section { class: "setting",
                    div {
                        div { class: "setting-title", "Daily goal" }
                        div { class: "muted small", "Used for the daily ring and your finish date." }
                    }
                    div { class: "segmented",
                        for mins in [10u32, 20, 30] {
                            button { key: "{mins}", class: if daily == mins { "seg active" } else { "seg" },
                                onclick: { let set_daily = set_daily.clone(); move |_| set_daily(mins) },
                                "{mins} min"
                            }
                        }
                    }
                }

                section { class: "setting",
                    div {
                        div { class: "setting-title", "Goal and skills" }
                        div { class: "muted small", "Add or remove skills on your path, or change your goal. You'll see what changes before anything is applied, and finished lessons are kept." }
                    }
                    div { class: "dev-buttons",
                        button { class: "btn", onclick: move |_| { nav.push(Route::GapReview {}); }, "Edit skill gaps" }
                        button { class: "btn", onclick: move |_| { nav.push(Route::Onboarding { start: 2 }); }, "Change goal" }
                    }
                }

                h2 { class: "dev-title", "Developer" }
                p { class: "muted small", "Today is {today.format(\"%a %b %-d\")} (offset {settings.day_offset} days)." }
                div { class: "dev-buttons",
                    button { class: "btn", onclick: { let mut simulate = simulate.clone(); move |_| simulate(1) }, "Simulate next day" }
                    button { class: "btn", onclick: { let mut simulate = simulate.clone(); move |_| simulate(2) }, "Simulate missed day" }
                    if confirm_reset() {
                        button { class: "btn danger", onclick: reset, "Really delete everything?" }
                        button { class: "btn ghost", onclick: move |_| confirm_reset.set(false), "Cancel" }
                    } else {
                        button { class: "btn", onclick: move |_| confirm_reset.set(true), "Reset all data" }
                    }
                }
                div { class: "actions",
                    span {}
                    button { class: "btn primary", onclick: move |_| { nav.push(Route::Path {}); }, "Back to path" }
                }
            }
        }
        if let Some(t) = toast() {
            div { class: "toast", onclick: move |_| toast.set(None), "{t}" }
        }
    }
}

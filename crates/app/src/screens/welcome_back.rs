//! Welcome back after missed days: kind, never shaming.

use dioxus::prelude::*;
use questline_core::DayCheck;

use crate::routes::Route;
use crate::state::use_app;

#[component]
pub fn WelcomeBack() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let check = app.day_check.read().unwrap_or(DayCheck::SameDay);
    let game = app.game.read().clone();
    let eta = app
        .roadmap
        .read()
        .as_ref()
        .map(|r| app.progress.read().eta(r, app.daily_minutes(), app.today()));

    let (emoji, title, text) = match check {
        DayCheck::FreezeUsed { missed } => (
            "🧊",
            format!("A streak freeze saved your {}-day streak", game.streak),
            format!(
                "You missed {missed} day{}. {} freeze{} left. Do a lesson today to keep it going.",
                if missed == 1 { "" } else { "s" },
                game.freezes,
                if game.freezes == 1 { "" } else { "s" }
            ),
        ),
        DayCheck::StreakLost { .. } => (
            "👋",
            "Welcome back!".to_string(),
            "Your progress is safe: every lesson and all your XP are still here. Let's start a new streak.".to_string(),
        ),
        _ => ("🙌", "Good to see you".to_string(), "Ready for today's lesson?".to_string()),
    };

    rsx! {
        div { class: "screen center",
            div { class: "card narrow welcome",
                div { class: "welcome-emoji", "{emoji}" }
                h1 { "{title}" }
                p { class: "muted", "{text}" }
                if let Some(eta) = eta {
                    p { class: "eta", "At your daily pace you'll finish around {eta.format(\"%b %-d\")}." }
                }
                button { class: "btn primary big full", onclick: move |_| { nav.replace(Route::Path {}); }, "Continue" }
            }
        }
    }
}

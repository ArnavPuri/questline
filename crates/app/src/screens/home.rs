//! The entry route: sends the learner where they belong.

use dioxus::prelude::*;

use questline_core::DayCheck;

use crate::routes::Route;
use crate::state::use_app;

#[component]
pub fn Home() -> Element {
    let app = use_app();
    let nav = use_navigator();
    use_effect(move || {
        let target = if app.profile.peek().is_none() {
            Route::Onboarding { start: 0 }
        } else if app.roadmap.peek().is_none() {
            Route::GapReview {}
        } else {
            match app.run_day_check() {
                DayCheck::FreezeUsed { .. } | DayCheck::StreakLost { .. } => Route::WelcomeBack {},
                _ => Route::Path {},
            }
        };
        nav.replace(target);
    });
    rsx! { div { class: "screen center", div { class: "spinner" } } }
}

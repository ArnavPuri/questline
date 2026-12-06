//! One module per screen.

mod building;
mod gap_review;
mod home;
mod onboarding;

pub use building::Building;
pub use gap_review::GapReview;
pub use home::Home;
pub use onboarding::Onboarding;

use dioxus::prelude::*;

#[component]
pub fn Path() -> Element {
    rsx! { div { class: "screen", h1 { "Path" } } }
}

#[component]
pub fn Lesson(unit: usize, lesson: usize) -> Element {
    rsx! { div { class: "screen", h1 { "Lesson {unit}/{lesson}" } } }
}

#[component]
pub fn Settings() -> Element {
    rsx! { div { class: "screen", h1 { "Settings" } } }
}

#[component]
pub fn WelcomeBack() -> Element {
    rsx! { div { class: "screen", h1 { "Welcome back" } } }
}

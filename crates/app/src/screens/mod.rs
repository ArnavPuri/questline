//! One module per screen.

mod building;
mod gap_review;
mod home;
mod onboarding;
mod path;

pub use building::Building;
pub use gap_review::GapReview;
pub use home::Home;
pub use onboarding::Onboarding;
pub use path::Path;

use dioxus::prelude::*;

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

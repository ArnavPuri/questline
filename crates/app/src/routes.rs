//! Screens and their URLs.

use dioxus::prelude::*;

use crate::screens::{Building, GapReview, Home, Lesson, Onboarding, Path, Settings, WelcomeBack};

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[route("/")]
    Home {},
    /// `start` is the first step shown: 0 for a new learner, 1 skills, 2 goal.
    #[route("/onboarding/:start")]
    Onboarding { start: usize },
    #[route("/gaps")]
    GapReview {},
    #[route("/building")]
    Building {},
    #[route("/path")]
    Path {},
    #[route("/lesson/:unit/:lesson")]
    Lesson { unit: usize, lesson: usize },
    #[route("/settings")]
    Settings {},
    #[route("/welcome-back")]
    WelcomeBack {},
}

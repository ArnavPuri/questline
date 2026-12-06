//! Questline: a gamified learning path for developers, planned by Claude.

// Store and state helpers are used by screens added in later tasks.
#![allow(dead_code)]

mod components;
mod routes;
mod screens;
mod state;
mod store;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;

use crate::routes::Route;
use crate::state::{AppState, use_app};

const MAIN_CSS: &str = include_str!("../assets/main.css");

fn main() {
    let window = WindowBuilder::new()
        .with_title("Questline")
        .with_inner_size(LogicalSize::new(1100.0, 800.0))
        .with_min_inner_size(LogicalSize::new(720.0, 560.0));
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_custom_head(format!("<style>{MAIN_CSS}</style>"));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}

#[component]
fn App() -> Element {
    let app = use_context_provider(AppState::boot);
    let corrupt = app.corrupt;
    let save_error = app.save_error;
    rsx! {
        if let Some(message) = corrupt() {
            StartOver { message }
        } else {
            Router::<Route> {}
        }
        if let Some(message) = save_error() {
            div { class: "toast error", onclick: move |_| { let mut s = save_error; s.set(None) }, "{message}" }
        }
    }
}

/// Shown when saved data can't be read, instead of crashing.
#[component]
fn StartOver(message: String) -> Element {
    let app = use_app();
    rsx! {
        div { class: "screen center",
            div { class: "card narrow",
                h1 { "Saved data couldn't be read" }
                p { class: "muted", "{message}" }
                button { class: "btn primary big", onclick: move |_| app.reset_all(), "Start over" }
            }
        }
    }
}

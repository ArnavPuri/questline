//! Building: Claude plans the roadmap while staged messages keep it lively.

use std::time::Duration;

use dioxus::prelude::*;

use crate::components::{Glyph, Icon};
use crate::routes::Route;
use crate::state::{rebuild_roadmap, use_app};

const STAGES: [&str; 4] = [
    "Reading your profile…",
    "Finding what you can skip…",
    "Ordering units…",
    "Sizing lessons…",
];

#[component]
pub fn Building() -> Element {
    let app = use_app();
    let nav = use_navigator();
    let mut stage = use_signal(|| 0usize);
    let ai_on = app.planner.ai_enabled() && app.planner.has_key();

    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(2500)).await;
            stage.set((stage() + 1) % STAGES.len());
        }
    });

    use_hook(|| {
        let app = app.clone();
        spawn(async move {
            let gaps = app.gaps.peek().clone();
            let planned = rebuild_roadmap(app.clone(), gaps).await;
            let mut roadmap = app.roadmap;
            roadmap.set(Some(planned.value));
            let mut last_error = app.last_error;
            last_error.set(planned.error);
            app.persist();
            nav.replace(Route::Path {});
        })
    });

    rsx! {
        div { class: "screen center building",
            div { class: "mascot", Icon { glyph: Glyph::Compass } }
            div { class: "trail",
                for i in 0..5 {
                    span { key: "{i}", class: "trail-dot", style: "animation-delay: {i * 180}ms" }
                }
            }
            h2 { "{STAGES[stage()]}" }
            p { class: "muted",
                if ai_on { "Claude is planning a path around what you already know." } else { "Building your path with the built-in planner." }
            }
        }
    }
}

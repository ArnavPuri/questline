//! Full-screen celebration for big moments.

use dioxus::prelude::*;

use crate::components::{Badge, Medal};

#[derive(Clone, Debug, PartialEq)]
pub enum CelebrateKind {
    UnitComplete { title: String },
    LevelUp(u32),
    GoalReached,
}

#[component]
pub fn Celebrate(kind: CelebrateKind, on_close: EventHandler<()>) -> Element {
    let (medal, title, text) = match &kind {
        CelebrateKind::UnitComplete { title } => (
            Medal::Unit,
            "Unit complete!".to_string(),
            format!("You finished {title}. +25 XP"),
        ),
        CelebrateKind::LevelUp(level) => (
            Medal::Level,
            format!("Level {level}!"),
            "You levelled up. Keep the streak going.".to_string(),
        ),
        CelebrateKind::GoalReached => (
            Medal::Goal,
            "Goal reached!".to_string(),
            "Every lesson on your path is done. Amazing work.".to_string(),
        ),
    };
    const COLORS: [&str; 5] = ["#22c55e", "#3b82f6", "#a855f7", "#facc15", "#f97316"];
    rsx! {
        div { class: "celebrate", onclick: move |_| on_close.call(()),
            for i in 0..36usize {
                span { key: "{i}", class: "confetti",
                    style: "left: {(i * 37) % 100}%; background: {COLORS[i % 5]}; animation-delay: {(i * 53) % 900}ms; animation-duration: {1400 + (i * 71) % 900}ms;" }
            }
            div { class: "celebrate-card", onclick: move |e| e.stop_propagation(),
                Badge { medal }
                h1 { "{title}" }
                p { class: "muted", "{text}" }
                button { class: "btn primary big", onclick: move |_| on_close.call(()), "Continue" }
            }
        }
    }
}

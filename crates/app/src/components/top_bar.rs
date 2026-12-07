//! Streak, XP, level and today's goal, always in view.

use dioxus::prelude::*;
use questline_core::{level_floor, level_for};

use crate::components::{Glyph, Icon};
use crate::routes::Route;
use crate::state::use_app;

/// SVG ring circumference for r = 15.
const RING: f32 = 94.25;

#[component]
pub fn TopBar() -> Element {
    let app = use_app();
    let game = app.game.read().clone();
    let today = app.today();
    let daily = app.daily_minutes().max(1);
    let level = level_for(game.xp);
    let (floor, next) = (level_floor(level), level_floor(level + 1));
    let level_pct = (game.xp - floor) * 100 / (next - floor).max(1);
    let minutes_today = game.minutes_done(today);
    let ring_pct = (minutes_today as f32 / daily as f32).min(1.0);
    let dash = format!("{:.2} {RING}", ring_pct * RING);
    let goal_done = ring_pct >= 1.0;
    let streak_class = if game.last_active == Some(today) {
        "stat streak lit"
    } else {
        "stat streak"
    };

    rsx! {
        div { class: "top-bar",
            Link { to: Route::Path {}, class: "brand", "Questline" }
            div { class: streak_class, title: "{game.freezes} streak freeze(s) ready",
                Icon { glyph: Glyph::Flame }
                "{game.streak}-day streak"
                if game.freezes > 0 { span { class: "freeze", Icon { glyph: Glyph::Freeze } "{game.freezes}" } }
            }
            div { class: "stat xp", Icon { glyph: Glyph::Bolt } "{game.xp} XP" }
            div { class: "stat level", title: "{next - game.xp} XP to level {level + 1}",
                "Lv {level}"
                div { class: "level-bar", div { class: "level-fill", style: "width: {level_pct}%" } }
            }
            div { class: "stat goal-ring", title: "{minutes_today} of {daily} minutes today",
                svg { width: "36", height: "36", view_box: "0 0 36 36",
                    circle { cx: "18", cy: "18", r: "15", fill: "none", stroke: "#374151", stroke_width: "4" }
                    circle { cx: "18", cy: "18", r: "15", fill: "none",
                        stroke: if goal_done { "#facc15" } else { "#22c55e" }, stroke_width: "4",
                        stroke_linecap: if minutes_today == 0 { "butt" } else { "round" }, stroke_dasharray: "{dash}", transform: "rotate(-90 18 18)" }
                }
                span { class: "ring-label", if goal_done { Icon { glyph: Glyph::Check } } else { "{minutes_today}" } }
            }
            Link { to: Route::Settings {}, class: "stat settings", title: "Settings", Icon { glyph: Glyph::Gear } }
        }
    }
}

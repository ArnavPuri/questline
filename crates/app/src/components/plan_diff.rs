//! What a re-plan changes, shown before the learner accepts it.

use dioxus::prelude::*;
use questline_core::{Roadmap, diff};

use crate::components::{Glyph, Icon, fmt_minutes};
use crate::state::use_app;

fn signed(delta: i64) -> String {
    let sign = if delta < 0 { "−" } else { "+" };
    format!(
        "{sign}{}",
        fmt_minutes(u32::try_from(delta.unsigned_abs()).unwrap_or(u32::MAX))
    )
}

#[component]
pub fn PlanDiffModal(
    before: Roadmap,
    after: Roadmap,
    note: Option<String>,
    on_apply: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let app = use_app();
    let d = diff(
        &app.catalog,
        &before,
        &after,
        &app.progress.read(),
        app.daily_minutes(),
        app.today(),
    );
    let delta = i64::from(d.minutes_after) - i64::from(d.minutes_before);
    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal",
                h2 { "Your path will change" }
                if d.is_empty() {
                    p { class: "muted", "No changes to your path." }
                } else {
                    ul { class: "diff-lines",
                        for name in d.added_units.iter() {
                            li { key: "a-{name}", class: "added", "+ Added: {name}" }
                        }
                        for name in d.removed_units.iter() {
                            li { key: "r-{name}", class: "removed", "− Removed: {name}" }
                        }
                        for name in d.moved_units.iter() {
                            li { key: "m-{name}", class: "moved", "↕ Moved: {name}" }
                        }
                        li { class: "kept",
                            Icon { glyph: Glyph::Check }
                            if d.kept_done == 1 { " 1 completed lesson kept" } else { " {d.kept_done} completed lessons kept" }
                         }
                    }
                    div { class: "diff-time",
                        div { "Time: {fmt_minutes(d.minutes_before)} → {fmt_minutes(d.minutes_after)} ({signed(delta)})" }
                        div { "ETA: {d.eta_before.format(\"%b %-d\")} → {d.eta_after.format(\"%b %-d\")}" }
                    }
                }
                if let Some(n) = note {
                    p { class: "note", "{n}" }
                }
                div { class: "actions",
                    button { class: "btn ghost", onclick: move |_| on_cancel.call(()), "Cancel" }
                    button { class: "btn primary", onclick: move |_| on_apply.call(()), "Apply" }
                }
            }
        }
    }
}

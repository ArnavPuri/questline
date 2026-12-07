//! Pieces shared by several screens.

mod celebrate;
mod explain;
mod icon;
mod inline_code;
mod plan_diff;
mod side_panel;
mod top_bar;

pub use celebrate::{Celebrate, CelebrateKind};
pub use explain::{ExplainSlot, ExplanationCard};
pub use icon::{Badge, Glyph, Icon, Medal};
pub use inline_code::InlineCode;
pub use plan_diff::PlanDiffModal;
pub use side_panel::SidePanel;
pub use top_bar::TopBar;

/// "45m", "2h 05m".
pub fn fmt_minutes(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}

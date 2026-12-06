//! Pieces shared by several screens.

mod celebrate;
mod top_bar;

pub use celebrate::{Celebrate, CelebrateKind};
pub use top_bar::TopBar;

/// "45m", "2h 05m".
pub fn fmt_minutes(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}

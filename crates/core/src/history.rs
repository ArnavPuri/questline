//! The last seven days, for the habit strip on the home screen.

use chrono::{Days, NaiveDate};

use crate::game::GameState;
use crate::progress::Progress;

/// What happened on a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayMark {
    /// At least one lesson was finished.
    Active,
    /// Missed, but a streak freeze covered it.
    Frozen,
    /// Today, with no lesson finished yet.
    Today,
    Empty,
}

/// The seven days ending today, oldest first.
pub fn last_week(
    today: NaiveDate,
    progress: &Progress,
    game: &GameState,
) -> [(NaiveDate, DayMark); 7] {
    std::array::from_fn(|i| {
        let ago = Days::new(6 - i as u64);
        let date = today.checked_sub_days(ago).unwrap_or(today);
        let mark = if progress.done.values().any(|c| c.on == date) {
            DayMark::Active
        } else if date == today {
            DayMark::Today
        } else if game.frozen.contains(&date) {
            DayMark::Frozen
        } else {
            DayMark::Empty
        };
        (date, mark)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roadmap::LessonId;
    use crate::test_support::day;

    fn marks(today: u32, progress: &Progress, game: &GameState) -> Vec<DayMark> {
        last_week(day(today), progress, game)
            .iter()
            .map(|d| d.1)
            .collect()
    }

    #[test]
    fn week_shows_active_frozen_today_and_empty_days() {
        use DayMark::*;
        let mut p = Progress::default();
        p.complete(LessonId("c-rust/a".into()), 100, day(10));
        let mut g = GameState::new();
        g.record_lesson(day(10), 10, false, false, 20);
        g.on_app_open(day(12));
        assert_eq!(
            marks(12, &p, &g),
            [Empty, Empty, Empty, Empty, Active, Frozen, Today]
        );
        p.complete(LessonId("c-rust/b".into()), 100, day(12));
        assert_eq!(marks(12, &p, &g)[6], Active);
    }

    #[test]
    fn week_is_the_seven_days_ending_today_oldest_first() {
        let week = last_week(day(12), &Progress::default(), &GameState::new());
        let days: Vec<_> = week.iter().map(|d| d.0).collect();
        assert_eq!(days, (6..=12).map(day).collect::<Vec<_>>());
    }
}

//! XP, levels, streaks and freezes.
//!
//! The rules are deliberately kind: there are no hearts, a freeze covers a
//! missed day automatically, and losing a streak never touches progress.

use std::collections::BTreeSet;

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};

pub const LESSON_XP: u32 = 10;
pub const PERFECT_BONUS: u32 = 5;
pub const UNIT_XP: u32 = 25;
pub const DAILY_GOAL_XP: u32 = 5;
pub const START_FREEZES: u8 = 1;
pub const MAX_FREEZES: u8 = 2;
/// A freeze is earned at every multiple of this streak length.
pub const FREEZE_EVERY: u32 = 7;

/// The XP at which `level` starts: `50·(n−1)·n/2`.
pub fn level_floor(level: u32) -> u32 {
    let n = level.max(1);
    50 * (n - 1) * n / 2
}

/// The level reached with `xp`.
pub fn level_for(xp: u32) -> u32 {
    let mut level = 1;
    while level_floor(level + 1) <= xp {
        level += 1;
    }
    level
}

/// Streak and XP state, saved between runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    pub xp: u32,
    pub streak: u32,
    pub freezes: u8,
    pub last_active: Option<NaiveDate>,
    pub minutes_today: u32,
    pub minutes_on: Option<NaiveDate>,
    pub goal_hit_on: Option<NaiveDate>,
    /// Missed days a freeze covered. Absent in older saves.
    #[serde(default)]
    pub frozen: BTreeSet<NaiveDate>,
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

/// What happened to the streak since the last visit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayCheck {
    FirstRun,
    SameDay,
    Continued,
    FreezeUsed { missed: u32 },
    StreakLost { missed: u32 },
}

/// What one finished lesson earned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LessonReward {
    pub xp_gained: u32,
    pub new_level: Option<u32>,
    pub daily_goal_hit: bool,
    pub streak: u32,
}

fn days_between(from: NaiveDate, to: NaiveDate) -> i64 {
    (to - from).num_days()
}

impl GameState {
    pub fn new() -> Self {
        Self {
            xp: 0,
            streak: 0,
            freezes: START_FREEZES,
            last_active: None,
            minutes_today: 0,
            minutes_on: None,
            goal_hit_on: None,
            frozen: BTreeSet::new(),
        }
    }

    pub fn level(&self) -> u32 {
        level_for(self.xp)
    }

    /// Minutes of lessons finished on `today`.
    pub fn minutes_done(&self, today: NaiveDate) -> u32 {
        if self.minutes_on == Some(today) {
            self.minutes_today
        } else {
            0
        }
    }

    /// Checks the streak when the app opens. Missed days are covered by
    /// freezes when there are enough; otherwise the streak resets to 0.
    pub fn on_app_open(&mut self, today: NaiveDate) -> DayCheck {
        let Some(last) = self.last_active else {
            return DayCheck::FirstRun;
        };
        let gap = days_between(last, today);
        if gap <= 0 {
            return DayCheck::SameDay;
        }
        if gap == 1 {
            return DayCheck::Continued;
        }
        let missed = u32::try_from(gap - 1).unwrap_or(u32::MAX);
        if missed <= u32::from(self.freezes) {
            // missed ≤ freezes ≤ MAX_FREEZES, so this fits in a u8.
            self.freezes -= u8::try_from(missed).unwrap_or(self.freezes);
            self.last_active = today.checked_sub_days(Days::new(1));
            self.frozen
                .extend(last.iter_days().skip(1).take_while(|d| *d < today));
            DayCheck::FreezeUsed { missed }
        } else {
            // Forget the last day too, so the welcome-back shows only once.
            self.streak = 0;
            self.last_active = None;
            DayCheck::StreakLost { missed }
        }
    }

    /// Applies a finished lesson: streak, daily minutes, XP and level. A day
    /// earlier than the last active day is treated as that day.
    pub fn record_lesson(
        &mut self,
        today: NaiveDate,
        minutes: u32,
        perfect: bool,
        unit_complete: bool,
        daily_minutes: u32,
    ) -> LessonReward {
        let level_before = self.level();
        // A clock that moved backwards counts as the last active day.
        let today = self.last_active.map_or(today, |last| today.max(last));
        if self.last_active != Some(today) {
            let yesterday = today.checked_sub_days(Days::new(1));
            self.streak = if self.last_active.is_some() && self.last_active == yesterday {
                self.streak + 1
            } else {
                1
            };
            self.last_active = Some(today);
            if self.streak.is_multiple_of(FREEZE_EVERY) {
                self.freezes = (self.freezes + 1).min(MAX_FREEZES);
            }
        }
        if self.minutes_on != Some(today) {
            self.minutes_today = 0;
            self.minutes_on = Some(today);
        }
        self.minutes_today += minutes;

        let mut xp = LESSON_XP;
        if perfect {
            xp += PERFECT_BONUS;
        }
        if unit_complete {
            xp += UNIT_XP;
        }
        let daily_goal_hit = self.goal_hit_on != Some(today) && self.minutes_today >= daily_minutes;
        if daily_goal_hit {
            xp += DAILY_GOAL_XP;
            self.goal_hit_on = Some(today);
        }
        self.xp += xp;
        let level_after = self.level();
        LessonReward {
            xp_gained: xp,
            new_level: (level_after > level_before).then_some(level_after),
            daily_goal_hit,
            streak: self.streak,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::day;

    fn active_on(d: u32, streak: u32) -> GameState {
        GameState {
            streak,
            last_active: Some(day(d)),
            ..GameState::new()
        }
    }

    #[test]
    fn level_thresholds() {
        assert_eq!(
            (
                level_for(0),
                level_for(49),
                level_for(50),
                level_for(150),
                level_for(300)
            ),
            (1, 1, 2, 3, 4)
        );
        assert_eq!(level_floor(4), 300);
    }

    #[test]
    fn first_lesson_starts_streak_and_gives_xp() {
        let mut g = GameState::new();
        assert_eq!(g.on_app_open(day(6)), DayCheck::FirstRun);
        let r = g.record_lesson(day(6), 10, false, false, 20);
        assert_eq!((r.xp_gained, r.streak, r.daily_goal_hit), (10, 1, false));
        assert_eq!((g.xp, g.streak, g.last_active), (10, 1, Some(day(6))));
    }

    #[test]
    fn consecutive_days_extend_streak() {
        let mut g = active_on(5, 3);
        assert_eq!(g.on_app_open(day(6)), DayCheck::Continued);
        assert_eq!(g.record_lesson(day(6), 10, false, false, 20).streak, 4);
        assert_eq!(g.on_app_open(day(6)), DayCheck::SameDay);
        assert_eq!(g.record_lesson(day(6), 10, false, false, 20).streak, 4);
    }

    #[test]
    fn one_missed_day_uses_freeze() {
        let mut g = active_on(10, 4);
        assert_eq!(g.on_app_open(day(12)), DayCheck::FreezeUsed { missed: 1 });
        assert_eq!(g.freezes, 0);
        assert_eq!(g.record_lesson(day(12), 10, false, false, 20).streak, 5);
    }

    #[test]
    fn freezes_record_the_days_they_covered() {
        let mut g = GameState {
            freezes: 2,
            ..active_on(10, 4)
        };
        g.on_app_open(day(13));
        assert_eq!(g.frozen, BTreeSet::from([day(11), day(12)]));
        let mut lost = active_on(10, 4);
        lost.on_app_open(day(14));
        assert!(lost.frozen.is_empty());
    }

    #[test]
    fn save_from_before_frozen_days_still_loads() {
        let old = r#"{"xp":35,"streak":2,"freezes":1,"last_active":"2026-12-06",
            "minutes_today":10,"minutes_on":"2026-12-06","goal_hit_on":null}"#;
        let g: GameState = serde_json::from_str(old).unwrap();
        assert_eq!((g.xp, g.streak), (35, 2));
        assert!(g.frozen.is_empty());
    }

    #[test]
    fn too_many_missed_days_reset_streak() {
        let mut g = active_on(10, 4);
        assert_eq!(g.on_app_open(day(14)), DayCheck::StreakLost { missed: 3 });
        assert_eq!((g.streak, g.freezes), (0, 1));
        assert_eq!(g.record_lesson(day(14), 10, false, false, 20).streak, 1);
    }

    #[test]
    fn clock_moving_backwards_is_same_day() {
        let mut g = active_on(5, 2);
        let before = g.clone();
        assert_eq!(g.on_app_open(day(3)), DayCheck::SameDay);
        assert_eq!(g, before);
    }

    #[test]
    fn lesson_with_clock_moving_backwards_keeps_streak() {
        let mut g = active_on(5, 2);
        let first = g.record_lesson(day(5), 25, false, false, 20);
        assert!(first.daily_goal_hit);
        let r = g.record_lesson(day(3), 25, false, false, 20);
        assert_eq!((r.streak, g.streak, g.last_active), (2, 2, Some(day(5))));
        assert!(!r.daily_goal_hit, "daily goal bonus must not repeat");
    }

    #[test]
    fn lost_streak_welcomes_back_only_once() {
        let mut g = active_on(10, 4);
        assert_eq!(g.on_app_open(day(14)), DayCheck::StreakLost { missed: 3 });
        assert_eq!(g.on_app_open(day(14)), DayCheck::FirstRun);
        assert_eq!(g.on_app_open(day(15)), DayCheck::FirstRun);
        assert_eq!(g.record_lesson(day(15), 10, false, false, 20).streak, 1);
    }

    #[test]
    fn seven_day_streak_earns_freeze_capped() {
        let mut g = active_on(5, 6);
        g.record_lesson(day(6), 10, false, false, 20);
        assert_eq!((g.streak, g.freezes), (7, 2));
        let mut g = GameState {
            freezes: MAX_FREEZES,
            ..active_on(5, 13)
        };
        g.record_lesson(day(6), 10, false, false, 20);
        assert_eq!((g.streak, g.freezes), (14, MAX_FREEZES));
    }

    #[test]
    fn daily_goal_bonus_once_per_day() {
        let mut g = GameState::new();
        let a = g.record_lesson(day(6), 15, false, false, 20);
        let b = g.record_lesson(day(6), 10, false, false, 20);
        let c = g.record_lesson(day(6), 10, false, false, 20);
        assert_eq!((a.xp_gained, a.daily_goal_hit), (10, false));
        assert_eq!((b.xp_gained, b.daily_goal_hit), (15, true));
        assert_eq!((c.xp_gained, c.daily_goal_hit), (10, false));
        // a new day resets the minute count
        let d = g.record_lesson(day(7), 10, false, false, 20);
        assert_eq!(d.xp_gained, 10);
        assert_eq!(g.minutes_today, 10);
    }

    #[test]
    fn minutes_done_start_over_each_day() {
        let mut g = GameState::new();
        g.record_lesson(day(6), 15, false, false, 20);
        assert_eq!((g.minutes_done(day(6)), g.minutes_done(day(7))), (15, 0));
    }

    #[test]
    fn perfect_quiz_and_unit_complete_bonus() {
        let mut g = GameState::new();
        assert_eq!(g.record_lesson(day(6), 10, true, true, 30).xp_gained, 40);
    }

    #[test]
    fn level_up_reported() {
        let mut g = GameState {
            xp: 45,
            ..GameState::new()
        };
        assert_eq!(
            g.record_lesson(day(6), 5, false, false, 30).new_level,
            Some(2)
        );
        assert_eq!(g.record_lesson(day(6), 5, false, false, 30).new_level, None);
    }
}

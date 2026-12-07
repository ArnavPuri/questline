//! Progress through a roadmap: what's done, what's next, when it ends.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::profile::DEFAULT_DAILY_MINUTES;
use crate::roadmap::{LessonId, LessonPlan, Roadmap};

/// The lowest quiz score that completes a lesson, in percent.
pub const PASS_PCT: u8 = 60;

/// A passed lesson.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub score_pct: u8,
    pub on: NaiveDate,
}

/// Where a lesson stands for the learner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LessonStatus {
    Done,
    Current,
    Skipped,
    Locked,
}

/// Completed lessons and lessons the learner chose not to skip.
///
/// Completions are kept by lesson id even after a re-plan removes the
/// lesson, so history survives; they just stop counting toward percent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub done: BTreeMap<LessonId, Completion>,
    pub unskipped: BTreeSet<LessonId>,
}

impl Progress {
    pub(crate) fn is_skipped(&self, l: &LessonPlan) -> bool {
        l.skip_reason.is_some() && !self.unskipped.contains(&l.id) && !self.done.contains_key(&l.id)
    }

    pub(crate) fn is_open(&self, l: &LessonPlan) -> bool {
        !self.done.contains_key(&l.id) && !self.is_skipped(l)
    }

    pub fn status(&self, r: &Roadmap, id: &LessonId) -> LessonStatus {
        if self.done.contains_key(id) {
            return LessonStatus::Done;
        }
        match r.find(id) {
            Some((_, l)) if self.is_skipped(l) => LessonStatus::Skipped,
            _ if self.current(r).as_ref() == Some(id) => LessonStatus::Current,
            _ => LessonStatus::Locked,
        }
    }

    /// The first lesson in path order that is neither done nor skipped.
    pub fn current(&self, r: &Roadmap) -> Option<LessonId> {
        r.lessons()
            .find(|(_, _, l)| self.is_open(l))
            .map(|(_, _, l)| l.id.clone())
    }

    /// Records a lesson result and returns whether it passed. A lesson
    /// without a quiz is reported as 100. Redoing a lesson keeps the first
    /// completion date and the best score.
    pub fn complete(&mut self, id: LessonId, score_pct: u8, on: NaiveDate) -> bool {
        if score_pct < PASS_PCT {
            return false;
        }
        self.done
            .entry(id)
            .and_modify(|c| c.score_pct = c.score_pct.max(score_pct))
            .or_insert(Completion { score_pct, on });
        true
    }

    /// Lessons the path currently skips, in path order.
    pub fn skipped<'a>(&'a self, r: &'a Roadmap) -> impl Iterator<Item = &'a LessonPlan> {
        r.lessons()
            .map(|(_, _, l)| l)
            .filter(|l| self.is_skipped(l))
    }

    /// Puts a lesson the planner skipped back on the path.
    pub fn unskip(&mut self, id: LessonId) {
        self.unskipped.insert(id);
    }

    /// Whether every lesson in the unit is done or skipped.
    pub fn unit_complete(&self, r: &Roadmap, unit_idx: usize) -> bool {
        r.units
            .get(unit_idx)
            .is_some_and(|u| u.lessons.iter().all(|l| !self.is_open(l)))
    }

    /// Minutes of lessons that are neither done nor skipped.
    pub fn remaining_minutes(&self, r: &Roadmap) -> u32 {
        r.lessons()
            .filter(|(_, _, l)| self.is_open(l))
            .map(|(_, _, l)| l.minutes)
            .sum()
    }

    /// Done minutes as a share of all minutes that count, rounded down.
    pub fn percent(&self, r: &Roadmap) -> u8 {
        let (done, total) = r.lessons().filter(|(_, _, l)| !self.is_skipped(l)).fold(
            (0u32, 0u32),
            |(done, total), (_, _, l)| {
                let d = if self.done.contains_key(&l.id) {
                    l.minutes
                } else {
                    0
                };
                (done + d, total + l.minutes)
            },
        );
        if total == 0 {
            return 100;
        }
        u8::try_from(done * 100 / total).unwrap_or(100)
    }

    /// The day the path ends at `daily_minutes` a day. Values below 5 count
    /// as the default of 10.
    pub fn eta(&self, r: &Roadmap, daily_minutes: u32, today: NaiveDate) -> NaiveDate {
        let per_day = if daily_minutes < 5 {
            DEFAULT_DAILY_MINUTES
        } else {
            daily_minutes
        };
        let days = self.remaining_minutes(r).div_ceil(per_day);
        today
            .checked_add_days(Days::new(u64::from(days)))
            .unwrap_or(NaiveDate::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::SkillRef;
    use crate::test_support::*;

    /// c-rust: a(10) b(15, skipped) c(20); g14: d(10)
    fn sample() -> Roadmap {
        roadmap(vec![
            (
                custom("c-rust"),
                vec![
                    plan("c-rust", "a", 10, false),
                    plan("c-rust", "b", 15, true),
                    plan("c-rust", "c", 20, false),
                ],
            ),
            (SkillRef::Graph(14), vec![plan("g14", "d", 10, false)]),
        ])
    }

    fn id(s: &str) -> LessonId {
        LessonId(s.into())
    }

    #[test]
    fn first_unfinished_lesson_is_current_rest_locked() {
        let r = sample();
        let mut p = Progress::default();
        assert_eq!(p.current(&r), Some(id("c-rust/a")));
        assert_eq!(p.status(&r, &id("c-rust/c")), LessonStatus::Locked);
        assert!(p.complete(id("c-rust/a"), 80, day(6)));
        assert_eq!(p.status(&r, &id("c-rust/a")), LessonStatus::Done);
        assert_eq!(p.status(&r, &id("c-rust/c")), LessonStatus::Current);
        assert_eq!(p.status(&r, &id("g14/d")), LessonStatus::Locked);
    }

    #[test]
    fn skipped_lesson_is_not_current_until_unskipped() {
        let r = sample();
        let mut p = Progress::default();
        p.complete(id("c-rust/a"), 100, day(6));
        assert_eq!(p.status(&r, &id("c-rust/b")), LessonStatus::Skipped);
        p.unskip(id("c-rust/b"));
        assert_eq!(p.status(&r, &id("c-rust/b")), LessonStatus::Current);
        assert_eq!(p.current(&r), Some(id("c-rust/b")));
    }

    #[test]
    fn skipped_lists_only_lessons_still_skipped() {
        let r = sample();
        let ids = |p: &Progress| p.skipped(&r).map(|l| l.id.clone()).collect::<Vec<_>>();
        let mut p = Progress::default();
        assert_eq!(ids(&p), [id("c-rust/b")]);
        p.unskip(id("c-rust/b"));
        assert!(ids(&p).is_empty());
    }

    #[test]
    fn failing_score_does_not_complete() {
        let r = sample();
        let mut p = Progress::default();
        let lesson = id("c-rust/a");
        assert!(!p.complete(lesson.clone(), 40, day(6)));
        assert_eq!(p.status(&r, &lesson), LessonStatus::Current);
        assert!(p.complete(lesson.clone(), PASS_PCT, day(6)));
    }

    #[test]
    fn remaining_excludes_done_and_skipped() {
        let r = sample();
        let mut p = Progress::default();
        assert_eq!(p.remaining_minutes(&r), 40);
        p.complete(id("c-rust/a"), 100, day(6));
        assert_eq!(p.remaining_minutes(&r), 30);
    }

    #[test]
    fn unit_complete_ignores_skipped_lessons() {
        let r = sample();
        let mut p = Progress::default();
        p.complete(id("c-rust/a"), 100, day(6));
        assert!(!p.unit_complete(&r, 0));
        p.complete(id("c-rust/c"), 100, day(6));
        assert!(p.unit_complete(&r, 0));
        assert!(!p.unit_complete(&r, 1));
    }

    #[test]
    fn eta_rounds_up_days() {
        let r = roadmap(vec![(
            custom("c-rust"),
            vec![
                plan("c-rust", "a", 20, false),
                plan("c-rust", "b", 20, false),
                plan("c-rust", "c", 5, false),
            ],
        )]);
        assert_eq!(Progress::default().eta(&r, 20, day(6)), day(9));
    }

    #[test]
    fn eta_with_zero_daily_minutes_uses_default() {
        let r = roadmap(vec![(
            custom("c-rust"),
            vec![
                plan("c-rust", "a", 20, false),
                plan("c-rust", "b", 20, false),
                plan("c-rust", "c", 5, false),
            ],
        )]);
        assert_eq!(Progress::default().eta(&r, 0, day(6)), day(11));
    }

    #[test]
    fn percent_of_empty_roadmap_is_full() {
        assert_eq!(Progress::default().percent(&roadmap(vec![])), 100);
    }

    #[test]
    fn completions_for_removed_unit_kept_in_history_but_not_percent() {
        let r = sample();
        let mut p = Progress::default();
        p.complete(id("g99/old"), 100, day(5));
        p.complete(id("c-rust/a"), 100, day(6));
        assert!(p.done.contains_key(&id("g99/old")));
        // 10 done of 40 non-skipped minutes
        assert_eq!(p.percent(&r), 25);
    }
}

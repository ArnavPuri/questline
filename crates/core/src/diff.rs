//! What changes when the roadmap is re-planned.

use chrono::NaiveDate;

use crate::progress::Progress;
use crate::roadmap::Roadmap;
use crate::skill::{SkillCatalog, SkillRef};

/// A summary of a re-plan, shown before the learner accepts it.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanDiff {
    pub added_units: Vec<String>,
    pub removed_units: Vec<String>,
    pub moved_units: Vec<String>,
    /// Completions that still point at a lesson in the new roadmap.
    pub kept_done: usize,
    /// Remaining minutes before and after.
    pub minutes_before: u32,
    pub minutes_after: u32,
    pub eta_before: NaiveDate,
    pub eta_after: NaiveDate,
}

impl PlanDiff {
    pub fn is_empty(&self) -> bool {
        self.added_units.is_empty()
            && self.removed_units.is_empty()
            && self.moved_units.is_empty()
            && self.minutes_before == self.minutes_after
    }
}

/// Compares two roadmaps under the same progress.
pub fn diff(
    catalog: &SkillCatalog,
    before: &Roadmap,
    after: &Roadmap,
    p: &Progress,
    daily_minutes: u32,
    today: NaiveDate,
) -> PlanDiff {
    let skills = |r: &Roadmap| r.units.iter().map(|u| u.skill.clone()).collect::<Vec<_>>();
    let (b, a) = (skills(before), skills(after));
    let name = |s: &SkillRef| catalog.name(s).unwrap_or("Unknown skill").to_string();
    let common_b: Vec<_> = b.iter().filter(|s| a.contains(s)).collect();
    let common_a: Vec<_> = a.iter().filter(|s| b.contains(s)).collect();
    PlanDiff {
        added_units: a.iter().filter(|s| !b.contains(s)).map(name).collect(),
        removed_units: b.iter().filter(|s| !a.contains(s)).map(name).collect(),
        moved_units: common_b
            .iter()
            .zip(&common_a)
            .filter(|(x, y)| x != y)
            .map(|(x, _)| name(x))
            .collect(),
        kept_done: p.done.keys().filter(|id| after.find(id).is_some()).count(),
        minutes_before: p.remaining_minutes(before),
        minutes_after: p.remaining_minutes(after),
        eta_before: p.eta(before, daily_minutes, today),
        eta_after: p.eta(after, daily_minutes, today),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roadmap::LessonId;
    use crate::test_support::*;

    fn before() -> Roadmap {
        roadmap(vec![
            (
                custom("c-rust"),
                vec![
                    plan("c-rust", "a", 10, false),
                    plan("c-rust", "b", 20, false),
                ],
            ),
            (SkillRef::Graph(14), vec![plan("g14", "d", 15, false)]),
        ])
    }

    #[test]
    fn diff_reports_added_removed_and_time_delta() {
        let c = SkillCatalog::builtin();
        let after = roadmap(vec![
            (
                custom("c-rust"),
                vec![
                    plan("c-rust", "a", 10, false),
                    plan("c-rust", "b", 20, false),
                ],
            ),
            (
                custom("c-serde"),
                vec![
                    plan("c-serde", "x", 20, false),
                    plan("c-serde", "y", 20, false),
                ],
            ),
        ]);
        let mut p = Progress::default();
        p.complete(LessonId("c-rust/a".into()), 100, day(6));
        let d = diff(&c, &before(), &after, &p, 20, day(6));
        assert_eq!(d.added_units, ["Serde"]);
        assert_eq!(d.removed_units, ["PostgreSQL"]);
        assert!(d.moved_units.is_empty());
        assert_eq!(d.kept_done, 1);
        assert_eq!((d.minutes_before, d.minutes_after), (35, 60));
        assert_eq!((d.eta_before, d.eta_after), (day(8), day(9)));
        assert!(!d.is_empty());
    }

    #[test]
    fn swapped_units_are_reported_as_moved() {
        let c = SkillCatalog::builtin();
        let mut after = before();
        after.units.reverse();
        let d = diff(&c, &before(), &after, &Progress::default(), 20, day(6));
        assert_eq!(d.moved_units.len(), 2);
    }

    #[test]
    fn identical_roadmaps_give_empty_diff() {
        let c = SkillCatalog::builtin();
        let d = diff(&c, &before(), &before(), &Progress::default(), 20, day(6));
        assert!(d.is_empty());
    }
}

//! How the learner's skills grow as they finish units.
//!
//! Growth is calculated from the roadmap and progress, not saved in the
//! profile: gap analysis would treat a saved skill as known and drop its
//! finished unit from the path.

use chrono::NaiveDate;

use crate::gap::Gap;
use crate::profile::{KnownSkill, Level, Profile};
use crate::progress::Progress;
use crate::roadmap::{LessonId, Roadmap, Unit};
use crate::skill::SkillRef;

/// Where a skill stands on the learner's path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillStatus {
    /// On the path now. Skipped lessons count in neither number.
    Learning { done: usize, total: usize },
    /// Every lesson of its unit is finished.
    Learned,
    /// Known before, and not being learned.
    Known,
}

/// One line of the learner's skill list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillRow {
    pub skill: SkillRef,
    pub level: Option<Level>,
    pub status: SkillStatus,
}

/// The learner's skills: learning first, then learned, then known.
pub fn skill_rows(profile: &Profile, roadmap: &Roadmap, progress: &Progress) -> Vec<SkillRow> {
    let grown = grown_profile(profile, roadmap, progress);
    let current = progress.current(roadmap);
    let mut learning = Vec::new();
    let mut learned = Vec::new();
    for unit in &roadmap.units {
        let done = done_count(unit, progress);
        let is_next = unit.lessons.iter().any(|l| Some(&l.id) == current.as_ref());
        let row = |status| SkillRow {
            skill: unit.skill.clone(),
            level: grown.level_of(&unit.skill),
            status,
        };
        if is_learned(unit, progress) {
            learned.push(row(SkillStatus::Learned));
        } else if done > 0 || is_next {
            let total = unit
                .lessons
                .iter()
                .filter(|l| !progress.is_skipped(l))
                .count();
            learning.push(row(SkillStatus::Learning { done, total }));
        }
    }
    let mut rows = learning;
    rows.append(&mut learned);
    for k in &profile.known {
        if !rows.iter().any(|r| r.skill == k.skill) {
            rows.push(SkillRow {
                skill: k.skill.clone(),
                level: Some(k.level),
                status: SkillStatus::Known,
            });
        }
    }
    rows
}

/// The profile with every learned skill raised to its unit's target level.
/// Levels never go down.
pub fn grown_profile(profile: &Profile, roadmap: &Roadmap, progress: &Progress) -> Profile {
    with_learned(profile, roadmap.units.iter(), progress)
}

/// `grown_profile` as it will be once `finishing` is done, for writing the
/// lesson after it ahead of time.
pub fn grown_profile_after(
    profile: &Profile,
    roadmap: &Roadmap,
    progress: &Progress,
    finishing: &LessonId,
) -> Profile {
    let mut progress = progress.clone();
    progress.complete(finishing.clone(), 100, NaiveDate::default());
    grown_profile(profile, roadmap, &progress)
}

/// The profile to save when the path is about to cover only `staying`:
/// learned skills that leave the path are kept, since no unit is left to
/// calculate them from.
pub fn bank_removed_skills(
    profile: &Profile,
    roadmap: &Roadmap,
    staying: &[Gap],
    progress: &Progress,
) -> Profile {
    let leaving = roadmap
        .units
        .iter()
        .filter(|u| !staying.iter().any(|g| g.skill == u.skill));
    with_learned(profile, leaving, progress)
}

fn done_count(unit: &Unit, progress: &Progress) -> usize {
    unit.lessons
        .iter()
        .filter(|l| progress.done.contains_key(&l.id))
        .count()
}

/// Finished with at least one lesson done: a unit that was skipped from
/// start to end teaches nothing new. Lessons the planner would skip are never
/// required, so doing one anyway can't take the skill away.
fn is_learned(unit: &Unit, progress: &Progress) -> bool {
    done_count(unit, progress) > 0
        && unit
            .lessons
            .iter()
            .all(|l| l.skip_reason.is_some() || progress.done.contains_key(&l.id))
}

fn with_learned<'a>(
    profile: &Profile,
    units: impl Iterator<Item = &'a Unit>,
    progress: &Progress,
) -> Profile {
    let mut grown = profile.clone();
    for unit in units.filter(|u| is_learned(u, progress)) {
        let target = unit.target.unwrap_or(Level::Beginner);
        match grown.known.iter_mut().find(|k| k.skill == unit.skill) {
            Some(k) => k.level = k.level.max(target),
            None => grown.known.push(KnownSkill {
                skill: unit.skill.clone(),
                level: target,
                years: 0.0,
            }),
        }
    }
    grown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gap::GapOrigin;
    use crate::skill::SkillCatalog;
    use crate::test_support::*;

    const PYTHON: SkillRef = SkillRef::Graph(75);
    const SQL: SkillRef = SkillRef::Graph(92);
    const DOCKER: SkillRef = SkillRef::Graph(13);
    const KUBERNETES: SkillRef = SkillRef::Graph(88);

    fn learner() -> Profile {
        Profile {
            goal: Some(rust_backend_goal(&SkillCatalog::builtin())),
            ..python_dev()
        }
    }

    /// rust: a, b (skipped), c; docker: d; kubernetes (not in the goal): e
    fn path() -> Roadmap {
        let mut r = roadmap(vec![
            (
                custom("c-rust"),
                vec![
                    plan("c-rust", "a", 10, false),
                    plan("c-rust", "b", 10, true),
                    plan("c-rust", "c", 10, false),
                ],
            ),
            (DOCKER, vec![plan("g13", "d", 10, false)]),
            (KUBERNETES, vec![plan("g88", "e", 10, false)]),
        ]);
        r.fill_targets(&rust_backend_goal(&SkillCatalog::builtin()));
        r
    }

    fn done(ids: &[&str]) -> Progress {
        let mut p = Progress::default();
        for id in ids {
            p.complete(LessonId((*id).into()), 100, day(6));
        }
        p
    }

    #[test]
    fn finished_unit_reaches_the_level_the_goal_needs() {
        let grown = grown_profile(
            &learner(),
            &path(),
            &done(&["c-rust/a", "c-rust/c", "g13/d"]),
        );
        assert_eq!(grown.level_of(&custom("c-rust")), Some(Level::Intermediate));
        assert_eq!(
            grown.level_of(&DOCKER),
            Some(Level::Intermediate),
            "was Beginner"
        );
        assert_eq!(grown.known.len(), 4, "docker is raised, not repeated");
    }

    #[test]
    fn finished_unit_outside_the_goal_reaches_beginner() {
        let grown = grown_profile(&learner(), &path(), &done(&["g88/e"]));
        assert_eq!(grown.level_of(&KUBERNETES), Some(Level::Beginner));
    }

    #[test]
    fn growth_never_lowers_a_level() {
        let r = roadmap(vec![(PYTHON, vec![plan("g75", "x", 10, false)])]);
        let grown = grown_profile(&learner(), &r, &done(&["g75/x"]));
        assert_eq!(grown.level_of(&PYTHON), Some(Level::Expert));
    }

    #[test]
    fn unfinished_unit_does_not_grow_the_profile() {
        assert_eq!(
            grown_profile(&learner(), &path(), &done(&["c-rust/a"])),
            learner()
        );
    }

    #[test]
    fn fully_skipped_unit_is_not_learned() {
        let r = roadmap(vec![(
            custom("c-rust"),
            vec![plan("c-rust", "a", 10, true)],
        )]);
        let p = Progress::default();
        assert_eq!(grown_profile(&learner(), &r, &p), learner());
        assert!(
            skill_rows(&learner(), &r, &p)
                .iter()
                .all(|row| row.status == SkillStatus::Known)
        );
    }

    #[test]
    fn rows_list_learning_then_learned_then_known() {
        let rows = skill_rows(&learner(), &path(), &done(&["c-rust/a", "c-rust/c"]));
        let got: Vec<_> = rows
            .iter()
            .map(|r| (r.skill.clone(), r.level, r.status))
            .collect();
        assert_eq!(
            got,
            [
                (
                    DOCKER,
                    Some(Level::Beginner),
                    SkillStatus::Learning { done: 0, total: 1 }
                ),
                (
                    custom("c-rust"),
                    Some(Level::Intermediate),
                    SkillStatus::Learned
                ),
                (PYTHON, Some(Level::Expert), SkillStatus::Known),
                (SQL, Some(Level::Intermediate), SkillStatus::Known),
            ]
        );
    }

    #[test]
    fn learning_counts_leave_out_skipped_lessons() {
        let rows = skill_rows(&learner(), &path(), &done(&["c-rust/a"]));
        assert_eq!(rows[0].skill, custom("c-rust"));
        assert_eq!(rows[0].level, None);
        assert_eq!(rows[0].status, SkillStatus::Learning { done: 1, total: 2 });
        // Kubernetes hasn't been started and isn't next, so it isn't listed.
        assert!(rows.iter().all(|r| r.skill != KUBERNETES));
    }

    fn gap(skill: SkillRef) -> Gap {
        Gap {
            skill,
            origin: GapOrigin::Goal,
        }
    }

    #[test]
    fn learned_skill_is_banked_only_when_it_leaves_the_path() {
        let p = done(&["c-rust/a", "c-rust/c", "g13/d"]);
        let staying = [gap(DOCKER), gap(KUBERNETES)];
        let banked = bank_removed_skills(&learner(), &path(), &staying, &p);
        assert_eq!(
            banked.level_of(&custom("c-rust")),
            Some(Level::Intermediate)
        );
        assert_eq!(
            banked.level_of(&DOCKER),
            Some(Level::Beginner),
            "still on the path"
        );
        assert_eq!(banked.level_of(&KUBERNETES), None);
    }

    #[test]
    fn unfinished_skill_is_not_banked() {
        let banked = bank_removed_skills(&learner(), &path(), &[], &done(&["c-rust/a"]));
        assert_eq!(banked, learner());
    }

    #[test]
    fn changing_the_goal_does_not_lower_a_learned_level() {
        let p = done(&["c-rust/a", "c-rust/c"]);
        let other_goal = Profile {
            goal: None,
            ..learner()
        };
        let grown = grown_profile(&other_goal, &path(), &p);
        assert_eq!(grown.level_of(&custom("c-rust")), Some(Level::Intermediate));
        let banked = bank_removed_skills(&other_goal, &path(), &[], &p);
        assert_eq!(
            banked.level_of(&custom("c-rust")),
            Some(Level::Intermediate)
        );
    }

    #[test]
    fn taking_back_a_skipped_lesson_keeps_the_learned_skill() {
        let mut p = done(&["c-rust/a", "c-rust/c"]);
        p.unskip(LessonId("c-rust/b".into()));
        let grown = grown_profile(&learner(), &path(), &p);
        assert_eq!(grown.level_of(&custom("c-rust")), Some(Level::Intermediate));
    }

    #[test]
    fn finishing_a_unit_counts_for_the_lesson_written_ahead() {
        let p = done(&["c-rust/a"]);
        let last = LessonId("c-rust/c".into());
        let after = grown_profile_after(&learner(), &path(), &p, &last);
        assert_eq!(after.level_of(&custom("c-rust")), Some(Level::Intermediate));
        let first = LessonId("c-rust/a".into());
        let after = grown_profile_after(&learner(), &path(), &Progress::default(), &first);
        assert_eq!(after, learner(), "the unit isn't finished yet");
    }
}

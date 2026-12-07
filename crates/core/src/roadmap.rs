//! The roadmap: units of lessons, one unit per gap skill.

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::gap::{Gap, GapOrigin, order_by_ancestry};
use crate::profile::{Goal, Level};
use crate::skill::{SkillCatalog, SkillRef};

/// Lesson length bounds, in minutes.
pub const LESSON_MINUTES: std::ops::RangeInclusive<u32> = 5..=20;

/// A stable lesson id: `{skill_key}/{slug}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub struct LessonId(pub String);

impl LessonId {
    pub fn new(skill_key: &str, slug: &str) -> Self {
        Self(format!("{skill_key}/{slug}"))
    }

    /// The skill key part of the id.
    pub fn skill_key(&self) -> &str {
        self.0.split_once('/').map_or(&self.0, |(k, _)| k)
    }
}

impl fmt::Display for LessonId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Who planned a lesson, and for offline lessons, which template it uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LessonKind {
    Ai,
    CoreConcepts,
    HandsOn,
    Checkpoint,
}

/// One node on the path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LessonPlan {
    pub id: LessonId,
    pub title: String,
    pub objective: String,
    pub minutes: u32,
    /// Set when the planner thinks the learner already knows this.
    pub skip_reason: Option<String>,
    pub kind: LessonKind,
}

/// A group of lessons for one gap skill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub skill: SkillRef,
    /// The level finishing this unit gives, fixed when it is planned so a
    /// later goal change can't lower it. Missing in older saves.
    #[serde(default)]
    pub target: Option<Level>,
    pub title: String,
    pub lessons: Vec<LessonPlan>,
}

impl Unit {
    /// Whether this unit came from the offline planner (template lessons).
    pub fn is_offline(&self) -> bool {
        self.lessons.iter().all(|l| l.kind != LessonKind::Ai)
    }
}

/// Who produced the roadmap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Ai,
    Offline,
}

/// The whole learning path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roadmap {
    pub units: Vec<Unit>,
    /// The planner's short explanation of the order, if it gave one.
    pub rationale: Option<String>,
    pub source: Source,
}

impl Roadmap {
    /// Sets the level each unit teaches to what `goal` needs, or Beginner for
    /// skills it doesn't name. Units that already have a target keep it.
    pub fn fill_targets(&mut self, goal: &Goal) {
        for unit in &mut self.units {
            unit.target.get_or_insert_with(|| {
                goal.required
                    .iter()
                    .find(|r| r.skill == unit.skill)
                    .map_or(Level::Beginner, |r| r.min_level)
            });
        }
    }

    /// Every lesson in path order, with its unit index and unit.
    pub fn lessons(&self) -> impl Iterator<Item = (usize, &Unit, &LessonPlan)> {
        self.units
            .iter()
            .enumerate()
            .flat_map(|(i, u)| u.lessons.iter().map(move |l| (i, u, l)))
    }

    /// A lesson by id, with its unit index.
    pub fn find(&self, id: &LessonId) -> Option<(usize, &LessonPlan)> {
        self.lessons()
            .find(|(_, _, l)| &l.id == id)
            .map(|(i, _, l)| (i, l))
    }

    /// Whether any unit came from the offline planner.
    pub fn has_offline_units(&self) -> bool {
        self.units.iter().any(Unit::is_offline)
    }

    /// Total planned minutes, skipped lessons included.
    pub fn total_minutes(&self) -> u32 {
        self.lessons().map(|(_, _, l)| l.minutes).sum()
    }
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum RoadmapError {
    #[error("the roadmap has no units")]
    Empty,
    #[error("unit `{0}` has no lessons")]
    EmptyUnit(String),
    #[error("lesson id `{0}` appears twice")]
    DuplicateLesson(LessonId),
}

/// The deterministic roadmap used when Claude is off or fails.
pub fn offline_roadmap(catalog: &SkillCatalog, goal: &Goal, gaps: &[Gap]) -> Roadmap {
    let mut roadmap = Roadmap {
        units: gaps
            .iter()
            .map(|g| offline_unit(catalog, goal, g))
            .collect(),
        rationale: None,
        source: Source::Offline,
    };
    roadmap.fill_targets(goal);
    roadmap
}

/// One offline unit: core concepts, hands-on, checkpoint.
pub fn offline_unit(catalog: &SkillCatalog, goal: &Goal, gap: &Gap) -> Unit {
    let name = catalog.name(&gap.skill).unwrap_or("this skill").to_string();
    let key = catalog.key(&gap.skill);
    let level = match gap.origin {
        GapOrigin::Ancestor => Level::Beginner,
        _ => goal
            .required
            .iter()
            .find(|r| r.skill == gap.skill)
            .map_or(Level::Intermediate, |r| r.min_level),
    };
    let minutes = if level >= Level::Advanced {
        [20, 20, 15]
    } else {
        [15, 20, 10]
    };
    let specs = [
        (
            LessonKind::CoreConcepts,
            "core-concepts",
            format!("Core concepts of {name}"),
            format!("Understand the key ideas of {name} and when to use it."),
        ),
        (
            LessonKind::HandsOn,
            "hands-on",
            format!("Hands-on with {name}"),
            format!("Build something small with {name}."),
        ),
        (
            LessonKind::Checkpoint,
            "checkpoint",
            format!("{name} checkpoint"),
            format!("Check what you learned about {name}."),
        ),
    ];
    let lessons = specs
        .into_iter()
        .zip(minutes)
        .map(|((kind, slug, title, objective), minutes)| LessonPlan {
            id: LessonId::new(&key, slug),
            title,
            objective,
            minutes,
            skip_reason: None,
            kind,
        })
        .collect();
    Unit {
        skill: gap.skill.clone(),
        target: None,
        title: name,
        lessons,
    }
}

/// Checks a planner's draft against the gaps and repairs what it can:
/// drops units for skills that aren't gaps (and repeat units for one skill),
/// clamps minutes, fills uncovered gaps with offline units and puts
/// ancestors first. Sets each unit's target level. Rejects empty units and duplicate lesson ids.
pub fn validate_and_repair(
    catalog: &SkillCatalog,
    goal: &Goal,
    gaps: &[Gap],
    draft: Roadmap,
) -> Result<Roadmap, RoadmapError> {
    let mut seen_skills = HashSet::new();
    let mut units: Vec<Unit> = draft
        .units
        .into_iter()
        .filter(|u| gaps.iter().any(|g| g.skill == u.skill) && seen_skills.insert(u.skill.clone()))
        .collect();
    for lesson in units.iter_mut().flat_map(|u| u.lessons.iter_mut()) {
        lesson.minutes = lesson
            .minutes
            .clamp(*LESSON_MINUTES.start(), *LESSON_MINUTES.end());
    }
    let mut seen_ids = HashSet::new();
    for unit in &units {
        if unit.lessons.is_empty() {
            return Err(RoadmapError::EmptyUnit(catalog.key(&unit.skill)));
        }
        if let Some(dup) = unit.lessons.iter().find(|l| !seen_ids.insert(l.id.clone())) {
            return Err(RoadmapError::DuplicateLesson(dup.id.clone()));
        }
    }
    for gap in gaps {
        if !units.iter().any(|u| u.skill == gap.skill) {
            units.push(offline_unit(catalog, goal, gap));
        }
    }
    let units = order_by_ancestry(catalog, units, |u| &u.skill);
    if units.is_empty() && !gaps.is_empty() {
        return Err(RoadmapError::Empty);
    }
    let mut roadmap = Roadmap {
        units,
        rationale: draft.rationale,
        source: draft.source,
    };
    roadmap.fill_targets(goal);
    Ok(roadmap)
}

/// Gaps that no unit in the roadmap covers yet.
pub fn new_gap_skills(existing: &Roadmap, gaps: &[Gap]) -> Vec<Gap> {
    gaps.iter()
        .filter(|g| !existing.units.iter().any(|u| u.skill == g.skill))
        .cloned()
        .collect()
}

/// The explanation to show after a re-plan. Under the same goal, the one for
/// the whole path wins over one that only covers the new units.
pub fn replanned_rationale(
    existing: Option<String>,
    new: Option<String>,
    goal_changed: bool,
) -> Option<String> {
    if goal_changed { new } else { existing.or(new) }
}

/// Re-plan without disturbing progress: keeps existing units whose skill is
/// still a gap, in order and unchanged, and inserts each new unit right after
/// its last ancestor (or at the end). New units sharing an anchor keep their
/// given order.
pub fn merge_new_units(
    catalog: &SkillCatalog,
    existing: &Roadmap,
    gaps: &[Gap],
    new_units: Vec<Unit>,
) -> Roadmap {
    let is_gap = |s: &SkillRef| gaps.iter().any(|g| &g.skill == s);
    // (unit, inserted by this merge)
    let mut units: Vec<(Unit, bool)> = existing
        .units
        .iter()
        .filter(|u| is_gap(&u.skill))
        .map(|u| (u.clone(), false))
        .collect();
    for unit in new_units {
        if !is_gap(&unit.skill) || units.iter().any(|(u, _)| u.skill == unit.skill) {
            continue;
        }
        let ancestors = catalog.ancestors(&unit.skill);
        let pos = match units
            .iter()
            .rposition(|(u, _)| ancestors.contains(&u.skill))
        {
            Some(anchor) => {
                let mut pos = anchor + 1;
                while units.get(pos).is_some_and(|(_, new)| *new) {
                    pos += 1;
                }
                pos
            }
            None => units.len(),
        };
        units.insert(pos, (unit, true));
    }
    Roadmap {
        units: units.into_iter().map(|(u, _)| u).collect(),
        rationale: existing.rationale.clone(),
        source: existing.source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    fn lesson(key: &str, slug: &str, minutes: u32) -> LessonPlan {
        LessonPlan {
            id: LessonId(format!("{key}/{slug}")),
            title: slug.into(),
            objective: "learn".into(),
            minutes,
            skip_reason: None,
            kind: LessonKind::Ai,
        }
    }

    fn unit(c: &SkillCatalog, skill: SkillRef, minutes: u32) -> Unit {
        let key = c.key(&skill);
        Unit {
            target: None,
            title: key.clone(),
            lessons: vec![lesson(&key, "intro", minutes)],
            skill,
        }
    }

    fn ai(units: Vec<Unit>) -> Roadmap {
        Roadmap {
            units,
            rationale: Some("because".into()),
            source: Source::Ai,
        }
    }

    fn keys(c: &SkillCatalog, r: &Roadmap) -> Vec<String> {
        r.units.iter().map(|u| c.key(&u.skill)).collect()
    }

    #[test]
    fn offline_roadmap_one_unit_per_gap_three_lessons() {
        let c = SkillCatalog::builtin();
        let r = offline_roadmap(&c, &rust_backend_goal(&c), &rust_backend_gaps(&c));
        assert_eq!(r.units.len(), 7);
        assert_eq!(r.source, Source::Offline);
        assert!(r.units.iter().all(|u| u.lessons.len() == 3));
        let first = &r.units[0];
        assert_eq!(first.title, "Rust");
        assert_eq!(first.lessons[0].id, LessonId("c-rust/core-concepts".into()));
        assert_eq!(first.lessons[0].title, "Core concepts of Rust");
        let minutes: Vec<_> = first.lessons.iter().map(|l| l.minutes).collect();
        assert_eq!(minutes, [15, 20, 10]);
        assert!(r.lessons().all(|(_, _, l)| l.skip_reason.is_none()));
    }

    #[test]
    fn offline_minutes_are_longer_for_advanced_goals() {
        let c = SkillCatalog::builtin();
        let mut goal = rust_backend_goal(&c);
        goal.required[0].min_level = crate::Level::Advanced;
        let r = offline_roadmap(&c, &goal, &rust_backend_gaps(&c));
        let minutes: Vec<_> = r.units[0].lessons.iter().map(|l| l.minutes).collect();
        assert_eq!(minutes, [20, 20, 15]);
    }

    #[test]
    fn empty_gaps_give_valid_empty_roadmap() {
        let c = SkillCatalog::builtin();
        let goal = rust_backend_goal(&c);
        let r = validate_and_repair(
            &c,
            &goal,
            &[],
            Roadmap {
                units: vec![],
                rationale: None,
                source: Source::Ai,
            },
        );
        assert!(r.unwrap().units.is_empty());
    }

    #[test]
    fn repair_drops_unknown_unit_and_fills_missing_gap() {
        let c = SkillCatalog::builtin();
        let gaps = rust_backend_gaps(&c);
        let mut units: Vec<Unit> = gaps
            .iter()
            .filter(|g| g.skill != custom("c-sqlx"))
            .map(|g| unit(&c, g.skill.clone(), 10))
            .collect();
        units.push(unit(&c, SkillRef::Graph(88), 10));
        let r = validate_and_repair(&c, &rust_backend_goal(&c), &gaps, ai(units)).unwrap();
        let k = keys(&c, &r);
        assert!(!k.contains(&"g88".to_string()));
        let sqlx = r
            .units
            .iter()
            .find(|u| u.skill == custom("c-sqlx"))
            .unwrap();
        assert_eq!(sqlx.lessons[0].kind, LessonKind::CoreConcepts);
        assert_eq!(r.source, Source::Ai);
    }

    #[test]
    fn repair_clamps_minutes() {
        let c = SkillCatalog::builtin();
        let gaps = vec![Gap {
            skill: custom("c-rust"),
            origin: GapOrigin::Goal,
        }];
        let mut u = unit(&c, custom("c-rust"), 45);
        u.lessons.push(lesson("c-rust", "tiny", 1));
        let r = validate_and_repair(&c, &rust_backend_goal(&c), &gaps, ai(vec![u])).unwrap();
        let minutes: Vec<_> = r.units[0].lessons.iter().map(|l| l.minutes).collect();
        assert_eq!(minutes, [20, 5]);
    }

    #[test]
    fn repair_reorders_child_after_parent() {
        let c = SkillCatalog::builtin();
        let gaps: Vec<_> = ["c-rust", "c-tokio", "c-axum"]
            .map(|k| Gap {
                skill: custom(k),
                origin: GapOrigin::Goal,
            })
            .to_vec();
        let draft = ai(["c-axum", "c-tokio", "c-rust"]
            .map(|k| unit(&c, custom(k), 10))
            .to_vec());
        let r = validate_and_repair(&c, &rust_backend_goal(&c), &gaps, draft).unwrap();
        assert_eq!(keys(&c, &r), ["c-rust", "c-tokio", "c-axum"]);
    }

    #[test]
    fn duplicate_lesson_id_rejected() {
        let c = SkillCatalog::builtin();
        let gaps = vec![Gap {
            skill: custom("c-rust"),
            origin: GapOrigin::Goal,
        }];
        let mut u = unit(&c, custom("c-rust"), 10);
        u.lessons.push(lesson("c-rust", "intro", 10));
        let r = validate_and_repair(&c, &rust_backend_goal(&c), &gaps, ai(vec![u]));
        assert!(matches!(r, Err(RoadmapError::DuplicateLesson(_))));
    }

    #[test]
    fn empty_unit_rejected() {
        let c = SkillCatalog::builtin();
        let gaps = vec![Gap {
            skill: custom("c-rust"),
            origin: GapOrigin::Goal,
        }];
        let mut u = unit(&c, custom("c-rust"), 10);
        u.lessons.clear();
        let r = validate_and_repair(&c, &rust_backend_goal(&c), &gaps, ai(vec![u]));
        assert!(matches!(r, Err(RoadmapError::EmptyUnit(_))));
    }

    #[test]
    fn merge_keeps_existing_and_inserts_after_ancestor() {
        let c = SkillCatalog::builtin();
        let existing = ai(vec![
            unit(&c, custom("c-rust"), 12),
            unit(&c, SkillRef::Graph(14), 9),
        ]);
        let gaps: Vec<_> = [custom("c-rust"), custom("c-serde"), SkillRef::Graph(14)]
            .map(|skill| Gap {
                skill,
                origin: GapOrigin::Goal,
            })
            .to_vec();
        let merged = merge_new_units(&c, &existing, &gaps, vec![unit(&c, custom("c-serde"), 10)]);
        assert_eq!(keys(&c, &merged), ["c-rust", "c-serde", "g14"]);
        assert_eq!(merged.units[0], existing.units[0]);
        assert_eq!(merged.units[2], existing.units[1]);
    }

    #[test]
    fn merge_keeps_new_units_in_order_after_shared_ancestor() {
        let c = SkillCatalog::builtin();
        let existing = ai(vec![unit(&c, custom("c-rust"), 12)]);
        let gaps: Vec<_> = [custom("c-rust"), custom("c-serde"), custom("c-sqlx")]
            .map(|skill| Gap {
                skill,
                origin: GapOrigin::Goal,
            })
            .to_vec();
        let new = vec![
            unit(&c, custom("c-serde"), 10),
            unit(&c, custom("c-sqlx"), 10),
        ];
        let merged = merge_new_units(&c, &existing, &gaps, new);
        assert_eq!(keys(&c, &merged), ["c-rust", "c-serde", "c-sqlx"]);
    }

    #[test]
    fn merge_removes_units_for_removed_gaps() {
        let c = SkillCatalog::builtin();
        let existing = ai(vec![
            unit(&c, custom("c-rust"), 12),
            unit(&c, SkillRef::Graph(14), 9),
        ]);
        let gaps = vec![Gap {
            skill: custom("c-rust"),
            origin: GapOrigin::Goal,
        }];
        let merged = merge_new_units(&c, &existing, &gaps, vec![]);
        assert_eq!(keys(&c, &merged), ["c-rust"]);
    }

    #[test]
    fn offline_units_are_detected_by_lesson_kind() {
        let c = SkillCatalog::builtin();
        let mut r = offline_roadmap(&c, &rust_backend_goal(&c), &rust_backend_gaps(&c));
        r.source = Source::Ai;
        assert!(r.units[0].is_offline());
        assert!(r.has_offline_units());
        let ai_only = ai(vec![unit(&c, custom("c-rust"), 10)]);
        assert!(!ai_only.units[0].is_offline());
        assert!(!ai_only.has_offline_units());
    }

    #[test]
    fn new_gap_skills_lists_uncovered_gaps() {
        let c = SkillCatalog::builtin();
        let existing = ai(vec![unit(&c, custom("c-rust"), 12)]);
        let gaps: Vec<_> = [custom("c-rust"), custom("c-serde")]
            .map(|skill| Gap {
                skill,
                origin: GapOrigin::Goal,
            })
            .to_vec();
        let fresh = new_gap_skills(&existing, &gaps);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].skill, custom("c-serde"));
    }

    #[test]
    fn planned_units_get_the_level_the_goal_needs() {
        let c = SkillCatalog::builtin();
        let goal = rust_backend_goal(&c);
        let kubernetes = SkillRef::Graph(88);
        let mut gaps = rust_backend_gaps(&c);
        gaps.push(Gap {
            skill: kubernetes.clone(),
            origin: GapOrigin::UserAdded,
        });
        let draft = Roadmap {
            units: vec![unit(&c, custom("c-rust"), 10)],
            rationale: None,
            source: Source::Ai,
        };
        let planned = validate_and_repair(&c, &goal, &gaps, draft).unwrap();
        let offline = offline_roadmap(&c, &goal, &gaps);
        for r in [planned, offline] {
            let target = |s: &SkillRef| r.units.iter().find(|u| &u.skill == s).unwrap().target;
            assert_eq!(target(&custom("c-rust")), Some(Level::Intermediate));
            assert_eq!(
                target(&kubernetes),
                Some(Level::Beginner),
                "not in the goal"
            );
        }
    }

    #[test]
    fn filling_targets_keeps_the_ones_already_set() {
        let c = SkillCatalog::builtin();
        let mut r = Roadmap {
            units: vec![unit(&c, custom("c-rust"), 10)],
            rationale: None,
            source: Source::Ai,
        };
        r.units[0].target = Some(Level::Expert);
        r.fill_targets(&rust_backend_goal(&c));
        assert_eq!(r.units[0].target, Some(Level::Expert));
    }

    #[test]
    fn unit_saved_before_targets_still_loads() {
        let json = r#"{"skill":{"kind":"Custom","value":"c-rust"},"title":"Rust","lessons":[]}"#;
        let u: Unit = serde_json::from_str(json).unwrap();
        assert_eq!(u.target, None);
    }

    #[test]
    fn rationale_follows_the_goal() {
        let (old, new) = (Some("old".to_string()), Some("new".to_string()));
        let pick = |o: &Option<String>, n: &Option<String>, changed| {
            replanned_rationale(o.clone(), n.clone(), changed)
        };
        assert_eq!(pick(&old, &new, false), old, "covers the whole path");
        assert_eq!(pick(&None, &new, false), new, "the first plan was offline");
        assert_eq!(pick(&old, &new, true), new);
        assert_eq!(pick(&old, &None, true), None, "explains another goal");
    }
}

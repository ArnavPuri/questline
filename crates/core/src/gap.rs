//! Gap analysis: which skills stand between a profile and a goal.

use serde::{Deserialize, Serialize};

use crate::profile::{Goal, Level, Profile};
use crate::skill::{SkillCatalog, SkillRef};

/// Why a skill is in the gap list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GapOrigin {
    /// The goal requires it.
    Goal,
    /// A required skill builds on it.
    Ancestor,
    /// Claude suggested it during gap review.
    AiSuggested,
    /// The learner added it during gap review.
    UserAdded,
}

/// One skill the learner still needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub skill: SkillRef,
    pub origin: GapOrigin,
}

/// The skills the learner lacks for `goal`, each after its ancestors.
pub fn analyze(catalog: &SkillCatalog, profile: &Profile, goal: &Goal) -> Vec<Gap> {
    let covered = |skill: &SkillRef, min: Level| profile.level_of(skill).is_some_and(|l| l >= min);
    let mut gaps: Vec<Gap> = Vec::new();
    let mut push =
        |skill: SkillRef, origin: GapOrigin| match gaps.iter_mut().find(|g| g.skill == skill) {
            // A skill both required and an ancestor is reported as required.
            Some(existing) if origin == GapOrigin::Goal => existing.origin = GapOrigin::Goal,
            Some(_) => {}
            None => gaps.push(Gap { skill, origin }),
        };
    for req in &goal.required {
        if covered(&req.skill, req.min_level) {
            continue;
        }
        push(req.skill.clone(), GapOrigin::Goal);
        for ancestor in catalog.ancestors(&req.skill) {
            if !covered(&ancestor, Level::Beginner) {
                push(ancestor, GapOrigin::Ancestor);
            }
        }
    }
    order_after_ancestors(catalog, gaps)
}

/// `analyze` after the learner edits their profile or goal. `gaps` is the list
/// they had for `before`: skills they added to it stay, and skills they
/// removed ("I know this") don't come back.
pub fn reanalyze(
    catalog: &SkillCatalog,
    before: &Profile,
    gaps: &[Gap],
    profile: &Profile,
    goal: &Goal,
) -> Vec<Gap> {
    let listed = |list: &[Gap], skill: &SkillRef| list.iter().any(|g| &g.skill == skill);
    let mut removed = before
        .goal
        .as_ref()
        .map_or_else(Vec::new, |g| analyze(catalog, before, g));
    removed.retain(|g| !listed(gaps, &g.skill));

    let mut next = analyze(catalog, profile, goal);
    next.retain(|g| !listed(&removed, &g.skill));
    for added in gaps.iter().filter(|g| g.origin == GapOrigin::UserAdded) {
        if !listed(&next, &added.skill) {
            next.push(added.clone());
        }
    }
    order_after_ancestors(catalog, next)
}

/// Stable reorder so every gap comes after its ancestors in the list.
pub fn order_after_ancestors(catalog: &SkillCatalog, gaps: Vec<Gap>) -> Vec<Gap> {
    order_by_ancestry(catalog, gaps, |g| &g.skill)
}

/// Stable reorder so every item comes after the items for its ancestors.
/// Repeatedly moves an item that sits after one of its descendants to just
/// before that descendant, until nothing moves.
pub fn order_by_ancestry<T>(
    catalog: &SkillCatalog,
    mut items: Vec<T>,
    skill: impl Fn(&T) -> &SkillRef,
) -> Vec<T> {
    let n = items.len();
    // Each move fixes one ancestor/descendant pair, so n² moves always suffice.
    for _ in 0..n * n {
        let mv = (0..n).find_map(|j| {
            (0..j)
                .find(|&i| {
                    catalog
                        .ancestors(skill(&items[i]))
                        .contains(skill(&items[j]))
                })
                .map(|i| (i, j))
        });
        let Some((i, j)) = mv else { break };
        let item = items.remove(j);
        items.insert(i, item);
    }
    items
}

/// Graph and custom skills named in free text, as whole words, ignoring case.
pub fn match_keywords(catalog: &SkillCatalog, text: &str) -> Vec<SkillRef> {
    let text = text.to_lowercase();
    catalog
        .all()
        .filter(|(_, name)| contains_word(&text, &name.to_lowercase()))
        .map(|(r, _)| r)
        .collect()
}

/// Inside a word: alphanumerics plus `.`, `#` and `+` (for `Node.js`, `C#`,
/// `C++`). A `.` that ends a sentence still counts as a boundary.
fn contains_word(text: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '.' | '#' | '+');
    text.match_indices(word).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let mut after = text[start + word.len()..].chars();
        let ok_before = before.is_none_or(|c| !is_word(c));
        let ok_after = match after.next() {
            None => true,
            Some('.') => after.next().is_none_or(|c| !c.is_alphanumeric()),
            Some(c) => !is_word(c),
        };
        ok_before && ok_after
    })
}

/// The catalog skill a typed name matches, or a free-form skill.
pub fn free_form(catalog: &SkillCatalog, name: &str) -> SkillRef {
    catalog
        .resolve_name(name)
        .unwrap_or_else(|| SkillRef::FreeForm(name.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{GoalKind, KnownSkill, RequiredSkill, builtin_templates};
    use crate::test_support;

    fn known(id: u32, level: Level, years: f32) -> KnownSkill {
        KnownSkill {
            skill: SkillRef::Graph(id),
            level,
            years,
        }
    }

    fn python_dev() -> Profile {
        Profile {
            name: "Sam".into(),
            known: vec![
                known(75, Level::Expert, 6.0),
                known(92, Level::Intermediate, 3.0),
                known(13, Level::Beginner, 1.0),
            ],
            goal: None,
            daily_minutes: 20,
        }
    }

    fn goal_requiring(ids: &[u32]) -> Goal {
        Goal {
            kind: GoalKind::Stack,
            title: "Test".into(),
            template_id: None,
            required: ids
                .iter()
                .map(|&id| RequiredSkill {
                    skill: SkillRef::Graph(id),
                    min_level: Level::Intermediate,
                })
                .collect(),
        }
    }

    #[test]
    fn rust_backend_gaps_for_python_dev() {
        let c = SkillCatalog::builtin();
        let t = builtin_templates(&c)
            .into_iter()
            .find(|t| t.id == "rust-backend")
            .unwrap();
        let goal = Goal {
            kind: t.kind,
            title: t.title.clone(),
            template_id: Some(t.id.clone()),
            required: t.required.clone(),
        };
        let keys: Vec<_> = analyze(&c, &python_dev(), &goal)
            .iter()
            .map(|g| c.key(&g.skill))
            .collect();
        // SQL known ⇒ PostgreSQL's parent not added; Docker Beginner < Intermediate ⇒ gap
        assert_eq!(
            keys,
            [
                "c-rust", "c-serde", "c-tokio", "c-axum", "c-sqlx", "g14", "g13"
            ]
        );
    }

    #[test]
    fn ancestors_pulled_in_before_child() {
        let c = SkillCatalog::builtin();
        let gaps = analyze(&c, &Profile::default(), &goal_requiring(&[113]));
        let keys: Vec<_> = gaps.iter().map(|g| c.key(&g.skill)).collect();
        assert_eq!(keys, ["g7", "g33", "g113"]);
        assert_eq!(gaps[0].origin, GapOrigin::Ancestor);
        assert_eq!(gaps[1].origin, GapOrigin::Ancestor);
        assert_eq!(gaps[2].origin, GapOrigin::Goal);
    }

    #[test]
    fn covered_at_level_is_not_a_gap() {
        let c = SkillCatalog::builtin();
        let mut p = Profile::default();
        p.known.push(known(14, Level::Advanced, 4.0));
        let gaps = analyze(&c, &p, &goal_requiring(&[14]));
        assert!(gaps.iter().all(|g| g.skill != SkillRef::Graph(14)));
    }

    #[test]
    fn free_form_resolves_to_existing_skill_case_insensitively() {
        let c = SkillCatalog::builtin();
        assert_eq!(free_form(&c, "  rust "), SkillRef::Custom("c-rust".into()));
        assert_eq!(free_form(&c, "DOCKER"), SkillRef::Graph(13));
        assert_eq!(free_form(&c, "Zig"), SkillRef::FreeForm("Zig".into()));
    }

    #[test]
    fn keyword_match_finds_graph_skills_in_text() {
        let c = SkillCatalog::builtin();
        let m = match_keywords(&c, "I want to build Next.js apps on AWS.");
        assert!(m.contains(&SkillRef::Graph(113)) && m.contains(&SkillRef::Graph(17)));
    }

    #[test]
    fn editing_keeps_added_skills_and_leaves_removed_ones_out() {
        let c = SkillCatalog::builtin();
        let goal = test_support::rust_backend_goal(&c);
        let before = Profile {
            goal: Some(goal.clone()),
            ..python_dev()
        };
        let kubernetes = Gap {
            skill: SkillRef::Graph(88),
            origin: GapOrigin::UserAdded,
        };
        let mut gaps = test_support::rust_backend_gaps(&c);
        gaps.retain(|g| g.skill != test_support::custom("c-serde"));
        gaps.push(kubernetes.clone());
        // SQL is no longer known, so PostgreSQL needs it again.
        let mut edited = before.clone();
        edited.known.retain(|k| k.skill != SkillRef::Graph(92));

        let same = reanalyze(&c, &before, &gaps, &before, &goal);
        assert_eq!(same.len(), gaps.len());
        assert!(same.contains(&kubernetes));
        assert!(
            same.iter()
                .all(|g| g.skill != test_support::custom("c-serde"))
        );

        let new = analyze(&c, &edited, &goal).len() - analyze(&c, &before, &goal).len();
        assert!(new > 0, "the edit opens a gap");
        let after = reanalyze(&c, &before, &gaps, &edited, &goal);
        assert_eq!(after.len(), gaps.len() + new);
    }

    #[test]
    fn first_analysis_removes_nothing() {
        let c = SkillCatalog::builtin();
        let goal = test_support::rust_backend_goal(&c);
        let got = reanalyze(&c, &Profile::default(), &[], &python_dev(), &goal);
        assert_eq!(got, test_support::rust_backend_gaps(&c));
    }
}

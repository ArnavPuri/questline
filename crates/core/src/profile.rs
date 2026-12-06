//! Who the learner is and where they want to go.

use serde::{Deserialize, Serialize};

use crate::skill::{CatalogError, SkillCatalog, SkillRef};

const GOALS_JSON: &str = include_str!("../../../data/goals.json");

/// How well someone knows a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Level {
    Beginner,
    Intermediate,
    Advanced,
    Expert,
}

impl Level {
    pub const ALL: [Level; 4] = [
        Level::Beginner,
        Level::Intermediate,
        Level::Advanced,
        Level::Expert,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Level::Beginner => "Beginner",
            Level::Intermediate => "Intermediate",
            Level::Advanced => "Advanced",
            Level::Expert => "Expert",
        }
    }
}

/// A skill the learner already has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KnownSkill {
    pub skill: SkillRef,
    pub level: Level,
    pub years: f32,
}

/// What kind of goal the learner picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalKind {
    Role,
    Project,
    Stack,
}

/// A skill a goal needs, at a minimum level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RequiredSkill {
    pub skill: SkillRef,
    pub min_level: Level,
}

/// Where the learner wants to get to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub kind: GoalKind,
    pub title: String,
    pub template_id: Option<String>,
    pub required: Vec<RequiredSkill>,
}

/// The learner's skill profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub known: Vec<KnownSkill>,
    pub goal: Option<Goal>,
    #[serde(default = "default_daily_minutes")]
    pub daily_minutes: u32,
}

/// Daily minutes used when none is set: the smallest choice.
pub const DEFAULT_DAILY_MINUTES: u32 = 10;

fn default_daily_minutes() -> u32 {
    DEFAULT_DAILY_MINUTES
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            known: Vec::new(),
            goal: None,
            daily_minutes: DEFAULT_DAILY_MINUTES,
        }
    }
}

impl Profile {
    /// The level the learner has in a skill, if they listed it.
    pub fn level_of(&self, skill: &SkillRef) -> Option<Level> {
        self.known
            .iter()
            .find(|k| &k.skill == skill)
            .map(|k| k.level)
    }
}

/// A ready-made goal the learner can pick in onboarding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GoalTemplate {
    pub id: String,
    pub kind: GoalKind,
    pub title: String,
    pub required: Vec<RequiredSkill>,
}

impl GoalTemplate {
    pub fn to_goal(&self) -> Goal {
        Goal {
            kind: self.kind,
            title: self.title.clone(),
            template_id: Some(self.id.clone()),
            required: self.required.clone(),
        }
    }
}

#[derive(Deserialize)]
struct RawRequired {
    skill: String,
    min_level: Level,
}

#[derive(Deserialize)]
struct RawTemplate {
    id: String,
    kind: GoalKind,
    title: String,
    required: Vec<RawRequired>,
}

/// Parses goal templates, resolving each skill key through the catalog.
pub fn parse_templates(
    catalog: &SkillCatalog,
    json: &str,
) -> Result<Vec<GoalTemplate>, CatalogError> {
    let raw: Vec<RawTemplate> = serde_json::from_str(json)?;
    raw.into_iter()
        .map(|t| {
            let required = t
                .required
                .into_iter()
                .map(|r| {
                    let skill = catalog
                        .resolve_key(&r.skill)
                        .ok_or(CatalogError::UnknownSkill(r.skill))?;
                    Ok(RequiredSkill {
                        skill,
                        min_level: r.min_level,
                    })
                })
                .collect::<Result<_, CatalogError>>()?;
            Ok(GoalTemplate {
                id: t.id,
                kind: t.kind,
                title: t.title,
                required,
            })
        })
        .collect()
}

/// The goal templates embedded in the binary.
///
/// # Panics
/// Only if the embedded data is invalid, which the tests guard against.
pub fn builtin_templates(catalog: &SkillCatalog) -> Vec<GoalTemplate> {
    parse_templates(catalog, GOALS_JSON).expect("embedded goal templates are valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_templates_resolve() {
        let c = SkillCatalog::builtin();
        assert!(builtin_templates(&c).len() >= 4);
    }

    #[test]
    fn missing_daily_minutes_defaults_to_ten() {
        let p: Profile = serde_json::from_str(r#"{"name":"A","known":[],"goal":null}"#).unwrap();
        assert_eq!(p.daily_minutes, 10);
    }
}

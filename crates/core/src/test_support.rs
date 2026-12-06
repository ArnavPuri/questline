//! Shared fixtures for unit tests.

use crate::gap::{Gap, analyze};
use crate::profile::{Goal, KnownSkill, Level, Profile, builtin_templates};
use crate::skill::{SkillCatalog, SkillRef};

pub fn python_dev() -> Profile {
    let known = |id, level, years| KnownSkill {
        skill: SkillRef::Graph(id),
        level,
        years,
    };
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

pub fn rust_backend_goal(c: &SkillCatalog) -> Goal {
    builtin_templates(c)
        .into_iter()
        .find(|t| t.id == "rust-backend")
        .expect("rust-backend template")
        .to_goal()
}

/// The 7 rust-backend gaps for `python_dev`.
pub fn rust_backend_gaps(c: &SkillCatalog) -> Vec<Gap> {
    analyze(c, &python_dev(), &rust_backend_goal(c))
}

pub fn custom(key: &str) -> SkillRef {
    SkillRef::Custom(key.into())
}

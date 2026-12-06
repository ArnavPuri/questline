//! Pure domain logic for Questline. No IO happens here: data files are
//! embedded at compile time and every function is deterministic.

pub mod gap;
pub mod profile;
pub mod skill;

pub use gap::{Gap, GapOrigin, analyze, free_form, match_keywords};
pub use profile::{
    Goal, GoalKind, GoalTemplate, KnownSkill, Level, Profile, RequiredSkill, builtin_templates,
};
pub use skill::{CatalogError, SkillCatalog, SkillRef, slug};

//! Pure domain logic for Questline. No IO happens here: data files are
//! embedded at compile time and every function is deterministic.

pub mod skill;

pub use skill::{CatalogError, SkillCatalog, SkillRef, slug};

//! Pure domain logic for Questline. No IO happens here: data files are
//! embedded at compile time and every function is deterministic.

pub mod diff;
pub mod game;
pub mod gap;
pub mod growth;
pub mod history;
pub mod lesson;
pub mod profile;
pub mod progress;
pub mod roadmap;
pub mod skill;
#[cfg(test)]
mod test_support;

pub use diff::{PlanDiff, diff};
pub use game::{DayCheck, GameState, LessonReward, level_floor, level_for};
pub use gap::{Gap, GapOrigin, analyze, free_form, match_keywords, reanalyze};
pub use growth::{
    SkillRow, SkillStatus, bank_removed_skills, grown_profile, grown_profile_after, skill_rows,
};
pub use history::{DayMark, last_week};
pub use lesson::{
    Card, Explanation, ExplanationError, LessonContent, LessonError, QuizQuestion, Resource,
    fallback_explanation, fallback_lesson, generic_checkpoint, resource, resources_for,
};
pub use profile::{
    Goal, GoalKind, GoalTemplate, KnownSkill, Level, Profile, RequiredSkill, builtin_templates,
};
pub use progress::{Completion, LessonStatus, PASS_PCT, Progress};
pub use roadmap::{
    LessonId, LessonKind, LessonPlan, Roadmap, RoadmapError, Source, Unit, merge_new_units,
    new_gap_skills, offline_roadmap, replanned_rationale, validate_and_repair,
};
pub use skill::{CatalogError, SkillCatalog, SkillRef, slug};

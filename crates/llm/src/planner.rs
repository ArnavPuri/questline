//! The planner interface shared by Claude and test doubles.

use std::future::Future;

use questline_core::{
    Card, Explanation, Gap, Goal, LessonContent, LessonPlan, Profile, QuizQuestion, Resource,
    Roadmap, SkillRef, Source, Unit,
};

/// Why a planner call failed. Messages are shown in the offline banner, so
/// they are short and never contain secrets.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("AI is off")]
    Disabled,
    #[error("No API key")]
    MissingKey,
    #[error("Claude took too long to answer")]
    Timeout,
    #[error("Couldn't reach Claude: {0}")]
    Http(String),
    #[error("Claude returned HTTP {0}")]
    Status(u16),
    #[error("Claude declined this request")]
    Refusal,
    #[error("Claude's answer was cut off")]
    Truncated,
    #[error("Claude's answer wasn't valid JSON: {0}")]
    Parse(String),
    #[error("Claude's answer was unusable: {0}")]
    Invalid(String),
}

/// Everything needed to plan a roadmap.
#[derive(Clone, Debug)]
pub struct PlanRequest {
    pub profile: Profile,
    pub goal: Goal,
    pub gaps: Vec<Gap>,
}

/// Everything needed to write one lesson.
#[derive(Clone, Debug)]
pub struct LessonRequest {
    pub profile: Profile,
    pub unit: Unit,
    pub lesson: LessonPlan,
    pub roadmap_source: Source,
    /// The curated resources Claude may pick from, by id.
    pub resources: Vec<Resource>,
}

/// Everything needed to explain a wrong quiz answer another way.
#[derive(Clone, Debug)]
pub struct ExplainRequest {
    pub profile: Profile,
    pub skill: SkillRef,
    pub lesson_title: String,
    pub cards: Vec<Card>,
    pub question: QuizQuestion,
    /// Index of the option the learner chose.
    pub picked: usize,
}

/// Something that can plan roadmaps, write lessons, suggest skills and
/// explain wrong answers.
pub trait Planner: Send + Sync {
    fn plan_roadmap(
        &self,
        req: &PlanRequest,
    ) -> impl Future<Output = Result<Roadmap, PlanError>> + Send;

    fn write_lesson(
        &self,
        req: &LessonRequest,
    ) -> impl Future<Output = Result<LessonContent, PlanError>> + Send;

    fn suggest_skills(
        &self,
        goal_text: &str,
    ) -> impl Future<Output = Result<Vec<SkillRef>, PlanError>> + Send;

    fn explain(
        &self,
        req: &ExplainRequest,
    ) -> impl Future<Output = Result<Explanation, PlanError>> + Send;
}

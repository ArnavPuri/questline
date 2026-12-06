//! Lesson content: cards, quiz questions and curated resources.
//!
//! Lessons link to resources by id only. The LLM picks an id from
//! `data/resources.json` and never writes a URL; an unknown id shows no link.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub use crate::roadmap::{LessonId, LessonKind, LessonPlan};

const RESOURCES_JSON: &str = include_str!("../../../data/resources.json");
const FALLBACKS_JSON: &str = include_str!("../../../data/fallback_lessons.json");

static RESOURCES: LazyLock<Vec<Resource>> =
    LazyLock::new(|| serde_json::from_str(RESOURCES_JSON).expect("embedded resources are valid"));
static FALLBACKS: LazyLock<Vec<FallbackLesson>> = LazyLock::new(|| {
    serde_json::from_str(FALLBACKS_JSON).expect("embedded fallback lessons are valid")
});

/// One teaching card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub heading: String,
    pub body: String,
    /// How this connects to something the learner already knows.
    pub bridge: Option<String>,
    pub code: Option<String>,
}

/// A multiple-choice question.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuizQuestion {
    pub prompt: String,
    pub options: Vec<String>,
    /// Index into `options`.
    pub correct: usize,
    pub explanation: String,
}

/// What a lesson screen shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LessonContent {
    pub cards: Vec<Card>,
    pub quiz: Vec<QuizQuestion>,
    pub resource_id: Option<String>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum LessonError {
    #[error("the lesson has no cards")]
    NoCards,
    #[error("quiz question {0} needs 2 to 4 options and a correct index among them")]
    BadQuestion(usize),
}

impl LessonContent {
    /// A lesson without a quiz: the learner marks it done.
    pub fn is_checkpoint(&self) -> bool {
        self.quiz.is_empty()
    }

    /// Rejects content the lesson screen can't show properly.
    pub fn validate(&self) -> Result<(), LessonError> {
        if self.cards.is_empty() {
            return Err(LessonError::NoCards);
        }
        match self
            .quiz
            .iter()
            .position(|q| !(2..=4).contains(&q.options.len()) || q.correct >= q.options.len())
        {
            Some(i) => Err(LessonError::BadQuestion(i)),
            None => Ok(()),
        }
    }
}

/// A curated link to official documentation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resource {
    pub id: String,
    /// The skill key this resource teaches.
    pub skill: String,
    pub title: String,
    pub url: String,
    pub minutes: u32,
}

/// Every curated resource.
pub fn builtin_resources() -> Vec<Resource> {
    RESOURCES.clone()
}

/// Curated resources for one skill key.
pub fn resources_for(skill_key: &str) -> Vec<Resource> {
    RESOURCES
        .iter()
        .filter(|r| r.skill == skill_key)
        .cloned()
        .collect()
}

/// A resource by id, if it exists.
pub fn resource(id: &str) -> Option<Resource> {
    RESOURCES.iter().find(|r| r.id == id).cloned()
}

/// A hand-written lesson used when Claude is unavailable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FallbackLesson {
    pub skill: String,
    pub kind: LessonKind,
    pub content: LessonContent,
}

/// Every hand-written fallback lesson.
pub fn builtin_fallbacks() -> Vec<FallbackLesson> {
    FALLBACKS.clone()
}

/// The hand-written lesson for a skill and offline lesson kind, if any.
pub fn fallback_lesson(skill_key: &str, kind: LessonKind) -> Option<LessonContent> {
    FALLBACKS
        .iter()
        .find(|f| f.skill == skill_key && f.kind == kind)
        .map(|f| f.content.clone())
}

/// The last-resort lesson: the plan's objective and a resource to work
/// through, marked done by hand.
pub fn generic_checkpoint(lesson: &LessonPlan, resource: Option<&Resource>) -> LessonContent {
    LessonContent {
        cards: vec![Card {
            heading: lesson.title.clone(),
            body: format!(
                "{} Work through the resource below, then mark this lesson done.",
                lesson.objective
            ),
            bridge: None,
            code: None,
        }],
        quiz: Vec::new(),
        resource_id: resource.map(|r| r.id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::builtin_templates;
    use crate::skill::SkillCatalog;
    use std::collections::HashSet;

    #[test]
    fn every_template_skill_has_a_resource() {
        let c = SkillCatalog::builtin();
        for t in builtin_templates(&c) {
            for r in &t.required {
                for skill in std::iter::once(r.skill.clone()).chain(c.ancestors(&r.skill)) {
                    let key = c.key(&skill);
                    assert!(!resources_for(&key).is_empty(), "no resource for {key}");
                }
            }
        }
    }

    #[test]
    fn resource_urls_are_https_and_ids_unique() {
        let all = builtin_resources();
        let mut ids = HashSet::new();
        for r in &all {
            assert!(r.url.starts_with("https://"), "{}", r.url);
            assert!(ids.insert(r.id.clone()), "duplicate id {}", r.id);
            assert!(r.id.starts_with(&format!("{}-", r.skill)), "{}", r.id);
        }
    }

    #[test]
    fn fallback_lessons_are_valid() {
        let all = builtin_fallbacks();
        assert!(all.len() >= 6);
        for f in &all {
            assert!(
                (3..=4).contains(&f.content.cards.len()),
                "{} {:?}",
                f.skill,
                f.kind
            );
            if f.kind != LessonKind::Checkpoint {
                assert!(
                    (3..=5).contains(&f.content.quiz.len()),
                    "{} {:?}",
                    f.skill,
                    f.kind
                );
            }
            assert!(f.content.validate().is_ok(), "{} {:?}", f.skill, f.kind);
            if let Some(id) = &f.content.resource_id {
                assert!(resource(id).is_some(), "unknown resource {id}");
            }
        }
    }

    #[test]
    fn rust_core_concepts_fallback_exists() {
        assert!(fallback_lesson("c-rust", LessonKind::CoreConcepts).is_some());
        assert!(fallback_lesson("g14", LessonKind::CoreConcepts).is_none());
    }

    #[test]
    fn generic_checkpoint_uses_lesson_title_and_has_no_quiz() {
        let plan = LessonPlan {
            id: LessonId::new("g13", "intro"),
            title: "Docker basics".into(),
            objective: "Run a container.".into(),
            minutes: 10,
            skip_reason: None,
            kind: LessonKind::Ai,
        };
        let res = resources_for("g13");
        let content = generic_checkpoint(&plan, res.first());
        assert_eq!(content.cards.len(), 1);
        assert_eq!(content.cards[0].heading, "Docker basics");
        assert!(content.cards[0].body.starts_with("Run a container."));
        assert!(content.is_checkpoint());
        assert_eq!(content.resource_id, Some(res[0].id.clone()));
    }

    #[test]
    fn quiz_with_out_of_range_answer_is_invalid() {
        let mut content = fallback_lesson("c-rust", LessonKind::CoreConcepts).unwrap();
        content.quiz[0].correct = 9;
        assert!(content.validate().is_err());
    }
}

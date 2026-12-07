//! JSON schemas for Claude's structured outputs, and the wire types they
//! describe. Claude is held to the shape by the schema; the numbers and
//! cross-references are checked here in Rust.

use std::collections::HashMap;

use questline_core::{
    Gap, LessonContent, LessonId, LessonKind, LessonPlan, Resource, Roadmap, SkillCatalog,
    SkillRef, Source, Unit, slug,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::planner::PlanError;

/// Most cards and quiz questions a lesson may have.
const MAX_CARDS: usize = 6;
const MAX_QUESTIONS: usize = 6;

#[derive(Debug, Deserialize)]
pub struct AiRoadmap {
    pub rationale: String,
    pub units: Vec<AiUnit>,
}

#[derive(Debug, Deserialize)]
pub struct AiUnit {
    pub skill_key: String,
    pub title: String,
    pub lessons: Vec<AiLesson>,
}

#[derive(Debug, Deserialize)]
pub struct AiLesson {
    pub slug: String,
    pub title: String,
    pub objective: String,
    pub minutes: u32,
    pub skip_reason: Option<String>,
}

/// Lessons arrive in exactly the shape the app stores.
pub type AiLessonContent = LessonContent;

#[derive(Debug, Deserialize)]
pub struct AiSkills {
    pub skill_keys: Vec<String>,
}

impl AiRoadmap {
    /// Converts to a roadmap, dropping units whose skill key isn't a gap.
    /// `validate_and_repair` does the rest of the checking.
    pub fn into_roadmap(self, catalog: &SkillCatalog, gaps: &[Gap]) -> Roadmap {
        let by_key: HashMap<String, &SkillRef> = gaps
            .iter()
            .map(|g| (catalog.key(&g.skill), &g.skill))
            .collect();
        let units = self
            .units
            .into_iter()
            .filter_map(|u| {
                let skill = (*by_key.get(&u.skill_key)?).clone();
                let lessons = u
                    .lessons
                    .into_iter()
                    .map(|l| {
                        let s = if slug(&l.slug).is_empty() {
                            slug(&l.title)
                        } else {
                            slug(&l.slug)
                        };
                        LessonPlan {
                            id: LessonId::new(&u.skill_key, &s),
                            title: l.title,
                            objective: l.objective,
                            minutes: l.minutes,
                            skip_reason: l.skip_reason.filter(|r| !r.trim().is_empty()),
                            kind: LessonKind::Ai,
                        }
                    })
                    .collect();
                Some(Unit {
                    target: None,
                    skill,
                    title: u.title,
                    lessons,
                })
            })
            .collect();
        let rationale = Some(self.rationale).filter(|r| !r.trim().is_empty());
        Roadmap {
            units,
            rationale,
            source: Source::Ai,
        }
    }
}

impl AiSkills {
    /// The keys that name real skills, deduplicated, in order.
    pub fn into_skills(self, catalog: &SkillCatalog) -> Vec<SkillRef> {
        let mut out: Vec<SkillRef> = Vec::new();
        for skill in self
            .skill_keys
            .iter()
            .filter_map(|k| catalog.resolve_key(k))
        {
            if !matches!(skill, SkillRef::FreeForm(_)) && !out.contains(&skill) {
                out.push(skill);
            }
        }
        out
    }
}

/// Rejects lessons the app can't show well, and clears a resource id that
/// isn't one of the curated ones offered.
pub fn validate_lesson(
    mut c: LessonContent,
    resources: &[Resource],
) -> Result<LessonContent, PlanError> {
    c.validate()
        .map_err(|e| PlanError::Invalid(e.to_string()))?;
    if c.cards.len() > MAX_CARDS {
        return Err(PlanError::Invalid(format!(
            "{} cards, at most {MAX_CARDS}",
            c.cards.len()
        )));
    }
    if c.quiz.len() > MAX_QUESTIONS {
        return Err(PlanError::Invalid(format!(
            "{} questions, at most {MAX_QUESTIONS}",
            c.quiz.len()
        )));
    }
    if let Some(id) = &c.resource_id
        && !resources.iter().any(|r| &r.id == id)
    {
        c.resource_id = None;
    }
    Ok(c)
}

fn object(props: Value) -> Value {
    let required: Vec<String> = props
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

fn nullable_string() -> Value {
    json!({ "type": ["string", "null"] })
}

pub fn roadmap_schema() -> Value {
    let lesson = object(json!({
        "slug": { "type": "string" },
        "title": { "type": "string" },
        "objective": { "type": "string" },
        "minutes": { "type": "integer" },
        "skip_reason": nullable_string(),
    }));
    let unit = object(json!({
        "skill_key": { "type": "string" },
        "title": { "type": "string" },
        "lessons": { "type": "array", "items": lesson },
    }));
    object(json!({
        "rationale": { "type": "string" },
        "units": { "type": "array", "items": unit },
    }))
}

pub fn lesson_schema() -> Value {
    let card = object(json!({
        "heading": { "type": "string" },
        "body": { "type": "string" },
        "bridge": nullable_string(),
        "code": nullable_string(),
    }));
    let question = object(json!({
        "prompt": { "type": "string" },
        "options": { "type": "array", "items": { "type": "string" } },
        "correct": { "type": "integer" },
        "explanation": { "type": "string" },
    }));
    object(json!({
        "cards": { "type": "array", "items": card },
        "quiz": { "type": "array", "items": question },
        "resource_id": nullable_string(),
    }))
}

pub fn skills_schema() -> Value {
    object(json!({
        "skill_keys": { "type": "array", "items": { "type": "string" } },
    }))
}

pub fn explain_schema() -> Value {
    object(json!({
        "text": { "type": "string" },
        "code": nullable_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude::extract_json_text;
    use questline_core::{SkillCatalog, Source, analyze, builtin_templates, resources_for};
    use serde_json::Value;

    const ROADMAP_OK: &str = include_str!("../tests/fixtures/roadmap_ok.json");
    const ROADMAP_BAD_SKILL: &str = include_str!("../tests/fixtures/roadmap_bad_skill.json");
    const LESSON_OK: &str = include_str!("../tests/fixtures/lesson_ok.json");
    const EXPLAIN_OK: &str = include_str!("../tests/fixtures/explain_ok.json");
    const LESSON_BAD_QUIZ: &str = include_str!("../tests/fixtures/lesson_bad_quiz.json");

    fn rust_gaps(c: &SkillCatalog) -> Vec<questline_core::Gap> {
        use questline_core::{KnownSkill, Level, Profile, SkillRef};
        let known = |id, level| KnownSkill {
            skill: SkillRef::Graph(id),
            level,
            years: 2.0,
        };
        let p = Profile {
            known: vec![
                known(75, Level::Expert),
                known(92, Level::Intermediate),
                known(13, Level::Beginner),
            ],
            ..Profile::default()
        };
        let goal = builtin_templates(c)
            .into_iter()
            .find(|t| t.id == "rust-backend")
            .unwrap()
            .to_goal();
        analyze(c, &p, &goal)
    }

    fn parse<T: serde::de::DeserializeOwned>(fixture: &str) -> T {
        serde_json::from_str(&extract_json_text(fixture).unwrap()).unwrap()
    }

    #[test]
    fn roadmap_fixture_converts_with_ai_ids() {
        let c = SkillCatalog::builtin();
        let r = parse::<AiRoadmap>(ROADMAP_OK).into_roadmap(&c, &rust_gaps(&c));
        assert_eq!(r.units.len(), 7);
        assert_eq!(r.source, Source::Ai);
        assert_eq!(r.units[0].lessons[1].id.0, "c-rust/ownership");
        assert_eq!(r.units[0].lessons[1].kind, questline_core::LessonKind::Ai);
        assert!(
            r.units[0].lessons[0]
                .skip_reason
                .as_deref()
                .unwrap()
                .contains("Python")
        );
        assert!(r.rationale.is_some());
    }

    #[test]
    fn roadmap_unknown_skill_key_dropped() {
        let c = SkillCatalog::builtin();
        let r = parse::<AiRoadmap>(ROADMAP_BAD_SKILL).into_roadmap(&c, &rust_gaps(&c));
        let keys: Vec<_> = r.units.iter().map(|u| c.key(&u.skill)).collect();
        assert_eq!(keys, ["c-rust", "c-serde"]);
    }

    #[test]
    fn lesson_fixture_parses_and_validates() {
        let content: LessonContent = parse(LESSON_OK);
        let content = validate_lesson(content, &resources_for("c-rust")).unwrap();
        assert_eq!(content.cards.len(), 3);
        assert_eq!(content.resource_id.as_deref(), Some("c-rust-1"));
        assert!(
            content.cards[0]
                .bridge
                .as_deref()
                .unwrap()
                .starts_with("From Python:")
        );
    }

    #[test]
    fn explain_fixture_parses_and_validates() {
        let e: questline_core::Explanation = parse(EXPLAIN_OK);
        assert!(e.text.starts_with("You expected a crash"));
        assert!(e.code.as_deref().is_some_and(|c| c.contains("s.clone()")));
        assert_eq!(e.validate(), Ok(()));
    }

    #[test]
    fn lesson_with_bad_quiz_is_rejected() {
        let res = resources_for("c-rust");
        let bad: LessonContent = parse(LESSON_BAD_QUIZ);
        assert!(matches!(
            validate_lesson(bad, &res),
            Err(PlanError::Invalid(_))
        ));
        let mut one_option: LessonContent = parse(LESSON_OK);
        one_option.quiz[0].options.truncate(1);
        one_option.quiz[0].correct = 0;
        assert!(matches!(
            validate_lesson(one_option, &res),
            Err(PlanError::Invalid(_))
        ));
        let mut no_cards: LessonContent = parse(LESSON_OK);
        no_cards.cards.clear();
        assert!(matches!(
            validate_lesson(no_cards, &res),
            Err(PlanError::Invalid(_))
        ));
        let mut too_many: LessonContent = parse(LESSON_OK);
        too_many.cards = std::iter::repeat_n(too_many.cards[0].clone(), 7).collect();
        assert!(matches!(
            validate_lesson(too_many, &res),
            Err(PlanError::Invalid(_))
        ));
    }

    #[test]
    fn unknown_resource_id_is_cleared_not_rejected() {
        let mut content: LessonContent = parse(LESSON_OK);
        content.resource_id = Some("https://example.com/made-up".into());
        let content = validate_lesson(content, &resources_for("c-rust")).unwrap();
        assert_eq!(content.resource_id, None);
    }

    fn assert_closed(v: &Value, path: &str) {
        match v {
            Value::Object(m) => {
                if m.get("type") == Some(&Value::String("object".into())) {
                    assert_eq!(
                        m.get("additionalProperties"),
                        Some(&Value::Bool(false)),
                        "{path}"
                    );
                    let props: Vec<_> = m["properties"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .cloned()
                        .collect();
                    let required: Vec<_> = m["required"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r.as_str().unwrap().to_string())
                        .collect();
                    for p in &props {
                        assert!(required.contains(p), "{path}.{p} not required");
                    }
                }
                for (k, child) in m {
                    assert_closed(child, &format!("{path}.{k}"));
                }
            }
            Value::Array(items) => items.iter().for_each(|i| assert_closed(i, path)),
            _ => {}
        }
    }

    #[test]
    fn schemas_forbid_additional_properties() {
        assert_closed(&roadmap_schema(), "roadmap");
        assert_closed(&lesson_schema(), "lesson");
        assert_closed(&skills_schema(), "skills");
        assert_closed(&explain_schema(), "explain");
        assert_eq!(
            explain_schema()["required"],
            serde_json::json!(["code", "text"])
        );
    }
}

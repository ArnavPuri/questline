//! `ClaudePlanner`: the Messages API over raw HTTP (there is no official
//! Rust SDK), with JSON-schema structured outputs.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use questline_core::{Explanation, LessonContent, Roadmap, SkillCatalog, SkillRef};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::planner::{ExplainRequest, LessonRequest, PlanError, PlanRequest, Planner};
use crate::schema::{
    AiRoadmap, AiSkills, explain_schema, lesson_schema, roadmap_schema, skills_schema,
    validate_lesson,
};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const MODEL: &str = "claude-opus-5-5";
const API_VERSION: &str = "2026-10-21";
const BETA: &str = "server-side-fallback-2026-07-01";
const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(2)];

const ROADMAP_PROMPT: &str = include_str!("prompts/roadmap.txt");
const LESSON_PROMPT: &str = include_str!("prompts/lesson.txt");
const SKILLS_PROMPT: &str = include_str!("prompts/skills.txt");
const EXPLAIN_PROMPT: &str = include_str!("prompts/explain.txt");

/// Settings for one kind of call.
struct CallSpec {
    effort: &'static str,
    max_tokens: u32,
    timeout: Duration,
}

const ROADMAP_CALL: CallSpec = CallSpec {
    effort: "medium",
    max_tokens: 16_000,
    timeout: Duration::from_secs(60),
};
const LESSON_CALL: CallSpec = CallSpec {
    effort: "low",
    max_tokens: 8_000,
    timeout: Duration::from_secs(30),
};
const SKILLS_CALL: CallSpec = CallSpec {
    effort: "low",
    max_tokens: 2_000,
    timeout: Duration::from_secs(20),
};

const EXPLAIN_CALL: CallSpec = CallSpec {
    effort: "low",
    max_tokens: 2_000,
    timeout: Duration::from_secs(20),
};

/// Calls Claude. The API key is read from the environment and kept only in
/// memory; it never appears in `Debug` output, errors or logs.
pub struct ClaudePlanner {
    http: reqwest::Client,
    api_key: String,
    catalog: Arc<SkillCatalog>,
}

impl fmt::Debug for ClaudePlanner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClaudePlanner")
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl ClaudePlanner {
    /// Uses `ANTHROPIC_API_KEY`; `MissingKey` if it is unset or empty.
    pub fn from_env(catalog: Arc<SkillCatalog>) -> Result<Self, PlanError> {
        let key = std::env::var("ANTHROPIC_API_KEY").unwrap_or_default();
        Self::with_key(&key, catalog)
    }

    pub fn with_key(api_key: &str, catalog: Arc<SkillCatalog>) -> Result<Self, PlanError> {
        let api_key = api_key.trim();
        if api_key.is_empty() {
            return Err(PlanError::MissingKey);
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| PlanError::Http(e.to_string()))?;
        Ok(Self {
            http,
            api_key: api_key.to_string(),
            catalog,
        })
    }

    /// Sends one request, retrying on 429, 5xx and connection failures, and
    /// returns Claude's JSON text.
    async fn call(
        &self,
        system: &str,
        user: String,
        schema: Value,
        spec: &CallSpec,
    ) -> Result<String, PlanError> {
        let body = build_body(system, &user, schema, spec.effort, spec.max_tokens);
        let mut attempt = 0;
        loop {
            let result = self
                .http
                .post(API_URL)
                .timeout(spec.timeout)
                .header("x-api-key", &self.api_key)
                .header("anthropic-version", API_VERSION)
                .header("anthropic-beta", BETA)
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await;
            let retry = match result {
                Ok(resp) if resp.status().is_success() => {
                    let text = resp.text().await.map_err(map_reqwest)?;
                    return extract_json_text(&text);
                }
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    if !is_retryable(code) {
                        return Err(PlanError::Status(code));
                    }
                    PlanError::Status(code)
                }
                Err(e) if e.is_connect() => map_reqwest(e),
                Err(e) => return Err(map_reqwest(e)),
            };
            match RETRY_DELAYS.get(attempt) {
                Some(delay) => tokio::time::sleep(*delay).await,
                None => return Err(retry),
            }
            attempt += 1;
        }
    }

    async fn call_json<T: DeserializeOwned>(
        &self,
        system: &str,
        user: String,
        schema: Value,
        spec: &CallSpec,
    ) -> Result<T, PlanError> {
        let text = self.call(system, user, schema, spec).await?;
        serde_json::from_str(&text).map_err(|e| PlanError::Parse(e.to_string()))
    }

    fn known_skills(&self, profile: &questline_core::Profile) -> Value {
        profile
            .known
            .iter()
            .map(|k| {
                json!({
                    "name": self.catalog.name(&k.skill).unwrap_or("unknown"),
                    "level": k.level.label(),
                    "years": k.years,
                })
            })
            .collect()
    }

    fn roadmap_user(&self, req: &PlanRequest) -> String {
        let gaps: Vec<Value> = req
            .gaps
            .iter()
            .map(|g| {
                let parent = self.catalog.parent(&g.skill);
                json!({
                    "skill_key": self.catalog.key(&g.skill),
                    "name": self.catalog.name(&g.skill),
                    "parent_name": parent.as_ref().and_then(|p| self.catalog.name(p)),
                    "origin": format!("{:?}", g.origin),
                })
            })
            .collect();
        json!({
            "known_skills": self.known_skills(&req.profile),
            "goal": { "title": req.goal.title, "kind": format!("{:?}", req.goal.kind) },
            "gaps": gaps,
            "daily_minutes": req.profile.daily_minutes,
        })
        .to_string()
    }

    fn lesson_user(&self, req: &LessonRequest) -> String {
        let resources: Vec<Value> = req
            .resources
            .iter()
            .map(|r| json!({ "id": r.id, "title": r.title }))
            .collect();
        json!({
            "known_skills": self.known_skills(&req.profile),
            "goal": req.profile.goal.as_ref().map(|g| g.title.as_str()),
            "unit": self.catalog.name(&req.unit.skill).unwrap_or(&req.unit.title),
            "lesson": { "title": req.lesson.title, "objective": req.lesson.objective, "minutes": req.lesson.minutes },
            "resources": resources,
        })
        .to_string()
    }

    fn explain_user(&self, req: &ExplainRequest) -> String {
        let q = &req.question;
        json!({
            "known_skills": self.known_skills(&req.profile),
            "skill": self.catalog.name(&req.skill),
            "lesson": req.lesson_title,
            "cards": req.cards,
            "question": { "prompt": q.prompt, "options": q.options },
            "picked": q.options.get(req.picked),
            "correct": q.options.get(q.correct),
            "standard_explanation": q.explanation,
        })
        .to_string()
    }

    fn skills_user(&self, goal_text: &str) -> String {
        let catalog: Vec<Value> = self
            .catalog
            .all()
            .map(|(r, name)| json!({ "key": self.catalog.key(&r), "name": name }))
            .collect();
        json!({ "goal_text": goal_text, "catalog": catalog }).to_string()
    }
}

impl Planner for ClaudePlanner {
    async fn plan_roadmap(&self, req: &PlanRequest) -> Result<Roadmap, PlanError> {
        let ai: AiRoadmap = self
            .call_json(
                ROADMAP_PROMPT,
                self.roadmap_user(req),
                roadmap_schema(),
                &ROADMAP_CALL,
            )
            .await?;
        Ok(ai.into_roadmap(&self.catalog, &req.gaps))
    }

    async fn write_lesson(&self, req: &LessonRequest) -> Result<LessonContent, PlanError> {
        let content: LessonContent = self
            .call_json(
                LESSON_PROMPT,
                self.lesson_user(req),
                lesson_schema(),
                &LESSON_CALL,
            )
            .await?;
        validate_lesson(content, &req.resources)
    }

    async fn suggest_skills(&self, goal_text: &str) -> Result<Vec<SkillRef>, PlanError> {
        let ai: AiSkills = self
            .call_json(
                SKILLS_PROMPT,
                self.skills_user(goal_text),
                skills_schema(),
                &SKILLS_CALL,
            )
            .await?;
        let skills = ai.into_skills(&self.catalog);
        if skills.is_empty() {
            return Err(PlanError::Invalid("no known skill keys".into()));
        }
        Ok(skills)
    }

    async fn explain(&self, req: &ExplainRequest) -> Result<Explanation, PlanError> {
        self.call_json(
            EXPLAIN_PROMPT,
            self.explain_user(req),
            explain_schema(),
            &EXPLAIN_CALL,
        )
        .await
    }
}

/// The Messages API request body. No `thinking` field: adaptive thinking
/// is the default for this model.
pub(crate) fn build_body(
    system: &str,
    user: &str,
    schema: Value,
    effort: &str,
    max_tokens: u32,
) -> Value {
    json!({
        "model": MODEL,
        "max_tokens": max_tokens,
        "system": system,
        "messages": [{ "role": "user", "content": user }],
        "fallbacks": "default",
        "output_config": {
            "effort": effort,
            "format": { "type": "json_schema", "schema": schema },
        },
    })
}

#[derive(Deserialize)]
struct ApiResponse {
    #[serde(default)]
    content: Vec<ContentBlock>,
    stop_reason: Option<String>,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

/// Claude's JSON text from a response body. A refusal or a truncated answer
/// is an error even when some text came back.
pub(crate) fn extract_json_text(body: &str) -> Result<String, PlanError> {
    let resp: ApiResponse =
        serde_json::from_str(body).map_err(|e| PlanError::Parse(e.to_string()))?;
    match resp.stop_reason.as_deref() {
        Some("refusal") => return Err(PlanError::Refusal),
        Some("max_tokens") => return Err(PlanError::Truncated),
        _ => {}
    }
    let text: String = resp
        .content
        .into_iter()
        .filter(|b| b.kind == "text")
        .filter_map(|b| b.text)
        .collect();
    if text.trim().is_empty() {
        return Err(PlanError::Parse("no text in the response".into()));
    }
    Ok(text)
}

pub(crate) fn is_retryable(status: u16) -> bool {
    status == 429 || (500..600).contains(&status)
}

fn map_reqwest(e: reqwest::Error) -> PlanError {
    if e.is_timeout() {
        PlanError::Timeout
    } else {
        PlanError::Http(e.without_url().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const REFUSAL: &str = include_str!("../tests/fixtures/refusal.json");
    const MAX_TOKENS: &str = include_str!("../tests/fixtures/max_tokens.json");
    const LESSON_OK: &str = include_str!("../tests/fixtures/lesson_ok.json");

    #[test]
    fn body_has_model_fallbacks_effort_and_schema() {
        let b = build_body("s", "u", json!({"type": "object"}), "low", 8000);
        assert_eq!(b["model"], "claude-opus-5-5");
        assert_eq!(b["fallbacks"], "default");
        assert_eq!(b["max_tokens"], 8000);
        assert_eq!(b["system"], "s");
        assert_eq!(b["messages"][0]["role"], "user");
        assert_eq!(b["messages"][0]["content"], "u");
        assert_eq!(b["output_config"]["effort"], "low");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(b["output_config"]["format"]["schema"]["type"], "object");
        assert!(b.get("thinking").is_none());
    }

    #[test]
    fn refusal_stop_reason_is_error() {
        assert!(matches!(
            extract_json_text(REFUSAL),
            Err(PlanError::Refusal)
        ));
    }

    #[test]
    fn max_tokens_stop_reason_is_error() {
        assert!(matches!(
            extract_json_text(MAX_TOKENS),
            Err(PlanError::Truncated)
        ));
    }

    #[test]
    fn text_blocks_are_extracted() {
        let text = extract_json_text(LESSON_OK).unwrap();
        assert!(text.starts_with('{') && text.contains("\"cards\""));
    }

    #[test]
    fn empty_or_broken_body_is_parse_error() {
        assert!(matches!(
            extract_json_text("not json"),
            Err(PlanError::Parse(_))
        ));
        let empty = r#"{"content":[],"stop_reason":"end_turn"}"#;
        assert!(matches!(extract_json_text(empty), Err(PlanError::Parse(_))));
    }

    #[test]
    fn missing_key_is_reported() {
        assert!(matches!(
            ClaudePlanner::with_key("  ", Arc::new(SkillCatalog::builtin())),
            Err(PlanError::MissingKey)
        ));
    }

    #[test]
    fn explain_request_names_the_mistake_and_the_background() {
        use questline_core::{Card, KnownSkill, Level, Profile, QuizQuestion};
        let planner =
            ClaudePlanner::with_key("test-value", Arc::new(SkillCatalog::builtin())).unwrap();
        let mut req = ExplainRequest {
            profile: Profile {
                known: vec![KnownSkill {
                    skill: SkillRef::Graph(75),
                    level: Level::Expert,
                    years: 6.0,
                }],
                ..Profile::default()
            },
            skill: SkillRef::Custom("c-rust".into()),
            lesson_title: "Ownership".into(),
            cards: vec![Card {
                heading: "One owner".into(),
                body: "b".into(),
                bridge: None,
                code: None,
            }],
            question: QuizQuestion {
                prompt: "What happens?".into(),
                options: vec!["Runtime panic".into(), "Compile error".into()],
                correct: 1,
                explanation: "s moved".into(),
            },
            picked: 0,
        };
        let v: Value = serde_json::from_str(&planner.explain_user(&req)).unwrap();
        assert_eq!(v["picked"], "Runtime panic");
        assert_eq!(v["correct"], "Compile error");
        assert_eq!(v["known_skills"][0]["name"], "Python");
        assert_eq!(v["skill"], "Rust");
        assert_eq!(v["lesson"], "Ownership");
        assert_eq!(v["cards"][0]["heading"], "One owner");
        assert_eq!(v["question"]["prompt"], "What happens?");
        assert_eq!(v["standard_explanation"], "s moved");
        req.picked = 9; // must not panic
        let v: Value = serde_json::from_str(&planner.explain_user(&req)).unwrap();
        assert!(v["picked"].is_null());
    }

    #[test]
    fn retryable_statuses() {
        assert!(is_retryable(429) && is_retryable(500) && is_retryable(529));
        assert!(!is_retryable(400) && !is_retryable(401));
    }
}

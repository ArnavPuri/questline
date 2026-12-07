//! A planner wrapper that validates every answer and never fails.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use questline_core::{
    Explanation, LessonContent, LessonKind, Roadmap, SkillCatalog, SkillRef, Source,
    fallback_explanation, fallback_lesson, generic_checkpoint, match_keywords, offline_roadmap,
    validate_and_repair,
};

use crate::planner::{ExplainRequest, LessonRequest, PlanRequest, Planner};

/// A result that always has a value, plus who produced it and, when the
/// fallback ran, why.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned<T> {
    pub value: T,
    pub source: Source,
    pub error: Option<String>,
}

impl<T> Planned<T> {
    fn ai(value: T) -> Self {
        Self {
            value,
            source: Source::Ai,
            error: None,
        }
    }

    fn offline(value: T, error: String) -> Self {
        Self {
            value,
            source: Source::Offline,
            error: Some(error),
        }
    }
}

/// Wraps an optional primary planner (Claude). Every answer is validated,
/// and any failure, including AI being switched off or no key, returns the
/// offline result instead.
pub struct ResilientPlanner<P: Planner> {
    primary: Option<P>,
    catalog: Arc<SkillCatalog>,
    ai_enabled: Arc<AtomicBool>,
}

impl<P: Planner> ResilientPlanner<P> {
    pub fn new(primary: Option<P>, catalog: Arc<SkillCatalog>, ai_enabled: bool) -> Self {
        Self {
            primary,
            catalog,
            ai_enabled: Arc::new(AtomicBool::new(ai_enabled)),
        }
    }

    pub fn set_ai_enabled(&self, on: bool) {
        self.ai_enabled.store(on, Ordering::Relaxed);
    }

    pub fn ai_enabled(&self) -> bool {
        self.ai_enabled.load(Ordering::Relaxed)
    }

    pub fn has_key(&self) -> bool {
        self.primary.is_some()
    }

    pub fn catalog(&self) -> &SkillCatalog {
        &self.catalog
    }

    /// The primary planner if it may be called, or why it may not.
    fn primary(&self) -> Result<&P, String> {
        if !self.ai_enabled() {
            return Err("AI is off".into());
        }
        self.primary.as_ref().ok_or_else(|| "No API key".into())
    }

    /// Claude's roadmap, validated and repaired, or the offline roadmap.
    pub async fn plan_roadmap(&self, req: PlanRequest) -> Planned<Roadmap> {
        // Nothing to learn is a valid, finished roadmap: no call, no error.
        if req.gaps.is_empty() {
            let empty = Roadmap {
                units: Vec::new(),
                rationale: None,
                source: Source::Offline,
            };
            return Planned {
                value: empty,
                source: Source::Offline,
                error: None,
            };
        }
        let attempt = async {
            let primary = self.primary()?;
            let draft = primary
                .plan_roadmap(&req)
                .await
                .map_err(|e| e.to_string())?;
            validate_and_repair(&self.catalog, &req.goal, &req.gaps, draft)
                .map_err(|e| format!("Claude's plan was unusable: {e}"))
        };
        match attempt.await {
            Ok(roadmap) => Planned::ai(roadmap),
            Err(e) => Planned::offline(offline_roadmap(&self.catalog, &req.goal, &req.gaps), e),
        }
    }

    /// Claude's lesson, validated, or a fallback (see `fallback_lesson`).
    pub async fn write_lesson(&self, req: LessonRequest) -> Planned<LessonContent> {
        let attempt = async {
            let primary = self.primary()?;
            let mut content = primary
                .write_lesson(&req)
                .await
                .map_err(|e| e.to_string())?;
            content
                .validate()
                .map_err(|e| format!("Claude's lesson was unusable: {e}"))?;
            if let Some(id) = &content.resource_id
                && !req.resources.iter().any(|r| &r.id == id)
            {
                content.resource_id = None;
            }
            Ok::<_, String>(content)
        };
        match attempt.await {
            Ok(content) => Planned::ai(content),
            Err(e) => Planned::offline(self.fallback_lesson(&req), e),
        }
    }

    /// Template lessons (from the offline planner, even inside an AI
    /// roadmap) use the hand-written lesson when there is one; Claude's
    /// lessons get a checkpoint built from their own title and objective.
    fn fallback_lesson(&self, req: &LessonRequest) -> LessonContent {
        let prewritten = match req.lesson.kind {
            LessonKind::Ai => None,
            kind => fallback_lesson(&self.catalog.key(&req.unit.skill), kind),
        };
        prewritten.unwrap_or_else(|| generic_checkpoint(&req.lesson, req.resources.first()))
    }

    /// Skills Claude thinks a free-text goal needs, or keyword matches.
    pub async fn suggest_skills(&self, goal_text: &str) -> Planned<Vec<SkillRef>> {
        let attempt = async {
            let primary = self.primary()?;
            primary
                .suggest_skills(goal_text)
                .await
                .map_err(|e| e.to_string())
        };
        match attempt.await {
            Ok(skills) => Planned::ai(skills),
            Err(e) => Planned::offline(match_keywords(&self.catalog, goal_text), e),
        }
    }

    /// Claude's new explanation of a wrong answer, or the lesson card that
    /// fits the question best.
    pub async fn explain(&self, req: ExplainRequest) -> Planned<Explanation> {
        let attempt = async {
            let primary = self.primary()?;
            let explanation = primary.explain(&req).await.map_err(|e| e.to_string())?;
            explanation
                .validate()
                .map_err(|e| format!("Claude's answer was unusable: {e}"))?;
            Ok::<_, String>(explanation)
        };
        match attempt.await {
            Ok(explanation) => Planned::ai(explanation),
            Err(e) => Planned::offline(fallback_explanation(&req.cards, &req.question), e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::PlanError;
    use questline_core::{
        Goal, KnownSkill, LessonKind, Level, Profile, SkillRef, Unit, analyze, builtin_templates,
        offline_roadmap,
    };
    use std::sync::atomic::AtomicUsize;

    enum MockMode {
        Ok,
        Fail(PlanError),
        InvalidRoadmap,
        ExplainsWith(&'static str),
    }

    struct MockPlanner {
        mode: MockMode,
        calls: Arc<AtomicUsize>,
    }

    fn fail_copy(e: &PlanError) -> PlanError {
        match e {
            PlanError::Timeout => PlanError::Timeout,
            PlanError::Status(s) => PlanError::Status(*s),
            PlanError::Refusal => PlanError::Refusal,
            PlanError::Truncated => PlanError::Truncated,
            other => PlanError::Parse(other.to_string()),
        }
    }

    impl Planner for MockPlanner {
        async fn plan_roadmap(&self, req: &PlanRequest) -> Result<Roadmap, PlanError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.mode {
                MockMode::Ok | MockMode::ExplainsWith(_) => {
                    let c = SkillCatalog::builtin();
                    let mut r = offline_roadmap(&c, &req.goal, &req.gaps);
                    r.source = Source::Ai;
                    r.rationale = Some("Rust first".into());
                    Ok(r)
                }
                MockMode::Fail(e) => Err(fail_copy(e)),
                MockMode::InvalidRoadmap => {
                    let mut r = offline_roadmap(&SkillCatalog::builtin(), &req.goal, &req.gaps);
                    r.source = Source::Ai;
                    r.units[0].lessons.clear();
                    Ok(r)
                }
            }
        }

        async fn write_lesson(&self, req: &LessonRequest) -> Result<LessonContent, PlanError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.mode {
                MockMode::Fail(e) => Err(fail_copy(e)),
                _ => Ok(LessonContent {
                    cards: vec![questline_core::Card {
                        heading: req.lesson.title.clone(),
                        body: "AI body".into(),
                        bridge: None,
                        code: None,
                    }],
                    quiz: vec![],
                    resource_id: Some("made-up-id".into()),
                }),
            }
        }

        async fn suggest_skills(&self, _goal_text: &str) -> Result<Vec<SkillRef>, PlanError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.mode {
                MockMode::Fail(e) => Err(fail_copy(e)),
                _ => Ok(vec![SkillRef::Custom("c-axum".into())]),
            }
        }

        async fn explain(&self, _req: &ExplainRequest) -> Result<Explanation, PlanError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.mode {
                MockMode::Fail(e) => Err(fail_copy(e)),
                MockMode::ExplainsWith(text) => Ok(Explanation {
                    text: (*text).into(),
                    code: None,
                }),
                _ => unreachable!("explain tests set the answer"),
            }
        }
    }

    fn resilient(mode: MockMode, ai: bool) -> (ResilientPlanner<MockPlanner>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let mock = MockPlanner {
            mode,
            calls: calls.clone(),
        };
        (
            ResilientPlanner::new(Some(mock), Arc::new(SkillCatalog::builtin()), ai),
            calls,
        )
    }

    fn python_dev() -> Profile {
        let known = |id, level| KnownSkill {
            skill: SkillRef::Graph(id),
            level,
            years: 2.0,
        };
        Profile {
            name: "Sam".into(),
            known: vec![
                known(75, Level::Expert),
                known(92, Level::Intermediate),
                known(13, Level::Beginner),
            ],
            goal: None,
            daily_minutes: 20,
        }
    }

    fn rust_goal() -> Goal {
        let c = SkillCatalog::builtin();
        builtin_templates(&c)
            .into_iter()
            .find(|t| t.id == "rust-backend")
            .unwrap()
            .to_goal()
    }

    fn plan_request() -> PlanRequest {
        let c = SkillCatalog::builtin();
        let goal = rust_goal();
        let gaps = analyze(&c, &python_dev(), &goal);
        PlanRequest {
            profile: python_dev(),
            goal,
            gaps,
        }
    }

    fn lesson_request(source: Source) -> LessonRequest {
        let c = SkillCatalog::builtin();
        let req = plan_request();
        let unit: Unit = offline_roadmap(&c, &req.goal, &req.gaps).units.remove(0);
        let mut lesson = unit.lessons[0].clone();
        if source == Source::Ai {
            lesson.title = "Ownership for Pythonistas".into();
            lesson.kind = LessonKind::Ai;
        }
        LessonRequest {
            profile: python_dev(),
            unit,
            lesson,
            roadmap_source: source,
            resources: questline_core::resources_for("c-rust"),
        }
    }

    fn explain_request() -> ExplainRequest {
        let lesson = fallback_lesson("c-rust", LessonKind::CoreConcepts).unwrap();
        ExplainRequest {
            profile: python_dev(),
            skill: SkillRef::Custom("c-rust".into()),
            lesson_title: "Core concepts".into(),
            question: lesson.quiz[0].clone(),
            picked: (lesson.quiz[0].correct + 1) % lesson.quiz[0].options.len(),
            cards: lesson.cards,
        }
    }

    async fn planned(e: PlanError) -> Planned<Roadmap> {
        resilient(MockMode::Fail(e), true)
            .0
            .plan_roadmap(plan_request())
            .await
    }

    #[tokio::test]
    async fn ok_primary_returns_ai_source() {
        let (p, calls) = resilient(MockMode::Ok, true);
        let r = p.plan_roadmap(plan_request()).await;
        assert_eq!(r.source, Source::Ai);
        assert!(r.error.is_none());
        assert_eq!(r.value.rationale.as_deref(), Some("Rust first"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn each_failure_kind_falls_back_to_offline() {
        for e in [
            PlanError::Timeout,
            PlanError::Status(529),
            PlanError::Refusal,
            PlanError::Truncated,
            PlanError::Parse("x".into()),
        ] {
            let p = planned(e).await;
            assert_eq!(p.source, Source::Offline);
            assert!(p.error.is_some());
            assert_eq!(p.value.units.len(), 7);
        }
    }

    #[tokio::test]
    async fn invalid_ai_roadmap_falls_back() {
        let (p, _) = resilient(MockMode::InvalidRoadmap, true);
        let r = p.plan_roadmap(plan_request()).await;
        assert_eq!(r.source, Source::Offline);
        assert!(r.error.unwrap().contains("no lessons"));
    }

    #[tokio::test]
    async fn disabled_ai_never_calls_primary() {
        let (p, calls) = resilient(MockMode::Ok, false);
        let r = p.plan_roadmap(plan_request()).await;
        let l = p.write_lesson(lesson_request(Source::Ai)).await;
        let s = p.suggest_skills("axum").await;
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(r.error.as_deref(), Some("AI is off"));
        assert_eq!(
            (r.source, l.source, s.source),
            (Source::Offline, Source::Offline, Source::Offline)
        );
        p.set_ai_enabled(true);
        assert!(p.ai_enabled());
        p.plan_roadmap(plan_request()).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn missing_primary_reports_no_key() {
        let p = ResilientPlanner::<MockPlanner>::new(None, Arc::new(SkillCatalog::builtin()), true);
        assert!(!p.has_key());
        let r = p.plan_roadmap(plan_request()).await;
        assert_eq!(r.error.as_deref(), Some("No API key"));
    }

    #[tokio::test]
    async fn ai_lesson_failure_gives_generic_checkpoint_with_ai_title() {
        let (p, _) = resilient(MockMode::Fail(PlanError::Timeout), true);
        let l = p.write_lesson(lesson_request(Source::Ai)).await;
        assert_eq!(l.source, Source::Offline);
        assert_eq!(l.value.cards[0].heading, "Ownership for Pythonistas");
        assert!(l.value.quiz.is_empty());
        assert_eq!(l.value.resource_id.as_deref(), Some("c-rust-1"));
    }

    #[tokio::test]
    async fn offline_lesson_failure_uses_prewritten_when_available() {
        let (p, _) = resilient(MockMode::Fail(PlanError::Status(500)), true);
        let l = p.write_lesson(lesson_request(Source::Offline)).await;
        assert_eq!(l.source, Source::Offline);
        assert!(!l.value.quiz.is_empty());
    }

    #[tokio::test]
    async fn ai_lesson_with_unknown_resource_drops_link() {
        let (p, _) = resilient(MockMode::Ok, true);
        let l = p.write_lesson(lesson_request(Source::Ai)).await;
        assert_eq!(l.source, Source::Ai);
        assert_eq!(l.value.resource_id, None);
    }

    #[tokio::test]
    async fn empty_gaps_return_empty_roadmap_without_calling_claude() {
        for ai in [true, false] {
            let (p, calls) = resilient(MockMode::Ok, ai);
            let mut req = plan_request();
            req.gaps.clear();
            let r = p.plan_roadmap(req).await;
            assert!(r.value.units.is_empty());
            assert_eq!(r.error, None);
            assert_eq!(calls.load(Ordering::SeqCst), 0);
        }
    }

    #[tokio::test]
    async fn template_lesson_on_ai_roadmap_uses_prewritten_fallback() {
        // An offline unit merged into an AI roadmap keeps its template kind.
        let (p, _) = resilient(MockMode::Fail(PlanError::Timeout), true);
        let mut req = lesson_request(Source::Offline);
        req.roadmap_source = Source::Ai;
        let l = p.write_lesson(req).await;
        assert_eq!(l.source, Source::Offline);
        assert!(
            !l.value.quiz.is_empty(),
            "expected the hand-written c-rust lesson"
        );
    }

    #[tokio::test]
    async fn explanation_from_claude_is_used() {
        let (p, _) = resilient(MockMode::ExplainsWith("Think of it as a move."), true);
        let e = p.explain(explain_request()).await;
        assert_eq!(e.value.text, "Think of it as a move.");
        assert_eq!((e.source, e.error), (Source::Ai, None));
    }

    #[tokio::test]
    async fn failed_explanation_falls_back_to_a_lesson_card() {
        let req = explain_request();
        let card = fallback_explanation(&req.cards, &req.question);
        for e in [
            PlanError::Timeout,
            PlanError::Status(529),
            PlanError::Refusal,
            PlanError::Truncated,
            PlanError::Parse("x".into()),
        ] {
            let reason = e.to_string();
            let (p, _) = resilient(MockMode::Fail(e), true);
            let got = p.explain(req.clone()).await;
            assert_eq!(
                (got.source, &got.value),
                (Source::Offline, &card),
                "{reason}"
            );
            assert!(got.error.is_some(), "{reason}");
        }
    }

    #[tokio::test]
    async fn explanation_with_a_link_or_no_text_is_rejected() {
        for (text, why) in [("Read https://x.dev", "link"), (" ", "empty")] {
            let (p, _) = resilient(MockMode::ExplainsWith(text), true);
            let e = p.explain(explain_request()).await;
            assert_eq!(e.source, Source::Offline);
            assert!(e.error.unwrap().contains(why));
        }
    }

    #[tokio::test]
    async fn explanation_with_ai_off_never_calls_claude() {
        let (p, calls) = resilient(MockMode::ExplainsWith("x"), false);
        let e = p.explain(explain_request()).await;
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            (e.source, e.error.as_deref()),
            (Source::Offline, Some("AI is off"))
        );
    }

    #[tokio::test]
    async fn suggest_skills_falls_back_to_keywords() {
        let (p, _) = resilient(MockMode::Fail(PlanError::Timeout), true);
        let s = p.suggest_skills("Ship a Kubernetes service on AWS").await;
        assert_eq!(s.source, Source::Offline);
        assert!(s.value.contains(&SkillRef::Graph(88)) && s.value.contains(&SkillRef::Graph(17)));
    }
}

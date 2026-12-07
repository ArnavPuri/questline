//! Live check against the Claude API.
//!
//! Run with: `ANTHROPIC_API_KEY=… cargo run -p questline-llm --example smoke`
//!
//! Plans the demo roadmap (a Python developer aiming for Rust backend work),
//! writes the first lesson that isn't skipped, then explains a wrong answer
//! to its first question. Prints what came back
//! and how long each call took. The key is never printed.

use std::sync::Arc;
use std::time::Instant;

use questline_core::{
    KnownSkill, Level, Profile, SkillCatalog, SkillRef, analyze, builtin_templates, resources_for,
};
use questline_llm::{ClaudePlanner, ExplainRequest, LessonRequest, PlanRequest, Planner};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(SkillCatalog::builtin());
    let planner = ClaudePlanner::from_env(catalog.clone())?;

    let known = |id, level, years| KnownSkill {
        skill: SkillRef::Graph(id),
        level,
        years,
    };
    let goal = builtin_templates(&catalog)
        .into_iter()
        .find(|t| t.id == "rust-backend")
        .ok_or("rust-backend template missing")?
        .to_goal();
    let profile = Profile {
        name: "Demo".into(),
        known: vec![
            known(75, Level::Expert, 6.0),
            known(92, Level::Intermediate, 3.0),
            known(13, Level::Beginner, 1.0),
        ],
        goal: Some(goal.clone()),
        daily_minutes: 20,
    };
    let gaps = analyze(&catalog, &profile, &goal);

    let started = Instant::now();
    let roadmap = planner
        .plan_roadmap(&PlanRequest {
            profile: profile.clone(),
            goal,
            gaps,
        })
        .await?;
    println!("roadmap in {:.1?}", started.elapsed());
    if let Some(r) = &roadmap.rationale {
        println!("rationale: {r}");
    }
    for unit in &roadmap.units {
        println!("\n{} ({})", unit.title, catalog.key(&unit.skill));
        for l in &unit.lessons {
            let skip = l
                .skip_reason
                .as_deref()
                .map(|r| format!("  [skip: {r}]"))
                .unwrap_or_default();
            println!("  {:>2} min  {}{skip}", l.minutes, l.title);
        }
    }

    let (unit, lesson) = roadmap
        .units
        .iter()
        .find_map(|u| {
            u.lessons
                .iter()
                .find(|l| l.skip_reason.is_none())
                .map(|l| (u, l))
        })
        .ok_or("no lesson to write")?;
    let req = LessonRequest {
        profile,
        unit: unit.clone(),
        lesson: lesson.clone(),
        roadmap_source: roadmap.source,
        resources: resources_for(&catalog.key(&unit.skill)),
    };
    let started = Instant::now();
    let content = planner.write_lesson(&req).await?;
    println!("\nlesson \"{}\" in {:.1?}", lesson.title, started.elapsed());
    for card in &content.cards {
        println!("  card: {}", card.heading);
        if let Some(b) = &card.bridge {
            println!("        {b}");
        }
    }
    println!(
        "  {} quiz questions, resource {:?}",
        content.quiz.len(),
        content.resource_id
    );

    let question = content.quiz.first().ok_or("no quiz question")?.clone();
    let picked = (question.correct + 1) % question.options.len();
    println!(
        "\nquestion: {}\npicked: {}",
        question.prompt, question.options[picked]
    );
    let started = Instant::now();
    let explanation = planner
        .explain(&ExplainRequest {
            profile: req.profile,
            skill: req.unit.skill,
            lesson_title: req.lesson.title,
            cards: content.cards,
            question,
            picked,
        })
        .await?;
    explanation.validate()?;
    println!(
        "explained in {:.1?}: {}",
        started.elapsed(),
        explanation.text
    );
    if let Some(code) = &explanation.code {
        println!("{code}");
    }
    Ok(())
}

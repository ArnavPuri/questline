//! App-wide state, shared through Dioxus context.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{Duration, Local, NaiveDate};
use dioxus::prelude::*;
use questline_core::{
    DayCheck, GameState, Gap, Goal, GoalKind, LessonContent, LessonId, Profile, Progress, Roadmap,
    SkillCatalog, grown_profile, merge_new_units, new_gap_skills, resources_for,
};
use questline_llm::{ClaudePlanner, LessonRequest, PlanRequest, Planned, ResilientPlanner};
use serde::{Deserialize, Serialize};

use crate::store::{DocKey, Store, StoreError};

/// User settings. Deliberately has no API key field: the key lives only in
/// the environment and in memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub ai_enabled: bool,
    /// Days added to the real date, for demoing streaks.
    pub day_offset: i64,
}

/// Lessons being written right now. Holding the `InFlightGuard` marks a
/// lesson as in flight; dropping it (including when its task is dropped)
/// clears the mark, so a lesson can never get stuck as "writing".
#[derive(Clone, Default)]
pub struct InFlight(Rc<RefCell<HashSet<LessonId>>>);

pub struct InFlightGuard {
    set: InFlight,
    id: LessonId,
}

impl InFlight {
    /// Marks `id` as in flight, or `None` if someone else is writing it.
    pub fn begin(&self, id: &LessonId) -> Option<InFlightGuard> {
        self.0
            .borrow_mut()
            .insert(id.clone())
            .then(|| InFlightGuard {
                set: self.clone(),
                id: id.clone(),
            })
    }

    pub fn contains(&self, id: &LessonId) -> bool {
        self.0.borrow().contains(id)
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.set.0.borrow_mut().remove(&self.id);
    }
}

/// The settings to write to disk. When `QUESTLINE_LLM=off` forced AI off,
/// the learner's own saved choice is written back instead of the forced one.
pub fn settings_to_save(current: &Settings, forced_off_saved: Option<bool>) -> Settings {
    match forced_off_saved {
        Some(saved) => Settings {
            ai_enabled: saved,
            ..current.clone()
        },
        None => current.clone(),
    }
}

/// App-wide signals live in the root scope, because background tasks
/// (lesson prefetches) run there and outlive any one screen.
fn root_signal<T: 'static>(value: T) -> Signal<T> {
    Signal::new_in_scope(value, ScopeId::ROOT)
}

/// Everything loaded from the store at startup.
#[derive(Default)]
struct Docs {
    profile: Option<Profile>,
    gaps: Vec<Gap>,
    roadmap: Option<Roadmap>,
    progress: Progress,
    game: GameState,
    settings: Option<Settings>,
}

fn load_docs(store: &Store) -> Result<Docs, StoreError> {
    Ok(Docs {
        profile: store.load(DocKey::Profile)?,
        gaps: store.load(DocKey::Gaps)?.unwrap_or_default(),
        roadmap: store.load(DocKey::Roadmap)?,
        progress: store.load(DocKey::Progress)?.unwrap_or_default(),
        game: store.load(DocKey::Game)?.unwrap_or_default(),
        settings: store.load(DocKey::Settings)?,
    })
}

/// Shared app state. Signals are cheap handles; clone freely.
#[derive(Clone)]
pub struct AppState {
    pub profile: Signal<Option<Profile>>,
    pub gaps: Signal<Vec<Gap>>,
    pub roadmap: Signal<Option<Roadmap>>,
    pub progress: Signal<Progress>,
    pub game: Signal<GameState>,
    pub settings: Signal<Settings>,
    pub store: Rc<Store>,
    pub planner: Arc<ResilientPlanner<ClaudePlanner>>,
    pub catalog: Arc<SkillCatalog>,
    /// Why the last AI call fell back offline, shown in the offline banner.
    pub last_error: Signal<Option<String>>,
    /// Set when saving fails, shown as a toast.
    pub save_error: Signal<Option<String>>,
    /// Set when saved data couldn't be read: the app offers to start over.
    pub corrupt: Signal<Option<String>>,
    /// Lessons Claude is writing right now.
    pub writing: InFlight,
    /// The saved AI choice when `QUESTLINE_LLM=off` forced AI off this run.
    pub forced_off_saved: Option<bool>,
    /// The result of the last streak check, shown on the welcome-back screen.
    pub day_check: Signal<Option<DayCheck>>,
}

impl AppState {
    /// Opens the store, loads saved data and builds the planner.
    pub fn boot() -> Self {
        let catalog = Arc::new(SkillCatalog::builtin());
        let (store, open_error) = match Store::open(&Store::default_path()) {
            Ok(s) => (s, None),
            Err(e) => (
                Store::open_in_memory().expect("an in-memory SQLite database always opens"),
                Some(format!(
                    "Couldn't open saved data ({e}). Progress won't be saved."
                )),
            ),
        };
        let (docs, corrupt) = match load_docs(&store) {
            Ok(d) => (d, None),
            Err(e) => (Docs::default(), Some(e.to_string())),
        };
        let forced_off = std::env::var("QUESTLINE_LLM").is_ok_and(|v| v == "off");
        let mut settings = docs.settings.unwrap_or(Settings {
            ai_enabled: true,
            day_offset: 0,
        });
        let forced_off_saved = forced_off.then_some(settings.ai_enabled);
        if forced_off {
            settings.ai_enabled = false;
        }
        let primary = ClaudePlanner::from_env(catalog.clone()).ok();
        let planner = Arc::new(ResilientPlanner::new(
            primary,
            catalog.clone(),
            settings.ai_enabled,
        ));
        Self {
            profile: root_signal(docs.profile),
            gaps: root_signal(docs.gaps),
            roadmap: root_signal(docs.roadmap),
            progress: root_signal(docs.progress),
            game: root_signal(docs.game),
            settings: root_signal(settings),
            store: Rc::new(store),
            planner,
            catalog,
            last_error: root_signal(None),
            save_error: root_signal(open_error),
            corrupt: root_signal(corrupt),
            writing: InFlight::default(),
            forced_off_saved,
            day_check: root_signal(None),
        }
    }

    /// Today, shifted by the demo day offset.
    pub fn today(&self) -> NaiveDate {
        let offset = self.settings.peek().day_offset;
        let real = Local::now().date_naive();
        real.checked_add_signed(Duration::days(offset))
            .unwrap_or(real)
    }

    /// Daily minutes from the profile, or the default.
    pub fn daily_minutes(&self) -> u32 {
        self.profile
            .peek()
            .as_ref()
            .map_or(questline_core::profile::DEFAULT_DAILY_MINUTES, |p| {
                p.daily_minutes
            })
    }

    /// The profile including skills learned on the path, for Claude.
    pub fn grown_profile(&self) -> Profile {
        let profile = self.profile.peek().clone().unwrap_or_default();
        match self.roadmap.peek().as_ref() {
            Some(r) => grown_profile(&profile, r, &self.progress.peek()),
            None => profile,
        }
    }

    /// Saves every document. Failures surface as a toast, never a crash.
    pub fn persist(&self) {
        let result = (|| {
            if let Some(p) = self.profile.peek().as_ref() {
                self.store.save(DocKey::Profile, p)?;
            }
            if let Some(r) = self.roadmap.peek().as_ref() {
                self.store.save(DocKey::Roadmap, r)?;
            }
            self.store.save(DocKey::Gaps, &*self.gaps.peek())?;
            self.store.save(DocKey::Progress, &*self.progress.peek())?;
            self.store.save(DocKey::Game, &*self.game.peek())?;
            let settings = settings_to_save(&self.settings.peek(), self.forced_off_saved);
            self.store.save(DocKey::Settings, &settings)
        })();
        let mut save_error = self.save_error;
        if let Err(e) = result {
            eprintln!("questline: save failed: {e}");
            save_error.set(Some(format!("Couldn't save your progress: {e}")));
        }
    }

    /// Checks the streak for today, saves, and remembers the result.
    pub fn run_day_check(&self) -> DayCheck {
        let today = self.today();
        let mut game = self.game;
        let check = game.write().on_app_open(today);
        let mut day_check = self.day_check;
        day_check.set(Some(check));
        self.persist();
        check
    }

    /// Deletes all saved data and returns to a fresh start.
    pub fn reset_all(&self) {
        if let Err(e) = self.store.reset() {
            eprintln!("questline: reset failed: {e}");
        }
        let mut s = self.clone();
        s.profile.set(None);
        s.gaps.set(Vec::new());
        s.roadmap.set(None);
        s.progress.set(Progress::default());
        s.game.set(GameState::new());
        s.last_error.set(None);
        s.corrupt.set(None);
        let ai_enabled = self.settings.peek().ai_enabled;
        s.settings.set(Settings {
            ai_enabled,
            day_offset: 0,
        });
    }
}

pub fn use_app() -> AppState {
    use_context::<AppState>()
}

/// Plans the roadmap for `gaps`. With no roadmap yet, every gap is planned.
/// With one, only gaps that have no unit are planned and then merged in
/// after their ancestors, so existing units and progress stay untouched.
pub async fn rebuild_roadmap(app: AppState, gaps: Vec<Gap>) -> Planned<Roadmap> {
    let existing = app.roadmap.peek().clone();
    rebuild_from(app, existing, gaps).await
}

/// `rebuild_roadmap` starting from a given roadmap instead of the saved one.
pub async fn rebuild_from(
    app: AppState,
    existing: Option<Roadmap>,
    gaps: Vec<Gap>,
) -> Planned<Roadmap> {
    let profile = app.grown_profile();
    let goal = profile.goal.clone().unwrap_or_else(|| Goal {
        kind: GoalKind::Stack,
        title: "My goal".into(),
        template_id: None,
        required: Vec::new(),
    });
    let Some(existing) = existing else {
        return app
            .planner
            .plan_roadmap(PlanRequest {
                profile,
                goal,
                gaps,
            })
            .await;
    };
    let fresh = new_gap_skills(&existing, &gaps);
    if fresh.is_empty() {
        let value = merge_new_units(&app.catalog, &existing, &gaps, Vec::new());
        return Planned {
            value,
            source: existing.source,
            error: None,
        };
    }
    let planned = app
        .planner
        .plan_roadmap(PlanRequest {
            profile,
            goal,
            gaps: fresh,
        })
        .await;
    Planned {
        value: merge_new_units(&app.catalog, &existing, &gaps, planned.value.units),
        source: planned.source,
        error: planned.error,
    }
}

/// The request to write lesson `lesson_idx` of unit `unit_idx`.
pub fn lesson_request(app: &AppState, unit_idx: usize, lesson_idx: usize) -> Option<LessonRequest> {
    let roadmap = app.roadmap.peek();
    let roadmap = roadmap.as_ref()?;
    let unit = roadmap.units.get(unit_idx)?;
    let lesson = unit.lessons.get(lesson_idx)?;
    Some(LessonRequest {
        profile: app.grown_profile(),
        unit: unit.clone(),
        lesson: lesson.clone(),
        roadmap_source: roadmap.source,
        resources: resources_for(&app.catalog.key(&unit.skill)),
    })
}

/// Where lesson `id` sits in the roadmap, as (unit index, lesson index).
pub fn lesson_position(roadmap: &Roadmap, id: &LessonId) -> Option<(usize, usize)> {
    roadmap.units.iter().enumerate().find_map(|(u, unit)| {
        unit.lessons
            .iter()
            .position(|l| &l.id == id)
            .map(|l| (u, l))
    })
}

/// A lesson's content: from the cache, or written now and cached. While a
/// prefetch for the same lesson is running, waits for it instead of asking
/// Claude twice.
pub async fn load_lesson(
    app: AppState,
    unit_idx: usize,
    lesson_idx: usize,
) -> Option<Planned<LessonContent>> {
    let req = lesson_request(&app, unit_idx, lesson_idx)?;
    let id = req.lesson.id.clone();
    // Wait for a write of the same lesson that's already running, but not
    // for longer than a lesson call can take.
    for _ in 0..140 {
        if !app.writing.contains(&id) {
            break;
        }
        tokio::time::sleep(StdDuration::from_millis(250)).await;
    }
    if let Ok(Some((value, source))) = app.store.cached_lesson(&id) {
        return Some(Planned {
            value,
            source,
            error: None,
        });
    }
    let _guard = app.writing.begin(&id);
    let planned = app.planner.write_lesson(req).await;
    // Only Claude's lessons are cached. Fallbacks are cheap to rebuild, and
    // not caching them means Claude gets another chance next time.
    if planned.error.is_none()
        && let Err(e) = app.store.cache_lesson(&id, &planned.value, planned.source)
    {
        eprintln!("questline: couldn't cache lesson: {e}");
    }
    Some(planned)
}

/// Writes and caches a lesson in the background if it isn't cached yet.
pub fn prefetch_lesson(app: &AppState, unit_idx: usize, lesson_idx: usize) {
    let Some(req) = lesson_request(app, unit_idx, lesson_idx) else {
        return;
    };
    let cached = app
        .store
        .cached_lesson(&req.lesson.id)
        .ok()
        .flatten()
        .is_some();
    if cached || app.writing.contains(&req.lesson.id) {
        return;
    }
    let app = app.clone();
    // Not tied to the current screen: leaving it must not throw the
    // prefetch away.
    dioxus::dioxus_core::spawn_forever(async move {
        load_lesson(app, unit_idx, lesson_idx).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_flight_guard_releases_on_drop() {
        let set = InFlight::default();
        let id = LessonId::new("c-rust", "ownership");
        let guard = set.begin(&id).expect("first writer gets a guard");
        assert!(set.contains(&id));
        assert!(set.begin(&id).is_none(), "second writer must wait");
        drop(guard); // e.g. the task was dropped mid-request
        assert!(!set.contains(&id));
    }

    #[test]
    fn forced_off_is_not_saved_over_the_users_choice() {
        let current = Settings {
            ai_enabled: false,
            day_offset: 3,
        };
        let saved = settings_to_save(&current, Some(true));
        assert_eq!(
            saved,
            Settings {
                ai_enabled: true,
                day_offset: 3
            }
        );
        assert_eq!(settings_to_save(&current, None), current);
    }
}

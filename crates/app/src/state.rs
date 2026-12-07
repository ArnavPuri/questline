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
    SkillCatalog, bank_removed_skills, grown_profile, grown_profile_after, merge_new_units,
    new_gap_skills, replanned_rationale, resources_for,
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
    let profile: Option<Profile> = store.load(DocKey::Profile)?;
    let mut roadmap: Option<Roadmap> = store.load(DocKey::Roadmap)?;
    if let Some(roadmap) = roadmap.as_mut()
        && let Some(goal) = profile.as_ref().and_then(|p| p.goal.as_ref())
    {
        roadmap.fill_targets(goal);
    }
    Ok(Docs {
        profile,
        gaps: store.load(DocKey::Gaps)?.unwrap_or_default(),
        roadmap,
        progress: store.load(DocKey::Progress)?.unwrap_or_default(),
        game: store.load(DocKey::Game)?.unwrap_or_default(),
        settings: store.load(DocKey::Settings)?,
    })
}

/// The learner's profile and gap list while they edit them. Once there is a
/// path, nothing here is saved until the plan diff is applied.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub profile: Profile,
    pub gaps: Vec<Gap>,
    /// Why Claude couldn't map the goal to skills, if it failed.
    pub error: Option<String>,
}

/// Shared app state. Signals are cheap handles; clone freely.
#[derive(Clone)]
pub struct AppState {
    pub profile: Signal<Option<Profile>>,
    pub gaps: Signal<Vec<Gap>>,
    /// Edits waiting for the learner to apply them.
    pub draft: Signal<Option<Draft>>,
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
        let (store, open_error) = match Store::open(&Store::default_path()) {
            Ok(s) => (s, None),
            Err(e) => (
                Store::open_in_memory().expect("an in-memory SQLite database always opens"),
                Some(format!(
                    "Couldn't open saved data ({e}). Progress won't be saved."
                )),
            ),
        };
        let forced_off = std::env::var("QUESTLINE_LLM").is_ok_and(|v| v == "off");
        let catalog = Arc::new(SkillCatalog::builtin());
        let primary = ClaudePlanner::from_env(catalog.clone()).ok();
        let app = Self::new(store, catalog, primary, forced_off);
        let mut save_error = app.save_error;
        save_error.set(open_error);
        app
    }

    fn new(
        store: Store,
        catalog: Arc<SkillCatalog>,
        primary: Option<ClaudePlanner>,
        forced_off: bool,
    ) -> Self {
        let (docs, corrupt) = match load_docs(&store) {
            Ok(d) => (d, None),
            Err(e) => (Docs::default(), Some(e.to_string())),
        };
        let mut settings = docs.settings.unwrap_or(Settings {
            ai_enabled: true,
            day_offset: 0,
        });
        let forced_off_saved = forced_off.then_some(settings.ai_enabled);
        if forced_off {
            settings.ai_enabled = false;
        }
        let planner = Arc::new(ResilientPlanner::new(
            primary,
            catalog.clone(),
            settings.ai_enabled,
        ));
        Self {
            profile: root_signal(docs.profile),
            gaps: root_signal(docs.gaps),
            draft: root_signal(None),
            roadmap: root_signal(docs.roadmap),
            progress: root_signal(docs.progress),
            game: root_signal(docs.game),
            settings: root_signal(settings),
            store: Rc::new(store),
            planner,
            catalog,
            last_error: root_signal(None),
            save_error: root_signal(None),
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
            .read()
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

    /// What the edit screens show: the open draft, or what is saved.
    pub fn editing(&self) -> Draft {
        self.draft.read().clone().unwrap_or_else(|| Draft {
            profile: self.profile.read().clone().unwrap_or_default(),
            gaps: self.gaps.read().clone(),
            error: None,
        })
    }

    /// Takes the learner's edits: as a draft when they would change a path,
    /// saved right away when there is no path yet.
    pub fn propose(&self, draft: Draft) {
        let mut s = self.clone();
        if self.roadmap.peek().is_some() {
            s.draft.set(Some(draft));
            return;
        }
        if draft.error.is_some() {
            s.last_error.set(draft.error);
        }
        s.profile.set(Some(draft.profile));
        s.gaps.set(draft.gaps);
        self.persist();
    }

    /// Makes a re-planned path the saved one, along with the edits behind it.
    /// Skills learned in units that leave the path are kept in the profile.
    pub fn apply(&self, after: Roadmap, gaps: Vec<Gap>, error: Option<String>) {
        let mut s = self.clone();
        let mut profile = self.editing().profile;
        if let Some(before) = self.roadmap.peek().as_ref() {
            profile = bank_removed_skills(&profile, before, &gaps, &self.progress.peek());
        }
        s.profile.set(Some(profile));
        s.draft.set(None);
        s.gaps.set(gaps);
        s.roadmap.set(Some(after));
        s.last_error.set(error);
        self.persist();
    }

    /// Drops edits that were never applied.
    pub fn discard_draft(&self) {
        let mut draft = self.draft;
        if draft.peek().is_some() {
            draft.set(None);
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
        s.draft.set(None);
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

/// Whether two goals ask for the same thing. The role/project/stack label
/// doesn't change the plan.
fn same_goal(a: Option<&Goal>, b: Option<&Goal>) -> bool {
    let key = |g: Option<&Goal>| g.map(|g| (g.title.clone(), g.required.clone()));
    key(a) == key(b)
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
    let edited = app.editing().profile;
    let goal_changed = app
        .profile
        .peek()
        .as_ref()
        .is_some_and(|saved| !same_goal(saved.goal.as_ref(), edited.goal.as_ref()));
    let profile = match app.roadmap.peek().as_ref() {
        Some(r) => grown_profile(&edited, r, &app.progress.peek()),
        None => edited,
    };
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
        let mut value = merge_new_units(&app.catalog, &existing, &gaps, Vec::new());
        value.rationale = replanned_rationale(value.rationale, None, goal_changed);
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
    let mut value = merge_new_units(&app.catalog, &existing, &gaps, planned.value.units);
    value.rationale = replanned_rationale(value.rationale, planned.value.rationale, goal_changed);
    Planned {
        value,
        source: planned.source,
        error: planned.error,
    }
}

/// The request to write lesson `lesson_idx` of unit `unit_idx`. `finishing` is
/// the lesson the learner does first, when this one is written ahead.
pub fn lesson_request(
    app: &AppState,
    unit_idx: usize,
    lesson_idx: usize,
    finishing: Option<&LessonId>,
) -> Option<LessonRequest> {
    let roadmap = app.roadmap.peek();
    let roadmap = roadmap.as_ref()?;
    let unit = roadmap.units.get(unit_idx)?;
    let lesson = unit.lessons.get(lesson_idx)?;
    let profile = match finishing {
        Some(id) => {
            let saved = app.profile.peek().clone().unwrap_or_default();
            grown_profile_after(&saved, roadmap, &app.progress.peek(), id)
        }
        None => app.grown_profile(),
    };
    Some(LessonRequest {
        profile,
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
    let req = lesson_request(&app, unit_idx, lesson_idx, None)?;
    Some(load_or_write(app, req).await)
}

async fn load_or_write(app: AppState, req: LessonRequest) -> Planned<LessonContent> {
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
        return Planned {
            value,
            source,
            error: None,
        };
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
    planned
}

/// Writes and caches a lesson in the background if it isn't cached yet.
/// `finishing` is the lesson the learner is doing now, if any.
pub fn prefetch_lesson(
    app: &AppState,
    unit_idx: usize,
    lesson_idx: usize,
    finishing: Option<&LessonId>,
) {
    let Some(req) = lesson_request(app, unit_idx, lesson_idx, finishing) else {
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
        load_or_write(app, req).await;
    });
}

#[cfg(test)]
mod tests {
    use questline_core::{Level, SkillRef, analyze, builtin_templates, offline_roadmap, reanalyze};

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

    const SERDE: &str = "c-serde";

    fn goal(id: &str) -> Goal {
        builtin_templates(&SkillCatalog::builtin())
            .iter()
            .find(|t| t.id == id)
            .expect("template exists")
            .to_goal()
    }

    /// Runs `test` with an offline app whose first unit (Rust) is finished.
    fn with_app(test: impl FnOnce(AppState)) {
        let catalog = Arc::new(SkillCatalog::builtin());
        let store = Store::open_in_memory().unwrap();
        let goal = goal("rust-backend");
        let profile = Profile {
            goal: Some(goal.clone()),
            daily_minutes: 20,
            ..Profile::default()
        };
        let gaps = analyze(&catalog, &profile, &goal);
        let mut roadmap = offline_roadmap(&catalog, &goal, &gaps);
        roadmap.rationale = Some("Rust first".into());
        let mut progress = Progress::default();
        for l in &roadmap.units[0].lessons {
            progress.complete(l.id.clone(), 100, NaiveDate::default());
        }
        store.save(DocKey::Profile, &profile).unwrap();
        store.save(DocKey::Gaps, &gaps).unwrap();
        store.save(DocKey::Roadmap, &roadmap).unwrap();
        store.save(DocKey::Progress, &progress).unwrap();
        let dom = VirtualDom::new(|| rsx! {});
        dom.in_scope(ScopeId::ROOT, || {
            test(AppState::new(store, catalog, None, true));
        });
    }

    fn rust() -> SkillRef {
        SkillRef::Custom("c-rust".into())
    }

    /// The edits behind "Change goal" to a goal that doesn't need Rust.
    fn devops_draft(app: &AppState) -> Draft {
        let goal = goal("devops");
        let before = app.editing();
        let profile = Profile {
            goal: Some(goal.clone()),
            ..before.profile.clone()
        };
        Draft {
            gaps: reanalyze(&app.catalog, &before.profile, &before.gaps, &profile, &goal),
            profile,
            error: None,
        }
    }

    fn replan(app: &AppState, gaps: Vec<Gap>) -> Planned<Roadmap> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(rebuild_roadmap(app.clone(), gaps))
    }

    #[test]
    fn cancelled_goal_change_leaves_everything_as_it_was() {
        with_app(|app| {
            let saved = app.editing();
            let draft = devops_draft(&app);
            app.propose(draft.clone());
            assert_eq!(app.editing(), draft, "the edit screens show the draft");
            replan(&app, draft.gaps);
            app.discard_draft();
            assert_eq!(app.editing(), saved);
            let on_disk: Option<Profile> = app.store.load(DocKey::Profile).unwrap();
            assert_eq!(on_disk, Some(saved.profile));
        });
    }

    #[test]
    fn applied_goal_change_saves_the_goal_and_keeps_the_learned_skill() {
        with_app(|app| {
            let draft = devops_draft(&app);
            app.propose(draft.clone());
            let planned = replan(&app, draft.gaps.clone());
            assert_eq!(planned.value.rationale, None, "it explained the old goal");
            app.apply(planned.value, draft.gaps, None);
            let saved: Profile = app.store.load(DocKey::Profile).unwrap().unwrap();
            assert_eq!(saved.goal, draft.profile.goal);
            assert_eq!(saved.level_of(&rust()), Some(Level::Intermediate));
            assert!(app.draft.peek().is_none());
        });
    }

    #[test]
    fn same_goal_keeps_the_explanation() {
        with_app(|app| {
            let mut gaps = app.editing().gaps;
            gaps.retain(|g| g.skill != SkillRef::Custom(SERDE.into()));
            let planned = replan(&app, gaps);
            assert_eq!(planned.value.rationale.as_deref(), Some("Rust first"));
        });
    }

    #[test]
    fn first_profile_is_saved_before_there_is_a_path() {
        with_app(|app| {
            let mut roadmap = app.roadmap;
            roadmap.set(None);
            let draft = devops_draft(&app);
            app.propose(draft.clone());
            assert_eq!(*app.profile.peek(), Some(draft.profile));
            assert!(app.draft.peek().is_none());
        });
    }

    #[test]
    fn levels_are_filled_in_for_a_path_saved_before_they_existed() {
        with_app(|app| {
            let mut old = app.roadmap.peek().clone().unwrap();
            old.units.iter_mut().for_each(|u| u.target = None);
            app.store.save(DocKey::Roadmap, &old).unwrap();
            let docs = load_docs(&app.store).unwrap();
            assert_eq!(
                docs.roadmap.unwrap().units[0].target,
                Some(Level::Intermediate)
            );
        });
    }

    #[test]
    fn lesson_after_a_unit_is_written_for_someone_who_finished_it() {
        with_app(|app| {
            let last = app.roadmap.peek().as_ref().unwrap().units[0].lessons[2]
                .id
                .clone();
            let mut progress = app.progress;
            progress.write().done.remove(&last);
            let now = lesson_request(&app, 1, 0, None).unwrap();
            assert_eq!(now.profile.level_of(&rust()), None);
            let ahead = lesson_request(&app, 1, 0, Some(&last)).unwrap();
            assert_eq!(ahead.profile.level_of(&rust()), Some(Level::Intermediate));
        });
    }

    #[test]
    fn screens_update_when_the_daily_goal_changes() {
        fn screen() -> Element {
            let app = use_context_provider(|| {
                let store = Store::open_in_memory().unwrap();
                store.save(DocKey::Profile, &Profile::default()).unwrap();
                AppState::new(store, Arc::new(SkillCatalog::builtin()), None, true)
            });
            let minutes = app.daily_minutes();
            rsx! { "{minutes}" }
        }
        let mut dom = VirtualDom::new(screen);
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::APP, || {
            let mut profile = use_app().profile;
            profile.write().as_mut().unwrap().daily_minutes = 30;
        });
        assert!(!dom.render_immediate_to_vec().edits.is_empty());
    }
}

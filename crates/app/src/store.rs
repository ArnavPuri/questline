//! Local persistence in SQLite: domain types as JSON documents, a lesson
//! cache and an XP log. Nothing secret is ever written here.

use std::path::{Path, PathBuf};

use chrono::{NaiveDate, Utc};
use questline_core::{LessonContent, LessonId, Source};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS doc (
    key TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS lesson_cache (
    lesson_id TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    source TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS xp_event (
    id INTEGER PRIMARY KEY,
    on_date TEXT NOT NULL,
    reason TEXT NOT NULL,
    xp INTEGER NOT NULL
);
";

/// The documents the app keeps, one row each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKey {
    Profile,
    Gaps,
    Roadmap,
    Progress,
    Game,
    Settings,
}

impl DocKey {
    pub fn as_str(self) -> &'static str {
        match self {
            DocKey::Profile => "profile",
            DocKey::Gaps => "gaps",
            DocKey::Roadmap => "roadmap",
            DocKey::Progress => "progress",
            DocKey::Game => "game",
            DocKey::Settings => "settings",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("saved data couldn't be read: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, StoreError> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    /// `QUESTLINE_DB` if set, else the platform data directory.
    pub fn default_path() -> PathBuf {
        if let Some(p) = std::env::var_os("QUESTLINE_DB").filter(|p| !p.is_empty()) {
            return PathBuf::from(p);
        }
        let dir = directories::ProjectDirs::from("dev", "questline", "Questline")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        // If this fails, opening the database reports the real error.
        let _ = std::fs::create_dir_all(&dir);
        dir.join("questline.db")
    }

    pub fn load<T: DeserializeOwned>(&self, key: DocKey) -> Result<Option<T>, StoreError> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT json FROM doc WHERE key = ?1", [key.as_str()], |r| {
                r.get(0)
            })
            .optional()?;
        json.map(|j| serde_json::from_str(&j))
            .transpose()
            .map_err(Into::into)
    }

    pub fn save<T: Serialize>(&self, key: DocKey, value: &T) -> Result<(), StoreError> {
        let json = serde_json::to_string(value)?;
        self.conn.execute(
            "INSERT INTO doc (key, json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            params![key.as_str(), json, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn cached_lesson(
        &self,
        id: &LessonId,
    ) -> Result<Option<(LessonContent, Source)>, StoreError> {
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT json, source FROM lesson_cache WHERE lesson_id = ?1",
                [&id.0],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        row.map(|(json, source)| {
            let source = if source == "ai" {
                Source::Ai
            } else {
                Source::Offline
            };
            Ok((serde_json::from_str(&json)?, source))
        })
        .transpose()
    }

    pub fn cache_lesson(
        &self,
        id: &LessonId,
        c: &LessonContent,
        s: Source,
    ) -> Result<(), StoreError> {
        let source = match s {
            Source::Ai => "ai",
            Source::Offline => "offline",
        };
        self.conn.execute(
            "INSERT OR REPLACE INTO lesson_cache (lesson_id, json, source) VALUES (?1, ?2, ?3)",
            params![id.0, serde_json::to_string(c)?, source],
        )?;
        Ok(())
    }

    /// Forgets cached lessons for one skill, so they are written again.
    pub fn clear_lesson_cache_for_skill(&self, skill_key: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "DELETE FROM lesson_cache WHERE lesson_id LIKE ?1 || '/%'",
            [skill_key],
        )?;
        Ok(())
    }

    pub fn log_xp(&self, on: NaiveDate, reason: &str, xp: u32) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO xp_event (on_date, reason, xp) VALUES (?1, ?2, ?3)",
            params![on.to_string(), reason, xp],
        )?;
        Ok(())
    }

    /// Deletes everything: documents, cached lessons and the XP log.
    pub fn reset(&self) -> Result<(), StoreError> {
        self.conn
            .execute_batch("DELETE FROM doc; DELETE FROM lesson_cache; DELETE FROM xp_event;")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use questline_core::{Card, GameState, Profile, Progress, Roadmap, Source as RoadmapSource};

    fn lesson() -> LessonContent {
        LessonContent {
            cards: vec![Card {
                heading: "h".into(),
                body: "b".into(),
                bridge: None,
                code: None,
            }],
            quiz: vec![],
            resource_id: None,
        }
    }

    #[test]
    fn save_then_load_round_trips_profile() {
        let s = Store::open_in_memory().unwrap();
        let p = Profile {
            name: "Sam".into(),
            daily_minutes: 20,
            ..Profile::default()
        };
        s.save(DocKey::Profile, &p).unwrap();
        assert_eq!(s.load::<Profile>(DocKey::Profile).unwrap(), Some(p));
    }

    #[test]
    fn load_missing_is_none() {
        let s = Store::open_in_memory().unwrap();
        assert_eq!(s.load::<Profile>(DocKey::Profile).unwrap(), None);
    }

    #[test]
    fn lesson_cache_round_trip_and_clear_by_skill() {
        let s = Store::open_in_memory().unwrap();
        let rust = LessonId::new("c-rust", "ownership");
        let rust_serde = LessonId::new("c-rust-serde", "x");
        let pg = LessonId::new("g14", "indexes");
        for id in [&rust, &rust_serde, &pg] {
            s.cache_lesson(id, &lesson(), RoadmapSource::Ai).unwrap();
        }
        assert_eq!(
            s.cached_lesson(&rust).unwrap(),
            Some((lesson(), RoadmapSource::Ai))
        );
        s.clear_lesson_cache_for_skill("c-rust").unwrap();
        assert_eq!(s.cached_lesson(&rust).unwrap(), None);
        assert!(s.cached_lesson(&rust_serde).unwrap().is_some());
        assert!(s.cached_lesson(&pg).unwrap().is_some());
    }

    #[test]
    fn corrupt_doc_is_json_error_not_panic() {
        let s = Store::open_in_memory().unwrap();
        s.conn
            .execute(
                "INSERT INTO doc (key, json, updated_at) VALUES ('profile', '{not json', 'now')",
                [],
            )
            .unwrap();
        assert!(matches!(
            s.load::<Profile>(DocKey::Profile),
            Err(StoreError::Json(_))
        ));
    }

    #[test]
    fn reset_clears_everything() {
        let s = Store::open_in_memory().unwrap();
        s.save(DocKey::Game, &GameState::new()).unwrap();
        s.cache_lesson(
            &LessonId::new("g14", "x"),
            &lesson(),
            RoadmapSource::Offline,
        )
        .unwrap();
        s.log_xp(
            chrono::NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            "lesson",
            10,
        )
        .unwrap();
        s.reset().unwrap();
        assert_eq!(s.load::<GameState>(DocKey::Game).unwrap(), None);
        assert_eq!(s.cached_lesson(&LessonId::new("g14", "x")).unwrap(), None);
        let n: i64 = s
            .conn
            .query_row("SELECT COUNT(*) FROM xp_event", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn no_api_key_ever_written() {
        let s = Store::open_in_memory().unwrap();
        s.save(DocKey::Profile, &Profile::default()).unwrap();
        s.save(
            DocKey::Roadmap,
            &Roadmap {
                units: vec![],
                rationale: None,
                source: RoadmapSource::Ai,
            },
        )
        .unwrap();
        s.save(DocKey::Progress, &Progress::default()).unwrap();
        s.save(DocKey::Game, &GameState::new()).unwrap();
        s.save(DocKey::Settings, &serde_json::json!({ "ai_enabled": true }))
            .unwrap();
        s.cache_lesson(&LessonId::new("g14", "x"), &lesson(), RoadmapSource::Ai)
            .unwrap();
        let mut stmt = s
            .conn
            .prepare("SELECT json FROM doc UNION ALL SELECT json FROM lesson_cache UNION ALL SELECT reason FROM xp_event")
            .unwrap();
        let texts: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(!texts.is_empty());
        assert!(
            texts
                .iter()
                .all(|t| !t.contains("sk-ant") && !t.to_lowercase().contains("api_key"))
        );
    }
}

#[cfg(test)]
mod seed {
    use super::*;
    use questline_core::{
        GameState, KnownSkill, Level, Profile, Progress, SkillCatalog, SkillRef, analyze,
        builtin_templates, offline_roadmap,
    };

    /// Writes a demo database (a Python dev on the Rust backend path, one unit
    /// done and a missed day) for manual UI checks:
    /// `QUESTLINE_SEED=/tmp/q.db cargo test -p questline-app seed -- --ignored`
    #[test]
    #[ignore = "writes a database file for manual UI checks"]
    fn seed_demo_db() {
        let path = std::env::var("QUESTLINE_SEED").expect("set QUESTLINE_SEED to a file path");
        let s = Store::open(Path::new(&path)).unwrap();
        s.reset().unwrap();
        let c = SkillCatalog::builtin();
        let goal = builtin_templates(&c)
            .into_iter()
            .find(|t| t.id == "rust-backend")
            .unwrap()
            .to_goal();
        let known = |id, level, years| KnownSkill {
            skill: SkillRef::Graph(id),
            level,
            years,
        };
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
        let gaps = analyze(&c, &profile, &goal);
        let mut roadmap = offline_roadmap(&c, &goal, &gaps);
        roadmap.units[0].lessons[1].skip_reason = Some("You already know this from Python.".into());
        let today = chrono::Local::now().date_naive();
        let two_days_ago = today - chrono::Days::new(2);
        let mut progress = Progress::default();
        let mut game = GameState::new();
        // The Rust unit is finished, yesterday was missed, Serde is started.
        for (unit, lesson, on) in [(0, 0, two_days_ago), (0, 2, two_days_ago), (1, 0, today)] {
            game.on_app_open(on);
            let done = &roadmap.units[unit].lessons[lesson];
            progress.complete(done.id.clone(), 100, on);
            game.record_lesson(on, done.minutes, true, lesson == 2, 20);
        }
        s.save(DocKey::Profile, &profile).unwrap();
        s.save(DocKey::Gaps, &gaps).unwrap();
        s.save(DocKey::Roadmap, &roadmap).unwrap();
        s.save(DocKey::Progress, &progress).unwrap();
        s.save(DocKey::Game, &game).unwrap();
    }
}

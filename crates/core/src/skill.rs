//! The skill catalog: the starter-kit skill graph plus custom skills.
//!
//! The starter-kit graph has no Rust, Tokio or Elixir, so the catalog also
//! holds hand-written custom skills (`data/custom_skills.json`) and accepts
//! free-form skills the user types in.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const SKILLS_JSON: &str = include_str!("../../../data/skills.json");
const CUSTOM_SKILLS_JSON: &str = include_str!("../../../data/custom_skills.json");

/// A reference to one skill, wherever it comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum SkillRef {
    /// A skill from the starter-kit graph, by id.
    Graph(u32),
    /// A hand-written custom skill, by key (`c-…`).
    Custom(String),
    /// A skill the user typed that matches nothing in the catalog.
    FreeForm(String),
}

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("invalid skill JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("skill parent `{0}` does not exist")]
    UnknownParent(String),
    #[error("skill `{0}` does not exist")]
    UnknownSkill(String),
}

#[derive(Debug, Deserialize)]
struct GraphSkill {
    id: u32,
    name: String,
    parent_id: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct CustomSkill {
    key: String,
    name: String,
    parent: Option<String>,
}

/// Every known skill, with lookups by id, key and name.
#[derive(Debug)]
pub struct SkillCatalog {
    graph: BTreeMap<u32, GraphSkill>,
    custom: BTreeMap<String, CustomSkill>,
}

impl SkillCatalog {
    /// The catalog built from the data files embedded in the binary.
    ///
    /// # Panics
    /// Only if the embedded data is invalid, which the tests guard against.
    pub fn builtin() -> Self {
        Self::from_json(SKILLS_JSON, CUSTOM_SKILLS_JSON).expect("embedded skill data is valid")
    }

    /// Builds a catalog from the graph JSON and the custom-skill JSON.
    pub fn from_json(skills: &str, custom: &str) -> Result<Self, CatalogError> {
        let graph: Vec<GraphSkill> = serde_json::from_str(skills)?;
        let custom: Vec<CustomSkill> = serde_json::from_str(custom)?;
        let catalog = Self {
            graph: graph.into_iter().map(|s| (s.id, s)).collect(),
            custom: custom.into_iter().map(|s| (s.key.clone(), s)).collect(),
        };
        for skill in catalog.graph.values() {
            if let Some(pid) = skill.parent_id
                && !catalog.graph.contains_key(&pid)
            {
                return Err(CatalogError::UnknownParent(format!("g{pid}")));
            }
        }
        for skill in catalog.custom.values() {
            if let Some(parent) = &skill.parent
                && catalog.resolve_key(parent).is_none()
            {
                return Err(CatalogError::UnknownParent(parent.clone()));
            }
        }
        Ok(catalog)
    }

    /// The display name of a skill. Free-form skills are their own name.
    pub fn name<'a>(&'a self, r: &'a SkillRef) -> Option<&'a str> {
        match r {
            SkillRef::Graph(id) => self.graph.get(id).map(|s| s.name.as_str()),
            SkillRef::Custom(key) => self.custom.get(key).map(|s| s.name.as_str()),
            SkillRef::FreeForm(name) => Some(name.as_str()),
        }
    }

    /// The direct parent of a skill, if it has one.
    pub fn parent(&self, r: &SkillRef) -> Option<SkillRef> {
        match r {
            SkillRef::Graph(id) => self.graph.get(id)?.parent_id.map(SkillRef::Graph),
            SkillRef::Custom(key) => self.resolve_key(self.custom.get(key)?.parent.as_deref()?),
            SkillRef::FreeForm(_) => None,
        }
    }

    /// Every ancestor of a skill, nearest first. Stops if the data has a cycle.
    pub fn ancestors(&self, r: &SkillRef) -> Vec<SkillRef> {
        let limit = self.graph.len() + self.custom.len();
        let mut out = Vec::new();
        let mut cur = self.parent(r);
        while let Some(p) = cur {
            if out.len() >= limit || out.contains(&p) || &p == r {
                break;
            }
            cur = self.parent(&p);
            out.push(p);
        }
        out
    }

    /// How many ancestors a skill has: 0 for roots and free-form skills.
    pub fn depth(&self, r: &SkillRef) -> usize {
        self.ancestors(r).len()
    }

    /// Graph and custom skills whose name contains `q`, ignoring case.
    /// Exact matches come first, then the rest in alphabetical order.
    pub fn search(&self, q: &str) -> Vec<SkillRef> {
        let q = normalize(q);
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(bool, bool, String, SkillRef)> = self
            .all()
            .filter_map(|(r, name)| {
                let lower = name.to_lowercase();
                lower
                    .contains(&q)
                    .then(|| (lower != q, !lower.starts_with(&q), lower, r))
            })
            .collect();
        hits.sort();
        hits.into_iter().map(|(_, _, _, r)| r).collect()
    }

    /// A stable string key: `g{id}`, the custom key, or `f-{slug}`.
    pub fn key(&self, r: &SkillRef) -> String {
        match r {
            SkillRef::Graph(id) => format!("g{id}"),
            SkillRef::Custom(key) => key.clone(),
            SkillRef::FreeForm(name) => format!("f-{}", slug(name)),
        }
    }

    /// The skill a key names, if it exists.
    pub fn resolve_key(&self, key: &str) -> Option<SkillRef> {
        if let Some(rest) = key.strip_prefix("f-") {
            return (!rest.is_empty()).then(|| SkillRef::FreeForm(rest.replace('-', " ")));
        }
        if self.custom.contains_key(key) {
            return Some(SkillRef::Custom(key.to_string()));
        }
        let id: u32 = key.strip_prefix('g')?.parse().ok()?;
        self.graph.contains_key(&id).then_some(SkillRef::Graph(id))
    }

    /// The graph or custom skill whose name equals `name`, ignoring case and
    /// extra whitespace.
    pub fn resolve_name(&self, name: &str) -> Option<SkillRef> {
        let wanted = normalize(name);
        if wanted.is_empty() {
            return None;
        }
        self.all()
            .find(|(_, n)| n.to_lowercase() == wanted)
            .map(|(r, _)| r)
    }

    /// Every graph and custom skill with its name.
    pub fn all(&self) -> impl Iterator<Item = (SkillRef, &str)> {
        let graph = self
            .graph
            .values()
            .map(|s| (SkillRef::Graph(s.id), s.name.as_str()));
        let custom = self
            .custom
            .values()
            .map(|s| (SkillRef::Custom(s.key.clone()), s.name.as_str()));
        graph.chain(custom)
    }
}

/// Lowercase, trimmed, with runs of whitespace collapsed to one space.
fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Lowercase ASCII alphanumerics joined by `-`.
pub fn slug(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_catalog_loads_all_graph_skills() {
        let c = SkillCatalog::builtin();
        assert_eq!(c.name(&SkillRef::Graph(14)), Some("PostgreSQL"));
    }

    #[test]
    fn ancestors_nearest_first() {
        // Next.js → Node.js → JavaScript
        let c = SkillCatalog::builtin();
        assert_eq!(
            c.ancestors(&SkillRef::Graph(113)),
            vec![SkillRef::Graph(33), SkillRef::Graph(7)]
        );
    }

    #[test]
    fn depth_of_root_is_zero() {
        let c = SkillCatalog::builtin();
        assert_eq!(c.depth(&SkillRef::Graph(7)), 0);
        assert_eq!(c.depth(&SkillRef::Graph(113)), 2);
    }

    #[test]
    fn keys_round_trip() {
        let c = SkillCatalog::builtin();
        for r in [
            SkillRef::Graph(14),
            SkillRef::FreeForm("docker swarm".into()),
        ] {
            assert_eq!(c.resolve_key(&c.key(&r)), Some(r));
        }
    }

    #[test]
    fn search_is_case_insensitive_exact_first() {
        let c = SkillCatalog::builtin();
        let r = c.search("sql");
        assert_eq!(r[0], SkillRef::Graph(92));
        assert!(r.contains(&SkillRef::Graph(14)));
    }

    #[test]
    fn search_puts_prefix_matches_before_other_matches() {
        let c = SkillCatalog::builtin();
        let hits = c.search("py");
        let names: Vec<_> = hits.iter().filter_map(|r| c.name(r)).collect();
        let python = names.iter().position(|n| *n == "Python").unwrap();
        let numpy = names.iter().position(|n| *n == "NumPy").unwrap();
        assert!(python < numpy, "{names:?}");
    }

    #[test]
    fn custom_with_unknown_parent_is_error() {
        let e = SkillCatalog::from_json("[]", r#"[{"key":"c-x","name":"X","parent":"c-missing"}]"#);
        assert!(matches!(e, Err(CatalogError::UnknownParent(_))));
    }
}

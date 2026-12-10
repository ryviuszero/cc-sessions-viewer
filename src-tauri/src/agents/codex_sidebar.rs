//! Sidebar-only projection. Native cwd, rollout paths and the existing project APIs
//! remain unchanged (including resume, search, directory mode and the other agents).
use super::{
    discover_sessions_in, load_title_index_in, parse_iso8601_ms, session_meta_for, storage,
};
use crate::types::SessionMeta;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[path = "codex_layout.rs"]
mod layout;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Desktop {
    local_projects: HashMap<String, Project>,
    thread_project_assignments: HashMap<String, Assignment>,
    projectless_thread_ids: HashSet<String>,
    app_server_project_id_by_legacy_project_id_by_host: HashMap<String, HashMap<String, String>>,
}
#[derive(Default, Deserialize, Serialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub root_paths: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assignment {
    project_id: String,
    project_kind: String,
}

#[derive(Default)]
struct Registry {
    projects: HashMap<String, Project>,
    aliases: HashMap<String, String>,
    assignments: HashMap<String, String>,
    unassigned: HashSet<String>,
    // Longest path first; equally specific matches must agree on identity.
    roots: Vec<(String, String)>,
}
fn path_key(path: &str) -> String {
    let path = path.replace('\\', "/");
    let path = path
        .strip_prefix("//?/UNC/")
        .map(|s| format!("//{s}"))
        .unwrap_or_else(|| path.strip_prefix("//?/").unwrap_or(&path).to_string());
    let windows = path.as_bytes().get(1) == Some(&b':') || path.starts_with("//");
    let p = if windows { path.to_lowercase() } else { path };
    if p == "/" {
        p
    } else {
        p.trim_end_matches('/').into()
    }
}
impl Registry {
    #[cfg(test)]
    fn read(root: &Path) -> Result<Self, String> {
        let (prefs, _) = layout::preferences(root)?;
        Self::from_preferences(root, &prefs)
    }
    fn from_preferences(
        root: &Path,
        prefs: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, String> {
        let desktop: Desktop = serde_json::from_value(serde_json::Value::Object(prefs.clone()))
            .map_err(|e| format!("Cannot read Codex project registry: {e}"))?;
        let mut r = Registry::default();
        if let Some(path) = storage::newest_db(root, "state_") {
            let db = storage::open_readonly(&path)?;
            if storage::columns(&db, "projects")?.contains("name") {
                let mut q = db
                    .prepare("SELECT id,name FROM projects")
                    .map_err(|e| e.to_string())?;
                for x in q
                    .query_map([], |v| Ok((v.get::<_, String>(0)?, v.get::<_, String>(1)?)))
                    .map_err(|e| e.to_string())?
                {
                    let (id, name) = x.map_err(|e| e.to_string())?;
                    r.projects.insert(
                        id,
                        Project {
                            name,
                            root_paths: vec![],
                        },
                    );
                }
                if storage::columns(&db, "project_roots")?.contains("path") {
                    let mut q = db
                        .prepare("SELECT project_id,path FROM project_roots ORDER BY position")
                        .map_err(|e| e.to_string())?;
                    for x in q
                        .query_map([], |v| Ok((v.get::<_, String>(0)?, v.get::<_, String>(1)?)))
                        .map_err(|e| e.to_string())?
                    {
                        let (id, path) = x.map_err(|e| e.to_string())?;
                        if let Some(p) = r.projects.get_mut(&id) {
                            p.root_paths.push(path);
                        }
                    }
                }
            }
            if storage::columns(&db, "threads")?.contains("project_id") {
                let mut q = db
                    .prepare("SELECT id,project_id FROM threads WHERE project_id IS NOT NULL")
                    .map_err(|e| e.to_string())?;
                for x in q
                    .query_map([], |v| Ok((v.get::<_, String>(0)?, v.get::<_, String>(1)?)))
                    .map_err(|e| e.to_string())?
                {
                    let (id, p) = x.map_err(|e| e.to_string())?;
                    r.assignments.insert(id, p);
                }
            }
        }
        let aliases: HashMap<_, _> = desktop
            .app_server_project_id_by_legacy_project_id_by_host
            .into_values()
            .flatten()
            .filter(|(_, native)| r.projects.contains_key(native))
            .collect();
        let canon = |id: String| aliases.get(&id).cloned().unwrap_or(id);
        for (id, p) in desktop.local_projects {
            r.projects.entry(canon(id)).or_insert(p);
        }
        r.unassigned = desktop.projectless_thread_ids;
        for (id, a) in desktop.thread_project_assignments {
            if a.project_kind == "local" {
                r.assignments
                    .entry(id)
                    .or_insert_with(|| canon(a.project_id));
            } else {
                r.unassigned.insert(id);
            }
        }
        r.aliases = aliases;
        r.roots = r
            .projects
            .iter()
            .flat_map(|(id, p)| {
                p.root_paths
                    .iter()
                    .map(move |root| (path_key(root), id.clone()))
            })
            .filter(|(p, _)| !p.is_empty())
            .collect();
        r.roots
            .sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.cmp(b)));
        Ok(r)
    }
    fn owner(&self, id: &str, cwd: &str) -> Option<&str> {
        if self.unassigned.contains(id) {
            return None;
        }
        if let Some(p) = self.assignments.get(id) {
            return self.projects.contains_key(p).then_some(p);
        }
        let cwd = path_key(cwd);
        let mut found: Option<(&str, usize)> = None;
        for (p, id) in &self.roots {
            if found.is_some_and(|(_, n)| p.len() < n) {
                break;
            }
            if cwd == *p
                || (p == "/" && cwd.starts_with('/'))
                || cwd.strip_prefix(p).is_some_and(|s| s.starts_with('/'))
            {
                if found.is_some_and(|(other, _)| other != id) {
                    return None;
                }
                found = Some((id, p.len()));
            }
        }
        found.map(|(id, _)| id)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    id: String,
    cwd: String,
    title: String,
    project_id: Option<String>,
    created_ms: Option<i64>,
    modified: u64,
    archived: bool,
    unread: bool,
    running: bool,
    scheduled: bool,
}
#[derive(Serialize)]
pub struct Navigation {
    layout: layout::Layout,
    projects: HashMap<String, Project>,
    rows: Vec<Row>,
}

fn entry_key(c: &super::SessionCandidate) -> String {
    if c.meta.id.is_empty() {
        c.path.to_string_lossy().into_owned()
    } else {
        c.meta.id.clone()
    }
}
fn recorded_title<'a>(
    c: &'a super::SessionCandidate,
    titles: &'a HashMap<String, super::TitleIndexEntry>,
) -> Option<&'a String> {
    titles
        .get(&c.meta.id)
        .map(|t| &t.name)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            c.record
                .as_ref()
                .map(|r| &r.title)
                .filter(|s| !s.trim().is_empty())
        })
}
pub(super) fn navigation_in(
    root: &Path,
    internal: bool,
    archived: bool,
) -> Result<Navigation, String> {
    let (global, owner) = layout::preferences(root)?;
    let reg = Registry::from_preferences(root, &global)?;
    let titles = load_title_index_in(root);
    let history = storage::history_connection(root)?;
    let snap = layout::snapshot(root, &global, &owner, &reg.aliases, history.as_ref())?;
    let mut rows = Vec::new();
    for c in discover_sessions_in(root, internal, archived)? {
        let id = &c.meta.id;
        let title = match recorded_title(&c, &titles) {
            Some(name) => name.clone(),
            None => session_meta_for(&c, &titles, history.as_ref())?.title,
        };
        let project_id = reg.owner(id, &c.meta.cwd).map(str::to_owned);
        let created_ms = c
            .meta
            .created
            .as_deref()
            .and_then(parse_iso8601_ms)
            .or_else(|| c.record.as_ref().map(|r| r.created_ms).filter(|t| *t > 0));
        rows.push(Row {
            id: entry_key(&c),
            cwd: c.meta.cwd,
            title,
            project_id,
            created_ms,
            modified: snap
                .recency
                .get(id)
                .copied()
                .or((c.modified > 0).then_some(c.modified))
                .or_else(|| {
                    titles
                        .get(id)
                        .and_then(|t| t.updated_at_ms)
                        .and_then(|ms| u64::try_from(ms).ok())
                })
                .unwrap_or_default(),
            archived: c.flags.archived,
            unread: snap.unread.contains(id),
            running: snap.running.contains(id),
            scheduled: c.record.as_ref().and_then(|r| r.thread_source.as_deref())
                == Some("automation"),
        });
    }
    Ok(Navigation {
        layout: snap.layout,
        projects: reg.projects,
        rows,
    })
}
#[tauri::command(async)]
pub fn codex_sidebar_index(
    include_codex_internal: bool,
    include_codex_archived: bool,
) -> Result<Navigation, String> {
    navigation_in(
        &storage::codex_home(),
        include_codex_internal,
        include_codex_archived,
    )
}
/// Browsing the sidebar must not start a Codex app-server just to rank a folder list.
#[tauri::command(async)]
pub fn codex_sidebar_page(
    project_key: String,
    offset: usize,
    limit: usize,
    include_codex_internal: bool,
    include_codex_archived: bool,
) -> Result<crate::types::SessionPage, String> {
    if let Some(page) = crate::synthetic_session_page(&project_key, offset, limit) {
        return page;
    }
    super::session_page_in(
        &storage::codex_home(),
        &project_key,
        offset,
        limit,
        include_codex_internal,
        include_codex_archived,
    )
}
#[tauri::command(async)]
pub fn codex_sidebar_session(
    id: String,
    include_codex_internal: bool,
    include_codex_archived: bool,
) -> Result<SessionMeta, String> {
    let root = storage::codex_home();
    let c = discover_sessions_in(&root, include_codex_internal, include_codex_archived)?
        .into_iter()
        .find(|c| entry_key(c) == id)
        .ok_or("Session no longer available")?;
    let titles = load_title_index_in(&root);
    let mut session = session_meta_for(&c, &titles, storage::history_connection(&root)?.as_ref())?;
    if let Some(title) = recorded_title(&c, &titles) {
        session.title.clone_from(title);
    }
    Ok(session)
}

#[cfg(test)]
#[path = "codex_sidebar_tests.rs"]
mod tests;

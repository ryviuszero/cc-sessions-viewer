use super::storage;
use serde::Serialize;
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};
type Obj = Map<String, Value>;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Layout {
    sections: Vec<Section>,
    pinned: Vec<String>,
    project_order: Vec<String>,
    section_order: Vec<String>,
    collapsed: Vec<String>,
    project_expanded: HashMap<String, bool>,
    project_threads: HashMap<String, Vec<String>>,
    flat: bool,
}
#[derive(Serialize)]
struct Section {
    id: String,
    name: String,
    items: Vec<String>,
    collapsed: bool,
}
#[derive(Default)]
pub(super) struct Snapshot {
    pub layout: Layout,
    pub recency: HashMap<String, u64>,
    pub unread: HashSet<String>,
    pub running: HashSet<String>,
}
fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}
fn append(v: &mut Vec<String>, item: String) {
    if !v.contains(&item) {
        v.push(item);
    }
}
fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

pub(super) fn preferences(root: &Path) -> Result<(Obj, Obj), String> {
    let legacy = root.join(".codex-global-state.json");
    let mut global: Obj = if legacy.is_file() {
        serde_json::from_reader(std::io::BufReader::new(
            std::fs::File::open(legacy).map_err(|e| e.to_string())?,
        ))
        .map_err(|e| format!("Cannot read Codex desktop settings: {e}"))?
    } else {
        Obj::new()
    };
    let mut owners = BTreeMap::<String, Obj>::new();
    let path = root.join(".codex-global-state.sqlite");
    if path.is_file() {
        let db = storage::open_readonly(&path)?;
        let mut stmt=db.prepare("SELECT scope,key,value FROM settings
            WHERE (scope='global' OR scope LIKE 'electron-owner-atoms:%' OR scope LIKE 'electron-owner-value:%')
            AND (key IN ('local-projects','thread-project-assignments','projectless-thread-ids',
                'app-server-project-id-by-legacy-project-id-by-host','pinned-thread-ids','pinned-project-ids',
                'project-order','sidebar-project-thread-orders','app-server-pinned-thread-order-v1',
                'sidebar-custom-sections-v3','sidebar-collapsed-sections-v1','unified-sidebar-project-order-v1',
                'unified-sidebar-pinned-order-v1','thread-user-activity-times-v1','flat-project-sidebar-preferences-v1',
                'electron-thread-read-state-v1') OR key LIKE 'sidebar-project-expanded-v1-codex:%')
            ORDER BY CASE WHEN scope LIKE 'electron-owner-atoms:%' THEN 1 ELSE 0 END").map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(err)?;
        for row in rows {
            let (scope, k, value) = row.map_err(err)?;
            let value = serde_json::from_str(&value)
                .map_err(|e| format!("Invalid Codex sidebar setting {k}: {e}"))?;
            if scope == "global" {
                global.insert(k, value);
            } else {
                if let Some((_, owner))=scope.split_once(':') {
                    owners.entry(owner.to_owned()).or_default().insert(k,value);
                }
            }
        }
    }
    // Owner preferences may contain unrelated accounts. Do not mix their saved arrangements.
    let owner = if owners.len() == 1 {
        owners.into_values().next().unwrap_or_default()
    } else {
        Obj::new()
    };
    Ok((global, owner))
}
pub(super) fn snapshot(
    root: &Path,
    global: &Obj,
    owner: &Obj,
    aliases: &HashMap<String, String>,
    history: Option<&rusqlite::Connection>,
) -> Result<Snapshot, String> {
    let mut s = Snapshot::default();
    let l = &mut s.layout;
    let project = |id: &str| aliases.get(id).cloned().unwrap_or_else(|| id.to_owned());
    let item = |key: &str| -> Option<String> {
        if let Some(id) = key.strip_prefix("codex:thread:local:") {
            Some(format!("t:{id}"))
        } else {
            key.strip_prefix("codex:project:")
                .map(|p| format!("p:{}", project(p)))
        }
    };
    let mut native_sections = Vec::new();
    let mut native_members = HashMap::<String, Vec<String>>::new();
    if let Some(path) = storage::newest_db(root, "state_") {
        let db = storage::open_readonly(&path)?;
        if storage::columns(&db, "thread_sections")?.contains("name") {
            let mut q = db
                .prepare("SELECT id,name FROM thread_sections ORDER BY id")
                .map_err(err)?;
            for r in q
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(err)?
            {
                native_sections.push(r.map_err(err)?);
            }
        }
        let cols = storage::columns(&db, "threads")?;
        if cols.contains("id") {
            let col = |k: &str, fallback: &str| {
                if cols.contains(k) {
                    k.to_string()
                } else {
                    fallback.into()
                }
            };
            let sql = format!(
                "SELECT id,{},{},COALESCE({},{},0) FROM threads ORDER BY {},{}",
                col("thread_section_id", "NULL"),
                col("is_pinned", "0"),
                col("recency_at_ms", "NULL"),
                col("recency_at", "NULL") + " * 1000",
                col("thread_section_id", "id"),
                col("section_position", "id")
            );
            let mut q = db.prepare(&sql).map_err(err)?;
            for r in q
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, bool>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(err)?
            {
                let (id, sec, pin, ms) = r.map_err(err)?;
                if ms > 0 {
                    s.recency.insert(id.clone(), ms as u64);
                }
                if let Some(sec) = sec {
                    native_members
                        .entry(sec)
                        .or_default()
                        .push(format!("t:{id}"));
                }
                if pin {
                    append(&mut l.pinned, format!("t:{id}"));
                }
            }
        }
        if storage::columns(&db, "thread_read_receipts")?.contains("first_unread_turn") {
            let mut q=db.prepare("SELECT thread_id FROM thread_read_receipts WHERE first_unread_turn IS NOT NULL").map_err(err)?;
            for r in q.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
                s.unread.insert(r.map_err(err)?);
            }
        }
    }
    // Desktop unread state can be more recent than the durable turn receipts.
    // A known empty local list means read; remote hosts and other accounts are not merged.
    if let Some(identities)=global.get("electron-thread-read-state-v1").and_then(|x|x.get("unreadByIdentity")).and_then(Value::as_object) {
        if identities.len()==1 {
            if let Some(hosts)=identities.values().next().and_then(Value::as_object){
                let mut local=hosts.iter().filter(|(key,_)|key.starts_with("local:"));
                if let (Some((_,v)),None)=(local.next(),local.next()){
                    if v.is_array(){s.unread=strings(Some(v)).into_iter().collect();}
                }
            }
        }
    }
    if let Some(h) = history {
        let cols = storage::columns(h, "thread_turns")?;
        if ["thread_id", "status", "rollout_ordinal"]
            .iter()
            .all(|k| cols.contains(*k))
        {
            let mut q=h.prepare("SELECT thread_id FROM (SELECT thread_id,status,MAX(rollout_ordinal) FROM thread_turns GROUP BY thread_id) WHERE status='inProgress'").map_err(err)?;
            for r in q.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
                s.running.insert(r.map_err(err)?);
            }
        }
    }
    if let Some(times) = owner
        .get("thread-user-activity-times-v1")
        .and_then(Value::as_object)
    {
        for (k, v) in times {
            if let (Ok(pair), Some(ms)) = (serde_json::from_str::<[String; 2]>(k), v.as_u64()) {
                if pair[0] == "local" {
                    let t = s.recency.entry(pair[1].clone()).or_default();
                    *t = (*t).max(ms);
                }
            }
        }
    }
    let native_pins = std::mem::take(&mut l.pinned);
    for k in strings(owner.get("unified-sidebar-pinned-order-v1")) {
        if let Some(k) = item(&k) {
            append(&mut l.pinned, k);
        }
    }
    for key in ["app-server-pinned-thread-order-v1", "pinned-thread-ids"] {
        for id in strings(if key.starts_with("app-") {
            owner.get(key)
        } else {
            global.get(key)
        }) {
            append(&mut l.pinned, format!("t:{id}"));
        }
    }
    for id in strings(global.get("pinned-project-ids")) {
        append(&mut l.pinned, format!("p:{}", project(&id)));
    }
    for k in native_pins {
        append(&mut l.pinned, k);
    }
    for k in strings(owner.get("unified-sidebar-project-order-v1")) {
        if let Some(k) = item(&k) {
            if let Some(p) = k.strip_prefix("p:") {
                append(&mut l.project_order, p.into());
            }
        }
    }
    for p in strings(global.get("project-order")) {
        append(&mut l.project_order, project(&p));
    }
    if let Some(o) = global
        .get("sidebar-project-thread-orders")
        .and_then(Value::as_object)
    {
        for (k, v) in o {
            l.project_threads.insert(
                project(k.trim_start_matches("codex:")),
                strings(v.get("threadIds").or(Some(v))),
            );
        }
    }
    for (k, v) in owner {
        if let (Some(p), Some(yes)) = (
            k.strip_prefix("sidebar-project-expanded-v1-codex:"),
            v.as_bool(),
        ) {
            l.project_expanded.insert(project(p), yes);
        }
    }
    l.flat = owner
        .get("flat-project-sidebar-preferences-v1")
        .and_then(|v| v.get("mode"))
        .and_then(Value::as_str)
        == Some("list");
    if let Some(o) = owner
        .get("sidebar-collapsed-sections-v1")
        .and_then(Value::as_object)
    {
        for (k, v) in o {
            if v == true {
                l.collapsed.push(k.clone());
            }
        }
    }
    let profiles = owner
        .get("sidebar-custom-sections-v3")
        .and_then(Value::as_object);
    let profile = profiles.and_then(|p| {
        if p.len() == 1 {
            p.values().next()
        } else {
            None
        }
    });
    let mut handled = HashSet::new();
    if let Some(p) = profile {
        let collapsed = strings(p.get("collapsedSectionIds"));
        l.section_order = strings(p.get("sectionOrder"));
        for sec in p
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (Some(id), Some(name)) = (sec["id"].as_str(), sec["name"].as_str()) else {
                continue;
            };
            let mut items: Vec<_> = strings(sec.get("itemKeys"))
                .iter()
                .filter_map(|k| item(k))
                .collect();
            if let Some(native) = sec["hostSectionIds"]["local"].as_str() {
                handled.insert(native.to_string());
                if let Some(m) = native_members.get(native) {
                    for k in m {
                        append(&mut items, k.clone());
                    }
                }
            }
            l.sections.push(Section {
                id: format!("custom:{id}"),
                name: name.into(),
                items,
                collapsed: collapsed.iter().any(|x| x == id),
            });
        }
    }
    for (id, name) in native_sections {
        if handled.contains(&id) {
            continue;
        }
        let items = native_members.remove(&id).unwrap_or_default();
        if name.eq_ignore_ascii_case("pinned") {
            for k in items {
                append(&mut l.pinned, k);
            }
        } else {
            l.sections.push(Section {
                id: format!("custom:{id}"),
                name,
                items,
                collapsed: true,
            });
        }
    }
    Ok(s)
}

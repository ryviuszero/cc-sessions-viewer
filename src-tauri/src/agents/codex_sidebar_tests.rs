use super::*;
use serde_json::json;
use std::fs;

// Only this test owns this temporary directory; never use the real CODEX_HOME.
struct Fixture(std::path::PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("sv-codex-sidebar-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn state(&self, value: serde_json::Value) {
        fs::write(self.0.join(".codex-global-state.json"), value.to_string()).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn codex_sidebar_membership_and_windows_roots() {
    let f = Fixture::new();
    f.state(json!({"local-projects":{
        "a":{"name":"Alpha","rootPaths":["C:\\work\\site", "\\\\nas\\team\\web"]},
        "b":{"name":"Beta","rootPaths":["C:\\work\\site\\inner"]}},
        "thread-project-assignments":{"moved":{"projectKind":"local","projectId":"b"},
           "gone":{"projectKind":"local","projectId":"removed"}},
        "projectless-thread-ids":["outside"]}));
    let r = Registry::read(&f.0).unwrap();
    assert_eq!(r.owner("moved", "D:\\other"), Some("b"));
    assert_eq!(r.owner("outside", "C:\\work\\site"), None);
    assert_eq!(r.owner("gone", "C:\\work\\site"), None);
    assert_eq!(r.owner("x", r"\\?\C:\WORK\site\inner\website"), Some("b"));
    assert_eq!(r.owner("x", r"\\?\UNC\NAS\team\web\page"), Some("a"));
    assert_eq!(r.owner("x", r"C:\work\sitemap"), None);
    assert_eq!(r.owner("x", r"D:\elsewhere\site"), None);
}

#[test]
fn codex_sidebar_migrated_and_database_only_membership() {
    let f = Fixture::new();
    let db = rusqlite::Connection::open(f.0.join("state_5.sqlite")).unwrap();
    db.execute_batch("create table projects(id text,name text);insert into projects values('native','Registered name');
        create table project_roots(project_id text,position integer,path text);insert into project_roots values('native',0,'/p');
        create table threads(id text,project_id text);insert into threads values('direct','native');").unwrap();
    f.state(
        json!({"local-projects":{"legacy":{"name":"Earlier name","rootPaths":["/p"]}},
        "app-server-project-id-by-legacy-project-id-by-host":{"local":{"legacy":"native"}},
        "thread-project-assignments":{"old":{"projectKind":"local","projectId":"legacy"}}}),
    );
    let r = Registry::read(&f.0).unwrap();
    assert_eq!(r.projects.len(), 1);
    assert_eq!(r.projects["native"].name, "Registered name");
    for id in ["direct", "old"] {
        assert_eq!(r.owner(id, "/elsewhere"), Some("native"));
    }
    assert_eq!(r.owner("new", "/p/sub"), Some("native"));
    assert_eq!(r.owner("new", "/P/sub"), None);
}

#[test]
fn codex_sidebar_only_reads_rollouts_and_respects_archive_visibility() {
    let f = Fixture::new();
    let mk = |id: &str, cwd: &str| {
        [json!({"type":"session_meta","payload":{"id":id,"cwd":cwd,"timestamp":"2026-12-10T03:00:00Z"}}),
         json!({"type":"event_msg","payload":{"type":"user_message","message":"Synthetic first question"}})]
        .map(|x|x.to_string()).join("\n")+"\n"
    };
    let sessions = f.0.join("sessions/2026/12/10");
    fs::create_dir_all(&sessions).unwrap();
    let archived = f.0.join("archived_sessions");
    fs::create_dir(&archived).unwrap();
    let raw = mk("live", "/p/site");
    let path = sessions.join("rollout-live.jsonl");
    fs::write(&path, &raw).unwrap();
    let zst = zstd::stream::encode_all(mk("arch", "/other").as_bytes(), 1).unwrap();
    let zpath = archived.join("rollout-arch.jsonl.zst");
    fs::write(&zpath, &zst).unwrap();
    f.state(json!({"local-projects":{"p":{"name":"Product","rootPaths":["/p"]}}}));
    fs::write(
        f.0.join("session_index.jsonl"),
        "{\"id\":\"live\",\"thread_name\":\"Saved title\"}\n",
    )
    .unwrap();
    let index = navigation_in(&f.0, false, false).unwrap();
    assert_eq!(index.rows.len(), 1);
    assert_eq!(index.rows[0].title, "Saved title");
    assert_eq!(index.rows[0].project_id.as_deref(), Some("p"));
    let index = navigation_in(&f.0, false, true).unwrap();
    let a = index.rows.iter().find(|x| x.id == "arch").unwrap();
    assert_eq!(a.project_id, None);
    assert!(a.created_ms.is_some());
    assert!(a.title.contains("Synthetic"));
    assert_eq!(fs::read_to_string(path).unwrap(), raw);
    assert_eq!(fs::read(zpath).unwrap(), zst);
    assert!(a.archived);
}

fn dated_rollout(id: &str) -> String {
    let start = "2026-11-30T03:00:00Z";
    let latest = "2026-12-10T03:00:00Z";
    [
        json!({"timestamp":start,"type":"session_meta","payload":{"id":id,"cwd":"/sample","timestamp":start}}),
        json!({"timestamp":start,"type":"event_msg","payload":{"type":"user_message","message":"First question"}}),
        json!({"timestamp":latest,"type":"event_msg","payload":{"type":"agent_message","message":"Recent reply"}}),
    ].map(|v|v.to_string()).join("\n") + "\n"
}

#[test]
fn codex_sidebar_review_resumed_chats_use_last_message_not_title_edit() {
    let f = Fixture::new();
    let dir = f.0.join("sessions");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("rollout-raw.jsonl"), dated_rollout("raw")).unwrap();
    let zst = zstd::stream::encode_all(dated_rollout("compressed").as_bytes(), 1).unwrap();
    fs::write(dir.join("rollout-compressed.jsonl.zst"), zst).unwrap();
    let index = ["raw", "compressed"]
        .map(|id| {
            json!({"id":id,"thread_name":"Saved title","updated_at":"2026-11-30T03:00:00Z"})
                .to_string()
        })
        .join("\n");
    fs::write(f.0.join("session_index.jsonl"), index).unwrap();
    let nav = navigation_in(&f.0, false, false).unwrap();
    assert_eq!(nav.rows.len(), 2);
    let expected = parse_iso8601_ms("2026-12-10T03:00:00Z").unwrap() as u64;
    for row in nav.rows {
        assert_eq!(row.title, "Saved title");
        assert_eq!(row.modified, expected, "{}", row.id);
    }
}

#[test]
fn codex_sidebar_review_bookmark_lists_and_reads_external_chat() {
    let f = Fixture::new();
    let dir = f.0.join("external");
    fs::create_dir(&dir).unwrap();
    let file = dir.join("external-chat.jsonl");
    fs::write(&file, dated_rollout("external-chat")).unwrap();
    let page =
        codex_sidebar_page(format!("bookmark:{}", dir.display()), 0, 20, false, false).unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(std::path::Path::new(&page.sessions[0].path), file);
    let msgs = crate::read_session("codex".into(), page.sessions[0].path.clone(), None).unwrap();
    assert!(msgs
        .iter()
        .flat_map(|m| &m.blocks)
        .any(|b| b.text.as_deref() == Some("Recent reply")));
}

#[test]
fn codex_sidebar_native_snapshot_and_current_preferences() {
    let f = Fixture::new();
    f.state(json!({"pinned-thread-ids":["stale"],"local-projects":{"stale":{"name":"Legacy"}}}));
    let d = rusqlite::Connection::open(f.0.join(".codex-global-state.sqlite")).unwrap();
    d.execute_batch("CREATE TABLE settings(scope TEXT,key TEXT,value TEXT)")
        .unwrap();
    let put = |scope: &str, k: &str, v: serde_json::Value| {
        d.execute(
            "INSERT INTO settings VALUES(?,?,?)",
            rusqlite::params![scope, k, v.to_string()],
        )
        .unwrap();
    };
    put("global", "pinned-thread-ids", json!(["now"]));
    put("global", "local-projects", json!({"real":{"name":"New"}}));
    put(
        "global",
        "sidebar-project-thread-orders",
        json!({"legacy":{"threadIds":["b","a"]}}),
    );
    put(
        "electron-owner-atoms:test",
        "sidebar-custom-sections-v3",
        json!({"account":{
        "sections":[{"id":"front","name":"Saved","itemKeys":["codex:project:legacy","codex:thread:local:b"],"hostSectionIds":{"local":"native"}}],
        "sectionOrder":["custom:front"],"collapsedSectionIds":["front"]}}),
    );
    let db = rusqlite::Connection::open(f.0.join("state_5.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE threads(id TEXT,thread_section_id TEXT,section_position INT,recency_at_ms INT);
      INSERT INTO threads VALUES('b','native',0,123456);
      CREATE TABLE thread_sections(id TEXT,name TEXT);INSERT INTO thread_sections VALUES('native','Saved');
      CREATE TABLE thread_read_receipts(thread_id TEXT,first_unread_turn TEXT);INSERT INTO thread_read_receipts VALUES('b','turn');").unwrap();
    let history = rusqlite::Connection::open_in_memory().unwrap();
    history.execute_batch("CREATE TABLE thread_turns(thread_id TEXT,status TEXT,rollout_ordinal INT);
        INSERT INTO thread_turns VALUES('a','inProgress',0),('a','completed',1),('b','inProgress',0);").unwrap();
    put(
        "global",
        "electron-thread-read-state-v1",
        json!({"unreadByIdentity":{"account":{"local:one":["a"],"durable:other":["b"]}}}),
    );
    let (g, o) = layout::preferences(&f.0).unwrap();
    let reg = Registry::from_preferences(&f.0, &g).unwrap();
    assert!(reg.projects.contains_key("real") && !reg.projects.contains_key("stale"));
    let s = layout::snapshot(
        &f.0,
        &g,
        &o,
        &HashMap::from([("legacy".into(), "real".into())]),
        Some(&history),
    )
    .unwrap();
    let l = serde_json::to_value(&s.layout).unwrap();
    assert_eq!(l["pinned"], json!(["t:now"]));
    assert_eq!(
        l["sections"],
        json!([{"id":"custom:front","name":"Saved","collapsed":true,"items":["p:real","t:b"]}])
    );
    assert_eq!(l["projectThreads"]["real"], json!(["b", "a"]));
    assert_eq!(s.recency["b"], 123456);
    assert_eq!(s.unread, HashSet::from(["a".into()]));
    assert!(s.running.contains("b") && !s.running.contains("a"));
}

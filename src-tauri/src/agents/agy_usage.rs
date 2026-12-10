//! Antigravity IDE stores one CortexStepGeneratorMetadata per inference in
//! conversations/<id>.db. Decode only metering fields; prompts and tool arguments are skipped.
use super::*;
use prost::Message;
use rusqlite::{Connection, OpenFlags};

#[derive(Clone, PartialEq, Message)]
struct Generation {
    #[prost(uint32, repeated, packed = "true", tag = "2")]
    steps: Vec<u32>,
    #[prost(message, optional, tag = "1")]
    chat: Option<ChatModel>,
}
#[derive(Clone, PartialEq, Message)]
struct ChatModel {
    #[prost(message, optional, tag = "4")]
    usage: Option<ModelUsage>,
    #[prost(message, optional, tag = "9")]
    start: Option<Start>,
    #[prost(string, tag = "19")]
    model: String,
    #[prost(string, tag = "21")]
    display: String,
}
#[derive(Clone, PartialEq, Message)]
struct ModelUsage {
    #[prost(uint64, optional, tag = "2")]
    input: Option<u64>,
    #[prost(uint64, optional, tag = "3")]
    output: Option<u64>,
    #[prost(uint64, optional, tag = "4")]
    write: Option<u64>,
    #[prost(uint64, optional, tag = "5")]
    read: Option<u64>,
    #[prost(uint64, optional, tag = "9")]
    thinking: Option<u64>,
    #[prost(uint64, optional, tag = "10")]
    response: Option<u64>,
    #[prost(string, tag = "7")]
    message_id: String,
    #[prost(string, tag = "11")]
    response_id: String,
    #[prost(string, tag = "12")]
    provider_id: String,
}
#[derive(Clone, PartialEq, Message)]
struct Start {
    #[prost(message, optional, tag = "4")]
    created: Option<Stamp>,
}
#[derive(Clone, PartialEq, Message)]
struct Step {
    #[prost(message, optional, tag = "1")]
    created: Option<Stamp>,
}
#[derive(Clone, PartialEq, Message)]
struct Stamp {
    #[prost(int64, tag = "1")]
    seconds: i64,
    #[prost(int32, tag = "2")]
    nanos: i32,
}
impl Stamp {
    fn ms(&self) -> Option<i64> {
        chrono::DateTime::from_timestamp(self.seconds, self.nanos.try_into().ok()?)
            .map(|t| t.timestamp_millis())
            .filter(|&t| t > 0)
    }
}

/// Missing columns / unsupported schemas are reported, never mistaken for recorded zero usage.
pub(super) fn database_turns(path: &Path) -> Result<Vec<Turn>, String> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| e.to_string())?;
    let mut stm = conn
        .prepare("SELECT idx,metadata FROM steps WHERE metadata IS NOT NULL")
        .map_err(|e| e.to_string())?;
    let mut cursor = stm.query([]).map_err(|e| e.to_string())?;
    let mut times = HashMap::new();
    while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
        let Ok(idx) = row.get::<_, u32>(0) else {
            continue;
        };
        let Some(b) = row.get_ref(1).ok().and_then(|v| v.as_blob().ok()) else {
            continue;
        };
        if let Some(t) = Step::decode(b)
            .ok()
            .and_then(|s| s.created)
            .and_then(|s| s.ms())
        {
            times.insert(idx, t);
        }
    }
    let mut stm = conn
        .prepare("SELECT idx,data FROM gen_metadata ORDER BY idx")
        .map_err(|e| e.to_string())?;
    let mut cursor = stm.query([]).map_err(|e| e.to_string())?;
    let mut turns = Vec::new();
    while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
        let Some(b) = row.get_ref(1).ok().and_then(|v| v.as_blob().ok()) else {
            continue;
        };
        let Ok(g) = Generation::decode(b) else {
            continue;
        };
        let Some(ch) = g.chat else { continue };
        let at = ch
            .start
            .and_then(|s| s.created)
            .and_then(|s| s.ms())
            .or_else(|| g.steps.iter().find_map(|idx| times.get(idx).copied()));
        // Do not move undated invocations into today using a live database's mtime.
        let Some(at) = at else { continue };
        let model = if ch.model.is_empty() {
            ch.display
        } else {
            ch.model
        };
        let mut call = CallRecord {
            model,
            ..Default::default()
        };
        if let Some(u) = ch.usage {
            let id = [u.response_id, u.provider_id, u.message_id]
                .into_iter()
                .find(|s| !s.is_empty());
            call.message_id = id.map(|s| format!("agy:{s}"));
            let has_usage = [u.input, u.output, u.write, u.read, u.thinking, u.response]
                .iter()
                .any(Option::is_some);
            if has_usage {
                let think = u.thinking.unwrap_or(0);
                // ModelUsageStats partitions *uncached* input, cache reads and writes.
                // Its output is inclusive of thinking; do not charge those tokens twice.
                call.usage = UsageSummary {
                    input_tokens: u.input.unwrap_or(0),
                    cache_read_input_tokens: u.read.unwrap_or(0),
                    cache_creation_input_tokens: u.write.unwrap_or(0),
                    reasoning_output_tokens: think,
                    output_tokens: u
                        .output
                        .map(|n| n.saturating_sub(think))
                        .unwrap_or(u.response.unwrap_or(0)),
                    ..Default::default()
                }
                .finalize();
                if let Some(cost) = crate::stats::pricing::cost_usd_antigravity(&call.model, &call.usage)
                {
                    call.cost_usd = cost;
                    call.cost_source = crate::stats::types::CostSource::Catalog;
                } else {
                    call.pricing_missing = true;
                    call.cost_source = crate::stats::types::CostSource::Unpriced;
                }
            } else {
                call.cost_source = crate::stats::types::CostSource::Unmetered;
            }
        } else {
            call.cost_source = crate::stats::types::CostSource::Unmetered;
        }
        turns.push(Turn {
            timestamp_ms: at,
            calls: vec![call],
            ..Default::default()
        });
    }
    Ok(turns)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn db_only_and_cross_profile_ledgers_keep_one_identity_and_fallback() {
        let f = super::super::tests::StorageFixture::new();
        let id = "11111111-2222-3333-4444-555555555555";
        let ide = f.0.join("antigravity");
        let cli = f.0.join("antigravity-cli");
        let folder = cli.join("brain").join(id).join(".system_generated/logs");
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(ide.join("conversations")).unwrap();
        let db = ide.join("conversations").join(format!("{id}.db"));
        Connection::open(&db)
            .unwrap()
            .execute("CREATE TABLE old_schema(x)", [])
            .unwrap();
        let transcript = folder.join("transcript_full.jsonl");
        fs::write(
            &transcript,
            r#"{"source":"MODEL","type":"PLANNER_RESPONSE","content":"A visible reply."}"#,
        )
        .unwrap();
        assert_eq!(stats_db_for(&transcript).as_deref(), Some(db.as_path()));
        assert_eq!(stats_session_at(&ide, &db).unwrap().id, id);
        assert_eq!(stats_session_at(&cli, &transcript).unwrap().id, id);
        let fallback = AgySource.read_turns(transcript.to_str().unwrap()).unwrap();
        assert_eq!(
            fallback[0].calls[0].cost_source,
            crate::stats::types::CostSource::TranscriptOnly
        );
        assert_eq!(fallback[0].calls[0].call_count, 0);
    }

    #[test]
    fn linked_steps_count_once_with_real_time_and_partitioned_usage() {
        let f = super::super::tests::StorageFixture::new();
        let path = f.0.join("usage.db");
        let c = Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE steps (idx INTEGER,metadata BLOB);CREATE TABLE gen_metadata(idx INTEGER,data BLOB)").unwrap();
        let step = Step {
            created: Some(Stamp {
                seconds: 1000,
                nanos: 0,
            }),
        }
        .encode_to_vec();
        for i in [3, 4] {
            c.execute(
                "INSERT INTO steps VALUES (?1,?2)",
                rusqlite::params![i, &step],
            )
            .unwrap();
        }
        let g = Generation {
            steps: vec![3, 4],
            chat: Some(ChatModel {
                model: "unknown-meter-model".into(),
                usage: Some(ModelUsage {
                    input: Some(7),
                    read: Some(90),
                    output: Some(30),
                    thinking: Some(20),
                    response: Some(10),
                    response_id: "sample-1".into(),
                    ..Default::default()
                }),
                ..Default::default()
            }),
        };
        c.execute(
            "INSERT INTO gen_metadata VALUES (0,?1)",
            [g.encode_to_vec()],
        )
        .unwrap();
        c.execute("INSERT INTO gen_metadata VALUES (1,?1)", [vec![255u8]])
            .unwrap();
        let turns = database_turns(&path).unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].timestamp_ms, 1_000_000);
        let a = &turns[0].calls[0];
        assert_eq!(a.message_id.as_deref(), Some("agy:sample-1"));
        assert_eq!(a.usage.total, 127);
        assert_eq!(a.usage.output_tokens, 10);
        assert!(a.pricing_missing);
    }
}

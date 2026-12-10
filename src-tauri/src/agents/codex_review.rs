//! Historical billing evidence for the Codex approval reviewer. Never inspect auth.json.
use super::{codex_usage_fields, parse_iso8601_ms, CodexUsageFields};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    io::BufRead,
};

#[derive(Default, Clone, Copy)]
pub(super) struct Context {
    native: Option<bool>,
    chatgpt: Option<bool>,
    free: Option<bool>,
    account_scoped: bool,
}
impl Context {
    pub(super) fn session(v: &Value) -> Self {
        let mut c = Self::default().overlay(v);
        c.account_scoped = v["account_scoped"] == true
            && v["creator_account_id"]
                .as_str()
                .is_some_and(|s| !s.is_empty());
        c
    }

    pub(super) fn has_billing_update(v: &Value) -> bool {
        [
            "model_provider",
            "provider_id",
            "provider",
            "auth_mode",
            "auth_method",
            "plan_type",
        ]
        .iter()
        .any(|key| v[*key].as_str().is_some_and(|s| !s.is_empty()))
    }

    pub(super) fn overlay(mut self, v: &Value) -> Self {
        if let Some(p) = v["model_provider"]
            .as_str()
            .or_else(|| v["provider_id"].as_str())
            .or_else(|| v["provider"].as_str())
        {
            let native = p.trim().eq_ignore_ascii_case("openai");
            if self.native.is_some_and(|old| old != native) {
                self.chatgpt = None;
                self.free = None;
                self.account_scoped = false;
            }
            self.native = Some(native);
        }
        if let Some(mode) = v["auth_mode"]
            .as_str()
            .or_else(|| v["auth_method"].as_str())
        {
            let chatgpt = mode.trim().eq_ignore_ascii_case("chatgpt");
            if self.chatgpt != Some(chatgpt) {
                self.free = None;
            }
            self.chatgpt = Some(chatgpt);
        }
        if let Some(plan) = plan(&v["plan_type"]) {
            self.free = Some(plan);
        }
        self
    }

    pub(super) fn included(self, receipt: Receipt) -> bool {
        if self.native == Some(false) || self.chatgpt == Some(false) {
            return false;
        }
        // A creator alone cannot certify a later login. Only accept an official
        // account-scoped rollout plus the Codex entitlement on THIS response.
        let own_quota =
            self.native == Some(true) && self.account_scoped && receipt.quota_free.is_some();
        (self.chatgpt == Some(true) || own_quota)
            && self.free != Some(true)
            && receipt.quota_free != Some(true)
    }
}

fn plan(value: &Value) -> Option<bool> {
    match value.as_str()?.trim().to_ascii_lowercase().as_str() {
        "free" => Some(true),
        "go" | "plus" | "pro" | "prolite" | "pro_lite" | "team" | "business" | "enterprise"
        | "edu" => Some(false),
        _ => None,
    }
}
pub(super) fn recorded_usd(v: &Value) -> Option<f64> {
    [
        &v["cost_usd"],
        &v["usage"]["cost_usd"],
        &v["usage"]["cost"]["total"],
    ]
    .into_iter()
    .find_map(|n| n.as_f64().filter(|f| f.is_finite() && *f >= 0.0))
}
#[derive(Clone, Copy, Default)]
pub(super) struct Receipt {
    quota_free: Option<bool>,
    pub(super) cost: Option<f64>,
}
impl Receipt {
    pub(super) fn from_event(v: &Value) -> Self {
        let limits = &v["rate_limits"];
        let quota_free = if limits["limit_id"] == "codex" {
            plan(&limits["plan_type"])
        } else {
            None
        };
        Self {
            quota_free,
            cost: recorded_usd(v).or_else(|| recorded_usd(&v["info"]["last_token_usage"])),
        }
    }
}

struct Link {
    id: String,
    turn: String,
    time: i64,
    usage: CodexUsageFields,
    cumulative: Option<CodexUsageFields>,
    receipt: Option<Receipt>,
}
/// The compatibility snapshot may precede OR follow its associated request.
pub(super) fn ledger_index(reader: impl BufRead) -> std::io::Result<(HashSet<String>, HashMap<String, Receipt>)> {
    let mut turns = HashSet::new();
    let mut result = HashMap::new();
    let mut pending: Option<Link> = None;
    let mut turn = String::new();
    for line in reader.lines() {
        let line = line?;
        if ![
            "\"token_usage_record\"",
            "\"token_count\"",
            "\"turn_context\"",
            "\"task_started\"",
            "\"thread_settings_applied\"",
        ]
        .iter()
        .any(|tag| line.contains(tag))
        {
            continue;
        }
        let Ok(j) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let p = &j["payload"];
        let ty = j["type"].as_str().unwrap_or_default();
        if ty == "turn_context"
            || (ty == "event_msg"
                && (p["type"] == "task_started"
                    || (p["type"] == "thread_settings_applied"
                        && Context::has_billing_update(&p["thread_settings"]))))
        {
            pending = None;
            if let Some(t) = p["turn_id"].as_str() {
                turn = t.to_owned();
            }
            continue;
        }
        let modern = ty == "token_usage_record" && p["usage"].is_object();
        if !modern && !(ty == "event_msg" && p["type"] == "token_count") {
            continue;
        }
        let logical = if modern {
            p["turn_id"].as_str().unwrap_or_default()
        } else {
            p["turn_id"].as_str().unwrap_or(&turn)
        };
        if modern && !logical.is_empty() {
            turns.insert(logical.to_owned());
        }
        let usage = if modern {
            &p["usage"]
        } else {
            &p["info"]["last_token_usage"]
        };
        let id = p["response_id"].as_str().unwrap_or_default();
        let time = j["timestamp"]
            .as_str()
            .and_then(parse_iso8601_ms)
            .unwrap_or(0);
        if logical.is_empty() || !usage.is_object() || (modern && id.is_empty()) || time <= 0 {
            pending = None;
            continue;
        }
        let cur = Link {
            id: id.to_owned(),
            turn: logical.to_owned(),
            usage: codex_usage_fields(usage),
            cumulative: (if modern {
                &p["thread_token_usage"]
            } else {
                &p["info"]["total_token_usage"]
            })
            .as_object()
            .and_then(|u| u.get("total_tokens"))
            .and_then(Value::as_u64)
            .map(|_| {
                codex_usage_fields(if modern {
                    &p["thread_token_usage"]
                } else {
                    &p["info"]["total_token_usage"]
                })
            }),
            time,
            receipt: (!modern).then(|| Receipt::from_event(p)),
        };
        if let Some(prev) = pending.take() {
            if prev.receipt.is_some() != cur.receipt.is_some()
                && prev.turn == cur.turn
                && prev.usage == cur.usage
                // A matching response ID, or the corresponding cumulative ledger, distinguishes
                // two adjacent requests with coincidentally identical per-call token counts.
                && ((!prev.id.is_empty() && prev.id == cur.id)
                    || (prev.cumulative.is_some() && prev.cumulative == cur.cumulative))
                && prev.time.abs_diff(cur.time) <= 1000
                && (prev.id.is_empty() || cur.id.is_empty() || prev.id == cur.id)
            {
                let (req, receipt) = if modern {
                    (&cur, prev.receipt)
                } else {
                    (&prev, cur.receipt)
                };
                if let Some(receipt) = receipt {
                    result.insert(req.id.clone(), receipt);
                }
                continue;
            }
        }
        pending = Some(cur);
    }
    Ok((turns, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::types::CostSource;
    use serde_json::json;

    #[test]
    fn subscription_needs_historical_login_or_linked_account_evidence() {
        let empty = Receipt::default();
        let pro =
            Receipt::from_event(&json!({"rate_limits":{"limit_id":"codex","plan_type":"pro"}}));
        let free =
            Receipt::from_event(&json!({"rate_limits":{"limit_id":"codex","plan_type":"free"}}));
        let native = Context::session(&json!({"model_provider":"openai"}));
        assert!(!native.included(pro));
        assert!(native
            .overlay(&json!({"auth_mode":"chatgpt"}))
            .included(empty));
        assert!(!native
            .overlay(&json!({"auth_mode":"chatgpt","plan_type":"free"}))
            .included(pro));
        let ctx = Context::session(
            &json!({"model_provider":"openai","account_scoped":true,"creator_account_id":"test"}),
        );
        assert!(ctx.included(pro));
        assert!(!ctx.included(free));
        assert!(!ctx.included(empty));
        assert!(!ctx.overlay(&json!({"auth_mode":"api_key"})).included(pro));
        assert!(!ctx
            .overlay(&json!({"model_provider":"chatgpt-api","auth_mode":"chatgpt"}))
            .included(pro));
        assert!(!ctx.included(Receipt::from_event(
            &json!({"rate_limits":{"limit_id":"other","plan_type":"pro"}})
        )));
    }

    #[test]
    fn delayed_request_uses_its_own_turn_authentication_and_model() {
        let mut rows = vec![
            json!({"type":"session_meta","payload":{"id":"roll","model_provider":"openai","auth_mode":"chatgpt","plan_type":"pro"}}),
            json!({"type":"turn_context","payload":{"turn_id":"a","auth_mode":"api_key","model":"codex-auto-review"}}),
            json!({"type":"event_msg","payload":{"type":"thread_settings_applied","thread_id":"roll","thread_settings":{"model":"unchanged","effort":"high"}}}),
            json!({"type":"event_msg","payload":{"type":"thread_settings_applied","thread_id":"other","turn_id":"a","thread_settings":{"auth_mode":"chatgpt","plan_type":"pro"}}}),
            json!({"type":"event_msg","payload":{"type":"thread_settings_applied","thread_id":"roll","thread_settings":{"auth_mode":"chatgpt","plan_type":"pro"}}}),
            json!({"type":"turn_context","payload":{"turn_id":"b","auth_mode":"chatgpt","plan_type":"pro","model":"unrelated-b"}}),
        ];
        for (turn, id, model) in [
            ("a", "1", None),
            ("unseen", "2", Some("codex-auto-review")),
            ("b", "3", Some("codex-auto-review")),
        ] {
            rows.push(json!({"type":"token_usage_record","timestamp":"2026-12-05T02:01:01Z",
                "payload":{"turn_id":turn,"response_id":id,"model":model,"usage":{"input_tokens":5,"total_tokens":5}}}));
        }
        let p = std::env::temp_dir().join(format!("review-delayed-{}.jsonl", std::process::id()));
        std::fs::write(
            &p,
            rows.iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        let turns = super::super::read_turns(&p).unwrap();
        std::fs::remove_file(p).unwrap();
        let calls = turns.iter().flat_map(|t| &t.calls).collect::<Vec<_>>();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0].model, "codex-auto-review");
        assert_ne!(calls[0].cost_source, CostSource::CodexReviewIncluded);
        assert_ne!(calls[1].cost_source, CostSource::CodexReviewIncluded);
        assert_eq!(calls[2].cost_source, CostSource::CodexReviewIncluded);
    }
    #[test]
    fn linked_receipts_in_both_orders_do_not_leak_or_inflate_calls() {
        let mut rows = vec![
            json!({"type":"session_meta","payload":{"id":"x","model_provider":"openai",
            "account_scoped":true,"creator_account_id":"fixture"}}),
        ];
        let raw = json!({"input_tokens":10,"total_tokens":10});
        for (i, (plan, reverse, delta, auth, usd)) in [
            ("pro", false, 0, None, None),
            ("pro", true, 0, None, None),
            ("pro", false, 1, None, None),
            ("free", false, 0, None, None),
            ("pro", false, 0, Some("api_key"), None),
            ("pro", false, 0, None, Some(2.5)),
            ("free", true, 0, None, Some(0.0)),
        ]
        .into_iter()
        .enumerate()
        {
            let id = i.to_string();
            let ts = "2026-12-04T12:00:01Z";
            let n = (i + 1) * 10;
            rows.push(
                json!({"type":"turn_context","payload":{"turn_id":id,"model":"codex-auto-review"}}),
            );
            let req = json!({"type":"token_usage_record","timestamp":ts,"payload":{"thread_id":"x","turn_id":id,"response_id":id,
                "usage":raw,"auth_mode":auth,"cost_usd":usd,"thread_token_usage":{"input_tokens":n,"total_tokens":n}}});
            let echo = json!({"type":"event_msg","timestamp":ts,"payload":{"type":"token_count","info":{
                "last_token_usage":raw,"total_token_usage":{"input_tokens":n+delta,"total_tokens":n+delta}},
                "rate_limits":{"limit_id":"codex","plan_type":plan}}});
            if reverse {
                rows.extend([echo, req])
            } else {
                rows.extend([req, echo])
            }
        }
        let f = std::env::temp_dir().join(format!(
            "viewer-review-billing-{}.jsonl",
            std::process::id()
        ));
        std::fs::write(
            &f,
            rows.iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        let turns = super::super::read_turns(&f).unwrap();
        std::fs::remove_file(f).unwrap();
        let calls = turns.iter().flat_map(|t| &t.calls).collect::<Vec<_>>();
        assert_eq!(calls.len(), 7);
        assert_eq!(calls.iter().map(|c| c.usage.total).sum::<u64>(), 70);
        assert!(calls[..2]
            .iter()
            .all(|c| c.cost_source == CostSource::CodexReviewIncluded));
        assert!(calls[2..5]
            .iter()
            .all(|c| c.cost_source != CostSource::CodexReviewIncluded));
        assert_eq!(
            (calls[5].cost_source, calls[5].cost_usd),
            (CostSource::Recorded, 2.5)
        );
        assert_eq!(
            (calls[6].cost_source, calls[6].cost_usd),
            (CostSource::Recorded, 0.0)
        );
    }
}

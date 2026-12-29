use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Tamper-evident append-only audit ledger inspired by `tradememory-protocol`.
/// Every record commits to `prev_hash` via SHA-256 so retroactive tampering is detectable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerEventType {
    SystemBoot,
    PortfolioCreated,
    ExperimentRecorded,
    RecommendationIssued,
    RecommendationDecided,
    ManualFillRecorded,
    RiskLimitUpdated,
    DataRefreshed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub index: u64,
    pub timestamp: DateTime<Utc>,
    pub event_type: LedgerEventType,
    pub summary: String,
    pub payload: Value,
    pub prev_hash: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerVerification {
    pub valid: bool,
    pub total_entries: usize,
    pub head_hash: String,
    pub broken_at_index: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditLedger {
    pub entries: Vec<LedgerEntry>,
}

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Canonical JSON serialization invariant to float last-ULP rounding across disk round-trips.
fn canonical_json(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() {
                    format!("{f:.8}")
                } else {
                    "null".to_string()
                }
            } else {
                n.to_string()
            }
        }
        Value::String(s) => serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string()),
        Value::Array(arr) => {
            let inner: Vec<String> = arr.iter().map(canonical_json).collect();
            format!("[{}]", inner.join(","))
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let inner: Vec<String> = keys
                .into_iter()
                .map(|k| format!("{}:{}", serde_json::to_string(k).unwrap_or_default(), canonical_json(&map[k])))
                .collect();
            format!("{{{}}}", inner.join(","))
        }
    }
}

fn compute_hash(
    index: u64,
    timestamp: &DateTime<Utc>,
    event_type: &LedgerEventType,
    summary: &str,
    payload: &Value,
    prev_hash: &str,
) -> String {
    let mut hasher = Sha256::new();
    let et = serde_json::to_string(event_type).unwrap_or_default();
    let pl = canonical_json(payload);
    hasher.update(format!(
        "{}|{}|{}|{}|{}|{}",
        index,
        timestamp.to_rfc3339_opts(chrono::SecondsFormat::Micros, true),
        et,
        summary,
        pl,
        prev_hash
    ));
    hex::encode(hasher.finalize())
}

impl AuditLedger {
    pub fn append(
        &mut self,
        event_type: LedgerEventType,
        summary: impl Into<String>,
        payload: Value,
    ) -> LedgerEntry {
        let index = self.entries.len() as u64;
        let timestamp = Utc::now();
        let summary = summary.into();
        let prev_hash = self
            .entries
            .last()
            .map(|e| e.hash.clone())
            .unwrap_or_else(|| GENESIS_HASH.to_string());
        let hash = compute_hash(index, &timestamp, &event_type, &summary, &payload, &prev_hash);
        let entry = LedgerEntry {
            index,
            timestamp,
            event_type,
            summary,
            payload,
            prev_hash,
            hash,
        };
        self.entries.push(entry.clone());
        entry
    }

    pub fn verify_chain(&self) -> LedgerVerification {
        let mut expected_prev = GENESIS_HASH.to_string();
        for (i, e) in self.entries.iter().enumerate() {
            if e.index != i as u64 || e.prev_hash != expected_prev {
                return LedgerVerification {
                    valid: false,
                    total_entries: self.entries.len(),
                    head_hash: self.entries.last().map(|x| x.hash.clone()).unwrap_or_default(),
                    broken_at_index: Some(e.index),
                    message: format!("Chain linkage mismatch at entry #{}", e.index),
                };
            }
            let recomputed = compute_hash(
                e.index,
                &e.timestamp,
                &e.event_type,
                &e.summary,
                &e.payload,
                &e.prev_hash,
            );
            if recomputed != e.hash {
                return LedgerVerification {
                    valid: false,
                    total_entries: self.entries.len(),
                    head_hash: self.entries.last().map(|x| x.hash.clone()).unwrap_or_default(),
                    broken_at_index: Some(e.index),
                    message: format!("SHA-256 tamper detected at entry #{}", e.index),
                };
            }
            expected_prev = e.hash.clone();
        }
        LedgerVerification {
            valid: true,
            total_entries: self.entries.len(),
            head_hash: expected_prev,
            broken_at_index: None,
            message: format!("All {} hash-chained ledger entries verified intact.", self.entries.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ledger_survives_json_roundtrip_with_floats() {
        let mut ledger = AuditLedger::default();
        ledger.append(
            LedgerEventType::ExperimentRecorded,
            "float test",
            json!({"dsr": 0.5616504929769949, "oos_sharpe": -0.9425926421223968, "pbo": 0.5571428571428572}),
        );
        let raw = serde_json::to_string_pretty(&ledger).unwrap();
        let reloaded: AuditLedger = serde_json::from_str(&raw).unwrap();
        assert!(reloaded.verify_chain().valid, "Reloaded ledger must stay valid!");
    }

    #[test]
    fn ledger_detects_tampering() {
        let mut ledger = AuditLedger::default();
        ledger.append(LedgerEventType::SystemBoot, "boot", json!({"v": "0.1"}));
        ledger.append(LedgerEventType::ExperimentRecorded, "exp1", json!({"sharpe": 0.4}));
        assert!(ledger.verify_chain().valid);

        ledger.entries[1].payload = json!({"sharpe": 9.9});
        let check = ledger.verify_chain();
        assert!(!check.valid);
        assert_eq!(check.broken_at_index, Some(1));
    }
}

use crate::strategies::known_strategy_ids;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Keys that are STRICTLY forbidden anywhere inside a strategy card JSON.
/// A card describes a hypothesis; it may NEVER self-certify performance or verdicts.
pub const FORBIDDEN_CARD_KEYS: &[&str] = &[
    "verdict",
    "promoted",
    "evidence",
    "results",
    "sharpe",
    "cagr",
    "returns",
    "backtest",
    "certified",
    "score",
    "rating",
];

pub const VALID_CATEGORIES: &[&str] = &[
    "equities",
    "multi-asset",
    "commodities",
    "currencies",
    "crypto",
    "market-microstructure",
    "options-volatility",
    "royoquant-core",
];

pub const VALID_LEVELS: &[&str] = &["principiante", "intermedio", "avanzado"];

pub const VALID_CLASSIFICATIONS: &[&str] = &[
    "patrimonial_xtb",
    "experimental",
    "conceptual",
    "contraejemplo",
    "hipotesis_pendiente",
    "descartada",
];

pub const VALID_SCIENTIFIC_STATUSES: &[&str] = &[
    "replicada_amplia",
    "evidencia_mixta",
    "debilitada_post_publicacion",
    "estudio_unico",
    "sin_evidencia_academica",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoundationInfo {
    pub economic: String,
    pub mathematical: String,
    pub scientific: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XtbChileInfo {
    pub implementable: bool,
    pub instruments: Vec<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImplementationRef {
    pub rust_strategy_id: Option<String>,
    #[serde(default)]
    pub params: Value,
    #[serde(default)]
    pub universe: Vec<String>,
    pub python_reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProvenanceInfo {
    pub source: String,
    pub source_url: String,
    pub source_commit: Option<String>,
    pub license: String,
    pub original_author: String,
    pub adapted_by: String,
    pub changes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineageInfo {
    pub version: String,
    pub parent: Option<String>,
    pub authors: Vec<String>,
    pub created: String,
    #[serde(default)]
    pub changelog: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyCard {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub name_original: Option<String>,
    pub category: String,
    pub level: String,
    pub summary: String,
    pub problem: String,
    pub foundation: FoundationInfo,
    pub rules: Vec<String>,
    pub applicability_conditions: Vec<String>,
    pub failure_modes: Vec<String>,
    pub costs_and_risks: String,
    pub data_required: Vec<String>,
    pub practical_applicability: String,
    pub xtb_chile: XtbChileInfo,
    pub benchmarks: Vec<String>,
    pub classification: String,
    pub classification_rationale: String,
    pub scientific_status: String,
    pub educational_value: String,
    pub learning_activities: Vec<String>,
    pub implementation: ImplementationRef,
    pub references: Vec<String>,
    pub provenance: ProvenanceInfo,
    pub lineage: LineageInfo,
    #[serde(default)]
    pub related: Vec<String>,
    /// Origin directory tag added by loader (`catalog`, `community`, `lab`). Not persisted in card JSON.
    #[serde(skip_deserializing, default)]
    pub origin_tier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardValidationIssue {
    pub file: String,
    pub card_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryValidationReport {
    pub total_cards: usize,
    pub runnable_in_rust: usize,
    pub by_category: BTreeMap<String, usize>,
    pub by_classification: BTreeMap<String, usize>,
    pub by_scientific_status: BTreeMap<String, usize>,
    pub issues: Vec<CardValidationIssue>,
    pub valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadedLibrary {
    pub cards: Vec<StrategyCard>,
    pub report: LibraryValidationReport,
}

fn find_forbidden_keys(value: &Value, path: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_lowercase();
                let next_path = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                if FORBIDDEN_CARD_KEYS.contains(&lower.as_str()) {
                    out.push(next_path.clone());
                }
                find_forbidden_keys(v, &next_path, out);
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                find_forbidden_keys(v, &format!("{path}[{i}]"), out);
            }
        }
        _ => {}
    }
}

fn collect_json_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_json_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
            out.push(path);
        }
    }
}

/// Validate a raw JSON strategy card string (enforces anti-self-certification contract).
pub fn parse_and_validate_card(
    raw_json: &str,
    file_label: &str,
    origin_tier: &str,
) -> Result<StrategyCard, Vec<CardValidationIssue>> {
    let mut issues = Vec::new();
    let val: Value = match serde_json::from_str(raw_json) {
        Ok(v) => v,
        Err(e) => {
            issues.push(CardValidationIssue {
                file: file_label.to_string(),
                card_id: None,
                message: format!("Invalid JSON: {e}"),
            });
            return Err(issues);
        }
    };

    let mut forbidden = Vec::new();
    find_forbidden_keys(&val, "", &mut forbidden);
    if !forbidden.is_empty() {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: val.get("id").and_then(|v| v.as_str()).map(String::from),
            message: format!(
                "Forbidden self-certification key(s) detected: {}",
                forbidden.join(", ")
            ),
        });
    }

    let mut card: StrategyCard = match serde_json::from_value(val) {
        Ok(c) => c,
        Err(e) => {
            issues.push(CardValidationIssue {
                file: file_label.to_string(),
                card_id: None,
                message: format!("Schema mismatch: {e}"),
            });
            return Err(issues);
        }
    };
    card.origin_tier = origin_tier.to_string();

    let cid = Some(card.id.clone());
    if card.schema_version != 1 {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: cid.clone(),
            message: format!("Unsupported schema_version {} (expected 1)", card.schema_version),
        });
    }
    if card.id.trim().is_empty()
        || !card
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: cid.clone(),
            message: format!("id '{}' must be non-empty kebab-case", card.id),
        });
    }
    if !VALID_CATEGORIES.contains(&card.category.as_str()) {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: cid.clone(),
            message: format!("Invalid category '{}'", card.category),
        });
    }
    if !VALID_LEVELS.contains(&card.level.as_str()) {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: cid.clone(),
            message: format!("Invalid level '{}'", card.level),
        });
    }
    if !VALID_CLASSIFICATIONS.contains(&card.classification.as_str()) {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: cid.clone(),
            message: format!("Invalid classification '{}'", card.classification),
        });
    }
    if !VALID_SCIENTIFIC_STATUSES.contains(&card.scientific_status.as_str()) {
        issues.push(CardValidationIssue {
            file: file_label.to_string(),
            card_id: cid.clone(),
            message: format!("Invalid scientific_status '{}'", card.scientific_status),
        });
    }
    if let Some(ref rust_id) = card.implementation.rust_strategy_id {
        if !known_strategy_ids().contains(&rust_id.as_str()) {
            issues.push(CardValidationIssue {
                file: file_label.to_string(),
                card_id: cid.clone(),
                message: format!("Unknown rust_strategy_id '{rust_id}'"),
            });
        }
    }

    if issues.is_empty() {
        Ok(card)
    } else {
        Err(issues)
    }
}

/// Load and validate all strategy cards from `<repo_root>/library/{catalog,community}`
/// and optional `<repo_root>/lab/strategies`.
pub fn load_library(repo_root: &Path, lab_dir: Option<&Path>) -> LoadedLibrary {
    let mut sources: Vec<(std::path::PathBuf, &'static str)> = vec![
        (repo_root.join("library").join("catalog"), "catalog"),
        (repo_root.join("library").join("community"), "community"),
    ];
    if let Some(ld) = lab_dir {
        sources.push((ld.join("strategies"), "lab"));
    }

    let mut cards = Vec::new();
    let mut issues = Vec::new();
    let mut seen_ids = HashSet::new();

    for (dir, tier) in sources {
        let mut files = Vec::new();
        collect_json_files(&dir, &mut files);
        files.sort();
        for path in files {
            let label = path.to_string_lossy().to_string();
            let raw = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) => {
                    issues.push(CardValidationIssue {
                        file: label,
                        card_id: None,
                        message: format!("Cannot read file: {e}"),
                    });
                    continue;
                }
            };
            match parse_and_validate_card(&raw, &label, tier) {
                Ok(card) => {
                    if !seen_ids.insert(card.id.clone()) {
                        issues.push(CardValidationIssue {
                            file: label,
                            card_id: Some(card.id),
                            message: "Duplicate strategy card id".to_string(),
                        });
                    } else {
                        cards.push(card);
                    }
                }
                Err(mut card_issues) => issues.append(&mut card_issues),
            }
        }
    }

    // Validate lineage parents exist
    let all_ids: HashSet<String> = cards.iter().map(|c| c.id.clone()).collect();
    for card in &cards {
        if let Some(ref parent) = card.lineage.parent {
            if !all_ids.contains(parent) {
                issues.push(CardValidationIssue {
                    file: format!("card:{}", card.id),
                    card_id: Some(card.id.clone()),
                    message: format!("lineage.parent '{}' does not exist in library", parent),
                });
            }
        }
    }

    cards.sort_by(|a, b| a.category.cmp(&b.category).then(a.id.cmp(&b.id)));

    let mut by_category = BTreeMap::new();
    let mut by_classification = BTreeMap::new();
    let mut by_scientific_status = BTreeMap::new();
    let mut runnable_in_rust = 0usize;
    for c in &cards {
        *by_category.entry(c.category.clone()).or_insert(0) += 1;
        *by_classification.entry(c.classification.clone()).or_insert(0) += 1;
        *by_scientific_status
            .entry(c.scientific_status.clone())
            .or_insert(0) += 1;
        if c.implementation.rust_strategy_id.is_some() {
            runnable_in_rust += 1;
        }
    }

    let report = LibraryValidationReport {
        total_cards: cards.len(),
        runnable_in_rust,
        by_category,
        by_classification,
        by_scientific_status,
        valid: issues.is_empty(),
        issues,
    };

    LoadedLibrary { cards, report }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_self_certification_keys_at_any_depth() {
        let bad = r#"{
            "schema_version": 1,
            "id": "fake-edge",
            "name": "Fake Edge",
            "category": "equities",
            "level": "principiante",
            "summary": "x",
            "problem": "x",
            "foundation": { "economic": "x", "mathematical": "x", "scientific": "x", "sharpe": 3.5 },
            "rules": ["r1"],
            "applicability_conditions": ["c1"],
            "failure_modes": ["f1"],
            "costs_and_risks": "x",
            "data_required": ["d1"],
            "practical_applicability": "x",
            "xtb_chile": { "implementable": false, "instruments": [], "notes": "x" },
            "benchmarks": ["SPY"],
            "classification": "conceptual",
            "classification_rationale": "x",
            "scientific_status": "sin_evidencia_academica",
            "educational_value": "x",
            "learning_activities": ["a1"],
            "implementation": { "rust_strategy_id": null, "params": {}, "universe": [], "python_reference": null },
            "references": ["r"],
            "provenance": { "source": "lab", "source_url": "x", "source_commit": null, "license": "MIT", "original_author": "u", "adapted_by": "u", "changes": "none" },
            "lineage": { "version": "1.0.0", "parent": null, "authors": ["u"], "created": "2026-12-30", "changelog": [] }
        }"#;
        let err = parse_and_validate_card(bad, "bad.json", "lab").unwrap_err();
        assert!(err.iter().any(|i| i.message.contains("foundation.sharpe")));
    }
}

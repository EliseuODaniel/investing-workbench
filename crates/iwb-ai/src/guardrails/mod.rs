//! Deterministic educational-research guardrails:
//! - Prompt length & safety validation
//! - Strict parser & validator for fenced ```iwb-visual JSON blocks with allowlisted UI actions
//! - BiasMix-Finance post-generation mathematical portfolio validator (weights sum to 100%,
//!   concentration/risk checks, non-recommendation historical research disclosure)

use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::{AiError, AiResult};
use crate::types::IwbVisualSpec;

pub const DEFAULT_RESEARCH_DISCLAIMER: &str =
    "Historical simulation and educational research only — not personalized financial advice.";

/// Allowlisted safe UI action IDs permitted in `IwbVisualSpec::ActionChip`.
pub const ALLOWED_ACTION_IDS: &[&str] = &[
    "apply_comparison",
    "open_preset",
    "open_fixed_income_gross_up",
    "open_stress_test",
    "run_montecarlo",
    "open_allocation",
    "open_pairs_lab",
];

pub const WEIGHT_SUM_TOLERANCE_PCT: f64 = 0.5;
pub const HIGH_CONCENTRATION_THRESHOLD_PCT: f64 = 50.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardrailVerdict {
    pub allowed: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualParseResult {
    pub cleaned_markdown: String,
    pub visuals: Vec<IwbVisualSpec>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortfolioWeightItem {
    pub label: String,
    pub weight_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortfolioGuardrailReport {
    pub detected_weights: Vec<PortfolioWeightItem>,
    pub sum_pct: Option<f64>,
    pub sum_valid: bool,
    pub warnings: Vec<String>,
}

/// Validate inbound user prompt length and basic safety bounds.
pub fn validate_prompt(prompt: &str) -> AiResult<GuardrailVerdict> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return Err(AiError::GuardrailBlocked("prompt cannot be empty".into()));
    }
    if trimmed.len() > 16_000 {
        return Err(AiError::GuardrailBlocked(
            "prompt exceeds maximum length of 16000 bytes".into(),
        ));
    }
    Ok(GuardrailVerdict {
        allowed: true,
        warnings: Vec::new(),
    })
}

/// Strictly parse and validate all fenced ```` ```iwb-visual ```` JSON blocks from markdown.
pub fn extract_and_validate_visuals(markdown: &str) -> VisualParseResult {
    static FENCE_RE: OnceLock<Regex> = OnceLock::new();
    let re = FENCE_RE.get_or_init(|| {
        Regex::new(r"(?s)```iwb-visual\s*\r?\n(.*?)\r?\n```").expect("valid fence regex")
    });

    let mut visuals = Vec::new();
    let mut warnings = Vec::new();

    for cap in re.captures_iter(markdown) {
        let raw_json = cap[1].trim();
        let Ok(mut val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
            warnings.push("Dropped malformed iwb-visual JSON block.".to_string());
            continue;
        };

        // Normalize Adro-style `"type"` alias into canonical `"kind"` if `"kind"` is absent.
        if let Some(obj) = val.as_object_mut() {
            if !obj.contains_key("kind") {
                if let Some(t) = obj.remove("type") {
                    obj.insert("kind".to_string(), t);
                }
            }
        }

        let parsed: Result<IwbVisualSpec, _> = serde_json::from_value(val);
        match parsed {
            Ok(spec) => match validate_visual_spec(&spec) {
                Ok(()) => visuals.push(spec),
                Err(reason) => warnings.push(format!("Rejected iwb-visual block: {reason}")),
            },
            Err(err) => {
                warnings.push(format!("Dropped invalid iwb-visual spec: {err}"));
            }
        }
    }

    let cleaned_markdown = re.replace_all(markdown, "").trim().to_string();
    VisualParseResult {
        cleaned_markdown,
        visuals,
        warnings,
    }
}

fn validate_visual_spec(spec: &IwbVisualSpec) -> Result<(), String> {
    match spec {
        IwbVisualSpec::Metrics { title, items } => {
            if title.trim().is_empty() || items.is_empty() || items.len() > 16 {
                return Err("metrics block must have a title and 1..=16 items".into());
            }
            Ok(())
        }
        IwbVisualSpec::Steps { title, steps } => {
            if title.trim().is_empty() || steps.is_empty() || steps.len() > 12 {
                return Err("steps block must have a title and 1..=12 steps".into());
            }
            Ok(())
        }
        IwbVisualSpec::Comparison {
            title,
            columns,
            rows,
        } => {
            if title.trim().is_empty() || columns.is_empty() || rows.is_empty() {
                return Err("comparison block must have title, columns, and rows".into());
            }
            Ok(())
        }
        IwbVisualSpec::Bars { title, bars, .. } => {
            if title.trim().is_empty() || bars.is_empty() || bars.len() > 24 {
                return Err("bars block must have a title and 1..=24 bars".into());
            }
            if bars.iter().any(|b| !b.value.is_finite()) {
                return Err("bars block contains non-finite numeric value".into());
            }
            Ok(())
        }
        IwbVisualSpec::ActionChip {
            label, action_id, ..
        } => {
            if label.trim().is_empty() {
                return Err("action_chip label cannot be empty".into());
            }
            if !ALLOWED_ACTION_IDS.contains(&action_id.as_str()) {
                return Err(format!(
                    "action_chip action_id '{action_id}' is not in the UI allowlist"
                ));
            }
            Ok(())
        }
    }
}

/// BiasMix-Finance mathematical portfolio validator:
/// Checks portfolio weights extracted from `Bars` visuals or markdown allocation lists:
/// - Flags negative/leveraged weights
/// - Checks that weights sum to 100% within `WEIGHT_SUM_TOLERANCE_PCT`
/// - Flags single-asset concentration > 50%
pub fn validate_portfolio_math(
    markdown: &str,
    visuals: &[IwbVisualSpec],
) -> PortfolioGuardrailReport {
    let mut weights: Vec<PortfolioWeightItem> = Vec::new();

    // 1. Check any Bars visual that represents portfolio weights/allocation
    for spec in visuals {
        if let IwbVisualSpec::Bars { title, unit, bars } = spec {
            let lower = title.to_ascii_lowercase();
            let looks_like_weights = unit.as_deref() == Some("%")
                && (lower.contains("weight")
                    || lower.contains("alloc")
                    || lower.contains("carteira")
                    || lower.contains("aloca")
                    || lower.contains("peso")
                    || lower.contains("portfolio"));
            if looks_like_weights {
                for b in bars {
                    weights.push(PortfolioWeightItem {
                        label: b.label.clone(),
                        weight_pct: b.value,
                    });
                }
            }
        }
    }

    // 2. Fallback: extract bulleted allocation lines like `- BOVA11: 40%` or `* SELIC: 60.0%`
    if weights.is_empty() {
        static LINE_RE: OnceLock<Regex> = OnceLock::new();
        let line_re = LINE_RE.get_or_init(|| {
            Regex::new(r"(?m)^\s*[-*]\s*\*{0,2}([\p{L}0-9_.\-+/ ]{2,32})\*{0,2}\s*:\s*(-?\d+(?:[.,]\d+)?)\s*%")
                .expect("valid allocation regex")
        });
        for cap in line_re.captures_iter(markdown) {
            let label = cap[1].trim().to_string();
            let raw_num = cap[2].replace(',', ".");
            if let Ok(val) = raw_num.parse::<f64>() {
                weights.push(PortfolioWeightItem {
                    label,
                    weight_pct: val,
                });
            }
        }
    }

    if weights.len() < 2 {
        return PortfolioGuardrailReport {
            detected_weights: weights,
            sum_pct: None,
            sum_valid: true,
            warnings: Vec::new(),
        };
    }

    let mut warnings = Vec::new();
    let mut sum = 0.0;
    for item in &weights {
        sum += item.weight_pct;
        if item.weight_pct < 0.0 {
            warnings.push(format!(
                "Portfolio guardrail: negative weight ({:.2}%) detected for '{}'.",
                item.weight_pct, item.label
            ));
        }
        if item.weight_pct > HIGH_CONCENTRATION_THRESHOLD_PCT {
            warnings.push(format!(
                "Concentration risk: '{}' represents {:.1}% (> {:.0}% threshold).",
                item.label, item.weight_pct, HIGH_CONCENTRATION_THRESHOLD_PCT
            ));
        }
    }

    let sum_valid = (sum - 100.0).abs() <= WEIGHT_SUM_TOLERANCE_PCT;
    if !sum_valid {
        warnings.push(format!(
            "Portfolio math violation: suggested weights sum to {:.2}% instead of 100% (±{:.1}%).",
            sum, WEIGHT_SUM_TOLERANCE_PCT
        ));
    }

    PortfolioGuardrailReport {
        detected_weights: weights,
        sum_pct: Some(sum),
        sum_valid,
        warnings,
    }
}

/// Validate outbound model text and ensure research disclaimers remain visible.
pub fn validate_response(response_text: &str) -> GuardrailVerdict {
    let mut warnings = Vec::new();
    let lower = response_text.to_lowercase();
    let has_disclaimer = lower.contains("educational")
        || lower.contains("historical")
        || lower.contains("históric")
        || lower.contains("não constitui recomendação")
        || lower.contains("not personalized financial advice")
        || lower.contains("not financial advice");
    if !has_disclaimer {
        warnings.push(DEFAULT_RESEARCH_DISCLAIMER.to_string());
    }
    GuardrailVerdict {
        allowed: true,
        warnings,
    }
}

/// Full post-generation pipeline: parse/validate visuals, check portfolio math, and check disclaimer.
pub fn run_response_guardrails(raw_markdown: &str) -> (String, Vec<IwbVisualSpec>, Vec<String>) {
    let parsed = extract_and_validate_visuals(raw_markdown);
    let mut warnings = parsed.warnings;

    let portfolio = validate_portfolio_math(&parsed.cleaned_markdown, &parsed.visuals);
    warnings.extend(portfolio.warnings);

    let verdict = validate_response(&parsed.cleaned_markdown);
    warnings.extend(verdict.warnings);

    (parsed.cleaned_markdown, parsed.visuals, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_valid_visuals_and_rejects_non_allowlisted_actions() {
        let md = r#"
Here is a historical comparison (educational research only).

```iwb-visual
{"kind":"metrics","title":"Key Metrics","items":[{"label":"CAGR","value":"12.1%"}]}
```

```iwb-visual
{"kind":"action_chip","label":"Compare","action_id":"apply_comparison","payload":{"assets":["BOVA11","SELIC"]}}
```

```iwb-visual
{"kind":"action_chip","label":"Dangerous","action_id":"exec_shell","payload":{"cmd":"rm -rf"}}
```
"#;
        let res = extract_and_validate_visuals(md);
        assert_eq!(res.visuals.len(), 2);
        assert_eq!(res.warnings.len(), 1);
        assert!(res.warnings[0].contains("exec_shell"));
    }

    #[test]
    fn bias_mix_finance_flags_invalid_weight_sum_and_concentration() {
        let md = "\
Suggested illustrative allocation:
- BOVA11: 65%
- SELIC: 25%
";
        let report = validate_portfolio_math(md, &[]);
        assert!(!report.sum_valid);
        assert!((report.sum_pct.unwrap() - 90.0).abs() < 1e-9);
        assert!(report.warnings.iter().any(|w| w.contains("Concentration risk")));
        assert!(report.warnings.iter().any(|w| w.contains("sum to 90.00%")));
    }

    #[test]
    fn valid_balanced_portfolio_passes_math_check() {
        let md = "\
Illustrative historical split (not financial advice):
- SELIC: 40%
- IPCA+: 30%
- BOVA11: 30%
";
        let (_, _, warnings) = run_response_guardrails(md);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    }
}

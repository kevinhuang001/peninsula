use super::{parse_duration, validation::validate_capsule_text, Definition, InputType};
use serde_json::Value;
use std::time::Duration;

fn sample() -> Value {
    serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/datasources/shanghai-temperature.pds.json"
    )))
    .unwrap()
}

#[test]
fn current_sample_has_no_runtime_refresh_setting() {
    let definition = Definition::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/datasources/shanghai-temperature.pds.json"
    )))
    .unwrap();
    assert!(!serde_json::to_value(definition).unwrap()["request"]
        .as_object()
        .unwrap()
        .contains_key("interval"));
}

#[test]
fn removed_request_interval_is_rejected() {
    let mut document = sample();
    document["request"]["interval"] = Value::String("10m".into());
    assert!(Definition::parse(&document.to_string()).is_err());
}

#[test]
fn removed_alert_fields_are_rejected() {
    for field in ["repeat_interval", "notify_on_initial"] {
        let mut document = sample();
        document["alert"][field] = if field == "notify_on_initial" {
            Value::Bool(true)
        } else {
            Value::String("1h".into())
        };
        assert!(Definition::parse(&document.to_string()).is_err(), "{field}");
    }
}

#[test]
fn ordinary_duration_inputs_still_parse_and_validate() {
    let mut document = sample();
    document["inputs"]["window"] = serde_json::json!({
        "type": "duration",
        "label": "统计窗口",
        "default": "2m",
        "required": true
    });
    let definition = Definition::parse(&document.to_string()).unwrap();
    assert_eq!(definition.inputs["window"].kind, InputType::Duration);
    assert_eq!(parse_duration("2m").unwrap(), Duration::from_secs(120));
}

#[test]
fn placeholder_errors_name_the_request_field() {
    let mut document = sample();
    document["request"]["headers"]["Authorization"] =
        Value::String("Bearer ${input.api_key}".into());

    let error = Definition::parse(&document.to_string()).unwrap_err();
    assert!(error.contains("请求头 Authorization"), "{error}");
    assert!(error.contains("未声明的参数占位符：api_key"), "{error}");

    document["inputs"]["api_key"] = serde_json::json!({
        "type": "string",
        "label": "API Key",
        "required": true
    });
    assert!(Definition::parse(&document.to_string()).is_ok());
}

#[test]
fn json_body_placeholder_errors_name_the_body_path() {
    let mut document = sample();
    document["request"]["body"] = serde_json::json!({"auth": {"token": "${input.api_key}"}});

    let error = Definition::parse(&document.to_string()).unwrap_err();
    assert!(error.contains("请求体.auth.token"), "{error}");
}

#[test]
fn two_line_capsule_layout_has_a_strict_schema_and_default() {
    let mut doc = sample();
    let original = Definition::parse(&doc.to_string()).unwrap();
    assert_eq!(
        original.capsule_layout,
        super::CapsuleTextLayout::SingleLine
    );
    doc["capsule_layout"] = serde_json::json!("two_line");
    let two_line = Definition::parse(&doc.to_string()).unwrap();
    assert_eq!(two_line.capsule_layout, super::CapsuleTextLayout::TwoLine);
    doc["capsule_layout"] = serde_json::json!("three_line");
    assert!(Definition::parse(&doc.to_string()).is_err());

    let multi = serde_json::json!({
        "schema": "peninsula.datasource/v2",
        "id": "github-repo",
        "name": "GitHub",
        "name_template": "${input.repo}",
        "inputs": {"repo": {"type": "string", "label": "Repo", "default": "peninsula"}},
        "request": {"method": "GET", "url": "https://example.com/data"},
        "values": {"issue": {
            "name": "Issue", "value": {"path": "$.issues"},
            "capsule_text": "Issue: ${value}", "capsule_layout": "two_line"
        }}
    });
    let definition = Definition::parse(&multi.to_string()).unwrap();
    assert_eq!(
        definition.values["issue"].capsule_layout,
        super::CapsuleTextLayout::TwoLine
    );
}

#[test]
fn capsule_text_template_requires_value_and_cannot_expose_inputs() {
    assert!(validate_capsule_text("Star: ${value}").is_ok());
    assert!(validate_capsule_text("开放 PR ${value}").is_ok());
    assert!(validate_capsule_text("${input.api_key}: ${value}").is_err());
    assert!(validate_capsule_text("Star: ${raw}").is_err());
    assert!(validate_capsule_text("").is_err());

    let mut doc = sample();
    doc["capsule_text"] = serde_json::json!("剩余 ${value}");
    assert!(Definition::parse(&doc.to_string()).is_ok());
    doc["capsule_text"] = serde_json::json!("${input.api_key}");
    assert!(Definition::parse(&doc.to_string()).is_err());
}

#[test]
fn v2_metrics_and_change_alert_validate() {
    let example = serde_json::json!({
        "schema": "peninsula.datasource/v2",
        "id": "github-repository",
        "name": "GitHub 仓库",
        "name_template": "${input.repo}",
        "inputs": {
            "repo": {"type": "string", "label": "仓库", "required": true},
            "threshold": {"type": "number", "label": "提醒数量", "default": 0}
        },
        "request": {"method": "GET", "url": "https://example.org/test"},
        "values": {
            "issues": {
                "name": "Issue",
                "value": {"path": "$.issues"},
                "alert": {
                    "mode": "change", "operator": "gt",
                    "threshold": "${input.threshold}",
                    "title": "${input.repo} 新 Issue",
                    "message": "新增 ${delta} 个，前次 ${previous}，现在 ${value}"
                }
            },
            "stars": {"name": "Star", "value": {"path": "$.stars"}}
        }
    });
    let definition = Definition::parse(&example.to_string()).unwrap();
    assert!(definition.is_multi());
    assert!(definition.value.is_none());
    assert_eq!(definition.values.len(), 2);
    assert_eq!(
        definition.display_name(&std::collections::BTreeMap::from([(
            "repo".to_owned(),
            serde_json::json!("peninsula")
        ),])),
        "peninsula"
    );
    assert_eq!(
        definition.metric_alert("issues").unwrap().mode,
        super::AlertMode::Change
    );
    assert!(definition.metric_alert("stars").is_none());
}

#[test]
fn v2_rejects_unknown_value_metric_and_unsafe_name_template() {
    let mut doc = serde_json::json!({
        "schema": "peninsula.datasource/v2",
        "id": "bad",
        "name": "Bad",
        "inputs": {},
        "request": {"method": "GET", "url": "https://example.org/test"},
        "values": {"v": {"name": "V", "value": {"path": "$.v"}}}
    });
    doc["name_template"] = serde_json::json!("${input.undeclared}");
    assert!(Definition::parse(&doc.to_string()).is_err());
    doc["name_template"] = serde_json::json!("Safe");
    doc["values"]["v"]["value"]["path"] = serde_json::json!("not-jsonpath");
    assert!(Definition::parse(&doc.to_string()).is_err());
}

#[test]
fn v2_multi_url_routes_metrics_to_declared_requests() {
    let mut example = serde_json::json!({
        "schema": "peninsula.datasource/v2",
        "id": "github-repository",
        "name": "GitHub",
        "inputs": {
            "owner": {"type": "string", "label": "Owner", "default": "openai"}
        },
        "requests": {
            "issues": {
                "method": "GET",
                "url": "https://api.github.com/search/issues",
                "query": {"q": "repo:${input.owner}/example is:issue"}
            },
            "stars": {
                "method": "GET",
                "url": "https://example.com/api/stars"
            }
        },
        "values": {
            "issues": {"name": "Issues", "request": "issues", "value": {"path": "$.total_count"}},
            "stars": {"name": "Stars", "request": "stars", "value": {"path": "$.count"}}
        }
    });
    let definition = Definition::parse(&example.to_string()).unwrap();
    assert!(definition.request.is_none());
    assert_eq!(definition.requests.len(), 2);
    assert_eq!(
        definition.values["issues"].request.as_deref(),
        Some("issues")
    );
    assert_eq!(definition.origins().unwrap().len(), 2);
    assert!(definition
        .origin()
        .unwrap()
        .contains("https://api.github.com"));

    example["values"]["issues"]["request"] = serde_json::json!("missing");
    assert!(Definition::parse(&example.to_string()).is_err());
    example["values"]["issues"]["request"] = serde_json::json!("issues");
    example["request"] = serde_json::json!({
        "method": "GET", "url": "https://example.com/api/extra"
    });
    assert!(Definition::parse(&example.to_string()).is_err());
    example.as_object_mut().unwrap().remove("request");
    example["requests"]["stars"]["url"] = serde_json::json!("https://${input.owner}.example.com");
    assert!(Definition::parse(&example.to_string()).is_err());
}

#[test]
fn secret_inputs_and_secret_placeholders_are_rejected() {
    let mut document = sample();
    document["inputs"]["api_key"] = serde_json::json!({
        "type": "secret",
        "label": "API Key",
        "required": true
    });
    assert!(Definition::parse(&document.to_string()).is_err());

    document["inputs"]["api_key"] = serde_json::json!({
        "type": "string",
        "label": "API Key",
        "required": true
    });
    document["request"]["headers"]["Authorization"] =
        Value::String("Bearer ${secret.api_key}".into());
    let error = Definition::parse(&document.to_string()).unwrap_err();
    assert!(error.contains("不支持的占位符"), "{error}");
}

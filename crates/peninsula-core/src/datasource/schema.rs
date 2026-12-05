mod validation;
pub use validation::input_numeric_value;
pub use validation::parse_duration;
use validation::replace_placeholders_for_check;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

pub const SCHEMA_ID: &str = "peninsula.datasource/v1";
pub const SCHEMA_ID_V2: &str = "peninsula.datasource/v2";
pub const MIN_REFRESH: std::time::Duration = std::time::Duration::from_secs(30);
pub const MAX_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// All capsules use the same renderer; the data source only selects whether
/// the source name and formatted value share a row or occupy two rows.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapsuleTextLayout {
    #[default]
    SingleLine,
    TwoLine,
}

impl CapsuleTextLayout {
    fn is_single_line(&self) -> bool {
        matches!(self, Self::SingleLine)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub schema: String,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_template: Option<String>,
    /// Optional text shown on the single-value capsule, e.g. "Star: ${value}".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capsule_text: Option<String>,
    #[serde(default, skip_serializing_if = "CapsuleTextLayout::is_single_line")]
    pub capsule_layout: CapsuleTextLayout,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: Option<IconSpec>,
    #[serde(default)]
    pub inputs: BTreeMap<String, InputDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<RequestDefinition>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub requests: BTreeMap<String, RequestDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<ValueDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<AlertDefinition>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, MetricDefinition>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IconSpec {
    pub mime: String,
    pub base64: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InputType {
    String,
    Number,
    Integer,
    Boolean,
    Enum,
    Duration,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InputDefinition {
    #[serde(rename = "type")]
    pub kind: InputType,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub min: Option<Value>,
    #[serde(default)]
    pub max: Option<Value>,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RequestDefinition {
    pub method: HttpMethod,
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    #[serde(default)]
    pub body: Option<Value>,
    #[serde(default)]
    pub body_text: Option<String>,
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ValueDefinition {
    pub path: String,
    #[serde(rename = "type", default = "number_type")]
    pub kind: String,
    #[serde(default = "one")]
    pub multiply: f64,
    #[serde(default = "one")]
    pub divide: f64,
    #[serde(default)]
    pub offset: f64,
    #[serde(default = "default_decimals")]
    pub decimals: u8,
    #[serde(default)]
    pub separator: bool,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MetricDefinition {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    pub value: ValueDefinition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capsule_text: Option<String>,
    #[serde(default, skip_serializing_if = "CapsuleTextLayout::is_single_line")]
    pub capsule_layout: CapsuleTextLayout,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<AlertDefinition>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AlertMode {
    #[default]
    Value,
    Change,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AlertOperator {
    Gt,
    Gte,
    Lt,
    Lte,
    Eq,
    Ne,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AlertDefinition {
    #[serde(default)]
    pub mode: AlertMode,
    pub operator: AlertOperator,
    pub threshold: Value,
    pub title: String,
    pub message: String,
}

fn default_timeout() -> u64 {
    10_000
}
fn default_decimals() -> u8 {
    2
}
fn one() -> f64 {
    1.0
}
fn number_type() -> String {
    "number".into()
}

impl Definition {
    pub fn parse(source: &str) -> Result<Self, String> {
        let definition: Self = serde_json::from_str(source).map_err(|error| error.to_string())?;
        definition.validate()?;
        Ok(definition)
    }

    pub fn origins(&self) -> Result<BTreeSet<String>, String> {
        self.request
            .iter()
            .chain(self.requests.values())
            .map(|request| {
                let url = Url::parse(&replace_placeholders_for_check(&request.url)?)
                    .map_err(|_| "请求 URL 无效".to_owned())?;
                Ok(url.origin().ascii_serialization())
            })
            .collect()
    }

    // All request origins are visible at import and authorized as one fixed set.
    pub fn origin(&self) -> Result<String, String> {
        Ok(self.origins()?.into_iter().collect::<Vec<_>>().join(", "))
    }
}

impl Definition {
    pub fn is_multi(&self) -> bool {
        !self.values.is_empty()
    }

    pub fn metric_value(&self, id: &str) -> Option<&ValueDefinition> {
        if self.is_multi() {
            self.values.get(id).map(|metric| &metric.value)
        } else if id == "value" {
            self.value.as_ref()
        } else {
            None
        }
    }

    pub fn metric_alert(&self, id: &str) -> Option<&AlertDefinition> {
        if self.is_multi() {
            self.values.get(id)?.alert.as_ref()
        } else if id == "value" {
            self.alert.as_ref()
        } else {
            None
        }
    }

    pub fn display_name(&self, inputs: &BTreeMap<String, Value>) -> String {
        let Some(template) = self.name_template.as_deref() else {
            return self.name.clone();
        };
        let mut name = template.to_owned();
        for (key, value) in inputs {
            let label = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            // Do not leak the value of an unresolved secret reference into names.
            let label = if label.starts_with('$') && label.ends_with('$') {
                "****".to_owned()
            } else {
                label
            };
            name = name.replace(&format!("${{input.{key}}}"), &label);
        }
        if name.trim().is_empty() {
            self.name.clone()
        } else {
            name
        }
    }
}

#[cfg(test)]
mod tests;

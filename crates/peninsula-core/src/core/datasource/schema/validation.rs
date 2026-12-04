use super::*;

impl Definition {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCHEMA_ID && self.schema != SCHEMA_ID_V2 {
            return Err(format!("不支持的数据源 Schema：{}", self.schema));
        }
        if self.schema == SCHEMA_ID
            && (self.value.is_none()
                || !self.values.is_empty()
                || self.request.is_none()
                || !self.requests.is_empty())
        {
            return Err("V1 必须提供一个 value，且不能声明 values".into());
        }
        if self.schema == SCHEMA_ID_V2
            && (self.value.is_some()
                || self.alert.is_some()
                || self.capsule_text.is_some()
                || self.capsule_layout != CapsuleTextLayout::SingleLine
                || self.values.is_empty()
                || self.values.len() > 32)
        {
            return Err(
                "V2 必须提供 1 至 32 个 values，不能声明根级 value/alert/capsule_text".into(),
            );
        }
        if (self.request.is_some() && !self.requests.is_empty())
            || (self.request.is_none() && self.requests.is_empty())
            || self.requests.len() > 8
        {
            return Err("必须声明单个 request 或 1 至 8 个 requests，不能混用".into());
        }
        for id in self.requests.keys() {
            if id.is_empty()
                || id.len() > 48
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            {
                return Err(format!("请求 {id} 的 ID 无效"));
            }
        }
        if self.id.is_empty()
            || self.id.len() > 96
            || !self
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        {
            return Err("数据源 id 只能包含字母、数字、点、下划线和连字符".into());
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 80 {
            return Err("数据源名称不能为空且最多 80 个字符".into());
        }
        if let Some(template) = &self.name_template {
            if template.chars().count() > 80 || template.trim().is_empty() {
                return Err("数据源动态名称无效".into());
            }
            validate_placeholders(template, self, false)?;
        }
        if let Some(template) = &self.capsule_text {
            validate_capsule_text(template)?;
        }
        if self.description.chars().count() > 1000 || self.inputs.len() > 64 {
            return Err("数据源描述或参数数量超过限制".into());
        }
        if let Some(icon) = &self.icon {
            if icon.base64.len() > 1_500_000 {
                return Err("图标 Base64 数据过大".into());
            }
        }
        for (key, input) in &self.inputs {
            if key.is_empty()
                || key.len() > 64
                || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || input.label.trim().is_empty()
                || input.label.chars().count() > 80
                || input.description.chars().count() > 500
                || numeric_limit(input.min.as_ref(), input.kind).is_err()
                || numeric_limit(input.max.as_ref(), input.kind).is_err()
                || numeric_limit(input.min.as_ref(), input.kind)
                    .ok()
                    .flatten()
                    .zip(numeric_limit(input.max.as_ref(), input.kind).ok().flatten())
                    .is_some_and(|(min, max)| min > max)
            {
                return Err(format!("参数 {key} 的声明无效"));
            }
            if input.kind == InputType::Enum && input.options.is_empty() {
                return Err(format!("枚举参数 {key} 必须提供 options"));
            }
            if (input.min.is_some() || input.max.is_some())
                && !matches!(
                    input.kind,
                    InputType::Number | InputType::Integer | InputType::Duration
                )
            {
                return Err(format!(
                    "参数 {key} 的范围只支持 number、integer 或 duration"
                ));
            }
            if input.kind != InputType::Enum && !input.options.is_empty() {
                return Err(format!("非枚举参数 {key} 不能声明 options"));
            }
            if let Some(default) = &input.default {
                validate_input_value(key, input, default)?;
            } else if input.required {
                // Required values are supplied by the generated form.
            }
        }
        if let Some(request) = &self.request {
            validate_request(request, self)?;
        }
        for (key, request) in &self.requests {
            validate_request(request, self).map_err(|error| format!("请求 {key}：{error}"))?;
        }
        if let Some(spec) = &self.value {
            validate_value_spec(spec)?;
        }
        if let Some(alert) = &self.alert {
            validate_alert_spec(alert, self)?;
        }
        for (key, metric) in &self.values {
            if key.is_empty()
                || key.len() > 48
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                || metric.name.trim().is_empty()
                || metric.name.chars().count() > 80
            {
                return Err(format!("指标 {key} 的 id 或名称无效"));
            }
            if self.requests.is_empty() {
                if metric.request.is_some() {
                    return Err(format!("指标 {key} 使用单请求模式时不能指定 request"));
                }
            } else if metric
                .request
                .as_ref()
                .is_none_or(|id| !self.requests.contains_key(id))
            {
                return Err(format!("指标 {key} 必须引用已声明的 request ID"));
            }
            validate_value_spec(&metric.value)?;
            if let Some(template) = &metric.capsule_text {
                validate_capsule_text(template).map_err(|error| format!("指标 {key}：{error}"))?;
            }
            if let Some(alert) = &metric.alert {
                validate_alert_spec(alert, self)?;
            }
        }
        Ok(())
    }
}

fn validate_request(request: &RequestDefinition, definition: &Definition) -> Result<(), String> {
    if request.url.len() > 4096
        || request.headers.len() > 64
        || request.query.len() > 128
        || request.timeout_ms == 0
        || std::time::Duration::from_millis(request.timeout_ms) > MAX_TIMEOUT
        || (request.body.is_some() && request.body_text.is_some())
    {
        return Err("HTTP 请求超出限制".into());
    }
    let url_template = replace_placeholders_for_check(&request.url)?;
    let url = Url::parse(&url_template).map_err(|_| "请求 URL 无效".to_owned())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err("请求 URL 必须是没有用户信息或片段的 HTTP(S) URL".into());
    }
    let authority_start = request.url.find("://").map(|i| i + 3).unwrap_or(0);
    let authority_end = request.url[authority_start..]
        .find(['/', '?', '#'])
        .map(|i| authority_start + i)
        .unwrap_or(request.url.len());
    if request.url[authority_start..authority_end].contains("${") {
        return Err("请求目标 Origin 不能使用占位符".into());
    }
    for (key, value) in &request.headers {
        if key.is_empty() || key.len() > 256 || value.len() > 16_384 {
            return Err("HTTP Header 超出限制".into());
        }
        validate_placeholders(value, definition, false)
            .map_err(|error| format!("请求头 {key}：{error}"))?;
    }
    for (key, value) in &request.query {
        validate_placeholders(value, definition, false)
            .map_err(|error| format!("查询参数 {key}：{error}"))?;
    }
    validate_placeholders(&request.url, definition, false)
        .map_err(|error| format!("请求 URL：{error}"))?;
    if let Some(body) = &request.body {
        validate_json_placeholders(body, definition)?;
    }
    if let Some(body) = &request.body_text {
        validate_placeholders(body, definition, false)
            .map_err(|error| format!("请求体：{error}"))?;
    }
    Ok(())
}

/// Capsule templates intentionally accept only the formatted value, never
/// arbitrary input substitutions (which could reveal a saved API secret).
pub(super) fn validate_capsule_text(template: &str) -> Result<(), String> {
    if template.trim().is_empty()
        || template.chars().count() > 80
        || !template.contains("${value}")
        || template.replace("${value}", "").contains("${")
        || template.chars().any(|ch| ch.is_control())
    {
        return Err("胶囊文字必须包含 ${value}，最多 80 字，不能引用其他参数".into());
    }
    Ok(())
}

fn validate_value_spec(spec: &ValueDefinition) -> Result<(), String> {
    if spec.kind != "number"
        || spec.path.is_empty()
        || spec.path.len() > 512
        || !spec.multiply.is_finite()
        || !spec.divide.is_finite()
        || spec.divide == 0.0
        || !spec.offset.is_finite()
        || spec.decimals > 12
    {
        return Err("数值提取或转换配置无效".into());
    }
    jsonpath_lib::Selector::new()
        .str_path(&spec.path)
        .map_err(|_| "JSONPath 无效".to_owned())?;
    Ok(())
}

fn validate_alert_spec(alert: &AlertDefinition, definition: &Definition) -> Result<(), String> {
    if alert.title.trim().is_empty()
        || alert.title.chars().count() > 120
        || alert.message.chars().count() > 1000
    {
        return Err("提醒标题或正文无效".into());
    }
    if let Some(value) = alert.threshold.as_f64() {
        if !value.is_finite() {
            return Err("提醒阈值必须是有限数值".into());
        }
    } else if let Some(template) = alert.threshold.as_str() {
        validate_placeholders(template, definition, false)?;
        let name = template
            .strip_prefix("${input.")
            .and_then(|value| value.strip_suffix('}'))
            .ok_or_else(|| "提醒阈值只能引用一个数值参数".to_owned())?;
        if definition
            .inputs
            .get(name)
            .is_none_or(|input| !matches!(input.kind, InputType::Number | InputType::Integer))
        {
            return Err(format!("提醒阈值参数 {name} 必须是 number 或 integer"));
        }
    } else {
        return Err("提醒阈值必须是数值或参数占位符".into());
    }
    validate_placeholders(&alert.title, definition, true)?;
    validate_placeholders(&alert.message, definition, true)?;
    Ok(())
}

fn validate_input_value(
    key: &str,
    definition: &InputDefinition,
    value: &Value,
) -> Result<(), String> {
    let invalid = || format!("参数 {key} 的默认值类型不匹配");
    match definition.kind {
        InputType::String if !value.is_string() => return Err(invalid()),
        InputType::Number if !value.as_f64().is_some_and(f64::is_finite) => return Err(invalid()),
        InputType::Integer if value.as_i64().is_none() => return Err(invalid()),
        InputType::Boolean if !value.is_boolean() => return Err(invalid()),
        InputType::Enum
            if !value
                .as_str()
                .is_some_and(|value| definition.options.contains(&value.to_owned())) =>
        {
            return Err(invalid());
        }
        InputType::Duration
            if value
                .as_str()
                .is_none_or(|value| parse_duration(value).is_err()) =>
        {
            return Err(invalid());
        }
        _ => {}
    }
    if let Some(number) = input_numeric_value(value, definition.kind) {
        let min = numeric_limit(definition.min.as_ref(), definition.kind)?;
        let max = numeric_limit(definition.max.as_ref(), definition.kind)?;
        if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
            return Err(format!("参数 {key} 的默认值超出范围"));
        }
    }
    Ok(())
}

pub fn input_numeric_value(value: &Value, kind: InputType) -> Option<f64> {
    match kind {
        InputType::Duration => value
            .as_str()
            .and_then(|value| parse_duration(value).ok())
            .map(|duration| duration.as_millis() as f64),
        _ => value.as_f64(),
    }
}

fn numeric_limit(value: Option<&Value>, kind: InputType) -> Result<Option<f64>, String> {
    let Some(value) = value else { return Ok(None) };
    if kind == InputType::Duration {
        return value
            .as_str()
            .ok_or_else(|| "时间间隔范围必须使用字符串".to_owned())
            .and_then(parse_duration)
            .map(|duration| Some(duration.as_millis() as f64));
    }
    let number = value
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| "参数范围必须是有限数值".to_owned())?;
    Ok(Some(number))
}

fn validate_placeholders(
    text: &str,
    definition: &Definition,
    allow_value: bool,
) -> Result<(), String> {
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let value = &rest[start + 2..];
        let end = value.find('}').ok_or_else(|| "占位符未闭合".to_owned())?;
        let token = &value[..end];
        if matches!(token, "value" | "previous" | "delta") {
            if !allow_value {
                return Err("数值占位符只能用于提醒文本".into());
            }
        } else if let Some(name) = token.strip_prefix("input.") {
            if !definition.inputs.contains_key(name) {
                return Err(format!("未声明的参数占位符：{name}"));
            }
        } else {
            return Err(format!("不支持的占位符：${{{token}}}"));
        }
        rest = &value[end + 1..];
    }
    if rest.contains('}') {
        return Err("占位符格式无效".into());
    }
    Ok(())
}

fn validate_json_placeholders(value: &Value, definition: &Definition) -> Result<(), String> {
    validate_json_placeholders_at(value, definition, "请求体")
}

fn validate_json_placeholders_at(
    value: &Value,
    definition: &Definition,
    path: &str,
) -> Result<(), String> {
    match value {
        Value::String(text) => validate_placeholders(text, definition, false)
            .map_err(|error| format!("{path}：{error}")),
        Value::Array(values) => values.iter().enumerate().try_for_each(|(index, value)| {
            validate_json_placeholders_at(value, definition, &format!("{path}[{index}]"))
        }),
        Value::Object(values) => values.iter().try_for_each(|(key, value)| {
            validate_json_placeholders_at(value, definition, &format!("{path}.{key}"))
        }),
        _ => Ok(()),
    }
}

pub(super) fn replace_placeholders_for_check(value: &str) -> Result<String, String> {
    let mut output = String::new();
    let mut rest = value;
    while let Some(start) = rest.find("${") {
        output.push_str(&rest[..start]);
        let value = &rest[start + 2..];
        let end = value.find('}').ok_or_else(|| "占位符未闭合".to_owned())?;
        output.push('x');
        rest = &value[end + 1..];
    }
    output.push_str(rest);
    Ok(output)
}

pub fn parse_duration(value: &str) -> Result<std::time::Duration, String> {
    let value = value.trim();
    let unit_start = value
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(unit_start);
    let number: u64 = number.parse().map_err(|_| "时间间隔无效".to_owned())?;
    let millis = match unit {
        "ms" => number,
        "s" => number.saturating_mul(1_000),
        "m" => number.saturating_mul(60_000),
        "h" => number.saturating_mul(3_600_000),
        _ => return Err("时间间隔必须使用 ms、s、m 或 h".into()),
    };
    if millis == 0 || millis > 31_536_000_000 {
        return Err("时间间隔超出限制".into());
    }
    Ok(std::time::Duration::from_millis(millis))
}

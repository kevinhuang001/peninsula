use super::{
    schema::{self, input_numeric_value},
    Definition, InputDefinition, InputType,
};
use peninsula_sdk::security::secrets::SecretStore;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn validate_runtime_input(input: &InputDefinition, value: &Value) -> Result<(), String> {
    let kind_ok = match input.kind {
        InputType::String => value.is_string(),
        InputType::Number => value.as_f64().is_some_and(f64::is_finite),
        InputType::Integer => value.as_i64().is_some(),
        InputType::Boolean => value.is_boolean(),
        InputType::Enum => value
            .as_str()
            .is_some_and(|value| input.options.iter().any(|option| option == value)),
        InputType::Duration => value
            .as_str()
            .is_some_and(|value| schema::parse_duration(value).is_ok()),
    };
    if !kind_ok {
        return Err("参数值类型不匹配".into());
    }
    if input.required && value.as_str().is_some_and(|value| value.trim().is_empty()) {
        return Err("必填参数不能为空".into());
    }
    if let Some(number) = input_numeric_value(value, input.kind) {
        let min = input
            .min
            .as_ref()
            .and_then(|v| input_numeric_value(v, input.kind));
        let max = input
            .max
            .as_ref()
            .and_then(|v| input_numeric_value(v, input.kind));
        if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
            return Err("参数值超出范围".into());
        }
    }
    Ok(())
}

pub(super) fn resolve_input_secret_refs(
    inputs: &mut BTreeMap<String, Value>,
    store: &SecretStore,
) -> Result<(), String> {
    replace_input_secret_refs(inputs, |name| {
        store.get(name).map_err(|_| "Secret 存储不可用".to_owned())
    })
}

pub(super) fn replace_input_secret_refs(
    inputs: &mut BTreeMap<String, Value>,
    mut lookup: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<(), String> {
    for value in inputs.values_mut() {
        let Some(name) = value
            .as_str()
            .and_then(|text| text.strip_prefix('$'))
            .and_then(|text| text.strip_suffix('$'))
            .filter(|name| !name.is_empty() && !name.contains('$'))
        else {
            continue;
        };
        let secret = lookup(name)?.ok_or_else(|| format!("找不到 Secret：{name}"))?;
        *value = Value::String(secret);
    }
    Ok(())
}

pub(super) fn validate_required_inputs(
    definition: &Definition,
    inputs: &BTreeMap<String, Value>,
) -> Result<(), String> {
    for (key, input) in &definition.inputs {
        let value = inputs.get(key).or(input.default.as_ref());
        if input.required && value.is_none() {
            return Err(format!("请填写必填参数：{}", input.label));
        }
        if let Some(value) = value {
            validate_runtime_input(input, value)
                .map_err(|error| format!("{}：{error}", input.label))?;
        }
    }
    Ok(())
}

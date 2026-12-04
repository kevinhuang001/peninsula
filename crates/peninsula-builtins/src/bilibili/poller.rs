use peninsula_sdk::execution::process::{ProcessExecutor, ProcessSpec};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path, time::Duration};

const CATEGORIES: &[&str] = &[
    "我的消息",
    "回复我的",
    "@我的",
    "收到的赞",
    "系统通知",
    "群消息",
    "疑似不良消息",
];

pub fn collect(
    program: &Path,
    cancellation: &peninsula_sdk::execution::tasks::CancellationToken,
) -> Result<BTreeMap<String, u64>, String> {
    // Run the configured executable through the common process SDK.
    let output = ProcessExecutor
        .run_with(
            ProcessSpec::new(program)
                .args(["bilibili", "unread", "-f", "json", "--window", "background"])
                .timeout(Duration::from_secs(45)),
            cancellation,
            |_, _| {},
        )
        .map_err(|error| format!("OpenCLI process failed: {error}"))?;
    if !output.success() {
        return Err(format!(
            "OpenCLI unread command failed ({}): {}",
            output.status.code().unwrap_or(-1),
            output.stderr_text().trim()
        ));
    }
    let value: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("OpenCLI returned invalid JSON: {error}"))?;
    parse_counts(&value)
}

pub fn is_installed(
    program: &Path,
    cancellation: &peninsula_sdk::execution::tasks::CancellationToken,
) -> Result<bool, String> {
    let output = ProcessExecutor
        .run_with(
            ProcessSpec::new(program)
                .args(["plugin", "list"])
                .timeout(Duration::from_secs(20)),
            cancellation,
            |_, _| {},
        )
        .map_err(|error| format!("OpenCLI process failed: {error}"))?;
    if !output.success() {
        return Err(format!(
            "opencli plugin list failed ({}): {}",
            output.status.code().unwrap_or(-1),
            output.stderr_text().trim()
        ));
    }
    Ok(output.stdout_text().contains("bilibili-unread"))
}

pub fn parse_counts(value: &Value) -> Result<BTreeMap<String, u64>, String> {
    let rows = value
        .as_array()
        .or_else(|| value.get("data").and_then(Value::as_array))
        .or_else(|| {
            value
                .get("data")
                .and_then(|data| data.get("data"))
                .and_then(Value::as_array)
        })
        .ok_or_else(|| "OpenCLI unread result did not contain a category list".to_owned())?;

    let mut counts: BTreeMap<_, _> = CATEGORIES
        .iter()
        .map(|category| ((*category).to_owned(), 0))
        .collect();
    let mut found_category = false;
    for row in rows {
        let Some(category) = row.get("category").and_then(Value::as_str) else {
            continue;
        };
        found_category = true;
        let count = row
            .get("count")
            .and_then(|value| {
                value
                    .as_u64()
                    .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
            })
            .unwrap_or(0);
        counts.insert(category.to_owned(), count);
    }
    if !found_category {
        return Err("OpenCLI unread result contained no categories".into());
    }
    Ok(counts)
}

#[cfg(test)]
mod tests;

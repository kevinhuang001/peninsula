use super::{
    schema::{self, HttpMethod},
    Definition, ValueDefinition,
};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use url::Url;

const MAX_RESPONSE_BYTES: usize = 1_048_576;

#[derive(Debug)]
pub(super) struct FetchResult {
    pub(super) metrics: BTreeMap<String, ExtractedMetric>,
    pub(super) errors: BTreeMap<String, String>,
    pub(super) status: u16,
}

#[derive(Debug)]
pub(super) struct ExtractedMetric {
    pub(super) value: f64,
    pub(super) formatted: String,
}

#[derive(Debug)]
pub(super) struct FetchError {
    pub(super) message: String,
    pub(super) status: Option<u16>,
    pub(super) retry_after: Option<Duration>,
}

pub(super) struct RequestTask {
    pub(super) definition: Definition,
    pub(super) active_metrics: BTreeSet<String>,
    pub(super) inputs: BTreeMap<String, Value>,
    pub(super) origin: String,
    pub(super) allow_private_network: bool,
    pub(super) cancellation: peninsula_sdk::execution::tasks::CancellationToken,
}

pub(super) fn run_request(task: RequestTask) -> Result<FetchResult, FetchError> {
    let cancellation = task.cancellation.clone();
    peninsula_sdk::network::http::run_cancellable(&cancellation, execute_request(task))
        .map_err(|_| fetch_error("无法启动 HTTP 任务"))?
        .ok_or_else(|| fetch_error("请求已取消"))?
}

pub(super) fn request_needed_by_active_metric(
    definition: &Definition,
    active_metrics: &BTreeSet<String>,
    request_id: &str,
) -> bool {
    definition.values.iter().any(|(id, metric)| {
        active_metrics.contains(id) && metric.request.as_deref() == Some(request_id)
    })
}

async fn execute_request(task: RequestTask) -> Result<FetchResult, FetchError> {
    if task.cancellation.is_cancelled() {
        return Err(fetch_error("请求已取消"));
    }
    let mut metrics = BTreeMap::new();
    let mut errors = BTreeMap::new();
    let mut first_error: Option<FetchError> = None;
    let mut status = None;
    if !task.definition.requests.is_empty() {
        // Request IDs determine which independently fetched JSON feeds each metric.
        // One failed endpoint does not discard successful values from other endpoints.
        for (request_id, request) in &task.definition.requests {
            // Skip URLs for metrics whose capsule and notifications are both disabled.
            if !request_needed_by_active_metric(&task.definition, &task.active_metrics, request_id)
            {
                continue;
            }
            if task.cancellation.is_cancelled() {
                return Err(fetch_error("请求已取消"));
            }
            match fetch_request_json(&task, request).await {
                Ok((json, http_status)) => {
                    status = Some(http_status);
                    for (id, metric) in &task.definition.values {
                        if !task.active_metrics.contains(id)
                            || metric.request.as_deref() != Some(request_id.as_str())
                        {
                            continue;
                        }
                        match extract_metric(&json, &metric.value) {
                            Ok(value) => {
                                metrics.insert(id.clone(), value);
                            }
                            Err(error) => {
                                errors
                                    .insert(id.clone(), format!("{request_id}: {}", error.message));
                                if first_error.is_none() {
                                    first_error = Some(error);
                                }
                            }
                        }
                    }
                }
                Err(error) => {
                    for (id, metric) in &task.definition.values {
                        if task.active_metrics.contains(id)
                            && metric.request.as_deref() == Some(request_id.as_str())
                        {
                            errors.insert(id.clone(), format!("{request_id}: {}", error.message));
                        }
                    }
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }
    } else {
        let request = task
            .definition
            .request
            .as_ref()
            .ok_or_else(|| fetch_error("请求定义缺失"))?;
        let (json, http_status) = fetch_request_json(&task, request).await?;
        status = Some(http_status);
        if task.definition.is_multi() {
            for (id, metric) in &task.definition.values {
                if !task.active_metrics.contains(id) {
                    continue;
                }
                match extract_metric(&json, &metric.value) {
                    Ok(value) => {
                        metrics.insert(id.clone(), value);
                    }
                    Err(error) => {
                        errors.insert(id.clone(), error.message.clone());
                        if first_error.is_none() {
                            first_error = Some(error);
                        }
                    }
                }
            }
        } else if let Some(spec) = &task.definition.value {
            metrics.insert("value".to_owned(), extract_metric(&json, spec)?);
        }
    }
    if metrics.is_empty() {
        return Err(first_error.unwrap_or_else(|| fetch_error("所有指标均未返回有效数值")));
    }
    Ok(FetchResult {
        metrics,
        errors,
        status: status.unwrap_or(200),
    })
}

async fn fetch_request_json(
    task: &RequestTask,
    request: &schema::RequestDefinition,
) -> Result<(Value, u16), FetchError> {
    if task.cancellation.is_cancelled() {
        return Err(fetch_error("请求已取消"));
    }
    let url_template = expand_string(&request.url, &task.inputs, true)?;
    let mut url = Url::parse(&url_template).map_err(|_| fetch_error("请求 URL 无效"))?;
    if task.origin
        != task
            .definition
            .origin()
            .map_err(|_| fetch_error("授权 Origin 无效"))?
        || !task
            .definition
            .origins()
            .map_err(|_| fetch_error("授权 Origin 无效"))?
            .contains(&url.origin().ascii_serialization())
    {
        return Err(fetch_error("请求目标与授权 Origin 不匹配"));
    }
    if url.scheme() != "https" && !task.allow_private_network {
        return Err(fetch_error("HTTP 请求需要单独授权"));
    }
    let host = url
        .host_str()
        .ok_or_else(|| fetch_error("请求目标无效"))?
        .to_owned();
    let port = url
        .port_or_known_default()
        .ok_or_else(|| fetch_error("请求端口无效"))?;
    let addresses: Vec<SocketAddr> = tokio::time::timeout(
        Duration::from_millis(
            request
                .timeout_ms
                .min(schema::MAX_TIMEOUT.as_millis() as u64),
        ),
        tokio::net::lookup_host((host.as_str(), port)),
    )
    .await
    .map_err(|_| fetch_error("解析请求目标超时"))?
    .map_err(|_| fetch_error("无法解析请求目标"))?
    .collect();
    if addresses.is_empty() {
        return Err(fetch_error("请求目标没有可用地址"));
    }
    if !task.allow_private_network && addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err(fetch_error("请求目标解析到了私有或本机网络"));
    }
    for (key, value) in &request.query {
        let value = expand_string(value, &task.inputs, false)?;
        url.query_pairs_mut().append_pair(key, &value);
    }
    let timeout = Duration::from_millis(
        request
            .timeout_ms
            .min(schema::MAX_TIMEOUT.as_millis() as u64),
    );
    let builder = reqwest::Client::builder()
        .connect_timeout(timeout.min(Duration::from_secs(10)))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(&host, &addresses);
    // reqwest's default builder honors the system proxy configuration used by SDK requests.
    let client = builder
        .build()
        .map_err(|_| fetch_error("无法创建 HTTP 客户端"))?;
    let method = match request.method {
        HttpMethod::Get => reqwest::Method::GET,
        HttpMethod::Post => reqwest::Method::POST,
        HttpMethod::Put => reqwest::Method::PUT,
        HttpMethod::Patch => reqwest::Method::PATCH,
    };
    let mut request_builder = client.request(method, url);
    for (name, value) in &request.headers {
        let value = expand_string(value, &task.inputs, false)?;
        request_builder = request_builder.header(name, value);
    }
    if let Some(body) = &request.body {
        let body = expand_json(body, &task.inputs)?;
        request_builder = request_builder.json(&body);
    }
    if let Some(body) = &request.body_text {
        let body = expand_string(body, &task.inputs, false)?;
        request_builder = request_builder.body(body);
    }
    let mut response = request_builder.send().await.map_err(|error| {
        fetch_error(if error.is_timeout() {
            "HTTP 请求超时"
        } else {
            "HTTP 请求失败"
        })
    })?;
    if task.cancellation.is_cancelled() {
        return Err(fetch_error("请求已取消"));
    }
    let status = response.status();
    let retry_after = if status.as_u16() == 429 {
        response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .map(Duration::from_secs)
    } else {
        None
    };
    if !status.is_success() {
        return Err(FetchError {
            message: format!("HTTP 状态码 {}", status.as_u16()),
            status: Some(status.as_u16()),
            retry_after,
        });
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(fetch_error("HTTP 响应超过 1 MB"));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| fetch_error("无法读取 HTTP 响应"))?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(fetch_error("HTTP 响应超过 1 MB"));
        }
        bytes.extend_from_slice(&chunk);
    }
    let json: Value =
        serde_json::from_slice(&bytes).map_err(|_| fetch_error("响应不是合法 JSON"))?;
    Ok((json, status.as_u16()))
}

pub(super) fn extract_metric(
    json: &Value,
    spec: &ValueDefinition,
) -> Result<ExtractedMetric, FetchError> {
    let mut selector = jsonpath_lib::Selector::new();
    selector
        .str_path(&spec.path)
        .map_err(|_| fetch_error("JSONPath 无效"))?;
    selector.value(json);
    let values = selector
        .select()
        .map_err(|_| fetch_error("JSONPath 解析失败"))?;
    if values.len() != 1 {
        return Err(fetch_error("JSONPath 必须匹配唯一数值"));
    }
    let raw = values[0]
        .as_f64()
        .or_else(|| {
            values[0]
                .as_str()
                .and_then(|v| v.trim().parse::<f64>().ok())
        })
        .filter(|value| value.is_finite())
        .ok_or_else(|| fetch_error("提取结果不是有限数值"))?;
    let value = raw * spec.multiply / spec.divide + spec.offset;
    if !value.is_finite() {
        return Err(fetch_error("数值转换结果无效"));
    }
    Ok(ExtractedMetric {
        value,
        formatted: format_value(value, spec),
    })
}

fn fetch_error(message: &str) -> FetchError {
    FetchError {
        message: message.into(),
        status: None,
        retry_after: None,
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            let shared_address = octets[0] == 100 && (64..=127).contains(&octets[1]);
            let special_protocol = octets[0] == 192 && octets[1] == 0 && octets[2] == 0;
            let documentation = (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
                || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
                || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113);
            let benchmarking = octets[0] == 198 && (octets[1] == 18 || octets[1] == 19);
            let relay_anycast = octets[0] == 192 && octets[1] == 88 && octets[2] == 99;
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.octets()[0] == 0
                || ip.octets()[0] >= 224
                || shared_address
                || special_protocol
                || documentation
                || benchmarking
                || relay_anycast)
        }
        IpAddr::V6(ip) => {
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
                || (ip.segments()[0] == 0x2001 && ip.segments()[1] == 0x0db8)
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v4| !is_public_ip(IpAddr::V4(v4))))
        }
    }
}

fn expand_string(
    text: &str,
    inputs: &BTreeMap<String, Value>,
    url_encode: bool,
) -> Result<String, FetchError> {
    let mut output = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find('}').ok_or_else(|| fetch_error("占位符无效"))?;
        let token = &after[..end];
        let value = resolve_token(token, inputs)?;
        let value = match value {
            Value::String(value) => value,
            value => value.to_string(),
        };
        if url_encode {
            output.extend(url::form_urlencoded::byte_serialize(value.as_bytes()));
        } else {
            output.push_str(&value);
        }
        rest = &after[end + 1..];
    }
    output.push_str(rest);
    Ok(output)
}

fn expand_json(value: &Value, inputs: &BTreeMap<String, Value>) -> Result<Value, FetchError> {
    match value {
        Value::String(text)
            if text.starts_with("${") && text.ends_with('}') && text.matches("${").count() == 1 =>
        {
            resolve_token(&text[2..text.len() - 1], inputs)
        }
        Value::String(text) => expand_string(text, inputs, false).map(Value::String),
        Value::Array(values) => values
            .iter()
            .map(|value| expand_json(value, inputs))
            .collect(),
        Value::Object(values) => values
            .iter()
            .map(|(key, value)| Ok((key.clone(), expand_json(value, inputs)?)))
            .collect::<Result<Map<_, _>, FetchError>>()
            .map(Value::Object),
        _ => Ok(value.clone()),
    }
}

fn resolve_token(token: &str, inputs: &BTreeMap<String, Value>) -> Result<Value, FetchError> {
    if let Some(name) = token.strip_prefix("input.") {
        return inputs
            .get(name)
            .cloned()
            .ok_or_else(|| fetch_error("必填参数未填写"));
    }
    Err(fetch_error("不支持的请求占位符"))
}

fn format_value(value: f64, spec: &ValueDefinition) -> String {
    let fixed = format!("{:.*}", usize::from(spec.decimals), value);
    let (integer, fraction) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let grouped = if spec.separator {
        let negative = integer.starts_with('-');
        let digits = integer.trim_start_matches('-');
        let mut parts = Vec::new();
        for end in (0..digits.len()).step_by(3) {
            let start = digits.len().saturating_sub(end + 3);
            let stop = digits.len() - end;
            parts.push(&digits[start..stop]);
        }
        let joined = parts.into_iter().rev().collect::<Vec<_>>().join(",");
        if negative {
            format!("-{joined}")
        } else {
            joined
        }
    } else {
        integer.to_owned()
    };
    if fraction.is_empty() {
        format!("{}{grouped}{}", spec.prefix, spec.suffix)
    } else {
        format!("{}{grouped}.{fraction}{}", spec.prefix, spec.suffix)
    }
}

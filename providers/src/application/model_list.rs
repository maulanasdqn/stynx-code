use std::time::Duration;

use reqwest::{Client, RequestBuilder};
use serde_json::Value;
use stynx_core::errors::{AppError, AppResult};

use crate::catalog::{AuthHeader, Protocol, ProviderSpec};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const ANTHROPIC_VERSION: &str = "2023-06-01";
const MODEL_PREFIX: &str = "models/";
const MAX_ERROR_CHARS: usize = 300;

pub struct ModelQuery<'a> {
    pub spec: &'a ProviderSpec,
    pub base_url: &'a str,
    pub api_key: Option<&'a str>,
}

pub async fn fetch_model_ids(query: &ModelQuery<'_>) -> AppResult<Vec<String>> {
    let url = build_models_url(query);
    let client = Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|err| AppError::Provider(format!("could not build an HTTP client: {err}")))?;
    let request = apply_auth_header(client.get(&url), query);
    let response = request.send().await.map_err(|err| {
        AppError::Provider(format!("could not reach {url}: {err}. Check the base URL and the network."))
    })?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        let detail: String = text.chars().take(MAX_ERROR_CHARS).collect();
        return Err(AppError::Provider(format!("{url} returned {status}: {detail}")));
    }
    let body: Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Provider(format!("{url} did not return JSON: {err}")))?;
    Ok(extract_model_ids(&body))
}

fn build_models_url(query: &ModelQuery<'_>) -> String {
    let base = query.base_url.trim().trim_end_matches('/');
    match query.spec.protocol {
        Protocol::Anthropic => format!("{base}/v1/models"),
        Protocol::OpenAiCompatible => format!("{base}/models"),
    }
}

fn apply_auth_header(request: RequestBuilder, query: &ModelQuery<'_>) -> RequestBuilder {
    let Some(key) = query.api_key.map(str::trim).filter(|key| !key.is_empty()) else {
        return request;
    };
    if query.spec.protocol == Protocol::Anthropic {
        return request.header("x-api-key", key).header("anthropic-version", ANTHROPIC_VERSION);
    }
    match query.spec.dialect.auth_header {
        AuthHeader::Bearer => request.bearer_auth(key),
        AuthHeader::ApiKey => request.header("api-key", key),
    }
}

pub fn extract_model_ids(body: &Value) -> Vec<String> {
    let entries = body
        .get("data")
        .or_else(|| body.get("models"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut ids: Vec<String> = entries
        .iter()
        .filter_map(|entry| entry.get("id").or_else(|| entry.get("name")).and_then(Value::as_str))
        .map(|id| id.strip_prefix(MODEL_PREFIX).unwrap_or(id).to_string())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::catalog::find_provider_spec;

    #[test]
    fn test_extract_reads_openai_and_gemini_shapes() {
        let openai = json!({ "data": [{ "id": "gpt-5" }, { "id": "gpt-4.1" }, { "id": "gpt-5" }] });
        assert_eq!(extract_model_ids(&openai), ["gpt-4.1", "gpt-5"]);
        let gemini = json!({ "data": [{ "id": "models/gemini-2.5-pro" }] });
        assert_eq!(extract_model_ids(&gemini), ["gemini-2.5-pro"]);
        assert!(extract_model_ids(&json!({ "error": "x" })).is_empty());
    }

    #[test]
    fn test_models_url_follows_the_protocol() {
        let claude = find_provider_spec("claude").expect("the catalog has a claude entry");
        let query = ModelQuery { spec: claude, base_url: "https://api.anthropic.com/", api_key: None };
        assert_eq!(build_models_url(&query), "https://api.anthropic.com/v1/models");
        let groq = find_provider_spec("groq").expect("the catalog has a groq entry");
        let query = ModelQuery { spec: groq, base_url: groq.base_url, api_key: None };
        assert_eq!(build_models_url(&query), "https://api.groq.com/openai/v1/models");
    }
}

//! LLM providers behind one trait (ADR 066). The model returns JSON that is
//! constrained by a schema on the provider side and then validated again in code.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};

#[derive(Debug, PartialEq)]
pub enum LlmError {
    Timeout,
    Network,
    /// Non-2xx from the provider (status code only; bodies may echo customer text).
    Http(u16),
    /// 2xx but no usable structured output.
    BadResponse,
}

pub struct Usage {
    pub tokens_in: i32,
    pub tokens_out: i32,
}

#[async_trait]
pub trait Llm: Send + Sync {
    fn name(&self) -> &'static str;
    async fn extract(
        &self,
        system: &str,
        user: &str,
        schema: &Value,
    ) -> Result<(Value, Usage), LlmError>;
}

fn map_err(e: reqwest::Error) -> LlmError {
    if e.is_timeout() {
        LlmError::Timeout
    } else {
        LlmError::Network
    }
}

async fn post(
    http: &reqwest::Client,
    url: &str,
    headers: &[(&str, String)],
    body: &Value,
    timeout: Duration,
) -> Result<Value, LlmError> {
    let mut r = http.post(url).timeout(timeout).json(body);
    for (k, v) in headers {
        r = r.header(*k, v);
    }
    let resp = r.send().await.map_err(map_err)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(LlmError::Http(status.as_u16()));
    }
    resp.json::<Value>()
        .await
        .map_err(|_| LlmError::BadResponse)
}

fn n(v: &Value, path: &[&str]) -> i32 {
    let mut cur = v;
    for p in path {
        cur = &cur[*p];
    }
    cur.as_i64().unwrap_or(0).clamp(0, i32::MAX as i64) as i32
}

pub struct Anthropic {
    pub http: reqwest::Client,
    pub base: String,
    pub key: String,
    pub model: String,
    pub timeout: Duration,
}

#[async_trait]
impl Llm for Anthropic {
    fn name(&self) -> &'static str {
        "anthropic"
    }
    async fn extract(
        &self,
        system: &str,
        user: &str,
        schema: &Value,
    ) -> Result<(Value, Usage), LlmError> {
        // A forced tool call makes the model answer with arguments that match the schema.
        let body = json!({
            "model": self.model, "max_tokens": 700, "temperature": 0,
            "system": system,
            "messages": [{"role": "user", "content": user}],
            "tools": [{"name": "record_items", "description": "Record the order items found in the customer message.", "input_schema": schema}],
            "tool_choice": {"type": "tool", "name": "record_items"},
        });
        let v = post(
            &self.http,
            &format!("{}/v1/messages", self.base),
            &[
                ("x-api-key", self.key.clone()),
                ("anthropic-version", "2023-06-01".into()),
            ],
            &body,
            self.timeout,
        )
        .await?;
        let input = v["content"]
            .as_array()
            .and_then(|c| c.iter().find(|b| b["type"] == "tool_use"))
            .map(|b| b["input"].clone())
            .filter(|i| i.is_object())
            .ok_or(LlmError::BadResponse)?;
        Ok((
            input,
            Usage {
                tokens_in: n(&v, &["usage", "input_tokens"]),
                tokens_out: n(&v, &["usage", "output_tokens"]),
            },
        ))
    }
}

/// Any server that speaks the OpenAI chat-completions API with structured outputs.
/// `openrouter` adds OpenRouter's routing rule so only endpoints that support
/// structured outputs are used (ADR 072).
pub struct OpenAiCompatible {
    pub openrouter: bool,
    pub http: reqwest::Client,
    pub base: String,
    pub key: String,
    pub model: String,
    pub timeout: Duration,
}

#[async_trait]
impl Llm for OpenAiCompatible {
    fn name(&self) -> &'static str {
        if self.openrouter {
            "openrouter"
        } else {
            "openai"
        }
    }
    async fn extract(
        &self,
        system: &str,
        user: &str,
        schema: &Value,
    ) -> Result<(Value, Usage), LlmError> {
        let mut body = json!({
            "model": self.model, "temperature": 0, "max_tokens": 700,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
            "response_format": {"type": "json_schema", "json_schema": {"name": "record_items", "strict": true, "schema": schema}},
        });
        let mut headers = vec![("authorization", format!("Bearer {}", self.key))];
        if self.openrouter {
            body["provider"] = json!({"require_parameters": true});
            headers.push(("x-title", "ORDER-FLOW".into()));
        }
        let v = post(
            &self.http,
            &format!("{}/v1/chat/completions", self.base),
            &headers,
            &body,
            self.timeout,
        )
        .await?;
        let content = v["choices"][0]["message"]["content"]
            .as_str()
            .ok_or(LlmError::BadResponse)?;
        let parsed: Value = serde_json::from_str(content).map_err(|_| LlmError::BadResponse)?;
        Ok((
            parsed,
            Usage {
                tokens_in: n(&v, &["usage", "prompt_tokens"]),
                tokens_out: n(&v, &["usage", "completion_tokens"]),
            },
        ))
    }
}

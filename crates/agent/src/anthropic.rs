//! Anthropic's Messages API with tools and streaming (`POST /v1/messages`,
//! `stream: true`), with the player's own key (BYOK).
//!
//! - The key goes only in the `x-api-key` header of requests to [`API_URL`], marked
//!   sensitive; it is never logged, never in an error message and never in `Debug`.
//! - Prompt caching: the tools and the system prompt are the same in every request, so
//!   the system block carries a `cache_control` breakpoint (the cached prefix is tools +
//!   system), and the top-level `cache_control` lets the API move a second breakpoint
//!   along the conversation as it grows.
//! - Thinking stays at the model's default (adaptive, display omitted on the Claude 5
//!   models): the `thinking` blocks come back with an empty text and a signature, and are
//!   passed back unchanged with the rest of the assistant turn, as the API requires
//!   during tool use ([`Block::Opaque`]).
//! - No `temperature`/`top_p`/`top_k` (refused by API version [`API_VERSION`]).
//!
//! Model ids are not in this crate: they come from the settings.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use domain::{BoxFuture, ToolSpec};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use serde_json::{Value, json};

use crate::provider::{
    Block, LlmProvider, Message, ProviderError, Request, Response, Role, StopReason, Usage,
};
use crate::sse;

/// The only host the key is sent to.
pub const API_URL: &str = "https://api.anthropic.com";
/// `anthropic-version` header (docs, "API versions").
pub const API_VERSION: &str = "2026-10-21";
/// Where the player creates a key (onboarding button).
pub const KEYS_PAGE: &str = "https://platform.claude.com/settings/keys";

/// The player's API key. `Debug` never prints it.
#[derive(Clone)]
pub struct ApiKey(String);

impl ApiKey {
    /// A trimmed, non-empty key that fits in an HTTP header; `None` otherwise.
    pub fn new(key: &str) -> Option<Self> {
        let key = key.trim();
        (!key.is_empty() && HeaderValue::from_str(key).is_ok()).then(|| Self(key.to_string()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(***)")
    }
}

/// An HTTP client for the Messages API. Cheap to clone (the connection pool is shared).
#[derive(Clone)]
pub struct Anthropic {
    http: reqwest::Client,
    base_url: String,
}

impl Default for Anthropic {
    fn default() -> Self {
        Self::new(API_URL)
    }
}

impl Anthropic {
    /// `base_url` is [`API_URL`] in the app; tests point it at a local server.
    pub fn new(base_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Between two chunks; the API sends `ping` events while the model works.
            .read_timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// A provider for one player message, holding the key only as long as the turn.
    pub fn with_key(&self, key: ApiKey) -> AnthropicProvider {
        AnthropicProvider {
            client: self.clone(),
            key,
        }
    }
}

pub struct AnthropicProvider {
    client: Anthropic,
    key: ApiKey,
}

impl LlmProvider for AnthropicProvider {
    fn complete<'a>(
        &'a self,
        request: Request<'a>,
        on_text: &'a mut (dyn FnMut(&str) + Send),
        cancel: &'a AtomicBool,
    ) -> BoxFuture<'a, Result<Response, ProviderError>> {
        Box::pin(async move { self.send(request, on_text, cancel).await })
    }
}

impl AnthropicProvider {
    async fn send(
        &self,
        request: Request<'_>,
        on_text: &mut (dyn FnMut(&str) + Send),
        cancel: &AtomicBool,
    ) -> Result<Response, ProviderError> {
        let mut headers = HeaderMap::new();
        let mut key =
            HeaderValue::from_str(self.key.expose()).map_err(|_| ProviderError::InvalidKey)?;
        key.set_sensitive(true);
        headers.insert("x-api-key", key);
        headers.insert("anthropic-version", HeaderValue::from_static(API_VERSION));
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let body = request_body(&request);

        let send = self
            .client
            .http
            .post(format!("{}/v1/messages", self.client.base_url))
            .headers(headers)
            .body(body.to_string())
            .send();
        let mut response = send.await.map_err(network_error)?;
        let status = response.status();
        if !status.is_success() {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok());
            let text = response.text().await.unwrap_or_default();
            return Err(http_error(status.as_u16(), &text, retry_after));
        }

        let mut parser = sse::Parser::default();
        let mut assembler = Assembler::default();
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err(ProviderError::Cancelled);
            }
            let Some(chunk) = response.chunk().await.map_err(network_error)? else {
                break;
            };
            let events = parser
                .feed(&chunk)
                .map_err(|e| ProviderError::Stream(e.to_string()))?;
            for event in events {
                assembler.apply(&event, on_text)?;
            }
            if assembler.done {
                break;
            }
        }
        if cancel.load(Ordering::SeqCst) {
            return Err(ProviderError::Cancelled);
        }
        assembler.finish()
    }
}

/// The JSON body of a streamed request.
pub fn request_body(request: &Request<'_>) -> Value {
    let tools: Vec<Value> = request.tools.iter().map(tool_json).collect();
    let mut body = json!({
        "model": request.model,
        "max_tokens": request.max_tokens,
        "stream": true,
        // Automatic breakpoint: moves along the conversation as it grows.
        "cache_control": {"type": "ephemeral"},
        "system": [{
            "type": "text",
            "text": request.system,
            // Tools come before the system prompt, so this caches both.
            "cache_control": {"type": "ephemeral"}
        }],
        "tools": tools,
        "messages": request.messages.iter().map(message_json).collect::<Vec<_>>(),
    });
    if !request.tools_allowed {
        body["tool_choice"] = json!({"type": "none"});
    }
    body
}

fn tool_json(spec: &ToolSpec) -> Value {
    // The schemas are tested to be valid JSON objects in `domain`.
    let schema: Value = serde_json::from_str(spec.input_schema)
        .unwrap_or_else(|_| json!({"type": "object", "properties": {}}));
    json!({
        "name": spec.name,
        "description": spec.description,
        "input_schema": schema,
    })
}

fn message_json(message: &Message) -> Value {
    let role = match message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    let content: Vec<Value> = message
        .content
        .iter()
        .map(|block| match block {
            Block::Text(text) => json!({"type": "text", "text": text}),
            Block::ToolUse { id, name, input } => {
                json!({"type": "tool_use", "id": id, "name": name, "input": input})
            }
            Block::ToolResult {
                tool_use_id,
                content,
                is_error,
            } => json!({
                "type": "tool_result",
                "tool_use_id": tool_use_id,
                "content": content,
                "is_error": is_error,
            }),
            Block::Opaque(value) => value.clone(),
        })
        .collect();
    json!({"role": role, "content": content})
}

fn network_error(e: reqwest::Error) -> ProviderError {
    // Without the URL: only the kind of failure.
    let e = e.without_url();
    let kind = if e.is_timeout() {
        "timed out".to_string()
    } else if e.is_connect() {
        "no connection".to_string()
    } else {
        e.to_string()
    };
    ProviderError::Network(kind)
}

/// Maps an error answer (`{"type":"error","error":{"type":...,"message":...}}`).
fn http_error(status: u16, body: &str, retry_after: Option<u64>) -> ProviderError {
    let (kind, message) = error_fields(body);
    match (status, kind.as_str()) {
        (401, _) | (_, "authentication_error") => ProviderError::InvalidKey,
        (403, _) | (_, "permission_error") => ProviderError::PermissionDenied,
        (429, _) | (_, "rate_limit_error") => ProviderError::RateLimited {
            retry_after_secs: retry_after,
        },
        (529, _) | (_, "overloaded_error") => ProviderError::Overloaded,
        _ => ProviderError::Api {
            status,
            message: short(&message),
        },
    }
}

fn error_fields(body: &str) -> (String, String) {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let error = &value["error"];
    (
        error["type"].as_str().unwrap_or("").to_string(),
        error["message"]
            .as_str()
            .unwrap_or("unknown error")
            .to_string(),
    )
}

/// Error messages are shown to the player and logged: keep them short.
fn short(text: &str) -> String {
    const MAX: usize = 200;
    if text.chars().count() <= MAX {
        return text.to_string();
    }
    let cut: String = text.chars().take(MAX).collect();
    format!("{cut}…")
}

/// Builds the response from the stream events: each block starts as the
/// `content_block_start` JSON and the deltas are applied to it, so blocks the API
/// adds later pass through unchanged.
#[derive(Debug, Default)]
struct Assembler {
    blocks: Vec<Option<Value>>,
    /// Partial JSON of tool inputs, by block index.
    inputs: Vec<Option<String>>,
    stop: Option<String>,
    usage: Usage,
    done: bool,
}

impl Assembler {
    fn apply(
        &mut self,
        event: &sse::Event,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), ProviderError> {
        let data: Value = serde_json::from_str(&event.data)
            .map_err(|_| ProviderError::Stream("an event is not JSON".into()))?;
        match data["type"].as_str().unwrap_or(event.name.as_str()) {
            "message_start" => self.read_usage(&data["message"]["usage"]),
            "content_block_start" => {
                let index = self.index(&data)?;
                let mut block = data["content_block"].clone();
                if block["type"] == "tool_use" {
                    block["input"] = json!({});
                    self.inputs[index] = Some(String::new());
                }
                self.blocks[index] = Some(block);
            }
            "content_block_delta" => {
                let index = self.index(&data)?;
                let delta = &data["delta"];
                let Some(block) = self.blocks[index].as_mut() else {
                    return Err(ProviderError::Stream("a delta for an unknown block".into()));
                };
                match delta["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let text = delta["text"].as_str().unwrap_or("");
                        append(block, "text", text);
                        on_text(text);
                    }
                    "thinking_delta" => {
                        append(block, "thinking", delta["thinking"].as_str().unwrap_or(""));
                    }
                    "signature_delta" => {
                        append(
                            block,
                            "signature",
                            delta["signature"].as_str().unwrap_or(""),
                        );
                    }
                    "input_json_delta" => {
                        if let Some(input) = self.inputs[index].as_mut() {
                            input.push_str(delta["partial_json"].as_str().unwrap_or(""));
                        }
                    }
                    // Citations and future delta types: not used by this app.
                    _ => {}
                }
            }
            "content_block_stop" => {
                let index = self.index(&data)?;
                if let (Some(partial), Some(block)) =
                    (self.inputs[index].take(), self.blocks[index].as_mut())
                {
                    let input = if partial.trim().is_empty() {
                        json!({})
                    } else {
                        serde_json::from_str(&partial).map_err(|_| {
                            ProviderError::Stream("a tool call's input is not JSON".into())
                        })?
                    };
                    block["input"] = input;
                }
            }
            "message_delta" => {
                if let Some(stop) = data["delta"]["stop_reason"].as_str() {
                    self.stop = Some(stop.to_string());
                }
                // Cumulative counts.
                if let Some(output) = data["usage"]["output_tokens"].as_u64() {
                    self.usage.output_tokens = output;
                }
            }
            "message_stop" => self.done = true,
            "error" => {
                let (kind, message) = error_fields(&event.data);
                return Err(match kind.as_str() {
                    "overloaded_error" => ProviderError::Overloaded,
                    "rate_limit_error" => ProviderError::RateLimited {
                        retry_after_secs: None,
                    },
                    _ => ProviderError::Stream(short(&message)),
                });
            }
            // `ping` and event types added later.
            _ => {}
        }
        Ok(())
    }

    fn read_usage(&mut self, usage: &Value) {
        let n = |key: &str| usage[key].as_u64().unwrap_or(0);
        self.usage = Usage {
            input_tokens: n("input_tokens"),
            output_tokens: n("output_tokens"),
            cache_read_tokens: n("cache_read_input_tokens"),
            cache_write_tokens: n("cache_creation_input_tokens"),
        };
    }

    /// The event's block index, growing the tables to fit (bounded).
    fn index(&mut self, data: &Value) -> Result<usize, ProviderError> {
        let index = data["index"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .filter(|i| *i < 256)
            .ok_or_else(|| ProviderError::Stream("a block index is missing".into()))?;
        if self.blocks.len() <= index {
            self.blocks.resize(index + 1, None);
            self.inputs.resize(index + 1, None);
        }
        Ok(index)
    }

    fn finish(self) -> Result<Response, ProviderError> {
        if !self.done {
            return Err(ProviderError::Stream("the stream ended early".into()));
        }
        let content = self
            .blocks
            .into_iter()
            .flatten()
            .map(|block| match block["type"].as_str() {
                Some("text") => Block::Text(block["text"].as_str().unwrap_or("").to_string()),
                Some("tool_use") => Block::ToolUse {
                    id: block["id"].as_str().unwrap_or("").to_string(),
                    name: block["name"].as_str().unwrap_or("").to_string(),
                    input: block["input"].clone(),
                },
                _ => Block::Opaque(block),
            })
            .collect();
        Ok(Response {
            content,
            stop: StopReason::parse(self.stop.as_deref().unwrap_or("end_turn")),
            usage: self.usage,
        })
    }
}

fn append(block: &mut Value, field: &str, text: &str) {
    if let Some(object) = block.as_object_mut() {
        let current = object
            .entry(field)
            .or_insert_with(|| Value::String(String::new()));
        if let Some(s) = current.as_str() {
            *current = Value::String(format!("{s}{text}"));
        }
    }
}

/// Exposed for the tests of the loop in `lib.rs` and the fixtures.
#[cfg(test)]
pub(crate) fn assemble(stream: &str) -> Result<(Response, String), ProviderError> {
    let mut parser = sse::Parser::default();
    let mut assembler = Assembler::default();
    let mut text = String::new();
    let mut on_text = |t: &str| text.push_str(t);
    for event in parser.feed(stream.as_bytes()).unwrap() {
        assembler.apply(&event, &mut on_text)?;
    }
    let response = assembler.finish()?;
    Ok((response, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::TestServer;
    use domain::ToolName;

    const TOOL_STREAM: &str = include_str!("../tests/fixtures/tool_use.sse");
    const TEXT_STREAM: &str = include_str!("../tests/fixtures/text_with_thinking.sse");

    #[test]
    fn assembles_text_tool_use_and_usage() {
        let (response, text) = assemble(TOOL_STREAM).unwrap();
        assert_eq!(text, "Let me check the price.");
        assert_eq!(response.stop, StopReason::ToolUse);
        assert_eq!(
            response.content,
            vec![
                Block::Text("Let me check the price.".into()),
                Block::ToolUse {
                    id: "toolu_01".into(),
                    name: "price_item".into(),
                    input: json!({"item": {"kind": "slot", "slot": "Body Armour"}}),
                }
            ]
        );
        assert_eq!(response.usage.input_tokens, 12);
        assert_eq!(response.usage.cache_read_tokens, 900);
        assert_eq!(response.usage.output_tokens, 41);
    }

    #[test]
    fn thinking_blocks_are_kept_unchanged_for_the_next_request() {
        let (response, text) = assemble(TEXT_STREAM).unwrap();
        assert_eq!(text, "Your cheapest upgrade is the ring.");
        assert_eq!(response.stop, StopReason::EndTurn);
        assert_eq!(
            response.content[0],
            Block::Opaque(json!({"type": "thinking", "thinking": "", "signature": "EqQBsig=="}))
        );
        let message = Message {
            role: Role::Assistant,
            content: response.content.clone(),
        };
        assert_eq!(
            message_json(&message)["content"][0],
            json!({"type": "thinking", "thinking": "", "signature": "EqQBsig=="})
        );
    }

    #[test]
    fn stream_errors_and_early_ends() {
        let overloaded = "event: error\ndata: {\"type\": \"error\", \"error\": {\"type\": \"overloaded_error\", \"message\": \"Overloaded\"}}\n\n";
        assert_eq!(assemble(overloaded).unwrap_err(), ProviderError::Overloaded);
        let cut = TOOL_STREAM.split("event: message_stop").next().unwrap();
        assert_eq!(
            assemble(cut).unwrap_err(),
            ProviderError::Stream("the stream ended early".into())
        );
        let bad_json = "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t\",\"name\":\"build_cost\",\"input\":{}}}\n\nevent: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"a\"}}\n\nevent: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n";
        assert_eq!(
            assemble(bad_json).unwrap_err(),
            ProviderError::Stream("a tool call's input is not JSON".into())
        );
    }

    #[test]
    fn request_body_caches_tools_and_system_and_sends_no_sampling_params() {
        let tools: Vec<ToolSpec> = ToolName::ALL.iter().map(|t| t.spec()).collect();
        let messages = vec![Message::user_text("hi")];
        let request = Request {
            model: "claude-sonnet-5-5",
            system: "You are the exiled assistant.",
            tools: &tools,
            messages: &messages,
            max_tokens: 1000,
            tools_allowed: true,
        };
        let body = request_body(&request);
        assert_eq!(body["model"], "claude-sonnet-5-5");
        assert_eq!(body["stream"], true);
        assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
        assert_eq!(
            body["system"][0]["cache_control"],
            json!({"type": "ephemeral"})
        );
        assert_eq!(body["tools"].as_array().unwrap().len(), 8);
        assert_eq!(body["tools"][0]["name"], "price_item");
        assert_eq!(body["tools"][0]["input_schema"]["type"], "object");
        assert_eq!(
            body["messages"],
            json!([{"role": "user", "content": [{"type": "text", "text": "hi"}]}])
        );
        for absent in ["temperature", "top_p", "top_k", "tool_choice", "thinking"] {
            assert!(body.get(absent).is_none(), "{absent}");
        }
        let body = request_body(&Request {
            tools_allowed: false,
            ..request
        });
        assert_eq!(body["tool_choice"], json!({"type": "none"}));
    }

    #[test]
    fn api_key_is_trimmed_validated_and_never_printed() {
        assert!(ApiKey::new("   ").is_none());
        assert!(ApiKey::new("sk-ant\nx").is_none());
        let key = ApiKey::new("  sk-ant-secret  ").unwrap();
        assert_eq!(key.expose(), "sk-ant-secret");
        assert_eq!(format!("{key:?}"), "ApiKey(***)");
    }

    #[test]
    fn http_errors_map_without_echoing_the_body_beyond_the_message() {
        let body = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(http_error(401, body, None), ProviderError::InvalidKey);
        assert_eq!(
            http_error(429, "", Some(7)),
            ProviderError::RateLimited {
                retry_after_secs: Some(7)
            }
        );
        assert_eq!(http_error(529, "", None), ProviderError::Overloaded);
        let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"model: not found"}}"#;
        assert_eq!(
            http_error(404, body, None),
            ProviderError::Api {
                status: 404,
                message: "model: not found".into()
            }
        );
        assert_eq!(
            http_error(500, "<html>", None).to_string(),
            "the AI provider refused the request (500): unknown error"
        );
    }

    #[tokio::test]
    async fn streams_over_http_with_the_key_only_in_its_header() {
        let server = TestServer::start(|_| (200, "text/event-stream", TEXT_STREAM.to_string()));
        let provider = Anthropic::new(&server.url).with_key(ApiKey::new("sk-test-key").unwrap());
        let messages = vec![Message::user_text("cheapest upgrade?")];
        let request = Request {
            model: "claude-sonnet-5-5",
            system: "system",
            tools: &[],
            messages: &messages,
            max_tokens: 100,
            tools_allowed: true,
        };
        let mut streamed = String::new();
        let mut on_text = |t: &str| streamed.push_str(t);
        let cancel = AtomicBool::new(false);
        let response = provider
            .complete(request, &mut on_text, &cancel)
            .await
            .unwrap();
        assert_eq!(streamed, "Your cheapest upgrade is the ring.");
        assert_eq!(response.stop, StopReason::EndTurn);

        let seen = server.requests();
        assert_eq!(seen.len(), 1);
        let req = &seen[0];
        assert_eq!(req.line, "POST /v1/messages");
        assert_eq!(req.header("x-api-key").as_deref(), Some("sk-test-key"));
        assert_eq!(
            req.header("anthropic-version").as_deref(),
            Some(API_VERSION)
        );
        assert!(!req.body.contains("sk-test-key"), "key only in the header");
        let body: Value = serde_json::from_str(&req.body).unwrap();
        assert_eq!(
            body["messages"][0]["content"][0]["text"],
            "cheapest upgrade?"
        );
    }

    #[tokio::test]
    async fn http_error_status_is_mapped() {
        let server = TestServer::start(|_| {
            (
                401,
                "application/json",
                r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#.into(),
            )
        });
        let provider = Anthropic::new(&server.url).with_key(ApiKey::new("bad").unwrap());
        let messages = vec![Message::user_text("hi")];
        let request = Request {
            model: "m",
            system: "s",
            tools: &[],
            messages: &messages,
            max_tokens: 10,
            tools_allowed: true,
        };
        let cancel = AtomicBool::new(false);
        let err = provider
            .complete(request, &mut |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err, ProviderError::InvalidKey);
        assert!(!err.to_string().contains("bad"));
    }

    #[tokio::test]
    async fn cancelled_before_reading_the_stream() {
        let server = TestServer::start(|_| (200, "text/event-stream", TEXT_STREAM.to_string()));
        let provider = Anthropic::new(&server.url).with_key(ApiKey::new("k").unwrap());
        let messages = vec![Message::user_text("hi")];
        let request = Request {
            model: "m",
            system: "s",
            tools: &[],
            messages: &messages,
            max_tokens: 10,
            tools_allowed: true,
        };
        let cancel = AtomicBool::new(true);
        let err = provider
            .complete(request, &mut |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err, ProviderError::Cancelled);
    }
}

use std::collections::BTreeMap;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use crate::chat::sse::SseDecoder;

#[derive(Debug, Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Default)]
pub struct StreamOutcome {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub cancelled: bool,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    delta: Delta,
}

#[derive(Debug, Default, Deserialize)]
struct Delta {
    content: Option<String>,
    tool_calls: Option<Vec<DeltaToolCall>>,
}

#[derive(Debug, Deserialize)]
struct DeltaToolCall {
    index: usize,
    id: Option<String>,
    function: Option<DeltaFunction>,
}

#[derive(Debug, Deserialize)]
struct DeltaFunction {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Default)]
pub struct ToolCallAccumulator {
    calls: BTreeMap<usize, ToolCall>,
}

impl ToolCallAccumulator {
    pub fn push(
        &mut self,
        index: usize,
        id: Option<&str>,
        name: Option<&str>,
        arguments: Option<&str>,
    ) {
        let call = self.calls.entry(index).or_insert_with(|| ToolCall {
            id: String::new(),
            name: String::new(),
            arguments: String::new(),
        });
        if let Some(id) = id {
            if call.id.is_empty() {
                call.id = id.to_string();
            }
        }
        if let Some(name) = name {
            if call.name.is_empty() {
                call.name = name.to_string();
            }
        }
        if let Some(arguments) = arguments {
            call.arguments.push_str(arguments);
        }
    }

    pub fn finish(self) -> Vec<ToolCall> {
        self.calls.into_values().collect()
    }
}

pub fn build_body(model: &str, messages: &[ChatMessage], tools: &[Value]) -> Value {
    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": true,
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools.to_vec());
    }
    body
}

pub fn friendly_http_error(status: u16, body: &str) -> String {
    match status {
        401 => "OpenRouter rejected the API key. Check the key in Settings.".to_string(),
        402 => "OpenRouter says you're out of credits. Check your OpenRouter balance.".to_string(),
        429 => "OpenRouter rate-limited the request. Try again in a moment.".to_string(),
        500..=599 => format!("OpenRouter had a server error (HTTP {status}): {body}"),
        _ => format!("OpenRouter returned HTTP {status}: {body}"),
    }
}

pub async fn stream_completion<F>(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    messages: &[ChatMessage],
    tools: &[Value],
    cancel: CancellationToken,
    mut on_delta: F,
) -> Result<StreamOutcome, String>
where
    F: FnMut(&str) + Send,
{
    let body = build_body(model, messages, tools);
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(api_key)
        .header("X-Title", "Notch")
        .json(&body)
        .send()
        .await
        .map_err(|error| format!("Could not reach OpenRouter: {error}"))?;

    if !response.status().is_success() {
        let status = response.status().as_u16();
        let body = response.text().await.unwrap_or_default();
        return Err(friendly_http_error(status, &body));
    }

    let mut stream = response.bytes_stream();
    let mut decoder = SseDecoder::default();
    let mut outcome = StreamOutcome::default();
    let mut accumulator = ToolCallAccumulator::default();
    let mut done = false;

    while !done {
        tokio::select! {
            _ = cancel.cancelled() => {
                outcome.cancelled = true;
                break;
            }
            next = stream.next() => {
                match next {
                    Some(Ok(bytes)) => {
                        for payload in decoder.push(&bytes) {
                            if payload == "[DONE]" {
                                done = true;
                                break;
                            }
                            let chunk: StreamChunk = match serde_json::from_str(&payload) {
                                Ok(chunk) => chunk,
                                Err(error) => {
                                    log::debug!("notch: ignoring malformed OpenRouter event: {error}");
                                    continue;
                                }
                            };
                            for choice in chunk.choices {
                                if let Some(text) = choice.delta.content {
                                    if !text.is_empty() {
                                        outcome.text.push_str(&text);
                                        on_delta(&text);
                                    }
                                }
                                if let Some(tool_calls) = choice.delta.tool_calls {
                                    for call in tool_calls {
                                        accumulator.push(
                                            call.index,
                                            call.id.as_deref(),
                                            call.function.as_ref().and_then(|f| f.name.as_deref()),
                                            call.function
                                                .as_ref()
                                                .and_then(|f| f.arguments.as_deref()),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    Some(Err(error)) => {
                        return Err(format!("The OpenRouter stream failed: {error}"));
                    }
                    None => break,
                }
            }
        }
    }

    outcome.tool_calls = accumulator.finish();
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_is_openrouter_compatible() {
        let body = build_body(
            "anthropic/claude-haiku-5.5",
            &[
                ChatMessage {
                    role: "system".into(),
                    content: "sys".into(),
                },
                ChatMessage {
                    role: "user".into(),
                    content: "hi".into(),
                },
            ],
            &[],
        );
        assert_eq!(body["model"], "anthropic/claude-haiku-5.5");
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"][1]["role"], "user");
    }

    #[test]
    fn maps_common_http_failures_to_advice() {
        assert!(friendly_http_error(401, "").contains("API key"));
        assert!(friendly_http_error(402, "").contains("credits"));
        assert!(friendly_http_error(429, "").contains("rate"));
        assert!(friendly_http_error(500, "boom").contains("boom"));
    }

    #[test]
    fn merges_tool_call_fragments_by_index() {
        let mut a = ToolCallAccumulator::default();
        a.push(
            0,
            Some("call_1"),
            Some("add_reminder"),
            Some("{\"title\":\"Call "),
        );
        a.push(
            0,
            None,
            None,
            Some("dentist\",\"local_datetime\":\"2030-01-02T09:00\"}"),
        );
        let calls = a.finish();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "add_reminder");
        assert_eq!(
            calls[0].arguments,
            "{\"title\":\"Call dentist\",\"local_datetime\":\"2030-01-02T09:00\"}"
        );
    }
}

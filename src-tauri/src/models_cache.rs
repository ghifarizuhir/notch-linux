use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::models::ModelInfo;

pub struct ModelsCache {
    pub at: Instant,
    pub models: Vec<ModelInfo>,
}

pub const CACHE_TTL: Duration = Duration::from_secs(3600);

#[derive(Debug, Deserialize)]
struct RawResponse {
    #[serde(default)]
    data: Vec<RawModel>,
}

#[derive(Debug, Deserialize)]
struct RawModel {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    supported_parameters: Option<Vec<String>>,
    #[serde(default)]
    pricing: Option<RawPricing>,
}

#[derive(Debug, Default, Deserialize)]
struct RawPricing {
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    completion: Option<String>,
}

pub fn parse_models(json: &str) -> Result<Vec<ModelInfo>, String> {
    let response: RawResponse = serde_json::from_str(json)
        .map_err(|error| format!("Could not parse the model list: {error}"))?;

    let saw_supported_parameters = response
        .data
        .iter()
        .any(|model| model.supported_parameters.is_some());

    let mut models = response
        .data
        .into_iter()
        .filter(|model| {
            !saw_supported_parameters
                || model
                    .supported_parameters
                    .as_ref()
                    .is_some_and(|parameters| parameters.iter().any(|name| name == "tools"))
        })
        .map(|model| ModelInfo {
            name: model.name.unwrap_or_else(|| model.id.clone()),
            id: model.id,
            context_length: model.context_length.unwrap_or(0),
            prompt_price: model
                .pricing
                .as_ref()
                .and_then(|pricing| pricing.prompt.clone())
                .unwrap_or_default(),
            completion_price: model
                .pricing
                .as_ref()
                .and_then(|pricing| pricing.completion.clone())
                .unwrap_or_default(),
        })
        .collect::<Vec<_>>();

    models.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(models)
}

pub async fn fetch(client: &reqwest::Client) -> Result<Vec<ModelInfo>, String> {
    let response = client
        .get("https://openrouter.ai/api/v1/models")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|error| format!("Could not reach OpenRouter for the model list: {error}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "OpenRouter returned HTTP {} for the model list.",
            response.status().as_u16()
        ));
    }

    let body = response
        .text()
        .await
        .map_err(|error| format!("Could not read the model list: {error}"))?;
    parse_models(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_tool_capable_models_and_reads_prices() {
        let json = r#"{"data":[
          {"id":"a/with-tools","name":"With Tools","context_length":100000,
           "supported_parameters":["tools","temperature"],
           "pricing":{"prompt":"0.0000001","completion":"0.0000005"}},
          {"id":"b/no-tools","name":"No Tools","context_length":8000,
           "supported_parameters":["temperature"],
           "pricing":{"prompt":"0","completion":"0"}}
        ]}"#;
        let models = parse_models(json).unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "a/with-tools");
        assert_eq!(models[0].prompt_price, "0.0000001");
    }
}

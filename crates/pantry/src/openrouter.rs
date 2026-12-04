use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};

pub(crate) const DEFAULT_MODEL_ID: &str = "deepseek/deepseek-v4.1-flash";
pub(crate) const MODELS: [(&str, &str, &str); 2] = [
    (
        "deepseek/deepseek-v4.1-flash",
        "DeepSeek 4.1 Flash",
        "~$0.30/$1.20 — default, fast, cheap",
    ),
    (
        "google/gemini-3.8-flash",
        "Gemini 3.8 Flash",
        "~$0.83/$4.13 — reliable alternative",
    ),
];

pub(crate) const SYSTEM_PROMPT: &str = r#"You are a recipe generator. You reply with a single JSON object and nothing else — no markdown, no code fences, no commentary.

The JSON object must match this exact shape:
{
  "title": "string",
  "servings": 2,
  "ingredients": [
    { "name": "string", "quantity": 200, "unit": "g", "notes": "optional string" }
  ],
  "steps": [
    { "stepNumber": 1, "instruction": "string" }
  ]
}

Rules:
1. Output is a single JSON object matching the shape above, nothing else. "servings" is optional; every other field is required.
2. Metric measurements only: grams (g), millilitres (ml), and degrees Celsius (°C). Never use cups, ounces, pounds, tablespoons, teaspoons, or Fahrenheit.
3. Every step must be self-contained: restate the exact ingredient quantities used in that step (e.g. "Add 200 g flour and 5 g salt to the bowl"), never "add the flour" or "add the remaining ingredients". If a step uses no ingredients (e.g. "Preheat the oven to 180 °C"), say so explicitly.

Use realistic quantities and techniques. Keep instructions clear and concise."#;

#[derive(Debug)]
pub(crate) enum OpenRouterError {
    MissingApiKey,
    Request(String),
}

#[derive(Debug, Deserialize)]
pub(crate) struct GenerateInput {
    pub model: Option<String>,
    #[serde(default)]
    pub mode: GenerateMode,
    pub idea: Option<String>,
    pub ingredients: Option<String>,
    pub cuisine: Option<String>,
    #[serde(rename = "maxTime")]
    pub max_time: Option<i64>,
    pub servings: Option<i64>,
    #[serde(rename = "freeText")]
    pub free_text: Option<String>,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GenerateMode {
    #[default]
    Ingredients,
    Idea,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    choices: Option<Vec<Choice>>,
}

#[derive(Deserialize)]
struct Choice {
    message: Option<Message>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
}

pub(crate) fn is_allowed_model(model: &str) -> bool {
    MODELS.iter().any(|(id, _, _)| *id == model)
}

pub(crate) fn build_user_prompt(input: &GenerateInput) -> String {
    let mut lines = Vec::new();
    if input.mode == GenerateMode::Idea {
        lines.push(format!(
            "Create a recipe for: {}",
            input.idea.as_deref().unwrap_or_default()
        ));
    } else {
        lines.push("Generate a recipe with these constraints:".to_owned());
        if let Some(ingredients) = nonempty(input.ingredients.as_deref()) {
            lines.push(format!("- Ingredients on hand: {ingredients}"));
        }
    }
    if let Some(cuisine) = nonempty(input.cuisine.as_deref()) {
        lines.push(format!("- Cuisine: {cuisine}"));
    }
    if let Some(max_time) = input.max_time.filter(|value| *value > 0) {
        lines.push(format!("- Maximum total time: {max_time} minutes"));
    }
    if let Some(servings) = input.servings.filter(|value| *value > 0) {
        lines.push(format!("- Servings: {servings}"));
    }
    if input.mode != GenerateMode::Idea {
        if let Some(free_text) = nonempty(input.free_text.as_deref()) {
            lines.push(format!("- Additional request: {free_text}"));
        }
        if lines.len() == 1 {
            lines.push("- Surprise me with any simple recipe.".to_owned());
        }
    }
    lines.join("\n")
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty())
}

pub(crate) async fn call_openrouter(
    client: &Client,
    api_key: Option<&str>,
    model: &str,
    user_prompt: &str,
) -> Result<Value, OpenRouterError> {
    let api_key = api_key.ok_or(OpenRouterError::MissingApiKey)?;
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&json!({
            "model": model,
            "messages": [
                { "role": "system", "content": SYSTEM_PROMPT },
                { "role": "user", "content": user_prompt }
            ],
            "response_format": { "type": "json_object" },
            "max_tokens": 4096,
            "reasoning": { "effort": "low" }
        }))
        .send()
        .await
        .map_err(|error| OpenRouterError::Request(error.to_string()))?;

    if !response.status().is_success() {
        let status = response.status();
        let detail = response.text().await.unwrap_or_default();
        let detail: String = detail.chars().take(200).collect();
        return Err(OpenRouterError::Request(format!(
            "openrouter_http_{status}: {detail}"
        )));
    }

    let data = response
        .json::<ChatCompletionResponse>()
        .await
        .map_err(|error| OpenRouterError::Request(error.to_string()))?;
    let choice = data
        .choices
        .and_then(|choices| choices.into_iter().next())
        .ok_or_else(|| OpenRouterError::Request("openrouter_empty_response".to_owned()))?;
    let truncated = choice.finish_reason.as_deref() == Some("length");
    let content = choice
        .message
        .and_then(|message| message.content)
        .ok_or_else(|| OpenRouterError::Request("openrouter_empty_response".to_owned()))?;
    extract_json_payload(&content).map_err(|error| {
        if truncated {
            OpenRouterError::Request(format!("truncated: {error}"))
        } else {
            OpenRouterError::Request(error)
        }
    })
}

pub(crate) fn extract_json_payload(content: &str) -> Result<Value, String> {
    let text = strip_code_fence(content.trim()).unwrap_or(content.trim());
    match serde_json::from_str(text) {
        Ok(value) => Ok(value),
        Err(error) => {
            let start = text.find('{');
            let end = text.rfind('}');
            if let Some((start, end)) = start.zip(end).filter(|(start, end)| start < end) {
                if let Ok(value) = serde_json::from_str(&text[start..=end]) {
                    return Ok(value);
                }
            }
            Err(error.to_string())
        }
    }
}

fn strip_code_fence(text: &str) -> Option<&str> {
    let body = text.strip_prefix("```")?;
    let body = body.split_once('\n').map(|(_, rest)| rest).unwrap_or(body);
    let body = body.strip_suffix("```").unwrap_or(body);
    Some(body.trim())
}

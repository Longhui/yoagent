//! `web_search`: an [`AgentTool`] backed by a self-hosted SearXNG instance.
//!
//! Shared by `examples/web_search.rs` and `examples/cli.rs`. Copy this file
//! into your app to give an agent web access; yoagent itself ships no network
//! tools on purpose (an external service belongs in the application — see
//! `docs/design-philosophy.md`).
//!
//! SearXNG must serve JSON. In its `settings.yml`:
//!
//! ```yaml
//! search:
//!   formats:
//!     - html
//!     - json
//! ```

use std::time::Duration;

use yoagent::{AgentTool, Content, ToolContext, ToolError, ToolResult};

/// Searches a SearXNG instance over its JSON API (`POST {base}/search`).
pub struct WebSearchTool {
    base_url: String,
    /// SearXNG language code, e.g. `en`, `zh-CN`, or `all`.
    language: String,
    client: reqwest::Client,
}

impl WebSearchTool {
    /// Reads `SEARXNG_URL` (default `http://localhost:8080`) and
    /// `SEARXNG_LANGUAGE` (default `all`).
    pub fn from_env() -> Result<Self, String> {
        let base_url =
            std::env::var("SEARXNG_URL").unwrap_or_else(|_| "http://localhost:8080".into());
        let language = std::env::var("SEARXNG_LANGUAGE").unwrap_or_else(|_| "all".into());
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!(
                "yoagent-web-search-example/",
                env!("CARGO_PKG_VERSION")
            ))
            .build()
            .map_err(|e| format!("building the HTTP client failed: {e}"))?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            language,
            client,
        })
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl AgentTool for WebSearchTool {
    fn name(&self) -> &str {
        "web_search"
    }

    fn label(&self) -> &str {
        "Web search"
    }

    fn description(&self) -> &str {
        "Search the public web. Returns the top results as a numbered list with \
         title, URL and snippet. Use it for current events, prices, release \
         notes or documentation outside the working directory."
    }

    fn parameters_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "What to search for. Short keywords work better than full questions."
                },
                "max_results": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 20,
                    "default": 5,
                    "description": "How many results to return."
                },
                "language": {
                    "type": "string",
                    "description": "SearXNG language code such as \"zh-CN\" or \"en\". Defaults to the tool's own setting."
                }
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }

    async fn execute(
        &self,
        params: serde_json::Value,
        ctx: ToolContext,
    ) -> Result<ToolResult, ToolError> {
        let query = params["query"]
            .as_str()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .ok_or_else(|| ToolError::InvalidArgs("`query` must be a non-empty string".into()))?;
        let max_results = params["max_results"].as_u64().unwrap_or(5).clamp(1, 20) as usize;
        let language = params["language"]
            .as_str()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .unwrap_or(&self.language);

        // A form body, built by hand: reqwest's `.form()` needs its `form`
        // feature, which this crate does not enable.
        let form = format!(
            "q={}&format=json&language={}&safesearch=1",
            urlencode(query),
            urlencode(language)
        );
        let request = self
            .client
            .post(format!("{}/search", self.base_url))
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(form)
            .send();

        // `ctx.cancel` fires on Ctrl+C in the CLI and on an aborted run.
        let response = tokio::select! {
            _ = ctx.cancel.cancelled() => return Err(ToolError::Cancelled),
            response = request => response
                .map_err(|e| ToolError::Failed(format!("request to SearXNG failed: {e}")))?,
        };

        let status = response.status();
        let body = tokio::select! {
            _ = ctx.cancel.cancelled() => return Err(ToolError::Cancelled),
            body = response.text() => body
                .map_err(|e| ToolError::Failed(format!("reading the SearXNG response failed: {e}")))?,
        };

        if !status.is_success() {
            let snippet: String = body.trim().chars().take(300).collect();
            return Err(ToolError::Failed(format!(
                "SearXNG answered {status}: {snippet}"
            )));
        }

        let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| {
            ToolError::Failed(format!(
                "SearXNG did not return JSON ({e}); enable `json` under `search.formats` in settings.yml"
            ))
        })?;

        let mut lines: Vec<String> = Vec::new();
        let mut details: Vec<serde_json::Value> = Vec::new();

        // SearXNG answers simple factual questions directly, outside `results`.
        if let Some(answers) = json["answers"].as_array() {
            for answer in answers.iter().filter_map(|a| a.as_str()).take(2) {
                lines.push(format!("Answer: {}", answer.trim()));
            }
        }

        let results = json["results"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        for (index, result) in results.iter().take(max_results).enumerate() {
            let title = result["title"].as_str().unwrap_or("(untitled)").trim();
            let url = result["url"].as_str().unwrap_or("").trim();
            let snippet = truncate(result["content"].as_str().unwrap_or("").trim(), 400);
            lines.push(format!("{}. {title}\n   {url}\n   {snippet}", index + 1));
            details.push(serde_json::json!({
                "title": title,
                "url": url,
                "snippet": snippet,
            }));
        }

        let details = serde_json::json!({ "query": query, "results": details });
        if lines.is_empty() {
            return Ok(ToolResult {
                content: vec![Content::Text {
                    text: format!("No results for {query:?}."),
                }],
                details,
            });
        }
        Ok(ToolResult {
            content: vec![Content::Text {
                text: lines.join("\n\n"),
            }],
            details,
        })
    }
}

/// Percent-encode one form value: RFC 3986 unreserved bytes kept, space as `+`.
fn urlencode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0F) as usize] as char);
            }
        }
    }
    out
}

/// Cut `text` to `max_chars` characters, marking the cut.
fn truncate(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().nth(max_chars).is_some() {
        out.push('…');
    }
    out
}

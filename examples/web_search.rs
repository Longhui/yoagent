//! Web search as a custom [`AgentTool`], backed by a self-hosted SearXNG.
//!
//! The tool itself is `examples/support/web_search.rs` — copy that file into
//! your app and register it the same way. yoagent ships no network tools on
//! purpose (an external service belongs in the application — see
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
//!
//! Run against LM Studio (`LMSTUDIO.md`) and a local SearXNG:
//!
//! ```text
//! cargo run --example web_search -- "latest Rust release news"
//! ```
//!
//! `--api-url` / `--model` point the model at any OpenAI-compatible endpoint
//! (the defaults match `lmstudio.toml`). The search backend comes from
//! `SEARXNG_URL` (default `http://localhost:8080`) and `SEARXNG_LANGUAGE`
//! (default `all`).

mod support;

use support::web_search::WebSearchTool;
use yoagent::agent::Agent;
use yoagent::provider::ModelConfig;
use yoagent::*;

const USAGE: &str = "\
usage: cargo run --example web_search -- [--api-url URL] [--model ID] [prompt...]

The model defaults to LM Studio (http://localhost:1234/v1, qwen3-8b); any
OpenAI-compatible endpoint works. The search backend comes from SEARXNG_URL
(default http://localhost:8080) and SEARXNG_LANGUAGE (default \"all\").";

fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}

#[tokio::main]
async fn main() {
    let mut api_url = "http://localhost:1234/v1".to_string();
    let mut model = "qwen3-8b".to_string();
    let mut prompt_parts: Vec<String> = Vec::new();

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--api-url" => {
                api_url = args
                    .next()
                    .unwrap_or_else(|| fail("--api-url needs a value"))
            }
            "--model" => model = args.next().unwrap_or_else(|| fail("--model needs a value")),
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            _ => prompt_parts.push(arg),
        }
    }

    let prompt = if prompt_parts.is_empty() {
        "Search the web for the latest Rust release and summarize it with source links.".to_string()
    } else {
        prompt_parts.join(" ")
    };

    let tool = WebSearchTool::from_env().unwrap_or_else(|message| fail(&message));

    let mut agent = Agent::from_config(ModelConfig::local(&api_url, &model))
        .with_system_prompt(
            "You are a helpful assistant. When a question needs current information, \
             call web_search and cite the URLs you used.",
        )
        .with_tools(vec![Box::new(tool)]);

    eprintln!("model: {model} at {api_url}");
    let mut rx = agent.prompt(&prompt).await;
    while let Some(event) = rx.recv().await {
        match event {
            AgentEvent::MessageUpdate {
                delta: StreamDelta::Text { delta },
                ..
            } => print!("{delta}"),
            AgentEvent::ToolExecutionStart {
                tool_name, args, ..
            } => {
                let query = args["query"].as_str().unwrap_or("");
                eprintln!("\n[{tool_name}: {query}]");
            }
            AgentEvent::AgentEnd { stats, .. } => {
                eprintln!(
                    "\n[{} in / {} out tokens]",
                    stats.usage.input, stats.usage.output
                );
            }
            _ => {}
        }
    }
    agent.finish().await;
}

//! rustiphy-llm: one-line summaries from a local OpenAI-compatible server,
//! cached by blake3 content hash. Everything else in rustiphy works without it.
//!
//! Part of [rustiphy](https://rustiphy.xyz/), spelled with "ph": a live code graph for AI coding
//! agents, served over MCP. Source: <https://github.com/truekiwwy/rustiphy>.
//! Not related to the `rustify` HTTP crate.

pub mod client;
pub mod enricher;
pub mod error;

pub use client::{LlmClient, LlmConfig};
pub use enricher::{EnrichStats, cached_summaries, enrich};
pub use error::LlmError;

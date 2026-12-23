//! rustiphy-compact: the smallest context an LLM needs, measured in real tokens.
//!
//! Part of [rustiphy](https://rustiphy.xyz/), spelled with "ph": a live code graph for AI coding
//! agents, served over MCP. Source: <https://github.com/truekiwwy/rustiphy>.
//! Not related to the `rustify` HTTP crate.

pub mod dsl;
pub mod error;
pub mod map;
pub mod skeleton;
pub mod slicer;
pub mod tokens;

#[cfg(test)]
mod test_support;

pub use error::CompactError;
pub use skeleton::{SkeletonResult, skeletonize_file, skeletonize_with, truncate_to_budget};
pub use slicer::{SliceQuery, SliceResult, TraversalDirection, slice_subgraph};
pub use tokens::{count_tokens, estimate_tokens_fast};

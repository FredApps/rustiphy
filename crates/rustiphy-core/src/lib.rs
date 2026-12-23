//! rustiphy-core: deterministic code graph built from tree-sitter ASTs, or from
//! line patterns for languages without a grammar.
//!
//! Part of [rustiphy](https://rustiphy.xyz/), spelled with "ph": a live code graph for AI coding
//! agents, served over MCP. Source: <https://github.com/truekiwwy/rustiphy>.
//! Not related to the `rustify` HTTP crate.

pub mod community;
mod config;
pub mod error;
pub mod extract;
mod grammar;
pub mod graph;
mod heuristic;
mod imports;
mod jsconfig;
pub mod lang;
mod languages;
pub mod model;
pub mod outline;
pub mod scan;
pub mod storage;
pub mod sync;
mod values;
pub mod workspace;

pub use error::CoreError;
pub use extract::{FileFacts, RawRef, RefSource, extract};
pub use graph::{CodeGraph, Delta, EdgeId, UpdateStats};
pub use lang::{Engine, Lang, LanguageInfo, LanguageRegistry};
pub use model::{EdgeKind, Node, NodeKind};
pub use scan::{Scan, SkipReason, scan};
pub use storage::GraphStore;
pub use sync::{FileSync, SyncReport, reconcile, sync_paths};
pub use workspace::{Workspace, WorkspaceConfig};

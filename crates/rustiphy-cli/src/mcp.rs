//! `rustiphy mcp`: resident MCP server on stdio.
//!
//! The graph stays in memory and a file watcher keeps it current, so every
//! tool call costs milliseconds. stdout carries JSON-RPC only: every log line
//! goes to stderr.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock, RwLockReadGuard};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebouncedEventBatch, Debouncer, new_debouncer};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router,
};
use rustiphy_compact::dsl::Summaries;
use rustiphy_compact::map::{SearchFilter, architecture_map, search_symbols};
use rustiphy_compact::{
    SliceQuery, TraversalDirection, count_tokens, skeletonize_file, slice_subgraph,
    truncate_to_budget,
};
use rustiphy_core::scan::read_source;
use rustiphy_core::{CodeGraph, GraphStore, Lang, reconcile, sync_paths};
use rustiphy_llm::cached_summaries;
use serde::Deserialize;

use crate::index::{self, repo_name, repo_root};

const DEBOUNCE: Duration = Duration::from_millis(150);
/// Upper bounds on what one call may ask for, so no answer floods an agent's context.
const MAX_DEPTH: usize = 6;
const MAX_ROWS: usize = 100;
const MAX_BUDGET: usize = 8000;
/// Below this not even the headers fit.
const MIN_BUDGET: usize = 100;

fn budget(asked: Option<usize>, default: usize) -> usize {
    asked.unwrap_or(default).clamp(MIN_BUDGET, MAX_BUDGET)
}

struct State {
    root: PathBuf,
    repo: String,
    graph: CodeGraph,
    store: Option<GraphStore>,
    summaries: Summaries,
}

impl State {
    fn refresh_summaries(&mut self) {
        if let Some(store) = &self.store {
            match cached_summaries(&self.graph, store) {
                Ok(s) => self.summaries = s,
                Err(e) => eprintln!("[mcp] cannot read summaries: {e}"),
            }
        }
    }
}

#[derive(Clone)]
pub struct RustiphyMcp {
    state: Arc<RwLock<State>>,
    #[allow(dead_code, reason = "read by the tool_handler macro")]
    tool_router: ToolRouter<Self>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct MapParams {
    #[schemars(description = "Largest communities to list (default 20)")]
    max_communities: Option<usize>,
    #[schemars(description = "Hard cap on output tokens (default 900)")]
    token_budget: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct SliceParams {
    #[schemars(description = "Symbol names, qualified names (Foo::bar), node ids or file paths")]
    symbols: Vec<String>,
    #[schemars(description = "Hops from the symbols (default 2, at most 6)")]
    depth: Option<usize>,
    #[schemars(description = "Hard cap on output tokens (default 900)")]
    token_budget: Option<usize>,
    #[schemars(description = "both (default), callers or callees")]
    direction: Option<String>,
    #[schemars(description = "Full row per node and edge, with communities (default false)")]
    verbose: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct SkeletonParams {
    #[schemars(description = "File path relative to the repository root")]
    file: String,
    #[schemars(description = "Functions whose bodies stay intact: bar, or Foo::bar for one type")]
    focus_symbols: Option<Vec<String>>,
    #[schemars(description = "Hard cap on output tokens (default 3000)")]
    token_budget: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct CallersParams {
    #[schemars(description = "Symbol whose callers, importers and containers you need")]
    symbol: String,
    #[schemars(description = "Hops upstream (default 2, at most 6)")]
    depth: Option<usize>,
    #[schemars(description = "Hard cap on output tokens (default 700)")]
    token_budget: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct SearchParams {
    #[schemars(
        description = "Case-insensitive words, all matched against names, qualified names and signatures"
    )]
    query: String,
    #[schemars(
        description = "Only this kind: fn, method, struct, class, enum, trait, iface, type, const, macro, mod, file"
    )]
    kind: Option<String>,
    #[schemars(description = "Maximum rows (default 20, at most 100)")]
    limit: Option<usize>,
    #[schemars(description = "Only files under this path prefix, such as crates/core/")]
    path: Option<String>,
    #[schemars(description = "Only this language or extension: rust, python, ts, js, tsx")]
    lang: Option<String>,
}

fn ok(text: String) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

fn fail(text: String) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::error(vec![ContentBlock::text(text)]))
}

#[tool_router]
impl RustiphyMcp {
    fn new(state: Arc<RwLock<State>>) -> Self {
        Self {
            state,
            tool_router: Self::tool_router(),
        }
    }

    fn read(&self) -> RwLockReadGuard<'_, State> {
        self.state.read().unwrap_or_else(|e| e.into_inner())
    }

    fn slice(
        &self,
        seeds: Vec<String>,
        max_depth: usize,
        token_budget: usize,
        direction: TraversalDirection,
        verbose: bool,
    ) -> Result<CallToolResult, McpError> {
        if seeds.is_empty() || seeds.iter().any(|s| s.trim().is_empty()) {
            return fail("name at least one symbol, and no empty ones".to_owned());
        }
        let s = self.read();
        let r = slice_subgraph(
            &s.graph,
            &SliceQuery {
                seeds,
                max_depth: max_depth.min(MAX_DEPTH),
                token_budget,
                direction,
                repo: s.repo.clone(),
                verbose,
                summaries: s.summaries.clone(),
            },
        );
        let mut notes = r.ambiguous;
        if !r.unresolved.is_empty() {
            notes.push(format!(
                "no symbol matches {}; try search_symbols",
                r.unresolved.join(", ")
            ));
        }
        if r.seeds.is_empty() {
            return fail(notes.join("\n"));
        }
        let blocks = std::iter::once(r.dsl).chain(notes);
        Ok(CallToolResult::success(
            blocks.map(ContentBlock::text).collect(),
        ))
    }

    #[tool(
        description = "Start here. Repository map: largest communities, then most connected symbols."
    )]
    async fn get_architecture_map(
        &self,
        Parameters(p): Parameters<MapParams>,
    ) -> Result<CallToolResult, McpError> {
        let s = self.read();
        ok(architecture_map(
            &s.graph,
            &s.summaries,
            &s.repo,
            p.max_communities.unwrap_or(20),
            budget(p.token_budget, 900),
        ))
    }

    #[tool(
        description = "Signatures, file:line and links around symbols, within token_budget. Use instead of opening files."
    )]
    async fn get_context_slice(
        &self,
        Parameters(p): Parameters<SliceParams>,
    ) -> Result<CallToolResult, McpError> {
        let direction = match p.direction.as_deref().unwrap_or("both") {
            "both" => TraversalDirection::Both,
            "callers" => TraversalDirection::Callers,
            "callees" => TraversalDirection::Callees,
            other => {
                return fail(format!(
                    "direction must be both, callers or callees, not {other}"
                ));
            }
        };
        self.slice(
            p.symbols,
            p.depth.unwrap_or(2),
            budget(p.token_budget, 900),
            direction,
            p.verbose.unwrap_or(false),
        )
    }

    #[tool(
        description = "A file with function bodies stubbed, except focus_symbols. Use instead of reading the file."
    )]
    async fn get_file_skeleton(
        &self,
        Parameters(p): Parameters<SkeletonParams>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.read().root.clone();
        let Some(abs) = inside(&root, &p.file) else {
            return fail(format!("{} is not a file inside the repository", p.file));
        };
        let Some(lang) = Lang::from_path(&abs) else {
            return fail(format!("unsupported file type: {}", p.file));
        };
        let src = match read_source(&abs) {
            Ok(src) => src,
            Err(e) => return fail(e.to_string()),
        };
        match skeletonize_file(&src, lang, &p.focus_symbols.unwrap_or_default()) {
            Ok(r) => {
                let (code, omitted) = truncate_to_budget(&r.code, budget(p.token_budget, 3000));
                let mut note = format!(
                    "[skeleton] {}: {} -> {} tokens (-{:.1}%)",
                    p.file, r.original_tokens, r.skeleton_tokens, r.reduction_pct
                );
                if omitted > 0 {
                    note.push_str(&format!(
                        "; {omitted} lines cut by token_budget, raise it or use get_context_slice"
                    ));
                }
                Ok(CallToolResult::success(vec![
                    ContentBlock::text(code),
                    ContentBlock::text(note),
                ]))
            }
            Err(e) => fail(e.to_string()),
        }
    }

    #[tool(
        description = "Who calls, uses, imports or contains a symbol. Run before changing a signature or deleting code."
    )]
    async fn find_callers(
        &self,
        Parameters(p): Parameters<CallersParams>,
    ) -> Result<CallToolResult, McpError> {
        self.slice(
            vec![p.symbol],
            p.depth.unwrap_or(2),
            budget(p.token_budget, 700),
            TraversalDirection::Callers,
            false,
        )
    }

    #[tool(
        description = "Find symbols by name or signature text. One row per match: id|kind|lines|sig."
    )]
    async fn search_symbols(
        &self,
        Parameters(p): Parameters<SearchParams>,
    ) -> Result<CallToolResult, McpError> {
        if p.query.trim().is_empty() {
            return fail("query is empty; use get_architecture_map for an overview".to_owned());
        }
        let s = self.read();
        ok(search_symbols(
            &s.graph,
            &p.query,
            SearchFilter {
                kind: p.kind.as_deref(),
                path: p.path.as_deref(),
                lang: p.lang.as_deref(),
            },
            p.limit.unwrap_or(20).min(MAX_ROWS),
        ))
    }
}

#[tool_handler]
impl ServerHandler for RustiphyMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("rustiphy", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Code graph of this repository, kept current as files change. Start with \
                 get_architecture_map, locate code with search_symbols, read it with \
                 get_context_slice or get_file_skeleton instead of whole files, and run \
                 find_callers before changing a signature.",
            )
    }
}

/// `file` resolved under `root`, refusing anything that escapes it.
fn inside(root: &Path, file: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let abs = root.join(file).canonicalize().ok()?;
    (abs.starts_with(&root) && abs.is_file()).then_some(abs)
}

pub async fn run(path: &Path) -> Result<()> {
    let root = repo_root(path)?;
    let started = Instant::now();
    let (graph, store) = index::load(&root)?;
    let summaries = match &store {
        Some(store) => cached_summaries(&graph, store)?,
        None => Summaries::default(),
    };
    // The first count loads the tokenizer; do it before the first tool call.
    count_tokens("warm");
    eprintln!(
        "[mcp] {}: {} files, {} nodes ready in {:.0} ms",
        root.display(),
        graph.files().count(),
        graph.graph().node_count(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    let state = Arc::new(RwLock::new(State {
        repo: repo_name(&root),
        root: root.clone(),
        graph,
        store,
        summaries,
    }));
    let _watcher = watch(state.clone(), &root)?;

    let service = RustiphyMcp::new(state.clone())
        .serve(rmcp::transport::stdio())
        .await
        .context("MCP handshake failed")?;
    service.waiting().await?;
    if let Some(store) = &state.read().unwrap_or_else(|e| e.into_inner()).store {
        store.flush()?;
    }
    Ok(())
}

/// Applies file changes to the shared graph. Dropping the result stops watching.
fn watch(state: Arc<RwLock<State>>, root: &Path) -> Result<Debouncer<RecommendedWatcher>> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut debouncer = new_debouncer(DEBOUNCE, move |res| {
        let _ = tx.send(res);
    })?;
    debouncer
        .watcher()
        .watch(root, RecursiveMode::Recursive)
        .with_context(|| format!("cannot watch {}", root.display()))?;
    let root = root.to_path_buf();
    tokio::spawn(async move {
        while let Some(batch) = rx.recv().await {
            let events = match batch {
                Ok(events) => events,
                Err(e) => {
                    eprintln!("[mcp] watcher error: {e}");
                    continue;
                }
            };
            let mut guard = state.write().unwrap_or_else(|e| e.into_inner());
            let s = &mut *guard;
            let result = match events {
                DebouncedEventBatch::Events(events) => {
                    let paths: BTreeSet<PathBuf> = events.into_iter().map(|e| e.path).collect();
                    let paths = paths.iter().map(PathBuf::as_path);
                    sync_paths(&mut s.graph, s.store.as_ref(), &root, paths)
                }
                // The watcher lost events: only a full re-check is safe.
                _ => reconcile(&mut s.graph, s.store.as_ref(), &root),
            };
            let report = match result {
                Ok(report) => report,
                Err(e) => {
                    eprintln!("[mcp] update failed: {e}");
                    continue;
                }
            };
            for f in &report.changed {
                eprintln!("[mcp] {}", f.describe());
            }
            for e in &report.errors {
                eprintln!("[mcp] skipped: {e}");
            }
            if !report.changed.is_empty() {
                s.refresh_summaries();
            }
        }
    });
    Ok(debouncer)
}

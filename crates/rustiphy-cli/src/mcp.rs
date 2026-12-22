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
use petgraph::stable_graph::NodeIndex;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router,
};
use rustiphy_compact::dsl::{Summaries, kind_label};
use rustiphy_compact::map::{SearchFilter, architecture_map, search_symbols};
use rustiphy_compact::{
    SliceQuery, TraversalDirection, count_tokens, skeletonize_with, slice_subgraph,
    truncate_to_budget,
};
use rustiphy_core::scan::read_source;
use rustiphy_core::{
    CodeGraph, GraphStore, LanguageRegistry, Node, Workspace, WorkspaceConfig, reconcile,
    sync_paths,
};
use rustiphy_llm::cached_summaries;
use serde::Deserialize;

use crate::index::{self, repo_name, repo_root};
use crate::workspace;

const DEBOUNCE: Duration = Duration::from_millis(150);
/// Upper bounds on what one call may ask for, so no answer floods an agent's context.
const MAX_DEPTH: usize = 6;
const MAX_ROWS: usize = 100;
const MAX_BUDGET: usize = 8000;
const DEFAULT_SOURCE_LINES: usize = 200;
const MAX_SOURCE_LINES: usize = 1000;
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
    /// Set when `graph` joins several repositories; `store` is then unused.
    workspace: Option<Workspace>,
}

impl State {
    fn of_repo(root: &Path) -> Result<Self> {
        let (graph, store) = index::load(root)?;
        let summaries = match &store {
            Some(store) => cached_summaries(&graph, store)?,
            None => Summaries::default(),
        };
        Ok(Self {
            repo: repo_name(root),
            root: root.to_path_buf(),
            graph,
            store,
            summaries,
            workspace: None,
        })
    }

    fn of_workspace(ws: Workspace) -> Self {
        let (graph, summaries) = workspace::federate(&ws);
        Self {
            root: ws.config.root.clone(),
            repo: ws.config.name().to_owned(),
            graph,
            store: None,
            summaries,
            workspace: Some(ws),
        }
    }

    /// Root and root-relative path behind a path of the graph.
    fn locate(&self, path: &str) -> Result<(PathBuf, String), String> {
        let Some(ws) = &self.workspace else {
            return Ok((self.root.clone(), path.to_owned()));
        };
        match ws.locate(path) {
            Some((repo, rel)) => Ok((repo.root.clone(), rel.to_owned())),
            None => Err(format!(
                "{path} names no repository; write repo:path with one of {}",
                repo_ids(ws)
            )),
        }
    }

    fn refresh_summaries(&mut self) {
        if let Some(store) = &self.store {
            match cached_summaries(&self.graph, store) {
                Ok(s) => self.summaries = s,
                Err(e) => eprintln!("[mcp] cannot read summaries: {e}"),
            }
        }
    }
}

fn repo_ids(ws: &Workspace) -> String {
    let ids: Vec<&str> = ws.repos.iter().map(|r| r.id.as_str()).collect();
    ids.join(", ")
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
struct SourceParams {
    #[schemars(description = "Node id, qualified name (Foo::bar) or unique short name")]
    symbol: String,
    #[schemars(description = "Maximum source lines to return (default 200, at most 1000)")]
    max_lines: Option<usize>,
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
    #[schemars(description = "Only this language or extension: rust, python, ts, go, cs")]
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
        let (root, file) = match self.read().locate(&p.file) {
            Ok(found) => found,
            Err(msg) => return fail(msg),
        };
        let Some(abs) = inside(&root, &file) else {
            return fail(format!("{} is not a file inside the repository", p.file));
        };
        let registry = match LanguageRegistry::load(&root) {
            Ok(r) => r,
            Err(e) => return fail(e.to_string()),
        };
        let src = match read_source(&abs) {
            Ok(src) => src,
            Err(e) => return fail(e.to_string()),
        };
        let lang = registry.detect(&file.replace('\\', "/"), &src);
        let Some(lang) = lang.filter(|_| registry.is_candidate(&file)) else {
            return fail(format!("unsupported file type: {}", p.file));
        };
        match skeletonize_with(&registry, &src, lang, &p.focus_symbols.unwrap_or_default()) {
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
        description = "Exact source lines of one symbol, by node id, qualified name or unique name. Use instead of reading the file."
    )]
    async fn get_symbol_source(
        &self,
        Parameters(p): Parameters<SourceParams>,
    ) -> Result<CallToolResult, McpError> {
        let located = {
            let s = self.read();
            resolve_symbol(&s.graph, &p.symbol).and_then(|node| Ok((s.locate(&node.path)?, node)))
        };
        let ((root, rel), node) = match located {
            Ok(found) => found,
            Err(msg) => return fail(msg),
        };
        let Some(abs) = inside(&root, &rel) else {
            return fail(format!("{} is not a file inside the repository", node.path));
        };
        let src = match read_source(&abs) {
            Ok(src) => src,
            Err(e) => return fail(e.to_string()),
        };
        let lines: Vec<&str> = src.lines().collect();
        let start = node.start_line.max(1) as usize - 1;
        let end = (node.end_line as usize).min(lines.len());
        if start >= end || start >= lines.len() {
            return fail(format!(
                "{}: lines {}-{} are outside the file on disk ({} lines)",
                node.path,
                node.start_line,
                node.end_line,
                lines.len()
            ));
        }
        let total = end - start;
        let max_lines = p
            .max_lines
            .unwrap_or(DEFAULT_SOURCE_LINES)
            .clamp(1, MAX_SOURCE_LINES);
        let kept = total.min(max_lines);
        let joined = lines[start..start + kept].join("\n");
        let (code, token_cut) = truncate_to_budget(&joined, budget(p.token_budget, 3000));
        let mut note = format!(
            "[source] {}:{}-{} ({}, {} lines)",
            node.path,
            start + 1,
            end,
            kind_label(node.kind),
            total
        );
        if kept < total {
            note.push_str(&format!(
                "; truncated to {kept} of {total} lines by max_lines, raise it or use get_file_skeleton"
            ));
        }
        if token_cut > 0 {
            note.push_str(&format!(
                "; {token_cut} lines cut by token_budget, raise it or use get_file_skeleton"
            ));
        }
        Ok(CallToolResult::success(vec![
            ContentBlock::text(code),
            ContentBlock::text(note),
        ]))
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
        let mut instructions =
            "Code graph of this repository, kept current as files change. Start with \
             get_architecture_map, locate code with search_symbols, read it with \
             get_symbol_source, get_context_slice or get_file_skeleton instead of whole \
             files, and run find_callers before changing a signature."
                .to_owned();
        if let Some(ws) = &self.read().workspace {
            instructions.push_str(&format!(
                " This is a workspace of several repositories ({}): paths read repo:path, ids \
                 repo:path::symbol, HTTP routes repo:path::GET /x. Edges package_dep, contract \
                 and http_call cross repositories.",
                repo_ids(ws)
            ));
        }
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("rustiphy", env!("CARGO_PKG_VERSION")))
            .with_instructions(instructions)
    }
}

/// Exact id first, then qualified name, then unique short name. Ambiguous names
/// come back as a list of ids so the caller can pick one.
fn resolve_symbol(g: &CodeGraph, symbol: &str) -> Result<Node, String> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return Err("symbol is empty; pass a node id, qualified name or short name".to_owned());
    }
    if let Some(ix) = g.index_of(symbol) {
        return Ok(g.graph()[ix].clone());
    }
    let graph = g.graph();
    let last = symbol.rsplit("::").next().unwrap_or(symbol);
    let last = last.rsplit('.').next().unwrap_or(last);
    let qualified: Vec<NodeIndex> = g
        .by_name(last)
        .iter()
        .copied()
        .filter(|&ix| graph[ix].qualified_name == symbol)
        .collect();
    let candidates = if qualified.is_empty() {
        g.by_name(symbol).to_vec()
    } else {
        qualified
    };
    match candidates.as_slice() {
        [] => Err(format!("no symbol matches {symbol}; try search_symbols")),
        [ix] => Ok(graph[*ix].clone()),
        many => {
            let mut msg = format!(
                "symbol {symbol} is ambiguous ({} candidates); pass an exact id:\n",
                many.len()
            );
            for ix in many.iter().take(MAX_ROWS) {
                let n = &graph[*ix];
                msg.push_str(&format!(
                    "{}|{}|{}:{}-{}\n",
                    n.id,
                    kind_label(n.kind),
                    n.path,
                    n.start_line,
                    n.end_line
                ));
            }
            if many.len() > MAX_ROWS {
                msg.push_str(&format!("... and {} more\n", many.len() - MAX_ROWS));
            }
            Err(msg)
        }
    }
}

/// `file` resolved under `root`, refusing anything that escapes it.
fn inside(root: &Path, file: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let abs = root.join(file).canonicalize().ok()?;
    (abs.starts_with(&root) && abs.is_file()).then_some(abs)
}

pub async fn run(path: &Path, workspace: Option<&Path>) -> Result<()> {
    let root = repo_root(path)?;
    let started = Instant::now();
    let config = match workspace {
        Some(path) => Some(WorkspaceConfig::load(path)?),
        None => WorkspaceConfig::find(&root)?,
    };
    let (state, roots, files) = match config {
        Some(config) => {
            let ws = workspace::open(config)?;
            let roots = ws.repos.iter().map(|r| r.root.clone()).collect();
            let files: usize = ws.repos.iter().map(|r| r.graph.files().count()).sum();
            (State::of_workspace(ws), roots, files)
        }
        None => {
            let state = State::of_repo(&root)?;
            let files = state.graph.files().count();
            (state, vec![root], files)
        }
    };
    // The first count loads the tokenizer; do it before the first tool call.
    count_tokens("warm");
    eprintln!(
        "[mcp] {}: {files} files, {} nodes ready in {:.0} ms",
        state.root.display(),
        state.graph.graph().node_count(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    let state = Arc::new(RwLock::new(state));
    let _watcher = watch(state.clone(), &roots)?;

    let service = RustiphyMcp::new(state.clone())
        .serve(rmcp::transport::stdio())
        .await
        .context("MCP handshake failed")?;
    service.waiting().await?;
    Ok(())
}

/// Applies file changes to the shared graph. Dropping the result stops watching.
fn watch(state: Arc<RwLock<State>>, roots: &[PathBuf]) -> Result<Debouncer<RecommendedWatcher>> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut debouncer = new_debouncer(DEBOUNCE, move |res| {
        let _ = tx.send(res);
    })?;
    for root in roots {
        debouncer
            .watcher()
            .watch(root, RecursiveMode::Recursive)
            .with_context(|| format!("cannot watch {}", root.display()))?;
    }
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
            let paths: Option<BTreeSet<PathBuf>> = match events {
                DebouncedEventBatch::Events(events) => {
                    Some(events.into_iter().map(|e| e.path).collect())
                }
                // The watcher lost events: only a full re-check is safe.
                _ => None,
            };
            if let Some(ws) = &mut s.workspace {
                match workspace::apply(ws, paths.as_ref()) {
                    Ok(true) => (s.graph, s.summaries) = workspace::federate(ws),
                    Ok(false) => {}
                    Err(e) => eprintln!("[mcp] update failed: {e}"),
                }
                continue;
            }
            let result = match &paths {
                Some(paths) => {
                    let paths = paths.iter().map(PathBuf::as_path);
                    sync_paths(&mut s.graph, s.store.as_ref(), &s.root, paths)
                }
                None => reconcile(&mut s.graph, s.store.as_ref(), &s.root),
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

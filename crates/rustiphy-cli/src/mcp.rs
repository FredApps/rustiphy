//! `rustiphy mcp`: resident MCP server on stdio.
//!
//! The graph stays in memory and a file watcher keeps it current, so every
//! tool call costs milliseconds. stdout carries JSON-RPC only: every log line
//! goes to stderr.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebouncedEventBatch, Debouncer, new_debouncer};
use rmcp::ServiceExt;
use rustiphy_compact::count_tokens;
use rustiphy_compact::dsl::Summaries;
use rustiphy_core::{GraphStore, Workspace, WorkspaceConfig, reconcile, sync_paths};
use rustiphy_llm::cached_summaries;
use rustiphy_server::tools::{RustiphyMcp, View};

use crate::index::{self, repo_name, repo_root};
use crate::workspace;

const DEBOUNCE: Duration = Duration::from_millis(150);

/// What the watcher needs to keep a view current.
enum Source {
    Repo {
        root: PathBuf,
        store: Option<GraphStore>,
    },
    Workspace(Box<Workspace>),
}

fn open_repo(root: &Path) -> Result<(View, Source)> {
    let (graph, store) = index::load(root)?;
    let summaries = match &store {
        Some(store) => cached_summaries(&graph, store)?,
        None => Summaries::default(),
    };
    let view = View::of_repo(repo_name(root), root, graph, summaries);
    let root = root.to_path_buf();
    Ok((view, Source::Repo { root, store }))
}

pub async fn run(path: &Path, workspace: Option<&Path>) -> Result<()> {
    let root = repo_root(path)?;
    let started = Instant::now();
    let config = match workspace {
        Some(path) => Some(WorkspaceConfig::load(path)?),
        None => WorkspaceConfig::find(&root)?,
    };
    let (view, source, roots, files) = match config {
        Some(config) => {
            let ws = workspace::open(config)?;
            let roots: Vec<PathBuf> = ws.repos.iter().map(|r| r.root.clone()).collect();
            let files: usize = ws.repos.iter().map(|r| r.graph.files().count()).sum();
            let view = View::of_workspace(&ws);
            (view, Source::Workspace(Box::new(ws)), roots, files)
        }
        None => {
            let (view, source) = open_repo(&root)?;
            let files = view.graph.files().count();
            (view, source, vec![root.clone()], files)
        }
    };
    // The first count loads the tokenizer; do it before the first tool call.
    count_tokens("warm");
    eprintln!(
        "[mcp] {}: {files} files, {} nodes ready in {:.0} ms",
        match &source {
            Source::Repo { root, .. } => root,
            Source::Workspace(ws) => &ws.config.root,
        }
        .display(),
        view.graph.graph().node_count(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    let view = Arc::new(RwLock::new(view));
    let _watcher = watch(view.clone(), source, &roots)?;

    let service = RustiphyMcp::new(view)
        .serve(rmcp::transport::stdio())
        .await
        .context("MCP handshake failed")?;
    service.waiting().await?;
    Ok(())
}

/// Applies file changes to the shared graph. Dropping the result stops watching.
fn watch(
    view: Arc<RwLock<View>>,
    mut source: Source,
    roots: &[PathBuf],
) -> Result<Debouncer<RecommendedWatcher>> {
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
            let paths: Option<BTreeSet<PathBuf>> = match events {
                DebouncedEventBatch::Events(events) => {
                    Some(events.into_iter().map(|e| e.path).collect())
                }
                // The watcher lost events: only a full re-check is safe.
                _ => None,
            };
            let (root, store) = match &mut source {
                Source::Workspace(ws) => {
                    match workspace::apply(ws, paths.as_ref()) {
                        // Built aside: queries keep the previous view until it is ready.
                        Ok(true) => {
                            let next = View::of_workspace(ws);
                            *view.write().unwrap_or_else(|e| e.into_inner()) = next;
                        }
                        Ok(false) => {}
                        Err(e) => eprintln!("[mcp] update failed: {e}"),
                    }
                    continue;
                }
                Source::Repo { root, store } => (root, store.as_ref()),
            };
            let mut guard = view.write().unwrap_or_else(|e| e.into_inner());
            let v = &mut *guard;
            let result = match &paths {
                Some(paths) => {
                    let paths = paths.iter().map(PathBuf::as_path);
                    sync_paths(&mut v.graph, store, root, paths)
                }
                None => reconcile(&mut v.graph, store, root),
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
            if let Some(store) = store.filter(|_| !report.changed.is_empty()) {
                match cached_summaries(&v.graph, store) {
                    Ok(s) => v.summaries = s,
                    Err(e) => eprintln!("[mcp] cannot read summaries: {e}"),
                }
            }
        }
    });
    Ok(debouncer)
}

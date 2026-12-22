//! Keeping an in-memory graph, and optionally its store, in line with the disk.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::error::CoreError;
use crate::graph::{CodeGraph, UpdateStats};
use crate::jsconfig::JsAliases;
use crate::lang::Lang;
use crate::scan::{is_excluded, relative, source_files};
use crate::storage::GraphStore;

/// One file brought up to date.
#[derive(Debug, Clone)]
pub struct FileSync {
    pub rel: String,
    /// False when the file left the graph.
    pub present: bool,
    pub stats: UpdateStats,
    pub took: Duration,
}

impl FileSync {
    /// `updated src/a.rs (+1 ~2 -0 nodes, +3 -1 edges) in 1.4 ms`
    pub fn describe(&self) -> String {
        let st = &self.stats;
        format!(
            "{} {} (+{} ~{} -{} nodes, +{} -{} edges) in {:.1} ms",
            if self.present { "updated" } else { "removed" },
            self.rel,
            st.nodes_added,
            st.nodes_changed,
            st.nodes_removed,
            st.edges_added,
            st.edges_removed,
            self.took.as_secs_f64() * 1000.0
        )
    }
}

/// Outcome of a batch: the files that changed and those that could not be
/// read, which keep their previous state.
#[derive(Debug, Default)]
pub struct SyncReport {
    pub changed: Vec<FileSync>,
    pub errors: Vec<CoreError>,
}

/// Re-checks every file against its stamp or hash, persisting deltas when a
/// store is given. Files the walk no longer lists (deleted, newly ignored)
/// leave the graph.
pub fn reconcile(
    graph: &mut CodeGraph,
    store: Option<&GraphStore>,
    root: &Path,
) -> Result<SyncReport, CoreError> {
    let targets = all_targets(graph, root)?;
    sync_batch(graph, store, root, targets)
}

/// Applies the paths reported by a file watcher as one batch. Each may be a
/// file, a removed file or a whole directory that appeared or disappeared.
pub fn sync_paths<'a>(
    graph: &mut CodeGraph,
    store: Option<&GraphStore>,
    root: &Path,
    paths: impl IntoIterator<Item = &'a Path>,
) -> Result<SyncReport, CoreError> {
    let mut targets = BTreeMap::new();
    // One walk serves every directory of the batch.
    let mut listed: Option<Vec<String>> = None;
    for abs in paths {
        if !abs.starts_with(root) {
            continue;
        }
        let rel = relative(root, abs);
        // Excluded dirs include .rustiphy, so index writes never loop back here.
        if rel.is_empty() || is_excluded(&rel) {
            continue;
        }
        if matches!(rel.rsplit('/').next(), Some(".gitignore" | ".ignore")) {
            // New ignore rules can add or drop any file.
            targets = all_targets(graph, root)?;
            break;
        }
        let prefix = format!("{rel}/");
        if abs.is_dir() {
            // A directory created or moved in brings files that get no event of their own.
            let files = match &mut listed {
                Some(files) => files,
                None => listed.insert(source_files(root)?.0.into_iter().map(|f| f.rel).collect()),
            };
            targets.extend(
                files
                    .iter()
                    .filter(|r| r.starts_with(&prefix))
                    .map(|r| (r.clone(), true)),
            );
        } else if !abs.exists() {
            targets.extend(
                graph
                    .files()
                    .filter(|p| *p == rel || p.starts_with(&prefix))
                    .map(|p| (p.to_owned(), true)),
            );
        } else if Lang::from_path(abs).is_some() {
            targets.insert(rel, true);
        }
    }
    sync_batch(graph, store, root, targets)
}

/// Every file on disk, plus the indexed ones the walk no longer lists (`false`).
fn all_targets(graph: &CodeGraph, root: &Path) -> Result<BTreeMap<String, bool>, CoreError> {
    let mut targets: BTreeMap<String, bool> =
        graph.files().map(|p| (p.to_owned(), false)).collect();
    targets.extend(source_files(root)?.0.into_iter().map(|f| (f.rel, true)));
    Ok(targets)
}

/// Brings each target in line with the disk, dropping those marked `false`.
/// Communities are recomputed and the store written once for the whole batch.
fn sync_batch(
    graph: &mut CodeGraph,
    store: Option<&GraphStore>,
    root: &Path,
    targets: BTreeMap<String, bool>,
) -> Result<SyncReport, CoreError> {
    let mut report = SyncReport::default();
    let mut total = UpdateStats::default();
    let aliases = JsAliases::load(root);
    for (rel, listed) in targets {
        let started = Instant::now();
        let stats = if listed {
            match graph.sync_file_with(root, &rel, Some(&aliases)) {
                Ok(stats) => stats,
                Err(e) => {
                    report.errors.push(e);
                    continue;
                }
            }
        } else {
            graph.drop_file(&rel)
        };
        if stats.is_unchanged() {
            continue;
        }
        total.merge(stats.clone());
        report.changed.push(FileSync {
            present: graph.has_file(&rel),
            rel,
            stats,
            took: started.elapsed(),
        });
    }
    graph.refresh_communities(&mut total);
    // A reader leaves the index to the process that owns it.
    if let Some(store) = store.filter(|s| s.is_writable()) {
        total.delta.files.extend(graph.take_restamped().files);
        store.apply(graph, &total)?;
    }
    Ok(report)
}

//! `rustiphy workspace`: several local repositories queried as one.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::Subcommand;
use rustiphy_compact::SliceQuery;
use rustiphy_compact::dsl::Summaries;
use rustiphy_core::workspace::{FILE_NAME, global_id, is_repo_id};
use rustiphy_core::{CodeGraph, CoreError, GraphStore, Workspace, WorkspaceConfig};
use rustiphy_llm::cached_summaries;

use crate::QueryArgs;
use crate::index::{repo_name, repo_root};

/// Files that mark a folder as a repository when `init` is given none.
const MARKERS: &[&str] = &[
    ".git",
    "Cargo.toml",
    "package.json",
    "pyproject.toml",
    "go.mod",
];

#[derive(Subcommand)]
pub enum Command {
    /// Write `rustiphy-workspace.toml` for the given repositories.
    Init {
        /// Repository folders [default: every repository directly under --path].
        repos: Vec<PathBuf>,
        /// Folder of the workspace file.
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Workspace name [default: the folder's].
        #[arg(long)]
        name: Option<String>,
    },
    /// Refresh every index and the links between repositories.
    Build {
        /// Workspace file or its folder.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Print each link with what proves it.
        #[arg(long)]
        links: bool,
    },
    /// Show repositories, links and problems without building anything.
    Status {
        /// Workspace file or its folder.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Print the compact subgraph around symbols of any repository.
    Query {
        #[command(flatten)]
        query: QueryArgs,
        /// Workspace file or its folder.
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Init { repos, path, name } => init(&path, &repos, name),
        Command::Build { path, links } => build(&path, links),
        Command::Status { path } => status(&path),
        Command::Query { query, path } => {
            let ws = open(WorkspaceConfig::load(&path)?)?;
            let (graph, summaries) = federate(&ws);
            let query = SliceQuery {
                repo: ws.config.name().to_owned(),
                summaries,
                ..query.into()
            };
            crate::print_slice(&graph, &query)
        }
    }
}

/// Opens and refreshes a workspace, reporting what went wrong on stderr.
pub fn open(config: WorkspaceConfig) -> Result<Workspace, CoreError> {
    warn(&config);
    let (ws, report) = Workspace::open(config)?;
    report
        .errors
        .iter()
        .for_each(|e| eprintln!("[workspace] skipped: {e}"));
    Ok(ws)
}

fn warn(config: &WorkspaceConfig) {
    for w in Workspace::branch_warnings(config) {
        eprintln!("[workspace] warning: {w}");
    }
}

/// The joined graph, with the summaries of each repository under global ids.
pub fn federate(ws: &Workspace) -> (CodeGraph, Summaries) {
    let joined = ws.federate();
    let mut all = Summaries::default();
    for (repo, offset) in ws.repos.iter().zip(&joined.community_offsets) {
        let own = match cached_summaries(&repo.graph, &repo.store) {
            Ok(own) => own,
            Err(e) => {
                eprintln!("[workspace] {}: cannot read summaries: {e}", repo.id);
                continue;
            }
        };
        all.nodes
            .extend(own.nodes.into_iter().filter_map(|(id, text)| {
                let ix = repo.graph.index_of(&id)?;
                Some((global_id(&repo.id, &repo.graph.graph()[ix]), text))
            }));
        all.communities.extend(
            own.communities
                .into_iter()
                .map(|(c, text)| (c + offset, text)),
        );
    }
    (joined.graph, all)
}

/// Applies a watcher batch, or re-checks everything. True when the graph moved.
pub fn apply(ws: &mut Workspace, paths: Option<&BTreeSet<PathBuf>>) -> Result<bool, CoreError> {
    let report = match paths {
        Some(paths) => ws.sync(paths.iter().map(PathBuf::as_path))?,
        None => ws.resync()?,
    };
    report
        .errors
        .iter()
        .for_each(|e| eprintln!("[mcp] skipped: {e}"));
    Ok(report.updated)
}

fn build(path: &Path, links: bool) -> Result<()> {
    let started = Instant::now();
    let config = WorkspaceConfig::load(path)?;
    warn(&config);
    let (ws, report) = Workspace::open(config)?;
    report
        .errors
        .iter()
        .for_each(|e| eprintln!("[workspace] skipped: {e}"));
    for (repo, changed) in ws.repos.iter().zip(&report.changed) {
        let owner = if repo.store.is_writable() {
            ""
        } else {
            " | index kept by another process"
        };
        println!(
            "[workspace] {}: {} files, {changed} changed{owner}",
            repo.id,
            repo.graph.files().count()
        );
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for link in ws.links() {
        *counts.entry(link.kind.as_str().to_owned()).or_default() += 1;
        if links {
            println!(
                "{} {} -> {} ({})",
                link.kind.as_str(),
                link.from,
                link.to,
                link.proof
            );
        }
    }
    println!("[workspace] links: {}", list(&counts));
    print_unresolved(ws.unresolved());
    if !ws.is_writable() {
        println!("[workspace] links kept by another rustiphy process");
    }
    println!(
        "[workspace] {} ready in {:.1} ms",
        ws.config.name(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

fn status(path: &Path) -> Result<()> {
    let config = WorkspaceConfig::load(path)?;
    println!("workspace {} ({} repos)", config.name(), config.repo.len());
    for repo in &config.repo {
        let db = GraphStore::default_path(&repo.path);
        // Opening would create the missing file.
        let state = if !db.is_file() {
            "not indexed".to_owned()
        } else {
            match GraphStore::open_or_create(&db).and_then(|s| s.matches_disk(&repo.path)) {
                Ok(Some(true)) => "up to date".to_owned(),
                Ok(Some(false)) => "changed during or since the last build".to_owned(),
                Ok(None) => "needs a rebuild".to_owned(),
                Err(e) => format!("error: {e}"),
            }
        };
        println!("  {} | {} | {state}", repo.id, repo.path.display());
    }
    match Workspace::stored(&config)? {
        Some(stored) => {
            println!("links: {}", list(&stored.links));
            for (reason, n) in &stored.unresolved {
                println!("  not linked: {n} x {reason}");
            }
        }
        None => println!("links: none yet, run `rustiphy workspace build`"),
    }
    for w in Workspace::branch_warnings(&config) {
        println!("warning: {w}");
    }
    Ok(())
}

fn list(counts: &BTreeMap<String, usize>) -> String {
    if counts.is_empty() {
        return "none".to_owned();
    }
    let parts: Vec<String> = counts.iter().map(|(k, n)| format!("{n} {k}")).collect();
    parts.join(", ")
}

fn print_unresolved(reasons: &BTreeMap<String, usize>) {
    for (reason, n) in reasons {
        println!("[workspace] not linked: {n} x {reason}");
    }
}

fn init(path: &Path, repos: &[PathBuf], name: Option<String>) -> Result<()> {
    let root = repo_root(path)?;
    let file = root.join(FILE_NAME);
    anyhow::ensure!(!file.exists(), "{} already exists", file.display());
    let mut found = repos
        .iter()
        .map(|r| repo_root(r))
        .collect::<Result<Vec<_>>>()?;
    if repos.is_empty() {
        for entry in fs::read_dir(&root)? {
            let dir = entry?.path();
            if MARKERS.iter().any(|m| dir.join(m).exists()) {
                found.push(dir);
            }
        }
        found.sort();
    }
    anyhow::ensure!(
        !found.is_empty(),
        "no repository under {}, name them: rustiphy workspace init ../api ../web",
        root.display()
    );
    let mut doc = toml_edit::DocumentMut::new();
    doc["workspace"] = toml_edit::table();
    doc["workspace"]["name"] = toml_edit::value(name.unwrap_or_else(|| repo_name(&root)));
    let mut list = toml_edit::ArrayOfTables::new();
    for dir in &found {
        let id: String = repo_name(dir)
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let id = id.trim_start_matches(['-', '_', '.']).to_owned();
        anyhow::ensure!(
            is_repo_id(&id),
            "cannot derive an id from {}",
            dir.display()
        );
        let mut table = toml_edit::Table::new();
        table["id"] = toml_edit::value(id);
        table["path"] = toml_edit::value(relative_to(&root, dir));
        list.push(table);
    }
    doc["repo"] = toml_edit::Item::ArrayOfTables(list);
    fs::write(&file, doc.to_string())
        .with_context(|| format!("cannot write {}", file.display()))?;
    // Two folders of the same name, or one inside another: say so now.
    if let Err(e) = WorkspaceConfig::load(&file) {
        fs::remove_file(&file)?;
        return Err(e.into());
    }
    println!(
        "[workspace] wrote {} ({} repos)",
        file.display(),
        found.len()
    );
    Ok(())
}

/// `dir` as seen from `root`, with `/` separators; absolute on another drive.
fn relative_to(root: &Path, dir: &Path) -> String {
    let (a, b): (Vec<Component>, Vec<Component>) =
        (root.components().collect(), dir.components().collect());
    let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if shared == 0 {
        return dir.display().to_string();
    }
    let up = std::iter::repeat_n("..".to_owned(), a.len() - shared);
    let down = b[shared..]
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned());
    let parts: Vec<String> = up.chain(down).collect();
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

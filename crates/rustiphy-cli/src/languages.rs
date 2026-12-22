//! `rustiphy languages`: what this binary can index, and how.

use std::path::Path;

use anyhow::Result;
use rustiphy_core::{Engine, LanguageRegistry};

use crate::index::repo_root;

pub fn run(path: &Path) -> Result<()> {
    let registry = LanguageRegistry::load(&repo_root(path)?)?;
    println!("# id | mode | feature | files");
    for l in registry.languages() {
        let mode = match l.engine {
            Some(Engine::TreeSitter) => "tree-sitter",
            Some(Engine::UserConfig) => "custom",
            Some(Engine::Heuristic) => "fallback",
            None => "off",
        };
        let feature = match (l.feature, l.engine) {
            (None, _) => "-".to_owned(),
            (Some(f), Some(Engine::TreeSitter)) => f.to_owned(),
            (Some(f), _) => format!("{f} (off)"),
        };
        println!("{} | {mode} | {feature} | {}", l.id, l.files.join(" "));
    }
    println!("Other text files with recognizable definitions go through the fallback.");
    Ok(())
}

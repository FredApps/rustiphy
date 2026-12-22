use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const OFFLINE: &str = "http://127.0.0.1:1/v1";

fn rustiphy(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustiphy"))
        .args(args)
        .env_remove("RUSTIPHY_LLM_URL")
        .env("RUSTIPHY_NO_AUTO_SETUP", "1")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn write_repo(root: &Path) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub fn parse(x: &str) -> u32 {\n    let n = x.len();\n    check(n as u32)\n}\n\npub fn check(n: u32) -> u32 {\n    n + 1\n}\n",
    )
    .unwrap();
}

#[test]
fn semantic_commands_fall_back_when_llm_is_offline() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_str().unwrap();
    write_repo(dir.path());

    let enrich_without_index = rustiphy(&["enrich", root, "--llm-url", OFFLINE]);
    assert!(!enrich_without_index.status.success());
    assert!(text(&enrich_without_index.stderr).contains("run `rustiphy build` first"));

    let build = rustiphy(&["build", root, "--semantic", "--llm-url", OFFLINE]);
    assert!(build.status.success(), "{}", text(&build.stderr));
    assert!(text(&build.stdout).contains("[build] indexed 1 files"));
    assert!(text(&build.stderr).contains("[semantic] no LLM server at http://127.0.0.1:1/v1"));
    assert!(dir.path().join(".rustiphy/index.redb").is_file());

    let alias = rustiphy(&["index", root]);
    assert!(text(&alias.stdout).contains("index up to date (0 files changed)"));

    let enrich = rustiphy(&["enrich", root, "--llm-url", OFFLINE]);
    assert!(enrich.status.success(), "{}", text(&enrich.stderr));

    let query = rustiphy(&["query", "parse", "--path", root, "--budget", "300"]);
    assert!(query.status.success(), "{}", text(&query.stderr));
    let dsl = text(&query.stdout);
    assert!(dsl.starts_with("# META: repo="), "{dsl}");
    assert!(dsl.contains("\nsrc/lib.rs\n"), "{dsl}");
    assert!(dsl.contains(" 1-4 pub fn parse(x: &str) -> u32\n"), "{dsl}");

    let verbose = rustiphy(&["query", "parse", "--path", root, "--verbose"]);
    let dsl = text(&verbose.stdout);
    assert!(dsl.contains("|fn|"), "{dsl}");
    assert!(!dsl.contains("|sum)"), "no summaries without an LLM");
}

#[test]
fn build_reports_engines_and_languages_lists_them() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.to_str().unwrap();
    write_repo(root);
    fs::write(root.join("tool.nim"), "proc go() =\n  echo 1\n").unwrap();
    fs::write(root.join("prose.zorg"), "only words\n").unwrap();
    let config = "[[language]]\nid = \"acme\"\nextensions = [\"acme\"]\nblocks = \"braces\"\n\n[language.definitions]\nfunction = ['^job (?P<name>\\w+)']\n";
    fs::write(root.join("rustiphy.toml"), config).unwrap();
    fs::write(root.join("a.acme"), "job deploy {\n  ship it\n}\n").unwrap();

    let build = rustiphy(&["build", path]);
    let out = text(&build.stdout);
    assert!(build.status.success(), "{}", text(&build.stderr));
    assert!(
        out.contains("1 user-config, 1 heuristic | skipped: 1 not code"),
        "{out}"
    );

    let list = text(&rustiphy(&["languages", path]).stdout);
    for row in [
        "acme | custom | - | .acme",
        "rust | tree-sitter | - | .rs",
        "nim | fallback | - | .nim",
    ] {
        assert!(list.contains(row), "{row} in {list}");
    }

    let skeleton = rustiphy(&["skeleton", root.join("a.acme").to_str().unwrap()]);
    assert_eq!(
        text(&skeleton.stdout),
        "job deploy { ... }\n",
        "{}",
        text(&skeleton.stderr)
    );

    fs::write(root.join("rustiphy.toml"), config.replace("+)", "+")).unwrap();
    let broken = rustiphy(&["build", path]);
    let err = text(&broken.stderr);
    assert!(!broken.status.success());
    assert!(
        err.contains("rustiphy.toml") && err.contains("acme"),
        "{err}"
    );
    assert!(!err.contains("panicked"), "{err}");
}

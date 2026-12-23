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

#[test]
fn first_launch_names_what_it_changes_and_disconnect_undoes_it() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let run = |args: &[&str], opt_out: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_rustiphy"))
            .args(args)
            .current_dir(h)
            .env("HOME", h)
            .env("USERPROFILE", h)
            .env("RUSTIPHY_NO_AUTO_SETUP", opt_out)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out.stderr));
        (text(&out.stdout), text(&out.stderr))
    };
    let claude = h.join(".claude.json");
    let backup = h.join(".claude.json.rustiphy-bak");
    let original =
        "{\n  \"mcpServers\": {\n    \"other\": {\n      \"command\": \"x\"\n    }\n  }\n}\n";
    fs::write(&claude, original).unwrap();
    let registered = || fs::read_to_string(&claude).unwrap().contains("rustiphy");

    let (_, err) = run(&["languages"], "1");
    assert!(err.is_empty() && !registered(), "{err}");
    assert!(!h.join(".codex").exists());

    let (out, err) = run(&["languages"], "");
    assert!(!out.contains("[setup]"), "stdout can be an MCP channel");
    for part in [
        ".claude.json  updated (backup: ",
        "config.toml  created",
        "rustiphy disconnect",
        "RUSTIPHY_NO_AUTO_SETUP=1",
    ] {
        assert!(err.contains(part), "{part} in {err}");
    }
    assert!(registered());
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);
    let (_, again) = run(&["languages"], "");
    assert!(again.is_empty(), "{again}");

    let (out, _) = run(&["disconnect", "--dry-run"], "");
    assert!(
        out.contains("would remove") && out.contains("nothing was changed"),
        "{out}"
    );
    assert!(registered());

    run(&["disconnect"], "");
    assert_eq!(fs::read_to_string(&claude).unwrap(), original);
    assert!(backup.exists());
    let (_, err) = run(&["languages"], "");
    assert!(err.is_empty() && !registered(), "stays off: {err}");

    run(&["setup"], "");
    assert!(registered());
}

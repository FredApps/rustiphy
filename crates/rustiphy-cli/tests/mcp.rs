use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

use rustiphy_core::{CodeGraph, GraphStore, scan};
use serde_json::{Value, json};

struct Client {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next_id: u64,
}

impl Client {
    fn start(root: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rustiphy"))
            .arg("mcp")
            .arg(root)
            .env("RUSTIPHY_NO_AUTO_SETUP", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let (tx, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
        // Drain logs so the server never blocks on a full stderr pipe.
        thread::spawn(move || {
            let mut sink = String::new();
            let _ = stderr.read_to_string(&mut sink);
        });
        Self {
            child,
            stdin,
            lines,
            next_id: 1,
        }
    }

    fn send(&mut self, message: Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).expect("server answered");
            let msg: Value = serde_json::from_str(&line).expect("stdout carries JSON-RPC only");
            if msg["id"] == json!(id) {
                assert!(msg.get("error").is_none(), "{msg}");
                return msg["result"].clone();
            }
        }
    }

    fn initialize(&mut self) -> Value {
        let init = self.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}),
        );
        self.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        init
    }

    /// Polls until the watcher has indexed the function `name`.
    fn wait_for(&mut self, name: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let (_, found) = self.call("search_symbols", json!({"query": name}));
            if found[0].contains("matches=1") {
                assert!(found[0].contains(&format!("#{name}|fn|")));
                return;
            }
            assert!(
                Instant::now() < deadline,
                "watcher never applied the edit: {found:?}"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> (bool, Vec<String>) {
        let r = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let texts = r["content"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["text"].as_str().unwrap().to_owned())
            .collect();
        (r["isError"].as_bool().unwrap_or(false), texts)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        // Its file locks are gone once it is reaped.
        let _ = self.child.wait();
    }
}

fn tokens_in_meta(dsl: &str) -> (usize, usize) {
    let field = dsl
        .lines()
        .next()
        .unwrap()
        .split(" | ")
        .find_map(|f| f.strip_prefix("tokens="))
        .unwrap();
    let (used, budget) = field.split_once('/').unwrap();
    (used.parse().unwrap(), budget.parse().unwrap())
}

#[test]
fn test_mcp_tools_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub fn parse(x: &str) -> u32 {\n    let n = x.len();\n    check(n as u32)\n}\n\npub fn check(n: u32) -> u32 {\n    n + 1\n}\n\npub struct Parser;\nimpl Parser {\n    pub fn run(&self) -> u32 {\n        parse(\"x\")\n    }\n}\n",
    )
    .unwrap();
    fs::write(root.join("secret.rs"), "fn hidden() {}\n").unwrap();
    fs::write(root.join("src/a.rs"), "pub fn dup() -> u32 {\n    1\n}\n").unwrap();
    fs::write(root.join("src/b.rs"), "pub fn dup() -> u32 {\n    2\n}\n").unwrap();
    let wide_body: String = (0..80).map(|i| format!("    let v{i} = {i};\n")).collect();
    fs::write(
        root.join("src/wide.rs"),
        format!("pub fn wide() -> i32 {{\n{wide_body}    0\n}}\n"),
    )
    .unwrap();
    let mut c = Client::start(root);

    assert_eq!(c.initialize()["serverInfo"]["name"], "rustiphy");

    let tools = c.request("tools/list", json!({}));
    let mut names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "find_callers",
            "get_architecture_map",
            "get_context_slice",
            "get_file_skeleton",
            "get_symbol_source",
            "search_symbols"
        ]
    );
    for t in tools["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
        assert!(!t["description"].as_str().unwrap().is_empty());
    }

    let (err, map) = c.call("get_architecture_map", json!({}));
    assert!(!err && map[0].starts_with("# META: repo="), "{map:?}");
    assert!(map[0].contains("# HUBS (name|kind|comm|loc|sig)"));

    let (_, found) = c.call("search_symbols", json!({"query": "pars"}));
    assert!(
        found[0].contains("src/lib.rs#parse|fn|1-4|pub fn parse(x: &str) -> u32"),
        "{found:?}"
    );
    assert!(found[0].contains("src/lib.rs#Parser|struct|"));

    let (err, slice) = c.call(
        "get_context_slice",
        json!({"symbols": ["parse"], "token_budget": 300}),
    );
    assert!(!err, "{slice:?}");
    let (used, budget) = tokens_in_meta(&slice[0]);
    assert!(used <= budget && budget == 300, "{}", slice[0]);
    assert!(slice[0].contains("Parser::pub fn run(&self) -> u32"));

    let (_, callers) = c.call("find_callers", json!({"symbol": "check"}));
    assert!(
        callers[0].contains("pub fn parse(x: &str) -> u32"),
        "{callers:?}"
    );
    // Walking upstream from check never reaches the struct the file also contains.
    assert!(!callers[0].contains("pub struct Parser"), "{}", callers[0]);

    let (err, skeleton) = c.call(
        "get_file_skeleton",
        json!({"file": "src/lib.rs", "focus_symbols": ["Parser::run"]}),
    );
    assert!(!err, "{skeleton:?}");
    assert!(skeleton[0].contains("pub fn check(n: u32) -> u32 { /* ... */ }"));
    assert!(skeleton[0].contains("parse(\"x\")"), "focused body kept");
    assert!(skeleton[1].starts_with("[skeleton] src/lib.rs: "));

    let (err, src) = c.call("get_symbol_source", json!({"symbol": "parse"}));
    assert!(!err, "{src:?}");
    assert_eq!(
        src[0],
        "pub fn parse(x: &str) -> u32 {\n    let n = x.len();\n    check(n as u32)\n}"
    );
    assert!(
        src[1].starts_with("[source] src/lib.rs:1-4 (fn, 4 lines)"),
        "{src:?}"
    );

    let (err, method) = c.call("get_symbol_source", json!({"symbol": "Parser::run"}));
    assert!(!err, "{method:?}");
    assert!(method[0].contains("parse(\"x\")"), "{method:?}");
    assert!(
        method[1].starts_with("[source] src/lib.rs:12-14 (method, 3 lines)"),
        "{method:?}"
    );

    let (err, ambiguous) = c.call("get_symbol_source", json!({"symbol": "dup"}));
    assert!(err, "{ambiguous:?}");
    assert!(
        ambiguous[0].contains("ambiguous")
            && ambiguous[0].contains("src/a.rs#dup")
            && ambiguous[0].contains("src/b.rs#dup"),
        "{ambiguous:?}"
    );
    let (err, picked) = c.call("get_symbol_source", json!({"symbol": "src/a.rs#dup"}));
    assert!(!err, "{picked:?}");
    assert_eq!(picked[0], "pub fn dup() -> u32 {\n    1\n}");

    let (err, cut) = c.call(
        "get_symbol_source",
        json!({"symbol": "parse", "max_lines": 2}),
    );
    assert!(!err, "{cut:?}");
    assert_eq!(cut[0].lines().count(), 2);
    assert!(cut[1].contains("max_lines"), "{cut:?}");

    let (err, budgeted) = c.call(
        "get_symbol_source",
        json!({"symbol": "wide", "token_budget": 100}),
    );
    assert!(!err, "{budgeted:?}");
    assert!(budgeted[1].contains("token_budget"), "{budgeted:?}");
    assert!(budgeted[0].lines().count() < 82, "{budgeted:?}");

    let (err, missing) = c.call("get_symbol_source", json!({"symbol": "no_such_symbol"}));
    assert!(
        err && missing[0].contains("no symbol matches"),
        "{missing:?}"
    );

    let (_, cut) = c.call(
        "get_file_skeleton",
        json!({"file": "src/lib.rs", "token_budget": 1}),
    );
    // Raised to the smallest budget that can hold an answer.
    assert!(cut[0].contains("pub fn parse"), "{cut:?}");

    let (_, scoped) = c.call(
        "search_symbols",
        json!({"query": "pars", "path": "other/", "lang": "rust"}),
    );
    assert!(scoped[0].contains("matches=0"), "{scoped:?}");
    let (_, py) = c.call("search_symbols", json!({"query": "pars", "lang": "py"}));
    assert!(py[0].contains("matches=0"), "{py:?}");

    let (err, _) = c.call("get_file_skeleton", json!({"file": "../outside.rs"}));
    assert!(err, "paths outside the repository are refused");
    let (err, _) = c.call(
        "get_context_slice",
        json!({"symbols": ["no_such_thing_anywhere"]}),
    );
    assert!(err);

    // Bounds and validation.
    let (_, wide) = c.call(
        "get_context_slice",
        json!({"symbols": ["parse"], "token_budget": 1_000_000, "depth": 1_000_000}),
    );
    assert_eq!(tokens_in_meta(&wide[0]).1, 8000);
    for (tool, arguments, reason) in [
        ("search_symbols", json!({"query": "  "}), "query is empty"),
        (
            "get_context_slice",
            json!({"symbols": []}),
            "at least one symbol",
        ),
        (
            "get_context_slice",
            json!({"symbols": ["parse", ""]}),
            "at least one symbol",
        ),
        (
            "find_callers",
            json!({"symbol": "parse", "budget": 5}),
            "unknown field",
        ),
        (
            "get_symbol_source",
            json!({"symbol": "parse", "budget": 5}),
            "unknown field",
        ),
    ] {
        let (err, texts) = c.call(tool, arguments);
        assert!(err && texts[0].contains(reason), "{tool}: {texts:?}");
    }

    // The resident watcher picks up edits without a restart.
    let mut src = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    src.push_str("\npub fn freshly_added() -> u32 {\n    check(2)\n}\n");
    fs::write(root.join("src/lib.rs"), src).unwrap();
    c.wait_for("freshly_added");
}

fn cli(root: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rustiphy"))
        .args(args)
        .current_dir(root)
        .env("RUSTIPHY_NO_AUTO_SETUP", "1")
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.success(), text(&out.stdout), text(&out.stderr))
}

/// Two servers, builds and queries share one index while files change.
#[test]
fn processes_share_the_index() {
    const EDITS: usize = 12;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for i in 0..30 {
        let src = format!("pub fn f{i}() {{ f{}(); }}\n", (i + 1) % 30);
        fs::write(root.join(format!("m{i}.rs")), src).unwrap();
    }
    assert!(cli(root, &["build", "."]).0);
    let mut writer = Client::start(root);
    writer.initialize();
    let mut reader = Client::start(root);
    reader.initialize();

    thread::scope(|s| {
        s.spawn(|| {
            for n in 0..EDITS {
                let src = format!("pub fn f0() {{ f1(); }}\npub fn edit{n}() {{ f0(); }}\n");
                fs::write(root.join("m0.rs"), src).unwrap();
                thread::sleep(Duration::from_millis(200));
            }
        });
        for args in [["build", "."], ["query", "f5"]] {
            s.spawn(move || {
                for _ in 0..EDITS {
                    let (ok, out, err) = cli(root, &args);
                    assert!(ok && err.is_empty(), "{args:?}: {err}");
                    assert!(args[0] == "build" || out.contains("pub fn f6()"), "{out}");
                }
            });
        }
    });

    let last = format!("edit{}", EDITS - 1);
    for client in [&mut writer, &mut reader] {
        client.wait_for(&last);
    }
    let (_, out, _) = cli(root, &["build", "."]);
    assert!(
        out.contains("0 files ahead"),
        "the writer saved every edit: {out}"
    );
    let (ok, _, err) = cli(root, &["enrich", "."]);
    assert!(!ok && err.contains("stop it first"), "{err}");

    // Killed in the middle of its session, the writer leaves a usable index.
    drop(writer);
    let (ok, out, err) = cli(root, &["build", "."]);
    assert!(ok && err.is_empty(), "{err}");
    assert!(out.contains("0 files changed"), "{out}");
    fs::write(root.join("m1.rs"), "pub fn after_kill() { f0(); }\n").unwrap();
    reader.wait_for("after_kill");
    assert!(cli(root, &["build", "."]).1.contains("1 files changed"));

    let edges = |g: &CodeGraph| {
        let graph = g.graph();
        let mut all: Vec<_> = graph
            .edge_indices()
            .filter_map(|e| {
                let (a, b) = graph.edge_endpoints(e)?;
                Some(g.edge_id((a, b, graph[e])))
            })
            .collect();
        all.sort();
        all
    };
    let stored = GraphStore::open_or_create(&GraphStore::default_path(root))
        .unwrap()
        .load_graph()
        .unwrap()
        .unwrap();
    let cold = CodeGraph::build(&scan(root).unwrap().files);
    assert_eq!(edges(&stored), edges(&cold));
}

/// Text-analyzed and custom languages answer like the others, and follow edits
/// of files and of `rustiphy.toml` while the server runs.
#[test]
fn other_languages_are_served_and_followed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("a.rs"), "pub fn rusty() {}\n").unwrap();
    fs::write(
        root.join("vault.sol"),
        "contract Vault {\n    function deposit(uint a) public {\n        fee(a);\n    }\n\n    function fee(uint a) internal {\n        total += a;\n    }\n}\n",
    )
    .unwrap();
    fs::write(root.join("job.acme"), "job deploy {\n  step\n}\n").unwrap();
    let mut c = Client::start(root);
    c.initialize();

    let (err, src) = c.call("get_symbol_source", json!({"symbol": "Vault.fee"}));
    assert!(!err, "{src:?}");
    assert_eq!(
        src[0],
        "    function fee(uint a) internal {\n        total += a;\n    }"
    );
    assert!(
        src[1].starts_with("[source] vault.sol:6-8 (method, 3 lines)"),
        "{src:?}"
    );
    let (_, callers) = c.call("find_callers", json!({"symbol": "Vault.fee"}));
    assert!(
        callers[0].contains("function deposit(uint a) public"),
        "{callers:?}"
    );
    let (err, skeleton) = c.call(
        "get_file_skeleton",
        json!({"file": "vault.sol", "focus_symbols": ["Vault.fee"]}),
    );
    assert!(!err, "{skeleton:?}");
    assert!(
        skeleton[0].contains("deposit(uint a) public { ... }"),
        "{skeleton:?}"
    );
    assert!(skeleton[0].contains("total += a;"), "{skeleton:?}");
    let (_, scoped) = c.call(
        "search_symbols",
        json!({"query": "fee", "lang": "solidity"}),
    );
    assert!(scoped[0].contains("matches=1 "), "{scoped:?}");

    fs::write(
        root.join("rustiphy.toml"),
        "[[language]]\nid = \"acme\"\nextensions = [\"acme\"]\nblocks = \"braces\"\n\n[language.definitions]\nfunction = ['^job (?P<name>\\w+)']\n",
    )
    .unwrap();
    c.wait_for("deploy");
    let (err, src) = c.call("get_symbol_source", json!({"symbol": "deploy"}));
    assert!(!err, "{src:?}");
    assert_eq!(src[0], "job deploy {\n  step\n}");

    fs::write(root.join("tool.nim"), "proc fresh() =\n  echo 1\n").unwrap();
    c.wait_for("fresh");
}

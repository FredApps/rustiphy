//! AST skeletons: imports, types, signatures and first doc lines, with
//! function bodies stubbed out except for the symbols an agent will edit.

use std::ops::Range;

use rustiphy_core::outline::Outline;
use rustiphy_core::{Lang, LanguageRegistry};
use tree_sitter::Node as Ts;

use crate::error::CompactError;
use crate::tokens::count_tokens;

const BODY_STUB: &str = "{ /* ... */ }";

#[derive(Debug, Clone, PartialEq)]
pub struct SkeletonResult {
    pub code: String,
    pub original_tokens: usize,
    pub skeleton_tokens: usize,
    pub reduction_pct: f64,
}

/// Cuts `code` to whole lines within `budget` tokens. Returns the text and how
/// many lines were dropped; the text is `code` itself when it already fits.
pub fn truncate_to_budget(code: &str, budget: usize) -> (String, usize) {
    if count_tokens(code) <= budget {
        return (code.to_owned(), 0);
    }
    let lines: Vec<&str> = code.lines().collect();
    let (mut fit, mut over) = (0, lines.len());
    // Token count grows with the prefix, so bisect on the number of kept lines.
    while fit + 1 < over {
        let mid = (fit + over) / 2;
        if count_tokens(&lines[..mid].join("\n")) <= budget {
            fit = mid;
        } else {
            over = mid;
        }
    }
    (lines[..fit].join("\n"), lines.len() - fit)
}

/// Skeletonizes `source`. A function whose name is in `focus_symbols` keeps its
/// whole body, untouched. `Foo::bar` and `Foo.bar` match any function named `bar`.
pub fn skeletonize_file(
    source: &str,
    lang: Lang,
    focus_symbols: &[String],
) -> Result<SkeletonResult, CompactError> {
    skeletonize_with(&LanguageRegistry::builtin(), source, lang, focus_symbols)
}

/// [`skeletonize_file`] with the languages of a repository.
pub fn skeletonize_with(
    registry: &LanguageRegistry,
    source: &str,
    lang: Lang,
    focus_symbols: &[String],
) -> Result<SkeletonResult, CompactError> {
    let focus: Vec<(Option<&str>, &str)> = focus_symbols.iter().map(|s| split_focus(s)).collect();
    let (edits, kept) = match registry.outline(lang, source) {
        Some(outline) => outline_edits(&outline, source, &focus),
        None => tree_edits(source, lang, &focus)?,
    };
    Ok(rewrite(source, edits, &kept))
}

type Edits = Vec<(Range<usize>, String)>;

/// Edits for a language described by its outline rather than its syntax tree.
fn outline_edits(
    outline: &Outline,
    src: &str,
    focus: &[(Option<&str>, &str)],
) -> (Edits, Vec<Range<usize>>) {
    let mut edits: Edits = Vec::new();
    let mut kept = Vec::new();
    let mut done = 0;
    for f in &outline.functions {
        if f.range.start < done {
            continue;
        }
        done = f.range.end;
        let owner = f.owner.as_deref().and_then(|o| o.rsplit([':', '.']).next());
        if focus
            .iter()
            .any(|&(o, name)| name == f.name && o.is_none_or(|o| owner == Some(o)))
        {
            kept.push(f.range.clone());
            continue;
        }
        let body = &src[f.body.clone()];
        let stub = if body.starts_with('{') {
            "{ ... }"
        } else if body.starts_with("do") && body.ends_with("end") {
            "do ... end"
        } else {
            "..."
        };
        if stub.len() < body.len() {
            edits.push((f.body.clone(), stub.to_owned()));
        }
    }
    // A run of comment lines counts as one comment.
    let mut last_end = None;
    for doc in &outline.docs {
        let text = src[doc.clone()].trim_end();
        let end = doc.start + text.len();
        let own_line = src[line_start(src, doc.start)..doc.start].trim().is_empty();
        let gap = last_end.map(|e: usize| &src[e.min(doc.start)..doc.start]);
        last_end = (own_line && !text.starts_with("#!")).then_some(end);
        if kept.iter().any(|k| k.contains(&doc.start)) {
            continue;
        }
        let continues =
            own_line && gap.is_some_and(|g| g.trim().is_empty() && g.matches('\n').count() == 1);
        if continues {
            edits.push((whole_line(src, doc.start..end), String::new()));
        } else if text.contains('\n') {
            let short = first_comment_line(text);
            if short.len() < text.len() {
                edits.push((doc.start..end, short));
            }
        }
    }
    (edits, kept)
}

/// `/* first line */` out of a longer block comment.
fn first_comment_line(text: &str) -> String {
    let mut lines = text.lines().map(str::trim);
    let mut first = lines.next().unwrap_or("").to_owned();
    if !first.contains(char::is_alphanumeric) {
        let next = lines.find(|l| l.contains(char::is_alphanumeric));
        first = format!(
            "{first} {}",
            next.unwrap_or("").trim_start_matches(['*', ' '])
        );
    }
    let close = text
        .rfind(|c: char| c.is_alphanumeric() || c.is_whitespace())
        .map_or("", |i| {
            text[i..].trim_start_matches(|c: char| c.is_alphanumeric() || c.is_whitespace())
        });
    if first.ends_with(close) {
        first
    } else {
        format!("{first} {close}")
    }
}

fn tree_edits(
    source: &str,
    lang: Lang,
    focus: &[(Option<&str>, &str)],
) -> Result<(Edits, Vec<Range<usize>>), CompactError> {
    let tree = lang.parse(source).ok_or(CompactError::Parse)?;
    let mut edits: Edits = Vec::new();
    let mut kept: Vec<Range<usize>> = Vec::new();
    let mut doc_row: Option<usize> = None;
    let mut cursor = tree.walk();
    'walk: loop {
        let n = cursor.node();
        let mut descend = true;
        if let Some(body) = n.is_named().then(|| function_body(lang, n)).flatten() {
            descend = false;
            let focused = function_name(n, source).is_some_and(|name| {
                let owner = enclosing_type(n, source);
                focus
                    .iter()
                    .any(|&(o, f)| f == name && o.is_none_or(|o| owner == Some(o)))
            });
            if focused {
                kept.push(n.byte_range());
            } else {
                edits.push((body.byte_range(), stub(lang, n, body, source)));
            }
        } else if n.is_named() {
            if let Some(edit) = doc_edit(lang, n, source, &mut doc_row) {
                edits.push(edit);
            }
        }
        if descend && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }

    Ok((edits, kept))
}

fn rewrite(source: &str, mut edits: Edits, kept: &[Range<usize>]) -> SkeletonResult {
    // Blank-line runs collapse everywhere except inside kept or stubbed bodies.
    let overlaps =
        |r: &Range<usize>, other: &Range<usize>| r.start < other.end && other.start < r.end;
    let blanks: Edits = extra_blank_lines(source)
        .filter(|r| {
            !kept.iter().any(|k| overlaps(r, k)) && !edits.iter().any(|(e, _)| overlaps(r, e))
        })
        .map(|r| (r, String::new()))
        .collect();
    edits.extend(blanks);
    edits.sort_by_key(|(r, _)| r.start);

    let mut code = String::with_capacity(source.len() / 2);
    let mut pos = 0;
    for (range, replacement) in edits {
        if range.start < pos {
            continue;
        }
        code.push_str(&source[pos..range.start]);
        code.push_str(&replacement);
        pos = range.end;
    }
    code.push_str(&source[pos..]);

    let original_tokens = count_tokens(source);
    let skeleton_tokens = count_tokens(&code);
    let reduction_pct = if original_tokens == 0 {
        0.0
    } else {
        (1.0 - skeleton_tokens as f64 / original_tokens as f64) * 100.0
    };
    SkeletonResult {
        code,
        original_tokens,
        skeleton_tokens,
        reduction_pct,
    }
}

/// The block body of a function-like node, if it has one.
fn function_body(lang: Lang, n: Ts) -> Option<Ts> {
    let is_fn = match lang {
        Lang::RUST => n.kind() == "function_item",
        Lang::PYTHON => n.kind() == "function_definition",
        _ => matches!(
            n.kind(),
            "function_declaration"
                | "generator_function_declaration"
                | "method_definition"
                | "function_expression"
                | "generator_function"
                | "arrow_function"
        ),
    };
    let body = n.child_by_field_name("body").filter(|_| is_fn)?;
    matches!(body.kind(), "block" | "statement_block").then_some(body)
}

/// `Foo::bar` / `Foo.bar` -> `(Some("Foo"), "bar")`; `bar` -> `(None, "bar")`.
fn split_focus(s: &str) -> (Option<&str>, &str) {
    let cut = ["::", "."]
        .into_iter()
        .filter_map(|sep| s.rfind(sep).map(|i| (i, sep.len())))
        .max();
    match cut {
        Some((i, len)) => {
            let owner = s[..i].rsplit([':', '.']).next().filter(|o| !o.is_empty());
            (owner, &s[i + len..])
        }
        None => (None, s),
    }
}

/// Name of the nearest enclosing `impl`, `trait` or class.
fn enclosing_type<'s>(n: Ts, src: &'s str) -> Option<&'s str> {
    let mut cur = n.parent();
    while let Some(p) = cur {
        let name = match p.kind() {
            "impl_item" => p.child_by_field_name("type").map(|mut t| {
                // `Foo<T>` -> `Foo`, `a::Foo` -> `Foo`.
                while let Some(inner) = t
                    .child_by_field_name("type")
                    .or_else(|| t.child_by_field_name("name"))
                {
                    t = inner;
                }
                t
            }),
            "trait_item"
            | "class_definition"
            | "class_declaration"
            | "abstract_class_declaration"
            | "class" => p.child_by_field_name("name"),
            _ => None,
        };
        if let Some(name) = name {
            return Some(&src[name.byte_range()]);
        }
        cur = p.parent();
    }
    None
}

fn function_name<'s>(n: Ts, src: &'s str) -> Option<&'s str> {
    n.child_by_field_name("name")
        .or_else(|| {
            n.parent()
                .filter(|p| p.kind() == "variable_declarator")
                .and_then(|p| p.child_by_field_name("name"))
        })
        .map(|name| &src[name.byte_range()])
}

fn stub(lang: Lang, func: Ts, body: Ts, src: &str) -> String {
    if lang != Lang::PYTHON {
        return BODY_STUB.to_owned();
    }
    // `def f(): return 1` keeps everything on one line.
    if body.start_position().row == func.start_position().row {
        return "...".to_owned();
    }
    let indent = &src[line_start(src, body.start_byte())..body.start_byte()];
    match body.named_child(0).and_then(|s| python_docstring(s, src)) {
        Some(doc) => format!("{doc}\n{indent}..."),
        None => "...".to_owned(),
    }
}

/// First-line version of a docstring statement.
fn python_docstring(stmt: Ts, src: &str) -> Option<String> {
    let string = stmt
        .named_child(0)
        .filter(|s| stmt.kind() == "expression_statement" && s.kind() == "string")?;
    Some(first_line_string(&src[string.byte_range()]))
}

fn first_line_string(text: &str) -> String {
    let (prefix, rest) = text.split_at(text.find(['"', '\'']).unwrap_or(0));
    let quote = ["\"\"\"", "'''", "\"", "'"]
        .into_iter()
        .find(|q| rest.starts_with(q))
        .unwrap_or("");
    let inner = rest
        .strip_prefix(quote)
        .and_then(|r| r.strip_suffix(quote))
        .unwrap_or(rest);
    let first = inner
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    format!("{prefix}{quote}{first}{quote}")
}

/// Trims doc comments and docstrings outside function bodies to their first line.
fn doc_edit(
    lang: Lang,
    n: Ts,
    src: &str,
    doc_row: &mut Option<usize>,
) -> Option<(Range<usize>, String)> {
    let text = &src[n.byte_range()];
    match (lang, n.kind()) {
        (Lang::RUST, "line_comment") => {
            let is_doc =
                (text.starts_with("///") && !text.starts_with("////")) || text.starts_with("//!");
            if !is_doc {
                return None;
            }
            let row = n.start_position().row;
            let continues = doc_row.is_some_and(|r| r + 1 == row);
            *doc_row = Some(row);
            continues.then(|| (whole_line(src, n.byte_range()), String::new()))
        }
        (Lang::RUST, "block_comment") | (_, "comment")
            if text.starts_with("/**") && text.contains('\n') =>
        {
            let first = text
                .trim_start_matches("/**")
                .trim_end_matches("*/")
                .lines()
                .map(|l| l.trim().trim_start_matches('*').trim())
                .find(|l| !l.is_empty())
                .unwrap_or("");
            Some((n.byte_range(), format!("/** {first} */")))
        }
        (Lang::PYTHON, "expression_statement") => {
            let parent = n.parent()?;
            let is_doc_slot = n.prev_named_sibling().is_none()
                && (parent.kind() == "module"
                    || parent
                        .parent()
                        .is_some_and(|p| p.kind() == "class_definition"));
            let string = n.named_child(0).filter(|s| s.kind() == "string")?;
            let raw = &src[string.byte_range()];
            (is_doc_slot && raw.contains('\n'))
                .then(|| (string.byte_range(), first_line_string(raw)))
        }
        _ => None,
    }
}

fn line_start(src: &str, at: usize) -> usize {
    src[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The full line(s) of `range`, newline included, when nothing else shares them.
fn whole_line(src: &str, range: Range<usize>) -> Range<usize> {
    let start = line_start(src, range.start);
    let start = if src[start..range.start].trim().is_empty() {
        start
    } else {
        range.start
    };
    let mut end = range.end;
    if !src[..end].ends_with('\n') {
        end += src[end..].find('\n').map_or(src.len() - end, |i| i + 1);
    }
    start..end
}

/// Byte ranges of blank lines that follow another blank line.
fn extra_blank_lines(src: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut pos = 0;
    let mut previous_blank = false;
    src.split_inclusive('\n').filter_map(move |line| {
        let range = pos..pos + line.len();
        pos = range.end;
        let blank = line.trim().is_empty();
        let extra = blank && previous_blank;
        previous_blank = blank;
        extra.then_some(range)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn truncation_keeps_whole_lines_within_budget() {
        let code = (0..200)
            .map(|i| format!("fn f{i}() {{}}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(super::truncate_to_budget(&code, 100_000), (code.clone(), 0));
        let (cut, omitted) = super::truncate_to_budget(&code, 50);
        assert!(count_tokens(&cut) <= 50, "{cut}");
        assert_eq!(cut.lines().count() + omitted, 200);
        assert!(omitted > 0 && cut.starts_with("fn f0() {}\nfn f1()"));
    }

    use super::*;

    const RUST: &str = r#"use std::collections::HashMap;

/// Verifies a token.
/// Second doc line that should go.
/// Third one too.
#[inline]
pub fn verify_token(t: &str) -> Result<Claims, Error> {
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() != 3 {
        return Err(Error::Malformed);
    }
    decode(parts[1])
}


pub struct Claims {
    pub sub: String,
}

impl Claims {
    pub fn is_admin(&self) -> bool {
        self.sub == "admin"
    }

    pub fn expired(&self, now: u64) -> bool {
        let skew = 30;


        now > skew
    }
}

trait Store {
    fn get(&self, k: &str) -> Option<String>;
    fn has(&self, k: &str) -> bool { self.get(k).is_some() }
}
"#;

    #[test]
    fn test_skeletonizer_rust_and_python() {
        let r = skeletonize_file(RUST, Lang::RUST, &["Claims::expired".to_owned()]).unwrap();
        let code = &r.code;
        assert!(code.contains("use std::collections::HashMap;"));
        assert!(code.contains("/// Verifies a token.\n#[inline]\n"));
        assert!(!code.contains("Second doc line"));
        assert!(
            code.contains("pub fn verify_token(t: &str) -> Result<Claims, Error> { /* ... */ }")
        );
        assert!(code.contains("pub struct Claims {\n    pub sub: String,\n}"));
        assert!(code.contains("pub fn is_admin(&self) -> bool { /* ... */ }"));
        assert!(code.contains("fn get(&self, k: &str) -> Option<String>;"));
        assert!(code.contains("fn has(&self, k: &str) -> bool { /* ... */ }"));
        assert!(!code.contains("parts.len()"));
        // The focused body is byte-for-byte intact, blank lines included.
        let focused = "    pub fn expired(&self, now: u64) -> bool {\n        let skew = 30;\n\n\n        now > skew\n    }";
        assert!(code.contains(focused), "{code}");
        assert!(
            !code.contains("}\n\n\npub struct"),
            "blank runs collapse outside bodies"
        );
        assert!(r.skeleton_tokens < r.original_tokens && r.reduction_pct > 0.0);
        let reparsed = Lang::RUST.parse(code).unwrap();
        assert!(!reparsed.root_node().has_error(), "{code}");

        let py = r#"import os
from .db import get


class Repo:
    """Stores things.

    Long description.
    """

    def save(self, item: dict) -> bool:
        """Persist one item.

        Details here.
        """
        path = os.path.join("x", item["id"])
        return write(path)

    def load(self, key):
        data = get(key)
        return data


def helper(x): return x + 1
"#;
        let r = skeletonize_file(py, Lang::PYTHON, &["load".to_owned()]).unwrap();
        let code = &r.code;
        assert!(code.contains("import os\nfrom .db import get\n"));
        assert!(code.contains("class Repo:\n    \"\"\"Stores things.\"\"\"\n"));
        assert!(code.contains(
            "    def save(self, item: dict) -> bool:\n        \"\"\"Persist one item.\"\"\"\n        ...\n"
        ));
        assert!(!code.contains("os.path.join"));
        assert!(
            code.contains(
                "    def load(self, key):\n        data = get(key)\n        return data\n"
            )
        );
        assert!(code.contains("def helper(x): ...\n"));
        let reparsed = Lang::PYTHON.parse(code).unwrap();
        assert!(!reparsed.root_node().has_error(), "{code}");
    }

    #[test]
    fn javascript_bodies_and_jsdoc() {
        let js = "/**\n * Adds.\n * @param a\n */\nexport function add(a, b) { return a + b; }\nclass K { m() { return 1; } }\nconst f = (x) => { return x; };\nconst g = (x) => x * 2;\n";
        let r = skeletonize_file(js, Lang::TYPESCRIPT, &["f".to_owned()]).unwrap();
        assert_eq!(
            r.code,
            "/** Adds. */\nexport function add(a, b) { /* ... */ }\nclass K { m() { /* ... */ } }\nconst f = (x) => { return x; };\nconst g = (x) => x * 2;\n"
        );
    }

    #[test]
    fn test_skeleton_scoped_focus_and_dsl_owner_sig() {
        let src = "struct Foo;\nimpl Foo {\n    fn bar(&self) -> u8 { 1 }\n}\nstruct Other;\nimpl<T> Other {\n    fn bar(&self) -> u8 { 2 }\n}\nfn bar() -> u8 { 3 }\n";
        let scoped = skeletonize_file(src, Lang::RUST, &["Foo::bar".to_owned()])
            .unwrap()
            .code;
        assert!(scoped.contains("fn bar(&self) -> u8 { 1 }"), "{scoped}");
        assert!(
            !scoped.contains("{ 2 }") && !scoped.contains("{ 3 }"),
            "{scoped}"
        );
        let any = skeletonize_file(src, Lang::RUST, &["bar".to_owned()])
            .unwrap()
            .code;
        assert!(any.contains("{ 1 }") && any.contains("{ 2 }") && any.contains("{ 3 }"));

        let py = "class Foo:\n    def bar(self):\n        return 1\n\nclass Other:\n    def bar(self):\n        return 2\n";
        let scoped = skeletonize_file(py, Lang::PYTHON, &["Foo.bar".to_owned()])
            .unwrap()
            .code;
        assert!(
            scoped.contains("return 1") && !scoped.contains("return 2"),
            "{scoped}"
        );

        let g = rustiphy_core::CodeGraph::build(&[
            rustiphy_core::extract("a.rs", Lang::RUST, src).unwrap()
        ]);
        let sigs: Vec<String> = g
            .nodes_by_id()
            .map(|i| crate::dsl::signature(&g.graph()[i]))
            .collect();
        assert!(
            sigs.contains(&"Foo::fn bar(&self) -> u8".to_owned()),
            "{sigs:?}"
        );
        assert!(sigs.contains(&"Other::fn bar(&self) -> u8".to_owned()));
        assert!(sigs.contains(&"fn bar() -> u8".to_owned()));
        let pg =
            rustiphy_core::CodeGraph::build(&[
                rustiphy_core::extract("a.py", Lang::PYTHON, py).unwrap()
            ]);
        assert!(
            pg.nodes_by_id()
                .any(|i| crate::dsl::signature(&pg.graph()[i]) == "Foo.def bar(self)")
        );
    }

    #[test]
    fn outlined_languages_keep_signatures_and_focused_bodies() {
        let lang = |ext: &str| Lang::from_path(std::path::Path::new(&format!("a.{ext}"))).unwrap();
        let sol = "/**\n * Vault doc.\n * More.\n */\ncontract Vault {\n    // One.\n    // Two.\n    function add(uint x) public {\n        // inside\n        b(x);\n    }\n\n    function b(uint x) internal {\n        total += x;\n    }\n}\n";
        let r = skeletonize_file(sol, lang("sol"), &["Vault.b".to_owned()]).unwrap();
        assert_eq!(
            r.code,
            "/** Vault doc. */\ncontract Vault {\n    // One.\n    function add(uint x) public { ... }\n\n    function b(uint x) internal {\n        total += x;\n    }\n}\n"
        );
        assert!(r.reduction_pct > 0.0);

        let lua = "-- Doc.\n-- More.\nlocal function f(a)\n  local b = a + 1\n  return b\nend\n";
        let r = skeletonize_file(lua, lang("lua"), &[]).unwrap();
        assert_eq!(r.code, "-- Doc.\nlocal function f(a)\n  ...\nend\n");
    }
}

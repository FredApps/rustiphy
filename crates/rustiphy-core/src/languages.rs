//! The table of built-in languages. Adding one is adding a row: names and
//! extensions, then a grammar with its query, a text profile, or both. The
//! profile takes over when the Cargo feature of the grammar is off.

#![cfg_attr(
    not(feature = "lang-all"),
    allow(dead_code, unused_imports, unused_macros)
)]

use std::sync::OnceLock;

use crate::grammar::{Bare, Compiled, ImportStyle, QUERY, QuerySpec};
use crate::heuristic::{BlockSpec, Profile, Shared};
use crate::model::NodeKind::{
    Class, Const, Enum, Function, Interface, Macro, Module, Struct, Trait, Type,
};

pub(crate) struct LanguageSpec {
    pub(crate) id: &'static str,
    pub(crate) extensions: &'static [&'static str],
    /// Exact names; a trailing `*` matches any end.
    pub(crate) filenames: &'static [&'static str],
    pub(crate) shebangs: &'static [&'static str],
    pub(crate) feature: Option<&'static str>,
    pub(crate) grammar: Option<Grammar>,
    pub(crate) profile: Option<&'static Profile>,
}

impl LanguageSpec {
    /// False for a data format whose feature is off.
    pub(crate) fn is_indexed(&self) -> bool {
        self.grammar.is_some() || self.profile.is_some()
    }
}

pub(crate) struct Grammar {
    pub(crate) language: fn() -> tree_sitter::Language,
    pub(crate) extractor: Extractor,
    /// Behind a reference: a constant table cannot hold a cell itself.
    compiled: Option<&'static OnceLock<Compiled>>,
}

impl Grammar {
    /// The query, compiled the first time a file needs it.
    pub(crate) fn compiled(&self, q: &QuerySpec) -> &Compiled {
        let cell = self.compiled.expect("grammars with a query have a cell");
        cell.get_or_init(|| {
            Compiled::new((self.language)(), q.query).expect("built-in queries match their grammar")
        })
    }
}

pub(crate) enum Extractor {
    /// Hand-written, in `extract.rs`.
    Dedicated,
    Query(QuerySpec),
}

const fn core(language: fn() -> tree_sitter::Language) -> Option<Grammar> {
    Some(Grammar {
        language,
        extractor: Extractor::Dedicated,
        compiled: None,
    })
}

/// `Some` grammar when the feature is on, `None` otherwise.
macro_rules! grammar {
    ($feature:literal, $language:expr, $query:expr) => {{
        #[cfg(feature = $feature)]
        {
            static COMPILED: OnceLock<Compiled> = OnceLock::new();
            Some(Grammar {
                language: || $language.into(),
                extractor: Extractor::Query($query),
                compiled: Some(&COMPILED),
            })
        }
        #[cfg(not(feature = $feature))]
        {
            None
        }
    }};
}

macro_rules! query {
    ($file:literal $(, $field:ident: $value:expr)* $(,)?) => {
        QuerySpec {
            query: include_str!(concat!("../queries/", $file, ".scm")),
            $($field: $value,)*
            ..QUERY
        }
    };
}

/// A row without a grammar.
macro_rules! text {
    ($id:literal, $ext:expr, $names:expr, $shebangs:expr, $profile:expr) => {
        LanguageSpec {
            id: $id,
            extensions: &$ext,
            filenames: &$names,
            shebangs: &$shebangs,
            feature: None,
            grammar: None,
            profile: Some($profile),
        }
    };
}

const C_BUILTINS: &[&str] = &[
    "static_cast",
    "dynamic_cast",
    "reinterpret_cast",
    "const_cast",
    "sizeof",
    "defined",
    "assert",
    "printf",
    "fprintf",
    "snprintf",
    "malloc",
    "calloc",
    "realloc",
    "free",
    "memcpy",
    "memset",
    "memmove",
    "memcmp",
    "strlen",
    "strcmp",
    "strncmp",
    "strcpy",
    "exit",
    "abort",
];

const C_COMMENTS: &[(&str, &str)] = &[("/*", "*/")];

/// Curly-brace languages with C comments.
const BRACES: Profile = Profile {
    line_comments: &["//"],
    block_comments: C_COMMENTS,
    strings: &["\"", "'"],
    blocks: BlockSpec::Braces,
    shared: &[Shared::Keywords, Shared::Constants],
    rules: &[],
    imports: &[],
};

/// Curly braces, plus functions written `type name(args) {`.
const C_LIKE: Profile = Profile {
    shared: &[Shared::Keywords, Shared::CFunctions],
    rules: &[
        (Macro, r"^[ \t]*#[ \t]*define[ \t]+(?P<name>\w+)\("),
        (Const, r"^[ \t]*#[ \t]*define[ \t]+(?P<name>\w+)[ \t]+\S"),
    ],
    imports: &[r#"^[ \t]*#[ \t]*(?:include|import)[ \t]+"(?P<path>[^"\n]+)""#],
    ..BRACES
};

/// Curly braces, methods introduced by modifiers.
const CLASSES: Profile = Profile {
    shared: &[Shared::Keywords, Shared::Constants, Shared::Modified],
    ..BRACES
};

/// `#` comments and blocks closed by `end`.
const END: Profile = Profile {
    line_comments: &["#"],
    block_comments: &[],
    strings: &["\"\"\"", "\"", "'"],
    blocks: BlockSpec::End("end"),
    shared: &[Shared::Keywords],
    rules: &[],
    imports: &[],
};

/// `#` comments and indented blocks.
const INDENT: Profile = Profile {
    blocks: BlockSpec::Indent,
    ..END
};

/// Lisps: `;` comments, every form in parentheses.
const LISP: Profile = Profile {
    line_comments: &[";"],
    block_comments: &[("#|", "|#")],
    strings: &["\""],
    blocks: BlockSpec::Parens,
    shared: &[],
    rules: &[
        (
            Function,
            r"^\((?:defn-?|defun|defmethod|defmulti|defgeneric|cl-defun|define-public|define)[ \t]+(?:\^\S+[ \t]+)*\(?(?P<name>[^\s()\[\]]+)",
        ),
        (
            Macro,
            r"^\((?:defmacro|cl-defmacro|define-syntax|define-syntax-rule)[ \t]+\(?(?P<name>[^\s()\[\]]+)",
        ),
        (
            Struct,
            r"^\((?:defrecord|deftype|defstruct|cl-defstruct|struct|define-record-type)[ \t]+\(?(?P<name>[^\s()\[\]]+)",
        ),
        (
            Interface,
            r"^\((?:defprotocol|definterface|defclass)[ \t]+(?P<name>[^\s()\[\]]+)",
        ),
        (
            Const,
            r"^\((?:def|defonce|defvar|defconst|defparameter|defconstant|defcustom)[ \t]+(?:\^\S+[ \t]+)*(?P<name>[^\s()\[\]]+)",
        ),
        (
            Module,
            r"^\((?:ns|defpackage|in-package|module)[ \t]+[:#']*(?P<name>[^\s()\[\]]+)",
        ),
    ],
    imports: &[r#"^[ \t]*\((?:load|include|require)[ \t]+"(?P<path>[^"\n]+)""#],
};

/// A language nobody described: only shapes that read as code count.
pub(crate) const UNKNOWN: Profile = Profile {
    line_comments: &["//", "#", "--", ";", "%"],
    block_comments: C_COMMENTS,
    strings: &["\""],
    blocks: BlockSpec::Guess,
    shared: &[Shared::Keywords, Shared::Constants, Shared::CFunctions],
    rules: &[],
    imports: &[
        r#"^[ \t]*(?:import|include|require|use|load|source)[ \t(]+["'](?P<path>[^"'\n]+\.\w+)["']"#,
    ],
};

pub(crate) static LANGUAGES: &[LanguageSpec] = &[
    // Dedicated extractors.
    LanguageSpec {
        id: "rust",
        extensions: &["rs"],
        filenames: &[],
        shebangs: &["rust-script"],
        feature: None,
        grammar: core(|| tree_sitter_rust::LANGUAGE.into()),
        profile: None,
    },
    LanguageSpec {
        id: "python",
        extensions: &["py", "pyi"],
        filenames: &["SConstruct", "SConscript", "wscript"],
        shebangs: &["python", "pypy"],
        feature: None,
        grammar: core(|| tree_sitter_python::LANGUAGE.into()),
        profile: None,
    },
    LanguageSpec {
        id: "javascript",
        extensions: &["js", "jsx", "mjs", "cjs"],
        filenames: &["Jakefile"],
        shebangs: &["node", "nodejs"],
        feature: None,
        grammar: core(|| tree_sitter_javascript::LANGUAGE.into()),
        profile: None,
    },
    LanguageSpec {
        id: "typescript",
        extensions: &["ts", "mts", "cts"],
        filenames: &[],
        shebangs: &["deno", "bun", "ts-node", "tsx"],
        feature: None,
        grammar: core(|| tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        profile: None,
    },
    LanguageSpec {
        id: "tsx",
        extensions: &["tsx"],
        filenames: &[],
        shebangs: &[],
        feature: None,
        grammar: core(|| tree_sitter_typescript::LANGUAGE_TSX.into()),
        profile: None,
    },
    // Systems.
    LanguageSpec {
        id: "c",
        extensions: &["c", "h"],
        filenames: &[],
        shebangs: &["tcc"],
        feature: Some("lang-systems"),
        grammar: grammar!(
            "lang-systems",
            tree_sitter_c::LANGUAGE,
            query!("c", sep: "::", bare: Bare::Global, builtins: C_BUILTINS)
        ),
        profile: Some(&C_LIKE),
    },
    LanguageSpec {
        id: "cpp",
        extensions: &[
            "cpp", "cc", "cxx", "hpp", "hh", "hxx", "h", "ipp", "tpp", "inl", "ino", "cppm", "ixx",
        ],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-systems"),
        grammar: grammar!(
            "lang-systems",
            tree_sitter_cpp::LANGUAGE,
            query!("cpp", sep: "::", bare: Bare::Global, implicit_self: true, builtins: C_BUILTINS)
        ),
        profile: Some(&C_LIKE),
    },
    LanguageSpec {
        id: "go",
        extensions: &["go"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-systems"),
        grammar: grammar!(
            "lang-systems",
            tree_sitter_go::LANGUAGE,
            query!(
                "go",
                bare: Bare::Directory,
                imports: ImportStyle::Go,
                builtins: &[
                    "append", "cap", "clear", "close", "complex", "copy", "delete", "imag", "len",
                    "make", "max", "min", "new", "panic", "print", "println", "real", "recover",
                    "string", "int", "int64", "uint64", "byte", "float64", "error", "any",
                ],
            )
        ),
        profile: Some(&Profile {
            rules: &[
                (Function, r"^func[ \t]+(?:\([^)\n]*\)[ \t]*)?(?P<name>\w+)"),
                (Struct, r"^type[ \t]+(?P<name>\w+)[ \t]+struct\b"),
                (Interface, r"^type[ \t]+(?P<name>\w+)[ \t]+interface\b"),
            ],
            strings: &["\"", "`", "'"],
            shared: &[],
            ..BRACES
        }),
    },
    LanguageSpec {
        id: "zig",
        extensions: &["zig"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-systems"),
        grammar: grammar!(
            "lang-systems",
            tree_sitter_zig::LANGUAGE,
            query!("zig", type_receivers: true)
        ),
        profile: Some(&Profile {
            block_comments: &[],
            rules: &[
                (
                    Struct,
                    r"^[ \t]*(?:pub[ \t]+)?const[ \t]+(?P<name>\w+)[ \t]*=[ \t]*(?:packed[ \t]+|extern[ \t]+)?(?:struct|union)\b",
                ),
                (
                    Enum,
                    r"^[ \t]*(?:pub[ \t]+)?const[ \t]+(?P<name>\w+)[ \t]*=[ \t]*enum\b",
                ),
            ],
            shared: &[Shared::Keywords],
            ..BRACES
        }),
    },
    // JVM and .NET.
    LanguageSpec {
        id: "java",
        extensions: &["java"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-jvm-dotnet"),
        grammar: grammar!(
            "lang-jvm-dotnet",
            tree_sitter_java::LANGUAGE,
            query!("java", implicit_self: true, type_receivers: true, imports: ImportStyle::Package)
        ),
        profile: Some(&CLASSES),
    },
    LanguageSpec {
        id: "kotlin",
        extensions: &["kt", "kts"],
        filenames: &[],
        shebangs: &["kotlin"],
        feature: Some("lang-jvm-dotnet"),
        grammar: grammar!(
            "lang-jvm-dotnet",
            tree_sitter_kotlin_ng::LANGUAGE,
            query!(
                "kotlin",
                bare: Bare::Directory,
                implicit_self: true,
                type_receivers: true,
                imports: ImportStyle::Package,
                builtins: &[
                    "println", "print", "listOf", "mapOf", "setOf", "mutableListOf", "mutableMapOf",
                    "require", "check", "error", "run", "let", "apply", "also", "with", "lazy",
                    "TODO", "arrayOf", "emptyList", "repeat",
                ],
            )
        ),
        profile: Some(&CLASSES),
    },
    LanguageSpec {
        id: "csharp",
        extensions: &["cs", "csx"],
        filenames: &[],
        shebangs: &["dotnet-script"],
        feature: Some("lang-jvm-dotnet"),
        grammar: grammar!(
            "lang-jvm-dotnet",
            tree_sitter_c_sharp::LANGUAGE,
            query!("csharp", implicit_self: true, type_receivers: true, imports: ImportStyle::Module)
        ),
        profile: Some(&CLASSES),
    },
    // Large grammars, opt-in.
    LanguageSpec {
        id: "scala",
        extensions: &["scala", "sc", "sbt"],
        filenames: &[],
        shebangs: &["scala"],
        feature: Some("lang-large"),
        grammar: grammar!(
            "lang-large",
            tree_sitter_scala::LANGUAGE,
            query!(
                "scala",
                bare: Bare::Directory,
                implicit_self: true,
                type_receivers: true,
                imports: ImportStyle::Package,
                builtins: &["println", "print", "require", "assert", "assume"],
            )
        ),
        profile: Some(&Profile {
            blocks: BlockSpec::Guess,
            ..CLASSES
        }),
    },
    LanguageSpec {
        id: "swift",
        extensions: &["swift"],
        filenames: &[],
        shebangs: &["swift"],
        feature: Some("lang-large"),
        grammar: grammar!(
            "lang-large",
            tree_sitter_swift::LANGUAGE,
            query!(
                "swift",
                bare: Bare::Global,
                implicit_self: true,
                type_receivers: true,
                builtins: &[
                    "print", "min", "max", "abs", "fatalError", "precondition", "assert", "zip",
                    "stride", "type", "debugPrint",
                ],
            )
        ),
        profile: Some(&CLASSES),
    },
    LanguageSpec {
        id: "sql",
        extensions: &["sql", "ddl", "pgsql"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-large"),
        grammar: grammar!("lang-large", tree_sitter_sequel::LANGUAGE, query!("sql")),
        profile: Some(&Profile {
            line_comments: &["--"],
            block_comments: C_COMMENTS,
            strings: &["'"],
            blocks: BlockSpec::Until(';'),
            shared: &[],
            rules: &[
                (
                    Struct,
                    r#"^[ \t]*(?i:create)[ \t]+(?i:or[ \t]+replace[ \t]+|temp(?:orary)?[ \t]+|unlogged[ \t]+|materialized[ \t]+)*(?i:table|view)[ \t]+(?i:if[ \t]+not[ \t]+exists[ \t]+)?(?P<name>[\w."`\[\]]+)"#,
                ),
                (
                    Function,
                    r#"^[ \t]*(?i:create)[ \t]+(?i:or[ \t]+replace[ \t]+)?(?i:function|procedure|trigger)[ \t]+(?i:if[ \t]+not[ \t]+exists[ \t]+)?(?P<name>[\w."`\[\]]+)"#,
                ),
                (
                    Const,
                    r#"^[ \t]*(?i:create)[ \t]+(?i:unique[ \t]+)?(?i:index)[ \t]+(?i:concurrently[ \t]+)?(?i:if[ \t]+not[ \t]+exists[ \t]+)?(?P<name>[\w."`\[\]]+)"#,
                ),
                (
                    Type,
                    r#"^[ \t]*(?i:create)[ \t]+(?i:type|domain)[ \t]+(?P<name>[\w."`\[\]]+)"#,
                ),
            ],
            imports: &[],
        }),
    },
    // Scripting and mobile.
    LanguageSpec {
        id: "php",
        extensions: &["php", "phtml", "php5", "php7", "php8"],
        filenames: &["artisan"],
        shebangs: &["php"],
        feature: Some("lang-scripting"),
        grammar: grammar!(
            "lang-scripting",
            tree_sitter_php::LANGUAGE_PHP,
            query!(
                "php",
                sep: "::",
                bare: Bare::Global,
                imports: ImportStyle::Package,
                mapped_packages: true,
                builtins: &[
                    "strlen", "count", "isset", "empty", "array_map", "array_filter", "array_keys",
                    "array_merge", "in_array", "implode", "explode", "sprintf", "printf", "trim",
                    "json_encode", "json_decode", "is_array", "is_string", "is_null", "str_replace",
                    "substr", "time", "date", "max", "min", "define", "defined", "sort", "current",
                    "next", "reset", "key", "end", "each", "compact", "extract", "header", "copy",
                ],
            )
        ),
        profile: Some(&Profile {
            line_comments: &["//", "#"],
            ..CLASSES
        }),
    },
    LanguageSpec {
        id: "ruby",
        extensions: &["rb", "rake", "gemspec", "ru", "podspec"],
        filenames: &[
            "Rakefile",
            "Gemfile",
            "Vagrantfile",
            "Podfile",
            "Fastfile",
            "Guardfile",
            "Brewfile",
            "Capfile",
        ],
        shebangs: &["ruby", "jruby"],
        feature: Some("lang-scripting"),
        grammar: grammar!(
            "lang-scripting",
            tree_sitter_ruby::LANGUAGE,
            query!("ruby", sep: "::", implicit_self: true, type_receivers: true, imports: ImportStyle::Ruby)
        ),
        profile: Some(&Profile {
            imports: &[r#"^[ \t]*require_relative[ \t]+["'](?P<path>[^"'\n]+)["']"#],
            ..END
        }),
    },
    LanguageSpec {
        id: "bash",
        extensions: &["sh", "bash", "zsh", "ksh", "bats"],
        filenames: &["PKGBUILD", "APKBUILD"],
        shebangs: &["bash", "sh", "zsh", "ksh", "dash", "ash", "bats"],
        feature: Some("lang-scripting"),
        grammar: grammar!(
            "lang-scripting",
            tree_sitter_bash::LANGUAGE,
            query!(
                "bash",
                bare: Bare::Imported,
                builtins: &[
                    ".", "[", "alias", "awk", "basename", "break", "cat", "cd", "chmod", "command",
                    "continue", "cp", "curl", "cut", "date", "dirname", "docker", "echo", "eval",
                    "exec", "exit", "export", "false", "find", "getopts", "git", "grep", "head",
                    "kill", "ls", "mkdir", "mv", "popd", "printf", "pushd", "pwd", "read",
                    "return", "rm", "sed", "set", "shift", "sleep", "sort", "source", "sudo",
                    "tail", "tar", "tee", "test", "touch", "tr", "trap", "true", "umask", "uname",
                    "unset", "wait", "wc", "wget", "which", "xargs",
                ],
            )
        ),
        profile: Some(&Profile {
            line_comments: &["#"],
            block_comments: &[],
            shared: &[],
            rules: &[(
                Function,
                r"^[ \t]*(?:function[ \t]+)?(?P<name>[\w:.-]+)[ \t]*\(\)",
            )],
            imports: &[r#"^[ \t]*(?:source|\.)[ \t]+(?P<path>[\w./-]+)"#],
            ..BRACES
        }),
    },
    LanguageSpec {
        id: "lua",
        extensions: &["lua", "rockspec"],
        filenames: &[],
        shebangs: &["lua", "luajit"],
        feature: Some("lang-scripting"),
        grammar: grammar!(
            "lang-scripting",
            tree_sitter_lua::LANGUAGE,
            query!("lua", imports: ImportStyle::DottedFile)
        ),
        profile: Some(&LUA),
    },
    LanguageSpec {
        id: "dart",
        extensions: &["dart"],
        filenames: &[],
        shebangs: &["dart"],
        feature: Some("lang-scripting"),
        grammar: grammar!(
            "lang-scripting",
            tree_sitter_dart::LANGUAGE,
            query!(
                "dart",
                bare: Bare::Imported,
                implicit_self: true,
                type_receivers: true,
                imports: ImportStyle::Dart,
                builtins: &["print", "identical", "min", "max"],
            )
        ),
        profile: Some(&Profile {
            shared: &[
                Shared::Keywords,
                Shared::Constants,
                Shared::CFunctions,
                Shared::Modified,
            ],
            ..BRACES
        }),
    },
    LanguageSpec {
        id: "elixir",
        extensions: &["ex", "exs"],
        filenames: &[],
        shebangs: &["elixir"],
        feature: Some("lang-scripting"),
        grammar: grammar!(
            "lang-scripting",
            tree_sitter_elixir::LANGUAGE,
            query!("elixir", imports: ImportStyle::Module, clauses: true)
        ),
        profile: Some(&Profile {
            rules: &[
                (
                    Module,
                    r"^[ \t]*(?:defmodule|defprotocol)[ \t]+(?P<name>[\w.]+)",
                ),
                (Macro, r"^[ \t]*defmacrop?[ \t]+(?P<name>\w+[?!]?)"),
                (
                    Function,
                    r"^[ \t]*(?:defp?|defguardp?|defdelegate)[ \t]+(?P<name>\w+[?!]?)",
                ),
            ],
            shared: &[],
            ..END
        }),
    },
    // Web.
    LanguageSpec {
        id: "html",
        extensions: &["html", "htm", "xhtml"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-web"),
        grammar: grammar!("lang-web", tree_sitter_html::LANGUAGE, query!("html")),
        profile: Some(&MARKUP),
    },
    LanguageSpec {
        id: "css",
        extensions: &["css", "pcss"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-web"),
        grammar: grammar!("lang-web", tree_sitter_css::LANGUAGE, query!("css")),
        profile: Some(&STYLES),
    },
    LanguageSpec {
        id: "graphql",
        extensions: &["graphql", "gql", "graphqls"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-web"),
        grammar: grammar!("lang-web", tree_sitter_graphql::LANGUAGE, query!("graphql")),
        profile: Some(&Profile {
            line_comments: &["#"],
            block_comments: &[],
            shared: &[],
            rules: &[
                (
                    Struct,
                    r"^(?:extend[ \t]+)?(?:type|input)[ \t]+(?P<name>\w+)",
                ),
                (Interface, r"^interface[ \t]+(?P<name>\w+)"),
                (Enum, r"^enum[ \t]+(?P<name>\w+)"),
                (Type, r"^(?:union|scalar)[ \t]+(?P<name>\w+)"),
                (
                    Function,
                    r"^(?:query|mutation|subscription|fragment)[ \t]+(?P<name>\w+)",
                ),
            ],
            ..BRACES
        }),
    },
    // Infrastructure and schemas.
    LanguageSpec {
        id: "proto",
        extensions: &["proto"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-infra"),
        grammar: grammar!("lang-infra", tree_sitter_proto::LANGUAGE, query!("proto")),
        profile: Some(&IDL),
    },
    LanguageSpec {
        id: "hcl",
        extensions: &["tf", "hcl", "tfvars", "nomad"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-infra"),
        grammar: grammar!("lang-infra", tree_sitter_hcl::LANGUAGE, query!("hcl")),
        profile: Some(&Profile {
            line_comments: &["#", "//"],
            shared: &[],
            rules: &[
                (
                    Struct,
                    r#"^(?:resource|data)[ \t]+"[\w-]+"[ \t]+"(?P<name>[\w-]+)""#,
                ),
                (Module, r#"^module[ \t]+"(?P<name>[\w-]+)""#),
                (
                    Const,
                    r#"^(?:variable|output|provider)[ \t]+"(?P<name>[\w-]+)""#,
                ),
            ],
            ..BRACES
        }),
    },
    LanguageSpec {
        id: "dockerfile",
        extensions: &["dockerfile", "containerfile"],
        filenames: &[
            "Dockerfile",
            "Dockerfile.*",
            "Containerfile",
            "Containerfile.*",
        ],
        shebangs: &[],
        feature: Some("lang-infra"),
        grammar: grammar!(
            "lang-infra",
            tree_sitter_containerfile::LANGUAGE,
            query!("dockerfile", sections: true)
        ),
        profile: Some(&Profile {
            line_comments: &["#"],
            block_comments: &[],
            strings: &["\""],
            blocks: BlockSpec::Next,
            shared: &[],
            rules: &[(
                Module,
                r"^[ \t]*(?i:from)[ \t]+.*[ \t](?i:as)[ \t]+(?P<name>[\w.-]+)",
            )],
            imports: &[],
        }),
    },
    // Data formats: noise in a code graph unless asked for.
    LanguageSpec {
        id: "json",
        extensions: &["json", "jsonc", "json5"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-config"),
        grammar: grammar!("lang-config", tree_sitter_json::LANGUAGE, query!("json")),
        profile: None,
    },
    LanguageSpec {
        id: "yaml",
        extensions: &["yaml", "yml"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-config"),
        grammar: grammar!("lang-config", tree_sitter_yaml::LANGUAGE, query!("yaml")),
        profile: None,
    },
    LanguageSpec {
        id: "toml",
        extensions: &["toml"],
        filenames: &[],
        shebangs: &[],
        feature: Some("lang-config"),
        grammar: grammar!("lang-config", tree_sitter_toml_ng::LANGUAGE, query!("toml")),
        profile: None,
    },
    // Text analysis only.
    text!(
        "luau",
        ["luau"],
        [],
        ["luau", "lune"],
        &Profile {
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?:local[ \t]+)?function[ \t]+(?P<name>[\w.:]+)"
                ),
                (
                    Function,
                    r"^[ \t]*(?:local[ \t]+)?(?P<name>[\w.]+)[ \t]*=[ \t]*function\b"
                ),
                (Type, r"^[ \t]*(?:export[ \t]+)?type[ \t]+(?P<name>\w+)"),
                (
                    Const,
                    r"^local[ \t]+(?P<name>[A-Z][A-Z0-9_]+)[ \t]*(?::[^=\n]+)?="
                ),
            ],
            imports: &[
                r#"\brequire[ \t]*\([ \t]*["'](?P<path>[^"'\n]+)["']"#,
                r"\brequire[ \t]*\([ \t]*(?:script|game|workspace)[\w.:()]*?[.](?P<path>\w+)[ \t]*\)",
            ],
            ..LUA
        }
    ),
    text!(
        "objc",
        ["m", "mm", "h"],
        [],
        [],
        &Profile {
            blocks: BlockSpec::Guess,
            rules: &[
                (Class, r"^@(?:interface|implementation)[ \t]+(?P<name>\w+)"),
                (
                    Interface,
                    r"^@protocol[ \t]+(?P<name>\w+)[ \t]*(?:<[^>\n]*>)?[ \t]*$"
                ),
                (Function, r"^[-+][ \t]*\([^)\n]*\)[ \t]*(?P<name>\w+)"),
            ],
            ..C_LIKE
        }
    ),
    text!("cuda", ["cu", "cuh"], [], [], &C_LIKE),
    text!("metal", ["metal"], [], [], &C_LIKE),
    text!("opencl", ["cl"], [], [], &C_LIKE),
    text!(
        "hlsl",
        ["hlsl", "hlsli", "fx", "cginc", "shader", "compute"],
        [],
        [],
        &C_LIKE
    ),
    text!(
        "glsl",
        [
            "glsl", "vert", "frag", "geom", "comp", "tesc", "tese", "vs", "fs", "gs"
        ],
        [],
        [],
        &Profile {
            rules: &[
                (Const, r"^[ \t]*#[ \t]*define[ \t]+(?P<name>\w+)"),
                (
                    Const,
                    r"^(?:layout[ \t]*\([^)\n]*\)[ \t]*)?(?:uniform|const)[ \t]+(?:\w+[ \t]+)+?(?P<name>\w+)[ \t]*(?:\[[^\]\n]*\][ \t]*)?[;=]"
                ),
            ],
            ..C_LIKE
        }
    ),
    text!(
        "wgsl",
        ["wgsl"],
        [],
        [],
        &Profile {
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?:@\w+(?:\([^)\n]*\))?[ \t]*)*fn[ \t]+(?P<name>\w+)"
                ),
                (
                    Const,
                    r"^(?:@\w+\([^)\n]*\)[ \t]*)*(?:var(?:<[^>\n]*>)?|const|override)[ \t]+(?P<name>\w+)"
                ),
            ],
            ..BRACES
        }
    ),
    text!(
        "solidity",
        ["sol"],
        [],
        [],
        &Profile {
            rules: &[
                (
                    Class,
                    r"^[ \t]*(?:abstract[ \t]+)?(?:contract|library)[ \t]+(?P<name>\w+)"
                ),
                (Function, r"^[ \t]*(?:function|modifier)[ \t]+(?P<name>\w+)"),
                (Function, r"^[ \t]*(?P<name>constructor)[ \t]*\("),
                (Type, r"^[ \t]*(?:event|error)[ \t]+(?P<name>\w+)[ \t]*\("),
                (
                    Const,
                    r"^[ \t]*[\w\[\]]+[ \t]+(?:(?:public|private|internal|external)[ \t]+)?(?:constant|immutable)[ \t]+(?:(?:public|private|internal)[ \t]+)?(?P<name>\w+)"
                ),
            ],
            imports: &[r#"^[ \t]*import\b[^"'\n]*["'](?P<path>[^"'\n]+)["']"#],
            shared: &[Shared::Keywords],
            ..BRACES
        }
    ),
    text!(
        "haskell",
        ["hs", "lhs", "hsc"],
        [],
        ["runhaskell", "stack"],
        &Profile {
            line_comments: &["--"],
            block_comments: &[("{-", "-}")],
            strings: &["\""],
            blocks: BlockSpec::Indent,
            shared: &[],
            rules: &[
                (
                    Struct,
                    r"^(?:data|newtype)[ \t]+(?:[^=\n]*=>[ \t]*)?(?P<name>[A-Z][\w']*)"
                ),
                (Type, r"^type[ \t]+(?:family[ \t]+)?(?P<name>[A-Z][\w']*)"),
                (
                    Trait,
                    r"^class[ \t]+(?:[^=\n]*=>[ \t]*)?(?P<name>[A-Z][\w']*)"
                ),
                (Function, r"^(?P<name>[a-z_][\w']*)[ \t]*::"),
                (Function, r"^(?P<name>[a-z_][\w']*)\b[^=\n:]*=(?:[^=>]|$)"),
                (Function, r"^(?P<name>[a-z_][\w']*)\b[^=\n:]*\n[ \t]+\|"),
            ],
            imports: &[r"^import[ \t]+(?:qualified[ \t]+)?(?P<path>[A-Z][\w.]*)"],
        }
    ),
    text!("purescript", ["purs"], [], [], &ML_SIGNATURES),
    text!("elm", ["elm"], [], [], &ML_SIGNATURES),
    text!(
        "ocaml",
        ["ml", "mli", "mll", "mly"],
        ["dune-project"],
        ["ocaml"],
        &ML
    ),
    text!(
        "fsharp",
        ["fs", "fsi", "fsx"],
        [],
        [],
        &Profile {
            line_comments: &["//"],
            ..ML
        }
    ),
    text!(
        "rescript",
        ["res", "resi", "re", "rei"],
        [],
        [],
        &Profile {
            rules: &[
                (
                    Function,
                    r"^[ \t]*let[ \t]+(?:rec[ \t]+)?(?P<name>\w+)[ \t]*=[ \t]*(?:async[ \t]+)?\("
                ),
                (Type, r"^[ \t]*type[ \t]+(?:rec[ \t]+)?(?P<name>\w+)"),
            ],
            ..BRACES
        }
    ),
    text!(
        "erlang",
        ["erl", "hrl"],
        ["rebar.config"],
        ["escript"],
        &Profile {
            line_comments: &["%"],
            block_comments: &[],
            strings: &["\""],
            blocks: BlockSpec::Until('.'),
            shared: &[],
            rules: &[
                (Function, r"^(?P<name>[a-z]\w*)\([^\n]*\)[^\n]*->"),
                (Struct, r"^-record\([ \t]*(?P<name>\w+)"),
                (Macro, r"^-define\([ \t]*(?P<name>\w+)"),
                (Type, r"^-(?:type|opaque)[ \t]+(?P<name>\w+)"),
            ],
            imports: &[r#"^-include\([ \t]*"(?P<path>[^"\n]+)""#],
        }
    ),
    text!(
        "prolog",
        ["pl", "pro", "prolog"],
        [],
        ["swipl"],
        &Profile {
            line_comments: &["%"],
            block_comments: C_COMMENTS,
            strings: &["\"", "'"],
            blocks: BlockSpec::Until('.'),
            shared: &[],
            rules: &[(Function, r"^(?P<name>[a-z]\w*)\([^\n]*(?::-|\.[ \t]*$)")],
            imports: &[],
        }
    ),
    text!(
        "clojure",
        ["clj", "cljs", "cljc", "edn", "bb"],
        [],
        ["bb", "clojure"],
        &LISP
    ),
    text!(
        "lisp",
        ["lisp", "lsp", "asd", "el"],
        [],
        ["sbcl", "emacs"],
        &LISP
    ),
    text!(
        "scheme",
        ["scm", "ss", "sld", "rkt"],
        [],
        ["guile", "racket"],
        &LISP
    ),
    text!(
        "fennel",
        ["fnl"],
        [],
        ["fennel"],
        &Profile {
            rules: &[
                (Function, r"^\((?:fn|lambda|λ)[ \t]+(?P<name>[^\s()\[\]]+)"),
                (Macro, r"^\(macro[ \t]+(?P<name>[^\s()\[\]]+)"),
            ],
            ..LISP
        }
    ),
    text!(
        "julia",
        ["jl"],
        [],
        ["julia"],
        &Profile {
            block_comments: &[("#=", "=#")],
            strings: &["\"\"\"", "\""],
            rules: &[
                (
                    Struct,
                    r"^[ \t]*(?:mutable[ \t]+)?struct[ \t]+(?P<name>\w+)"
                ),
                (
                    Type,
                    r"^[ \t]*(?:abstract|primitive)[ \t]+type[ \t]+(?P<name>\w+)"
                ),
                (Macro, r"^[ \t]*macro[ \t]+(?P<name>\w+)"),
            ],
            imports: &[r#"^[ \t]*include\([ \t]*"(?P<path>[^"\n]+)""#],
            ..END
        }
    ),
    text!(
        "crystal",
        ["cr"],
        [],
        ["crystal"],
        &Profile {
            imports: &[r#"^[ \t]*require[ \t]+"(?P<path>\.[^"\n]+)""#],
            ..END
        }
    ),
    text!(
        "matlab",
        ["m"],
        [],
        ["octave"],
        &Profile {
            line_comments: &["%"],
            block_comments: &[("%{", "%}")],
            strings: &["\""],
            rules: &[
                (
                    Function,
                    r"^[ \t]*function[ \t]+(?:[^=\n(]*=[ \t]*)?(?P<name>[\w.]+)"
                ),
                (
                    Class,
                    r"^[ \t]*classdef[ \t]+(?:\([^)\n]*\)[ \t]*)?(?P<name>\w+)"
                ),
            ],
            shared: &[],
            ..END
        }
    ),
    text!(
        "r",
        ["r", "rmd"],
        [".Rprofile"],
        ["Rscript"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?P<name>[\w.]+)[ \t]*(?:<-|=)[ \t]*function\b"
                ),
                (
                    Class,
                    r#"^[ \t]*(?:\w+[ \t]*<-[ \t]*)?(?:setClass|setRefClass|R6Class)\([ \t]*"(?P<name>\w+)""#
                ),
            ],
            imports: &[r#"^[ \t]*source\([ \t]*["'](?P<path>[^"'\n]+)["']"#],
            ..BRACES
        }
    ),
    text!(
        "perl",
        ["pl", "pm", "t"],
        [],
        ["perl"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[("\n=pod", "\n=cut"), ("\n=head1", "\n=cut")],
            shared: &[],
            rules: &[
                (Function, r"^[ \t]*sub[ \t]+(?P<name>[\w:]+)"),
                (Const, r"^[ \t]*use[ \t]+constant[ \t]+(?P<name>\w+)"),
            ],
            imports: &[r"^[ \t]*(?:use|require)[ \t]+(?P<path>[A-Z]\w*(?:::\w+)+)"],
            ..BRACES
        }
    ),
    text!(
        "raku",
        ["raku", "rakumod", "p6", "pm6"],
        [],
        ["raku", "perl6"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            ..BRACES
        }
    ),
    text!(
        "powershell",
        ["ps1", "psm1", "psd1"],
        [],
        ["pwsh", "powershell"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[("<#", "#>")],
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?i:function|filter|workflow)[ \t]+(?:(?i:global|script|local|private):)?(?P<name>[\w-]+)"
                ),
                (Class, r"^[ \t]*(?i:class)[ \t]+(?P<name>\w+)"),
                (Enum, r"^[ \t]*(?i:enum)[ \t]+(?P<name>\w+)"),
                (
                    Function,
                    r"^[ \t]+(?:(?i:static|hidden)[ \t]+)*(?:\[[\w.\[\]]+\][ \t]*)(?P<name>\w+)[ \t]*\([^\n]*\)[ \t]*\{"
                ),
            ],
            imports: &[
                r#"^[ \t]*\.[ \t]+["']?(?:\$PSScriptRoot)?[/\\]?(?P<path>[\w./\\-]+\.ps1)"#,
                r#"^[ \t]*(?i:import-module)[ \t]+["']?(?:\$PSScriptRoot)?[/\\]?(?P<path>[\w./\\-]+\.psm1)"#,
            ],
            ..BRACES
        }
    ),
    text!(
        "batch",
        ["bat", "cmd"],
        [],
        [],
        &Profile {
            line_comments: &["::", "rem", "REM", "Rem"],
            block_comments: &[],
            strings: &["\""],
            blocks: BlockSpec::Next,
            shared: &[],
            rules: &[(Function, r"^[ \t]*:(?P<name>[A-Za-z_][\w-]*)")],
            imports: &[],
        }
    ),
    text!(
        "fish",
        ["fish"],
        [],
        ["fish"],
        &Profile {
            rules: &[(Function, r"^[ \t]*function[ \t]+(?P<name>[\w.-]+)")],
            shared: &[],
            ..END
        }
    ),
    text!(
        "nushell",
        ["nu"],
        [],
        ["nu"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            shared: &[],
            rules: &[
                (
                    Function,
                    r#"^[ \t]*(?:export[ \t]+)?(?:def|extern)[ \t]+(?:--\w+[ \t]+)*["']?(?P<name>[\w-]+)"#
                ),
                (
                    Module,
                    r"^[ \t]*(?:export[ \t]+)?module[ \t]+(?P<name>[\w-]+)"
                ),
            ],
            ..BRACES
        }
    ),
    text!(
        "awk",
        ["awk"],
        [],
        ["awk", "gawk", "mawk"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            ..BRACES
        }
    ),
    text!(
        "tcl",
        ["tcl", "tk"],
        [],
        ["tclsh", "wish"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            shared: &[],
            rules: &[(Function, r"^[ \t]*proc[ \t]+(?P<name>[\w:]+)")],
            imports: &[r"^[ \t]*source[ \t]+(?P<path>[\w./-]+)"],
            ..BRACES
        }
    ),
    text!(
        "nix",
        ["nix"],
        [],
        ["nix-shell"],
        &Profile {
            line_comments: &["#"],
            block_comments: C_COMMENTS,
            strings: &["''", "\""],
            blocks: BlockSpec::Indent,
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^[ \t]{0,4}(?P<name>[\w'-]+)[ \t]*=[ \t]*(?:\w+:|\{[^}\n]*\}[ \t]*:)"
                ),
                (Const, r"^[ \t]{0,2}(?P<name>[\w'-]+)[ \t]*=[ \t]*\S"),
            ],
            imports: &[r"\bimport[ \t]+(?P<path>\.{1,2}/[\w./-]+)"],
        }
    ),
    text!(
        "nim",
        ["nim", "nims", "nimble"],
        [],
        [],
        &Profile {
            block_comments: &[("#[", "]#")],
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?:proc|func|method|iterator|converter)[ \t]+`?(?P<name>\w+)"
                ),
                (Macro, r"^[ \t]*(?:template|macro)[ \t]+`?(?P<name>\w+)"),
                (
                    Struct,
                    r"^[ \t]*(?P<name>\w+)\*?[ \t]*(?:\{\.[^}\n]*\.\}[ \t]*)?=[ \t]*(?:ref[ \t]+)?object\b"
                ),
                (Enum, r"^[ \t]*(?P<name>\w+)\*?[ \t]*=[ \t]*enum\b"),
            ],
            imports: &[r"^[ \t]*(?:import|include|from)[ \t]+(?P<path>[\w./]+)"],
            ..INDENT
        }
    ),
    text!(
        "odin",
        ["odin"],
        [],
        [],
        &Profile {
            shared: &[],
            rules: &[
                (
                    Function,
                    r#"^[ \t]*(?P<name>\w+)[ \t]*::[ \t]*(?:#\w+[ \t]+)?proc\b"#
                ),
                (
                    Struct,
                    r"^[ \t]*(?P<name>\w+)[ \t]*::[ \t]*(?:struct|union|bit_set)\b"
                ),
                (Enum, r"^[ \t]*(?P<name>\w+)[ \t]*::[ \t]*enum\b"),
                (Const, r"^(?P<name>\w+)[ \t]*::[ \t]*[\w\x22']"),
            ],
            strings: &["\"", "`", "'"],
            ..BRACES
        }
    ),
    text!("vlang", ["v", "vsh"], [], ["v"], &BRACES),
    text!("dlang", ["d", "di"], [], ["rdmd"], &C_LIKE),
    text!("vala", ["vala", "vapi"], [], [], &CLASSES),
    text!("haxe", ["hx"], [], [], &BRACES),
    text!(
        "groovy",
        ["groovy", "gradle", "gvy"],
        ["Jenkinsfile", "Jenkinsfile.*"],
        ["groovy"],
        &CLASSES
    ),
    text!("apex", ["cls", "trigger"], [], [], &CLASSES),
    text!("actionscript", ["as"], [], [], &CLASSES),
    text!(
        "gleam",
        ["gleam"],
        [],
        [],
        &Profile {
            block_comments: &[],
            imports: &[r"^import[ \t]+(?P<path>\w+(?:/\w+)+)"],
            ..BRACES
        }
    ),
    text!("move", ["move"], [], [], &BRACES),
    text!("cairo", ["cairo"], [], [], &BRACES),
    text!("wit", ["wit"], [], [], &BRACES),
    text!("vyper", ["vy"], [], [], &INDENT),
    text!("mojo", ["mojo", "🔥"], [], ["mojo"], &INDENT),
    text!(
        "gdscript",
        ["gd"],
        [],
        ["godot"],
        &Profile {
            rules: &[
                (Class, r"^class_name[ \t]+(?P<name>\w+)"),
                (Const, r"^(?:const|signal)[ \t]+(?P<name>\w+)"),
            ],
            imports: &[r#"\b(?:preload|load)\([ \t]*"res://(?P<path>[^"\n]+\.gd)""#],
            ..INDENT
        }
    ),
    text!(
        "coffeescript",
        ["coffee"],
        ["Cakefile"],
        ["coffee"],
        &Profile {
            rules: &[(
                Function,
                r"^[ \t]*@?(?P<name>[\w.]+)[ \t]*[:=][ \t]*(?:\([^)\n]*\)[ \t]*)?[-=]>"
            )],
            block_comments: &[("###", "###")],
            ..INDENT
        }
    ),
    text!(
        "starlark",
        ["bzl", "bazel", "star"],
        ["BUILD", "WORKSPACE", "MODULE.bazel", "Tiltfile", "BUCK"],
        [],
        &Profile {
            rules: &[(Const, r#"^[ \t]+name[ \t]*=[ \t]*"(?P<name>[\w./-]+)""#)],
            imports: &[],
            ..INDENT
        }
    ),
    text!(
        "cython",
        ["pyx", "pxd", "pxi"],
        [],
        [],
        &Profile {
            rules: &[(
                Function,
                r"^[ \t]*(?:cdef|cpdef)[ \t]+(?:inline[ \t]+)?(?:[\w\[\]*.]+[ \t*]+)*?(?P<name>\w+)[ \t]*\([^\n]*:"
            )],
            ..INDENT
        }
    ),
    text!(
        "make",
        ["mk", "mak"],
        ["Makefile", "makefile", "GNUmakefile", "Makefile.*"],
        ["make"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            strings: &[],
            blocks: BlockSpec::Indent,
            shared: &[],
            rules: &[
                (Function, r"^(?P<name>[\w][\w./-]*)[ \t]*:(?:[^=:]|$)"),
                (
                    Const,
                    r"^(?:export[ \t]+)?(?P<name>[A-Z][A-Z0-9_]*)[ \t]*[:?+]?="
                ),
            ],
            imports: &[r"^-?include[ \t]+(?P<path>[\w./-]+)"],
        }
    ),
    text!(
        "just",
        ["just"],
        ["Justfile", "justfile", ".justfile"],
        ["just"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            strings: &[],
            blocks: BlockSpec::Indent,
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^@?(?P<name>[A-Za-z_][\w-]*)(?:[ \t]+[^:\n]*)?:(?:[^=]|$)"
                ),
                (Const, r"^(?:export[ \t]+)?(?P<name>[\w-]+)[ \t]*:="),
            ],
            imports: &[],
        }
    ),
    text!(
        "cmake",
        ["cmake"],
        ["CMakeLists.txt"],
        ["cmake"],
        &Profile {
            line_comments: &["#"],
            block_comments: &[("#[[", "]]")],
            strings: &["\""],
            blocks: BlockSpec::End("(?i:end(?:function|macro))"),
            shared: &[],
            rules: &[
                (Function, r"^[ \t]*(?i:function)[ \t]*\([ \t]*(?P<name>\w+)"),
                (Macro, r"^[ \t]*(?i:macro)[ \t]*\([ \t]*(?P<name>\w+)"),
                (
                    Const,
                    r"^[ \t]*(?i:add_library|add_executable|add_custom_target|project)[ \t]*\([ \t]*(?P<name>[\w.-]+)"
                ),
            ],
            imports: &[r"^[ \t]*(?i:include)[ \t]*\([ \t]*(?P<path>[\w./-]+\.cmake)"],
        }
    ),
    text!(
        "meson",
        ["meson"],
        ["meson.build", "meson_options.txt"],
        [],
        &Profile {
            blocks: BlockSpec::Line,
            shared: &[],
            rules: &[(Const, r"^(?P<name>\w+)[ \t]*=[ \t]*\S")],
            ..INDENT
        }
    ),
    text!(
        "fortran",
        ["f90", "f95", "f03", "f08", "f", "for", "f77"],
        [],
        [],
        &Profile {
            line_comments: &["!"],
            block_comments: &[],
            strings: &["\"", "'"],
            blocks: BlockSpec::End(
                r"(?i:end[ \t]*(?:subroutine|function|module|program|type|interface|submodule)\b|end[ \t]*$)"
            ),
            shared: &[],
            rules: &[
                (
                    Module,
                    r"^[ \t]*(?i:module|submodule|program)[ \t]+(?:\([^)\n]*\)[ \t]*)?(?P<name>\w+)[ \t]*$"
                ),
                (
                    Function,
                    r"^[ \t]*(?:(?i:pure|elemental|recursive|impure|module)[ \t]+)*(?:(?i:integer|real|double[ \t]+precision|complex|logical|character|type)(?:[ \t]*\([^)\n]*\))?[ \t]+)?(?:(?i:pure|elemental|recursive)[ \t]+)*(?i:subroutine|function)[ \t]+(?P<name>\w+)"
                ),
                (
                    Struct,
                    r"^[ \t]*(?i:type)(?:[ \t]*,[^:\n]*)?[ \t]*(?:::)?[ \t]+(?P<name>\w+)[ \t]*$"
                ),
            ],
            imports: &[
                r"^[ \t]*(?i:use)[ \t]+(?P<path>\w+)",
                r#"^[ \t]*(?i:include)[ \t]+['"](?P<path>[^'"\n]+)['"]"#
            ],
        }
    ),
    text!(
        "cobol",
        ["cob", "cbl", "cpy", "cobol"],
        [],
        [],
        &Profile {
            line_comments: &["*>"],
            block_comments: &[],
            strings: &["\"", "'"],
            blocks: BlockSpec::Next,
            shared: &[],
            rules: &[
                (Module, r"^[ \t\d]*(?i:program-id)\.[ \t]+(?P<name>[\w-]+)"),
                (
                    Function,
                    r"^(?:\d{6}| {6})? (?P<name>[A-Za-z0-9][\w-]*)(?:[ \t]+(?i:section))?\.[ \t]*$"
                ),
            ],
            imports: &[r"^[ \t\d]*(?i:copy)[ \t]+(?P<path>[\w-]+)"],
        }
    ),
    text!(
        "pascal",
        ["pas", "pp", "dpr", "lpr", "dfm"],
        [],
        [],
        &Profile {
            line_comments: &["//"],
            block_comments: &[("{", "}"), ("(*", "*)")],
            strings: &["'"],
            blocks: BlockSpec::End(r"(?i:end[ \t]*[;.])"),
            shared: &[],
            rules: &[
                (
                    Module,
                    r"^[ \t]*(?i:unit|program|library)[ \t]+(?P<name>[\w.]+)[ \t]*;"
                ),
                (
                    Function,
                    r"^(?:(?i:class)[ \t]+)?(?i:procedure|function|constructor|destructor)[ \t]+(?P<name>[\w.]+)"
                ),
                (
                    Class,
                    r"^[ \t]*(?P<name>\w+)[ \t]*=[ \t]*(?i:class|interface|record|object)\b"
                ),
            ],
            imports: &[],
        }
    ),
    text!(
        "ada",
        ["adb", "ads", "ada"],
        [],
        [],
        &Profile {
            line_comments: &["--"],
            block_comments: &[],
            strings: &["\""],
            blocks: BlockSpec::End(r"(?i:end\b)"),
            shared: &[],
            rules: &[
                (
                    Module,
                    r"^[ \t]*(?i:package)[ \t]+(?:(?i:body)[ \t]+)?(?P<name>[\w.]+)"
                ),
                (
                    Function,
                    r"^[ \t]*(?i:procedure|function|task)[ \t]+(?:(?i:body)[ \t]+)?(?P<name>[\w.]+)"
                ),
                (Type, r"^[ \t]*(?i:type|subtype)[ \t]+(?P<name>\w+)"),
            ],
            imports: &[],
        }
    ),
    text!(
        "visualbasic",
        ["vb", "vbs", "bas", "frm"],
        [],
        [],
        &Profile {
            line_comments: &["'"],
            block_comments: &[],
            strings: &["\""],
            blocks: BlockSpec::End(
                r"(?i:end[ \t]+(?:sub|function|class|module|structure|interface|enum|property|namespace))"
            ),
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?:(?i:public|private|protected|friend|shared|overrides|overridable|async|static)[ \t]+)*(?i:sub|function)[ \t]+(?P<name>\w+)"
                ),
                (
                    Class,
                    r"^[ \t]*(?:(?i:public|private|friend|partial|mustinherit|notinheritable)[ \t]+)*(?i:class|structure)[ \t]+(?P<name>\w+)"
                ),
                (
                    Module,
                    r"^[ \t]*(?:(?i:public|friend)[ \t]+)*(?i:module|namespace)[ \t]+(?P<name>[\w.]+)"
                ),
                (
                    Interface,
                    r"^[ \t]*(?:(?i:public|friend)[ \t]+)*(?i:interface)[ \t]+(?P<name>\w+)"
                ),
                (
                    Enum,
                    r"^[ \t]*(?:(?i:public|private|friend)[ \t]+)*(?i:enum)[ \t]+(?P<name>\w+)"
                ),
            ],
            imports: &[],
        }
    ),
    text!(
        "verilog",
        ["v", "sv", "svh", "vh"],
        [],
        [],
        &Profile {
            line_comments: &["//"],
            block_comments: C_COMMENTS,
            strings: &["\""],
            blocks: BlockSpec::End(
                "end(?:module|function|task|class|package|interface|program)\\b"
            ),
            shared: &[],
            rules: &[
                (
                    Module,
                    r"^[ \t]*(?:module|package|program)[ \t]+(?:automatic[ \t]+|static[ \t]+)?(?P<name>\w+)"
                ),
                (Interface, r"^[ \t]*interface[ \t]+(?P<name>\w+)"),
                (Class, r"^[ \t]*(?:virtual[ \t]+)?class[ \t]+(?P<name>\w+)"),
                (
                    Function,
                    r"^[ \t]*(?:virtual[ \t]+)?(?:function|task)[ \t]+(?:automatic[ \t]+|static[ \t]+)?(?:[\w:]+[ \t]+)*?(?:\[[^\]\n]*\][ \t]*)?(?P<name>\w+)[ \t]*[(;]"
                ),
            ],
            imports: &[r#"^[ \t]*`include[ \t]+"(?P<path>[^"\n]+)""#],
        }
    ),
    text!(
        "vhdl",
        ["vhd", "vhdl"],
        [],
        [],
        &Profile {
            line_comments: &["--"],
            block_comments: &[],
            strings: &["\""],
            blocks: BlockSpec::End(r"(?i:end\b)"),
            shared: &[],
            rules: &[
                (Interface, r"^[ \t]*(?i:entity)[ \t]+(?P<name>\w+)"),
                (
                    Module,
                    r"^[ \t]*(?i:architecture|package)[ \t]+(?:(?i:body)[ \t]+)?(?P<name>\w+)"
                ),
                (
                    Function,
                    r"^[ \t]*(?:(?i:pure|impure)[ \t]+)?(?i:function|procedure)[ \t]+(?P<name>\w+)"
                ),
            ],
            imports: &[],
        }
    ),
    text!(
        "assembly",
        ["asm", "s", "nasm", "masm"],
        [],
        [],
        &Profile {
            line_comments: &[";", "//", "#"],
            block_comments: C_COMMENTS,
            strings: &["\""],
            blocks: BlockSpec::Next,
            shared: &[],
            rules: &[
                (Macro, r"^[ \t]*(?:%macro|\.macro)[ \t]+(?P<name>\w+)"),
                (Function, r"^(?P<name>[A-Za-z_][\w$@]*):"),
                (Function, r"^(?P<name>[A-Za-z_]\w*)[ \t]+(?i:proc)\b"),
            ],
            imports: &[r#"^[ \t]*(?:%include|\.include)[ \t]+["'](?P<path>[^"'\n]+)["']"#],
        }
    ),
    text!(
        "coq",
        ["v"],
        [],
        [],
        &Profile {
            line_comments: &[],
            block_comments: &[("(*", "*)")],
            strings: &["\""],
            blocks: BlockSpec::Until('.'),
            shared: &[],
            rules: &[
                (
                    Function,
                    r"^[ \t]*(?:Definition|Fixpoint|Function|Theorem|Lemma|Corollary|Example)[ \t]+(?P<name>[\w']+)"
                ),
                (
                    Type,
                    r"^[ \t]*(?:Inductive|Record|Class|CoInductive)[ \t]+(?P<name>[\w']+)"
                ),
                (Module, r"^[ \t]*(?:Module|Section)[ \t]+(?P<name>[\w']+)"),
            ],
            imports: &[],
        }
    ),
    text!("lean", ["lean"], [], [], &PROOFS),
    text!("agda", ["agda"], [], [], &ML_SIGNATURES),
    text!("idris", ["idr"], [], [], &ML_SIGNATURES),
    text!("vue", ["vue"], [], [], &COMPONENT),
    text!("svelte", ["svelte"], [], [], &COMPONENT),
    text!("astro", ["astro"], [], [], &COMPONENT),
    text!("scss", ["scss", "sass"], [], [], &STYLES),
    text!("less", ["less"], [], [], &STYLES),
    text!(
        "prisma",
        ["prisma"],
        [],
        [],
        &Profile {
            rules: &[
                (Struct, r"^(?:model|view|type)[ \t]+(?P<name>\w+)"),
                (Const, r"^(?:datasource|generator)[ \t]+(?P<name>\w+)"),
            ],
            ..BRACES
        }
    ),
    text!("thrift", ["thrift"], [], [], &IDL),
    text!(
        "capnp",
        ["capnp"],
        [],
        [],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            ..IDL
        }
    ),
    text!(
        "flatbuffers",
        ["fbs"],
        [],
        [],
        &Profile {
            rules: &[(Struct, r"^[ \t]*table[ \t]+(?P<name>\w+)")],
            ..IDL
        }
    ),
    text!(
        "jsonnet",
        ["jsonnet", "libsonnet"],
        [],
        [],
        &Profile {
            line_comments: &["//", "#"],
            rules: &[(Function, r"^[ \t]*local[ \t]+(?P<name>\w+)\(")],
            shared: &[],
            ..BRACES
        }
    ),
    text!(
        "bicep",
        ["bicep"],
        [],
        [],
        &Profile {
            rules: &[
                (Struct, r"^resource[ \t]+(?P<name>\w+)"),
                (Module, r"^module[ \t]+(?P<name>\w+)"),
                (Const, r"^(?:param|var|output)[ \t]+(?P<name>\w+)"),
            ],
            imports: &[r"^module[ \t]+\w+[ \t]+'(?P<path>[^'\n]+)'"],
            shared: &[],
            ..BRACES
        }
    ),
    text!(
        "rego",
        ["rego"],
        [],
        [],
        &Profile {
            line_comments: &["#"],
            block_comments: &[],
            shared: &[],
            rules: &[(
                Function,
                r"^(?:default[ \t]+)?(?P<name>\w+)(?:\([^)\n]*\)|\[[^\]\n]*\])?[ \t]*(?:contains\b[^\n]*|:?=[^\n]*)?(?:[ \t]*if)?[ \t]*\{"
            ),],
            ..BRACES
        }
    ),
    text!(
        "cue",
        ["cue"],
        [],
        [],
        &Profile {
            block_comments: &[],
            shared: &[],
            rules: &[(Type, r"^#(?P<name>\w+):")],
            ..BRACES
        }
    ),
    text!(
        "vimscript",
        ["vim"],
        [".vimrc"],
        [],
        &Profile {
            line_comments: &["\""],
            block_comments: &[],
            strings: &[],
            blocks: BlockSpec::End("endf(?:unction)?\\b"),
            shared: &[],
            rules: &[(Function, r"^[ \t]*fu(?:nction)?!?[ \t]+(?P<name>[\w:#.]+)")],
            imports: &[],
        }
    ),
];

const LUA: Profile = Profile {
    line_comments: &["--"],
    block_comments: &[("--[[", "]]"), ("--[=[", "]=]")],
    strings: &["\"", "'"],
    blocks: BlockSpec::End("end"),
    shared: &[],
    rules: &[
        (
            Function,
            r"^[ \t]*(?:local[ \t]+)?function[ \t]+(?P<name>[\w.:]+)",
        ),
        (
            Function,
            r"^[ \t]*(?:local[ \t]+)?(?P<name>[\w.]+)[ \t]*=[ \t]*function\b",
        ),
    ],
    imports: &[r#"\brequire[ \t]*\(?[ \t]*["'](?P<path>[^"'\n]+)["']"#],
};

const ML: Profile = Profile {
    line_comments: &[],
    block_comments: &[("(*", "*)")],
    strings: &["\""],
    blocks: BlockSpec::Indent,
    shared: &[],
    rules: &[
        (
            Module,
            r"^[ \t]*(?:module|namespace)[ \t]+(?:type[ \t]+|rec[ \t]+)?(?P<name>[A-Z][\w.]*)",
        ),
        (
            Type,
            r"^[ \t]*(?:type|and)[ \t]+(?:[^=\n]*[ \t])?(?P<name>[A-Za-z_]\w*)(?:<[^>\n]*>)?[ \t]*(?:\([^)\n]*\)[ \t]*)?=[ \t]*(?:$|[{|A-Z(])",
        ),
        (
            Function,
            r"^[ \t]*(?:let|and)[ \t]+(?:(?:rec|inline|private|mutable)[ \t]+)*(?P<name>[a-z_][\w']*)[ \t]+[^=\n]*=",
        ),
        (Const, r"^let[ \t]+(?P<name>[a-z_][\w']*)[ \t]*="),
        (Function, r"^val[ \t]+(?P<name>[a-z_][\w']*)[ \t]*:"),
    ],
    imports: &[],
};

const ML_SIGNATURES: Profile = Profile {
    line_comments: &["--"],
    block_comments: &[("{-", "-}")],
    strings: &["\"\"\"", "\""],
    blocks: BlockSpec::Indent,
    shared: &[],
    rules: &[
        (
            Struct,
            r"^(?:data|newtype|record)[ \t]+(?P<name>[A-Z][\w']*)",
        ),
        (Type, r"^type[ \t]+(?:alias[ \t]+)?(?P<name>[A-Z][\w']*)"),
        (
            Trait,
            r"^(?:class|interface)[ \t]+(?:[^=\n]*=>[ \t]*)?(?P<name>[A-Z][\w']*)",
        ),
        (Function, r"^(?P<name>[a-z_][\w']*)[ \t]*::?[ \t]"),
        (Function, r"^(?P<name>[a-z_][\w']*)\b[^=\n:]*=(?:[^=>]|$)"),
        (Function, r"^(?P<name>[a-z_][\w']*)\b[^=\n:]*\n[ \t]+\|"),
    ],
    imports: &[r"^import[ \t]+(?P<path>[A-Z][\w.]*)"],
};

const PROOFS: Profile = Profile {
    line_comments: &["--"],
    block_comments: &[("/-", "-/")],
    strings: &["\""],
    blocks: BlockSpec::Indent,
    shared: &[],
    rules: &[
        (
            Function,
            r"^(?:(?:private|protected|noncomputable|partial|unsafe)[ \t]+)*(?:def|theorem|lemma|abbrev|instance)[ \t]+(?P<name>[\w.']+)",
        ),
        (Struct, r"^(?:structure|inductive)[ \t]+(?P<name>[\w.']+)"),
        (Trait, r"^class[ \t]+(?P<name>[\w.']+)"),
    ],
    imports: &[r"^import[ \t]+(?P<path>[\w.]+)"],
};

const IDL: Profile = Profile {
    shared: &[],
    rules: &[
        (
            Struct,
            r"^[ \t]*(?:message|struct|union|exception)[ \t]+(?P<name>\w+)",
        ),
        (Enum, r"^[ \t]*enum[ \t]+(?P<name>\w+)"),
        (
            Interface,
            r"^[ \t]*(?:service|interface|rpc_service)[ \t]+(?P<name>\w+)",
        ),
        (Function, r"^[ \t]*rpc[ \t]+(?P<name>\w+)"),
    ],
    imports: &[
        r#"^[ \t]*(?:import|include)[ \t]+(?:public[ \t]+|weak[ \t]+)?["'](?P<path>[^"'\n]+)["']"#,
    ],
    ..BRACES
};

const STYLES: Profile = Profile {
    line_comments: &["//"],
    shared: &[],
    rules: &[
        (Macro, r"^[ \t]*@mixin[ \t]+(?P<name>[\w-]+)"),
        (Function, r"^[ \t]*@function[ \t]+(?P<name>[\w-]+)"),
        (Const, r"^[ \t]*@keyframes[ \t]+(?P<name>[\w-]+)"),
        (Const, r"^\$(?P<name>[\w-]+)[ \t]*:"),
        (Const, r"^[ \t]+(?P<name>--[\w-]+)[ \t]*:[^;{}\n]*;"),
    ],
    imports: &[r#"^[ \t]*@(?:use|forward|import)[ \t]+["'](?P<path>[^"'\n]+)["']"#],
    ..BRACES
};

const MARKUP: Profile = Profile {
    line_comments: &[],
    block_comments: &[("<!--", "-->")],
    strings: &[],
    blocks: BlockSpec::Line,
    shared: &[],
    rules: &[(Const, r#"<\w[^>\n]*[ \t]id="(?P<name>[\w-]+)""#)],
    imports: &[],
};

/// Script part of single-file components.
const COMPONENT: Profile = Profile {
    block_comments: &[("/*", "*/"), ("<!--", "-->")],
    strings: &["\"", "`"],
    shared: &[Shared::Keywords],
    rules: &[(
        Function,
        r"^[ \t]*(?:export[ \t]+)?(?:const|let)[ \t]+(?P<name>\w+)[ \t]*(?::[^=\n]+)?=[ \t]*(?:async[ \t]*)?(?:\([^)\n]*\)|\w+)[ \t]*(?::[^=\n]+)?=>[ \t]*\{",
    )],
    imports: &[r#"^[ \t]*import\b[^"'\n]*["'](?P<path>\.[^"'\n]+)["']"#],
    ..BRACES
};

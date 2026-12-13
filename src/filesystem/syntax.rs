//! Small dependency-free syntax highlighter for the preview panel.
//!
//! It is a line-based tokenizer, not a parser: it knows keywords, strings,
//! comments, numbers, function calls, capitalised type names and a few
//! format-specific constructs (JSON/YAML keys, TOML sections, Markdown
//! headings and fences, HTML tags). State such as an open block comment or a
//! multi-line string is carried from one line to the next.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    String,
    Comment,
    Number,
    Function,
    Type,
    Constant,
    Key,
    Variable,
}

/// A highlighted byte range `start..end` of one line. Gaps are plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Plain,
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Json,
    Toml,
    Yaml,
    Markdown,
    Shell,
    C,
    Cpp,
    Go,
    Java,
    Php,
    Html,
    Css,
    Sql,
    Lua,
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Lang::Plain => "Plain text",
            Lang::Rust => "Rust",
            Lang::Python => "Python",
            Lang::JavaScript => "JavaScript",
            Lang::TypeScript => "TypeScript",
            Lang::Json => "JSON",
            Lang::Toml => "TOML / INI",
            Lang::Yaml => "YAML",
            Lang::Markdown => "Markdown",
            Lang::Shell => "Shell",
            Lang::C => "C",
            Lang::Cpp => "C++",
            Lang::Go => "Go",
            Lang::Java => "Java / Kotlin / C#",
            Lang::Php => "PHP",
            Lang::Html => "HTML / XML",
            Lang::Css => "CSS",
            Lang::Sql => "SQL",
            Lang::Lua => "Lua",
        }
    }
}

/// Pick a language from the file name (special names first, then extension).
pub fn lang_for(path: &Path) -> Lang {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match name.as_str() {
        "cargo.lock" | ".editorconfig" | ".gitconfig" => return Lang::Toml,
        "dockerfile" | "containerfile" | ".bashrc" | ".zshrc" | ".profile" | ".bash_profile"
        | ".gitignore" | ".dockerignore" | "makefile" | "pkgbuild" => return Lang::Shell,
        _ => {}
    }
    if name == ".env" || name.starts_with(".env.") {
        return Lang::Toml;
    }
    if name.ends_with(".blade.php") {
        return Lang::Html;
    }
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("rs") => Lang::Rust,
        Some("py" | "pyw") => Lang::Python,
        Some("js" | "mjs" | "cjs" | "jsx") => Lang::JavaScript,
        Some("ts" | "tsx") => Lang::TypeScript,
        Some("json" | "jsonc" | "json5") => Lang::Json,
        Some("toml" | "ini" | "cfg" | "conf" | "desktop" | "service") => Lang::Toml,
        Some("yaml" | "yml") => Lang::Yaml,
        Some("md" | "markdown") => Lang::Markdown,
        Some("sh" | "bash" | "zsh" | "fish" | "mk") => Lang::Shell,
        Some("c" | "h") => Lang::C,
        Some("cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx") => Lang::Cpp,
        Some("go") => Lang::Go,
        Some("java" | "kt" | "kts" | "cs" | "scala") => Lang::Java,
        Some("php") => Lang::Php,
        Some("html" | "htm" | "xml" | "svg" | "vue" | "xhtml") => Lang::Html,
        Some("css" | "scss" | "less") => Lang::Css,
        Some("sql") => Lang::Sql,
        Some("lua") => Lang::Lua,
        _ => Lang::Plain,
    }
}

// ---- language tables -----------------------------------------------------------

struct Spec {
    keywords: &'static [&'static str],
    constants: &'static [&'static str],
    line_comments: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static [char],
    triple: bool,
    capital_types: bool,
    dollar_vars: bool,
    nocase: bool,
    /// `ident:` followed by space or end of line is a key (YAML, CSS).
    ident_colon_key: bool,
    /// `"string":` is a key (JSON, YAML).
    string_colon_key: bool,
    /// Identifiers may contain `-` (YAML keys, CSS properties).
    dash_ident: bool,
    /// `@word` is a keyword (CSS at-rules).
    at_rules: bool,
    /// `#include`-style directives at the start of a line.
    hash_directive: bool,
    rust_macros: bool,
    /// `Name(` with a capital letter is a constructor call, i.e. a type (PHP, Java, JS, Python).
    ctor_types: bool,
}

const BASE: Spec = Spec {
    keywords: &[],
    constants: &[],
    line_comments: &[],
    block: None,
    quotes: &['"'],
    triple: false,
    capital_types: false,
    dollar_vars: false,
    nocase: false,
    ident_colon_key: false,
    string_colon_key: false,
    dash_ident: false,
    at_rules: false,
    hash_directive: false,
    rust_macros: false,
    ctor_types: false,
};

const C_BLOCK: Option<(&str, &str)> = Some(("/*", "*/"));

fn spec_for(lang: Lang) -> Spec {
    match lang {
        Lang::Rust => Spec {
            keywords: &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
                "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
                "trait", "type", "unsafe", "use", "where", "while",
            ],
            constants: &["true", "false", "None", "Some", "Ok", "Err"],
            line_comments: &["//"],
            block: C_BLOCK,
            capital_types: true,
            rust_macros: true,
            ..BASE
        },
        Lang::Python => Spec {
            keywords: &[
                "and", "as", "assert", "async", "await", "break", "class", "continue", "def",
                "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
                "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
                "try", "while", "with", "yield", "match", "case",
            ],
            constants: &["True", "False", "None", "self", "cls"],
            line_comments: &["#"],
            quotes: &['"', '\''],
            triple: true,
            capital_types: true,
            ctor_types: true,
            ..BASE
        },
        Lang::JavaScript | Lang::TypeScript => Spec {
            keywords: &[
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "debugger",
                "default",
                "delete",
                "do",
                "else",
                "export",
                "extends",
                "finally",
                "for",
                "function",
                "if",
                "import",
                "in",
                "instanceof",
                "let",
                "new",
                "of",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "try",
                "typeof",
                "var",
                "void",
                "while",
                "with",
                "yield",
                "from",
                "as",
                "interface",
                "type",
                "enum",
                "implements",
                "namespace",
                "declare",
                "readonly",
                "public",
                "private",
                "protected",
                "abstract",
                "keyof",
            ],
            constants: &["true", "false", "null", "undefined", "NaN", "Infinity"],
            line_comments: &["//"],
            block: C_BLOCK,
            quotes: &['"', '\'', '`'],
            capital_types: true,
            ctor_types: true,
            ..BASE
        },
        Lang::Json => Spec {
            constants: &["true", "false", "null"],
            line_comments: &["//"],
            string_colon_key: true,
            ..BASE
        },
        Lang::Toml => Spec {
            constants: &["true", "false"],
            line_comments: &["#", ";"],
            quotes: &['"', '\''],
            triple: true,
            ..BASE
        },
        Lang::Yaml => Spec {
            constants: &["true", "false", "null", "yes", "no", "True", "False"],
            line_comments: &["#"],
            quotes: &['"', '\''],
            ident_colon_key: true,
            string_colon_key: true,
            dash_ident: true,
            ..BASE
        },
        Lang::Shell => Spec {
            keywords: &[
                "if",
                "then",
                "else",
                "elif",
                "fi",
                "for",
                "while",
                "until",
                "do",
                "done",
                "case",
                "esac",
                "in",
                "function",
                "select",
                "return",
                "exit",
                "break",
                "continue",
                "local",
                "export",
                "readonly",
                "declare",
                "unset",
                "source",
                "alias",
                "set",
                "shift",
                "trap",
                "eval",
                "exec",
                "FROM",
                "RUN",
                "CMD",
                "COPY",
                "ADD",
                "ENV",
                "ARG",
                "EXPOSE",
                "WORKDIR",
                "ENTRYPOINT",
                "VOLUME",
                "USER",
                "LABEL",
            ],
            constants: &["true", "false"],
            line_comments: &["#"],
            quotes: &['"', '\'', '`'],
            dollar_vars: true,
            ..BASE
        },
        Lang::C | Lang::Cpp => Spec {
            keywords: &[
                "int",
                "char",
                "void",
                "float",
                "double",
                "long",
                "short",
                "unsigned",
                "signed",
                "bool",
                "auto",
                "break",
                "case",
                "const",
                "continue",
                "default",
                "do",
                "else",
                "enum",
                "extern",
                "for",
                "goto",
                "if",
                "inline",
                "register",
                "return",
                "sizeof",
                "static",
                "struct",
                "switch",
                "typedef",
                "union",
                "volatile",
                "while",
                "class",
                "namespace",
                "template",
                "typename",
                "public",
                "private",
                "protected",
                "virtual",
                "override",
                "using",
                "new",
                "delete",
                "try",
                "catch",
                "throw",
                "constexpr",
                "operator",
                "this",
            ],
            constants: &["true", "false", "NULL", "nullptr"],
            line_comments: &["//"],
            block: C_BLOCK,
            quotes: &['"', '\''],
            capital_types: true,
            hash_directive: true,
            ..BASE
        },
        Lang::Go => Spec {
            keywords: &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "type",
                "var",
            ],
            constants: &["true", "false", "nil", "iota"],
            line_comments: &["//"],
            block: C_BLOCK,
            quotes: &['"', '\'', '`'],
            capital_types: true,
            ..BASE
        },
        Lang::Java => Spec {
            keywords: &[
                "abstract",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "default",
                "do",
                "else",
                "enum",
                "extends",
                "final",
                "finally",
                "for",
                "if",
                "implements",
                "import",
                "instanceof",
                "interface",
                "new",
                "package",
                "private",
                "protected",
                "public",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "throws",
                "try",
                "var",
                "void",
                "while",
                "fun",
                "val",
                "object",
                "namespace",
                "using",
                "override",
                "async",
                "await",
            ],
            constants: &["true", "false", "null"],
            line_comments: &["//"],
            block: C_BLOCK,
            quotes: &['"', '\''],
            capital_types: true,
            ctor_types: true,
            ..BASE
        },
        Lang::Php => Spec {
            keywords: &[
                "abstract",
                "and",
                "array",
                "as",
                "break",
                "callable",
                "case",
                "catch",
                "class",
                "clone",
                "const",
                "continue",
                "declare",
                "default",
                "do",
                "echo",
                "else",
                "elseif",
                "empty",
                "extends",
                "final",
                "finally",
                "fn",
                "for",
                "foreach",
                "function",
                "global",
                "if",
                "implements",
                "include",
                "include_once",
                "instanceof",
                "interface",
                "isset",
                "list",
                "match",
                "namespace",
                "new",
                "or",
                "print",
                "private",
                "protected",
                "public",
                "readonly",
                "require",
                "require_once",
                "return",
                "static",
                "switch",
                "throw",
                "trait",
                "try",
                "unset",
                "use",
                "var",
                "while",
                "yield",
            ],
            constants: &["true", "false", "null", "TRUE", "FALSE", "NULL"],
            line_comments: &["//", "#"],
            block: C_BLOCK,
            quotes: &['"', '\''],
            capital_types: true,
            ctor_types: true,
            dollar_vars: true,
            ..BASE
        },
        Lang::Css => Spec {
            block: C_BLOCK,
            line_comments: &["//"],
            quotes: &['"', '\''],
            ident_colon_key: true,
            dash_ident: true,
            at_rules: true,
            constants: &["important", "none", "auto", "inherit"],
            ..BASE
        },
        Lang::Sql => Spec {
            keywords: &[
                "select",
                "from",
                "where",
                "insert",
                "into",
                "values",
                "update",
                "set",
                "delete",
                "create",
                "table",
                "alter",
                "drop",
                "index",
                "join",
                "left",
                "right",
                "inner",
                "outer",
                "on",
                "group",
                "by",
                "order",
                "having",
                "limit",
                "offset",
                "as",
                "and",
                "or",
                "not",
                "is",
                "in",
                "like",
                "between",
                "distinct",
                "union",
                "all",
                "primary",
                "key",
                "foreign",
                "references",
                "default",
                "unique",
                "constraint",
                "begin",
                "commit",
                "rollback",
                "case",
                "when",
                "then",
                "else",
                "end",
            ],
            constants: &["true", "false", "null"],
            line_comments: &["--"],
            block: C_BLOCK,
            quotes: &['\'', '"', '`'],
            nocase: true,
            ..BASE
        },
        Lang::Lua => Spec {
            keywords: &[
                "and", "break", "do", "else", "elseif", "end", "for", "function", "goto", "if",
                "in", "local", "not", "or", "repeat", "return", "then", "until", "while",
            ],
            constants: &["true", "false", "nil"],
            line_comments: &["--"],
            block: Some(("--[[", "]]")),
            quotes: &['"', '\''],
            ..BASE
        },
        Lang::Plain | Lang::Markdown | Lang::Html => BASE,
    }
}

// ---- tokenizer -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Normal,
    Block(&'static str),
    Str(char, bool),
    Fence,
    Tag,
}

/// Highlight `lines`; the result has one token list per line.
pub fn highlight(lang: Lang, lines: &[String]) -> Vec<Vec<Token>> {
    if lang == Lang::Plain {
        return vec![Vec::new(); lines.len()];
    }
    let spec = spec_for(lang);
    let mut state = State::Normal;
    lines
        .iter()
        .map(|line| {
            let mut out = Vec::new();
            state = match lang {
                Lang::Markdown => markdown_line(line, state, &mut out),
                Lang::Html => html_line(line, state, &mut out),
                Lang::Toml => ini_line(line, state, &spec, &mut out),
                _ => scan(line, 0, state, &spec, lang, &mut out),
            };
            out
        })
        .collect()
}

fn push(out: &mut Vec<Token>, kind: Kind, start: usize, end: usize) {
    if end > start {
        out.push(Token { kind, start, end });
    }
}

/// End of a string starting at `from` (just after the opening quote) and whether it closed.
fn string_end(line: &str, from: usize, quote: char, triple: bool) -> (usize, bool) {
    let mut chars = line[from..].char_indices();
    while let Some((offset, c)) = chars.next() {
        let at = from + offset;
        if c == '\\' {
            chars.next();
        } else if triple {
            let closing: String = quote.to_string().repeat(3);
            if line[at..].starts_with(&closing) {
                return (at + 3, true);
            }
        } else if c == quote {
            return (at + c.len_utf8(), true);
        }
    }
    (line.len(), false)
}

fn is_ident_char(c: char, dash: bool) -> bool {
    c.is_alphanumeric() || c == '_' || (dash && c == '-')
}

fn scan(
    line: &str,
    from: usize,
    mut state: State,
    spec: &Spec,
    lang: Lang,
    out: &mut Vec<Token>,
) -> State {
    let mut i = from;
    while i < line.len() {
        // Continue a construct opened on an earlier line.
        match state {
            State::Block(close) => {
                match line[i..].find(close) {
                    Some(p) => {
                        push(out, Kind::Comment, i, i + p + close.len());
                        i += p + close.len();
                        state = State::Normal;
                    }
                    None => {
                        push(out, Kind::Comment, i, line.len());
                        return state;
                    }
                }
                continue;
            }
            State::Str(quote, triple) => {
                let (end, closed) = string_end(line, i, quote, triple);
                push(out, Kind::String, i, end);
                i = end;
                if closed {
                    state = State::Normal;
                    continue;
                }
                return state;
            }
            _ => {}
        }

        let rest = &line[i..];
        let c = rest.chars().next().unwrap_or(' ');
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        if let Some((open, close)) = spec.block {
            if rest.starts_with(open) {
                let start = i;
                i += open.len();
                match line[i..].find(close) {
                    Some(p) => {
                        push(out, Kind::Comment, start, i + p + close.len());
                        i += p + close.len();
                        continue;
                    }
                    None => {
                        push(out, Kind::Comment, start, line.len());
                        return State::Block(close);
                    }
                }
            }
        }
        if spec.line_comments.iter().any(|lc| rest.starts_with(lc)) {
            push(out, Kind::Comment, i, line.len());
            return State::Normal;
        }
        if c == '#' && spec.hash_directive && line[..i].trim().is_empty() {
            let mut end = i + 1;
            while line[end..].starts_with(' ') {
                end += 1;
            }
            end += line[end..]
                .find(|ch: char| !ch.is_alphanumeric())
                .unwrap_or(line.len() - end);
            push(out, Kind::Keyword, i, end);
            i = end;
            continue;
        }
        if spec.quotes.contains(&c) {
            let start = i;
            let triple_str: String = c.to_string().repeat(3);
            if spec.triple && rest.starts_with(&triple_str) {
                let (end, closed) = string_end(line, i + 3, c, true);
                push(out, Kind::String, start, end);
                i = end;
                if !closed {
                    return State::Str(c, true);
                }
                continue;
            }
            let (end, closed) = string_end(line, i + c.len_utf8(), c, false);
            push(out, Kind::String, start, end);
            i = end;
            if !closed && c == '`' {
                return State::Str('`', false);
            }
            if spec.string_colon_key && line[i..].trim_start().starts_with(':') {
                if let Some(last) = out.last_mut() {
                    last.kind = Kind::Key;
                }
            }
            continue;
        }
        if spec.dollar_vars && c == '$' {
            let mut end = i + 1;
            if line[end..].starts_with('{') {
                end += line[end..].find('}').map_or(line.len() - end, |p| p + 1);
            } else {
                end += line[end..]
                    .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                    .unwrap_or(line.len() - end);
            }
            push(out, Kind::Variable, i, end);
            i = end.max(i + 1);
            continue;
        }
        if c.is_ascii_digit() {
            let mut end = i;
            let bytes = line.as_bytes();
            while end < line.len() {
                let b = bytes[end];
                let dot_in_number = b == b'.' && bytes.get(end + 1).is_some_and(u8::is_ascii_digit);
                if b.is_ascii_alphanumeric() || b == b'_' || dot_in_number {
                    end += 1;
                } else {
                    break;
                }
            }
            push(out, Kind::Number, i, end);
            i = end;
            continue;
        }
        if c.is_alphabetic() || c == '_' || (spec.at_rules && c == '@') {
            let mut end = i + c.len_utf8();
            while let Some(n) = line[end..].chars().next() {
                if is_ident_char(n, spec.dash_ident) {
                    end += n.len_utf8();
                } else {
                    break;
                }
            }
            let word = &line[i..end];
            let after = &line[end..];
            let kind = classify(word, after, spec, lang);
            if let Some(kind) = kind {
                // Rust macros include their `!`.
                let end = if kind == Kind::Function && spec.rust_macros && after.starts_with('!') {
                    end + 1
                } else {
                    end
                };
                push(out, kind, i, end);
                i = end;
            } else {
                i = end;
            }
            continue;
        }
        i += c.len_utf8();
    }
    state
}

fn classify(word: &str, after: &str, spec: &Spec, _lang: Lang) -> Option<Kind> {
    if spec.ident_colon_key {
        if let Some(rest) = after.strip_prefix(':') {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                return Some(Kind::Key);
            }
        }
    }
    let lowered;
    let word_cmp = if spec.nocase {
        lowered = word.to_lowercase();
        lowered.as_str()
    } else {
        word
    };
    if spec.at_rules && word.starts_with('@') {
        return Some(Kind::Keyword);
    }
    if spec.keywords.contains(&word_cmp) {
        return Some(Kind::Keyword);
    }
    if spec.constants.contains(&word_cmp) {
        return Some(Kind::Constant);
    }
    if spec.rust_macros && after.starts_with('!') && !after.starts_with("!=") {
        return Some(Kind::Function);
    }
    if after.trim_start().starts_with('(') {
        let capital = word.chars().next().is_some_and(char::is_uppercase);
        return Some(if spec.ctor_types && capital {
            Kind::Type
        } else {
            Kind::Function
        });
    }
    if spec.capital_types && word.chars().next().is_some_and(char::is_uppercase) {
        return Some(Kind::Type);
    }
    None
}

// ---- TOML / INI / .env ---------------------------------------------------------

fn ini_line(line: &str, state: State, spec: &Spec, out: &mut Vec<Token>) -> State {
    if state != State::Normal {
        return scan(line, 0, state, spec, Lang::Toml, out);
    }
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if trimmed.starts_with('[') {
        let body = trimmed.trim_end();
        let end = body
            .find(['#', ';'])
            .map_or(body.len(), |p| body[..p].trim_end().len());
        push(out, Kind::Type, lead, lead + end);
        return scan(line, lead + end, state, spec, Lang::Toml, out);
    }
    if let Some(eq) = trimmed.find('=') {
        let key = trimmed[..eq].trim_end();
        if !key.is_empty() && !key.starts_with('#') && !key.starts_with(';') {
            push(out, Kind::Key, lead, lead + key.len());
            return scan(line, lead + eq + 1, state, spec, Lang::Toml, out);
        }
    }
    scan(line, 0, state, spec, Lang::Toml, out)
}

// ---- Markdown ------------------------------------------------------------------

fn markdown_line(line: &str, state: State, out: &mut Vec<Token>) -> State {
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    let is_fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
    if state == State::Fence {
        if is_fence {
            push(out, Kind::Comment, 0, line.len());
            return State::Normal;
        }
        push(out, Kind::String, 0, line.len());
        return State::Fence;
    }
    if is_fence {
        push(out, Kind::Comment, 0, line.len());
        return State::Fence;
    }
    if trimmed.starts_with('#') {
        push(out, Kind::Keyword, lead, line.len());
        return State::Normal;
    }
    if trimmed.starts_with('>') {
        push(out, Kind::Comment, lead, line.len());
        return State::Normal;
    }
    let mut from = 0;
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        push(out, Kind::Keyword, lead, lead + 1);
        from = lead + 1;
    } else if digits > 0 && trimmed[digits..].starts_with(". ") {
        push(out, Kind::Keyword, lead, lead + digits + 1);
        from = lead + digits + 1;
    }
    // Inline `code` spans.
    let mut i = from;
    while let Some(open) = line[i..].find('`') {
        let start = i + open;
        match line[start + 1..].find('`') {
            Some(close) => {
                push(out, Kind::String, start, start + close + 2);
                i = start + close + 2;
            }
            None => break,
        }
    }
    State::Normal
}

// ---- HTML / XML ----------------------------------------------------------------

fn html_line(line: &str, mut state: State, out: &mut Vec<Token>) -> State {
    let mut i = 0;
    while i < line.len() {
        match state {
            State::Block(close) => match line[i..].find(close) {
                Some(p) => {
                    push(out, Kind::Comment, i, i + p + close.len());
                    i += p + close.len();
                    state = State::Normal;
                }
                None => {
                    push(out, Kind::Comment, i, line.len());
                    return state;
                }
            },
            State::Tag => {
                let rest = &line[i..];
                let c = rest.chars().next().unwrap_or(' ');
                if rest.starts_with("/>") {
                    push(out, Kind::Keyword, i, i + 2);
                    i += 2;
                    state = State::Normal;
                } else if c == '>' {
                    push(out, Kind::Keyword, i, i + 1);
                    i += 1;
                    state = State::Normal;
                } else if c == '"' || c == '\'' {
                    let (end, _) = string_end(line, i + 1, c, false);
                    push(out, Kind::String, i, end);
                    i = end;
                } else if c.is_alphabetic() || c == '_' || c == ':' || c == '@' {
                    let mut end = i + c.len_utf8();
                    while let Some(n) = line[end..].chars().next() {
                        if n.is_alphanumeric() || matches!(n, '_' | '-' | ':' | '.' | '@') {
                            end += n.len_utf8();
                        } else {
                            break;
                        }
                    }
                    push(out, Kind::Key, i, end);
                    i = end;
                } else {
                    i += c.len_utf8();
                }
            }
            _ => match line[i..].find('<') {
                None => return state,
                Some(p) => {
                    let start = i + p;
                    let rest = &line[start..];
                    if rest.starts_with("<!--") {
                        match line[start + 4..].find("-->") {
                            Some(q) => {
                                push(out, Kind::Comment, start, start + 4 + q + 3);
                                i = start + 4 + q + 3;
                                state = State::Normal;
                            }
                            None => {
                                push(out, Kind::Comment, start, line.len());
                                return state;
                            }
                        }
                    } else {
                        let next = rest[1..].chars().next();
                        if next.is_some_and(|n| n.is_alphabetic() || matches!(n, '/' | '!' | '?')) {
                            let mut end = start + 1;
                            while let Some(n) = line[end..].chars().next() {
                                if n.is_alphanumeric()
                                    || matches!(n, '/' | '!' | '?' | '-' | ':' | '_')
                                {
                                    end += n.len_utf8();
                                } else {
                                    break;
                                }
                            }
                            push(out, Kind::Keyword, start, end);
                            i = end;
                            state = State::Tag;
                        } else {
                            i = start + 1;
                        }
                    }
                }
            },
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    fn kinds(lang: Lang, text: &str) -> Vec<Vec<(Kind, String)>> {
        let ls = lines(text);
        highlight(lang, &ls)
            .into_iter()
            .zip(&ls)
            .map(|(toks, l)| {
                toks.into_iter()
                    .map(|t| (t.kind, l[t.start..t.end].to_string()))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn language_detection() {
        assert_eq!(lang_for(Path::new("a/main.rs")), Lang::Rust);
        assert_eq!(lang_for(Path::new("Cargo.lock")), Lang::Toml);
        assert_eq!(lang_for(Path::new("x.blade.php")), Lang::Html);
        assert_eq!(lang_for(Path::new("User.php")), Lang::Php);
        assert_eq!(lang_for(Path::new("Dockerfile")), Lang::Shell);
        assert_eq!(lang_for(Path::new(".env.local")), Lang::Toml);
        assert_eq!(lang_for(Path::new("notes.txt")), Lang::Plain);
        assert_eq!(lang_for(Path::new("A.JSON")), Lang::Json);
    }

    #[test]
    fn rust_tokens() {
        let t = kinds(
            Lang::Rust,
            "fn main() { let x = \"hi\"; println!(\"{}\", 42); } // done",
        );
        let flat: Vec<_> = t[0].iter().map(|(k, s)| (*k, s.as_str())).collect();
        assert!(flat.contains(&(Kind::Keyword, "fn")));
        assert!(flat.contains(&(Kind::Function, "main")));
        assert!(flat.contains(&(Kind::Keyword, "let")));
        assert!(flat.contains(&(Kind::String, "\"hi\"")));
        assert!(flat.contains(&(Kind::Function, "println!")));
        assert!(flat.contains(&(Kind::Number, "42")));
        assert!(flat.contains(&(Kind::Comment, "// done")));
    }

    #[test]
    fn identifiers_containing_keywords_are_not_highlighted() {
        let t = kinds(Lang::Rust, "let letter = format;");
        let words: Vec<_> = t[0].iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(words, ["let"]);
    }

    #[test]
    fn block_comments_span_lines() {
        let t = kinds(Lang::C, "int a; /* start\nmiddle\nend */ int b;");
        assert_eq!(t[1], vec![(Kind::Comment, "middle".to_string())]);
        assert_eq!(t[2][0], (Kind::Comment, "end */".to_string()));
        assert!(t[2].contains(&(Kind::Keyword, "int".to_string())));
    }

    #[test]
    fn python_triple_quotes_span_lines() {
        let t = kinds(Lang::Python, "x = \"\"\"doc\nmore\"\"\"\ny = 1");
        assert_eq!(t[1], vec![(Kind::String, "more\"\"\"".to_string())]);
        assert!(t[2].contains(&(Kind::Number, "1".to_string())));
    }

    #[test]
    fn json_keys_differ_from_values() {
        let t = kinds(Lang::Json, "{\"name\": \"flux\", \"n\": 3, \"ok\": true}");
        assert_eq!(t[0][0], (Kind::Key, "\"name\"".to_string()));
        assert_eq!(t[0][1], (Kind::String, "\"flux\"".to_string()));
        assert!(t[0].contains(&(Kind::Number, "3".to_string())));
        assert!(t[0].contains(&(Kind::Constant, "true".to_string())));
    }

    #[test]
    fn toml_sections_and_keys() {
        let t = kinds(
            Lang::Toml,
            "[package]\nname = \"flux\" # c\nversion = \"0.1.0\"",
        );
        assert_eq!(t[0], vec![(Kind::Type, "[package]".to_string())]);
        assert_eq!(t[1][0], (Kind::Key, "name".to_string()));
        assert!(t[1].contains(&(Kind::String, "\"flux\"".to_string())));
        assert!(t[1].contains(&(Kind::Comment, "# c".to_string())));
    }

    #[test]
    fn yaml_keys() {
        let t = kinds(Lang::Yaml, "name: flux\nlist:\n  - a: 1");
        assert_eq!(t[0][0], (Kind::Key, "name".to_string()));
        assert_eq!(t[1][0], (Kind::Key, "list".to_string()));
        assert!(t[2].contains(&(Kind::Key, "a".to_string())));
    }

    #[test]
    fn markdown_structure() {
        let t = kinds(
            Lang::Markdown,
            "# Title\n- item with `code`\n```rust\nlet x = 1;\n```\ntext",
        );
        assert_eq!(t[0][0].0, Kind::Keyword);
        assert_eq!(t[1][0], (Kind::Keyword, "-".to_string()));
        assert!(t[1].contains(&(Kind::String, "`code`".to_string())));
        assert_eq!(t[2][0].0, Kind::Comment);
        assert_eq!(t[3][0].0, Kind::String);
        assert_eq!(t[4][0].0, Kind::Comment);
        assert!(t[5].is_empty());
    }

    #[test]
    fn php_variables_and_html_tags() {
        let t = kinds(Lang::Php, "$user = new User($id); // hi");
        assert!(t[0].contains(&(Kind::Variable, "$user".to_string())));
        assert!(t[0].contains(&(Kind::Keyword, "new".to_string())));
        assert!(t[0].contains(&(Kind::Type, "User".to_string())));
        let h = kinds(Lang::Html, "<div class=\"a\">text</div> <!-- c -->");
        assert_eq!(h[0][0], (Kind::Keyword, "<div".to_string()));
        assert!(h[0].contains(&(Kind::Key, "class".to_string())));
        assert!(h[0].contains(&(Kind::String, "\"a\"".to_string())));
        assert!(h[0].contains(&(Kind::Comment, "<!-- c -->".to_string())));
    }

    #[test]
    fn shell_variables_and_comments() {
        let t = kinds(Lang::Shell, "echo \"$HOME\" # note\nexport PATH=$PATH:/bin");
        assert!(t[0].contains(&(Kind::Comment, "# note".to_string())));
        assert!(t[1].contains(&(Kind::Keyword, "export".to_string())));
        assert!(t[1].contains(&(Kind::Variable, "$PATH".to_string())));
    }

    #[test]
    fn tokens_are_ordered_and_on_char_boundaries() {
        let src = "let s = \"日本語\"; // コメント\nfn é() {}";
        for lang in [
            Lang::Rust,
            Lang::Python,
            Lang::Php,
            Lang::Html,
            Lang::Markdown,
            Lang::Toml,
            Lang::Yaml,
        ] {
            let ls = lines(src);
            for (line, toks) in ls.iter().zip(highlight(lang, &ls)) {
                let mut last = 0;
                for t in toks {
                    assert!(t.start >= last && t.end > t.start && t.end <= line.len());
                    assert!(line.is_char_boundary(t.start) && line.is_char_boundary(t.end));
                    last = t.end;
                }
            }
        }
    }

    #[test]
    fn never_panics_on_odd_input() {
        let nasty = [
            "", "\"", "'''", "/*", "<", "<!--", "$", "${", "[", "=", "#", "`", "\\", "—",
            "<a b='c", "```",
        ];
        for lang in [
            Lang::Rust,
            Lang::Python,
            Lang::JavaScript,
            Lang::Json,
            Lang::Toml,
            Lang::Yaml,
            Lang::Markdown,
            Lang::Shell,
            Lang::C,
            Lang::Php,
            Lang::Html,
            Lang::Css,
            Lang::Sql,
            Lang::Lua,
            Lang::Go,
        ] {
            let ls: Vec<String> = nasty.iter().map(|s| s.to_string()).collect();
            let _ = highlight(lang, &ls);
        }
    }
}

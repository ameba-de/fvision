//! Syntax highlighting primitives shared by editors and themes.

use super::{Color, TextEmphasis, ThemeMode};
use std::fmt;

/// A standard fallback role for syntax-highlighted text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxRole {
    Text,
    Keyword,
    TypeName,
    Function,
    Variable,
    String,
    Number,
    Comment,
    Operator,
    Punctuation,
    Delimiter,
}

/// A portable color intention resolved by the active theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxAccent {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
    Gray,
}

/// A theme-aware foreground hint for syntax styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxColorHint {
    Inherit,
    Role(SyntaxRole),
    Accent(SyntaxAccent),
    Color(Color),
}

/// A custom open syntax scope such as `rust.keyword.class`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SyntaxScope(String);

impl SyntaxScope {
    #[must_use]
    pub fn new(scope: impl Into<String>) -> Self {
        Self(scope.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for SyntaxScope {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for SyntaxScope {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for SyntaxScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A tokenizer state carried from one line to the next.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum SyntaxState {
    #[default]
    Normal,
    Named(String),
}

impl SyntaxState {
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self::Named(name.into())
    }
}

/// One highlighted range within a single logical editor line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxTokenSpan {
    pub start: usize,
    pub end: usize,
    pub scope: Option<SyntaxScope>,
    pub role: Option<SyntaxRole>,
    pub accent: Option<SyntaxAccent>,
    pub emphasis: TextEmphasis,
}

impl SyntaxTokenSpan {
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            scope: None,
            role: None,
            accent: None,
            emphasis: TextEmphasis::default(),
        }
    }

    #[must_use]
    pub fn role(mut self, role: SyntaxRole) -> Self {
        self.role = Some(role);
        self
    }

    #[must_use]
    pub fn scope(mut self, scope: impl Into<SyntaxScope>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    #[must_use]
    pub fn accent(mut self, accent: SyntaxAccent) -> Self {
        self.accent = Some(accent);
        self
    }

    #[must_use]
    pub const fn emphasis(mut self, emphasis: TextEmphasis) -> Self {
        self.emphasis = emphasis;
        self
    }
}

/// Tokenization result for one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxLineTokens {
    pub spans: Vec<SyntaxTokenSpan>,
    pub end_state: SyntaxState,
}

impl SyntaxLineTokens {
    #[must_use]
    pub fn new(spans: Vec<SyntaxTokenSpan>, end_state: SyntaxState) -> Self {
        Self { spans, end_state }
    }

    #[must_use]
    pub fn normal(spans: Vec<SyntaxTokenSpan>) -> Self {
        Self::new(spans, SyntaxState::Normal)
    }
}

/// Style intent for a custom syntax scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyntaxScopeStyle {
    pub foreground: SyntaxColorHint,
    pub selected_foreground: Option<SyntaxColorHint>,
    pub emphasis: TextEmphasis,
}

impl SyntaxScopeStyle {
    #[must_use]
    pub const fn new(foreground: SyntaxColorHint) -> Self {
        Self {
            foreground,
            selected_foreground: None,
            emphasis: TextEmphasis {
                bold: false,
                underline: false,
                reverse: false,
            },
        }
    }

    #[must_use]
    pub const fn with_selected_foreground(mut self, foreground: SyntaxColorHint) -> Self {
        self.selected_foreground = Some(foreground);
        self
    }

    #[must_use]
    pub const fn with_emphasis(mut self, emphasis: TextEmphasis) -> Self {
        self.emphasis = emphasis;
        self
    }
}

/// Theme-scoped override for a custom syntax scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxScopeStyleRule {
    pub scope: SyntaxScope,
    pub theme_mode: Option<ThemeMode>,
    pub style: SyntaxScopeStyle,
}

impl SyntaxScopeStyleRule {
    #[must_use]
    pub fn new(scope: impl Into<SyntaxScope>, style: SyntaxScopeStyle) -> Self {
        Self {
            scope: scope.into(),
            theme_mode: None,
            style,
        }
    }

    #[must_use]
    pub fn for_theme(
        scope: impl Into<SyntaxScope>,
        theme_mode: ThemeMode,
        style: SyntaxScopeStyle,
    ) -> Self {
        Self {
            scope: scope.into(),
            theme_mode: Some(theme_mode),
            style,
        }
    }
}

/// Clone support for boxed highlighters.
pub trait SyntaxHighlighterClone {
    fn clone_box(&self) -> Box<dyn SyntaxHighlighter>;
}

impl<T> SyntaxHighlighterClone for T
where
    T: SyntaxHighlighter + Clone + 'static,
{
    fn clone_box(&self) -> Box<dyn SyntaxHighlighter> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn SyntaxHighlighter> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// A stateful line tokenizer for editor syntax highlighting.
pub trait SyntaxHighlighter: SyntaxHighlighterClone + fmt::Debug + Send + Sync {
    fn initial_state(&self) -> SyntaxState {
        SyntaxState::Normal
    }

    fn tokenize_line(
        &self,
        line: &str,
        line_index: usize,
        start_state: &SyntaxState,
    ) -> SyntaxLineTokens;
}

/// Small dependency-free Rust-like highlighter used by examples and tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustLikeSyntaxHighlighter;

impl SyntaxHighlighter for RustLikeSyntaxHighlighter {
    fn tokenize_line(
        &self,
        line: &str,
        _line_index: usize,
        start_state: &SyntaxState,
    ) -> SyntaxLineTokens {
        rust_like_tokenize_line(line, start_state)
    }
}

fn rust_like_tokenize_line(line: &str, start_state: &SyntaxState) -> SyntaxLineTokens {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut spans = Vec::new();
    let mut index = 0;
    let mut in_block_comment =
        matches!(start_state, SyntaxState::Named(name) if name == "block-comment");

    while index < chars.len() {
        let byte = byte_at(&chars, line, index);

        if in_block_comment {
            if let Some(offset) = line[byte..].find("*/") {
                let end = char_index_for_byte(line, byte + offset + 2);
                spans.push(
                    SyntaxTokenSpan::new(index, end)
                        .scope("rust.comment.block")
                        .role(SyntaxRole::Comment)
                        .accent(SyntaxAccent::Gray),
                );
                index = end;
                in_block_comment = false;
            } else {
                spans.push(
                    SyntaxTokenSpan::new(index, chars.len())
                        .scope("rust.comment.block")
                        .role(SyntaxRole::Comment)
                        .accent(SyntaxAccent::Gray),
                );
                return SyntaxLineTokens::new(spans, SyntaxState::named("block-comment"));
            }
            continue;
        }

        if line[byte..].starts_with("//") {
            spans.push(
                SyntaxTokenSpan::new(index, chars.len())
                    .scope("rust.comment.line")
                    .role(SyntaxRole::Comment)
                    .accent(SyntaxAccent::Gray),
            );
            break;
        }

        if line[byte..].starts_with("/*") {
            if let Some(offset) = line[byte + 2..].find("*/") {
                let end = char_index_for_byte(line, byte + 2 + offset + 2);
                spans.push(
                    SyntaxTokenSpan::new(index, end)
                        .scope("rust.comment.block")
                        .role(SyntaxRole::Comment)
                        .accent(SyntaxAccent::Gray),
                );
                index = end;
            } else {
                spans.push(
                    SyntaxTokenSpan::new(index, chars.len())
                        .scope("rust.comment.block")
                        .role(SyntaxRole::Comment)
                        .accent(SyntaxAccent::Gray),
                );
                return SyntaxLineTokens::new(spans, SyntaxState::named("block-comment"));
            }
            continue;
        }

        let ch = chars[index].1;
        if ch == '"' {
            let mut end = index + 1;
            let mut escaped = false;
            while end < chars.len() {
                let current = chars[end].1;
                if escaped {
                    escaped = false;
                } else if current == '\\' {
                    escaped = true;
                } else if current == '"' {
                    end += 1;
                    break;
                }
                end += 1;
            }
            spans.push(
                SyntaxTokenSpan::new(index, end)
                    .scope("rust.string.quoted")
                    .role(SyntaxRole::String)
                    .accent(SyntaxAccent::Orange),
            );
            index = end;
            continue;
        }

        if ch.is_ascii_digit() {
            let end = consume_while(&chars, index, |candidate| {
                candidate.is_ascii_alphanumeric() || candidate == '_' || candidate == '.'
            });
            spans.push(
                SyntaxTokenSpan::new(index, end)
                    .scope("rust.number")
                    .role(SyntaxRole::Number)
                    .accent(SyntaxAccent::Purple),
            );
            index = end;
            continue;
        }

        if is_identifier_start(ch) {
            let end = consume_while(&chars, index, is_identifier_continue);
            let word = &line[byte..byte_at(&chars, line, end)];
            if is_rust_like_keyword(word) {
                spans.push(
                    SyntaxTokenSpan::new(index, end)
                        .scope(format!("rust.keyword.{word}"))
                        .role(SyntaxRole::Keyword)
                        .accent(SyntaxAccent::Yellow),
                );
            } else if ch.is_ascii_uppercase() {
                spans.push(
                    SyntaxTokenSpan::new(index, end)
                        .scope("rust.type")
                        .role(SyntaxRole::TypeName)
                        .accent(SyntaxAccent::Cyan),
                );
            }
            index = end;
            continue;
        }

        if "{}[]();,.".contains(ch) {
            spans.push(
                SyntaxTokenSpan::new(index, index + 1)
                    .scope("rust.delimiter")
                    .role(SyntaxRole::Delimiter)
                    .accent(SyntaxAccent::Gray),
            );
        } else if "+-*/=%!<>|&^:?".contains(ch) {
            spans.push(
                SyntaxTokenSpan::new(index, index + 1)
                    .scope("rust.operator")
                    .role(SyntaxRole::Operator)
                    .accent(SyntaxAccent::Gray),
            );
        }
        index += 1;
    }

    SyntaxLineTokens::normal(spans)
}

fn byte_at(chars: &[(usize, char)], line: &str, char_index: usize) -> usize {
    chars
        .get(char_index)
        .map(|(byte, _)| *byte)
        .unwrap_or(line.len())
}

fn char_index_for_byte(line: &str, byte_index: usize) -> usize {
    line[..byte_index.min(line.len())].chars().count()
}

fn consume_while(chars: &[(usize, char)], start: usize, predicate: impl Fn(char) -> bool) -> usize {
    let mut end = start;
    while end < chars.len() && predicate(chars[end].1) {
        end += 1;
    }
    end
}

const fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

const fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}

fn is_rust_like_keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
    )
}

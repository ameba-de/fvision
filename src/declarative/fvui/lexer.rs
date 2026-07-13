use super::{Diagnostic, SourceFile, Span};

/// One lexical token with its exact source range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Tokens of the portable `.fvui` grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Identifier(String),
    Integer(i64),
    String(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
    Less,
    Greater,
    Comma,
    Dot,
    Colon,
    Semicolon,
    Question,
    At,
    Equal,
    TwoWay,
    FatArrow,
    Bang,
    Minus,
    Star,
    Slash,
    Percent,
    Plus,
    LessEqual,
    GreaterEqual,
    EqualEqual,
    BangEqual,
    AndAnd,
    OrOr,
    Eof,
}

impl TokenKind {
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Identifier(_) => "identifier",
            Self::Integer(_) => "integer",
            Self::String(_) => "string",
            Self::LBrace => "`{`",
            Self::RBrace => "`}`",
            Self::LBracket => "`[`",
            Self::RBracket => "`]`",
            Self::LParen => "`(`",
            Self::RParen => "`)`",
            Self::Less => "`<`",
            Self::Greater => "`>`",
            Self::Comma => "`,`",
            Self::Dot => "`.`",
            Self::Colon => "`:`",
            Self::Semicolon => "`;`",
            Self::Question => "`?`",
            Self::At => "`@`",
            Self::Equal => "`=`",
            Self::TwoWay => "`<=>`",
            Self::FatArrow => "`=>`",
            Self::Bang => "`!`",
            Self::Minus => "`-`",
            Self::Star => "`*`",
            Self::Slash => "`/`",
            Self::Percent => "`%`",
            Self::Plus => "`+`",
            Self::LessEqual => "`<=`",
            Self::GreaterEqual => "`>=`",
            Self::EqualEqual => "`==`",
            Self::BangEqual => "`!=`",
            Self::AndAnd => "`&&`",
            Self::OrOr => "`||`",
            Self::Eof => "end of source",
        }
    }
}

/// Recoverable lexer result.
#[derive(Debug, Clone)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Lexes one source without stopping after the first malformed token.
#[must_use]
pub fn lex(source: &SourceFile) -> LexOutput {
    Lexer::new(source).run()
}

struct Lexer<'a> {
    source: &'a SourceFile,
    offset: usize,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a SourceFile) -> Self {
        Self {
            source,
            offset: 0,
            diagnostics: Vec::new(),
        }
    }

    fn run(mut self) -> LexOutput {
        let mut tokens = Vec::new();
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.bump();
                continue;
            }
            if ch == '#' || (ch == '/' && self.peek_second() == Some('/')) {
                self.skip_comment();
                continue;
            }
            let start = self.offset;
            let kind = match ch {
                '{' => self.one(TokenKind::LBrace),
                '}' => self.one(TokenKind::RBrace),
                '[' => self.one(TokenKind::LBracket),
                ']' => self.one(TokenKind::RBracket),
                '(' => self.one(TokenKind::LParen),
                ')' => self.one(TokenKind::RParen),
                ',' => self.one(TokenKind::Comma),
                '.' => self.one(TokenKind::Dot),
                ':' => self.one(TokenKind::Colon),
                ';' => self.one(TokenKind::Semicolon),
                '?' => self.one(TokenKind::Question),
                '@' => self.one(TokenKind::At),
                '-' => self.one(TokenKind::Minus),
                '*' => self.one(TokenKind::Star),
                '/' => self.one(TokenKind::Slash),
                '%' => self.one(TokenKind::Percent),
                '+' => self.one(TokenKind::Plus),
                '<' if self.remaining().starts_with("<=>") => {
                    self.offset += 3;
                    TokenKind::TwoWay
                }
                '<' if self.remaining().starts_with("<=") => {
                    self.offset += 2;
                    TokenKind::LessEqual
                }
                '<' => self.one(TokenKind::Less),
                '>' if self.remaining().starts_with(">=") => {
                    self.offset += 2;
                    TokenKind::GreaterEqual
                }
                '>' => self.one(TokenKind::Greater),
                '=' if self.remaining().starts_with("=>") => {
                    self.offset += 2;
                    TokenKind::FatArrow
                }
                '=' if self.remaining().starts_with("==") => {
                    self.offset += 2;
                    TokenKind::EqualEqual
                }
                '=' => self.one(TokenKind::Equal),
                '!' if self.remaining().starts_with("!=") => {
                    self.offset += 2;
                    TokenKind::BangEqual
                }
                '!' => self.one(TokenKind::Bang),
                '&' if self.remaining().starts_with("&&") => {
                    self.offset += 2;
                    TokenKind::AndAnd
                }
                '|' if self.remaining().starts_with("||") => {
                    self.offset += 2;
                    TokenKind::OrOr
                }
                '"' => self.string(start),
                ch if ch.is_ascii_digit() => self.integer(start),
                ch if ch.is_ascii_alphabetic() || ch == '_' => self.identifier(),
                _ => {
                    self.bump();
                    self.diagnostics.push(Diagnostic::error(
                        "unexpected-character",
                        self.span(start),
                        format!("unexpected character `{ch}`"),
                    ));
                    continue;
                }
            };
            tokens.push(Token {
                kind,
                span: self.span(start),
            });
        }
        let eof = Span::new(self.source.id(), self.offset, self.offset);
        tokens.push(Token {
            kind: TokenKind::Eof,
            span: eof,
        });
        LexOutput {
            tokens,
            diagnostics: self.diagnostics,
        }
    }

    fn remaining(&self) -> &str {
        &self.source.text()[self.offset..]
    }

    fn peek(&self) -> Option<char> {
        self.remaining().chars().next()
    }

    fn peek_second(&self) -> Option<char> {
        self.remaining().chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.offset += ch.len_utf8();
        Some(ch)
    }

    fn one(&mut self, kind: TokenKind) -> TokenKind {
        self.bump();
        kind
    }

    fn span(&self, start: usize) -> Span {
        Span::new(self.source.id(), start, self.offset)
    }

    fn skip_comment(&mut self) {
        while let Some(ch) = self.bump() {
            if ch == '\n' {
                break;
            }
        }
    }

    fn identifier(&mut self) -> TokenKind {
        let start = self.offset;
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            self.bump();
        }
        TokenKind::Identifier(self.source.text()[start..self.offset].to_string())
    }

    fn integer(&mut self, start: usize) -> TokenKind {
        while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
            self.bump();
        }
        match self.source.text()[start..self.offset].parse::<i64>() {
            Ok(value) => TokenKind::Integer(value),
            Err(_) => {
                self.diagnostics.push(Diagnostic::error(
                    "integer-overflow",
                    self.span(start),
                    "integer literal is outside the signed 64-bit range",
                ));
                TokenKind::Integer(0)
            }
        }
    }

    fn string(&mut self, start: usize) -> TokenKind {
        self.bump();
        let mut value = String::new();
        while let Some(ch) = self.bump() {
            match ch {
                '"' => return TokenKind::String(value),
                '\\' => self.string_escape(start, &mut value),
                '\n' | '\r' => {
                    self.diagnostics.push(Diagnostic::error(
                        "unterminated-string",
                        self.span(start),
                        "string literal reaches the end of a line",
                    ));
                    return TokenKind::String(value);
                }
                other => value.push(other),
            }
        }
        self.diagnostics.push(Diagnostic::error(
            "unterminated-string",
            self.span(start),
            "string literal reaches the end of the source",
        ));
        TokenKind::String(value)
    }

    fn string_escape(&mut self, string_start: usize, value: &mut String) {
        let escape_start = self.offset.saturating_sub(1);
        let Some(ch) = self.bump() else {
            return;
        };
        match ch {
            'n' => value.push('\n'),
            'r' => value.push('\r'),
            't' => value.push('\t'),
            '0' => value.push('\0'),
            '\\' => value.push('\\'),
            '"' => value.push('"'),
            'u' if self.peek() == Some('{') => {
                self.bump();
                let digits_start = self.offset;
                while self.peek().is_some_and(|next| next.is_ascii_hexdigit()) {
                    self.bump();
                }
                let digits = &self.source.text()[digits_start..self.offset];
                let closed = self.peek() == Some('}');
                if closed {
                    self.bump();
                }
                let scalar = u32::from_str_radix(digits, 16)
                    .ok()
                    .and_then(char::from_u32);
                if !closed || digits.is_empty() || scalar.is_none() {
                    self.diagnostics.push(Diagnostic::error(
                        "invalid-unicode-escape",
                        self.span(escape_start),
                        "Unicode escape must contain one valid scalar value",
                    ));
                } else if let Some(scalar) = scalar {
                    value.push(scalar);
                }
            }
            _ => self.diagnostics.push(Diagnostic::error(
                "unknown-escape",
                self.span(escape_start),
                format!("unknown string escape `\\{ch}`"),
            )),
        }
        if self.offset < string_start {
            self.offset = string_start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declarative::fvui::SourceTable;

    fn tokenize(source: &str) -> LexOutput {
        let mut sources = SourceTable::new();
        let id = sources.add("test.fvui", source);
        lex(sources.get(id).unwrap())
    }

    #[test]
    fn lexes_portable_tokens_and_unicode_strings() {
        let output = tokenize("name <=> \"Grüße \\u{1f600}\" && count >= 2;");
        assert!(output.diagnostics.is_empty());
        assert!(
            output
                .tokens
                .iter()
                .any(|token| token.kind == TokenKind::TwoWay)
        );
        assert!(
            output
                .tokens
                .iter()
                .any(|token| { token.kind == TokenKind::String("Grüße 😀".to_string()) })
        );
    }

    #[test]
    fn reports_bad_tokens_without_stopping() {
        let output = tokenize("\"\\q\" § next");
        assert_eq!(output.diagnostics.len(), 2);
        assert!(
            output
                .tokens
                .iter()
                .any(|token| { token.kind == TokenKind::Identifier("next".to_string()) })
        );
    }
}

//! Portable `.fvui` source frontend and normalized runtime model.
//!
//! This module is the language-neutral path shared conceptually by every
//! FVision port. It deliberately keeps source parsing and semantic analysis
//! separate from Rust widget construction.

mod compiler;
mod control_schema;
mod diagnostic;
mod lexer;
mod limits;
mod model;
mod normalized;
mod parser;
mod resolver;
pub(crate) mod retained;
mod source;
mod span;
mod syntax;
mod value;

pub use compiler::{FrontendOutput, compile};
pub use control_schema::*;
pub use diagnostic::{Diagnostic, DiagnosticCategory, DiagnosticSeverity, RelatedSpan};
pub use lexer::{LexOutput, Token, TokenKind, lex};
pub use limits::{
    MAX_COMPONENT_EXPANSION_DEPTH, MAX_CONTROL_DEPTH, MAX_IMPORT_DEPTH, MAX_SOURCE_COUNT,
    MAX_SYNTAX_NESTING,
};
pub use model::*;
pub use normalized::*;
pub use parser::{ParseOutput, parse};
pub use resolver::{FileSourceResolver, MemorySourceResolver, SourceResolver};
pub use retained::*;
pub use semantic::{AnalysisOutput, analyze};
pub use source::{SourceFile, SourceTable};
pub use span::{SourceId, SourceLocation, Span};
pub use syntax::*;
pub use value::*;
mod semantic;

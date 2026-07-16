use std::mem;

use super::{
    ActionDecl, BinaryOperator, BindingKind, ComponentDecl, ConditionalNode, ControlNode,
    Diagnostic, Document, EnumDecl, EventBinding, EventHandler, Expression, FormAction, FormField,
    FormNode, ImportDecl, LexOutput, MAX_SYNTAX_NESTING, Name, Node, NodeMember, PropertyBinding,
    PropertyDecl, PropertyDirection, QualifiedName, RecordDecl, RecordField, SourceFile, Span,
    Token, TokenKind, TypeRef, UiDecl, UnaryOperator, lex,
};

/// Recoverable parser output for one source.
#[derive(Debug, Clone)]
pub struct ParseOutput {
    pub document: Option<Document>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses one canonical `.fvui` source.
#[must_use]
pub fn parse(source: &SourceFile) -> ParseOutput {
    let LexOutput {
        tokens,
        mut diagnostics,
    } = lex(source);
    if let Some(diagnostic) = delimiter_nesting_diagnostic(&tokens) {
        diagnostics.push(diagnostic);
        return ParseOutput {
            document: None,
            diagnostics,
        };
    }
    Parser::new(tokens, diagnostics).document()
}

fn delimiter_nesting_diagnostic(tokens: &[Token]) -> Option<Diagnostic> {
    let mut depth = 0usize;
    for token in tokens {
        match token.kind {
            TokenKind::LBrace | TokenKind::LBracket | TokenKind::LParen => {
                depth += 1;
                if depth > MAX_SYNTAX_NESTING {
                    return Some(Diagnostic::error(
                        "syntax-nesting-limit",
                        token.span,
                        format!(".fvui syntax nesting exceeds the limit of {MAX_SYNTAX_NESTING}"),
                    ));
                }
            }
            TokenKind::RBrace | TokenKind::RBracket | TokenKind::RParen => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }
    None
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    diagnostics: Vec<Diagnostic>,
    lexical_diagnostic_count: usize,
    recursion_depth: usize,
    nesting_diagnostic: Option<Diagnostic>,
}

impl Parser {
    fn new(tokens: Vec<Token>, diagnostics: Vec<Diagnostic>) -> Self {
        let lexical_diagnostic_count = diagnostics.len();
        Self {
            tokens,
            index: 0,
            diagnostics,
            lexical_diagnostic_count,
            recursion_depth: 0,
            nesting_diagnostic: None,
        }
    }

    fn document(mut self) -> ParseOutput {
        let start = self.current().span;
        let mut version = 0;
        let mut version_span = start;
        if self.take_keyword("fvui").is_none() {
            self.error_here("missing-version", "source must start with `fvui 1;`");
        } else if let Some(token) = self.take_integer() {
            version_span = token.span;
            if let TokenKind::Integer(value) = token.kind {
                version = value;
                if value != 1 {
                    self.diagnostics.push(Diagnostic::error(
                        "unsupported-version",
                        token.span,
                        format!("unsupported .fvui version {value}"),
                    ));
                }
            }
            self.expect_symbol(TokenKind::Semicolon);
        } else {
            self.error_here("expected-version", "expected integer language version");
            self.synchronize_top_level();
        }

        let mut imports = Vec::new();
        let mut enums = Vec::new();
        let mut records = Vec::new();
        let mut components = Vec::new();
        let mut root = None;
        while !self.at_symbol(&TokenKind::Eof) {
            if self.at_keyword("import") {
                if let Some(value) = self.import_decl() {
                    imports.push(value);
                }
            } else if self.at_keyword("enum") {
                if let Some(value) = self.enum_decl() {
                    enums.push(value);
                }
            } else if self.at_keyword("record") {
                if let Some(value) = self.record_decl() {
                    records.push(value);
                }
            } else if self.at_keyword("component") {
                if let Some(value) = self.component_decl() {
                    components.push(value);
                }
            } else if self.at_keyword("ui") {
                let next = self.ui_decl();
                if root.is_some() {
                    self.diagnostics.push(Diagnostic::error(
                        "duplicate-root-ui",
                        next.span,
                        "a source may contain at most one root `ui` block",
                    ));
                } else {
                    root = Some(next);
                }
            } else {
                self.error_here(
                    "unexpected-top-level-item",
                    "expected import, enum, record, component, or ui declaration",
                );
                self.synchronize_top_level();
            }
        }
        let end = self.current().span;
        let document = Document {
            version,
            version_span,
            imports,
            enums,
            records,
            components,
            root,
            span: start.through(end),
        };
        if let Some(diagnostic) = self.nesting_diagnostic {
            self.diagnostics.truncate(self.lexical_diagnostic_count);
            self.diagnostics.push(diagnostic);
            ParseOutput {
                document: None,
                diagnostics: self.diagnostics,
            }
        } else {
            ParseOutput {
                document: Some(document),
                diagnostics: self.diagnostics,
            }
        }
    }

    fn import_decl(&mut self) -> Option<ImportDecl> {
        let start = self.take_keyword("import")?.span;
        self.expect_symbol(TokenKind::LBrace);
        let mut names = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            if let Some(name) = self.name() {
                names.push(name);
            }
            if self.take_symbol(&TokenKind::Comma).is_none() {
                break;
            }
        }
        self.expect_symbol(TokenKind::RBrace);
        self.expect_keyword("from");
        let path = self.take_string();
        let (path, path_span) = path
            .and_then(|token| match token.kind {
                TokenKind::String(value) => Some((value, token.span)),
                _ => None,
            })
            .unwrap_or_else(|| {
                self.error_here("expected-import-path", "expected import path string");
                (String::new(), self.current().span)
            });
        let end = self.expect_symbol(TokenKind::Semicolon).span;
        Some(ImportDecl {
            names,
            path,
            path_span,
            span: start.through(end),
        })
    }

    fn enum_decl(&mut self) -> Option<EnumDecl> {
        let start = self.take_keyword("enum")?.span;
        let name = self.name()?;
        self.expect_symbol(TokenKind::LBrace);
        let mut items = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            if let Some(item) = self.name() {
                items.push(item);
            }
            if self.take_symbol(&TokenKind::Comma).is_none() {
                break;
            }
        }
        let end = self.expect_symbol(TokenKind::RBrace).span;
        Some(EnumDecl {
            name,
            items,
            span: start.through(end),
        })
    }

    fn record_decl(&mut self) -> Option<RecordDecl> {
        let start = self.take_keyword("record")?.span;
        let name = self.name()?;
        self.expect_symbol(TokenKind::LBrace);
        let mut fields = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            let field_start = self.current().span;
            let Some(ty) = self.type_ref() else {
                self.synchronize_member();
                continue;
            };
            let Some(field_name) = self.name() else {
                self.synchronize_member();
                continue;
            };
            let end = self.expect_symbol(TokenKind::Semicolon).span;
            fields.push(RecordField {
                ty,
                name: field_name,
                span: field_start.through(end),
            });
        }
        let end = self.expect_symbol(TokenKind::RBrace).span;
        Some(RecordDecl {
            name,
            fields,
            span: start.through(end),
        })
    }

    fn component_decl(&mut self) -> Option<ComponentDecl> {
        let start = self.take_keyword("component")?.span;
        let name = self.name()?;
        self.expect_symbol(TokenKind::LBrace);
        let mut properties = Vec::new();
        let mut actions = Vec::new();
        let mut nodes = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            if self.starts_property() {
                if let Some(property) = self.property_decl() {
                    properties.push(property);
                }
            } else if self.at_keyword("action") {
                if let Some(action) = self.action_decl() {
                    actions.push(action);
                }
            } else if let Some(node) = self.node() {
                nodes.push(node);
            } else {
                self.synchronize_member();
            }
        }
        let end = self.expect_symbol(TokenKind::RBrace).span;
        Some(ComponentDecl {
            name,
            properties,
            actions,
            nodes,
            span: start.through(end),
        })
    }

    fn starts_property(&self) -> bool {
        self.at_keyword("in")
            || self.at_keyword("out")
            || self.at_keyword("private")
            || self.at_keyword("property")
    }

    fn property_decl(&mut self) -> Option<PropertyDecl> {
        let start = self.current().span;
        let direction = if self.take_keyword("in").is_some() {
            if self.take_symbol(&TokenKind::Minus).is_some() {
                self.expect_keyword("out");
                PropertyDirection::InOut
            } else {
                PropertyDirection::In
            }
        } else if self.take_keyword("out").is_some() {
            PropertyDirection::Out
        } else {
            let _ = self.take_keyword("private");
            PropertyDirection::Private
        };
        self.expect_keyword("property");
        self.expect_symbol(TokenKind::Less);
        let ty = self.type_ref()?;
        self.expect_symbol(TokenKind::Greater);
        let name = self.name()?;
        let default = self
            .take_symbol(&TokenKind::Equal)
            .map(|_| self.expression());
        let end = self.expect_symbol(TokenKind::Semicolon).span;
        Some(PropertyDecl {
            direction,
            ty,
            name,
            default,
            span: start.through(end),
        })
    }

    fn action_decl(&mut self) -> Option<ActionDecl> {
        let start = self.take_keyword("action")?.span;
        let name = self.name()?;
        self.expect_symbol(TokenKind::LParen);
        let mut parameters = Vec::new();
        while !self.at_symbol(&TokenKind::RParen) && !self.at_symbol(&TokenKind::Eof) {
            let parameter_start = self.current().span;
            let Some(ty) = self.type_ref() else {
                self.synchronize_arguments();
                break;
            };
            let Some(parameter_name) = self.name() else {
                self.synchronize_arguments();
                break;
            };
            let span = parameter_start.through(parameter_name.span);
            parameters.push(RecordField {
                ty,
                name: parameter_name,
                span,
            });
            if self.take_symbol(&TokenKind::Comma).is_none() {
                break;
            }
        }
        self.expect_symbol(TokenKind::RParen);
        let end = self.expect_symbol(TokenKind::Semicolon).span;
        Some(ActionDecl {
            name,
            parameters,
            span: start.through(end),
        })
    }

    fn ui_decl(&mut self) -> UiDecl {
        let start = self.take_keyword("ui").unwrap().span;
        let (nodes, end) = self.node_block();
        UiDecl {
            nodes,
            span: start.through(end),
        }
    }

    fn node_block(&mut self) -> (Vec<Node>, Span) {
        self.expect_symbol(TokenKind::LBrace);
        let mut nodes = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            if let Some(node) = self.node() {
                nodes.push(node);
            } else {
                self.synchronize_member();
            }
        }
        let end = self.expect_symbol(TokenKind::RBrace).span;
        (nodes, end)
    }

    fn node(&mut self) -> Option<Node> {
        if self.at_symbol(&TokenKind::At) {
            let start = self.advance().span;
            let child = self.expect_keyword("children").span;
            let end = self
                .take_symbol(&TokenKind::Semicolon)
                .map_or(child, |token| token.span);
            return Some(Node::ChildrenSlot(start.through(end)));
        }
        if self.at_keyword("when") {
            return Some(Node::Conditional(self.conditional_node()));
        }
        if self.at_keyword("form") {
            return self.form_node().map(Node::Form);
        }
        self.control_node().map(Node::Control)
    }

    fn conditional_node(&mut self) -> ConditionalNode {
        let start = self.take_keyword("when").unwrap().span;
        let condition = self.expression();
        let (when_true, mut end) = self.node_block();
        let when_false = if self.take_keyword("else").is_some() {
            let (nodes, false_end) = self.node_block();
            end = false_end;
            nodes
        } else {
            Vec::new()
        };
        ConditionalNode {
            condition,
            when_true,
            when_false,
            span: start.through(end),
        }
    }

    fn control_node(&mut self) -> Option<ControlNode> {
        let ty = self.qualified_name()?;
        let key = if matches!(self.current().kind, TokenKind::Identifier(_))
            && self.peek_is_symbol(1, &TokenKind::LBrace)
        {
            self.name()
        } else {
            None
        };
        self.expect_symbol(TokenKind::LBrace);
        let mut members = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            if self.at_keyword("on") {
                members.push(NodeMember::Event(self.event_binding()));
            } else if self.looks_like_property() {
                members.push(NodeMember::Property(self.property_binding()));
            } else if let Some(child) = self.node() {
                members.push(NodeMember::Child(child));
            } else {
                self.synchronize_member();
            }
        }
        let end = self.expect_symbol(TokenKind::RBrace).span;
        Some(ControlNode {
            span: ty.span.through(end),
            ty,
            key,
            members,
        })
    }

    fn looks_like_property(&self) -> bool {
        matches!(self.current().kind, TokenKind::Identifier(_))
            && (self.peek_is_symbol(1, &TokenKind::Colon)
                || self.peek_is_symbol(1, &TokenKind::TwoWay))
    }

    fn property_binding(&mut self) -> PropertyBinding {
        let name = self.name().unwrap();
        let kind = if self.take_symbol(&TokenKind::TwoWay).is_some() {
            BindingKind::TwoWay
        } else {
            self.expect_symbol(TokenKind::Colon);
            BindingKind::OneWay
        };
        let value = self.expression();
        let end = self.expect_symbol(TokenKind::Semicolon).span;
        PropertyBinding {
            span: name.span.through(end),
            name,
            kind,
            value,
        }
    }

    fn event_binding(&mut self) -> EventBinding {
        let start = self.take_keyword("on").unwrap().span;
        let name = self.name().unwrap_or_else(|| self.synthetic_name("event"));
        self.expect_symbol(TokenKind::Colon);
        if self.at_symbol(&TokenKind::LBrace) {
            let block_start = self.advance().span;
            self.diagnostics.push(Diagnostic::error(
                "unsupported-event-statement",
                block_start,
                "event handlers accept one action call or one local assignment, not a statement block",
            ));
            let mut depth = 1usize;
            let mut end = block_start;
            while depth > 0 && !self.at_symbol(&TokenKind::Eof) {
                let token = self.advance();
                end = token.span;
                match token.kind {
                    TokenKind::LBrace => depth += 1,
                    TokenKind::RBrace => depth -= 1,
                    _ => {}
                }
            }
            if let Some(token) = self.take_symbol(&TokenKind::Semicolon) {
                end = token.span;
            }
            return EventBinding {
                name,
                handler: EventHandler::Action(Expression::Error(block_start.through(end))),
                span: start.through(end),
            };
        }
        let target_or_action = self.expression();
        let handler = if self.take_symbol(&TokenKind::Equal).is_some() {
            let value = self.expression();
            EventHandler::Assignment {
                span: target_or_action.span().through(value.span()),
                target: target_or_action,
                value,
            }
        } else {
            EventHandler::Action(target_or_action)
        };
        if !self.at_symbol(&TokenKind::Semicolon) {
            self.diagnostics.push(Diagnostic::error(
                "unsupported-event-statement",
                self.current().span,
                "event handlers accept exactly one action call or one local assignment",
            ));
            while !self.at_symbol(&TokenKind::Semicolon) && !self.at_symbol(&TokenKind::Eof) {
                self.advance();
            }
        }
        let end = self.expect_symbol(TokenKind::Semicolon).span;
        EventBinding {
            name,
            handler,
            span: start.through(end),
        }
    }

    fn form_node(&mut self) -> Option<FormNode> {
        let start = self.take_keyword("form")?.span;
        let key = self.name()?;
        let title_token = self.take_string()?;
        let title = match title_token.kind {
            TokenKind::String(value) => value,
            _ => unreachable!(),
        };
        self.expect_symbol(TokenKind::LBrace);
        let mut fields = Vec::new();
        let mut actions = Vec::new();
        while !self.at_symbol(&TokenKind::RBrace) && !self.at_symbol(&TokenKind::Eof) {
            let kind = self.name()?;
            let item_start = kind.span;
            let item_key = self.name()?;
            self.expect_symbol(TokenKind::Colon);
            let label_token = self.take_string();
            let label = label_token
                .and_then(|token| match token.kind {
                    TokenKind::String(value) => Some(value),
                    _ => None,
                })
                .unwrap_or_default();
            if matches!(kind.text.as_str(), "default" | "action" | "cancel") {
                self.expect_symbol(TokenKind::FatArrow);
                let action = self.expression();
                let end = self.expect_symbol(TokenKind::Semicolon).span;
                actions.push(FormAction {
                    kind,
                    key: item_key,
                    label,
                    action,
                    span: item_start.through(end),
                });
            } else {
                let items = self
                    .take_symbol(&TokenKind::Equal)
                    .map(|_| self.expression());
                self.expect_symbol(TokenKind::TwoWay);
                let binding = self.expression();
                let end = self.expect_symbol(TokenKind::Semicolon).span;
                fields.push(FormField {
                    kind,
                    key: item_key,
                    label,
                    items,
                    binding,
                    span: item_start.through(end),
                });
            }
        }
        let end = self.expect_symbol(TokenKind::RBrace).span;
        Some(FormNode {
            key,
            title,
            fields,
            actions,
            span: start.through(end),
        })
    }

    fn type_ref(&mut self) -> Option<TypeRef> {
        if !self.enter_recursive_syntax() {
            self.advance();
            return None;
        }
        let value = self.type_ref_inner();
        self.leave_recursive_syntax();
        value
    }

    fn type_ref_inner(&mut self) -> Option<TypeRef> {
        if self.at_keyword("optional") || self.at_keyword("model") {
            let wrapper = self.advance();
            self.expect_symbol(TokenKind::Less);
            let inner = self.type_ref()?;
            let end = self.expect_symbol(TokenKind::Greater).span;
            let span = wrapper.span.through(end);
            return Some(if self.token_is_keyword(&wrapper, "optional") {
                TypeRef::Optional(Box::new(inner), span)
            } else {
                TypeRef::Model(Box::new(inner), span)
            });
        }
        self.qualified_name().map(TypeRef::Named)
    }

    fn expression(&mut self) -> Expression {
        self.expression_bp(0)
    }

    fn expression_bp(&mut self, minimum_bp: u8) -> Expression {
        if !self.enter_recursive_syntax() {
            let span = self.advance().span;
            return Expression::Error(span);
        }
        let value = self.expression_bp_inner(minimum_bp);
        self.leave_recursive_syntax();
        value
    }

    fn expression_bp_inner(&mut self, minimum_bp: u8) -> Expression {
        let mut left = self.prefix_expression();
        loop {
            if self.at_symbol(&TokenKind::LParen) {
                let start = left.span();
                self.advance();
                let mut arguments = Vec::new();
                while !self.at_symbol(&TokenKind::RParen) && !self.at_symbol(&TokenKind::Eof) {
                    arguments.push(self.expression());
                    if self.take_symbol(&TokenKind::Comma).is_none() {
                        break;
                    }
                }
                let end = self.expect_symbol(TokenKind::RParen).span;
                left = Expression::Call {
                    callee: Box::new(left),
                    arguments,
                    span: start.through(end),
                };
                continue;
            }
            if self.at_symbol(&TokenKind::LBracket) {
                let start = left.span();
                self.advance();
                let index = self.expression();
                let end = self.expect_symbol(TokenKind::RBracket).span;
                left = Expression::Index {
                    target: Box::new(left),
                    index: Box::new(index),
                    span: start.through(end),
                };
                continue;
            }
            if self.at_symbol(&TokenKind::Dot) {
                let start = left.span();
                self.advance();
                let field = self.name().unwrap_or_else(|| self.synthetic_name("field"));
                let span = start.through(field.span);
                left = Expression::Field {
                    target: Box::new(left),
                    field,
                    span,
                };
                continue;
            }
            if self.at_symbol(&TokenKind::Question) && minimum_bp == 0 {
                let start = left.span();
                self.advance();
                let when_true = self.expression();
                self.expect_symbol(TokenKind::Colon);
                let when_false = self.expression();
                let span = start.through(when_false.span());
                left = Expression::Conditional {
                    condition: Box::new(left),
                    when_true: Box::new(when_true),
                    when_false: Box::new(when_false),
                    span,
                };
                continue;
            }
            let Some((operator, left_bp, right_bp)) = self.binary_operator() else {
                break;
            };
            if left_bp < minimum_bp {
                break;
            }
            self.advance();
            let right = self.expression_bp(right_bp);
            let span = left.span().through(right.span());
            left = Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        left
    }

    fn enter_recursive_syntax(&mut self) -> bool {
        if self.recursion_depth > MAX_SYNTAX_NESTING {
            if self.nesting_diagnostic.is_none() {
                self.nesting_diagnostic = Some(Diagnostic::error(
                    "syntax-nesting-limit",
                    self.current().span,
                    format!(".fvui syntax nesting exceeds the limit of {MAX_SYNTAX_NESTING}"),
                ));
            }
            return false;
        }
        self.recursion_depth += 1;
        true
    }

    fn leave_recursive_syntax(&mut self) {
        self.recursion_depth -= 1;
    }

    fn prefix_expression(&mut self) -> Expression {
        let token = self.advance();
        match token.kind {
            TokenKind::Integer(value) => Expression::Integer(value, token.span),
            TokenKind::String(value) => Expression::String(value, token.span),
            TokenKind::Identifier(value) if value == "true" => Expression::Bool(true, token.span),
            TokenKind::Identifier(value) if value == "false" => Expression::Bool(false, token.span),
            TokenKind::Identifier(value) if value == "none" => Expression::None(token.span),
            TokenKind::Identifier(value) => {
                let first = Name {
                    text: value,
                    span: token.span,
                };
                let mut parts = vec![first];
                while self.take_symbol(&TokenKind::Dot).is_some() {
                    if let Some(name) = self.name() {
                        parts.push(name);
                    } else {
                        break;
                    }
                }
                let span = parts
                    .first()
                    .unwrap()
                    .span
                    .through(parts.last().unwrap().span);
                Expression::Reference(QualifiedName { parts, span })
            }
            TokenKind::Bang | TokenKind::Minus => {
                let operator = if matches!(token.kind, TokenKind::Bang) {
                    UnaryOperator::Not
                } else {
                    UnaryOperator::Negate
                };
                let value = self.expression_bp(17);
                let span = token.span.through(value.span());
                Expression::Unary {
                    operator,
                    value: Box::new(value),
                    span,
                }
            }
            TokenKind::LParen => {
                let value = self.expression();
                self.expect_symbol(TokenKind::RParen);
                value
            }
            TokenKind::LBracket => {
                let mut values = Vec::new();
                while !self.at_symbol(&TokenKind::RBracket) && !self.at_symbol(&TokenKind::Eof) {
                    values.push(self.expression());
                    if self.take_symbol(&TokenKind::Comma).is_none() {
                        break;
                    }
                }
                let end = self.expect_symbol(TokenKind::RBracket).span;
                Expression::Array(values, token.span.through(end))
            }
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    "expected-expression",
                    token.span,
                    format!("expected expression, found {}", token.kind.name()),
                ));
                Expression::Error(token.span)
            }
        }
    }

    fn binary_operator(&self) -> Option<(BinaryOperator, u8, u8)> {
        let value = match self.current().kind {
            TokenKind::Star => (BinaryOperator::Multiply, 15, 16),
            TokenKind::Slash => (BinaryOperator::Divide, 15, 16),
            TokenKind::Percent => (BinaryOperator::Remainder, 15, 16),
            TokenKind::Plus => (BinaryOperator::Add, 13, 14),
            TokenKind::Minus => (BinaryOperator::Subtract, 13, 14),
            TokenKind::Less => (BinaryOperator::Less, 11, 12),
            TokenKind::LessEqual => (BinaryOperator::LessEqual, 11, 12),
            TokenKind::Greater => (BinaryOperator::Greater, 11, 12),
            TokenKind::GreaterEqual => (BinaryOperator::GreaterEqual, 11, 12),
            TokenKind::EqualEqual => (BinaryOperator::Equal, 9, 10),
            TokenKind::BangEqual => (BinaryOperator::NotEqual, 9, 10),
            TokenKind::AndAnd => (BinaryOperator::And, 7, 8),
            TokenKind::OrOr => (BinaryOperator::Or, 5, 6),
            _ => return None,
        };
        Some(value)
    }

    fn qualified_name(&mut self) -> Option<QualifiedName> {
        let first = self.name()?;
        let mut parts = vec![first];
        while self.at_symbol(&TokenKind::Dot)
            && matches!(self.peek(1).kind, TokenKind::Identifier(_))
        {
            self.advance();
            if let Some(part) = self.name() {
                parts.push(part);
            }
        }
        let span = parts
            .first()
            .unwrap()
            .span
            .through(parts.last().unwrap().span);
        Some(QualifiedName { parts, span })
    }

    fn name(&mut self) -> Option<Name> {
        let token = self.advance();
        if let TokenKind::Identifier(text) = token.kind {
            Some(Name {
                text,
                span: token.span,
            })
        } else {
            self.diagnostics.push(Diagnostic::error(
                "expected-identifier",
                token.span,
                format!("expected identifier, found {}", token.kind.name()),
            ));
            None
        }
    }

    fn synthetic_name(&self, value: &str) -> Name {
        Name {
            text: value.to_string(),
            span: self.current().span,
        }
    }

    fn expect_keyword(&mut self, value: &str) -> Token {
        if let Some(token) = self.take_keyword(value) {
            token
        } else {
            let token = self.current().clone();
            self.diagnostics.push(Diagnostic::error(
                "expected-keyword",
                token.span,
                format!("expected `{value}`, found {}", token.kind.name()),
            ));
            token
        }
    }

    fn expect_symbol(&mut self, kind: TokenKind) -> Token {
        if let Some(token) = self.take_symbol(&kind) {
            token
        } else {
            let token = self.current().clone();
            self.diagnostics.push(Diagnostic::error(
                "expected-token",
                token.span,
                format!("expected {}, found {}", kind.name(), token.kind.name()),
            ));
            token
        }
    }

    fn take_keyword(&mut self, value: &str) -> Option<Token> {
        self.at_keyword(value).then(|| self.advance())
    }

    fn take_integer(&mut self) -> Option<Token> {
        matches!(self.current().kind, TokenKind::Integer(_)).then(|| self.advance())
    }

    fn take_string(&mut self) -> Option<Token> {
        matches!(self.current().kind, TokenKind::String(_)).then(|| self.advance())
    }

    fn take_symbol(&mut self, kind: &TokenKind) -> Option<Token> {
        self.at_symbol(kind).then(|| self.advance())
    }

    fn at_keyword(&self, value: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Identifier(text) if text == value)
    }

    fn token_is_keyword(&self, token: &Token, value: &str) -> bool {
        matches!(&token.kind, TokenKind::Identifier(text) if text == value)
    }

    fn at_symbol(&self, kind: &TokenKind) -> bool {
        mem::discriminant(&self.current().kind) == mem::discriminant(kind)
    }

    fn peek_is_symbol(&self, distance: usize, kind: &TokenKind) -> bool {
        mem::discriminant(&self.peek(distance).kind) == mem::discriminant(kind)
    }

    fn current(&self) -> &Token {
        self.peek(0)
    }

    fn peek(&self, distance: usize) -> &Token {
        self.tokens
            .get(self.index + distance)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::Eof) {
            self.index += 1;
        }
        token
    }

    fn error_here(&mut self, category: &str, message: &str) {
        self.diagnostics
            .push(Diagnostic::error(category, self.current().span, message));
    }

    fn synchronize_top_level(&mut self) {
        while !self.at_symbol(&TokenKind::Eof) {
            if self.at_keyword("import")
                || self.at_keyword("enum")
                || self.at_keyword("record")
                || self.at_keyword("component")
                || self.at_keyword("ui")
            {
                return;
            }
            self.advance();
        }
    }

    fn synchronize_member(&mut self) {
        while !self.at_symbol(&TokenKind::Eof) && !self.at_symbol(&TokenKind::RBrace) {
            if self.take_symbol(&TokenKind::Semicolon).is_some() {
                return;
            }
            self.advance();
        }
    }

    fn synchronize_arguments(&mut self) {
        while !self.at_symbol(&TokenKind::Eof)
            && !self.at_symbol(&TokenKind::RParen)
            && !self.at_symbol(&TokenKind::Comma)
        {
            self.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declarative::fvui::SourceTable;

    fn parse_text(text: &str) -> ParseOutput {
        let mut sources = SourceTable::new();
        let id = sources.add("test.fvui", text);
        parse(sources.get(id).unwrap())
    }

    fn nested_control_source(depth: usize) -> String {
        let mut source = String::from("fvui 1; ui {");
        for index in 0..depth {
            source.push_str(&format!(" Column c{index} {{"));
        }
        source.push_str(" Text leaf { text: \"ok\"; }");
        for _ in 0..depth {
            source.push_str(" }");
        }
        source.push_str(" }");
        source
    }

    fn unary_source(depth: usize) -> String {
        format!(
            "fvui 1; component Test {{ private property<bool> value = {}true; }}",
            "!".repeat(depth)
        )
    }

    fn nested_type_source(depth: usize) -> String {
        let mut ty = "string".to_string();
        for _ in 0..depth {
            ty = format!("optional<{ty}>");
        }
        format!("fvui 1; record Test {{ {ty} value; }}")
    }

    #[test]
    fn parses_complete_component_shape() {
        let output = parse_text(
            r#"fvui 1;
               record Person { string name; }
               component Editor {
                   in-out property<string> name = "";
                   action save(string name);
                   Dialog root {
                       TextInput field { value <=> self.name; }
                       Button save { on activated: self.save(self.name); }
                   }
               }
               ui { Editor editor {} }"#,
        );
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        let document = output.document.unwrap();
        assert_eq!(document.records.len(), 1);
        assert_eq!(document.components.len(), 1);
        assert!(document.root.is_some());
    }

    #[test]
    fn reports_unsupported_version_but_parses_local_assignment() {
        let output = parse_text(
            "fvui 2; component Pager { private property<int> page = 0; Button next { on activated: self.page = self.page + 1; } }",
        );
        let categories = output
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.category.as_str())
            .collect::<Vec<_>>();
        assert!(categories.contains(&"unsupported-version"));
        assert!(!categories.contains(&"unsupported-local-assignment"));
        let document = output.document.expect("recoverable document");
        let Node::Control(button) = &document.components[0].nodes[0] else {
            panic!("expected button");
        };
        assert!(matches!(
            button.members[0],
            NodeMember::Event(EventBinding {
                handler: EventHandler::Assignment { .. },
                ..
            })
        ));
    }

    #[test]
    fn rejects_event_statement_blocks_with_a_stable_diagnostic() {
        let output = parse_text(
            "fvui 1; component Pager { private property<int> page = 0; Button next { on activated: { self.page = 1; self.page = 2; } } }",
        );
        assert!(
            output.diagnostics.iter().any(|diagnostic| {
                diagnostic.category.as_str() == "unsupported-event-statement"
            })
        );
    }

    #[test]
    fn syntax_delimiter_nesting_accepts_the_limit_and_rejects_the_next_level() {
        for depth in [MAX_SYNTAX_NESTING - 3, MAX_SYNTAX_NESTING - 2] {
            assert!(
                parse_text(&nested_control_source(depth)).document.is_some(),
                "the ui block, controls, and leaf stay within the syntax limit"
            );
        }

        let above = nested_control_source(MAX_SYNTAX_NESTING - 1);
        let output = parse_text(&above);
        assert!(output.document.is_none());
        assert_eq!(
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.category.as_str() == "syntax-nesting-limit")
                .count(),
            1
        );
    }

    #[test]
    fn recursive_expression_and_type_forms_share_the_syntax_limit() {
        for depth in [MAX_SYNTAX_NESTING - 1, MAX_SYNTAX_NESTING] {
            assert!(parse_text(&unary_source(depth)).document.is_some());
            assert!(parse_text(&nested_type_source(depth)).document.is_some());
        }

        for source in [
            unary_source(MAX_SYNTAX_NESTING + 1),
            nested_type_source(MAX_SYNTAX_NESTING + 1),
        ] {
            let output = parse_text(&source);
            assert!(output.document.is_none());
            assert_eq!(
                output
                    .diagnostics
                    .iter()
                    .filter(|diagnostic| diagnostic.category.as_str() == "syntax-nesting-limit")
                    .count(),
                1
            );
        }
    }
}

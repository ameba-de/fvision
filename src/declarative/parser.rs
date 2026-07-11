use super::*;
use std::str::FromStr;

impl FromStr for FormSpec {
    type Err = FormSpecParseError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse_form_spec(source)
    }
}

impl FromStr for UiSpec {
    type Err = FormSpecParseError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse_ui_spec(source)
    }
}

impl FromStr for UiComponentSpec {
    type Err = FormSpecParseError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse_component_spec(source)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormSpecToken {
    kind: FormSpecTokenKind,
    line: usize,
    column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FormSpecTokenKind {
    Identifier(String),
    String(String),
    Integer(i64),
    Bool(bool),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
    Colon,
    Equal,
    Comma,
    Semicolon,
    At,
    DotDot,
    Eof,
}

impl FormSpecTokenKind {
    fn name(&self) -> &'static str {
        match self {
            Self::Identifier(_) => "identifier",
            Self::String(_) => "string",
            Self::Integer(_) => "integer",
            Self::Bool(_) => "boolean",
            Self::LBrace => "`{`",
            Self::RBrace => "`}`",
            Self::LBracket => "`[`",
            Self::RBracket => "`]`",
            Self::LParen => "`(`",
            Self::RParen => "`)`",
            Self::Colon => "`:`",
            Self::Equal => "`=`",
            Self::Comma => "`,`",
            Self::Semicolon => "`;`",
            Self::At => "`@`",
            Self::DotDot => "`..`",
            Self::Eof => "end of input",
        }
    }
}

struct FormSpecTextLexer {
    chars: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
}

impl FormSpecTextLexer {
    pub(super) fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            index: 0,
            line: 1,
            column: 1,
        }
    }

    fn lex(mut self) -> Result<Vec<FormSpecToken>, FormSpecParseError> {
        let mut tokens = Vec::new();
        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\r' | '\n' => {
                    self.advance();
                }
                '#' => self.skip_line_comment(),
                '/' if self.peek_next() == Some('/') => self.skip_line_comment(),
                '{' => tokens.push(self.symbol(FormSpecTokenKind::LBrace)),
                '}' => tokens.push(self.symbol(FormSpecTokenKind::RBrace)),
                '[' => tokens.push(self.symbol(FormSpecTokenKind::LBracket)),
                ']' => tokens.push(self.symbol(FormSpecTokenKind::RBracket)),
                '(' => tokens.push(self.symbol(FormSpecTokenKind::LParen)),
                ')' => tokens.push(self.symbol(FormSpecTokenKind::RParen)),
                ':' => tokens.push(self.symbol(FormSpecTokenKind::Colon)),
                '=' => tokens.push(self.symbol(FormSpecTokenKind::Equal)),
                ',' => tokens.push(self.symbol(FormSpecTokenKind::Comma)),
                ';' => tokens.push(self.symbol(FormSpecTokenKind::Semicolon)),
                '@' => tokens.push(self.symbol(FormSpecTokenKind::At)),
                '.' if self.peek_next() == Some('.') => {
                    let line = self.line;
                    let column = self.column;
                    self.advance();
                    self.advance();
                    tokens.push(FormSpecToken {
                        kind: FormSpecTokenKind::DotDot,
                        line,
                        column,
                    });
                }
                '"' => tokens.push(self.string()?),
                '-' if self.peek_next().is_some_and(|next| next.is_ascii_digit()) => {
                    tokens.push(self.integer()?);
                }
                ch if ch.is_ascii_digit() => tokens.push(self.integer()?),
                ch if is_form_spec_identifier_start(ch) => tokens.push(self.identifier()),
                _ => {
                    return Err(FormSpecParseError::new(
                        self.line,
                        self.column,
                        format!("unexpected character `{ch}`"),
                    ));
                }
            }
        }
        tokens.push(FormSpecToken {
            kind: FormSpecTokenKind::Eof,
            line: self.line,
            column: self.column,
        });
        Ok(tokens)
    }

    fn symbol(&mut self, kind: FormSpecTokenKind) -> FormSpecToken {
        let token = FormSpecToken {
            kind,
            line: self.line,
            column: self.column,
        };
        self.advance();
        token
    }

    fn string(&mut self) -> Result<FormSpecToken, FormSpecParseError> {
        let line = self.line;
        let column = self.column;
        self.advance();
        let mut value = String::new();
        while let Some(ch) = self.peek() {
            match ch {
                '"' => {
                    self.advance();
                    return Ok(FormSpecToken {
                        kind: FormSpecTokenKind::String(value),
                        line,
                        column,
                    });
                }
                '\\' => {
                    self.advance();
                    let Some(escaped) = self.peek() else {
                        return Err(FormSpecParseError::new(
                            self.line,
                            self.column,
                            "unterminated escape sequence",
                        ));
                    };
                    value.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        '\\' => '\\',
                        '"' => '"',
                        other => other,
                    });
                    self.advance();
                }
                _ => {
                    value.push(ch);
                    self.advance();
                }
            }
        }
        Err(FormSpecParseError::new(
            line,
            column,
            "unterminated string literal",
        ))
    }

    fn integer(&mut self) -> Result<FormSpecToken, FormSpecParseError> {
        let line = self.line;
        let column = self.column;
        let mut value = String::new();
        if self.peek() == Some('-') {
            value.push('-');
            self.advance();
        }
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                value.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        let parsed = value
            .parse::<i64>()
            .map_err(|err| FormSpecParseError::new(line, column, err.to_string()))?;
        Ok(FormSpecToken {
            kind: FormSpecTokenKind::Integer(parsed),
            line,
            column,
        })
    }

    fn identifier(&mut self) -> FormSpecToken {
        let line = self.line;
        let column = self.column;
        let mut value = String::new();
        while let Some(ch) = self.peek() {
            if is_form_spec_identifier_continue(ch) {
                value.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        let kind = match value.as_str() {
            "true" => FormSpecTokenKind::Bool(true),
            "false" => FormSpecTokenKind::Bool(false),
            _ => FormSpecTokenKind::Identifier(value),
        };
        FormSpecToken { kind, line, column }
    }

    fn skip_line_comment(&mut self) {
        while let Some(ch) = self.peek() {
            self.advance();
            if ch == '\n' {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.index += 1;
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }
}

pub(super) struct FormSpecTextParser {
    tokens: Vec<FormSpecToken>,
    position: usize,
    in_component_template: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormSpecOptionArgs {
    Colon,
    Paren,
}

impl FormSpecTextParser {
    pub(super) fn new(source: &str) -> Result<Self, FormSpecParseError> {
        Ok(Self {
            tokens: FormSpecTextLexer::new(source).lex()?,
            position: 0,
            in_component_template: false,
        })
    }

    pub(super) fn parse(mut self) -> Result<FormSpec, FormSpecParseError> {
        self.expect_keyword("form")?;
        let spec = self.parse_form_after_keyword()?;
        self.expect_symbol(FormSpecTokenKind::Eof)?;
        self.validate_form_spec(spec)
    }

    pub(super) fn parse_ui(mut self) -> Result<UiSpec, FormSpecParseError> {
        self.expect_keyword("ui")?;
        let spec = self.parse_ui_body()?;
        self.expect_symbol(FormSpecTokenKind::Eof)?;
        self.validate_ui_spec(spec)
    }

    pub(super) fn parse_component(mut self) -> Result<UiComponentSpec, FormSpecParseError> {
        self.expect_keyword("component")?;
        let component = self.parse_component_after_keyword()?;
        self.expect_symbol(FormSpecTokenKind::Eof)?;
        Ok(component)
    }

    pub(super) fn parse_document(mut self) -> Result<UiDocumentSpec, FormSpecParseError> {
        let mut components = Vec::new();
        let mut ui = None;
        while !self.peek_is(&FormSpecTokenKind::Eof) {
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "component" => components.push(self.parse_component_after_keyword()?),
                "ui" => {
                    if ui.is_some() {
                        return self.error_at_previous("duplicate root `ui` block");
                    }
                    let spec = self.parse_ui_body()?;
                    ui = Some(self.validate_ui_spec(spec)?);
                }
                _ => {
                    return self.error_at_previous(format!(
                        "expected top-level `component` or `ui`, found `{keyword}`"
                    ));
                }
            }
        }
        let Some(ui) = ui else {
            return self.error("expected root `ui` block");
        };
        Ok(UiDocumentSpec::new(ui).components(components))
    }

    fn parse_component_after_keyword(&mut self) -> Result<UiComponentSpec, FormSpecParseError> {
        let name = self.expect_title()?;
        let component = self.parse_component_body(name)?;
        self.validate_component_spec(component)
    }

    fn parse_ui_body(&mut self) -> Result<UiSpec, FormSpecParseError> {
        let mut spec = UiSpec::new();
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected UI node or `}`");
            }
            spec = spec.node(self.parse_ui_node()?);
        }
        Ok(spec)
    }

    fn parse_layout_child_after_keyword(
        &mut self,
    ) -> Result<(UiNodeSpec, LayoutChildOptions), FormSpecParseError> {
        let mut options = LayoutChildOptions::default();
        let mut node = None;
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected child option, semantic node, or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "width" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    options = options.with_width_constraints(self.parse_axis_constraints()?);
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                }
                "height" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    options = options.with_height_constraints(self.parse_axis_constraints()?);
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                }
                "visibility" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let value = self.expect_identifier()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    let visibility = match value.as_str() {
                        "visible" => LayoutVisibility::Visible,
                        "hidden" => LayoutVisibility::Hidden,
                        "collapsed" => LayoutVisibility::Collapsed,
                        _ => {
                            return self.error_at_previous(
                                "visibility must be `visible`, `hidden`, or `collapsed`",
                            );
                        }
                    };
                    options = options.with_visibility(visibility);
                }
                "row" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let row = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    options.row = Some(row);
                }
                "column" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let column = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    options.column = Some(column);
                }
                "row_span" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let span = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    if span == 0 {
                        return self.error("row_span must be greater than zero");
                    }
                    options.row_span = span;
                }
                "column_span" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let span = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    if span == 0 {
                        return self.error("column_span must be greater than zero");
                    }
                    options.column_span = span;
                }
                _ if is_ui_node_keyword(&keyword) => {
                    if node.is_some() {
                        return self.error("a layout child must contain exactly one semantic node");
                    }
                    node = Some(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown layout child property `{keyword}`")),
            }
        }
        node.map(|node| (node, options))
            .ok_or_else(|| self.previous_error("layout child is missing its semantic node"))
    }

    fn parse_axis_constraints(&mut self) -> Result<AxisConstraints, FormSpecParseError> {
        let minimum = self.expect_u16()?;
        self.expect_symbol(FormSpecTokenKind::Comma)?;
        let preferred = self.expect_u16()?;
        self.expect_symbol(FormSpecTokenKind::Comma)?;
        let maximum = if matches!(&self.peek().kind, FormSpecTokenKind::Identifier(value) if value == "none")
        {
            self.advance();
            None
        } else {
            Some(self.expect_u16()?)
        };
        self.expect_symbol(FormSpecTokenKind::Comma)?;
        let stretch = self.expect_u16()?;
        Ok(AxisConstraints::new(minimum, preferred, maximum).with_stretch(stretch))
    }

    fn parse_component_body(
        &mut self,
        name: String,
    ) -> Result<UiComponentSpec, FormSpecParseError> {
        let mut component = UiComponentSpec::new(name);
        let previous_component_template = self.in_component_template;
        self.in_component_template = true;
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected component statement or `}`");
            }
            if self.peek_is(&FormSpecTokenKind::At) {
                component = component.node(self.parse_ui_node()?);
                continue;
            }
            let keyword = self.expect_identifier()?;
            if keyword == "property" {
                component = component.property(self.parse_property_after_keyword()?);
            } else {
                component = component.node(self.parse_ui_node_after_keyword(&keyword)?);
            }
        }
        self.in_component_template = previous_component_template;
        Ok(component)
    }

    fn parse_ui_node(&mut self) -> Result<UiNodeSpec, FormSpecParseError> {
        if self.consume_symbol(&FormSpecTokenKind::At) {
            if !self.in_component_template {
                return self.error_at_previous("`@children` is only valid in a component template");
            }
            self.expect_keyword("children")?;
            self.consume_symbol(&FormSpecTokenKind::Semicolon);
            return Ok(UiNodeSpec::children_slot());
        }
        let keyword = self.expect_identifier()?;
        self.parse_ui_node_after_keyword(&keyword)
    }

    fn validate_ui_spec(&self, spec: UiSpec) -> Result<UiSpec, FormSpecParseError> {
        spec.validate().map_err(|err| {
            let token = self.peek();
            FormSpecParseError::new(
                token.line,
                token.column,
                format!("invalid UI specification: {err}"),
            )
        })?;
        Ok(spec)
    }

    fn validate_component_spec(
        &self,
        component: UiComponentSpec,
    ) -> Result<UiComponentSpec, FormSpecParseError> {
        let mut names = BTreeSet::new();
        for (index, property) in component.property_specs().iter().enumerate() {
            if property.name().is_empty() {
                return self.error(format!("empty component property name at index {index}"));
            }
            if !names.insert(property.name().to_string()) {
                return self.error(format!(
                    "duplicate component property `{}`",
                    property.name()
                ));
            }
            self.validate_property_default(property)?;
        }
        component.validate().map_err(|err| {
            let token = self.peek();
            FormSpecParseError::new(
                token.line,
                token.column,
                format!("invalid component specification: {err}"),
            )
        })?;
        Ok(component)
    }

    fn parse_ui_node_after_keyword(
        &mut self,
        keyword: &str,
    ) -> Result<UiNodeSpec, FormSpecParseError> {
        match keyword {
            "component" => Ok(UiNodeSpec::component(
                self.parse_component_instance_after_keyword()?,
            )),
            "form" => Ok(UiNodeSpec::form(self.parse_form_after_keyword()?)),
            "column" => Ok(UiNodeSpec::layout(
                self.parse_layout_after_keyword(UiLayoutDirection::Column)?,
            )),
            "row" => Ok(UiNodeSpec::layout(
                self.parse_layout_after_keyword(UiLayoutDirection::Row)?,
            )),
            "grid" => Ok(UiNodeSpec::layout(self.parse_layout_after_keyword(
                UiLayoutDirection::Grid { columns: 1 },
            )?)),
            "spacer" => Ok(UiNodeSpec::layout(self.parse_spacer_after_keyword()?)),
            "section" => Ok(UiNodeSpec::section(self.parse_section_after_keyword()?)),
            "tabs" => Ok(UiNodeSpec::tabs(self.parse_tabs_after_keyword()?)),
            "text" => Ok(UiNodeSpec::text(self.parse_text_after_keyword()?)),
            "window" => Ok(UiNodeSpec::window(self.parse_window_after_keyword()?)),
            _ => self.error_at_previous(format!("unknown UI node `{keyword}`")),
        }
    }

    fn parse_text_after_keyword(&mut self) -> Result<UiTextSpec, FormSpecParseError> {
        let text = self.expect_string()?;
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(UiTextSpec::new(text))
    }

    fn parse_property_after_keyword(&mut self) -> Result<UiPropertySpec, FormSpecParseError> {
        let state_type = self.expect_property_type()?;
        let name = self.expect_identifier()?;
        let mut property = UiPropertySpec::new(name, state_type);
        if self.consume_symbol(&FormSpecTokenKind::Equal) {
            let value = match state_type {
                FormStateType::String => self.expect_string()?,
                FormStateType::I64 => self.expect_integer()?.to_string(),
                FormStateType::Bool => self.expect_bool()?.to_string(),
                FormStateType::Usize => self.expect_usize()?.to_string(),
            };
            property = property.default(value);
        }
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(property)
    }

    fn parse_component_instance_after_keyword(
        &mut self,
    ) -> Result<UiComponentInstanceSpec, FormSpecParseError> {
        let scope = if matches!(self.peek().kind, FormSpecTokenKind::Identifier(_))
            && self.peek_next_is(&FormSpecTokenKind::Colon)
        {
            let scope = self.expect_identifier()?;
            self.expect_symbol(FormSpecTokenKind::Colon)?;
            Some(scope)
        } else {
            None
        };
        let name = self.expect_title()?;
        let mut component = UiComponentInstanceSpec::new(name);
        if let Some(scope) = scope {
            component = component.key(scope);
        }
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected component property assignment or `}`");
            }
            if self.peek_is(&FormSpecTokenKind::At) {
                component = component.node(self.parse_ui_node()?);
                continue;
            }
            let name = self.expect_identifier()?;
            if self.consume_symbol(&FormSpecTokenKind::Colon) {
                let value = self.expect_property_value()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                component = component.property(UiPropertyAssignmentSpec::new(name, value));
            } else if is_ui_node_keyword(&name) {
                component = component.node(self.parse_ui_node_after_keyword(&name)?);
            } else {
                return self.error_at_previous(format!(
                    "expected component property assignment or child node, found `{name}`"
                ));
            }
        }
        Ok(component)
    }

    fn parse_layout_after_keyword(
        &mut self,
        direction: UiLayoutDirection,
    ) -> Result<UiLayoutSpec, FormSpecParseError> {
        let mut spec = UiLayoutSpec::new(direction);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected layout statement or `}`");
            }
            if self.peek_is(&FormSpecTokenKind::At) {
                spec = spec.node(self.parse_ui_node()?);
                continue;
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "child" => {
                    let (node, options) = self.parse_layout_child_after_keyword()?;
                    spec = spec.constrained_node(node, options);
                }
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                "gap" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let gap = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.gap(gap);
                }
                "padding" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let top = self.expect_u16()?;
                    let padding = if self.consume_symbol(&FormSpecTokenKind::Comma) {
                        let right = self.expect_u16()?;
                        self.expect_symbol(FormSpecTokenKind::Comma)?;
                        let bottom = self.expect_u16()?;
                        self.expect_symbol(FormSpecTokenKind::Comma)?;
                        let left = self.expect_u16()?;
                        UiPadding::new(top, right, bottom, left)
                    } else {
                        UiPadding::all(top)
                    };
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.padding(padding);
                }
                "align" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let alignment = self.expect_layout_alignment()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.align(alignment);
                }
                "columns" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let columns = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    if columns == 0 {
                        return self.error("grid columns must be greater than zero");
                    }
                    if !matches!(direction, UiLayoutDirection::Grid { .. }) {
                        return self.error("`columns` is only valid in a grid");
                    }
                    spec = spec.direction(UiLayoutDirection::Grid { columns });
                }
                _ if is_ui_node_keyword(&keyword) => {
                    spec = spec.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown layout statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_spacer_after_keyword(&mut self) -> Result<UiLayoutSpec, FormSpecParseError> {
        let mut size = None;
        let mut minimum = 0;
        let mut weight = None;
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            let keyword = self.expect_identifier()?;
            self.expect_symbol(FormSpecTokenKind::Colon)?;
            let value = self.expect_u16()?;
            self.expect_symbol(FormSpecTokenKind::Semicolon)?;
            match keyword.as_str() {
                "size" if size.replace(value).is_none() => {}
                "minimum" if minimum == 0 => minimum = value,
                "weight" if weight.replace(value).is_none() => {}
                "size" | "minimum" | "weight" => {
                    return self.error(format!("duplicate spacer property `{keyword}`"));
                }
                _ => return self.error(format!("unknown spacer property `{keyword}`")),
            }
        }
        match (size, weight) {
            (Some(size), None) if minimum == 0 => Ok(UiLayoutSpec::fixed_spacer(size)),
            (None, Some(weight)) if weight > 0 => {
                Ok(UiLayoutSpec::weighted_spacer(minimum, weight))
            }
            (Some(_), Some(_)) => self.error(
                "a spacer cannot combine exact `size` with `weight`; use `minimum` plus `weight`",
            ),
            (Some(_), None) => self.error("`minimum` is only valid with `weight`"),
            (None, Some(_)) => self.error("spacer weight must be greater than zero"),
            (None, None) => self.error("spacer requires either `size` or `weight`"),
        }
    }

    fn validate_property_default(
        &self,
        property: &UiPropertySpec,
    ) -> Result<(), FormSpecParseError> {
        let Some(value) = property.default_value() else {
            return Ok(());
        };
        match property.state_type() {
            FormStateType::String => Ok(()),
            FormStateType::I64 => value.parse::<i64>().map(|_| ()).map_err(|err| {
                self.previous_error(format!(
                    "invalid default for i64 property `{}`: {err}",
                    property.name()
                ))
            }),
            FormStateType::Bool => value.parse::<bool>().map(|_| ()).map_err(|err| {
                self.previous_error(format!(
                    "invalid default for bool property `{}`: {err}",
                    property.name()
                ))
            }),
            FormStateType::Usize => value.parse::<usize>().map(|_| ()).map_err(|err| {
                self.previous_error(format!(
                    "invalid default for usize property `{}`: {err}",
                    property.name()
                ))
            }),
        }
    }

    fn parse_section_after_keyword(&mut self) -> Result<UiSectionSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut spec = UiSectionSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected section statement or `}`");
            }
            if self.peek_is(&FormSpecTokenKind::At) {
                spec = spec.node(self.parse_ui_node()?);
                continue;
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                _ if is_ui_node_keyword(&keyword) => {
                    spec = spec.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown section statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_tabs_after_keyword(&mut self) -> Result<UiTabsSpec, FormSpecParseError> {
        let mut spec = UiTabsSpec::new();
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected tabs statement or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                "help_ctx" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let help_ctx = self.expect_u32()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.help_ctx(help_ctx);
                }
                "render_mode" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let render_mode = self.expect_tab_render_mode()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.render_mode(render_mode);
                }
                "page" => {
                    spec = spec.page(self.parse_tab_page_after_keyword()?);
                }
                _ => return self.error(format!("unknown tabs statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_tab_page_after_keyword(&mut self) -> Result<UiTabPageSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut page = UiTabPageSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected tab page statement or `}`");
            }
            if self.peek_is(&FormSpecTokenKind::At) {
                page = page.node(self.parse_ui_node()?);
                continue;
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "disabled" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let disabled = self.expect_bool()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    page = page.disabled(disabled);
                }
                "shortcut" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let shortcut = self.expect_single_char()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    page = page.shortcut(shortcut);
                }
                "default_focus" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    page = page.default_focus(WidgetId::new(id));
                }
                _ if is_ui_node_keyword(&keyword) => {
                    page = page.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown tab page statement `{keyword}`")),
            }
        }
        Ok(page)
    }

    fn parse_window_after_keyword(&mut self) -> Result<UiWindowSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut spec = UiWindowSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected window statement or `}`");
            }
            if self.peek_is(&FormSpecTokenKind::At) {
                spec = spec.node(self.parse_ui_node()?);
                continue;
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                "help_ctx" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let help_ctx = self.expect_u32()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.help_ctx(help_ctx);
                }
                "width" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let policy = self.parse_axis_size_policy()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.width_policy(policy);
                }
                "height" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let policy = self.parse_axis_size_policy()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.height_policy(policy);
                }
                "viewport_margin" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let top = self.expect_u16()?;
                    let margin = if self.consume_symbol(&FormSpecTokenKind::Comma) {
                        let right = self.expect_u16()?;
                        self.expect_symbol(FormSpecTokenKind::Comma)?;
                        let bottom = self.expect_u16()?;
                        self.expect_symbol(FormSpecTokenKind::Comma)?;
                        let left = self.expect_u16()?;
                        LayoutInsets::new(top, right, bottom, left)
                    } else {
                        LayoutInsets::all(top)
                    };
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.viewport_margin(margin);
                }
                _ if is_ui_node_keyword(&keyword) => {
                    spec = spec.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown window statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_form_after_keyword(&mut self) -> Result<FormSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut spec = FormSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected form statement or `}`");
            }
            spec = self.parse_statement(spec)?;
        }
        Ok(spec)
    }

    fn validate_form_spec(&self, spec: FormSpec) -> Result<FormSpec, FormSpecParseError> {
        spec.validate().map_err(|err| {
            let token = self.peek();
            FormSpecParseError::new(
                token.line,
                token.column,
                format!("invalid form specification: {err}"),
            )
        })?;
        Ok(spec)
    }

    fn parse_statement(&mut self, spec: FormSpec) -> Result<FormSpec, FormSpecParseError> {
        let keyword = self.expect_identifier()?;
        match keyword.as_str() {
            "id" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let id = self.expect_u64()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.id(WidgetId::new(id)))
            }
            "help_ctx" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let help_ctx = self.expect_u32()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.help_ctx(help_ctx))
            }
            "state" => {
                self.consume_symbol(&FormSpecTokenKind::Colon);
                let state_name = self.expect_identifier()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.state(state_name))
            }
            "label_width" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let width = self.expect_u16()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.label_width(width))
            }
            "input_width" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let width = self.expect_u16()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.input_width(width))
            }
            "width" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let policy = self.parse_axis_size_policy()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.width_policy(policy))
            }
            "height" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let policy = self.parse_axis_size_policy()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.height_policy(policy))
            }
            "viewport_margin" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let top = self.expect_u16()?;
                let margin = if self.consume_symbol(&FormSpecTokenKind::Comma) {
                    let right = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Comma)?;
                    let bottom = self.expect_u16()?;
                    self.expect_symbol(FormSpecTokenKind::Comma)?;
                    let left = self.expect_u16()?;
                    LayoutInsets::new(top, right, bottom, left)
                } else {
                    LayoutInsets::all(top)
                };
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.viewport_margin(margin))
            }
            "text" | "integer" | "checkbox" | "choice" | "select" => {
                Ok(spec.field(self.parse_field(&keyword)?))
            }
            "fields" => {
                self.expect_symbol(FormSpecTokenKind::LBrace)?;
                let mut fields = Vec::new();
                while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
                    if self.peek_is(&FormSpecTokenKind::Eof) {
                        return self.error("expected field row or `}`");
                    }
                    let field_kind = self.expect_identifier()?;
                    if !is_form_spec_field_kind(&field_kind) {
                        return self.error_at_previous(format!(
                            "expected field kind, found `{field_kind}`"
                        ));
                    }
                    fields.push(self.parse_field(&field_kind)?);
                }
                Ok(spec.fields(fields))
            }
            "action" | "default" | "cancel" | "button" => {
                Ok(spec.action(self.parse_action(&keyword)?))
            }
            "actions" => {
                self.expect_symbol(FormSpecTokenKind::LBrace)?;
                let mut actions = Vec::new();
                while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
                    if self.peek_is(&FormSpecTokenKind::Eof) {
                        return self.error("expected action row or `}`");
                    }
                    let action_kind = self.expect_identifier()?;
                    if !is_form_spec_action_kind(&action_kind) {
                        return self.error_at_previous(format!(
                            "expected action kind, found `{action_kind}`"
                        ));
                    }
                    actions.push(self.parse_action(&action_kind)?);
                }
                Ok(spec.actions(actions))
            }
            _ => self.error(format!("unknown form statement `{keyword}`")),
        }
    }

    fn parse_axis_size_policy(&mut self) -> Result<AxisSizePolicy, FormSpecParseError> {
        let target = self.expect_identifier()?;
        let target = match target.as_str() {
            "content" => AxisSizeTarget::Content,
            "fill" => AxisSizeTarget::Fill,
            "cells" | "percent" => {
                self.expect_symbol(FormSpecTokenKind::LParen)?;
                let value = self.expect_u16()?;
                self.expect_symbol(FormSpecTokenKind::RParen)?;
                if target == "cells" {
                    AxisSizeTarget::Cells(value)
                } else {
                    AxisSizeTarget::Percent(value)
                }
            }
            _ => {
                return self.error_at_previous(
                    "size target must be `content`, `fill`, `cells(n)`, or `percent(n)`",
                );
            }
        };
        let mut policy = AxisSizePolicy::new(target);
        while self.consume_symbol(&FormSpecTokenKind::Comma) {
            let option = self.expect_identifier()?;
            self.expect_symbol(FormSpecTokenKind::LParen)?;
            let value = self.expect_u16()?;
            self.expect_symbol(FormSpecTokenKind::RParen)?;
            policy = match option.as_str() {
                "minimum" => policy.with_minimum(value),
                "maximum" => policy.with_maximum(value),
                _ => {
                    return self.error_at_previous(
                        "size policy option must be `minimum(n)` or `maximum(n)`",
                    );
                }
            };
        }
        Ok(policy)
    }

    fn parse_field(&mut self, kind: &str) -> Result<FormFieldSpec, FormSpecParseError> {
        let key = self.expect_identifier()?;
        self.expect_symbol(FormSpecTokenKind::Colon)?;
        let label = self.expect_string()?;
        let mut control = match kind {
            "text" => {
                let value = if self.consume_symbol(&FormSpecTokenKind::Equal) {
                    self.expect_string()?
                } else {
                    String::new()
                };
                FormControlSpec::text(value)
            }
            "integer" => {
                let value = if self.consume_symbol(&FormSpecTokenKind::Equal) {
                    self.expect_integer()?
                } else {
                    0
                };
                FormControlSpec::integer(value)
            }
            "checkbox" => {
                let checked = if self.consume_symbol(&FormSpecTokenKind::Equal) {
                    self.expect_bool()?
                } else {
                    false
                };
                FormControlSpec::checkbox(checked)
            }
            "choice" => {
                self.expect_symbol(FormSpecTokenKind::Equal)?;
                FormControlSpec::choice(self.expect_string_list()?)
            }
            "select" => {
                self.expect_symbol(FormSpecTokenKind::Equal)?;
                FormControlSpec::select(self.expect_string_list()?)
            }
            _ => unreachable!("caller restricts field kind"),
        };
        while self.consume_symbol(&FormSpecTokenKind::Comma) {
            if self.peek_is(&FormSpecTokenKind::Semicolon) {
                break;
            }
            control = self.parse_field_option(kind, control)?;
        }
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(FormFieldSpec::new(key, label, control))
    }

    fn parse_field_option(
        &mut self,
        kind: &str,
        control: FormControlSpec,
    ) -> Result<FormControlSpec, FormSpecParseError> {
        let option = self.expect_identifier()?;
        match option.as_str() {
            "required" if kind == "text" => Ok(control.required()),
            "password" if kind == "text" => Ok(control.password(true)),
            "max_len" if kind == "text" => {
                let args = self.expect_option_args()?;
                let max_len = self.expect_usize()?;
                self.finish_option_args(args)?;
                Ok(control.max_len(max_len))
            }
            "range" if kind == "integer" => {
                let args = self.expect_option_args()?;
                let min = self.expect_integer()?;
                match args {
                    FormSpecOptionArgs::Colon => self.expect_symbol(FormSpecTokenKind::DotDot)?,
                    FormSpecOptionArgs::Paren => self.expect_symbol(FormSpecTokenKind::Comma)?,
                }
                let max = self.expect_integer()?;
                self.finish_option_args(args)?;
                Ok(control.range(min, max))
            }
            "selected" if kind == "choice" || kind == "select" => {
                let args = self.expect_option_args()?;
                let selected = self.expect_usize()?;
                self.finish_option_args(args)?;
                Ok(control.selected(selected))
            }
            "height" if kind == "choice" => {
                let args = self.expect_option_args()?;
                let height = self.expect_u16()?;
                self.finish_option_args(args)?;
                Ok(control.height(height))
            }
            "width" => {
                let args = self.expect_option_args()?;
                let width = self.expect_u16()?;
                self.finish_option_args(args)?;
                Ok(control.width(width))
            }
            _ => self.error(format!("unknown `{kind}` option `{option}`")),
        }
    }

    fn parse_action(&mut self, kind: &str) -> Result<FormActionSpec, FormSpecParseError> {
        let key = if kind == "button" && self.peek_is(&FormSpecTokenKind::Colon) {
            None
        } else {
            Some(self.expect_identifier()?)
        };
        self.expect_symbol(FormSpecTokenKind::Colon)?;
        let label = self.expect_string()?;
        let mut action = match key {
            Some(key) => FormActionSpec::action(key, label),
            None => FormActionSpec::new(label),
        };
        action = match kind {
            "default" => action.default(),
            "cancel" => action.cancel(),
            "action" | "button" => action,
            _ => unreachable!("caller restricts action kind"),
        };
        while self.consume_symbol(&FormSpecTokenKind::Comma) {
            if self.peek_is(&FormSpecTokenKind::Semicolon) {
                break;
            }
            let option = self.expect_identifier()?;
            match option.as_str() {
                "width" => {
                    let args = self.expect_option_args()?;
                    action = action.width(self.expect_u16()?);
                    self.finish_option_args(args)?;
                }
                _ => return self.error(format!("unknown action option `{option}`")),
            }
        }
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(action)
    }

    fn expect_title(&mut self) -> Result<String, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::String(value) | FormSpecTokenKind::Identifier(value) => Ok(value),
            found => self.error_at_previous(format!("expected form title, found {}", found.name())),
        }
    }

    fn expect_identifier(&mut self) -> Result<String, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::Identifier(value) => Ok(value),
            found => self.error_at_previous(format!("expected identifier, found {}", found.name())),
        }
    }

    fn expect_keyword(&mut self, expected: &str) -> Result<(), FormSpecParseError> {
        let found = self.expect_identifier()?;
        if found == expected {
            Ok(())
        } else {
            self.error_at_previous(format!("expected `{expected}`, found `{found}`"))
        }
    }

    fn expect_string(&mut self) -> Result<String, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::String(value) => Ok(value),
            found => self.error_at_previous(format!("expected string, found {}", found.name())),
        }
    }

    fn expect_single_char(&mut self) -> Result<char, FormSpecParseError> {
        let value = self.expect_title()?;
        let mut chars = value.chars();
        let Some(ch) = chars.next() else {
            return self.error_at_previous("expected single character, found empty value");
        };
        if chars.next().is_some() {
            return self.error_at_previous(format!("expected single character, found `{value}`"));
        }
        Ok(ch)
    }

    fn expect_tab_render_mode(&mut self) -> Result<TabRenderMode, FormSpecParseError> {
        let value = self.expect_identifier()?;
        match value.as_str() {
            "wide" => Ok(TabRenderMode::Wide),
            "compact" => Ok(TabRenderMode::Compact),
            "headless" => Ok(TabRenderMode::Headless),
            _ => self.error_at_previous(format!(
                "expected tab render mode `wide`, `compact`, or `headless`, found `{value}`"
            )),
        }
    }

    fn expect_layout_alignment(&mut self) -> Result<UiLayoutAlignment, FormSpecParseError> {
        let value = self.expect_identifier()?;
        match value.as_str() {
            "start" => Ok(UiLayoutAlignment::Start),
            "center" => Ok(UiLayoutAlignment::Center),
            "end" => Ok(UiLayoutAlignment::End),
            "stretch" => Ok(UiLayoutAlignment::Stretch),
            _ => self.error_at_previous(format!(
                "expected layout alignment `start`, `center`, `end`, or `stretch`, found `{value}`"
            )),
        }
    }

    fn expect_property_type(&mut self) -> Result<FormStateType, FormSpecParseError> {
        let value = self.expect_identifier()?;
        match value.as_str() {
            "string" => Ok(FormStateType::String),
            "i64" | "int" | "integer" => Ok(FormStateType::I64),
            "bool" | "boolean" => Ok(FormStateType::Bool),
            "usize" | "index" => Ok(FormStateType::Usize),
            _ => self.error_at_previous(format!(
                "expected property type `string`, `i64`, `bool`, or `usize`, found `{value}`"
            )),
        }
    }

    fn expect_property_value(&mut self) -> Result<UiPropertyValueSpec, FormSpecParseError> {
        let token = self.advance();
        match token.kind {
            FormSpecTokenKind::String(value) => Ok(UiPropertyValueSpec::string(value)),
            FormSpecTokenKind::Integer(value) => Ok(UiPropertyValueSpec::i64(value)),
            FormSpecTokenKind::Bool(value) => Ok(UiPropertyValueSpec::bool(value)),
            other => Err(FormSpecParseError::new(
                token.line,
                token.column,
                format!(
                    "expected component property value string, integer, or boolean, found {}",
                    other.name()
                ),
            )),
        }
    }

    fn expect_string_list(&mut self) -> Result<Vec<String>, FormSpecParseError> {
        self.expect_symbol(FormSpecTokenKind::LBracket)?;
        let mut items = Vec::new();
        if !self.peek_is(&FormSpecTokenKind::RBracket) {
            loop {
                items.push(self.expect_string()?);
                if !self.consume_symbol(&FormSpecTokenKind::Comma) {
                    break;
                }
                if self.peek_is(&FormSpecTokenKind::RBracket) {
                    break;
                }
            }
        }
        self.expect_symbol(FormSpecTokenKind::RBracket)?;
        Ok(items)
    }

    fn expect_bool(&mut self) -> Result<bool, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::Bool(value) => Ok(value),
            found => self.error_at_previous(format!("expected boolean, found {}", found.name())),
        }
    }

    fn expect_integer(&mut self) -> Result<i64, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::Integer(value) => Ok(value),
            found => self.error_at_previous(format!("expected integer, found {}", found.name())),
        }
    }

    fn expect_usize(&mut self) -> Result<usize, FormSpecParseError> {
        let value = self.expect_integer()?;
        usize::try_from(value).map_err(|_| self.previous_error("expected non-negative integer"))
    }

    fn expect_u16(&mut self) -> Result<u16, FormSpecParseError> {
        let value = self.expect_integer()?;
        u16::try_from(value).map_err(|_| self.previous_error("expected integer from 0 to 65535"))
    }

    fn expect_u32(&mut self) -> Result<u32, FormSpecParseError> {
        let value = self.expect_integer()?;
        u32::try_from(value)
            .map_err(|_| self.previous_error("expected integer from 0 to 4294967295"))
    }

    fn expect_u64(&mut self) -> Result<u64, FormSpecParseError> {
        let value = self.expect_integer()?;
        u64::try_from(value).map_err(|_| self.previous_error("expected non-negative integer"))
    }

    fn expect_symbol(&mut self, expected: FormSpecTokenKind) -> Result<(), FormSpecParseError> {
        if self.peek_is(&expected) {
            self.advance();
            Ok(())
        } else {
            let token = self.peek();
            Err(FormSpecParseError::new(
                token.line,
                token.column,
                format!("expected {}, found {}", expected.name(), token.kind.name()),
            ))
        }
    }

    fn expect_option_args(&mut self) -> Result<FormSpecOptionArgs, FormSpecParseError> {
        if self.consume_symbol(&FormSpecTokenKind::Colon) {
            Ok(FormSpecOptionArgs::Colon)
        } else {
            self.expect_symbol(FormSpecTokenKind::LParen)?;
            Ok(FormSpecOptionArgs::Paren)
        }
    }

    fn finish_option_args(&mut self, args: FormSpecOptionArgs) -> Result<(), FormSpecParseError> {
        match args {
            FormSpecOptionArgs::Colon => Ok(()),
            FormSpecOptionArgs::Paren => self.expect_symbol(FormSpecTokenKind::RParen),
        }
    }

    fn consume_symbol(&mut self, expected: &FormSpecTokenKind) -> bool {
        if self.peek_is(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn peek_is(&self, expected: &FormSpecTokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(expected)
    }

    fn peek_next_is(&self, expected: &FormSpecTokenKind) -> bool {
        self.tokens.get(self.position + 1).is_some_and(|token| {
            std::mem::discriminant(&token.kind) == std::mem::discriminant(expected)
        })
    }

    fn peek(&self) -> &FormSpecToken {
        &self.tokens[self.position]
    }

    fn advance(&mut self) -> FormSpecToken {
        let token = self.tokens[self.position].clone();
        if !matches!(token.kind, FormSpecTokenKind::Eof) {
            self.position += 1;
        }
        token
    }

    fn previous(&self) -> &FormSpecToken {
        &self.tokens[self.position.saturating_sub(1)]
    }

    fn previous_error(&self, message: impl Into<String>) -> FormSpecParseError {
        let token = self.previous();
        FormSpecParseError::new(token.line, token.column, message)
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T, FormSpecParseError> {
        let token = self.peek();
        Err(FormSpecParseError::new(token.line, token.column, message))
    }

    fn error_at_previous<T>(&self, message: impl Into<String>) -> Result<T, FormSpecParseError> {
        Err(self.previous_error(message))
    }
}

fn is_form_spec_identifier_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_form_spec_identifier_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn is_form_spec_field_kind(value: &str) -> bool {
    matches!(value, "text" | "integer" | "checkbox" | "choice" | "select")
}

fn is_form_spec_action_kind(value: &str) -> bool {
    matches!(value, "action" | "default" | "cancel" | "button")
}

fn is_ui_node_keyword(value: &str) -> bool {
    matches!(
        value,
        "component"
            | "form"
            | "column"
            | "row"
            | "grid"
            | "spacer"
            | "section"
            | "tabs"
            | "text"
            | "window"
    )
}

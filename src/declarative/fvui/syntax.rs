use super::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualifiedName {
    pub parts: Vec<Name>,
    pub span: Span,
}

impl QualifiedName {
    #[must_use]
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join(".")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub version: i64,
    pub version_span: Span,
    pub imports: Vec<ImportDecl>,
    pub enums: Vec<EnumDecl>,
    pub records: Vec<RecordDecl>,
    pub components: Vec<ComponentDecl>,
    pub root: Option<UiDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDecl {
    pub names: Vec<Name>,
    pub path: String,
    pub path_span: Span,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDecl {
    pub name: Name,
    pub items: Vec<Name>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDecl {
    pub name: Name,
    pub fields: Vec<RecordField>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordField {
    pub ty: TypeRef,
    pub name: Name,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeRef {
    Named(QualifiedName),
    Optional(Box<TypeRef>, Span),
    Model(Box<TypeRef>, Span),
}

impl TypeRef {
    #[must_use]
    pub const fn span(&self) -> Span {
        match self {
            Self::Named(name) => name.span,
            Self::Optional(_, span) | Self::Model(_, span) => *span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyDirection {
    In,
    Out,
    InOut,
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyDecl {
    pub direction: PropertyDirection,
    pub ty: TypeRef,
    pub name: Name,
    pub default: Option<Expression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDecl {
    pub name: Name,
    pub parameters: Vec<RecordField>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentDecl {
    pub name: Name,
    pub properties: Vec<PropertyDecl>,
    pub actions: Vec<ActionDecl>,
    pub nodes: Vec<Node>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiDecl {
    pub nodes: Vec<Node>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Control(ControlNode),
    Conditional(ConditionalNode),
    ChildrenSlot(Span),
    Form(FormNode),
}

impl Node {
    #[must_use]
    pub const fn span(&self) -> Span {
        match self {
            Self::Control(node) => node.span,
            Self::Conditional(node) => node.span,
            Self::ChildrenSlot(span) => *span,
            Self::Form(node) => node.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlNode {
    pub ty: QualifiedName,
    pub key: Option<Name>,
    pub members: Vec<NodeMember>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeMember {
    Property(PropertyBinding),
    Event(EventBinding),
    Child(Node),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingKind {
    OneWay,
    TwoWay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyBinding {
    pub name: Name,
    pub kind: BindingKind,
    pub value: Expression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventBinding {
    pub name: Name,
    pub handler: EventHandler,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventHandler {
    Action(Expression),
    Assignment {
        target: Expression,
        value: Expression,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalNode {
    pub condition: Expression,
    pub when_true: Vec<Node>,
    pub when_false: Vec<Node>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormNode {
    pub key: Name,
    pub title: String,
    pub fields: Vec<FormField>,
    pub actions: Vec<FormAction>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    pub kind: Name,
    pub key: Name,
    pub label: String,
    pub items: Option<Expression>,
    pub binding: Expression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormAction {
    pub kind: Name,
    pub key: Name,
    pub label: String,
    pub action: Expression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    Bool(bool, Span),
    Integer(i64, Span),
    String(String, Span),
    None(Span),
    Array(Vec<Expression>, Span),
    Reference(QualifiedName),
    Call {
        callee: Box<Expression>,
        arguments: Vec<Expression>,
        span: Span,
    },
    Index {
        target: Box<Expression>,
        index: Box<Expression>,
        span: Span,
    },
    Field {
        target: Box<Expression>,
        field: Name,
        span: Span,
    },
    Unary {
        operator: UnaryOperator,
        value: Box<Expression>,
        span: Span,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<Expression>,
        right: Box<Expression>,
        span: Span,
    },
    Conditional {
        condition: Box<Expression>,
        when_true: Box<Expression>,
        when_false: Box<Expression>,
        span: Span,
    },
    Error(Span),
}

impl Expression {
    #[must_use]
    pub const fn span(&self) -> Span {
        match self {
            Self::Bool(_, span)
            | Self::Integer(_, span)
            | Self::String(_, span)
            | Self::None(span)
            | Self::Array(_, span)
            | Self::Call { span, .. }
            | Self::Index { span, .. }
            | Self::Field { span, .. }
            | Self::Unary { span, .. }
            | Self::Binary { span, .. }
            | Self::Conditional { span, .. }
            | Self::Error(span) => *span,
            Self::Reference(name) => name.span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Not,
    Negate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Multiply,
    Divide,
    Remainder,
    Add,
    Subtract,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    And,
    Or,
}

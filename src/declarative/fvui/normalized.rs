use std::{collections::BTreeSet, fmt::Write};

use super::{
    BinaryOperator, PortableType, PropertyDirection, Span, TypeId, UiValue, UnaryOperator,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComponentId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PropertyId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ControlTypeId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionType {
    Value(PortableType),
    Array(Box<ExpressionType>),
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedDocument {
    pub version: i64,
    pub types: Vec<NormalizedTypeDecl>,
    pub components: Vec<NormalizedComponent>,
    pub root: Vec<NormalizedNode>,
    pub controls: Vec<NormalizedControlType>,
    pub two_way_groups: Vec<Vec<PropertyId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedTypeDecl {
    Enum {
        id: TypeId,
        name: String,
        items: Vec<String>,
        span: Span,
    },
    Record {
        id: TypeId,
        name: String,
        fields: Vec<NormalizedField>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedField {
    pub name: String,
    pub ty: PortableType,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedControlType {
    pub id: ControlTypeId,
    pub name: String,
    pub custom: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedComponent {
    pub id: ComponentId,
    pub name: String,
    pub properties: Vec<NormalizedProperty>,
    pub actions: Vec<NormalizedAction>,
    pub nodes: Vec<NormalizedNode>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedProperty {
    pub id: PropertyId,
    pub name: String,
    pub direction: PropertyDirection,
    pub ty: PortableType,
    pub default: Option<NormalizedExpression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedAction {
    pub id: ActionId,
    pub name: String,
    pub parameters: Vec<NormalizedField>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedNode {
    Control(NormalizedControl),
    Component(NormalizedComponentInstance),
    Conditional(NormalizedConditional),
    ChildrenSlot(Span),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedControl {
    pub control_type: ControlTypeId,
    pub key: Option<String>,
    pub properties: Vec<NormalizedBinding>,
    pub events: Vec<NormalizedEvent>,
    pub children: Vec<NormalizedNode>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedComponentInstance {
    pub component: ComponentId,
    pub key: Option<String>,
    pub properties: Vec<NormalizedBinding>,
    pub actions: Vec<NormalizedActionForward>,
    pub projected_children: Vec<NormalizedNode>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizedBindingKind {
    OneWay,
    TwoWay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedBinding {
    pub name: String,
    pub kind: NormalizedBindingKind,
    pub value: NormalizedExpression,
    pub impact: super::UpdateImpact,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedEvent {
    pub name: String,
    pub handler: NormalizedEventHandler,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedActionForward {
    pub child_action: ActionId,
    pub parent_handler: NormalizedEventHandler,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedEventHandler {
    Action(NormalizedActionCall),
    Assignment(NormalizedAssignment),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedAssignment {
    pub property: PropertyId,
    pub value: NormalizedExpression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedActionCall {
    pub action: ActionId,
    pub arguments: Vec<NormalizedExpression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedConditional {
    pub condition: NormalizedExpression,
    pub when_true: Vec<NormalizedNode>,
    pub when_false: Vec<NormalizedNode>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedExpression {
    pub ty: ExpressionType,
    pub operation: ExpressionOperation,
    pub dependencies: BTreeSet<PropertyId>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionOperation {
    Constant(UiValue),
    Array(Vec<NormalizedExpression>),
    Property(PropertyId),
    EnumVariant {
        ty: TypeId,
        variant: u32,
    },
    Unary {
        operator: UnaryOperator,
        value: Box<NormalizedExpression>,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<NormalizedExpression>,
        right: Box<NormalizedExpression>,
    },
    Conditional {
        condition: Box<NormalizedExpression>,
        when_true: Box<NormalizedExpression>,
        when_false: Box<NormalizedExpression>,
    },
    Builtin {
        name: String,
        arguments: Vec<NormalizedExpression>,
    },
    Error,
}

impl NormalizedDocument {
    /// Deterministic language-neutral debug/conformance representation.
    #[must_use]
    pub fn print(&self) -> String {
        let mut output = String::new();
        let _ = writeln!(output, "document version={}", self.version);
        for ty in &self.types {
            match ty {
                NormalizedTypeDecl::Enum { name, items, .. } => {
                    let _ = writeln!(output, "enum {name} {{ {} }}", items.join(", "));
                }
                NormalizedTypeDecl::Record { name, fields, .. } => {
                    let fields = fields
                        .iter()
                        .map(|field| format!("{}:{}", field.name, print_type(&field.ty, self)))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let _ = writeln!(output, "record {name} {{ {fields} }}");
                }
            }
        }
        for component in &self.components {
            let _ = writeln!(output, "component {}", component.name);
            for property in &component.properties {
                let direction = match property.direction {
                    PropertyDirection::In => "in",
                    PropertyDirection::Out => "out",
                    PropertyDirection::InOut => "in-out",
                    PropertyDirection::Private => "private",
                };
                let _ = write!(
                    output,
                    "  property {direction} {}:{}",
                    property.name,
                    print_type(&property.ty, self)
                );
                if let Some(default) = &property.default {
                    let _ = write!(output, " = {}", print_expression(default));
                }
                output.push('\n');
            }
            for action in &component.actions {
                let args = action
                    .parameters
                    .iter()
                    .map(|field| format!("{}:{}", field.name, print_type(&field.ty, self)))
                    .collect::<Vec<_>>()
                    .join(",");
                let _ = writeln!(output, "  action {}({args})", action.name);
            }
            print_nodes(&mut output, &component.nodes, 1, self);
        }
        output.push_str("ui\n");
        print_nodes(&mut output, &self.root, 1, self);
        output
    }
}

fn print_nodes(
    output: &mut String,
    nodes: &[NormalizedNode],
    depth: usize,
    document: &NormalizedDocument,
) {
    let prefix = "  ".repeat(depth);
    for node in nodes {
        match node {
            NormalizedNode::Control(control) => {
                let name = document
                    .controls
                    .iter()
                    .find(|value| value.id == control.control_type)
                    .map_or("?", |value| value.name.as_str());
                let _ = write!(output, "{prefix}control {name}");
                if let Some(key) = &control.key {
                    let _ = write!(output, " key={key}");
                }
                output.push('\n');
                for binding in &control.properties {
                    let operator = match binding.kind {
                        NormalizedBindingKind::OneWay => "=",
                        NormalizedBindingKind::TwoWay => "<=>",
                    };
                    let _ = writeln!(
                        output,
                        "{prefix}  bind {} {operator} {}",
                        binding.name,
                        print_expression(&binding.value)
                    );
                }
                for event in &control.events {
                    let _ = writeln!(
                        output,
                        "{prefix}  event {} -> {}",
                        event.name,
                        print_event_handler(&event.handler),
                    );
                }
                print_nodes(output, &control.children, depth + 1, document);
            }
            NormalizedNode::Component(instance) => {
                let component = document
                    .components
                    .iter()
                    .find(|value| value.id == instance.component)
                    .map_or("?", |value| value.name.as_str());
                let _ = write!(output, "{prefix}component {component}");
                if let Some(key) = &instance.key {
                    let _ = write!(output, " key={key}");
                }
                output.push('\n');
                for binding in &instance.properties {
                    let operator = match binding.kind {
                        NormalizedBindingKind::OneWay => "=",
                        NormalizedBindingKind::TwoWay => "<=>",
                    };
                    let _ = writeln!(
                        output,
                        "{prefix}  bind {} {operator} {}",
                        binding.name,
                        print_expression(&binding.value)
                    );
                }
                for forwarding in &instance.actions {
                    let _ = writeln!(
                        output,
                        "{prefix}  forward action#{} -> {}",
                        forwarding.child_action.0,
                        print_event_handler(&forwarding.parent_handler),
                    );
                }
                if !instance.projected_children.is_empty() {
                    let _ = writeln!(output, "{prefix}  projected");
                    print_nodes(output, &instance.projected_children, depth + 2, document);
                }
            }
            NormalizedNode::Conditional(conditional) => {
                let _ = writeln!(
                    output,
                    "{prefix}conditional {}",
                    print_expression(&conditional.condition)
                );
                let _ = writeln!(output, "{prefix}  true");
                print_nodes(output, &conditional.when_true, depth + 2, document);
                if !conditional.when_false.is_empty() {
                    let _ = writeln!(output, "{prefix}  false");
                    print_nodes(output, &conditional.when_false, depth + 2, document);
                }
            }
            NormalizedNode::ChildrenSlot(_) => {
                let _ = writeln!(output, "{prefix}children-slot");
            }
        }
    }
}

fn print_event_handler(handler: &NormalizedEventHandler) -> String {
    match handler {
        NormalizedEventHandler::Action(call) => {
            let arguments = call
                .arguments
                .iter()
                .map(print_expression)
                .collect::<Vec<_>>()
                .join(",");
            format!("action#{}({arguments})", call.action.0)
        }
        NormalizedEventHandler::Assignment(assignment) => format!(
            "property#{} = {}",
            assignment.property.0,
            print_expression(&assignment.value)
        ),
    }
}

fn print_type(ty: &PortableType, document: &NormalizedDocument) -> String {
    match ty {
        PortableType::Bool => "bool".into(),
        PortableType::Int => "int".into(),
        PortableType::String => "string".into(),
        PortableType::Enum(id) | PortableType::Record(id) => document
            .types
            .iter()
            .find_map(|declaration| match declaration {
                NormalizedTypeDecl::Enum {
                    id: candidate,
                    name,
                    ..
                }
                | NormalizedTypeDecl::Record {
                    id: candidate,
                    name,
                    ..
                } if candidate == id => Some(name.clone()),
                _ => None,
            })
            .unwrap_or_else(|| format!("type#{}", id.0)),
        PortableType::Optional(inner) => {
            format!("optional<{}>", print_type(inner, document))
        }
        PortableType::Model(inner) => format!("model<{}>", print_type(inner, document)),
    }
}

fn print_expression(expression: &NormalizedExpression) -> String {
    match &expression.operation {
        ExpressionOperation::Constant(UiValue::Bool(value)) => format!("bool({value})"),
        ExpressionOperation::Constant(UiValue::Int(value)) => format!("int({value})"),
        ExpressionOperation::Constant(UiValue::String(value)) => format!("string({value:?})"),
        ExpressionOperation::Constant(value) => format!("value({value:?})"),
        ExpressionOperation::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(print_expression)
                .collect::<Vec<_>>()
                .join(",")
        ),
        ExpressionOperation::Property(id) => format!("property#{}", id.0),
        ExpressionOperation::EnumVariant { ty, variant } => {
            format!("enum#{}.{}", ty.0, variant)
        }
        ExpressionOperation::Unary { operator, value } => {
            format!("{operator:?}({})", print_expression(value))
        }
        ExpressionOperation::Binary {
            operator,
            left,
            right,
        } => format!(
            "{operator:?}({},{})",
            print_expression(left),
            print_expression(right)
        ),
        ExpressionOperation::Conditional {
            condition,
            when_true,
            when_false,
        } => format!(
            "if({},{},{})",
            print_expression(condition),
            print_expression(when_true),
            print_expression(when_false)
        ),
        ExpressionOperation::Builtin { name, arguments } => format!(
            "{name}({})",
            arguments
                .iter()
                .map(print_expression)
                .collect::<Vec<_>>()
                .join(",")
        ),
        ExpressionOperation::Error => "error".into(),
    }
}

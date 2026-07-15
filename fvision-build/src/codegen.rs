use fvision::declarative::fvui::{
    BinaryOperator, ExpressionOperation, ExpressionType, NormalizedAction, NormalizedActionCall,
    NormalizedActionForward, NormalizedAssignment, NormalizedBinding, NormalizedBindingKind,
    NormalizedComponent, NormalizedComponentInstance, NormalizedConditional, NormalizedControl,
    NormalizedControlType, NormalizedDocument, NormalizedEvent, NormalizedEventHandler,
    NormalizedExpression, NormalizedField, NormalizedNode, NormalizedProperty, NormalizedTypeDecl,
    PortableType, PropertyDirection, Span, UiValue, UnaryOperator, UpdateImpact,
};

mod bindings;

const ABI_VERSION: u32 = 2;

pub(crate) fn emit_entry_module(
    module: &str,
    document: &NormalizedDocument,
) -> Result<String, String> {
    let bindings = bindings::emit_bindings(document)?;
    let document = emit_document(document);
    let compatibility = emit_compatibility_check();
    Ok(format!(
        r#"pub mod {module} {{
    use fvision::__private::fvui_codegen_v2 as __fv;

{compatibility}

{bindings}

    #[doc(hidden)]
    #[must_use]
    pub fn __document() -> __fv::NormalizedDocument {{
        {document}
    }}

    pub fn prepare() -> Result<PreparedUi, __fv::FvuiError> {{
        prepare_with(__fv::CompiledFvuiRequest::new())
    }}

    pub fn prepare_with(
        request: __fv::CompiledFvuiRequest,
    ) -> Result<PreparedUi, __fv::FvuiError> {{
        prepare_raw_with(request).map(|prepared| PreparedUi {{ prepared }})
    }}

    pub fn mount(
        application: &mut __fv::Application,
    ) -> Result<Ui, __fv::FvuiError> {{
        mount_with(application, __fv::CompiledFvuiRequest::new())
    }}

    pub fn mount_with(
        application: &mut __fv::Application,
        request: __fv::CompiledFvuiRequest,
    ) -> Result<Ui, __fv::FvuiError> {{
        prepare_with(request).map(|prepared| prepared.mount(application))
    }}

    pub fn prepare_raw() -> Result<__fv::PreparedFvui, __fv::FvuiError> {{
        prepare_raw_with(__fv::CompiledFvuiRequest::new())
    }}

    pub fn prepare_raw_with(
        request: __fv::CompiledFvuiRequest,
    ) -> Result<__fv::PreparedFvui, __fv::FvuiError> {{
        __fv::prepare(__document(), request)
    }}

    pub fn mount_raw(
        application: &mut __fv::Application,
    ) -> Result<__fv::MountedFvui, __fv::FvuiError> {{
        mount_raw_with(application, __fv::CompiledFvuiRequest::new())
    }}

    pub fn mount_raw_with(
        application: &mut __fv::Application,
        request: __fv::CompiledFvuiRequest,
    ) -> Result<__fv::MountedFvui, __fv::FvuiError> {{
        __fv::mount(application, __document(), request)
    }}
}}
"#
    ))
}

fn emit_compatibility_check() -> String {
    format!(
        "    const _: u32 = __fv::GENERATED_ABI_VERSION;\n    const _: [(); {ABI_VERSION}] = [(); __fv::GENERATED_ABI_VERSION as usize];"
    )
}

pub(crate) fn emit_document(document: &NormalizedDocument) -> String {
    format!(
        "__fv::NormalizedDocument {{ version: {}, types: {}, components: {}, root: {}, controls: {}, two_way_groups: {} }}",
        document.version,
        emit_vec(&document.types, emit_type_decl),
        emit_vec(&document.components, emit_component),
        emit_vec(&document.root, emit_node),
        emit_vec(&document.controls, emit_control_type),
        emit_vec(&document.two_way_groups, |group| emit_vec(group, |id| {
            format!("__fv::PropertyId({})", id.0)
        })),
    )
}

fn emit_type_decl(value: &NormalizedTypeDecl) -> String {
    match value {
        NormalizedTypeDecl::Enum {
            id,
            name,
            items,
            span,
        } => format!(
            "__fv::NormalizedTypeDecl::Enum {{ id: __fv::TypeId({}), name: {}, items: {}, span: {} }}",
            id.0,
            emit_string(name),
            emit_vec(items, |item| emit_string(item)),
            emit_span(*span),
        ),
        NormalizedTypeDecl::Record {
            id,
            name,
            fields,
            span,
        } => format!(
            "__fv::NormalizedTypeDecl::Record {{ id: __fv::TypeId({}), name: {}, fields: {}, span: {} }}",
            id.0,
            emit_string(name),
            emit_vec(fields, emit_field),
            emit_span(*span),
        ),
    }
}

fn emit_field(value: &NormalizedField) -> String {
    format!(
        "__fv::NormalizedField {{ name: {}, ty: {}, span: {} }}",
        emit_string(&value.name),
        emit_portable_type(&value.ty),
        emit_span(value.span),
    )
}

fn emit_control_type(value: &NormalizedControlType) -> String {
    format!(
        "__fv::NormalizedControlType {{ id: __fv::ControlTypeId({}), name: {}, custom: {} }}",
        value.id.0,
        emit_string(&value.name),
        value.custom,
    )
}

fn emit_component(value: &NormalizedComponent) -> String {
    format!(
        "__fv::NormalizedComponent {{ id: __fv::ComponentId({}), name: {}, properties: {}, actions: {}, nodes: {}, span: {} }}",
        value.id.0,
        emit_string(&value.name),
        emit_vec(&value.properties, emit_property),
        emit_vec(&value.actions, emit_action),
        emit_vec(&value.nodes, emit_node),
        emit_span(value.span),
    )
}

fn emit_property(value: &NormalizedProperty) -> String {
    format!(
        "__fv::NormalizedProperty {{ id: __fv::PropertyId({}), name: {}, direction: {}, ty: {}, default: {}, span: {} }}",
        value.id.0,
        emit_string(&value.name),
        emit_property_direction(value.direction),
        emit_portable_type(&value.ty),
        emit_option(value.default.as_ref(), emit_expression),
        emit_span(value.span),
    )
}

fn emit_action(value: &NormalizedAction) -> String {
    format!(
        "__fv::NormalizedAction {{ id: __fv::ActionId({}), name: {}, parameters: {}, span: {} }}",
        value.id.0,
        emit_string(&value.name),
        emit_vec(&value.parameters, emit_field),
        emit_span(value.span),
    )
}

fn emit_node(value: &NormalizedNode) -> String {
    match value {
        NormalizedNode::Control(control) => {
            format!("__fv::NormalizedNode::Control({})", emit_control(control))
        }
        NormalizedNode::Component(component) => format!(
            "__fv::NormalizedNode::Component({})",
            emit_component_instance(component)
        ),
        NormalizedNode::Conditional(conditional) => format!(
            "__fv::NormalizedNode::Conditional({})",
            emit_conditional(conditional)
        ),
        NormalizedNode::ChildrenSlot(span) => {
            format!("__fv::NormalizedNode::ChildrenSlot({})", emit_span(*span))
        }
    }
}

fn emit_control(value: &NormalizedControl) -> String {
    format!(
        "__fv::NormalizedControl {{ control_type: __fv::ControlTypeId({}), key: {}, properties: {}, events: {}, children: {}, span: {} }}",
        value.control_type.0,
        emit_option(value.key.as_ref(), |key| emit_string(key)),
        emit_vec(&value.properties, emit_binding),
        emit_vec(&value.events, emit_event),
        emit_vec(&value.children, emit_node),
        emit_span(value.span),
    )
}

fn emit_component_instance(value: &NormalizedComponentInstance) -> String {
    format!(
        "__fv::NormalizedComponentInstance {{ component: __fv::ComponentId({}), key: {}, properties: {}, actions: {}, projected_children: {}, span: {} }}",
        value.component.0,
        emit_option(value.key.as_ref(), |key| emit_string(key)),
        emit_vec(&value.properties, emit_binding),
        emit_vec(&value.actions, emit_action_forward),
        emit_vec(&value.projected_children, emit_node),
        emit_span(value.span),
    )
}

fn emit_binding(value: &NormalizedBinding) -> String {
    format!(
        "__fv::NormalizedBinding {{ name: {}, kind: {}, value: {}, impact: {}, span: {} }}",
        emit_string(&value.name),
        emit_binding_kind(value.kind),
        emit_expression(&value.value),
        emit_impact(value.impact),
        emit_span(value.span),
    )
}

fn emit_event(value: &NormalizedEvent) -> String {
    format!(
        "__fv::NormalizedEvent {{ name: {}, handler: {}, span: {} }}",
        emit_string(&value.name),
        emit_event_handler(&value.handler),
        emit_span(value.span),
    )
}

fn emit_action_forward(value: &NormalizedActionForward) -> String {
    format!(
        "__fv::NormalizedActionForward {{ child_action: __fv::ActionId({}), parent_handler: {}, span: {} }}",
        value.child_action.0,
        emit_event_handler(&value.parent_handler),
        emit_span(value.span),
    )
}

fn emit_event_handler(value: &NormalizedEventHandler) -> String {
    match value {
        NormalizedEventHandler::Action(call) => format!(
            "__fv::NormalizedEventHandler::Action({})",
            emit_action_call(call)
        ),
        NormalizedEventHandler::Assignment(assignment) => format!(
            "__fv::NormalizedEventHandler::Assignment({})",
            emit_assignment(assignment)
        ),
    }
}

fn emit_assignment(value: &NormalizedAssignment) -> String {
    format!(
        "__fv::NormalizedAssignment {{ property: __fv::PropertyId({}), value: {}, span: {} }}",
        value.property.0,
        emit_expression(&value.value),
        emit_span(value.span),
    )
}

fn emit_action_call(value: &NormalizedActionCall) -> String {
    format!(
        "__fv::NormalizedActionCall {{ action: __fv::ActionId({}), arguments: {}, span: {} }}",
        value.action.0,
        emit_vec(&value.arguments, emit_expression),
        emit_span(value.span),
    )
}

fn emit_conditional(value: &NormalizedConditional) -> String {
    format!(
        "__fv::NormalizedConditional {{ condition: {}, when_true: {}, when_false: {}, span: {} }}",
        emit_expression(&value.condition),
        emit_vec(&value.when_true, emit_node),
        emit_vec(&value.when_false, emit_node),
        emit_span(value.span),
    )
}

fn emit_expression(value: &NormalizedExpression) -> String {
    let dependencies = value
        .dependencies
        .iter()
        .map(|property| format!("__fv::PropertyId({})", property.0))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "__fv::NormalizedExpression {{ ty: {}, operation: {}, dependencies: ::std::collections::BTreeSet::from([{dependencies}]), span: {} }}",
        emit_expression_type(&value.ty),
        emit_operation(&value.operation),
        emit_span(value.span),
    )
}

fn emit_operation(value: &ExpressionOperation) -> String {
    match value {
        ExpressionOperation::Constant(value) => format!(
            "__fv::ExpressionOperation::Constant({})",
            emit_ui_value(value)
        ),
        ExpressionOperation::Array(values) => format!(
            "__fv::ExpressionOperation::Array({})",
            emit_vec(values, emit_expression)
        ),
        ExpressionOperation::Property(property) => format!(
            "__fv::ExpressionOperation::Property(__fv::PropertyId({}))",
            property.0
        ),
        ExpressionOperation::EnumVariant { ty, variant } => format!(
            "__fv::ExpressionOperation::EnumVariant {{ ty: __fv::TypeId({}), variant: {variant} }}",
            ty.0
        ),
        ExpressionOperation::Unary { operator, value } => format!(
            "__fv::ExpressionOperation::Unary {{ operator: {}, value: Box::new({}) }}",
            emit_unary(*operator),
            emit_expression(value),
        ),
        ExpressionOperation::Binary {
            operator,
            left,
            right,
        } => format!(
            "__fv::ExpressionOperation::Binary {{ operator: {}, left: Box::new({}), right: Box::new({}) }}",
            emit_binary(*operator),
            emit_expression(left),
            emit_expression(right),
        ),
        ExpressionOperation::Conditional {
            condition,
            when_true,
            when_false,
        } => format!(
            "__fv::ExpressionOperation::Conditional {{ condition: Box::new({}), when_true: Box::new({}), when_false: Box::new({}) }}",
            emit_expression(condition),
            emit_expression(when_true),
            emit_expression(when_false),
        ),
        ExpressionOperation::Builtin { name, arguments } => format!(
            "__fv::ExpressionOperation::Builtin {{ name: {}, arguments: {} }}",
            emit_string(name),
            emit_vec(arguments, emit_expression),
        ),
        ExpressionOperation::Error => "__fv::ExpressionOperation::Error".into(),
    }
}

fn emit_expression_type(value: &ExpressionType) -> String {
    match value {
        ExpressionType::Value(value) => {
            format!("__fv::ExpressionType::Value({})", emit_portable_type(value))
        }
        ExpressionType::Array(value) => format!(
            "__fv::ExpressionType::Array(Box::new({}))",
            emit_expression_type(value)
        ),
        ExpressionType::Error => "__fv::ExpressionType::Error".into(),
    }
}

fn emit_portable_type(value: &PortableType) -> String {
    match value {
        PortableType::Bool => "__fv::PortableType::Bool".into(),
        PortableType::Int => "__fv::PortableType::Int".into(),
        PortableType::String => "__fv::PortableType::String".into(),
        PortableType::Enum(id) => format!("__fv::PortableType::Enum(__fv::TypeId({}))", id.0),
        PortableType::Optional(value) => format!(
            "__fv::PortableType::Optional(Box::new({}))",
            emit_portable_type(value)
        ),
        PortableType::Record(id) => {
            format!("__fv::PortableType::Record(__fv::TypeId({}))", id.0)
        }
        PortableType::Model(value) => format!(
            "__fv::PortableType::Model(Box::new({}))",
            emit_portable_type(value)
        ),
    }
}

fn emit_ui_value(value: &UiValue) -> String {
    match value {
        UiValue::Bool(value) => format!("__fv::UiValue::Bool({value})"),
        UiValue::Int(value) => format!("__fv::UiValue::Int({value})"),
        UiValue::String(value) => {
            format!("__fv::UiValue::String({})", emit_string(value))
        }
        UiValue::Enum { ty, variant } => format!(
            "__fv::UiValue::Enum {{ ty: __fv::TypeId({}), variant: {variant} }}",
            ty.0
        ),
        UiValue::Optional(value) => format!(
            "__fv::UiValue::Optional({})",
            match value {
                Some(value) => format!("Some(Box::new({}))", emit_ui_value(value)),
                None => "None".into(),
            }
        ),
        UiValue::Record { ty, fields } => format!(
            "__fv::UiValue::Record {{ ty: __fv::TypeId({}), fields: {} }}",
            ty.0,
            emit_vec(fields, emit_ui_value),
        ),
        UiValue::Model(id) => format!("__fv::UiValue::Model(__fv::ModelId({}))", id.0),
    }
}

fn emit_property_direction(value: PropertyDirection) -> &'static str {
    match value {
        PropertyDirection::In => "__fv::PropertyDirection::In",
        PropertyDirection::Out => "__fv::PropertyDirection::Out",
        PropertyDirection::InOut => "__fv::PropertyDirection::InOut",
        PropertyDirection::Private => "__fv::PropertyDirection::Private",
    }
}

fn emit_binding_kind(value: NormalizedBindingKind) -> &'static str {
    match value {
        NormalizedBindingKind::OneWay => "__fv::NormalizedBindingKind::OneWay",
        NormalizedBindingKind::TwoWay => "__fv::NormalizedBindingKind::TwoWay",
    }
}

fn emit_impact(value: UpdateImpact) -> &'static str {
    match value {
        UpdateImpact::Paint => "__fv::UpdateImpact::Paint",
        UpdateImpact::MeasureArrange => "__fv::UpdateImpact::MeasureArrange",
        UpdateImpact::FocusInput => "__fv::UpdateImpact::FocusInput",
        UpdateImpact::Model => "__fv::UpdateImpact::Model",
        UpdateImpact::Structure => "__fv::UpdateImpact::Structure",
    }
}

fn emit_unary(value: UnaryOperator) -> &'static str {
    match value {
        UnaryOperator::Not => "__fv::UnaryOperator::Not",
        UnaryOperator::Negate => "__fv::UnaryOperator::Negate",
    }
}

fn emit_binary(value: BinaryOperator) -> &'static str {
    match value {
        BinaryOperator::Multiply => "__fv::BinaryOperator::Multiply",
        BinaryOperator::Divide => "__fv::BinaryOperator::Divide",
        BinaryOperator::Remainder => "__fv::BinaryOperator::Remainder",
        BinaryOperator::Add => "__fv::BinaryOperator::Add",
        BinaryOperator::Subtract => "__fv::BinaryOperator::Subtract",
        BinaryOperator::Less => "__fv::BinaryOperator::Less",
        BinaryOperator::LessEqual => "__fv::BinaryOperator::LessEqual",
        BinaryOperator::Greater => "__fv::BinaryOperator::Greater",
        BinaryOperator::GreaterEqual => "__fv::BinaryOperator::GreaterEqual",
        BinaryOperator::Equal => "__fv::BinaryOperator::Equal",
        BinaryOperator::NotEqual => "__fv::BinaryOperator::NotEqual",
        BinaryOperator::And => "__fv::BinaryOperator::And",
        BinaryOperator::Or => "__fv::BinaryOperator::Or",
    }
}

fn emit_span(value: Span) -> String {
    format!(
        "__fv::span({}, {}, {})",
        value.source().index(),
        value.start(),
        value.end()
    )
}

fn emit_string(value: &str) -> String {
    format!("String::from({value:?})")
}

fn emit_vec<T>(values: &[T], emit: impl Fn(&T) -> String) -> String {
    let values = values.iter().map(emit).collect::<Vec<_>>().join(", ");
    format!("vec![{values}]")
}

fn emit_option<T>(value: Option<&T>, emit: impl Fn(&T) -> String) -> String {
    value.map_or_else(|| "None".into(), |value| format!("Some({})", emit(value)))
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeSet,
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };

    use fvision::declarative::fvui::{
        ComponentId, ControlRegistry, ControlTypeId, ExpressionOperation, ExpressionType,
        MemorySourceResolver, ModelId, NormalizedComponent, NormalizedControl, NormalizedDocument,
        NormalizedExpression, NormalizedNode, PropertyId, Span, TypeId, analyze, compile,
    };

    use super::*;

    fn span(start: usize, end: usize) -> Span {
        fvision::__private::fvui_codegen_v2::span(0, start, end)
    }

    fn representative_document() -> NormalizedDocument {
        let expression = NormalizedExpression {
            ty: ExpressionType::Value(PortableType::String),
            operation: ExpressionOperation::Constant(UiValue::String(
                "quote: \"; slash: \\; Grüße 😀".into(),
            )),
            dependencies: BTreeSet::from([PropertyId(7)]),
            span: span(2, 9),
        };
        NormalizedDocument {
            version: 1,
            types: Vec::new(),
            components: vec![NormalizedComponent {
                id: ComponentId(0),
                name: "Probe".into(),
                properties: Vec::new(),
                actions: Vec::new(),
                nodes: vec![NormalizedNode::ChildrenSlot(span(10, 11))],
                span: span(1, 12),
            }],
            root: vec![NormalizedNode::Control(NormalizedControl {
                control_type: ControlTypeId(2),
                key: Some("root".into()),
                properties: vec![NormalizedBinding {
                    name: "text".into(),
                    kind: NormalizedBindingKind::OneWay,
                    value: expression,
                    impact: UpdateImpact::Paint,
                    span: span(2, 9),
                }],
                events: Vec::new(),
                children: Vec::new(),
                span: span(1, 12),
            })],
            controls: vec![NormalizedControlType {
                id: ControlTypeId(2),
                name: "Text".into(),
                custom: false,
            }],
            two_way_groups: vec![vec![PropertyId(7)]],
        }
    }

    fn normalized_source(source: &str) -> NormalizedDocument {
        let frontend = compile("bindings.fvui", source, &MemorySourceResolver::new());
        let analysis = analyze(&frontend, &ControlRegistry::standard());
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
        analysis.document.unwrap()
    }

    fn compile_compatibility_probe(runtime_version: u32) -> std::process::Output {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fvision-abi-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("abi.rs");
        fs::write(
            &source,
            format!(
                "mod __fv {{ pub const GENERATED_ABI_VERSION: u32 = {runtime_version}; }}\n{}\n",
                emit_compatibility_check()
            ),
        )
        .unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let output = Command::new(rustc)
            .arg("--crate-type=lib")
            .arg("--emit=metadata")
            .arg("--out-dir")
            .arg(&root)
            .arg(&source)
            .output()
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        output
    }

    #[test]
    fn generated_document_is_deterministic_and_escaped() {
        let document = representative_document();
        let first = emit_document(&document);
        let second = emit_document(&document);
        assert_eq!(first, second);
        assert!(first.contains(r#"quote: \"; slash: \\; Grüße 😀"#));
        assert!(first.contains("BTreeSet::from"));
        assert!(!first.contains("fvui 1;"));
    }

    #[test]
    fn entry_module_references_versioned_support_and_helpers() {
        let output = emit_entry_module("main_ui", &representative_document()).unwrap();
        assert!(output.contains("fvui_codegen_v2"));
        assert!(output.contains("pub fn prepare_with"));
        assert!(output.contains("pub fn mount_with"));
        assert!(output.contains("GENERATED_ABI_VERSION"));
    }

    #[test]
    fn error_variants_are_emitted() {
        let expression = NormalizedExpression {
            ty: ExpressionType::Error,
            operation: ExpressionOperation::Error,
            dependencies: BTreeSet::new(),
            span: span(0, 0),
        };
        let output = emit_expression(&expression);
        assert!(output.contains("ExpressionType::Error"));
        assert!(output.contains("ExpressionOperation::Error"));
    }

    #[test]
    fn every_normalized_leaf_variant_has_deterministic_emission() {
        let portable_types = [
            PortableType::Bool,
            PortableType::Int,
            PortableType::String,
            PortableType::Enum(TypeId(1)),
            PortableType::Optional(Box::new(PortableType::String)),
            PortableType::Record(TypeId(2)),
            PortableType::Model(Box::new(PortableType::Int)),
        ];
        for ty in &portable_types {
            assert_eq!(emit_portable_type(ty), emit_portable_type(ty));
        }

        let values = [
            UiValue::Bool(true),
            UiValue::Int(-7),
            UiValue::String("Grüße 😀".into()),
            UiValue::Enum {
                ty: TypeId(1),
                variant: 2,
            },
            UiValue::Optional(Some(Box::new(UiValue::Int(3)))),
            UiValue::Optional(None),
            UiValue::Record {
                ty: TypeId(2),
                fields: vec![UiValue::String("field".into())],
            },
            UiValue::Model(ModelId(4)),
        ];
        for value in &values {
            assert_eq!(emit_ui_value(value), emit_ui_value(value));
        }

        for direction in [
            PropertyDirection::In,
            PropertyDirection::Out,
            PropertyDirection::InOut,
            PropertyDirection::Private,
        ] {
            assert!(emit_property_direction(direction).starts_with("__fv::"));
        }
        for kind in [NormalizedBindingKind::OneWay, NormalizedBindingKind::TwoWay] {
            assert!(emit_binding_kind(kind).starts_with("__fv::"));
        }
        for impact in [
            UpdateImpact::Paint,
            UpdateImpact::MeasureArrange,
            UpdateImpact::FocusInput,
            UpdateImpact::Model,
            UpdateImpact::Structure,
        ] {
            assert!(emit_impact(impact).starts_with("__fv::"));
        }
        for operator in [UnaryOperator::Not, UnaryOperator::Negate] {
            assert!(emit_unary(operator).starts_with("__fv::"));
        }
        for operator in [
            BinaryOperator::Multiply,
            BinaryOperator::Divide,
            BinaryOperator::Remainder,
            BinaryOperator::Add,
            BinaryOperator::Subtract,
            BinaryOperator::Less,
            BinaryOperator::LessEqual,
            BinaryOperator::Greater,
            BinaryOperator::GreaterEqual,
            BinaryOperator::Equal,
            BinaryOperator::NotEqual,
            BinaryOperator::And,
            BinaryOperator::Or,
        ] {
            assert!(emit_binary(operator).starts_with("__fv::"));
        }

        let value = NormalizedExpression {
            ty: ExpressionType::Value(PortableType::Int),
            operation: ExpressionOperation::Constant(UiValue::Int(1)),
            dependencies: BTreeSet::new(),
            span: span(1, 2),
        };
        let operations = [
            ExpressionOperation::Constant(UiValue::Int(1)),
            ExpressionOperation::Array(vec![value.clone()]),
            ExpressionOperation::Property(PropertyId(3)),
            ExpressionOperation::EnumVariant {
                ty: TypeId(1),
                variant: 2,
            },
            ExpressionOperation::Unary {
                operator: UnaryOperator::Negate,
                value: Box::new(value.clone()),
            },
            ExpressionOperation::Binary {
                operator: BinaryOperator::Add,
                left: Box::new(value.clone()),
                right: Box::new(value.clone()),
            },
            ExpressionOperation::Conditional {
                condition: Box::new(value.clone()),
                when_true: Box::new(value.clone()),
                when_false: Box::new(value.clone()),
            },
            ExpressionOperation::Builtin {
                name: "min".into(),
                arguments: vec![value],
            },
            ExpressionOperation::Error,
        ];
        for operation in &operations {
            assert_eq!(emit_operation(operation), emit_operation(operation));
        }

        for ty in [
            ExpressionType::Value(PortableType::Bool),
            ExpressionType::Array(Box::new(ExpressionType::Value(PortableType::Int))),
            ExpressionType::Error,
        ] {
            assert_eq!(emit_expression_type(&ty), emit_expression_type(&ty));
        }
    }

    #[test]
    fn incompatible_generated_support_version_fails_rust_compilation() {
        let output = compile_compatibility_probe(1);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("mismatched types"));
    }

    #[test]
    fn matching_generated_support_version_compiles() {
        let output = compile_compatibility_probe(ABI_VERSION);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn typed_binding_names_are_deterministic_keyword_safe_and_source_ordered() {
        let document = normalized_source(
            r#"fvui 1;
               enum displayMode { firstChoice, second_choice }
               record rowData { string type; optional<int> itemCount; }
               component HTTPProbe {
                   in-out property<int> match = 1;
                   in property<model<rowData>> rows;
                   action type(int match);
                   Dialog shell { title: "probe"; Column body {} }
               }
               ui { HTTPProbe {} HTTPProbe secondaryRoot {} }"#,
        );
        let first = emit_entry_module("bindings", &document).unwrap();
        let second = emit_entry_module("bindings", &document).unwrap();
        assert_eq!(first, second);
        assert!(first.contains("pub struct Root0Builder"));
        assert!(first.contains("pub fn root_0("));
        assert!(first.contains("pub fn secondary_root("));
        assert!(first.contains("pub fn r#match("));
        assert!(first.contains("pub fn on_type"));
        assert!(first.contains("pub struct RowData"));
        assert!(first.find("Root0Type").unwrap() < first.find("SecondaryRootType").unwrap());
    }

    #[test]
    fn typed_binding_name_collisions_report_both_source_spans() {
        let document = normalized_source(
            r#"fvui 1;
               component Collision {
                   in property<int> itemCount = 1;
                   in property<int> item_count = 2;
                   Dialog shell { title: "collision"; Column body {} }
               }
               ui { Collision root {} }"#,
        );
        let error = emit_entry_module("bindings", &document).unwrap_err();
        assert!(error.contains("property accessor"));
        assert!(error.contains("itemCount"));
        assert!(error.contains("item_count"));
        assert_eq!(error.matches("source 0 bytes").count(), 2);
    }

    #[test]
    fn typed_binding_planner_rejects_collisions_created_by_generated_prefixes() {
        let document = normalized_source(
            r#"fvui 1;
               component Collision {
                   in-out property<int> value = 1;
                   in property<int> setValue = 2;
                   Dialog shell { title: "collision"; Column body {} }
               }
               ui { Collision root {} }"#,
        );
        let error = emit_entry_module("bindings", &document).unwrap_err();
        assert!(error.contains("component method"));
        assert!(error.contains("set_value"));
        assert!(error.contains("value"));
        assert!(error.contains("setValue"));
    }
}

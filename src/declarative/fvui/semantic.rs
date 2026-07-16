use std::collections::{BTreeMap, BTreeSet};

use super::{
    ALIGNMENT_TYPE_ID, ActionId, BORDER_STYLE_TYPE_ID, BinaryOperator, BindingKind, ChildRule,
    ComponentDecl, ComponentId, ControlNode, ControlRegistry, ControlTypeId, Diagnostic,
    EventHandler, Expression, ExpressionOperation, ExpressionType, FormNode, FrontendOutput,
    MAX_COMPONENT_EXPANSION_DEPTH, MAX_CONTROL_DEPTH, Node, NodeMember, NormalizedAction,
    NormalizedActionCall, NormalizedActionForward, NormalizedAssignment, NormalizedBinding,
    NormalizedBindingKind, NormalizedComponent, NormalizedComponentInstance, NormalizedConditional,
    NormalizedControl, NormalizedControlType, NormalizedDocument, NormalizedEvent,
    NormalizedEventHandler, NormalizedExpression, NormalizedField, NormalizedNode,
    NormalizedProperty, NormalizedTypeDecl, PortableType, PropertyDirection, PropertyId,
    QualifiedName, SIZE_TARGET_TYPE_ID, SchemaType, Span, TypeId, TypeRef, UiValue, UnaryOperator,
    UpdateImpact, VISIBILITY_TYPE_ID,
};

const BUILTIN_ENUMS: [(TypeId, &str, &[&str]); 4] = [
    (
        VISIBILITY_TYPE_ID,
        "Visibility",
        &["visible", "hidden", "collapsed"],
    ),
    (
        ALIGNMENT_TYPE_ID,
        "Alignment",
        &["start", "center", "end", "stretch"],
    ),
    (
        BORDER_STYLE_TYPE_ID,
        "BorderStyle",
        &["none", "single", "double"],
    ),
    (
        SIZE_TARGET_TYPE_ID,
        "SizeTarget",
        &["content", "cells", "percent", "fill"],
    ),
];

/// Semantic-analysis result. A normalized document is emitted only when all
/// source, name, type, binding, and schema checks succeed.
#[derive(Debug, Clone)]
pub struct AnalysisOutput {
    pub document: Option<NormalizedDocument>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Resolves and type-checks a parsed multi-source frontend result.
#[must_use]
pub fn analyze(frontend: &FrontendOutput, controls: &ControlRegistry) -> AnalysisOutput {
    let mut analyzer = Analyzer::new(frontend, controls);
    if !analyzer.diagnostics.is_empty() {
        return AnalysisOutput {
            document: None,
            diagnostics: analyzer.diagnostics,
        };
    }
    let document = analyzer.run();
    let document = analyzer.diagnostics.is_empty().then_some(document);
    AnalysisOutput {
        document,
        diagnostics: analyzer.diagnostics,
    }
}

#[derive(Debug, Clone)]
enum TypeKind {
    Enum(Vec<String>),
    Record,
}

#[derive(Debug, Clone)]
struct TypeInfo {
    id: TypeId,
    kind: TypeKind,
    span: Span,
}

#[derive(Debug, Clone)]
struct PropertyInfo {
    id: PropertyId,
    direction: PropertyDirection,
    ty: PortableType,
    span: Span,
}

#[derive(Debug, Clone)]
struct ActionInfo {
    id: ActionId,
    parameters: Vec<PortableType>,
    span: Span,
}

#[derive(Debug, Clone)]
struct ComponentInfo {
    id: ComponentId,
    declaration: ComponentDecl,
    properties: BTreeMap<String, PropertyInfo>,
    actions: BTreeMap<String, ActionInfo>,
}

struct Analyzer<'a> {
    frontend: &'a FrontendOutput,
    controls: &'a ControlRegistry,
    diagnostics: Vec<Diagnostic>,
    types: BTreeMap<String, TypeInfo>,
    components: BTreeMap<String, ComponentInfo>,
    control_ids: BTreeMap<String, ControlTypeId>,
    record_fields: BTreeMap<TypeId, BTreeMap<String, PortableType>>,
    two_way_pairs: Vec<(PropertyId, PropertyId)>,
    next_property: u32,
    next_action: u32,
}

impl<'a> Analyzer<'a> {
    fn new(frontend: &'a FrontendOutput, controls: &'a ControlRegistry) -> Self {
        let mut control_ids = BTreeMap::new();
        for (index, schema) in controls.iter().enumerate() {
            control_ids.insert(schema.name.clone(), ControlTypeId(index as u32));
        }
        Self {
            frontend,
            controls,
            diagnostics: frontend.diagnostics.clone(),
            types: BTreeMap::new(),
            components: BTreeMap::new(),
            control_ids,
            record_fields: BTreeMap::new(),
            two_way_pairs: Vec::new(),
            next_property: 0,
            next_action: 0,
        }
    }

    fn run(&mut self) -> NormalizedDocument {
        self.collect_types();
        let types = self.normalize_types();
        self.collect_component_headers();
        self.validate_import_names();

        let mut components = Vec::new();
        for info in self.components.values().cloned().collect::<Vec<_>>() {
            components.push(self.normalize_component(&info));
        }
        components.sort_by_key(|component| component.id);

        let root_document = self.frontend.documents.get(&self.frontend.root);
        let mut root_keys = BTreeMap::new();
        let root = root_document
            .and_then(|document| document.root.as_ref())
            .map_or_else(Vec::new, |root| {
                self.normalize_nodes(&root.nodes, None, false, &mut root_keys)
            });

        self.validate_expanded_structure(&components, &root);
        self.validate_component_cycles(&components);
        self.validate_property_cycles(&components);
        let two_way_groups = build_two_way_groups(&self.two_way_pairs);
        let controls = self
            .controls
            .iter()
            .map(|schema| NormalizedControlType {
                id: self.control_ids[&schema.name],
                name: schema.name.clone(),
                custom: schema.custom,
            })
            .collect();

        NormalizedDocument {
            version: 1,
            types,
            components,
            root,
            controls,
            two_way_groups,
        }
    }

    fn collect_types(&mut self) {
        let builtin_span = Span::new(self.frontend.root, 0, 0);
        for (id, name, items) in BUILTIN_ENUMS {
            self.types.insert(
                name.into(),
                TypeInfo {
                    id,
                    kind: TypeKind::Enum(items.iter().map(|item| (*item).into()).collect()),
                    span: builtin_span,
                },
            );
        }
        let mut next_id = 0u32;
        for document in self.frontend.documents.values() {
            for declaration in &document.enums {
                let items = declaration
                    .items
                    .iter()
                    .map(|item| item.text.clone())
                    .collect();
                self.insert_type(
                    &declaration.name.text,
                    TypeInfo {
                        id: TypeId(next_id),
                        kind: TypeKind::Enum(items),
                        span: declaration.span,
                    },
                );
                next_id += 1;
            }
            for declaration in &document.records {
                self.insert_type(
                    &declaration.name.text,
                    TypeInfo {
                        id: TypeId(next_id),
                        kind: TypeKind::Record,
                        span: declaration.span,
                    },
                );
                next_id += 1;
            }
        }
    }

    fn insert_type(&mut self, name: &str, info: TypeInfo) {
        if matches!(
            name,
            "bool"
                | "int"
                | "string"
                | "optional"
                | "model"
                | "Visibility"
                | "Alignment"
                | "BorderStyle"
                | "SizeTarget"
        ) {
            self.diagnostics.push(Diagnostic::error(
                "reserved-type-name",
                info.span,
                format!("`{name}` is a reserved portable type name"),
            ));
        } else if let Some(previous) = self.types.get(name) {
            self.diagnostics.push(
                Diagnostic::error(
                    "duplicate-type",
                    info.span,
                    format!("duplicate type declaration `{name}`"),
                )
                .related(previous.span, "first declaration is here"),
            );
        } else {
            self.types.insert(name.to_string(), info);
        }
    }

    fn normalize_types(&mut self) -> Vec<NormalizedTypeDecl> {
        let builtin_span = Span::new(self.frontend.root, 0, 0);
        let mut values = BUILTIN_ENUMS
            .iter()
            .map(|(id, name, items)| NormalizedTypeDecl::Enum {
                id: *id,
                name: (*name).into(),
                items: items.iter().map(|item| (*item).into()).collect(),
                span: builtin_span,
            })
            .collect::<Vec<_>>();
        for document in self.frontend.documents.values() {
            for declaration in &document.enums {
                let Some(info) = self.types.get(&declaration.name.text) else {
                    continue;
                };
                let mut names = BTreeMap::new();
                for item in &declaration.items {
                    if let Some(previous) = names.insert(item.text.clone(), item.span) {
                        self.diagnostics.push(
                            Diagnostic::error(
                                "duplicate-enum-item",
                                item.span,
                                format!("duplicate enum item `{}`", item.text),
                            )
                            .related(previous, "first item is here"),
                        );
                    }
                }
                values.push(NormalizedTypeDecl::Enum {
                    id: info.id,
                    name: declaration.name.text.clone(),
                    items: declaration
                        .items
                        .iter()
                        .map(|item| item.text.clone())
                        .collect(),
                    span: declaration.span,
                });
            }
            for declaration in &document.records {
                let Some(info) = self.types.get(&declaration.name.text) else {
                    continue;
                };
                let type_id = info.id;
                let mut names = BTreeMap::new();
                let mut fields = Vec::new();
                let mut resolved_fields = BTreeMap::new();
                for field in &declaration.fields {
                    if let Some(previous) = names.insert(field.name.text.clone(), field.name.span) {
                        self.diagnostics.push(
                            Diagnostic::error(
                                "duplicate-record-field",
                                field.name.span,
                                format!("duplicate record field `{}`", field.name.text),
                            )
                            .related(previous, "first field is here"),
                        );
                    }
                    let ty = self.resolve_type(&field.ty);
                    resolved_fields.insert(field.name.text.clone(), ty.clone());
                    fields.push(NormalizedField {
                        name: field.name.text.clone(),
                        ty,
                        span: field.span,
                    });
                }
                self.record_fields.insert(type_id, resolved_fields);
                values.push(NormalizedTypeDecl::Record {
                    id: type_id,
                    name: declaration.name.text.clone(),
                    fields,
                    span: declaration.span,
                });
            }
        }
        values.sort_by_key(|value| match value {
            NormalizedTypeDecl::Enum { id, .. } | NormalizedTypeDecl::Record { id, .. } => *id,
        });
        values
    }

    fn collect_component_headers(&mut self) {
        let mut next_component = 0u32;
        for document in self.frontend.documents.values() {
            for declaration in &document.components {
                let name = declaration.name.text.clone();
                if self.components.contains_key(&name) || self.controls.resolve(&name).is_some() {
                    let related = self
                        .components
                        .get(&name)
                        .map(|value| value.declaration.span);
                    let mut diagnostic = Diagnostic::error(
                        "duplicate-component",
                        declaration.span,
                        format!("duplicate or reserved component name `{name}`"),
                    );
                    if let Some(previous) = related {
                        diagnostic = diagnostic.related(previous, "first component is here");
                    }
                    self.diagnostics.push(diagnostic);
                    continue;
                }

                let mut properties = BTreeMap::new();
                for property in &declaration.properties {
                    let info = PropertyInfo {
                        id: PropertyId(self.next_property),
                        direction: property.direction,
                        ty: self.resolve_type(&property.ty),
                        span: property.span,
                    };
                    self.next_property += 1;
                    if let Some(previous) = properties.insert(property.name.text.clone(), info) {
                        self.diagnostics.push(
                            Diagnostic::error(
                                "duplicate-property",
                                property.name.span,
                                format!("duplicate property `{}`", property.name.text),
                            )
                            .related(previous.span, "first property is here"),
                        );
                    }
                }
                let mut actions = BTreeMap::new();
                for action in &declaration.actions {
                    let info = ActionInfo {
                        id: ActionId(self.next_action),
                        parameters: action
                            .parameters
                            .iter()
                            .map(|parameter| self.resolve_type(&parameter.ty))
                            .collect(),
                        span: action.span,
                    };
                    self.next_action += 1;
                    if let Some(previous) = actions.insert(action.name.text.clone(), info) {
                        self.diagnostics.push(
                            Diagnostic::error(
                                "duplicate-action",
                                action.name.span,
                                format!("duplicate action `{}`", action.name.text),
                            )
                            .related(previous.span, "first action is here"),
                        );
                    }
                }
                self.components.insert(
                    name,
                    ComponentInfo {
                        id: ComponentId(next_component),
                        declaration: declaration.clone(),
                        properties,
                        actions,
                    },
                );
                next_component += 1;
            }
        }
    }

    fn validate_import_names(&mut self) {
        for document in self.frontend.documents.values() {
            for import in &document.imports {
                for name in &import.names {
                    if !self.types.contains_key(&name.text)
                        && !self.components.contains_key(&name.text)
                    {
                        self.diagnostics.push(Diagnostic::error(
                            "unresolved-import-name",
                            name.span,
                            format!("imported name `{}` does not exist", name.text),
                        ));
                    }
                }
            }
        }
    }

    fn normalize_component(&mut self, info: &ComponentInfo) -> NormalizedComponent {
        let mut properties = Vec::new();
        for declaration in &info.declaration.properties {
            let Some(property_info) = info.properties.get(&declaration.name.text) else {
                continue;
            };
            let default = declaration.default.as_ref().map(|expression| {
                self.normalize_expression(expression, Some(info), Some(&property_info.ty))
            });
            properties.push(NormalizedProperty {
                id: property_info.id,
                name: declaration.name.text.clone(),
                direction: declaration.direction,
                ty: property_info.ty.clone(),
                default,
                span: declaration.span,
            });
        }
        let mut actions = Vec::new();
        for declaration in &info.declaration.actions {
            let Some(action_info) = info.actions.get(&declaration.name.text) else {
                continue;
            };
            actions.push(NormalizedAction {
                id: action_info.id,
                name: declaration.name.text.clone(),
                parameters: declaration
                    .parameters
                    .iter()
                    .zip(&action_info.parameters)
                    .map(|(parameter, ty)| NormalizedField {
                        name: parameter.name.text.clone(),
                        ty: ty.clone(),
                        span: parameter.span,
                    })
                    .collect(),
                span: declaration.span,
            });
        }
        let slot_count = count_children_slots(&info.declaration.nodes);
        if slot_count > 1 {
            self.diagnostics.push(Diagnostic::error(
                "duplicate-children-slot",
                info.declaration.span,
                "a component template may contain `@children` at most once",
            ));
        }
        let mut keys = BTreeMap::new();
        let nodes = self.normalize_nodes(&info.declaration.nodes, Some(info), true, &mut keys);
        NormalizedComponent {
            id: info.id,
            name: info.declaration.name.text.clone(),
            properties,
            actions,
            nodes,
            span: info.declaration.span,
        }
    }

    fn normalize_nodes(
        &mut self,
        nodes: &[Node],
        component: Option<&ComponentInfo>,
        allow_slot: bool,
        keys: &mut BTreeMap<String, Span>,
    ) -> Vec<NormalizedNode> {
        let mut values = Vec::new();
        for node in nodes {
            match node {
                Node::Control(control) => {
                    if let Some(key) = &control.key
                        && let Some(previous) = keys.insert(key.text.clone(), key.span)
                    {
                        self.diagnostics.push(
                            Diagnostic::error(
                                "duplicate-control-key",
                                key.span,
                                format!("duplicate control key `{}`", key.text),
                            )
                            .related(previous, "first key is here"),
                        );
                    }
                    values.push(self.normalize_control_or_component(control, component, keys));
                }
                Node::Conditional(conditional) => {
                    let condition = self.normalize_expression(
                        &conditional.condition,
                        component,
                        Some(&PortableType::Bool),
                    );
                    values.push(NormalizedNode::Conditional(NormalizedConditional {
                        condition,
                        when_true: self.normalize_nodes(
                            &conditional.when_true,
                            component,
                            allow_slot,
                            keys,
                        ),
                        when_false: self.normalize_nodes(
                            &conditional.when_false,
                            component,
                            allow_slot,
                            keys,
                        ),
                        span: conditional.span,
                    }));
                }
                Node::ChildrenSlot(span) => {
                    if allow_slot {
                        values.push(NormalizedNode::ChildrenSlot(*span));
                    } else {
                        self.diagnostics.push(Diagnostic::error(
                            "children-slot-outside-component",
                            *span,
                            "`@children` is valid only in a component template",
                        ));
                    }
                }
                Node::Form(form) => {
                    values.push(self.normalize_form(form, component, keys));
                }
            }
        }
        values
    }

    fn normalize_control_or_component(
        &mut self,
        control: &ControlNode,
        context: Option<&ComponentInfo>,
        keys: &mut BTreeMap<String, Span>,
    ) -> NormalizedNode {
        let name = control.ty.text();
        if let Some(component) = self.components.get(&name).cloned() {
            return NormalizedNode::Component(
                self.normalize_component_instance(control, context, &component, keys),
            );
        }
        let Some(schema) = self.controls.resolve(&name).cloned() else {
            self.diagnostics.push(Diagnostic::error(
                if name.contains('.') {
                    "missing-custom-control"
                } else {
                    "unknown-control"
                },
                control.ty.span,
                format!("unknown control type `{name}`"),
            ));
            return NormalizedNode::Control(NormalizedControl {
                control_type: ControlTypeId(u32::MAX),
                key: control.key.as_ref().map(|key| key.text.clone()),
                properties: Vec::new(),
                events: Vec::new(),
                children: Vec::new(),
                span: control.span,
            });
        };

        let mut properties = Vec::new();
        let mut events = Vec::new();
        let mut children = Vec::new();
        let mut assigned = BTreeMap::new();
        for member in &control.members {
            match member {
                NodeMember::Property(binding) => {
                    if let Some(previous) = assigned.insert(binding.name.text.clone(), binding.span)
                    {
                        self.diagnostics.push(
                            Diagnostic::error(
                                "duplicate-control-property",
                                binding.span,
                                format!(
                                    "property `{}` is assigned more than once",
                                    binding.name.text
                                ),
                            )
                            .related(previous, "first assignment is here"),
                        );
                    }
                    let Some(property) = schema.properties.get(&binding.name.text) else {
                        self.diagnostics.push(Diagnostic::error(
                            "unknown-control-property",
                            binding.name.span,
                            format!("`{name}` has no property `{}`", binding.name.text),
                        ));
                        continue;
                    };
                    let value =
                        self.normalize_expression_for_schema(&binding.value, context, &property.ty);
                    if (!value.dependencies.is_empty() || binding.kind == BindingKind::TwoWay)
                        && !property.bindable
                    {
                        self.diagnostics.push(Diagnostic::error(
                            "non-bindable-control-property",
                            binding.span,
                            format!(
                                "property `{}.{}` is construction-only",
                                schema.name, binding.name.text
                            ),
                        ));
                    }
                    if binding.kind == BindingKind::TwoWay && !property.two_way {
                        self.diagnostics.push(Diagnostic::error(
                            "unsupported-two-way-control-property",
                            binding.span,
                            format!(
                                "property `{}.{}` does not produce editable values",
                                schema.name, binding.name.text
                            ),
                        ));
                    }
                    self.validate_two_way(binding.kind, &value, context, binding.span);
                    properties.push(NormalizedBinding {
                        name: binding.name.text.clone(),
                        kind: normalize_binding_kind(binding.kind),
                        value,
                        impact: property.impact,
                        span: binding.span,
                    });
                }
                NodeMember::Event(binding) => {
                    if !schema.events.contains_key(&binding.name.text) {
                        self.diagnostics.push(Diagnostic::error(
                            "unknown-control-event",
                            binding.name.span,
                            format!("`{name}` has no event `{}`", binding.name.text),
                        ));
                        continue;
                    }
                    let handler = self.normalize_event_handler(&binding.handler, context);
                    events.push(NormalizedEvent {
                        name: binding.name.text.clone(),
                        handler,
                        span: binding.span,
                    });
                }
                NodeMember::Child(child) => {
                    children.extend(self.normalize_nodes(
                        std::slice::from_ref(child),
                        context,
                        true,
                        keys,
                    ));
                }
            }
        }
        self.validate_children(&schema.name, schema.children, &children, control.span);
        NormalizedNode::Control(NormalizedControl {
            control_type: self.control_ids[&schema.name],
            key: control.key.as_ref().map(|key| key.text.clone()),
            properties,
            events,
            children,
            span: control.span,
        })
    }

    fn normalize_component_instance(
        &mut self,
        control: &ControlNode,
        parent: Option<&ComponentInfo>,
        child: &ComponentInfo,
        keys: &mut BTreeMap<String, Span>,
    ) -> NormalizedComponentInstance {
        let mut properties = Vec::new();
        let mut actions = Vec::new();
        let mut projected_children = Vec::new();
        for member in &control.members {
            match member {
                NodeMember::Property(binding) => {
                    let Some(target) = child.properties.get(&binding.name.text) else {
                        self.diagnostics.push(Diagnostic::error(
                            "unknown-component-property",
                            binding.name.span,
                            format!(
                                "component `{}` has no property `{}`",
                                child.declaration.name.text, binding.name.text
                            ),
                        ));
                        continue;
                    };
                    if !matches!(
                        target.direction,
                        PropertyDirection::In | PropertyDirection::InOut
                    ) {
                        self.diagnostics.push(Diagnostic::error(
                            "component-property-not-input",
                            binding.span,
                            format!(
                                "property `{}` is not writable by a caller",
                                binding.name.text
                            ),
                        ));
                    }
                    let value = self.normalize_expression(&binding.value, parent, Some(&target.ty));
                    if binding.kind == BindingKind::TwoWay {
                        if let ExpressionOperation::Property(parent_id) = value.operation {
                            self.two_way_pairs.push((parent_id, target.id));
                        } else {
                            self.diagnostics.push(Diagnostic::error(
                                "invalid-two-way-target",
                                binding.span,
                                "two-way component binding requires one writable property reference",
                            ));
                        }
                    }
                    properties.push(NormalizedBinding {
                        name: binding.name.text.clone(),
                        kind: normalize_binding_kind(binding.kind),
                        value,
                        impact: UpdateImpact::Structure,
                        span: binding.span,
                    });
                }
                NodeMember::Event(binding) => {
                    let Some(child_action) = child.actions.get(&binding.name.text) else {
                        self.diagnostics.push(Diagnostic::error(
                            "unknown-component-action",
                            binding.name.span,
                            format!("component has no action `{}`", binding.name.text),
                        ));
                        continue;
                    };
                    actions.push(NormalizedActionForward {
                        child_action: child_action.id,
                        parent_handler: self.normalize_event_handler(&binding.handler, parent),
                        span: binding.span,
                    });
                }
                NodeMember::Child(node) => projected_children.extend(self.normalize_nodes(
                    std::slice::from_ref(node),
                    parent,
                    false,
                    keys,
                )),
            }
        }
        NormalizedComponentInstance {
            component: child.id,
            key: control.key.as_ref().map(|key| key.text.clone()),
            properties,
            actions,
            projected_children,
            span: control.span,
        }
    }

    fn normalize_form(
        &mut self,
        form: &FormNode,
        component: Option<&ComponentInfo>,
        keys: &mut BTreeMap<String, Span>,
    ) -> NormalizedNode {
        let mut body = Vec::new();
        for field in &form.fields {
            let control_name = match field.kind.text.as_str() {
                "text" => "TextInput",
                "integer" => "IntegerInput",
                "checkbox" => "CheckGroup",
                "choice" => "RadioGroup",
                "select" => "DropDown",
                _ => {
                    self.diagnostics.push(Diagnostic::error(
                        "unknown-form-field-kind",
                        field.kind.span,
                        format!("unknown form field kind `{}`", field.kind.text),
                    ));
                    "TextInput"
                }
            };
            let label_key = format!("{}_label", field.key.text);
            let input_key = format!("{}_input", field.key.text);
            self.insert_generated_key(keys, &label_key, field.span);
            self.insert_generated_key(keys, &input_key, field.span);
            let label = self.synthetic_control(
                "Label",
                Some(label_key),
                vec![("text", self.string_expression(&field.label, field.span))],
                Vec::new(),
                Vec::new(),
                field.span,
            );
            let expected = if matches!(
                control_name,
                "IntegerInput" | "CheckGroup" | "RadioGroup" | "DropDown"
            ) {
                PortableType::Int
            } else {
                PortableType::String
            };
            let value = self.normalize_expression(&field.binding, component, Some(&expected));
            self.validate_two_way(BindingKind::TwoWay, &value, component, field.span);
            let mut bindings = vec![NormalizedBinding {
                name: if control_name == "TextInput" {
                    "value"
                } else {
                    "selected"
                }
                .into(),
                kind: NormalizedBindingKind::TwoWay,
                value,
                impact: UpdateImpact::Paint,
                span: field.span,
            }];
            if let Some(items) = &field.items {
                bindings.push(NormalizedBinding {
                    name: "model".into(),
                    kind: NormalizedBindingKind::OneWay,
                    value: self.normalize_expression_any(items, component),
                    impact: UpdateImpact::Model,
                    span: field.span,
                });
            }
            let input = self.synthetic_control_with_bindings(
                control_name,
                Some(input_key),
                bindings,
                Vec::new(),
                Vec::new(),
                field.span,
            );
            body.push(self.synthetic_control(
                "Row",
                None,
                Vec::new(),
                Vec::new(),
                vec![label, input],
                field.span,
            ));
        }
        let mut action_row = Vec::new();
        for action in &form.actions {
            let key = format!("{}_button", action.key.text);
            self.insert_generated_key(keys, &key, action.span);
            let action_call = self.normalize_action_call(&action.action, component);
            action_row.push(self.synthetic_control(
                "Button",
                Some(key),
                vec![("text", self.string_expression(&action.label, action.span))],
                vec![NormalizedEvent {
                    name: "activated".into(),
                    handler: NormalizedEventHandler::Action(action_call),
                    span: action.span,
                }],
                Vec::new(),
                action.span,
            ));
        }
        if !action_row.is_empty() {
            body.push(self.synthetic_control(
                "Row",
                None,
                Vec::new(),
                Vec::new(),
                action_row,
                form.span,
            ));
        }
        let column = self.synthetic_control(
            "Column",
            Some(format!("{}_body", form.key.text)),
            Vec::new(),
            Vec::new(),
            body,
            form.span,
        );
        self.synthetic_control(
            "Dialog",
            Some(form.key.text.clone()),
            vec![("title", self.string_expression(&form.title, form.span))],
            Vec::new(),
            vec![column],
            form.span,
        )
    }

    fn synthetic_control(
        &self,
        name: &str,
        key: Option<String>,
        properties: Vec<(&str, NormalizedExpression)>,
        events: Vec<NormalizedEvent>,
        children: Vec<NormalizedNode>,
        span: Span,
    ) -> NormalizedNode {
        self.synthetic_control_with_bindings(
            name,
            key,
            properties
                .into_iter()
                .map(|(name, value)| NormalizedBinding {
                    name: name.into(),
                    kind: NormalizedBindingKind::OneWay,
                    value,
                    impact: self
                        .controls
                        .resolve(name)
                        .map_or(UpdateImpact::Paint, |_| UpdateImpact::Paint),
                    span,
                })
                .collect(),
            events,
            children,
            span,
        )
    }

    fn synthetic_control_with_bindings(
        &self,
        name: &str,
        key: Option<String>,
        properties: Vec<NormalizedBinding>,
        events: Vec<NormalizedEvent>,
        children: Vec<NormalizedNode>,
        span: Span,
    ) -> NormalizedNode {
        NormalizedNode::Control(NormalizedControl {
            control_type: self.control_ids[name],
            key,
            properties,
            events,
            children,
            span,
        })
    }

    fn string_expression(&self, value: &str, span: Span) -> NormalizedExpression {
        NormalizedExpression {
            ty: ExpressionType::Value(PortableType::String),
            operation: ExpressionOperation::Constant(UiValue::String(value.into())),
            dependencies: BTreeSet::new(),
            span,
        }
    }

    fn insert_generated_key(&mut self, keys: &mut BTreeMap<String, Span>, key: &str, span: Span) {
        if let Some(previous) = keys.insert(key.to_string(), span) {
            self.diagnostics.push(
                Diagnostic::error(
                    "duplicate-control-key",
                    span,
                    format!("generated form key `{key}` conflicts with another key"),
                )
                .related(previous, "first key is here"),
            );
        }
    }

    fn validate_children(
        &mut self,
        name: &str,
        rule: ChildRule,
        children: &[NormalizedNode],
        span: Span,
    ) {
        let valid = match rule {
            ChildRule::None => children.is_empty(),
            ChildRule::Any => true,
            ChildRule::ExactlyOne => children.len() == 1,
            ChildRule::TabPages => children
                .iter()
                .all(|child| self.node_is_control(child, "TabPage")),
            ChildRule::MenuItems => children.iter().all(|child| {
                self.node_is_control(child, "Menu") || self.node_is_control(child, "MenuItem")
            }),
            ChildRule::StatusItems => children
                .iter()
                .all(|child| self.node_is_control(child, "StatusItem")),
        };
        if !valid {
            self.diagnostics.push(Diagnostic::error(
                "invalid-control-children",
                span,
                format!("children do not satisfy the `{name}` child contract"),
            ));
        }
    }

    fn node_is_control(&self, node: &NormalizedNode, name: &str) -> bool {
        matches!(node, NormalizedNode::Control(control) if control.control_type == self.control_ids[name])
    }

    fn normalize_expression_for_schema(
        &mut self,
        expression: &Expression,
        component: Option<&ComponentInfo>,
        expected: &SchemaType,
    ) -> NormalizedExpression {
        let value = self.normalize_expression_any(expression, component);
        if !schema_accepts(expected, &value.ty, &self.types) && value.ty != ExpressionType::Error {
            self.diagnostics.push(Diagnostic::error(
                "binding-type-mismatch",
                expression.span(),
                format!("expression type does not match schema type {expected:?}"),
            ));
        }
        value
    }

    fn normalize_expression(
        &mut self,
        expression: &Expression,
        component: Option<&ComponentInfo>,
        expected: Option<&PortableType>,
    ) -> NormalizedExpression {
        let mut value = self.normalize_expression_any(expression, component);
        if let Some(expected) = expected {
            if matches!(expression, Expression::None(_))
                && matches!(expected, PortableType::Optional(_))
            {
                value.ty = ExpressionType::Value(expected.clone());
            }
            if value.ty != ExpressionType::Value(expected.clone())
                && value.ty != ExpressionType::Error
            {
                self.diagnostics.push(Diagnostic::error(
                    "expression-type-mismatch",
                    expression.span(),
                    format!("expected {expected:?}, found {:?}", value.ty),
                ));
            }
        }
        value
    }

    fn normalize_expression_any(
        &mut self,
        expression: &Expression,
        component: Option<&ComponentInfo>,
    ) -> NormalizedExpression {
        match expression {
            Expression::Bool(value, span) => {
                constant(*span, PortableType::Bool, UiValue::Bool(*value))
            }
            Expression::Integer(value, span) => {
                constant(*span, PortableType::Int, UiValue::Int(*value))
            }
            Expression::String(value, span) => {
                constant(*span, PortableType::String, UiValue::String(value.clone()))
            }
            Expression::None(span) => NormalizedExpression {
                ty: ExpressionType::Error,
                operation: ExpressionOperation::Constant(UiValue::Optional(None)),
                dependencies: BTreeSet::new(),
                span: *span,
            },
            Expression::Array(values, span) => {
                let values = values
                    .iter()
                    .map(|value| self.normalize_expression_any(value, component))
                    .collect::<Vec<_>>();
                let item_type = values
                    .first()
                    .map_or(ExpressionType::Error, |value| value.ty.clone());
                if values.iter().any(|value| value.ty != item_type) {
                    self.diagnostics.push(Diagnostic::error(
                        "array-item-type-mismatch",
                        *span,
                        "array items must have one portable type",
                    ));
                }
                let dependencies = union_dependencies(values.iter());
                NormalizedExpression {
                    ty: ExpressionType::Array(Box::new(item_type)),
                    operation: ExpressionOperation::Array(values),
                    dependencies,
                    span: *span,
                }
            }
            Expression::Reference(name) => self.normalize_reference(name, component),
            Expression::Call {
                callee,
                arguments,
                span,
            } => self.normalize_builtin(callee, arguments, *span, component),
            Expression::Index {
                target,
                index,
                span,
            } => {
                let target = self.normalize_expression_any(target, component);
                let index = self.normalize_expression(index, component, Some(&PortableType::Int));
                let ty = match &target.ty {
                    ExpressionType::Array(item) => (**item).clone(),
                    ExpressionType::Value(PortableType::Model(item)) => {
                        ExpressionType::Value((**item).clone())
                    }
                    _ => {
                        self.diagnostics.push(Diagnostic::error(
                            "not-indexable",
                            *span,
                            "only arrays and models may be indexed",
                        ));
                        ExpressionType::Error
                    }
                };
                let dependencies = union_dependencies([&target, &index]);
                NormalizedExpression {
                    ty,
                    operation: ExpressionOperation::Builtin {
                        name: "index".into(),
                        arguments: vec![target, index],
                    },
                    dependencies,
                    span: *span,
                }
            }
            Expression::Field {
                target,
                field,
                span,
            } => {
                let target = self.normalize_expression_any(target, component);
                let ty = match &target.ty {
                    ExpressionType::Value(PortableType::Record(type_id)) => self
                        .record_fields
                        .get(type_id)
                        .and_then(|fields| fields.get(&field.text))
                        .cloned()
                        .map(ExpressionType::Value)
                        .unwrap_or_else(|| {
                            self.diagnostics.push(Diagnostic::error(
                                "unknown-record-field",
                                field.span,
                                format!("record has no field `{}`", field.text),
                            ));
                            ExpressionType::Error
                        }),
                    _ => {
                        self.diagnostics.push(Diagnostic::error(
                            "field-access-on-non-record",
                            *span,
                            "field access requires a record value",
                        ));
                        ExpressionType::Error
                    }
                };
                let dependencies = target.dependencies.clone();
                NormalizedExpression {
                    ty,
                    operation: ExpressionOperation::Builtin {
                        name: format!("field:{}", field.text),
                        arguments: vec![target],
                    },
                    dependencies,
                    span: *span,
                }
            }
            Expression::Unary {
                operator,
                value,
                span,
            } => {
                let expected = match operator {
                    UnaryOperator::Not => PortableType::Bool,
                    UnaryOperator::Negate => PortableType::Int,
                };
                let value = self.normalize_expression(value, component, Some(&expected));
                NormalizedExpression {
                    ty: ExpressionType::Value(expected),
                    dependencies: value.dependencies.clone(),
                    operation: ExpressionOperation::Unary {
                        operator: *operator,
                        value: Box::new(value),
                    },
                    span: *span,
                }
            }
            Expression::Binary {
                operator,
                left,
                right,
                span,
            } => self.normalize_binary(*operator, left, right, *span, component),
            Expression::Conditional {
                condition,
                when_true,
                when_false,
                span,
            } => {
                let condition =
                    self.normalize_expression(condition, component, Some(&PortableType::Bool));
                let when_true = self.normalize_expression_any(when_true, component);
                let when_false = self.normalize_expression_any(when_false, component);
                if when_true.ty != when_false.ty {
                    self.diagnostics.push(Diagnostic::error(
                        "conditional-branch-type-mismatch",
                        *span,
                        "conditional branches must have the same type",
                    ));
                }
                let dependencies = union_dependencies([&condition, &when_true, &when_false]);
                NormalizedExpression {
                    ty: when_true.ty.clone(),
                    operation: ExpressionOperation::Conditional {
                        condition: Box::new(condition),
                        when_true: Box::new(when_true),
                        when_false: Box::new(when_false),
                    },
                    dependencies,
                    span: *span,
                }
            }
            Expression::Error(span) => error_expression(*span),
        }
    }

    fn normalize_reference(
        &mut self,
        name: &QualifiedName,
        component: Option<&ComponentInfo>,
    ) -> NormalizedExpression {
        if name.parts.len() == 2 && name.parts[0].text == "self" {
            if let Some(property) =
                component.and_then(|component| component.properties.get(&name.parts[1].text))
            {
                return NormalizedExpression {
                    ty: ExpressionType::Value(property.ty.clone()),
                    operation: ExpressionOperation::Property(property.id),
                    dependencies: BTreeSet::from([property.id]),
                    span: name.span,
                };
            }
            self.diagnostics.push(Diagnostic::error(
                "unknown-property-reference",
                name.span,
                format!("unknown component property `{}`", name.parts[1].text),
            ));
            return error_expression(name.span);
        }
        if name.parts.len() == 2
            && let Some(info) = self.types.get(&name.parts[0].text)
            && let TypeKind::Enum(items) = &info.kind
            && let Some(index) = items.iter().position(|item| item == &name.parts[1].text)
        {
            return NormalizedExpression {
                ty: ExpressionType::Value(PortableType::Enum(info.id)),
                operation: ExpressionOperation::EnumVariant {
                    ty: info.id,
                    variant: index as u32,
                },
                dependencies: BTreeSet::new(),
                span: name.span,
            };
        }
        self.diagnostics.push(Diagnostic::error(
            "unresolved-reference",
            name.span,
            format!("cannot resolve `{}`", name.text()),
        ));
        error_expression(name.span)
    }

    fn normalize_builtin(
        &mut self,
        callee: &Expression,
        arguments: &[Expression],
        span: Span,
        component: Option<&ComponentInfo>,
    ) -> NormalizedExpression {
        let Expression::Reference(name) = callee else {
            self.diagnostics.push(Diagnostic::error(
                "unsupported-call",
                span,
                "only documented pure built-ins may appear in expressions",
            ));
            return error_expression(span);
        };
        if name.parts.len() != 1 {
            self.diagnostics.push(Diagnostic::error(
                "host-call-in-expression",
                span,
                "host actions are allowed only as event targets",
            ));
            return error_expression(span);
        }
        let name = &name.parts[0].text;
        let values = arguments
            .iter()
            .map(|argument| self.normalize_expression_any(argument, component))
            .collect::<Vec<_>>();
        let ty = match name.as_str() {
            "string" | "format" => ExpressionType::Value(PortableType::String),
            "int" | "length" | "min" | "max" | "clamp" => ExpressionType::Value(PortableType::Int),
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    "unknown-builtin",
                    span,
                    format!("unknown pure built-in `{name}`"),
                ));
                ExpressionType::Error
            }
        };
        let valid_arity = match name.as_str() {
            "string" | "int" | "length" => values.len() == 1,
            "min" | "max" => values.len() == 2,
            "clamp" => values.len() == 3,
            "format" => !values.is_empty(),
            _ => true,
        };
        if !valid_arity {
            self.diagnostics.push(Diagnostic::error(
                "builtin-arity",
                span,
                format!("invalid argument count for `{name}`"),
            ));
        }
        if valid_arity {
            match name.as_str() {
                "int"
                    if !matches!(
                        values[0].ty,
                        ExpressionType::Value(PortableType::Int | PortableType::String)
                    ) =>
                {
                    self.diagnostics.push(Diagnostic::error(
                        "builtin-argument-type",
                        values[0].span,
                        "`int` accepts an int or string",
                    ));
                }
                "length"
                    if !matches!(
                        values[0].ty,
                        ExpressionType::Value(PortableType::String | PortableType::Model(_))
                            | ExpressionType::Array(_)
                    ) =>
                {
                    self.diagnostics.push(Diagnostic::error(
                        "builtin-argument-type",
                        values[0].span,
                        "`length` accepts a string, array, or model",
                    ));
                }
                "min" | "max" | "clamp"
                    if values
                        .iter()
                        .any(|value| value.ty != ExpressionType::Value(PortableType::Int)) =>
                {
                    self.diagnostics.push(Diagnostic::error(
                        "builtin-argument-type",
                        span,
                        format!("`{name}` accepts only int arguments"),
                    ));
                }
                "format" if values[0].ty != ExpressionType::Value(PortableType::String) => {
                    self.diagnostics.push(Diagnostic::error(
                        "builtin-argument-type",
                        values[0].span,
                        "the first `format` argument must be a string",
                    ));
                }
                _ => {}
            }
        }
        let dependencies = union_dependencies(values.iter());
        NormalizedExpression {
            ty,
            operation: ExpressionOperation::Builtin {
                name: name.clone(),
                arguments: values,
            },
            dependencies,
            span,
        }
    }

    fn normalize_binary(
        &mut self,
        operator: BinaryOperator,
        left: &Expression,
        right: &Expression,
        span: Span,
        component: Option<&ComponentInfo>,
    ) -> NormalizedExpression {
        let left = self.normalize_expression_any(left, component);
        let right = self.normalize_expression_any(right, component);
        let ty = match operator {
            BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Remainder
            | BinaryOperator::Subtract => {
                self.expect_expression_type(&left, &PortableType::Int);
                self.expect_expression_type(&right, &PortableType::Int);
                ExpressionType::Value(PortableType::Int)
            }
            BinaryOperator::Add => {
                if left.ty == ExpressionType::Value(PortableType::String)
                    && right.ty == ExpressionType::Value(PortableType::String)
                {
                    ExpressionType::Value(PortableType::String)
                } else {
                    self.expect_expression_type(&left, &PortableType::Int);
                    self.expect_expression_type(&right, &PortableType::Int);
                    ExpressionType::Value(PortableType::Int)
                }
            }
            BinaryOperator::Less
            | BinaryOperator::LessEqual
            | BinaryOperator::Greater
            | BinaryOperator::GreaterEqual => {
                self.expect_expression_type(&left, &PortableType::Int);
                self.expect_expression_type(&right, &PortableType::Int);
                ExpressionType::Value(PortableType::Bool)
            }
            BinaryOperator::Equal | BinaryOperator::NotEqual => {
                if left.ty != right.ty {
                    self.diagnostics.push(Diagnostic::error(
                        "comparison-type-mismatch",
                        span,
                        "equality operands must have the same type",
                    ));
                }
                ExpressionType::Value(PortableType::Bool)
            }
            BinaryOperator::And | BinaryOperator::Or => {
                self.expect_expression_type(&left, &PortableType::Bool);
                self.expect_expression_type(&right, &PortableType::Bool);
                ExpressionType::Value(PortableType::Bool)
            }
        };
        let dependencies = union_dependencies([&left, &right]);
        NormalizedExpression {
            ty,
            operation: ExpressionOperation::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            },
            dependencies,
            span,
        }
    }

    fn expect_expression_type(&mut self, value: &NormalizedExpression, expected: &PortableType) {
        if value.ty != ExpressionType::Value(expected.clone()) && value.ty != ExpressionType::Error
        {
            self.diagnostics.push(Diagnostic::error(
                "operator-type-mismatch",
                value.span,
                format!("expected {expected:?}, found {:?}", value.ty),
            ));
        }
    }

    fn normalize_action_call(
        &mut self,
        expression: &Expression,
        component: Option<&ComponentInfo>,
    ) -> NormalizedActionCall {
        let Expression::Call {
            callee,
            arguments,
            span,
        } = expression
        else {
            self.diagnostics.push(Diagnostic::error(
                "expected-action-call",
                expression.span(),
                "event target must be one typed action call",
            ));
            return NormalizedActionCall {
                action: ActionId(u32::MAX),
                arguments: Vec::new(),
                span: expression.span(),
            };
        };
        let Expression::Reference(name) = callee.as_ref() else {
            self.diagnostics.push(Diagnostic::error(
                "expected-action-reference",
                callee.span(),
                "action call target must be `self.action`",
            ));
            return NormalizedActionCall {
                action: ActionId(u32::MAX),
                arguments: Vec::new(),
                span: *span,
            };
        };
        let action = if name.parts.len() == 2 && name.parts[0].text == "self" {
            component.and_then(|component| component.actions.get(&name.parts[1].text))
        } else {
            None
        };
        let Some(action) = action.cloned() else {
            self.diagnostics.push(Diagnostic::error(
                "unknown-action",
                name.span,
                format!("unknown action `{}`", name.text()),
            ));
            return NormalizedActionCall {
                action: ActionId(u32::MAX),
                arguments: Vec::new(),
                span: *span,
            };
        };
        if arguments.len() != action.parameters.len() {
            self.diagnostics.push(Diagnostic::error(
                "action-arity",
                *span,
                "action call argument count does not match its declaration",
            ));
        }
        let arguments = arguments
            .iter()
            .enumerate()
            .map(|(index, argument)| {
                self.normalize_expression(argument, component, action.parameters.get(index))
            })
            .collect();
        NormalizedActionCall {
            action: action.id,
            arguments,
            span: *span,
        }
    }

    fn normalize_event_handler(
        &mut self,
        handler: &EventHandler,
        component: Option<&ComponentInfo>,
    ) -> NormalizedEventHandler {
        match handler {
            EventHandler::Action(action) => {
                NormalizedEventHandler::Action(self.normalize_action_call(action, component))
            }
            EventHandler::Assignment {
                target,
                value,
                span,
            } => {
                let property = match target {
                    Expression::Reference(name)
                        if name.parts.len() == 2 && name.parts[0].text == "self" =>
                    {
                        component
                            .and_then(|component| component.properties.get(&name.parts[1].text))
                    }
                    _ => None,
                };
                let Some(property) = property.cloned() else {
                    self.diagnostics.push(Diagnostic::error(
                        "invalid-assignment-target",
                        target.span(),
                        "assignment target must be one property of the lexical component: `self.property`",
                    ));
                    return NormalizedEventHandler::Assignment(NormalizedAssignment {
                        property: PropertyId(u32::MAX),
                        value: self.normalize_expression(value, component, None),
                        span: *span,
                    });
                };
                if property.direction == PropertyDirection::In {
                    self.diagnostics.push(Diagnostic::error(
                        "read-only-property-write",
                        target.span(),
                        "an `in` property cannot receive UI writes",
                    ));
                }
                NormalizedEventHandler::Assignment(NormalizedAssignment {
                    property: property.id,
                    value: self.normalize_expression(value, component, Some(&property.ty)),
                    span: *span,
                })
            }
        }
    }

    fn validate_two_way(
        &mut self,
        kind: BindingKind,
        value: &NormalizedExpression,
        component: Option<&ComponentInfo>,
        span: Span,
    ) {
        if kind != BindingKind::TwoWay {
            return;
        }
        let ExpressionOperation::Property(id) = value.operation else {
            self.diagnostics.push(Diagnostic::error(
                "invalid-two-way-target",
                span,
                "two-way binding requires exactly one writable property reference",
            ));
            return;
        };
        let property = component
            .and_then(|component| component.properties.values().find(|value| value.id == id));
        if property.is_some_and(|property| property.direction == PropertyDirection::In) {
            self.diagnostics.push(Diagnostic::error(
                "read-only-property-write",
                span,
                "an `in` property cannot receive UI writes",
            ));
        }
    }

    fn resolve_type(&mut self, ty: &TypeRef) -> PortableType {
        match ty {
            TypeRef::Named(name) => match name.text().as_str() {
                "bool" => PortableType::Bool,
                "int" => PortableType::Int,
                "string" => PortableType::String,
                other => match self.types.get(other) {
                    Some(info) => match info.kind {
                        TypeKind::Enum(_) => PortableType::Enum(info.id),
                        TypeKind::Record => PortableType::Record(info.id),
                    },
                    None => {
                        self.diagnostics.push(Diagnostic::error(
                            "unknown-type",
                            name.span,
                            format!("unknown portable type `{other}`"),
                        ));
                        PortableType::String
                    }
                },
            },
            TypeRef::Optional(inner, _) => {
                PortableType::Optional(Box::new(self.resolve_type(inner)))
            }
            TypeRef::Model(inner, span) => {
                let inner = self.resolve_type(inner);
                if !matches!(inner, PortableType::Record(_) | PortableType::String) {
                    self.diagnostics.push(Diagnostic::error(
                        "invalid-model-item-type",
                        *span,
                        "model item type must be a record or string",
                    ));
                }
                PortableType::Model(Box::new(inner))
            }
        }
    }

    fn validate_component_cycles(&mut self, components: &[NormalizedComponent]) {
        let graph = components
            .iter()
            .map(|component| {
                let mut targets = BTreeSet::new();
                collect_component_targets(&component.nodes, &mut targets);
                (component.id, targets)
            })
            .collect::<BTreeMap<_, _>>();
        let mut complete = BTreeSet::new();
        for component in components {
            if graph_cycle_from(component.id, &graph, &mut complete) {
                self.diagnostics.push(Diagnostic::error(
                    "component-cycle",
                    component.span,
                    format!("component `{}` recursively contains itself", component.name),
                ));
            }
        }
    }

    fn validate_property_cycles(&mut self, components: &[NormalizedComponent]) {
        let mut graph = BTreeMap::new();
        let mut spans = BTreeMap::new();
        for component in components {
            for property in &component.properties {
                graph.insert(
                    property.id,
                    property
                        .default
                        .as_ref()
                        .map_or_else(BTreeSet::new, |value| value.dependencies.clone()),
                );
                spans.insert(property.id, property.span);
            }
        }
        let mut complete = BTreeSet::new();
        for property in graph.keys().copied().collect::<Vec<_>>() {
            if graph_cycle_from(property, &graph, &mut complete) {
                self.diagnostics.push(Diagnostic::error(
                    "property-dependency-cycle",
                    spans[&property],
                    "one-way property dependencies contain a cycle",
                ));
            }
        }
    }

    fn validate_expanded_structure(
        &mut self,
        components: &[NormalizedComponent],
        root: &[NormalizedNode],
    ) {
        let by_id = components
            .iter()
            .map(|component| (component.id, component))
            .collect::<BTreeMap<_, _>>();

        for component in components {
            if let Err(limit) = validate_expanded_nodes(&component.nodes, &by_id, None, 1, 1) {
                self.push_structure_limit(limit);
                return;
            }
        }

        if let Err(limit) = validate_expanded_nodes(root, &by_id, None, 0, 0) {
            self.push_structure_limit(limit);
        }
    }

    fn push_structure_limit(&mut self, limit: StructureLimit) {
        let (category, span, message) = match limit {
            StructureLimit::Control(span) => (
                "control-depth-limit",
                span,
                format!(
                    "expanded retained structure exceeds the depth limit of {MAX_CONTROL_DEPTH}"
                ),
            ),
            StructureLimit::Component(span) => (
                "component-expansion-limit",
                span,
                format!(
                    "component expansion exceeds the depth limit of {MAX_COMPONENT_EXPANSION_DEPTH}"
                ),
            ),
        };
        self.diagnostics
            .push(Diagnostic::error(category, span, message));
    }
}

fn normalize_binding_kind(kind: BindingKind) -> NormalizedBindingKind {
    match kind {
        BindingKind::OneWay => NormalizedBindingKind::OneWay,
        BindingKind::TwoWay => NormalizedBindingKind::TwoWay,
    }
}

fn constant(span: Span, ty: PortableType, value: UiValue) -> NormalizedExpression {
    NormalizedExpression {
        ty: ExpressionType::Value(ty),
        operation: ExpressionOperation::Constant(value),
        dependencies: BTreeSet::new(),
        span,
    }
}

fn error_expression(span: Span) -> NormalizedExpression {
    NormalizedExpression {
        ty: ExpressionType::Error,
        operation: ExpressionOperation::Error,
        dependencies: BTreeSet::new(),
        span,
    }
}

fn union_dependencies<'a>(
    values: impl IntoIterator<Item = &'a NormalizedExpression>,
) -> BTreeSet<PropertyId> {
    values
        .into_iter()
        .flat_map(|value| value.dependencies.iter().copied())
        .collect()
}

fn schema_accepts(
    schema: &SchemaType,
    actual: &ExpressionType,
    types: &BTreeMap<String, TypeInfo>,
) -> bool {
    match (schema, actual) {
        (SchemaType::Bool, ExpressionType::Value(PortableType::Bool))
        | (SchemaType::Int, ExpressionType::Value(PortableType::Int))
        | (SchemaType::String, ExpressionType::Value(PortableType::String)) => true,
        (SchemaType::Optional(expected), ExpressionType::Value(PortableType::Optional(actual))) => {
            schema_accepts(expected, &ExpressionType::Value((**actual).clone()), types)
        }
        (SchemaType::Optional(expected), actual) => schema_accepts(expected, actual, types),
        (SchemaType::Model(expected), ExpressionType::Value(PortableType::Model(actual))) => {
            if matches!(expected.as_ref(), SchemaType::Named(name) if name == "record") {
                matches!(actual.as_ref(), PortableType::Record(_))
            } else {
                schema_accepts(expected, &ExpressionType::Value((**actual).clone()), types)
            }
        }
        (SchemaType::Array(expected), ExpressionType::Array(actual)) => match actual.as_ref() {
            ExpressionType::Value(value) => {
                schema_accepts(expected, &ExpressionType::Value(value.clone()), types)
            }
            other => schema_accepts(expected, other, types),
        },
        (SchemaType::Named(name), ExpressionType::Value(PortableType::Enum(id))) => {
            types.get(name).is_some_and(|info| info.id == *id)
        }
        (_, ExpressionType::Error) => true,
        _ => false,
    }
}

fn count_children_slots(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            Node::ChildrenSlot(_) => 1,
            Node::Control(control) => control
                .members
                .iter()
                .map(|member| match member {
                    NodeMember::Child(child) => count_children_slots(std::slice::from_ref(child)),
                    NodeMember::Property(_) | NodeMember::Event(_) => 0,
                })
                .sum(),
            Node::Conditional(value) => {
                count_children_slots(&value.when_true) + count_children_slots(&value.when_false)
            }
            Node::Form(_) => 0,
        })
        .sum()
}

fn collect_component_targets(nodes: &[NormalizedNode], values: &mut BTreeSet<ComponentId>) {
    for node in nodes {
        match node {
            NormalizedNode::Component(instance) => {
                values.insert(instance.component);
                collect_component_targets(&instance.projected_children, values);
            }
            NormalizedNode::Control(control) => {
                collect_component_targets(&control.children, values)
            }
            NormalizedNode::Conditional(conditional) => {
                collect_component_targets(&conditional.when_true, values);
                collect_component_targets(&conditional.when_false, values);
            }
            NormalizedNode::ChildrenSlot(_) => {}
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum StructureLimit {
    Control(Span),
    Component(Span),
}

fn validate_expanded_nodes(
    nodes: &[NormalizedNode],
    components: &BTreeMap<ComponentId, &NormalizedComponent>,
    projection: Option<&[NormalizedNode]>,
    structural_depth: usize,
    component_depth: usize,
) -> Result<(), StructureLimit> {
    for node in nodes {
        let next_structural_depth = structural_depth + 1;
        if next_structural_depth > MAX_CONTROL_DEPTH {
            return Err(StructureLimit::Control(normalized_node_span(node)));
        }
        match node {
            NormalizedNode::Control(control) => validate_expanded_nodes(
                &control.children,
                components,
                projection,
                next_structural_depth,
                component_depth,
            )?,
            NormalizedNode::Conditional(conditional) => {
                validate_expanded_nodes(
                    &conditional.when_true,
                    components,
                    projection,
                    next_structural_depth,
                    component_depth,
                )?;
                validate_expanded_nodes(
                    &conditional.when_false,
                    components,
                    projection,
                    next_structural_depth,
                    component_depth,
                )?;
            }
            NormalizedNode::Component(instance) => {
                let next_component_depth = component_depth + 1;
                if next_component_depth > MAX_COMPONENT_EXPANSION_DEPTH {
                    return Err(StructureLimit::Component(instance.span));
                }
                let Some(component) = components.get(&instance.component) else {
                    continue;
                };
                validate_expanded_nodes(
                    &component.nodes,
                    components,
                    Some(&instance.projected_children),
                    next_structural_depth,
                    next_component_depth,
                )?;
            }
            NormalizedNode::ChildrenSlot(_) => {
                if let Some(projected) = projection {
                    validate_expanded_nodes(
                        projected,
                        components,
                        None,
                        structural_depth,
                        component_depth,
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn normalized_node_span(node: &NormalizedNode) -> Span {
    match node {
        NormalizedNode::Control(control) => control.span,
        NormalizedNode::Component(component) => component.span,
        NormalizedNode::Conditional(conditional) => conditional.span,
        NormalizedNode::ChildrenSlot(span) => *span,
    }
}

fn graph_cycle_from<T>(
    start: T,
    graph: &BTreeMap<T, BTreeSet<T>>,
    complete: &mut BTreeSet<T>,
) -> bool
where
    T: Copy + Ord,
{
    if complete.contains(&start) {
        return false;
    }
    let mut active = BTreeSet::from([start]);
    let mut stack = vec![(
        start,
        graph
            .get(&start)
            .map_or_else(Vec::new, |targets| targets.iter().copied().collect()),
        0usize,
    )];

    while !stack.is_empty() {
        let next = {
            let (_, targets, index) = stack.last_mut().unwrap();
            if *index < targets.len() {
                let target = targets[*index];
                *index += 1;
                Some(target)
            } else {
                None
            }
        };
        if let Some(target) = next {
            if active.contains(&target) {
                return true;
            }
            if complete.contains(&target) {
                continue;
            }
            active.insert(target);
            stack.push((
                target,
                graph
                    .get(&target)
                    .map_or_else(Vec::new, |targets| targets.iter().copied().collect()),
                0,
            ));
        } else {
            let (node, _, _) = stack.pop().unwrap();
            active.remove(&node);
            complete.insert(node);
        }
    }
    false
}

fn build_two_way_groups(pairs: &[(PropertyId, PropertyId)]) -> Vec<Vec<PropertyId>> {
    let mut groups: Vec<BTreeSet<PropertyId>> = Vec::new();
    for (left, right) in pairs {
        let matching = groups
            .iter()
            .enumerate()
            .filter_map(|(index, group)| {
                (group.contains(left) || group.contains(right)).then_some(index)
            })
            .collect::<Vec<_>>();
        if matching.is_empty() {
            groups.push(BTreeSet::from([*left, *right]));
        } else {
            let first = matching[0];
            groups[first].insert(*left);
            groups[first].insert(*right);
            for index in matching.into_iter().skip(1).rev() {
                let merged = groups.remove(index);
                groups[first].extend(merged);
            }
        }
    }
    groups
        .into_iter()
        .map(|group| group.into_iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declarative::fvui::{MemorySourceResolver, compile};

    fn analyze_text(source: &str) -> AnalysisOutput {
        let frontend = compile("test.fvui", source, &MemorySourceResolver::new());
        analyze(&frontend, &ControlRegistry::standard())
    }

    fn nested_control_source(depth: usize) -> String {
        assert!(depth > 0);
        let mut source = String::from("fvui 1; ui {");
        for index in 0..depth - 1 {
            source.push_str(&format!(" Column c{index} {{"));
        }
        source.push_str(" Text leaf { text: \"ok\"; }");
        for _ in 0..depth - 1 {
            source.push_str(" }");
        }
        source.push_str(" }");
        source
    }

    fn component_chain_source(depth: usize) -> String {
        assert!(depth > 0);
        let mut source = String::from("fvui 1;");
        for index in 0..depth {
            source.push_str(&format!(" component C{index} {{"));
            if index + 1 < depth {
                source.push_str(&format!(" C{} child {{}}", index + 1));
            } else {
                source.push_str(" Text leaf { text: \"ok\"; }");
            }
            source.push_str(" }");
        }
        source.push_str(" ui { C0 root {} }");
        source
    }

    fn projected_depth_source(wrapper_count: usize, tail_depth: usize) -> String {
        let mut source = String::from("fvui 1; component Wrap { Column body { @children; } } ui {");
        for index in 0..wrapper_count {
            source.push_str(&format!(" Wrap w{index} {{"));
        }
        for index in 0..tail_depth - 1 {
            source.push_str(&format!(" Column tail{index} {{"));
        }
        source.push_str(" Text leaf { text: \"ok\"; }");
        for _ in 0..tail_depth - 1 {
            source.push_str(" }");
        }
        for _ in 0..wrapper_count {
            source.push_str(" }");
        }
        source.push_str(" }");
        source
    }

    #[test]
    fn normalizes_typed_components_controls_and_actions() {
        let output = analyze_text(
            r#"fvui 1;
               component ProfileEditor {
                   in-out property<string> name = "";
                   action save(string name);
                   Dialog root {
                       Column body {
                           TextInput field { value <=> self.name; }
                           Button save { on activated: self.save(self.name); }
                       }
                   }
               }
               ui { ProfileEditor editor {} }"#,
        );
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        let document = output.document.unwrap();
        assert_eq!(document.components.len(), 1);
        assert!(document.print().contains("component ProfileEditor"));
    }

    #[test]
    fn normalizes_local_assignments_and_preserves_action_handlers() {
        let output = analyze_text(
            r#"fvui 1;
               component Pager {
                   private property<int> page = 0;
                   out property<bool> touched = false;
                   in-out property<string> name = "Ada";
                   action accepted(string name);
                   Button next { on activated: self.page = self.page + 1; }
                   Button touch { on activated: self.touched = true; }
                   Button clear { on activated: self.name = ""; }
                   Button accept { on activated: self.accepted(self.name); }
               }
               ui { Pager pager {} }"#,
        );
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        let printed = output.document.unwrap().print();
        assert!(printed.contains("event activated -> property#0 = Add(property#0,int(1))"));
        assert!(printed.contains("event activated -> property#1 = bool(true)"));
        assert!(printed.contains("event activated -> property#2 = string(\"\")"));
        assert!(printed.contains("event activated -> action#0(property#2)"));
    }

    #[test]
    fn rejects_invalid_local_assignment_targets_directions_and_types() {
        let output = analyze_text(
            r#"fvui 1;
               component Bad {
                   in property<int> input = 0;
                   private property<int> page = 0;
                   Button readonly { on activated: self.input = 1; }
                   Button missing { on activated: self.missing = 1; }
                   Button foreign { on activated: other.page = 1; }
                   Button nested { on activated: self.page.value = 1; }
                   Button indexed { on activated: self.page[0] = 1; }
                   Button mismatch { on activated: self.page = "wrong"; }
               }"#,
        );
        let categories = output
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.category.as_str())
            .collect::<Vec<_>>();
        assert!(categories.contains(&"read-only-property-write"));
        assert_eq!(
            categories
                .iter()
                .filter(|category| **category == "invalid-assignment-target")
                .count(),
            4
        );
        assert!(categories.contains(&"expression-type-mismatch"));
    }

    #[test]
    fn rejects_direction_type_child_and_action_errors() {
        let output = analyze_text(
            r#"fvui 1;
               component Bad {
                   in property<string> name = "";
                   Button button {
                       text <=> self.name;
                       Text child { text: 7; }
                       on activated: self.missing();
                   }
               }"#,
        );
        let categories = output
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.category.as_str())
            .collect::<BTreeSet<_>>();
        assert!(categories.contains("read-only-property-write"));
        assert!(categories.contains("invalid-control-children"));
        assert!(categories.contains("unknown-action"));
    }

    #[test]
    fn resolves_model_record_fields_optionals_and_pure_builtins() {
        let output = analyze_text(
            r#"fvui 1;
               record Person { string name; }
               component Summary {
                   in property<model<Person>> people;
                   private property<string> first = self.people[0].name;
                   private property<int> count = length(self.people);
                   private property<optional<string>> note = none;
                   Text label { text: self.first + string(self.count); }
               }"#,
        );
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        assert!(output.document.is_some());
    }

    #[test]
    fn rejects_one_way_cycles_and_collects_two_way_groups() {
        let cyclic = analyze_text(
            r#"fvui 1;
               component Cycle {
                   private property<int> first = self.second;
                   private property<int> second = self.first;
                   Text value { text: string(self.first); }
               }"#,
        );
        assert!(
            cyclic
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.category.as_str() == "property-dependency-cycle")
        );

        let linked = analyze_text(
            r#"fvui 1;
               component Child {
                   in-out property<string> value = "";
                   TextInput input { value <=> self.value; }
               }
               component Parent {
                   in-out property<string> value = "";
                   Child child { value <=> self.value; }
               }
               ui { Parent parent {} }"#,
        );
        assert!(linked.diagnostics.is_empty(), "{:?}", linked.diagnostics);
        assert_eq!(linked.document.unwrap().two_way_groups.len(), 1);
    }

    #[test]
    fn expanded_control_depth_accepts_the_limit_and_rejects_the_next_node() {
        for depth in [MAX_CONTROL_DEPTH - 1, MAX_CONTROL_DEPTH] {
            let output = analyze_text(&nested_control_source(depth));
            assert!(
                output.document.is_some(),
                "depth {depth} should be accepted: {:?}",
                output.diagnostics
            );
        }

        let output = analyze_text(&nested_control_source(MAX_CONTROL_DEPTH + 1));
        assert!(output.document.is_none());
        assert_eq!(
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.category.as_str() == "control-depth-limit")
                .count(),
            1
        );
    }

    #[test]
    fn component_expansion_depth_accepts_the_limit_and_rejects_the_next_instance() {
        for depth in [
            MAX_COMPONENT_EXPANSION_DEPTH - 1,
            MAX_COMPONENT_EXPANSION_DEPTH,
        ] {
            let output = analyze_text(&component_chain_source(depth));
            assert!(
                output.document.is_some(),
                "component depth {depth} should be accepted: {:?}",
                output.diagnostics
            );
        }

        let output = analyze_text(&component_chain_source(MAX_COMPONENT_EXPANSION_DEPTH + 1));
        assert!(output.document.is_none());
        assert_eq!(
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| {
                    diagnostic.category.as_str() == "component-expansion-limit"
                })
                .count(),
            1
        );
    }

    #[test]
    fn projected_children_participate_in_expanded_control_depth() {
        let wrapper_count = MAX_COMPONENT_EXPANSION_DEPTH - 1;
        let accepted = analyze_text(&projected_depth_source(wrapper_count, 2));
        assert!(
            accepted.document.is_some(),
            "projected depth at the control limit should pass: {:?}",
            accepted.diagnostics
        );

        let rejected = analyze_text(&projected_depth_source(wrapper_count, 3));
        assert!(rejected.document.is_none());
        assert!(
            rejected
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.category.as_str() == "control-depth-limit")
        );
    }

    #[test]
    fn graph_cycle_detection_is_iterative_for_long_dependency_chains() {
        let mut graph = BTreeMap::<u32, BTreeSet<u32>>::new();
        for node in 0..20_000 {
            graph.insert(node, BTreeSet::from([node + 1]));
        }
        graph.insert(20_000, BTreeSet::new());

        let mut complete = BTreeSet::new();
        assert!(!graph_cycle_from(0, &graph, &mut complete));
        assert_eq!(complete.len(), 20_001);

        graph.get_mut(&20_000).unwrap().insert(0);
        assert!(graph_cycle_from(0, &graph, &mut BTreeSet::new()));
    }

    #[test]
    fn formatting_and_comments_do_not_change_normalization() {
        let compact = analyze_text("fvui 1; ui { Text value { text: \"same\"; } }")
            .document
            .unwrap()
            .print();
        let spaced = analyze_text(
            "fvui 1; # comment\n ui {\n Text value { // comment\n text : \"same\" ; } }",
        )
        .document
        .unwrap()
        .print();
        assert_eq!(compact, spaced);
    }
}

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use fvision::declarative::fvui::{
    ComponentId, NormalizedAction, NormalizedComponent, NormalizedDocument, NormalizedField,
    NormalizedNode, NormalizedProperty, NormalizedTypeDecl, PortableType, PropertyDirection, Span,
    TypeId,
};

pub(super) fn emit_bindings(document: &NormalizedDocument) -> Result<String, String> {
    BindingPlan::new(document)?.emit()
}

#[derive(Debug)]
struct RootPlan<'a> {
    authored: String,
    accessor: String,
    plain_accessor: String,
    upper_name: String,
    path: String,
    component: &'a NormalizedComponent,
    span: Span,
}

#[derive(Debug)]
struct ComponentPlan<'a> {
    component: &'a NormalizedComponent,
    upper_name: String,
    properties: Vec<NamedProperty<'a>>,
    actions: Vec<NamedAction<'a>>,
}

#[derive(Debug)]
struct NamedProperty<'a> {
    property: &'a NormalizedProperty,
    rust_name: String,
}

#[derive(Debug)]
struct NamedAction<'a> {
    action: &'a NormalizedAction,
    rust_name: String,
    upper_name: String,
    parameters: Vec<NamedField<'a>>,
}

#[derive(Debug)]
struct NamedField<'a> {
    field: &'a NormalizedField,
    rust_name: String,
}

#[derive(Debug)]
struct NominalPlan<'a> {
    declaration: &'a NormalizedTypeDecl,
    upper_name: String,
    fields_or_variants: Vec<String>,
}

#[derive(Debug)]
struct BindingPlan<'a> {
    roots: Vec<RootPlan<'a>>,
    components: Vec<ComponentPlan<'a>>,
    nominals: Vec<NominalPlan<'a>>,
    type_names: BTreeMap<TypeId, String>,
}

impl<'a> BindingPlan<'a> {
    fn new(document: &'a NormalizedDocument) -> Result<Self, String> {
        let mut roots = Vec::new();
        let mut root_names = BTreeMap::<String, (String, Span)>::new();
        let mut component_ids = BTreeSet::new();

        for (index, node) in document.root.iter().enumerate() {
            let NormalizedNode::Component(instance) = node else {
                continue;
            };
            let component = component(document, instance.component)?;
            let authored = instance
                .key
                .clone()
                .unwrap_or_else(|| format!("root_{index}"));
            let plain_accessor = snake_plain(&authored);
            check_collision(
                &mut root_names,
                &plain_accessor,
                &authored,
                instance.span,
                "root accessor",
            )?;
            let upper_name = upper_camel(&authored);
            roots.push(RootPlan {
                authored,
                accessor: rust_value_ident(&plain_accessor),
                upper_name,
                path: instance.key.clone().unwrap_or_else(|| index.to_string()),
                plain_accessor,
                component,
                span: instance.span,
            });
            component_ids.insert(component.id);
        }

        let mut component_type_names = BTreeMap::<String, (String, Span)>::new();
        let mut components = Vec::new();
        for component in document
            .components
            .iter()
            .filter(|component| component_ids.contains(&component.id))
        {
            let upper_name = upper_camel(&component.name);
            check_collision(
                &mut component_type_names,
                &upper_name,
                &component.name,
                component.span,
                "component binding type",
            )?;
            let mut property_names = BTreeMap::<String, (String, Span)>::new();
            let mut properties = Vec::new();
            for property in &component.properties {
                if property.direction == PropertyDirection::Private {
                    continue;
                }
                let plain = snake_plain(&property.name);
                check_collision(
                    &mut property_names,
                    &plain,
                    &property.name,
                    property.span,
                    "property accessor",
                )?;
                properties.push(NamedProperty {
                    property,
                    rust_name: rust_value_ident(&plain),
                });
            }

            let mut action_names = BTreeMap::<String, (String, Span)>::new();
            let mut actions = Vec::new();
            for action in &component.actions {
                let plain = snake_plain(&action.name);
                check_collision(
                    &mut action_names,
                    &plain,
                    &action.name,
                    action.span,
                    "action callback",
                )?;
                let parameters = named_fields(&action.parameters, "action parameter")?;
                actions.push(NamedAction {
                    action,
                    rust_name: rust_value_ident(&plain),
                    upper_name: upper_camel(&action.name),
                    parameters,
                });
            }
            components.push(ComponentPlan {
                component,
                upper_name,
                properties,
                actions,
            });
        }

        let mut reachable = BTreeSet::new();
        for component in &components {
            for property in &component.properties {
                collect_reachable_types(document, &property.property.ty, &mut reachable)?;
            }
            for action in &component.actions {
                for parameter in &action.action.parameters {
                    collect_reachable_types(document, &parameter.ty, &mut reachable)?;
                }
            }
        }

        let mut nominal_names = BTreeMap::<String, (String, Span)>::new();
        let mut type_names = BTreeMap::new();
        let mut nominals = Vec::new();
        for declaration in &document.types {
            let id = type_id(declaration);
            if !reachable.contains(&id) {
                continue;
            }
            let name = type_name(declaration);
            let span = type_span(declaration);
            let upper_name = upper_camel(name);
            check_collision(&mut nominal_names, &upper_name, name, span, "portable type")?;
            let fields_or_variants = match declaration {
                NormalizedTypeDecl::Enum { items, .. } => {
                    let mut names = BTreeMap::<String, (String, Span)>::new();
                    let mut result = Vec::new();
                    for item in items {
                        let mapped = upper_camel(item);
                        check_collision(&mut names, &mapped, item, span, "enum variant")?;
                        result.push(rust_type_ident(&mapped));
                    }
                    result
                }
                NormalizedTypeDecl::Record { fields, .. } => named_fields(fields, "record field")?
                    .into_iter()
                    .map(|field| field.rust_name)
                    .collect(),
            };
            type_names.insert(id, rust_type_ident(&upper_name));
            nominals.push(NominalPlan {
                declaration,
                upper_name: rust_type_ident(&upper_name),
                fields_or_variants,
            });
        }

        let plan = Self {
            roots,
            components,
            nominals,
            type_names,
        };
        plan.validate_generated_names()?;
        Ok(plan)
    }

    fn validate_generated_names(&self) -> Result<(), String> {
        const RESERVED_TYPES: &[&str] = &[
            "Action",
            "DispatchOutcome",
            "ListModelMut",
            "Model",
            "ModelHandle",
            "ModelRow",
            "PreparedUi",
            "TreeModelMut",
            "TreeRow",
            "Ui",
            "UiBuilder",
        ];
        let mut types = BTreeMap::<String, (String, Span)>::new();
        for nominal in &self.nominals {
            if RESERVED_TYPES.contains(&nominal.upper_name.as_str()) {
                return Err(format!(
                    "generated portable type `{}` collides with a reserved binding type at {}",
                    nominal.upper_name,
                    span_label(type_span(nominal.declaration))
                ));
            }
            check_collision(
                &mut types,
                &nominal.upper_name,
                type_name(nominal.declaration),
                type_span(nominal.declaration),
                "binding type",
            )?;
        }
        for component in &self.components {
            for suffix in ["Ref", "Mut"] {
                let generated = format!("{}{suffix}", component.upper_name);
                check_collision(
                    &mut types,
                    &generated,
                    &component.component.name,
                    component.component.span,
                    "binding type",
                )?;
            }

            let mut methods = BTreeMap::<String, (String, Span)>::new();
            let mut builder_methods = BTreeMap::<String, (String, Span)>::new();
            for property in &component.properties {
                let plain = property
                    .rust_name
                    .strip_prefix("r#")
                    .unwrap_or(&property.rust_name);
                check_collision(
                    &mut methods,
                    plain,
                    &property.property.name,
                    property.property.span,
                    "component method",
                )?;
                if matches!(
                    property.property.direction,
                    PropertyDirection::In | PropertyDirection::InOut
                ) {
                    check_collision(
                        &mut builder_methods,
                        plain,
                        &property.property.name,
                        property.property.span,
                        "component builder method",
                    )?;
                }
                if matches!(
                    property.property.direction,
                    PropertyDirection::In | PropertyDirection::InOut
                ) {
                    check_collision(
                        &mut methods,
                        &format!("set_{plain}"),
                        &property.property.name,
                        property.property.span,
                        "component method",
                    )?;
                }
                if matches!(property.property.ty, PortableType::Model(_))
                    && matches!(
                        property.property.direction,
                        PropertyDirection::In | PropertyDirection::InOut
                    )
                {
                    check_collision(
                        &mut builder_methods,
                        &format!("{plain}_model"),
                        &property.property.name,
                        property.property.span,
                        "component builder method",
                    )?;
                }
            }
            for action in &component.actions {
                let plain = action
                    .rust_name
                    .strip_prefix("r#")
                    .unwrap_or(&action.rust_name);
                check_collision(
                    &mut methods,
                    &format!("on_{plain}"),
                    &action.action.name,
                    action.action.span,
                    "component method",
                )?;
            }
        }
        for root in &self.roots {
            check_collision(
                &mut types,
                &format!("{}Builder", root.upper_name),
                &root.authored,
                root.span,
                "binding type",
            )?;
        }

        let mut ui_methods = BTreeMap::<String, (String, Span)>::new();
        let mut action_variants = BTreeMap::<String, (String, Span)>::new();
        for root in &self.roots {
            check_collision(
                &mut ui_methods,
                &root.plain_accessor,
                &root.authored,
                root.span,
                "Ui method",
            )?;
            check_collision(
                &mut ui_methods,
                &format!("{}_mut", root.plain_accessor),
                &root.authored,
                root.span,
                "Ui method",
            )?;
            let component = self.component_plan(root.component.id);
            for action in &component.actions {
                let variant = format!("{}{}", root.upper_name, action.upper_name);
                let authored = format!("{}.{}", root.authored, action.action.name);
                check_collision(
                    &mut action_variants,
                    &variant,
                    &authored,
                    action.action.span,
                    "Action variant",
                )?;
            }
        }
        Ok(())
    }

    fn emit(&self) -> Result<String, String> {
        let mut output = String::new();
        self.emit_value_support(&mut output)?;
        self.emit_models(&mut output)?;
        self.emit_components(&mut output)?;
        self.emit_entry(&mut output)?;
        Ok(output)
    }

    fn component_plan(&self, id: ComponentId) -> &ComponentPlan<'a> {
        self.components
            .iter()
            .find(|component| component.component.id == id)
            .expect("planned root component")
    }

    fn rust_type(&self, ty: &PortableType) -> Result<String, String> {
        Ok(match ty {
            PortableType::Bool => "bool".into(),
            PortableType::Int => "i64".into(),
            PortableType::String => "String".into(),
            PortableType::Enum(id) | PortableType::Record(id) => {
                self.type_names
                    .get(id)
                    .cloned()
                    .ok_or_else(|| format!("missing reachable generated type {}", id.0))?
            }
            PortableType::Optional(inner) => format!("Option<{}>", self.rust_type(inner)?),
            PortableType::Model(inner) => format!("ModelHandle<{}>", self.rust_type(inner)?),
        })
    }

    fn emit_value_support(&self, output: &mut String) -> Result<(), String> {
        output.push_str(VALUE_SUPPORT);
        for nominal in &self.nominals {
            match nominal.declaration {
                NormalizedTypeDecl::Enum { id, items, .. } => {
                    writeln!(output, "    #[derive(Clone, Copy, Debug, PartialEq, Eq)]").unwrap();
                    writeln!(output, "    pub enum {} {{", nominal.upper_name).unwrap();
                    for variant in &nominal.fields_or_variants {
                        writeln!(output, "        {variant},").unwrap();
                    }
                    output.push_str("    }\n");
                    writeln!(
                        output,
                        "    impl __GeneratedValue for {} {{",
                        nominal.upper_name
                    )
                    .unwrap();
                    output.push_str("        fn __into_value(self) -> __fv::UiValue {\n            let variant = match self {\n");
                    for (index, variant) in nominal.fields_or_variants.iter().enumerate() {
                        writeln!(output, "                Self::{variant} => {index},").unwrap();
                    }
                    writeln!(output, "            }};\n            __fv::UiValue::Enum {{ ty: __fv::TypeId({}), variant }}\n        }}", id.0).unwrap();
                    writeln!(output, "        fn __from_value(value: &__fv::UiValue, context: &str) -> Self {{\n            match value {{").unwrap();
                    for (index, variant) in nominal.fields_or_variants.iter().enumerate() {
                        writeln!(output, "                __fv::UiValue::Enum {{ ty: __fv::TypeId({}), variant: {index} }} => Self::{variant},", id.0).unwrap();
                    }
                    writeln!(output, "                actual => __binding_invariant(context, {:?}, actual),\n            }}\n        }}", nominal.upper_name).unwrap();
                    writeln!(output, "        fn __portable_type() -> __fv::PortableType {{ __fv::PortableType::Enum(__fv::TypeId({})) }}\n    }}", id.0).unwrap();
                    debug_assert_eq!(items.len(), nominal.fields_or_variants.len());
                }
                NormalizedTypeDecl::Record { id, fields, .. } => {
                    writeln!(output, "    #[derive(Clone, Debug, PartialEq, Eq)]").unwrap();
                    writeln!(output, "    pub struct {} {{", nominal.upper_name).unwrap();
                    for (field, rust_name) in fields.iter().zip(&nominal.fields_or_variants) {
                        writeln!(
                            output,
                            "        pub {rust_name}: {},",
                            self.rust_type(&field.ty)?
                        )
                        .unwrap();
                    }
                    output.push_str("    }\n");
                    writeln!(
                        output,
                        "    impl __GeneratedValue for {} {{",
                        nominal.upper_name
                    )
                    .unwrap();
                    output.push_str("        fn __into_value(self) -> __fv::UiValue {\n            __fv::UiValue::Record {\n");
                    writeln!(output, "                ty: __fv::TypeId({}),", id.0).unwrap();
                    output.push_str("                fields: vec![\n");
                    for rust_name in &nominal.fields_or_variants {
                        writeln!(
                            output,
                            "                    self.{rust_name}.__into_value(),"
                        )
                        .unwrap();
                    }
                    output.push_str("                ],\n            }\n        }\n");
                    writeln!(output, "        fn __from_value(value: &__fv::UiValue, context: &str) -> Self {{\n            let __fv::UiValue::Record {{ ty: __fv::TypeId({}), fields }} = value else {{ return __binding_invariant(context, {:?}, value); }};", id.0, nominal.upper_name).unwrap();
                    writeln!(output, "            if fields.len() != {} {{ return __binding_invariant(context, {:?}, value); }}", fields.len(), nominal.upper_name).unwrap();
                    writeln!(output, "            Self {{").unwrap();
                    for (index, (field, rust_name)) in
                        fields.iter().zip(&nominal.fields_or_variants).enumerate()
                    {
                        writeln!(output, "                {rust_name}: <{} as __GeneratedValue>::__from_value(&fields[{index}], context),", self.rust_type(&field.ty)?).unwrap();
                    }
                    output.push_str("            }\n        }\n");
                    writeln!(output, "        fn __portable_type() -> __fv::PortableType {{ __fv::PortableType::Record(__fv::TypeId({})) }}\n    }}", id.0).unwrap();
                }
            }
        }
        Ok(())
    }

    fn emit_models(&self, output: &mut String) -> Result<(), String> {
        output.push_str(MODEL_SUPPORT);
        for nominal in &self.nominals {
            let NormalizedTypeDecl::Record { fields, .. } = nominal.declaration else {
                continue;
            };
            for (field, rust_name) in fields.iter().zip(&nominal.fields_or_variants) {
                let field_ty = self.rust_type(&field.ty)?;
                let method_name = rust_name.strip_prefix("r#").unwrap_or(rust_name);
                writeln!(
                    output,
                    "    impl<'a> ListModelMut<'a, {}> {{",
                    nominal.upper_name
                )
                .unwrap();
                writeln!(output, "        pub fn set_{method_name}(&mut self, index: usize, value: {field_ty}) -> Result<{field_ty}, __fv::FvuiError> {{").unwrap();
                writeln!(output, "            let previous = __fv::update_model_field(self.mounted, self.application, self.id, index, {:?}, value.__into_value())?;", field.name).unwrap();
                writeln!(output, "            Ok(<{field_ty} as __GeneratedValue>::__from_value(&previous, {:?}))\n        }}\n    }}", format!("model field {}.{}", type_name(nominal.declaration), field.name)).unwrap();

                writeln!(
                    output,
                    "    impl<'a> TreeModelMut<'a, {}> {{",
                    nominal.upper_name
                )
                .unwrap();
                writeln!(output, "        pub fn set_{method_name}(&mut self, path: Vec<usize>, value: {field_ty}) -> Result<{field_ty}, __fv::FvuiError> {{").unwrap();
                writeln!(output, "            let previous = __fv::update_tree_model_field(self.mounted, self.application, self.id, path, {:?}, value.__into_value())?;", field.name).unwrap();
                writeln!(output, "            Ok(<{field_ty} as __GeneratedValue>::__from_value(&previous, {:?}))\n        }}\n    }}", format!("tree model field {}.{}", type_name(nominal.declaration), field.name)).unwrap();
            }
        }
        Ok(())
    }

    fn emit_components(&self, output: &mut String) -> Result<(), String> {
        for component in &self.components {
            self.emit_component_views(output, component)?;
        }
        Ok(())
    }

    fn emit_component_views(
        &self,
        output: &mut String,
        component: &ComponentPlan<'a>,
    ) -> Result<(), String> {
        let ref_name = format!("{}Ref", component.upper_name);
        let mut_name = format!("{}Mut", component.upper_name);
        writeln!(output, "    #[allow(dead_code)]\n    pub struct {ref_name}<'a> {{ mounted: &'a __fv::MountedFvui, instance: __fv::ComponentInstanceId }}").unwrap();
        writeln!(output, "    #[allow(dead_code)]\n    pub struct {mut_name}<'a> {{ mounted: &'a mut __fv::MountedFvui, instance: __fv::ComponentInstanceId }}").unwrap();
        writeln!(output, "    impl<'a> {ref_name}<'a> {{").unwrap();
        for property in &component.properties {
            self.emit_getter(output, property)?;
        }
        output.push_str("    }\n");
        writeln!(output, "    impl<'a> {mut_name}<'a> {{").unwrap();
        for property in &component.properties {
            self.emit_getter(output, property)?;
            if matches!(
                property.property.direction,
                PropertyDirection::In | PropertyDirection::InOut
            ) {
                self.emit_setter(output, property)?;
            }
        }
        for action in &component.actions {
            self.emit_callback(output, action)?;
        }
        output.push_str("    }\n");
        Ok(())
    }

    fn emit_getter(&self, output: &mut String, property: &NamedProperty<'a>) -> Result<(), String> {
        let ty = self.rust_type(&property.property.ty)?;
        writeln!(
            output,
            "        #[must_use]\n        pub fn {}(&self) -> {ty} {{",
            property.rust_name
        )
        .unwrap();
        writeln!(output, "            let value = __fv::read_property(self.mounted, self.instance, __fv::PropertyId({})).unwrap_or_else(|error| panic!(\"generated property read invariant failed: {{error}}\"));", property.property.id.0).unwrap();
        match &property.property.ty {
            PortableType::Model(inner) => {
                writeln!(
                    output,
                    "            __model_handle::<{}>(self.mounted, value, {:?})",
                    self.rust_type(inner)?,
                    property.property.name
                )
                .unwrap();
            }
            _ => {
                writeln!(
                    output,
                    "            <{ty} as __GeneratedValue>::__from_value(value, {:?})",
                    property.property.name
                )
                .unwrap();
            }
        }
        output.push_str("        }\n");
        Ok(())
    }

    fn emit_setter(&self, output: &mut String, property: &NamedProperty<'a>) -> Result<(), String> {
        let ty = self.rust_type(&property.property.ty)?;
        let method_name = property
            .rust_name
            .strip_prefix("r#")
            .unwrap_or(&property.rust_name);
        writeln!(output, "        pub fn set_{method_name}(&mut self, application: &mut __fv::Application, value: {ty}) -> Result<bool, __fv::FvuiError> {{").unwrap();
        let value = match &property.property.ty {
            PortableType::Model(_) => "__fv::UiValue::Model(value.id)".to_owned(),
            _ => "value.__into_value()".to_owned(),
        };
        writeln!(output, "            __fv::set_property(self.mounted, application, self.instance, __fv::PropertyId({}), {value})\n        }}", property.property.id.0).unwrap();
        Ok(())
    }

    fn emit_callback(&self, output: &mut String, action: &NamedAction<'a>) -> Result<(), String> {
        let argument_types = action
            .action
            .parameters
            .iter()
            .map(|field| self.rust_type(&field.ty))
            .collect::<Result<Vec<_>, _>>()?;
        let method_name = action
            .rust_name
            .strip_prefix("r#")
            .unwrap_or(&action.rust_name);
        writeln!(output, "        pub fn on_{method_name}<F>(&mut self, mut handler: F) -> Result<(), __fv::FvuiError>").unwrap();
        writeln!(
            output,
            "        where F: FnMut({}) + 'static,",
            argument_types.join(", ")
        )
        .unwrap();
        writeln!(output, "        {{\n            __fv::on_action(self.mounted, self.instance, __fv::ActionId({}), move |event| {{", action.action.id.0).unwrap();
        let argument_condition = if argument_types.is_empty() {
            "!event.arguments.is_empty()".to_owned()
        } else {
            format!("event.arguments.len() != {}", argument_types.len())
        };
        writeln!(output, "                if {argument_condition} {{ __binding_invariant::<()>(\"action argument count\", {:?}, &__fv::UiValue::Int(event.arguments.len() as i64)); }}", format!("{} arguments", argument_types.len())).unwrap();
        for (index, ty) in argument_types.iter().enumerate() {
            writeln!(output, "                let argument_{index} = <{ty} as __GeneratedValue>::__from_value(&event.arguments[{index}], {:?});", action.action.parameters[index].name).unwrap();
        }
        let arguments = (0..argument_types.len())
            .map(|index| format!("argument_{index}"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(
            output,
            "                handler({arguments});\n            }})\n        }}"
        )
        .unwrap();
        Ok(())
    }

    fn emit_entry(&self, output: &mut String) -> Result<(), String> {
        self.emit_actions(output)?;
        self.emit_builders(output)?;
        self.emit_ui(output)?;
        Ok(())
    }

    fn emit_actions(&self, output: &mut String) -> Result<(), String> {
        output.push_str("    #[derive(Clone, Debug, PartialEq, Eq)]\n    pub enum Action {\n");
        for root in &self.roots {
            let component = self.component_plan(root.component.id);
            for action in &component.actions {
                let variant = format!("{}{}", root.upper_name, action.upper_name);
                write!(output, "        {variant}").unwrap();
                if action.parameters.is_empty() {
                    output.push_str(",\n");
                } else {
                    output.push_str(" { ");
                    for parameter in &action.parameters {
                        write!(
                            output,
                            "{}: {}, ",
                            parameter.rust_name,
                            self.rust_type(&parameter.field.ty)?
                        )
                        .unwrap();
                    }
                    output.push_str("},\n");
                }
            }
        }
        output.push_str("    }\n\n    #[derive(Clone, Debug, PartialEq, Eq)]\n    pub enum DispatchOutcome {\n        Unhandled,\n        LocalMutation { changed: bool },\n        Action(Action),\n    }\n");
        Ok(())
    }

    fn emit_builders(&self, output: &mut String) -> Result<(), String> {
        output.push_str(BUILDER_PREFIX);
        for root in &self.roots {
            let builder_name = format!("{}Builder", root.upper_name);
            writeln!(output, "    #[allow(dead_code)]\n    pub struct {builder_name}<'a> {{ builder: &'a mut UiBuilder }}").unwrap();
            writeln!(output, "    impl<'a> {builder_name}<'a> {{").unwrap();
            let component = self.component_plan(root.component.id);
            for property in &component.properties {
                if !matches!(
                    property.property.direction,
                    PropertyDirection::In | PropertyDirection::InOut
                ) {
                    continue;
                }
                let ty = self.rust_type(&property.property.ty)?;
                match &property.property.ty {
                    PortableType::Model(inner) => {
                        let model_method = property
                            .rust_name
                            .strip_prefix("r#")
                            .unwrap_or(&property.rust_name);
                        writeln!(
                            output,
                            "        pub fn {}(&mut self, value: {ty}) -> &mut Self {{",
                            property.rust_name
                        )
                        .unwrap();
                        writeln!(output, "            __fv::request_root_property(&mut self.builder.request, {:?}, __fv::PropertyId({}), __fv::UiValue::Model(value.id));\n            self\n        }}", root.path, property.property.id.0).unwrap();
                        writeln!(output, "        pub fn {model_method}_model(&mut self, model: Model<{}>) -> ModelHandle<{}> {{", self.rust_type(inner)?, self.rust_type(inner)?).unwrap();
                        writeln!(output, "            let handle = self.builder.register_model(model);\n            self.{}(handle);\n            handle\n        }}", property.rust_name).unwrap();
                    }
                    _ => {
                        writeln!(
                            output,
                            "        pub fn {}(&mut self, value: {ty}) -> &mut Self {{",
                            property.rust_name
                        )
                        .unwrap();
                        writeln!(output, "            __fv::request_root_property(&mut self.builder.request, {:?}, __fv::PropertyId({}), value.__into_value());\n            self\n        }}", root.path, property.property.id.0).unwrap();
                    }
                }
            }
            output.push_str("    }\n");
        }
        output.push_str("    impl UiBuilder {\n");
        for root in &self.roots {
            writeln!(
                output,
                "        pub fn {}(&mut self) -> {}Builder<'_> {{ {}Builder {{ builder: self }} }}",
                root.accessor, root.upper_name, root.upper_name
            )
            .unwrap();
        }
        output.push_str("    }\n");
        Ok(())
    }

    fn emit_ui(&self, output: &mut String) -> Result<(), String> {
        output.push_str("    pub struct Ui {\n        mounted: __fv::MountedFvui,\n");
        for root in &self.roots {
            writeln!(
                output,
                "        {}_instance: __fv::ComponentInstanceId,",
                root.plain_accessor
            )
            .unwrap();
        }
        output.push_str("    }\n    impl Ui {\n        #[must_use]\n        pub fn builder() -> UiBuilder { UiBuilder::new() }\n        fn __from_mounted(mounted: __fv::MountedFvui) -> Self {\n");
        for root in &self.roots {
            writeln!(output, "            let {}_instance = __fv::root_instance(&mounted, {:?}).unwrap_or_else(|error| panic!(\"generated root invariant failed: {{error}}\"));", root.plain_accessor, root.path).unwrap();
        }
        output.push_str("            Self { mounted, ");
        for root in &self.roots {
            write!(output, "{}_instance, ", root.plain_accessor).unwrap();
        }
        output.push_str("}\n        }\n");
        for root in &self.roots {
            let component = self.component_plan(root.component.id);
            let mutable_accessor = root.accessor.strip_prefix("r#").unwrap_or(&root.accessor);
            writeln!(output, "        #[must_use]\n        pub fn {}(&self) -> {}Ref<'_> {{ {}Ref {{ mounted: &self.mounted, instance: self.{}_instance }} }}", root.accessor, component.upper_name, component.upper_name, root.plain_accessor).unwrap();
            writeln!(output, "        pub fn {mutable_accessor}_mut(&mut self) -> {}Mut<'_> {{ {}Mut {{ mounted: &mut self.mounted, instance: self.{}_instance }} }}", component.upper_name, component.upper_name, root.plain_accessor).unwrap();
        }
        output.push_str(UI_SUFFIX);
        let has_actions = self
            .roots
            .iter()
            .any(|root| !self.component_plan(root.component.id).actions.is_empty());
        if !has_actions {
            output.push_str("        fn __convert_dispatch(&self, outcome: __fv::FvuiDispatchOutcome) -> DispatchOutcome {\n            match outcome {\n                __fv::FvuiDispatchOutcome::Unhandled => DispatchOutcome::Unhandled,\n                __fv::FvuiDispatchOutcome::LocalMutation { changed } => DispatchOutcome::LocalMutation { changed },\n                __fv::FvuiDispatchOutcome::Action(event) => panic!(\"generated dispatch invariant failed for instance {:?}, action {:?}\", event.instance, event.action),\n            }\n        }\n    }\n    impl ::std::ops::Deref for Ui {\n        type Target = __fv::MountedFvui;\n        fn deref(&self) -> &Self::Target { &self.mounted }\n    }\n    impl ::std::ops::DerefMut for Ui {\n        fn deref_mut(&mut self) -> &mut Self::Target { &mut self.mounted }\n    }\n");
            return Ok(());
        }
        output.push_str("        fn __convert_dispatch(&self, outcome: __fv::FvuiDispatchOutcome) -> DispatchOutcome {\n            match outcome {\n                __fv::FvuiDispatchOutcome::Unhandled => DispatchOutcome::Unhandled,\n                __fv::FvuiDispatchOutcome::LocalMutation { changed } => DispatchOutcome::LocalMutation { changed },\n                __fv::FvuiDispatchOutcome::Action(event) => {\n                    let action = match (event.instance, event.action) {\n");
        for root in &self.roots {
            let component = self.component_plan(root.component.id);
            for action in &component.actions {
                let variant = format!("{}{}", root.upper_name, action.upper_name);
                writeln!(output, "                        (instance, __fv::ActionId({})) if instance == self.{}_instance => {{", action.action.id.0, root.plain_accessor).unwrap();
                let argument_condition = if action.parameters.is_empty() {
                    "!event.arguments.is_empty()".to_owned()
                } else {
                    format!("event.arguments.len() != {}", action.parameters.len())
                };
                writeln!(output, "                            if {argument_condition} {{ __binding_invariant::<()>(\"dispatch action argument count\", {:?}, &__fv::UiValue::Int(event.arguments.len() as i64)); }}", format!("{} arguments", action.parameters.len())).unwrap();
                if action.parameters.is_empty() {
                    writeln!(
                        output,
                        "                            Action::{variant}\n                        }},"
                    )
                    .unwrap();
                } else {
                    writeln!(output, "                            Action::{variant} {{").unwrap();
                    for (index, parameter) in action.parameters.iter().enumerate() {
                        writeln!(output, "                                {}: <{} as __GeneratedValue>::__from_value(&event.arguments[{index}], {:?}),", parameter.rust_name, self.rust_type(&parameter.field.ty)?, parameter.field.name).unwrap();
                    }
                    output.push_str("                            }\n                        },\n");
                }
            }
        }
        output.push_str("                        _ => panic!(\"generated dispatch invariant failed for instance {:?}, action {:?}\", event.instance, event.action),\n                    };\n                    DispatchOutcome::Action(action)\n                }\n            }\n        }\n    }\n    impl ::std::ops::Deref for Ui {\n        type Target = __fv::MountedFvui;\n        fn deref(&self) -> &Self::Target { &self.mounted }\n    }\n    impl ::std::ops::DerefMut for Ui {\n        fn deref_mut(&mut self) -> &mut Self::Target { &mut self.mounted }\n    }\n");
        Ok(())
    }
}

fn component(
    document: &NormalizedDocument,
    id: ComponentId,
) -> Result<&NormalizedComponent, String> {
    document
        .components
        .iter()
        .find(|component| component.id == id)
        .ok_or_else(|| format!("missing normalized component {}", id.0))
}

fn named_fields<'a>(
    fields: &'a [NormalizedField],
    namespace: &str,
) -> Result<Vec<NamedField<'a>>, String> {
    let mut names = BTreeMap::<String, (String, Span)>::new();
    let mut result = Vec::new();
    for field in fields {
        let plain = snake_plain(&field.name);
        check_collision(&mut names, &plain, &field.name, field.span, namespace)?;
        result.push(NamedField {
            field,
            rust_name: rust_value_ident(&plain),
        });
    }
    Ok(result)
}

fn collect_reachable_types(
    document: &NormalizedDocument,
    ty: &PortableType,
    reachable: &mut BTreeSet<TypeId>,
) -> Result<(), String> {
    match ty {
        PortableType::Bool | PortableType::Int | PortableType::String => {}
        PortableType::Optional(inner) | PortableType::Model(inner) => {
            collect_reachable_types(document, inner, reachable)?;
        }
        PortableType::Enum(id) => {
            reachable.insert(*id);
        }
        PortableType::Record(id) => {
            if reachable.insert(*id) {
                let declaration = document
                    .types
                    .iter()
                    .find(|declaration| type_id(declaration) == *id)
                    .ok_or_else(|| format!("missing normalized type {}", id.0))?;
                let NormalizedTypeDecl::Record { fields, .. } = declaration else {
                    return Err(format!("normalized type {} is not a record", id.0));
                };
                for field in fields {
                    collect_reachable_types(document, &field.ty, reachable)?;
                }
            }
        }
    }
    Ok(())
}

fn type_id(declaration: &NormalizedTypeDecl) -> TypeId {
    match declaration {
        NormalizedTypeDecl::Enum { id, .. } | NormalizedTypeDecl::Record { id, .. } => *id,
    }
}

fn type_name(declaration: &NormalizedTypeDecl) -> &str {
    match declaration {
        NormalizedTypeDecl::Enum { name, .. } | NormalizedTypeDecl::Record { name, .. } => name,
    }
}

fn type_span(declaration: &NormalizedTypeDecl) -> Span {
    match declaration {
        NormalizedTypeDecl::Enum { span, .. } | NormalizedTypeDecl::Record { span, .. } => *span,
    }
}

fn check_collision(
    names: &mut BTreeMap<String, (String, Span)>,
    generated: &str,
    authored: &str,
    span: Span,
    namespace: &str,
) -> Result<(), String> {
    if let Some((previous, previous_span)) =
        names.insert(generated.to_owned(), (authored.to_owned(), span))
    {
        return Err(format!(
            "generated {namespace} name `{generated}` collides for `{previous}` at {} and `{authored}` at {}",
            span_label(previous_span),
            span_label(span)
        ));
    }
    Ok(())
}

fn span_label(span: Span) -> String {
    format!(
        "source {} bytes {}..{}",
        span.source().index(),
        span.start(),
        span.end()
    )
}

fn snake_plain(value: &str) -> String {
    let words = words(value);
    let mut result = words.join("_").to_ascii_lowercase();
    if result.is_empty() {
        result.push('_');
    }
    if result.as_bytes()[0].is_ascii_digit() {
        result.insert(0, '_');
    }
    result
}

fn upper_camel(value: &str) -> String {
    let mut result = String::new();
    for word in words(value) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            result.push(first.to_ascii_uppercase());
            for character in chars {
                result.push(character.to_ascii_lowercase());
            }
        }
    }
    if result.is_empty() {
        result.push('_');
    }
    if result.as_bytes()[0].is_ascii_digit() {
        result.insert(0, '_');
    }
    result
}

fn words(value: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut previous_lower_or_digit = false;
    for character in value.chars() {
        if !character.is_ascii_alphanumeric() {
            if !current.is_empty() {
                result.push(std::mem::take(&mut current));
            }
            previous_lower_or_digit = false;
            continue;
        }
        if character.is_ascii_uppercase() && previous_lower_or_digit && !current.is_empty() {
            result.push(std::mem::take(&mut current));
        }
        previous_lower_or_digit = character.is_ascii_lowercase() || character.is_ascii_digit();
        current.push(character);
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn rust_value_ident(value: &str) -> String {
    if is_rust_keyword(value) && !matches!(value, "self" | "Self" | "crate" | "super") {
        format!("r#{value}")
    } else if matches!(value, "self" | "Self" | "crate" | "super") {
        format!("{value}_")
    } else {
        value.to_owned()
    }
}

fn rust_type_ident(value: &str) -> String {
    if matches!(value, "Self" | "crate" | "super") {
        format!("{value}_")
    } else {
        value.to_owned()
    }
}

fn is_rust_keyword(value: &str) -> bool {
    matches!(
        value,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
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
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
            | "gen"
    )
}

const VALUE_SUPPORT: &str = r#"
    #[doc(hidden)]
    pub trait __GeneratedValue: Sized {
        fn __into_value(self) -> __fv::UiValue;
        fn __from_value(value: &__fv::UiValue, context: &str) -> Self;
        fn __portable_type() -> __fv::PortableType;
    }

    fn __binding_invariant<T>(context: &str, expected: &str, actual: &__fv::UiValue) -> T {
        panic!("generated binding invariant failed for {context}: expected {expected}, got {actual:?}")
    }

    impl __GeneratedValue for bool {
        fn __into_value(self) -> __fv::UiValue { __fv::UiValue::Bool(self) }
        fn __from_value(value: &__fv::UiValue, context: &str) -> Self {
            match value { __fv::UiValue::Bool(value) => *value, actual => __binding_invariant(context, "bool", actual) }
        }
        fn __portable_type() -> __fv::PortableType { __fv::PortableType::Bool }
    }

    impl __GeneratedValue for i64 {
        fn __into_value(self) -> __fv::UiValue { __fv::UiValue::Int(self) }
        fn __from_value(value: &__fv::UiValue, context: &str) -> Self {
            match value { __fv::UiValue::Int(value) => *value, actual => __binding_invariant(context, "int", actual) }
        }
        fn __portable_type() -> __fv::PortableType { __fv::PortableType::Int }
    }

    impl __GeneratedValue for String {
        fn __into_value(self) -> __fv::UiValue { __fv::UiValue::String(self) }
        fn __from_value(value: &__fv::UiValue, context: &str) -> Self {
            match value { __fv::UiValue::String(value) => value.clone(), actual => __binding_invariant(context, "string", actual) }
        }
        fn __portable_type() -> __fv::PortableType { __fv::PortableType::String }
    }

    impl<T: __GeneratedValue> __GeneratedValue for Option<T> {
        fn __into_value(self) -> __fv::UiValue {
            __fv::UiValue::Optional(self.map(|value| Box::new(value.__into_value())))
        }
        fn __from_value(value: &__fv::UiValue, context: &str) -> Self {
            match value {
                __fv::UiValue::Optional(Some(value)) => Some(T::__from_value(value, context)),
                __fv::UiValue::Optional(None) => None,
                actual => __binding_invariant(context, "optional", actual),
            }
        }
        fn __portable_type() -> __fv::PortableType {
            __fv::PortableType::Optional(Box::new(T::__portable_type()))
        }
    }
"#;

const MODEL_SUPPORT: &str = r#"
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ModelRow<T> { pub key: Option<String>, pub value: T }
    impl<T> ModelRow<T> {
        #[must_use]
        pub fn new(value: T) -> Self { Self { key: None, value } }
        #[must_use]
        pub fn with_key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct TreeRow<T> {
        pub row: ModelRow<T>,
        pub expanded: bool,
        pub children: Vec<TreeRow<T>>,
    }
    impl<T> TreeRow<T> {
        #[must_use]
        pub fn new(value: T) -> Self { Self { row: ModelRow::new(value), expanded: true, children: Vec::new() } }
        #[must_use]
        pub fn with_key(mut self, key: impl Into<String>) -> Self { self.row.key = Some(key.into()); self }
        #[must_use]
        pub const fn with_expanded(mut self, expanded: bool) -> Self { self.expanded = expanded; self }
        #[must_use]
        pub fn with_children(mut self, children: impl IntoIterator<Item = TreeRow<T>>) -> Self { self.children.extend(children); self }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum ModelKind { List, Tree }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Model<T> { inner: __fv::ObservableModel, marker: ::std::marker::PhantomData<fn() -> T> }
    impl<T: __GeneratedValue> Model<T> {
        #[must_use]
        pub fn list(rows: impl IntoIterator<Item = ModelRow<T>>) -> Self {
            let rows = rows.into_iter().map(|row| __fv::ModelRow { key: row.key, value: row.value.__into_value() });
            Self { inner: __fv::ObservableModel::list(T::__portable_type(), rows), marker: ::std::marker::PhantomData }
        }
        #[must_use]
        pub fn tree(rows: impl IntoIterator<Item = TreeRow<T>>) -> Self {
            fn convert<T: __GeneratedValue>(row: TreeRow<T>) -> __fv::TreeModelRow {
                __fv::TreeModelRow {
                    row: __fv::ModelRow { key: row.row.key, value: row.row.value.__into_value() },
                    expanded: row.expanded,
                    children: row.children.into_iter().map(convert).collect(),
                }
            }
            Self { inner: __fv::ObservableModel::tree(T::__portable_type(), rows.into_iter().map(convert)), marker: ::std::marker::PhantomData }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    pub struct ModelHandle<T> { id: __fv::ModelId, kind: ModelKind, marker: ::std::marker::PhantomData<fn() -> T> }
    impl<T> Copy for ModelHandle<T> {}
    impl<T> Clone for ModelHandle<T> { fn clone(&self) -> Self { *self } }
    impl<T> ModelHandle<T> { #[must_use] pub const fn raw_id(self) -> __fv::ModelId { self.id } }

    fn __model_handle<T>(mounted: &__fv::MountedFvui, value: &__fv::UiValue, context: &str) -> ModelHandle<T> {
        let __fv::UiValue::Model(id) = value else { return __binding_invariant(context, "model", value); };
        let kind = match __fv::model(mounted, *id).unwrap_or_else(|| panic!("generated model invariant failed for {context}: unknown model {:?}", id)) {
            __fv::ObservableModel::List { .. } => ModelKind::List,
            __fv::ObservableModel::Tree { .. } => ModelKind::Tree,
        };
        ModelHandle { id: *id, kind, marker: ::std::marker::PhantomData }
    }

    pub struct ListModelMut<'a, T> {
        mounted: &'a mut __fv::MountedFvui,
        application: &'a mut __fv::Application,
        id: __fv::ModelId,
        marker: ::std::marker::PhantomData<fn() -> T>,
    }
    impl<'a, T: __GeneratedValue> ListModelMut<'a, T> {
        pub fn reset(&mut self, rows: impl IntoIterator<Item = ModelRow<T>>) -> Result<(), __fv::FvuiError> {
            __fv::reset_model(self.mounted, self.application, self.id, rows.into_iter().map(|row| __fv::ModelRow { key: row.key, value: row.value.__into_value() }).collect())
        }
        pub fn insert(&mut self, index: usize, row: ModelRow<T>) -> Result<(), __fv::FvuiError> {
            __fv::insert_model_row(self.mounted, self.application, self.id, index, __fv::ModelRow { key: row.key, value: row.value.__into_value() })
        }
        pub fn remove(&mut self, index: usize) -> Result<ModelRow<T>, __fv::FvuiError> {
            let row = __fv::remove_model_row(self.mounted, self.application, self.id, index)?;
            Ok(ModelRow { key: row.key, value: T::__from_value(&row.value, "removed model row") })
        }
        pub fn replace(&mut self, index: usize, row: ModelRow<T>) -> Result<ModelRow<T>, __fv::FvuiError> {
            let row = __fv::replace_model_row(self.mounted, self.application, self.id, index, __fv::ModelRow { key: row.key, value: row.value.__into_value() })?;
            Ok(ModelRow { key: row.key, value: T::__from_value(&row.value, "replaced model row") })
        }
        pub fn move_row(&mut self, from: usize, to: usize) -> Result<(), __fv::FvuiError> {
            __fv::move_model_row(self.mounted, self.application, self.id, from, to)
        }
        pub fn set_key(&mut self, index: usize, key: Option<String>) -> Result<Option<String>, __fv::FvuiError> {
            __fv::update_model_key(self.mounted, self.application, self.id, index, key)
        }
    }

    pub struct TreeModelMut<'a, T> {
        mounted: &'a mut __fv::MountedFvui,
        application: &'a mut __fv::Application,
        id: __fv::ModelId,
        marker: ::std::marker::PhantomData<fn() -> T>,
    }
    impl<'a, T: __GeneratedValue> TreeModelMut<'a, T> {
        fn convert(row: TreeRow<T>) -> __fv::TreeModelRow {
            __fv::TreeModelRow {
                row: __fv::ModelRow { key: row.row.key, value: row.row.value.__into_value() },
                expanded: row.expanded,
                children: row.children.into_iter().map(Self::convert).collect(),
            }
        }
        fn restore(row: __fv::TreeModelRow) -> TreeRow<T> {
            TreeRow {
                row: ModelRow { key: row.row.key, value: T::__from_value(&row.row.value, "tree model row") },
                expanded: row.expanded,
                children: row.children.into_iter().map(Self::restore).collect(),
            }
        }
        pub fn reset(&mut self, rows: impl IntoIterator<Item = TreeRow<T>>) -> Result<(), __fv::FvuiError> {
            __fv::reset_tree_model(self.mounted, self.application, self.id, rows.into_iter().map(Self::convert).collect())
        }
        pub fn insert(&mut self, parent: Vec<usize>, index: usize, row: TreeRow<T>) -> Result<(), __fv::FvuiError> {
            __fv::insert_tree_model_row(self.mounted, self.application, self.id, parent, index, Self::convert(row))
        }
        pub fn remove(&mut self, parent: Vec<usize>, index: usize) -> Result<TreeRow<T>, __fv::FvuiError> {
            Ok(Self::restore(__fv::remove_tree_model_row(self.mounted, self.application, self.id, parent, index)?))
        }
        pub fn replace(&mut self, path: Vec<usize>, row: TreeRow<T>) -> Result<TreeRow<T>, __fv::FvuiError> {
            Ok(Self::restore(__fv::replace_tree_model_row(self.mounted, self.application, self.id, path, Self::convert(row))?))
        }
        pub fn move_row(&mut self, parent: Vec<usize>, from: usize, to: usize) -> Result<(), __fv::FvuiError> {
            __fv::move_tree_model_row(self.mounted, self.application, self.id, parent, from, to)
        }
        pub fn set_key(&mut self, path: Vec<usize>, key: Option<String>) -> Result<Option<String>, __fv::FvuiError> {
            __fv::update_tree_model_key(self.mounted, self.application, self.id, path, key)
        }
        pub fn set_expanded(&mut self, path: Vec<usize>, expanded: bool) -> Result<bool, __fv::FvuiError> {
            __fv::update_tree_model_expanded(self.mounted, self.application, self.id, path, expanded)
        }
    }
"#;

const BUILDER_PREFIX: &str = r#"
    pub struct UiBuilder { request: __fv::CompiledFvuiRequest }
    impl Default for UiBuilder { fn default() -> Self { Self::new() } }
    impl UiBuilder {
        #[must_use]
        pub fn new() -> Self { Self { request: __fv::CompiledFvuiRequest::new() } }
        #[must_use]
        pub fn from_request(request: __fv::CompiledFvuiRequest) -> Self { Self { request } }
        pub fn factory_registry_mut(&mut self) -> &mut __fv::ControlFactoryRegistry { self.request.factory_registry_mut() }
        pub fn register_model<T>(&mut self, model: Model<T>) -> ModelHandle<T> {
            let kind = match &model.inner { __fv::ObservableModel::List { .. } => ModelKind::List, __fv::ObservableModel::Tree { .. } => ModelKind::Tree };
            let id = __fv::request_register_model(&mut self.request, model.inner);
            ModelHandle { id, kind, marker: ::std::marker::PhantomData }
        }
        pub fn prepare(self) -> Result<PreparedUi, __fv::FvuiError> { prepare_with(self.request) }
        pub fn mount(self, application: &mut __fv::Application) -> Result<Ui, __fv::FvuiError> { mount_with(application, self.request) }
    }

    pub struct PreparedUi { prepared: __fv::PreparedFvui }
    impl PreparedUi {
        pub fn mount(self, application: &mut __fv::Application) -> Ui {
            Ui::__from_mounted(self.prepared.mount(application.root_mut()))
        }
        #[must_use]
        pub fn as_raw(&self) -> &__fv::PreparedFvui { &self.prepared }
        #[must_use]
        pub fn into_raw(self) -> __fv::PreparedFvui { self.prepared }
    }
    impl ::std::ops::Deref for PreparedUi {
        type Target = __fv::PreparedFvui;
        fn deref(&self) -> &Self::Target { &self.prepared }
    }
"#;

const UI_SUFFIX: &str = r#"
        #[must_use]
        pub fn as_mounted(&self) -> &__fv::MountedFvui { &self.mounted }
        pub fn as_mounted_mut(&mut self) -> &mut __fv::MountedFvui { &mut self.mounted }
        #[must_use]
        pub fn into_mounted(self) -> __fv::MountedFvui { self.mounted }
        pub fn list_model_mut<'a, T>(&'a mut self, application: &'a mut __fv::Application, handle: ModelHandle<T>) -> Result<ListModelMut<'a, T>, __fv::FvuiError> {
            if handle.kind != ModelKind::List { return Err(__fv::FvuiError::Lowering("generated model is not a list".into())); }
            Ok(ListModelMut { mounted: &mut self.mounted, application, id: handle.id, marker: ::std::marker::PhantomData })
        }
        pub fn tree_model_mut<'a, T>(&'a mut self, application: &'a mut __fv::Application, handle: ModelHandle<T>) -> Result<TreeModelMut<'a, T>, __fv::FvuiError> {
            if handle.kind != ModelKind::Tree { return Err(__fv::FvuiError::Lowering("generated model is not a tree".into())); }
            Ok(TreeModelMut { mounted: &mut self.mounted, application, id: handle.id, marker: ::std::marker::PhantomData })
        }
        pub fn dispatch_command(&mut self, application: &mut __fv::Application, command: __fv::CommandId) -> Result<DispatchOutcome, __fv::FvuiError> {
            let outcome = __fv::dispatch_command(&mut self.mounted, application, command)?;
            Ok(self.__convert_dispatch(outcome))
        }
        pub fn dispatch_control_event(&mut self, application: &mut __fv::Application, widget: __fv::WidgetId, event: &str) -> Result<DispatchOutcome, __fv::FvuiError> {
            let outcome = __fv::dispatch_control_event(&mut self.mounted, application, widget, event)?;
            Ok(self.__convert_dispatch(outcome))
        }
"#;

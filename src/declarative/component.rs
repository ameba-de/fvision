use super::*;

/// A named semantic UI component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiComponentSpec {
    name: String,
    properties: Vec<UiPropertySpec>,
    ui: UiSpec,
}

impl UiComponentSpec {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            properties: Vec::new(),
            ui: UiSpec::new(),
        }
    }

    #[must_use]
    pub fn with_ui(name: impl Into<String>, ui: UiSpec) -> Self {
        Self {
            name: name.into(),
            properties: Vec::new(),
            ui,
        }
    }

    #[must_use]
    pub fn property(mut self, property: UiPropertySpec) -> Self {
        self.properties.push(property);
        self
    }

    #[must_use]
    pub fn properties(mut self, properties: impl IntoIterator<Item = UiPropertySpec>) -> Self {
        self.properties.extend(properties);
        self
    }

    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.ui = self.ui.node(node);
        self
    }

    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.ui = self.ui.nodes(nodes);
        self
    }

    #[must_use]
    pub fn form(self, form: FormSpec) -> Self {
        self.node(UiNodeSpec::form(form))
    }

    #[must_use]
    pub fn component(self, component: UiComponentInstanceSpec) -> Self {
        self.node(UiNodeSpec::component(component))
    }

    #[must_use]
    pub fn layout(self, layout: UiLayoutSpec) -> Self {
        self.node(UiNodeSpec::layout(layout))
    }

    #[must_use]
    pub fn column(self, layout: UiLayoutSpec) -> Self {
        self.layout(layout.direction(UiLayoutDirection::Column))
    }

    #[must_use]
    pub fn row(self, layout: UiLayoutSpec) -> Self {
        self.layout(layout.direction(UiLayoutDirection::Row))
    }

    #[must_use]
    pub fn section(self, section: UiSectionSpec) -> Self {
        self.node(UiNodeSpec::section(section))
    }

    #[must_use]
    pub fn tabs(self, tabs: UiTabsSpec) -> Self {
        self.node(UiNodeSpec::tabs(tabs))
    }

    #[must_use]
    pub fn text(self, text: UiTextSpec) -> Self {
        self.node(UiNodeSpec::text(text))
    }

    #[must_use]
    pub fn window(self, window: UiWindowSpec) -> Self {
        self.node(UiNodeSpec::window(window))
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.ui = self.ui.bind(state);
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.ui = self.ui.bind_checked(state)?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.ui.validate_state(state)
    }

    #[must_use]
    pub fn schema(&self) -> UiComponentSpecSchema<'_> {
        UiComponentSpecSchema::from_spec(self)
    }

    #[must_use]
    pub fn ui_schema(&self) -> UiSpecSchema<'_> {
        self.ui.schema()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'_>> {
        self.ui.node_schema()
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'_>> {
        self.ui.state_schema()
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'_>> {
        self.ui.action_schema()
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        let slot_count = component_slot_count(self);
        if slot_count > 1 {
            return Err(UiSpecError::MultipleChildrenSlots { count: slot_count });
        }
        UiSpec {
            nodes: project_nodes(self.node_specs(), &[]),
        }
        .validate()
    }

    pub fn build(self) -> Result<Vec<WidgetNode>, UiSpecError> {
        self.validate()?;
        UiSpec {
            nodes: project_nodes(self.node_specs(), &[]),
        }
        .build()
    }

    pub fn build_into_root(self, root: &mut Root) -> Result<(), UiSpecError> {
        self.validate()?;
        UiSpec {
            nodes: project_nodes(self.node_specs(), &[]),
        }
        .build_into_root(root)
    }

    pub fn expand_components(
        &self,
        registry: &UiComponentRegistry,
    ) -> Result<UiSpec, UiComponentRegistryError> {
        registry.expand_component(self)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn ui_spec(&self) -> &UiSpec {
        &self.ui
    }

    #[must_use]
    pub fn property_specs(&self) -> &[UiPropertySpec] {
        &self.properties
    }

    #[must_use]
    pub fn property_spec(&self, name: &str) -> Option<&UiPropertySpec> {
        self.properties
            .iter()
            .find(|property| property.name() == name)
    }

    #[must_use]
    pub fn initial_state(&self) -> FormState {
        let mut state = FormState::new();
        for property in &self.properties {
            if let Some(value) = property.default_value() {
                state.set(property.name(), value);
            }
        }
        state
    }

    #[must_use]
    pub fn into_ui_spec(self) -> UiSpec {
        self.ui
    }

    pub(crate) fn into_root_ui_spec(self) -> Result<UiSpec, UiSpecError> {
        self.validate()?;
        Ok(UiSpec {
            nodes: project_nodes(self.node_specs(), &[]),
        })
    }

    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        self.ui.node_specs()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ui.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ui.is_empty()
    }
}

/// One typed property declared by a named UI component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPropertySpec {
    name: String,
    state_type: FormStateType,
    default: Option<String>,
}

impl UiPropertySpec {
    #[must_use]
    pub fn new(name: impl Into<String>, state_type: FormStateType) -> Self {
        Self {
            name: name.into(),
            state_type,
            default: None,
        }
    }

    #[must_use]
    pub fn string(name: impl Into<String>) -> Self {
        Self::new(name, FormStateType::String)
    }

    #[must_use]
    pub fn i64(name: impl Into<String>) -> Self {
        Self::new(name, FormStateType::I64)
    }

    #[must_use]
    pub fn bool(name: impl Into<String>) -> Self {
        Self::new(name, FormStateType::Bool)
    }

    #[must_use]
    pub fn usize(name: impl Into<String>) -> Self {
        Self::new(name, FormStateType::Usize)
    }

    #[must_use]
    pub fn default(mut self, value: impl Into<String>) -> Self {
        self.default = Some(value.into());
        self
    }

    #[must_use]
    pub fn default_string(self, value: impl Into<String>) -> Self {
        self.default(value)
    }

    #[must_use]
    pub fn default_i64(self, value: i64) -> Self {
        self.default(value.to_string())
    }

    #[must_use]
    pub fn default_bool(self, value: bool) -> Self {
        self.default(value.to_string())
    }

    #[must_use]
    pub fn default_usize(self, value: usize) -> Self {
        self.default(value.to_string())
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        self.state_type
    }

    #[must_use]
    pub fn default_value(&self) -> Option<&str> {
        self.default.as_deref()
    }
}

/// Literal kind used by a component instance property assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiPropertyValueKind {
    String,
    Integer,
    Bool,
}

/// One literal value assigned to a component instance property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPropertyValueSpec {
    kind: UiPropertyValueKind,
    value: String,
}

impl UiPropertyValueSpec {
    #[must_use]
    pub fn string(value: impl Into<String>) -> Self {
        Self {
            kind: UiPropertyValueKind::String,
            value: value.into(),
        }
    }

    #[must_use]
    pub fn i64(value: i64) -> Self {
        Self {
            kind: UiPropertyValueKind::Integer,
            value: value.to_string(),
        }
    }

    #[must_use]
    pub fn usize(value: usize) -> Self {
        Self {
            kind: UiPropertyValueKind::Integer,
            value: value.to_string(),
        }
    }

    #[must_use]
    pub fn bool(value: bool) -> Self {
        Self {
            kind: UiPropertyValueKind::Bool,
            value: value.to_string(),
        }
    }

    #[must_use]
    pub const fn kind(&self) -> UiPropertyValueKind {
        self.kind
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn as_i64(&self) -> Result<Option<i64>, ParseIntError> {
        if self.kind == UiPropertyValueKind::Integer {
            self.value.parse::<i64>().map(Some)
        } else {
            Ok(None)
        }
    }

    pub fn as_usize(&self) -> Result<Option<usize>, ParseIntError> {
        if self.kind == UiPropertyValueKind::Integer {
            self.value.parse::<usize>().map(Some)
        } else {
            Ok(None)
        }
    }

    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        if self.kind == UiPropertyValueKind::Bool {
            parse_bool(&self.value)
        } else {
            None
        }
    }
}

/// One property assignment supplied by a component instance node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPropertyAssignmentSpec {
    name: String,
    value: UiPropertyValueSpec,
}

impl UiPropertyAssignmentSpec {
    #[must_use]
    pub fn new(name: impl Into<String>, value: UiPropertyValueSpec) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }

    #[must_use]
    pub fn string(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(name, UiPropertyValueSpec::string(value))
    }

    #[must_use]
    pub fn i64(name: impl Into<String>, value: i64) -> Self {
        Self::new(name, UiPropertyValueSpec::i64(value))
    }

    #[must_use]
    pub fn usize(name: impl Into<String>, value: usize) -> Self {
        Self::new(name, UiPropertyValueSpec::usize(value))
    }

    #[must_use]
    pub fn bool(name: impl Into<String>, value: bool) -> Self {
        Self::new(name, UiPropertyValueSpec::bool(value))
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn value(&self) -> &UiPropertyValueSpec {
        &self.value
    }
}

/// A semantic node that instantiates a named UI component.
///
/// Property assignments bind the component's own template. Nodes added with
/// [`Self::node`] or [`Self::nodes`] remain caller-owned and are projected at
/// the component's [`children_slot`] during registry expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiComponentInstanceSpec {
    name: String,
    binding_scope: Option<String>,
    properties: Vec<UiPropertyAssignmentSpec>,
    nodes: Vec<UiNodeSpec>,
}

impl UiComponentInstanceSpec {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            binding_scope: None,
            properties: Vec::new(),
            nodes: Vec::new(),
        }
    }

    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.binding_scope = Some(key.into());
        self
    }

    #[must_use]
    pub fn scope(self, scope: impl Into<String>) -> Self {
        self.key(scope)
    }

    #[must_use]
    pub fn property(mut self, property: UiPropertyAssignmentSpec) -> Self {
        self.properties.push(property);
        self
    }

    #[must_use]
    pub fn properties(
        mut self,
        properties: impl IntoIterator<Item = UiPropertyAssignmentSpec>,
    ) -> Self {
        self.properties.extend(properties);
        self
    }

    /// Adds one caller-owned semantic child to project into this component.
    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.nodes.push(node);
        self
    }

    /// Adds caller-owned semantic children in projection order.
    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.nodes.extend(nodes);
        self
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn binding_scope(&self) -> Option<&str> {
        self.binding_scope.as_deref()
    }

    #[must_use]
    pub fn scope_value(&self) -> Option<&str> {
        self.binding_scope()
    }

    #[must_use]
    pub fn property_assignments(&self) -> &[UiPropertyAssignmentSpec] {
        &self.properties
    }

    /// Returns caller-owned semantic children in projection order.
    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        &self.nodes
    }

    #[must_use]
    pub fn schema(&self) -> UiComponentInstanceSpecSchema<'_> {
        UiComponentInstanceSpecSchema::from_spec(self)
    }

    pub(super) fn bind_nodes(mut self, state: &FormState) -> Self {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind(state))
            .collect();
        self
    }

    pub(super) fn bind_nodes_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub(super) fn validate_node_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in &self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn property_assignment(&self, name: &str) -> Option<&UiPropertyAssignmentSpec> {
        self.properties
            .iter()
            .find(|property| property.name() == name)
    }

    #[must_use]
    pub fn property_values(&self) -> FormState {
        FormState::from_pairs(
            self.properties
                .iter()
                .map(|property| (property.name().to_string(), property.value().value())),
        )
    }

    pub fn validate(&self) -> Result<(), UiComponentInstanceError> {
        if self.name.is_empty() {
            return Err(UiComponentInstanceError::EmptyComponentName);
        }
        if let Some(scope) = self.binding_scope() {
            if scope.is_empty() {
                return Err(UiComponentInstanceError::EmptyBindingScope);
            }
            if !is_component_scope_segment(scope) {
                return Err(UiComponentInstanceError::InvalidBindingScope {
                    scope: scope.to_string(),
                });
            }
        }
        let mut names = BTreeSet::new();
        for (index, property) in self.properties.iter().enumerate() {
            if property.name().is_empty() {
                return Err(UiComponentInstanceError::EmptyPropertyName { index });
            }
            if !names.insert(property.name().to_string()) {
                return Err(UiComponentInstanceError::DuplicateProperty {
                    name: property.name().to_string(),
                });
            }
        }
        for (index, node) in self.nodes.iter().enumerate() {
            node.validate_at(index)
                .map_err(|source| UiComponentInstanceError::InvalidChild {
                    index,
                    source: Box::new(source),
                })?;
        }
        Ok(())
    }
}

/// Registry for resolving named component instance nodes into plain UI specs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiComponentRegistry {
    components: BTreeMap<String, UiComponentSpec>,
}

impl UiComponentRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_components(
        components: impl IntoIterator<Item = UiComponentSpec>,
    ) -> Result<Self, UiComponentRegistryError> {
        let mut registry = Self::new();
        for component in components {
            registry.register(component)?;
        }
        Ok(registry)
    }

    pub fn with_component(
        mut self,
        component: UiComponentSpec,
    ) -> Result<Self, UiComponentRegistryError> {
        self.register(component)?;
        Ok(self)
    }

    pub fn register(&mut self, component: UiComponentSpec) -> Result<(), UiComponentRegistryError> {
        validate_component_definition(&component)?;
        let name = component.name().to_string();
        if self.components.contains_key(&name) {
            return Err(UiComponentRegistryError::DuplicateComponent { name });
        }
        self.components.insert(name, component);
        Ok(())
    }

    #[must_use]
    pub fn component(&self, name: &str) -> Option<&UiComponentSpec> {
        self.components.get(name)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.components.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn component_names(&self) -> impl Iterator<Item = &str> {
        self.components.keys().map(String::as_str)
    }

    pub fn expand_ui(&self, ui: &UiSpec) -> Result<UiSpec, UiComponentRegistryError> {
        let mut scope = Vec::new();
        Ok(UiSpec {
            nodes: self.expand_nodes(ui.node_specs(), &mut scope)?,
        })
    }

    pub fn expand_component(
        &self,
        component: &UiComponentSpec,
    ) -> Result<UiSpec, UiComponentRegistryError> {
        validate_component_definition(component)?;
        self.validate_component_dependencies(component, &mut Vec::new())?;
        let mut scope = Vec::new();
        let bound = component.ui_spec().clone().bind(&component.initial_state());
        let projected = project_nodes(bound.node_specs(), &[]);
        Ok(UiSpec {
            nodes: self.expand_nodes(&projected, &mut scope)?,
        })
    }

    fn expand_nodes(
        &self,
        nodes: &[UiNodeSpec],
        scope: &mut Vec<String>,
    ) -> Result<Vec<UiNodeSpec>, UiComponentRegistryError> {
        let mut expanded = Vec::new();
        for node in nodes {
            expanded.extend(self.expand_node(node, scope)?);
        }
        Ok(expanded)
    }

    fn expand_node(
        &self,
        node: &UiNodeSpec,
        scope: &mut Vec<String>,
    ) -> Result<Vec<UiNodeSpec>, UiComponentRegistryError> {
        match node {
            UiNodeSpec::ChildrenSlot => Err(UiComponentRegistryError::UnexpectedChildrenSlot),
            UiNodeSpec::Component(component) => self.expand_instance(component, scope),
            UiNodeSpec::Form(form) => Ok(vec![UiNodeSpec::Form(scoped_form(form, scope))]),
            UiNodeSpec::Layout(layout) => Ok(vec![UiNodeSpec::Layout(UiLayoutSpec {
                direction: layout.direction,
                id: layout.id,
                gap: layout.gap,
                padding: layout.padding,
                alignment: layout.alignment,
                spacer: layout.spacer,
                child_options: layout.child_options.clone(),
                nodes: self.expand_nodes(layout.node_specs(), scope)?,
            })]),
            UiNodeSpec::Section(section) => Ok(vec![UiNodeSpec::Section(UiSectionSpec {
                title: section.title.clone(),
                id: section.id,
                nodes: self.expand_nodes(section.node_specs(), scope)?,
            })]),
            UiNodeSpec::Tabs(tabs) => {
                let mut pages = Vec::with_capacity(tabs.pages.len());
                for page in &tabs.pages {
                    pages.push(UiTabPageSpec {
                        title: page.title.clone(),
                        disabled: page.disabled,
                        shortcut: page.shortcut,
                        default_focus: page.default_focus,
                        nodes: self.expand_nodes(page.node_specs(), scope)?,
                    });
                }
                Ok(vec![UiNodeSpec::Tabs(UiTabsSpec {
                    id: tabs.id,
                    help_ctx: tabs.help_ctx,
                    render_mode: tabs.render_mode,
                    pages,
                })])
            }
            UiNodeSpec::Text(text) => Ok(vec![UiNodeSpec::Text(text.clone())]),
            UiNodeSpec::Window(window) => Ok(vec![UiNodeSpec::Window(UiWindowSpec {
                title: window.title.clone(),
                id: window.id,
                width_policy: window.width_policy,
                height_policy: window.height_policy,
                viewport_margin: window.viewport_margin,
                help_ctx: window.help_ctx,
                nodes: self.expand_nodes(window.node_specs(), scope)?,
            })]),
        }
    }

    fn expand_instance(
        &self,
        instance: &UiComponentInstanceSpec,
        scope: &mut Vec<String>,
    ) -> Result<Vec<UiNodeSpec>, UiComponentRegistryError> {
        instance
            .validate()
            .map_err(|source| UiComponentRegistryError::InvalidInstance {
                name: instance.name().to_string(),
                source,
            })?;
        let component = self.component(instance.name()).ok_or_else(|| {
            UiComponentRegistryError::MissingComponent {
                name: instance.name().to_string(),
            }
        })?;
        validate_component_definition(component)?;
        self.validate_component_dependencies(component, &mut Vec::new())?;
        let slot_count = component_slot_count(component);
        if slot_count == 0 && !instance.node_specs().is_empty() {
            return Err(UiComponentRegistryError::ComponentDoesNotAcceptChildren {
                component: component.name().to_string(),
            });
        }

        let mut state = component.initial_state();
        for assignment in instance.property_assignments() {
            let property = component.property_spec(assignment.name()).ok_or_else(|| {
                UiComponentRegistryError::UnknownProperty {
                    component: component.name().to_string(),
                    property: assignment.name().to_string(),
                }
            })?;
            validate_property_assignment(component.name(), property, assignment.value())?;
            state.set(assignment.name(), assignment.value().value());
        }

        let previous_scope_len = scope.len();
        if let Some(segment) = instance.binding_scope() {
            scope.push(segment.to_string());
        }
        let bound = component.ui_spec().clone().bind(&state);
        let projected = project_nodes(bound.node_specs(), instance.node_specs());
        let expanded = self.expand_nodes(&projected, scope);
        scope.truncate(previous_scope_len);
        expanded
    }

    fn validate_component_dependencies(
        &self,
        component: &UiComponentSpec,
        stack: &mut Vec<String>,
    ) -> Result<(), UiComponentRegistryError> {
        if stack.iter().any(|name| name == component.name()) {
            return Err(UiComponentRegistryError::RecursiveComponent {
                name: component.name().to_string(),
            });
        }
        stack.push(component.name().to_string());
        let result = self.validate_node_dependencies(component.node_specs(), stack);
        stack.pop();
        result
    }

    fn validate_node_dependencies(
        &self,
        nodes: &[UiNodeSpec],
        stack: &mut Vec<String>,
    ) -> Result<(), UiComponentRegistryError> {
        for node in nodes {
            match node {
                UiNodeSpec::ChildrenSlot | UiNodeSpec::Form(_) | UiNodeSpec::Text(_) => {}
                UiNodeSpec::Component(instance) => {
                    let dependency = self.component(instance.name()).ok_or_else(|| {
                        UiComponentRegistryError::MissingComponent {
                            name: instance.name().to_string(),
                        }
                    })?;
                    self.validate_component_dependencies(dependency, stack)?;
                    self.validate_node_dependencies(instance.node_specs(), stack)?;
                }
                UiNodeSpec::Layout(layout) => {
                    self.validate_node_dependencies(layout.node_specs(), stack)?;
                }
                UiNodeSpec::Section(section) => {
                    self.validate_node_dependencies(section.node_specs(), stack)?;
                }
                UiNodeSpec::Tabs(tabs) => {
                    for page in &tabs.pages {
                        self.validate_node_dependencies(page.node_specs(), stack)?;
                    }
                }
                UiNodeSpec::Window(window) => {
                    self.validate_node_dependencies(window.node_specs(), stack)?;
                }
            }
        }
        Ok(())
    }
}

fn project_nodes(nodes: &[UiNodeSpec], supplied: &[UiNodeSpec]) -> Vec<UiNodeSpec> {
    let mut projected = Vec::new();
    for node in nodes {
        match node {
            UiNodeSpec::ChildrenSlot => projected.extend_from_slice(supplied),
            UiNodeSpec::Component(instance) => {
                let mut instance = instance.clone();
                instance.nodes = project_nodes(instance.node_specs(), supplied);
                projected.push(UiNodeSpec::Component(instance));
            }
            UiNodeSpec::Form(form) => projected.push(UiNodeSpec::Form(form.clone())),
            UiNodeSpec::Layout(layout) => projected.push(UiNodeSpec::Layout(UiLayoutSpec {
                direction: layout.direction,
                id: layout.id,
                gap: layout.gap,
                padding: layout.padding,
                alignment: layout.alignment,
                spacer: layout.spacer,
                child_options: layout.child_options.clone(),
                nodes: project_nodes(layout.node_specs(), supplied),
            })),
            UiNodeSpec::Section(section) => projected.push(UiNodeSpec::Section(UiSectionSpec {
                title: section.title.clone(),
                id: section.id,
                nodes: project_nodes(section.node_specs(), supplied),
            })),
            UiNodeSpec::Tabs(tabs) => projected.push(UiNodeSpec::Tabs(UiTabsSpec {
                id: tabs.id,
                help_ctx: tabs.help_ctx,
                render_mode: tabs.render_mode,
                pages: tabs
                    .pages
                    .iter()
                    .map(|page| UiTabPageSpec {
                        title: page.title.clone(),
                        disabled: page.disabled,
                        shortcut: page.shortcut,
                        default_focus: page.default_focus,
                        nodes: project_nodes(page.node_specs(), supplied),
                    })
                    .collect(),
            })),
            UiNodeSpec::Text(text) => projected.push(UiNodeSpec::Text(text.clone())),
            UiNodeSpec::Window(window) => projected.push(UiNodeSpec::Window(UiWindowSpec {
                title: window.title.clone(),
                id: window.id,
                width_policy: window.width_policy,
                height_policy: window.height_policy,
                viewport_margin: window.viewport_margin,
                help_ctx: window.help_ctx,
                nodes: project_nodes(window.node_specs(), supplied),
            })),
        }
    }
    projected
}

fn component_slot_count(component: &UiComponentSpec) -> usize {
    count_children_slots(component.node_specs())
}

fn count_children_slots(nodes: &[UiNodeSpec]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            UiNodeSpec::ChildrenSlot => 1,
            UiNodeSpec::Component(instance) => count_children_slots(instance.node_specs()),
            UiNodeSpec::Form(_) | UiNodeSpec::Text(_) => 0,
            UiNodeSpec::Layout(layout) => count_children_slots(layout.node_specs()),
            UiNodeSpec::Section(section) => count_children_slots(section.node_specs()),
            UiNodeSpec::Tabs(tabs) => tabs
                .pages
                .iter()
                .map(|page| count_children_slots(page.node_specs()))
                .sum(),
            UiNodeSpec::Window(window) => count_children_slots(window.node_specs()),
        })
        .sum()
}

fn scoped_form(form: &FormSpec, scope: &[String]) -> FormSpec {
    match binding_scope_prefix(scope) {
        Some(prefix) => form.clone().with_key_prefix(&prefix),
        None => form.clone(),
    }
}

fn binding_scope_prefix(scope: &[String]) -> Option<String> {
    if scope.is_empty() {
        None
    } else {
        Some(scope.join("."))
    }
}

/// Error returned while registering or expanding declarative UI components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiComponentRegistryError {
    EmptyComponentName,
    DuplicateComponent {
        name: String,
    },
    EmptyComponentProperty {
        component: String,
        index: usize,
    },
    DuplicateComponentProperty {
        component: String,
        property: String,
    },
    InvalidComponentPropertyDefault {
        component: String,
        property: String,
        expected: FormStateType,
        value: String,
    },
    InvalidInstance {
        name: String,
        source: UiComponentInstanceError,
    },
    MissingComponent {
        name: String,
    },
    RecursiveComponent {
        name: String,
    },
    InvalidComponentTemplate {
        component: String,
        source: Box<UiSpecError>,
    },
    ComponentDoesNotAcceptChildren {
        component: String,
    },
    UnexpectedChildrenSlot,
    UnknownProperty {
        component: String,
        property: String,
    },
    InvalidPropertyType {
        component: String,
        property: String,
        expected: FormStateType,
        found: UiPropertyValueKind,
    },
    InvalidPropertyValue {
        component: String,
        property: String,
        expected: FormStateType,
        value: String,
    },
}

impl fmt::Display for UiComponentRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyComponentName => write!(f, "empty component name"),
            Self::DuplicateComponent { name } => {
                write!(f, "duplicate component `{name}`")
            }
            Self::EmptyComponentProperty { component, index } => {
                write!(
                    f,
                    "empty property name at index {index} in component `{component}`"
                )
            }
            Self::DuplicateComponentProperty {
                component,
                property,
            } => {
                write!(
                    f,
                    "duplicate property `{property}` in component `{component}`"
                )
            }
            Self::InvalidComponentPropertyDefault {
                component,
                property,
                expected,
                value,
            } => {
                write!(
                    f,
                    "invalid default `{value}` for {expected:?} property `{property}` in component `{component}`"
                )
            }
            Self::InvalidInstance { name, source } => {
                write!(f, "invalid component instance `{name}`: {source}")
            }
            Self::MissingComponent { name } => {
                write!(f, "missing component `{name}`")
            }
            Self::RecursiveComponent { name } => {
                write!(f, "recursive component expansion through `{name}`")
            }
            Self::InvalidComponentTemplate { component, source } => {
                write!(f, "invalid template for component `{component}`: {source}")
            }
            Self::ComponentDoesNotAcceptChildren { component } => {
                write!(f, "component `{component}` does not declare `@children`")
            }
            Self::UnexpectedChildrenSlot => {
                write!(
                    f,
                    "component child slot appears outside a component template"
                )
            }
            Self::UnknownProperty {
                component,
                property,
            } => {
                write!(
                    f,
                    "unknown property `{property}` for component `{component}`"
                )
            }
            Self::InvalidPropertyType {
                component,
                property,
                expected,
                found,
            } => {
                write!(
                    f,
                    "invalid {found:?} value for {expected:?} property `{property}` in component `{component}`"
                )
            }
            Self::InvalidPropertyValue {
                component,
                property,
                expected,
                value,
            } => {
                write!(
                    f,
                    "invalid value `{value}` for {expected:?} property `{property}` in component `{component}`"
                )
            }
        }
    }
}

impl Error for UiComponentRegistryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidInstance { source, .. } => Some(source),
            Self::InvalidComponentTemplate { source, .. } => Some(source),
            Self::EmptyComponentName
            | Self::DuplicateComponent { .. }
            | Self::EmptyComponentProperty { .. }
            | Self::DuplicateComponentProperty { .. }
            | Self::InvalidComponentPropertyDefault { .. }
            | Self::MissingComponent { .. }
            | Self::RecursiveComponent { .. }
            | Self::ComponentDoesNotAcceptChildren { .. }
            | Self::UnexpectedChildrenSlot
            | Self::UnknownProperty { .. }
            | Self::InvalidPropertyType { .. }
            | Self::InvalidPropertyValue { .. } => None,
        }
    }
}

fn validate_component_definition(
    component: &UiComponentSpec,
) -> Result<(), UiComponentRegistryError> {
    if component.name().is_empty() {
        return Err(UiComponentRegistryError::EmptyComponentName);
    }
    let mut names = BTreeSet::new();
    for (index, property) in component.property_specs().iter().enumerate() {
        if property.name().is_empty() {
            return Err(UiComponentRegistryError::EmptyComponentProperty {
                component: component.name().to_string(),
                index,
            });
        }
        if !names.insert(property.name().to_string()) {
            return Err(UiComponentRegistryError::DuplicateComponentProperty {
                component: component.name().to_string(),
                property: property.name().to_string(),
            });
        }
        if let Some(value) = property.default_value() {
            validate_component_property_default(component.name(), property, value)?;
        }
    }
    component.validate().map_err(
        |source| UiComponentRegistryError::InvalidComponentTemplate {
            component: component.name().to_string(),
            source: Box::new(source),
        },
    )?;
    Ok(())
}

fn validate_component_property_default(
    component_name: &str,
    property: &UiPropertySpec,
    value: &str,
) -> Result<(), UiComponentRegistryError> {
    let valid = match property.state_type() {
        FormStateType::String => true,
        FormStateType::I64 => value.parse::<i64>().is_ok(),
        FormStateType::Bool => parse_bool(value).is_some(),
        FormStateType::Usize => value.parse::<usize>().is_ok(),
    };
    if valid {
        Ok(())
    } else {
        Err(UiComponentRegistryError::InvalidComponentPropertyDefault {
            component: component_name.to_string(),
            property: property.name().to_string(),
            expected: property.state_type(),
            value: value.to_string(),
        })
    }
}

fn validate_property_assignment(
    component_name: &str,
    property: &UiPropertySpec,
    value: &UiPropertyValueSpec,
) -> Result<(), UiComponentRegistryError> {
    let expected = property.state_type();
    let valid_type = matches!(
        (expected, value.kind()),
        (FormStateType::String, UiPropertyValueKind::String)
            | (
                FormStateType::I64 | FormStateType::Usize,
                UiPropertyValueKind::Integer
            )
            | (FormStateType::Bool, UiPropertyValueKind::Bool)
    );
    if !valid_type {
        return Err(UiComponentRegistryError::InvalidPropertyType {
            component: component_name.to_string(),
            property: property.name().to_string(),
            expected,
            found: value.kind(),
        });
    }
    let valid_value = match expected {
        FormStateType::String => true,
        FormStateType::I64 => value.as_i64().is_ok_and(|parsed| parsed.is_some()),
        FormStateType::Bool => value.as_bool().is_some(),
        FormStateType::Usize => value.as_usize().is_ok_and(|parsed| parsed.is_some()),
    };
    if valid_value {
        Ok(())
    } else {
        Err(UiComponentRegistryError::InvalidPropertyValue {
            component: component_name.to_string(),
            property: property.name().to_string(),
            expected,
            value: value.value().to_string(),
        })
    }
}

fn is_component_scope_segment(scope: &str) -> bool {
    let mut chars = scope.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A full declarative UI document: component declarations plus one root UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiDocumentSpec {
    components: Vec<UiComponentSpec>,
    ui: UiSpec,
}

impl UiDocumentSpec {
    #[must_use]
    pub fn new(ui: UiSpec) -> Self {
        Self {
            components: Vec::new(),
            ui,
        }
    }

    #[must_use]
    pub fn component(mut self, component: UiComponentSpec) -> Self {
        self.components.push(component);
        self
    }

    #[must_use]
    pub fn components(mut self, components: impl IntoIterator<Item = UiComponentSpec>) -> Self {
        self.components.extend(components);
        self
    }

    #[must_use]
    pub fn component_specs(&self) -> &[UiComponentSpec] {
        &self.components
    }

    #[must_use]
    pub fn component_spec(&self, name: &str) -> Option<&UiComponentSpec> {
        self.components
            .iter()
            .find(|component| component.name() == name)
    }

    #[must_use]
    pub const fn ui_spec(&self) -> &UiSpec {
        &self.ui
    }

    #[must_use]
    pub fn into_ui_spec(self) -> UiSpec {
        self.ui
    }

    pub fn registry(&self) -> Result<UiComponentRegistry, UiComponentRegistryError> {
        UiComponentRegistry::from_components(self.components.clone())
    }

    pub fn expand_ui(&self) -> Result<UiSpec, UiComponentRegistryError> {
        self.ui.expand_components(&self.registry()?)
    }

    pub fn build(&self) -> Result<Vec<WidgetNode>, UiDocumentError> {
        Ok(self.expand_ui()?.build()?)
    }

    pub fn build_into_root(&self, root: &mut Root) -> Result<(), UiDocumentError> {
        Ok(self.expand_ui()?.build_into_root(root)?)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.components.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

/// Error returned while expanding or building a full declarative UI document.
#[derive(Debug)]
pub enum UiDocumentError {
    ComponentRegistry(UiComponentRegistryError),
    Ui(UiSpecError),
}

impl fmt::Display for UiDocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ComponentRegistry(source) => write!(f, "{source}"),
            Self::Ui(source) => write!(f, "{source}"),
        }
    }
}

impl Error for UiDocumentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ComponentRegistry(source) => Some(source),
            Self::Ui(source) => Some(source),
        }
    }
}

impl From<UiComponentRegistryError> for UiDocumentError {
    fn from(value: UiComponentRegistryError) -> Self {
        Self::ComponentRegistry(value)
    }
}

impl From<UiSpecError> for UiDocumentError {
    fn from(value: UiSpecError) -> Self {
        Self::Ui(value)
    }
}

use super::*;

/// Borrowed inspection view for one named semantic UI component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiComponentSpecSchema<'a> {
    component: &'a UiComponentSpec,
}

impl<'a> UiComponentSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(component: &'a UiComponentSpec) -> Self {
        Self { component }
    }

    #[must_use]
    pub fn name(&self) -> &'a str {
        self.component.name()
    }

    #[must_use]
    pub fn ui_schema(&self) -> UiSpecSchema<'a> {
        self.component.ui_schema()
    }

    #[must_use]
    pub fn property_specs(&self) -> &'a [UiPropertySpec] {
        self.component.property_specs()
    }

    pub fn property_schema(&self) -> impl Iterator<Item = UiPropertySpecSchema<'a>> {
        self.component
            .property_specs()
            .iter()
            .enumerate()
            .map(|(index, property)| UiPropertySpecSchema::new(index, property))
    }

    #[must_use]
    pub fn property(&self, name: &str) -> Option<UiPropertySpecSchema<'a>> {
        self.component
            .property_specs()
            .iter()
            .enumerate()
            .find(|(_, property)| property.name() == name)
            .map(|(index, property)| UiPropertySpecSchema::new(index, property))
    }

    #[must_use]
    pub fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.component.node_specs()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.component.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.component.is_empty()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.component.node_schema()
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'a>> {
        self.component.state_schema()
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'a>> {
        self.component.action_schema()
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.component.validate_state(state)
    }
}

/// Borrowed inspection view for one component property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiPropertySpecSchema<'a> {
    index: usize,
    property: &'a UiPropertySpec,
}

impl<'a> UiPropertySpecSchema<'a> {
    #[must_use]
    pub const fn new(index: usize, property: &'a UiPropertySpec) -> Self {
        Self { index, property }
    }

    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    #[must_use]
    pub fn name(&self) -> &'a str {
        self.property.name()
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        self.property.state_type()
    }

    #[must_use]
    pub fn default_value(&self) -> Option<&'a str> {
        self.property.default_value()
    }
}

/// Borrowed inspection view for one component instance node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiComponentInstanceSpecSchema<'a> {
    component: &'a UiComponentInstanceSpec,
}

impl<'a> UiComponentInstanceSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(component: &'a UiComponentInstanceSpec) -> Self {
        Self { component }
    }

    #[must_use]
    pub fn name(&self) -> &'a str {
        self.component.name()
    }

    #[must_use]
    pub fn binding_scope(&self) -> Option<&'a str> {
        self.component.binding_scope()
    }

    #[must_use]
    pub fn property_assignments(&self) -> &'a [UiPropertyAssignmentSpec] {
        self.component.property_assignments()
    }

    #[must_use]
    pub fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.component.node_specs()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.component
            .node_specs()
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn property_schema(&self) -> impl Iterator<Item = UiPropertyAssignmentSpecSchema<'a>> {
        self.component
            .property_assignments()
            .iter()
            .enumerate()
            .map(|(index, property)| UiPropertyAssignmentSpecSchema::new(index, property))
    }

    #[must_use]
    pub fn property(&self, name: &str) -> Option<UiPropertyAssignmentSpecSchema<'a>> {
        self.component
            .property_assignments()
            .iter()
            .enumerate()
            .find(|(_, property)| property.name() == name)
            .map(|(index, property)| UiPropertyAssignmentSpecSchema::new(index, property))
    }

    pub fn validate(&self) -> Result<(), UiComponentInstanceError> {
        self.component.validate()
    }
}

/// Borrowed inspection view for one component instance property assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiPropertyAssignmentSpecSchema<'a> {
    index: usize,
    property: &'a UiPropertyAssignmentSpec,
}

impl<'a> UiPropertyAssignmentSpecSchema<'a> {
    #[must_use]
    pub const fn new(index: usize, property: &'a UiPropertyAssignmentSpec) -> Self {
        Self { index, property }
    }

    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    #[must_use]
    pub fn name(&self) -> &'a str {
        self.property.name()
    }

    #[must_use]
    pub const fn value(&self) -> &'a UiPropertyValueSpec {
        self.property.value()
    }

    #[must_use]
    pub const fn value_kind(&self) -> UiPropertyValueKind {
        self.property.value().kind()
    }

    #[must_use]
    pub fn value_text(&self) -> &'a str {
        self.property.value().value()
    }
}

/// Borrowed inspection view for a complete semantic UI specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiSpecSchema<'a> {
    nodes: &'a [UiNodeSpec],
}

impl<'a> UiSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(spec: &'a UiSpec) -> Self {
        Self {
            nodes: spec.node_specs(),
        }
    }

    #[must_use]
    pub const fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.nodes
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.nodes.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    #[must_use]
    pub fn node(&self, index: usize) -> Option<UiNodeSchema<'a>> {
        self.nodes
            .get(index)
            .map(|node| UiNodeSchema::new(index, node))
    }

    #[must_use]
    pub fn form_schema(&self, index: usize) -> Option<FormSpecSchema<'a>> {
        self.node(index).and_then(|node| node.form_schema())
    }

    #[must_use]
    pub fn layout_schema(&self, index: usize) -> Option<UiLayoutSpecSchema<'a>> {
        self.node(index).and_then(|node| node.layout_schema())
    }

    #[must_use]
    pub fn component_schema(&self, index: usize) -> Option<UiComponentInstanceSpecSchema<'a>> {
        self.node(index).and_then(|node| node.component_schema())
    }

    #[must_use]
    pub fn section_schema(&self, index: usize) -> Option<UiSectionSpecSchema<'a>> {
        self.node(index).and_then(|node| node.section_schema())
    }

    #[must_use]
    pub fn tabs_schema(&self, index: usize) -> Option<UiTabsSpecSchema<'a>> {
        self.node(index).and_then(|node| node.tabs_schema())
    }

    #[must_use]
    pub fn text_schema(&self, index: usize) -> Option<UiTextSpecSchema<'a>> {
        self.node(index).and_then(|node| node.text_schema())
    }

    #[must_use]
    pub fn window_schema(&self, index: usize) -> Option<UiWindowSpecSchema<'a>> {
        self.node(index).and_then(|node| node.window_schema())
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'a>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'a>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }
}

/// Borrowed inspection view for one semantic UI node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiNodeSchema<'a> {
    index: usize,
    node: &'a UiNodeSpec,
}

impl<'a> UiNodeSchema<'a> {
    #[must_use]
    pub const fn new(index: usize, node: &'a UiNodeSpec) -> Self {
        Self { index, node }
    }

    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    #[must_use]
    pub const fn kind(&self) -> UiNodeKind {
        self.node.kind()
    }

    #[must_use]
    pub const fn node_spec(&self) -> &'a UiNodeSpec {
        self.node
    }

    #[must_use]
    pub fn form_schema(&self) -> Option<FormSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Form(form) => Some(FormSpecSchema::from_spec(form)),
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Component(_)
            | UiNodeSpec::Layout(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn component_schema(&self) -> Option<UiComponentInstanceSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Component(component) => {
                Some(UiComponentInstanceSpecSchema::from_spec(component))
            }
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Layout(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_)
            | UiNodeSpec::Form(_) => None,
        }
    }

    #[must_use]
    pub fn layout_schema(&self) -> Option<UiLayoutSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Layout(layout) => Some(UiLayoutSpecSchema::from_spec(layout)),
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn section_schema(&self) -> Option<UiSectionSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Section(section) => Some(UiSectionSpecSchema::from_spec(section)),
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Layout(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn tabs_schema(&self) -> Option<UiTabsSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Tabs(tabs) => Some(UiTabsSpecSchema::from_spec(tabs)),
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Layout(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn text_schema(&self) -> Option<UiTextSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Text(text) => Some(UiTextSpecSchema::from_spec(text)),
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Layout(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn window_schema(&self) -> Option<UiWindowSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::ChildrenSlot
            | UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Layout(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_) => None,
            UiNodeSpec::Window(window) => Some(UiWindowSpecSchema::from_spec(window)),
        }
    }

    pub fn state_schema(self) -> std::vec::IntoIter<UiStateField<'a>> {
        let fields = match self.node {
            UiNodeSpec::ChildrenSlot | UiNodeSpec::Component(_) => Vec::new(),
            UiNodeSpec::Form(form) => form
                .state_schema()
                .map(move |field| UiStateField::new(self.index, self.kind(), form.title(), field))
                .collect::<Vec<_>>(),
            UiNodeSpec::Layout(layout) => layout
                .state_schema()
                .map(move |field| {
                    UiStateField::new(self.index, self.kind(), field.form_title(), field.field())
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Section(section) => section
                .state_schema()
                .map(move |field| {
                    UiStateField::new(self.index, self.kind(), field.form_title(), field.field())
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Tabs(tabs) => tabs
                .state_schema()
                .map(move |field| {
                    UiStateField::new(self.index, self.kind(), field.form_title(), field.field())
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Text(_) => Vec::new(),
            UiNodeSpec::Window(window) => window
                .state_schema()
                .map(move |field| {
                    UiStateField::new(self.index, self.kind(), field.form_title(), field.field())
                })
                .collect::<Vec<_>>(),
        };
        fields.into_iter()
    }

    pub fn action_schema(self) -> std::vec::IntoIter<UiActionBinding<'a>> {
        let actions = match self.node {
            UiNodeSpec::ChildrenSlot | UiNodeSpec::Component(_) => Vec::new(),
            UiNodeSpec::Form(form) => form
                .action_schema()
                .map(move |action| {
                    UiActionBinding::new(self.index, self.kind(), form.title(), action)
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Layout(layout) => layout
                .action_schema()
                .map(move |action| {
                    UiActionBinding::new(
                        self.index,
                        self.kind(),
                        action.form_title(),
                        action.action(),
                    )
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Section(section) => section
                .action_schema()
                .map(move |action| {
                    UiActionBinding::new(
                        self.index,
                        self.kind(),
                        action.form_title(),
                        action.action(),
                    )
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Tabs(tabs) => tabs
                .action_schema()
                .map(move |action| {
                    UiActionBinding::new(
                        self.index,
                        self.kind(),
                        action.form_title(),
                        action.action(),
                    )
                })
                .collect::<Vec<_>>(),
            UiNodeSpec::Text(_) => Vec::new(),
            UiNodeSpec::Window(window) => window
                .action_schema()
                .map(move |action| {
                    UiActionBinding::new(
                        self.index,
                        self.kind(),
                        action.form_title(),
                        action.action(),
                    )
                })
                .collect::<Vec<_>>(),
        };
        actions.into_iter()
    }
}

/// Borrowed inspection view for one semantic layout node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiLayoutSpecSchema<'a> {
    layout: &'a UiLayoutSpec,
}

impl<'a> UiLayoutSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(layout: &'a UiLayoutSpec) -> Self {
        Self { layout }
    }

    #[must_use]
    pub const fn direction(&self) -> UiLayoutDirection {
        self.layout.direction_hint()
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.layout.id_hint()
    }

    #[must_use]
    pub const fn gap(&self) -> u16 {
        self.layout.gap_hint()
    }

    #[must_use]
    pub const fn padding(&self) -> UiPadding {
        self.layout.padding_hint()
    }

    #[must_use]
    pub const fn alignment(&self) -> UiLayoutAlignment {
        self.layout.alignment_hint()
    }

    #[must_use]
    pub const fn spacer(&self) -> Option<UiSpacerSpec> {
        self.layout.spacer_hint()
    }

    #[must_use]
    pub fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.layout.node_specs()
    }

    #[must_use]
    pub fn child_options(&self) -> &'a [LayoutChildOptions] {
        self.layout.child_options()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.layout.node_specs().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.layout.node_specs().is_empty()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.layout.node_schema()
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'a>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'a>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.layout.validate_state(state)
    }
}

/// Borrowed inspection view for one semantic section node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiSectionSpecSchema<'a> {
    section: &'a UiSectionSpec,
}

impl<'a> UiSectionSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(section: &'a UiSectionSpec) -> Self {
        Self { section }
    }

    #[must_use]
    pub fn title(&self) -> &'a str {
        self.section.title()
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.section.id_hint()
    }

    #[must_use]
    pub fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.section.node_specs()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.section.node_specs().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.section.node_specs().is_empty()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.section
            .node_specs()
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'a>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'a>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.section.validate_state(state)
    }
}

/// Borrowed inspection view for one semantic tabbed container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiTabsSpecSchema<'a> {
    tabs: &'a UiTabsSpec,
}

impl<'a> UiTabsSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(tabs: &'a UiTabsSpec) -> Self {
        Self { tabs }
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.tabs.id_hint()
    }

    #[must_use]
    pub const fn help_context(&self) -> HelpContext {
        self.tabs.help_context()
    }

    #[must_use]
    pub const fn render_mode(&self) -> TabRenderMode {
        self.tabs.render_mode_hint()
    }

    #[must_use]
    pub fn page_specs(&self) -> &'a [UiTabPageSpec] {
        self.tabs.page_specs()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.tabs.page_specs().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tabs.page_specs().is_empty()
    }

    pub fn page_schema(&self) -> impl Iterator<Item = UiTabPageSpecSchema<'a>> {
        self.tabs.page_schema()
    }

    #[must_use]
    pub fn page(&self, index: usize) -> Option<UiTabPageSpecSchema<'a>> {
        self.tabs
            .page_specs()
            .get(index)
            .map(|page| UiTabPageSpecSchema::new(index, page))
    }

    pub fn state_schema(&self) -> std::vec::IntoIter<UiStateField<'a>> {
        self.page_schema()
            .flat_map(|page| page.state_schema().collect::<Vec<_>>())
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub fn action_schema(&self) -> std::vec::IntoIter<UiActionBinding<'a>> {
        self.page_schema()
            .flat_map(|page| page.action_schema().collect::<Vec<_>>())
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.tabs.validate_state(state)
    }
}

/// Borrowed inspection view for one semantic tab page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiTabPageSpecSchema<'a> {
    index: usize,
    page: &'a UiTabPageSpec,
}

impl<'a> UiTabPageSpecSchema<'a> {
    #[must_use]
    pub const fn new(index: usize, page: &'a UiTabPageSpec) -> Self {
        Self { index, page }
    }

    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    #[must_use]
    pub fn title(&self) -> &'a str {
        self.page.title()
    }

    #[must_use]
    pub const fn disabled(&self) -> bool {
        self.page.disabled_hint()
    }

    #[must_use]
    pub const fn shortcut_hint(&self) -> Option<char> {
        self.page.shortcut_hint()
    }

    #[must_use]
    pub const fn default_focus_hint(&self) -> Option<WidgetId> {
        self.page.default_focus_hint()
    }

    #[must_use]
    pub fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.page.node_specs()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.page.node_schema()
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'a>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'a>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.page.validate_state(state)
    }
}

/// Borrowed inspection view for one semantic text node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiTextSpecSchema<'a> {
    text: &'a UiTextSpec,
}

impl<'a> UiTextSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(text: &'a UiTextSpec) -> Self {
        Self { text }
    }

    #[must_use]
    pub fn text(&self) -> &'a str {
        self.text.text()
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.text.id_hint()
    }
}

/// Borrowed inspection view for one semantic window node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiWindowSpecSchema<'a> {
    window: &'a UiWindowSpec,
}

impl<'a> UiWindowSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(window: &'a UiWindowSpec) -> Self {
        Self { window }
    }

    #[must_use]
    pub fn title(&self) -> &'a str {
        self.window.title()
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.window.id_hint()
    }

    #[must_use]
    pub const fn width_policy(&self) -> AxisSizePolicy {
        self.window.width_policy_hint()
    }

    #[must_use]
    pub const fn height_policy(&self) -> AxisSizePolicy {
        self.window.height_policy_hint()
    }

    #[must_use]
    pub const fn viewport_margin(&self) -> LayoutInsets {
        self.window.viewport_margin_hint()
    }

    #[must_use]
    pub const fn help_context(&self) -> HelpContext {
        self.window.help_context()
    }

    #[must_use]
    pub fn node_specs(&self) -> &'a [UiNodeSpec] {
        self.window.node_specs()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.window.node_specs().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.window.node_specs().is_empty()
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'a>> {
        self.window
            .node_specs()
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'a>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'a>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.window.validate_state(state)
    }
}

/// State-field metadata flattened across a semantic UI specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiStateField<'a> {
    node_index: usize,
    node_kind: UiNodeKind,
    form_title: &'a str,
    field: FormStateField<'a>,
}

impl<'a> UiStateField<'a> {
    #[must_use]
    pub const fn new(
        node_index: usize,
        node_kind: UiNodeKind,
        form_title: &'a str,
        field: FormStateField<'a>,
    ) -> Self {
        Self {
            node_index,
            node_kind,
            form_title,
            field,
        }
    }

    #[must_use]
    pub const fn node_index(&self) -> usize {
        self.node_index
    }

    #[must_use]
    pub const fn node_kind(&self) -> UiNodeKind {
        self.node_kind
    }

    #[must_use]
    pub const fn form_title(&self) -> &'a str {
        self.form_title
    }

    #[must_use]
    pub const fn field(&self) -> FormStateField<'a> {
        self.field
    }

    #[must_use]
    pub const fn key(&self) -> &'a str {
        self.field.key()
    }

    #[must_use]
    pub const fn label(&self) -> &'a str {
        self.field.label()
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        self.field.state_type()
    }

    #[must_use]
    pub const fn required(&self) -> bool {
        self.field.required()
    }
}

/// Action metadata flattened across a semantic UI specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiActionBinding<'a> {
    node_index: usize,
    node_kind: UiNodeKind,
    form_title: &'a str,
    action: FormActionBinding<'a>,
}

impl<'a> UiActionBinding<'a> {
    #[must_use]
    pub const fn new(
        node_index: usize,
        node_kind: UiNodeKind,
        form_title: &'a str,
        action: FormActionBinding<'a>,
    ) -> Self {
        Self {
            node_index,
            node_kind,
            form_title,
            action,
        }
    }

    #[must_use]
    pub const fn node_index(&self) -> usize {
        self.node_index
    }

    #[must_use]
    pub const fn node_kind(&self) -> UiNodeKind {
        self.node_kind
    }

    #[must_use]
    pub const fn form_title(&self) -> &'a str {
        self.form_title
    }

    #[must_use]
    pub const fn action(&self) -> FormActionBinding<'a> {
        self.action
    }

    #[must_use]
    pub const fn key(&self) -> &'a str {
        self.action.key()
    }

    #[must_use]
    pub const fn label(&self) -> &'a str {
        self.action.label()
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.action.role()
    }

    #[must_use]
    pub const fn command_hint(&self) -> Option<CommandId> {
        self.action.command_hint()
    }

    #[must_use]
    pub const fn width_hint(&self) -> Option<u16> {
        self.action.width_hint()
    }
}

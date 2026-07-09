use super::*;

/// A semantic declarative UI specification.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UiSpec {
    pub(super) nodes: Vec<UiNodeSpec>,
}

impl UiSpec {
    #[must_use]
    pub const fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.nodes.push(node);
        self
    }

    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.nodes.extend(nodes);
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
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in &self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn schema(&self) -> UiSpecSchema<'_> {
        UiSpecSchema::from_spec(self)
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'_>> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'_>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'_>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.validate_at(index)?;
        }
        Ok(())
    }

    pub fn expand_components(
        &self,
        registry: &UiComponentRegistry,
    ) -> Result<Self, UiComponentRegistryError> {
        registry.expand_ui(self)
    }

    pub fn build(self) -> Result<Vec<WidgetNode>, UiSpecError> {
        let mut widgets = Vec::new();
        let mut next_text_y = 0i32;
        for (index, node) in self.nodes.into_iter().enumerate() {
            match node {
                UiNodeSpec::Text(text) => {
                    let width = DEFAULT_WINDOW_BOUNDS.size.width;
                    let height = text.preferred_height(width);
                    widgets.push(text.build_with_bounds(
                        default_text_id(index),
                        Rect::new(0, next_text_y, width, height),
                    ));
                    next_text_y += i32::from(height);
                }
                UiNodeSpec::Layout(layout) => {
                    let (children, used_height) = layout
                        .build_as_children(
                            DEFAULT_WINDOW_BOUNDS,
                            next_text_y,
                            default_layout_id(index),
                        )
                        .map_err(|source| UiSpecError::InvalidLayout {
                            index,
                            source: Box::new(source),
                        })?;
                    widgets.extend(children);
                    next_text_y += i32::from(used_height);
                }
                other => widgets.push(other.build_at(index)?),
            }
        }
        Ok(widgets)
    }

    pub fn build_tracked(self) -> Result<UiBuildResult, UiSpecError> {
        let tracked = self.with_tracked_action_commands()?;
        let mut mounted_ui = MountedUi::new();
        tracked.collect_mounted_bindings(&mut mounted_ui)?;
        let widgets = tracked.build()?;
        Ok(UiBuildResult::new(widgets, mounted_ui))
    }

    pub fn build_into_root(self, root: &mut Root) -> Result<(), UiSpecError> {
        for node in self.build()? {
            root.push_child(node);
        }
        Ok(())
    }

    pub fn build_tracked_into_root(self, root: &mut Root) -> Result<MountedUi, UiSpecError> {
        let result = self.build_tracked()?;
        let (widgets, mounted_ui) = result.into_parts();
        for node in widgets {
            root.push_child(node);
        }
        Ok(mounted_ui)
    }

    fn with_tracked_action_commands(mut self) -> Result<Self, UiSpecError> {
        self.nodes = self
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| node.with_tracked_action_commands_at(index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    fn collect_mounted_bindings(&self, mounted: &mut MountedUi) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.collect_mounted_bindings_at(mounted, format!("node[{index}]"), index)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        &self.nodes
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// One semantic node in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiNodeSpec {
    /// Default caller-content slot in a component template.
    ///
    /// Component expansion replaces this node before retained widget lowering.
    ChildrenSlot,
    Component(UiComponentInstanceSpec),
    Form(FormSpec),
    Layout(UiLayoutSpec),
    Section(UiSectionSpec),
    Tabs(UiTabsSpec),
    Text(UiTextSpec),
    Window(UiWindowSpec),
}

impl UiNodeSpec {
    #[must_use]
    pub const fn children_slot() -> Self {
        Self::ChildrenSlot
    }

    #[must_use]
    pub const fn component(component: UiComponentInstanceSpec) -> Self {
        Self::Component(component)
    }

    #[must_use]
    pub const fn form(form: FormSpec) -> Self {
        Self::Form(form)
    }

    #[must_use]
    pub const fn layout(layout: UiLayoutSpec) -> Self {
        Self::Layout(layout)
    }

    #[must_use]
    pub const fn section(section: UiSectionSpec) -> Self {
        Self::Section(section)
    }

    #[must_use]
    pub const fn tabs(tabs: UiTabsSpec) -> Self {
        Self::Tabs(tabs)
    }

    #[must_use]
    pub const fn text(text: UiTextSpec) -> Self {
        Self::Text(text)
    }

    #[must_use]
    pub const fn window(window: UiWindowSpec) -> Self {
        Self::Window(window)
    }

    #[must_use]
    pub const fn kind(&self) -> UiNodeKind {
        match self {
            Self::ChildrenSlot => UiNodeKind::ChildrenSlot,
            Self::Component(_) => UiNodeKind::Component,
            Self::Form(_) => UiNodeKind::Form,
            Self::Layout(_) => UiNodeKind::Layout,
            Self::Section(_) => UiNodeKind::Section,
            Self::Tabs(_) => UiNodeKind::Tabs,
            Self::Text(_) => UiNodeKind::Text,
            Self::Window(_) => UiNodeKind::Window,
        }
    }

    #[must_use]
    pub const fn component_spec(&self) -> Option<&UiComponentInstanceSpec> {
        match self {
            Self::Component(component) => Some(component),
            Self::ChildrenSlot
            | Self::Form(_)
            | Self::Layout(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn form_spec(&self) -> Option<&FormSpec> {
        match self {
            Self::Form(form) => Some(form),
            Self::ChildrenSlot
            | Self::Component(_)
            | Self::Layout(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn layout_spec(&self) -> Option<&UiLayoutSpec> {
        match self {
            Self::Layout(layout) => Some(layout),
            Self::ChildrenSlot
            | Self::Component(_)
            | Self::Form(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn section_spec(&self) -> Option<&UiSectionSpec> {
        match self {
            Self::Section(section) => Some(section),
            Self::ChildrenSlot
            | Self::Component(_)
            | Self::Form(_)
            | Self::Layout(_)
            | Self::Tabs(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn tabs_spec(&self) -> Option<&UiTabsSpec> {
        match self {
            Self::Tabs(tabs) => Some(tabs),
            Self::ChildrenSlot
            | Self::Component(_)
            | Self::Form(_)
            | Self::Layout(_)
            | Self::Section(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn text_spec(&self) -> Option<&UiTextSpec> {
        match self {
            Self::Text(text) => Some(text),
            Self::ChildrenSlot
            | Self::Component(_)
            | Self::Form(_)
            | Self::Layout(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn window_spec(&self) -> Option<&UiWindowSpec> {
        match self {
            Self::Window(window) => Some(window),
            Self::ChildrenSlot
            | Self::Component(_)
            | Self::Form(_)
            | Self::Layout(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Text(_) => None,
        }
    }

    #[must_use]
    pub fn bind(self, state: &FormState) -> Self {
        match self {
            Self::ChildrenSlot => Self::ChildrenSlot,
            Self::Component(component) => Self::Component(component.bind_nodes(state)),
            Self::Form(form) => Self::Form(form.bind(state)),
            Self::Layout(layout) => Self::Layout(layout.bind(state)),
            Self::Section(section) => Self::Section(section.bind(state)),
            Self::Tabs(tabs) => Self::Tabs(tabs.bind(state)),
            Self::Text(text) => Self::Text(text),
            Self::Window(window) => Self::Window(window.bind(state)),
        }
    }

    pub fn bind_checked(self, state: &FormState) -> Result<Self, FormDataError> {
        match self {
            Self::ChildrenSlot => Ok(Self::ChildrenSlot),
            Self::Component(component) => Ok(Self::Component(component.bind_nodes_checked(state)?)),
            Self::Form(form) => Ok(Self::Form(form.bind_checked(state)?)),
            Self::Layout(layout) => Ok(Self::Layout(layout.bind_checked(state)?)),
            Self::Section(section) => Ok(Self::Section(section.bind_checked(state)?)),
            Self::Tabs(tabs) => Ok(Self::Tabs(tabs.bind_checked(state)?)),
            Self::Text(text) => Ok(Self::Text(text)),
            Self::Window(window) => Ok(Self::Window(window.bind_checked(state)?)),
        }
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        match self {
            Self::ChildrenSlot => Ok(()),
            Self::Component(component) => component.validate_node_state(state),
            Self::Form(form) => form.validate_state(state),
            Self::Layout(layout) => layout.validate_state(state),
            Self::Section(section) => section.validate_state(state),
            Self::Tabs(tabs) => tabs.validate_state(state),
            Self::Text(_) => Ok(()),
            Self::Window(window) => window.validate_state(state),
        }
    }

    pub(super) fn validate_at(&self, index: usize) -> Result<(), UiSpecError> {
        match self {
            Self::ChildrenSlot => Err(UiSpecError::UnresolvedChildrenSlot { index }),
            Self::Component(component) => component
                .validate()
                .map_err(|source| UiSpecError::InvalidComponent { index, source }),
            Self::Form(form) => form
                .validate()
                .map_err(|source| UiSpecError::InvalidForm { index, source }),
            Self::Layout(layout) => {
                layout
                    .validate()
                    .map_err(|source| UiSpecError::InvalidLayout {
                        index,
                        source: Box::new(source),
                    })
            }
            Self::Section(section) => {
                section
                    .validate()
                    .map_err(|source| UiSpecError::InvalidSection {
                        index,
                        source: Box::new(source),
                    })
            }
            Self::Tabs(tabs) => tabs.validate().map_err(|source| UiSpecError::InvalidTabs {
                index,
                source: Box::new(source),
            }),
            Self::Text(_) => Ok(()),
            Self::Window(window) => {
                window
                    .validate()
                    .map_err(|source| UiSpecError::InvalidWindow {
                        index,
                        source: Box::new(source),
                    })
            }
        }
    }

    pub fn build(self) -> Result<WidgetNode, UiSpecError> {
        match self {
            Self::ChildrenSlot => Err(UiSpecError::UnresolvedChildrenSlot { index: 0 }),
            Self::Component(component) => Err(UiSpecError::UnresolvedComponent {
                index: 0,
                name: component.name().to_string(),
            }),
            Self::Form(form) => form
                .build()
                .map(WidgetNode::from)
                .map_err(|source| UiSpecError::InvalidForm { index: 0, source }),
            Self::Layout(layout) => layout.build_as_window(DEFAULT_LAYOUT_ID),
            Self::Section(section) => section.build_as_window(DEFAULT_SECTION_ID),
            Self::Tabs(tabs) => tabs.build_with_bounds(DEFAULT_TABS_ID, DEFAULT_WINDOW_BOUNDS),
            Self::Text(text) => {
                let width = DEFAULT_WINDOW_BOUNDS.size.width;
                let height = text.preferred_height(width);
                Ok(text.build_with_bounds(DEFAULT_TEXT_ID, Rect::new(0, 0, width, height)))
            }
            Self::Window(window) => window.build(),
        }
    }

    fn build_at(self, index: usize) -> Result<WidgetNode, UiSpecError> {
        match self {
            Self::ChildrenSlot => Err(UiSpecError::UnresolvedChildrenSlot { index }),
            Self::Component(component) => Err(UiSpecError::UnresolvedComponent {
                index,
                name: component.name().to_string(),
            }),
            Self::Form(form) => form
                .build()
                .map(WidgetNode::from)
                .map_err(|source| UiSpecError::InvalidForm { index, source }),
            Self::Layout(layout) => {
                layout
                    .build_as_window(default_layout_id(index))
                    .map_err(|source| UiSpecError::InvalidLayout {
                        index,
                        source: Box::new(source),
                    })
            }
            Self::Section(section) => {
                section
                    .build_as_window(default_section_id(index))
                    .map_err(|source| UiSpecError::InvalidSection {
                        index,
                        source: Box::new(source),
                    })
            }
            Self::Tabs(tabs) => tabs
                .build_with_bounds(default_tabs_id(index), DEFAULT_WINDOW_BOUNDS)
                .map_err(|source| UiSpecError::InvalidTabs {
                    index,
                    source: Box::new(source),
                }),
            Self::Text(text) => {
                let width = DEFAULT_WINDOW_BOUNDS.size.width;
                let height = text.preferred_height(width);
                Ok(text.build_with_bounds(
                    default_text_id(index),
                    Rect::new(0, index as i32, width, height),
                ))
            }
            Self::Window(window) => window.build().map_err(|source| UiSpecError::InvalidWindow {
                index,
                source: Box::new(source),
            }),
        }
    }

    fn with_tracked_action_commands_at(self, index: usize) -> Result<Self, UiSpecError> {
        match self {
            Self::ChildrenSlot => Err(UiSpecError::UnresolvedChildrenSlot { index }),
            Self::Component(component) => Ok(Self::Component(component)),
            Self::Form(form) => Ok(Self::Form(
                form.with_action_command_policy(ActionCommandPolicy::TrackedModeless),
            )),
            Self::Layout(layout) => layout
                .with_tracked_action_commands()
                .map(Self::Layout)
                .map_err(|source| UiSpecError::InvalidLayout {
                    index,
                    source: Box::new(source),
                }),
            Self::Section(section) => section
                .with_tracked_action_commands()
                .map(Self::Section)
                .map_err(|source| UiSpecError::InvalidSection {
                    index,
                    source: Box::new(source),
                }),
            Self::Tabs(tabs) => {
                tabs.with_tracked_action_commands()
                    .map(Self::Tabs)
                    .map_err(|source| UiSpecError::InvalidTabs {
                        index,
                        source: Box::new(source),
                    })
            }
            Self::Text(text) => Ok(Self::Text(text)),
            Self::Window(window) => window
                .with_tracked_action_commands()
                .map(Self::Window)
                .map_err(|source| UiSpecError::InvalidWindow {
                    index,
                    source: Box::new(source),
                }),
        }
    }

    fn collect_mounted_bindings_at(
        &self,
        mounted: &mut MountedUi,
        context: String,
        index: usize,
    ) -> Result<(), UiSpecError> {
        match self {
            Self::ChildrenSlot => Err(UiSpecError::UnresolvedChildrenSlot { index }),
            Self::Component(component) => Err(UiSpecError::UnresolvedComponent {
                index,
                name: component.name().to_string(),
            }),
            Self::Form(form) => collect_form_spec_bindings(
                form,
                mounted,
                Some(format!("{context}.form({})", form.title())),
                ActionCommandPolicy::TrackedModeless,
            )
            .map_err(|source| UiSpecError::InvalidRuntimeBindings { source }),
            Self::Layout(layout) => layout.collect_mounted_bindings(mounted, context),
            Self::Section(section) => section.collect_mounted_bindings(mounted, context),
            Self::Tabs(tabs) => tabs.collect_mounted_bindings(mounted, context),
            Self::Text(_) => Ok(()),
            Self::Window(window) => window.collect_mounted_bindings(mounted, context),
        }
    }
}

impl From<FormSpec> for UiNodeSpec {
    fn from(value: FormSpec) -> Self {
        Self::Form(value)
    }
}

impl From<UiComponentInstanceSpec> for UiNodeSpec {
    fn from(value: UiComponentInstanceSpec) -> Self {
        Self::Component(value)
    }
}

impl From<UiLayoutSpec> for UiNodeSpec {
    fn from(value: UiLayoutSpec) -> Self {
        Self::Layout(value)
    }
}

impl From<UiSectionSpec> for UiNodeSpec {
    fn from(value: UiSectionSpec) -> Self {
        Self::Section(value)
    }
}

impl From<UiTabsSpec> for UiNodeSpec {
    fn from(value: UiTabsSpec) -> Self {
        Self::Tabs(value)
    }
}

impl From<UiTextSpec> for UiNodeSpec {
    fn from(value: UiTextSpec) -> Self {
        Self::Text(value)
    }
}

impl From<UiWindowSpec> for UiNodeSpec {
    fn from(value: UiWindowSpec) -> Self {
        Self::Window(value)
    }
}

/// Semantic node kinds supported by [`UiSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiNodeKind {
    ChildrenSlot,
    Component,
    Form,
    Layout,
    Section,
    Tabs,
    Text,
    Window,
}

/// Direction of a semantic layout container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLayoutDirection {
    Column,
    Row,
}

/// Cross-axis alignment inside a semantic layout container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLayoutAlignment {
    Start,
    Center,
    End,
    Stretch,
}

/// Cell padding around semantic layout content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UiPadding {
    top: u16,
    right: u16,
    bottom: u16,
    left: u16,
}

impl UiPadding {
    pub const ZERO: Self = Self::new(0, 0, 0, 0);

    #[must_use]
    pub const fn new(top: u16, right: u16, bottom: u16, left: u16) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    #[must_use]
    pub const fn all(value: u16) -> Self {
        Self::new(value, value, value, value)
    }

    #[must_use]
    pub const fn symmetric(vertical: u16, horizontal: u16) -> Self {
        Self::new(vertical, horizontal, vertical, horizontal)
    }

    #[must_use]
    pub const fn top(&self) -> u16 {
        self.top
    }

    #[must_use]
    pub const fn right(&self) -> u16 {
        self.right
    }

    #[must_use]
    pub const fn bottom(&self) -> u16 {
        self.bottom
    }

    #[must_use]
    pub const fn left(&self) -> u16 {
        self.left
    }

    #[must_use]
    pub const fn horizontal(&self) -> u16 {
        self.left.saturating_add(self.right)
    }

    #[must_use]
    pub const fn vertical(&self) -> u16 {
        self.top.saturating_add(self.bottom)
    }
}

/// Semantic row or column container for existing declarative controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiLayoutSpec {
    pub(super) direction: UiLayoutDirection,
    pub(super) id: Option<WidgetId>,
    pub(super) gap: u16,
    pub(super) padding: UiPadding,
    pub(super) alignment: UiLayoutAlignment,
    pub(super) nodes: Vec<UiNodeSpec>,
}

impl UiLayoutSpec {
    #[must_use]
    pub const fn new(direction: UiLayoutDirection) -> Self {
        Self {
            direction,
            id: None,
            gap: 0,
            padding: UiPadding::ZERO,
            alignment: UiLayoutAlignment::Stretch,
            nodes: Vec::new(),
        }
    }

    #[must_use]
    pub const fn direction(mut self, direction: UiLayoutDirection) -> Self {
        self.direction = direction;
        self
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    #[must_use]
    pub const fn padding(mut self, padding: UiPadding) -> Self {
        self.padding = padding;
        self
    }

    #[must_use]
    pub const fn padding_all(self, value: u16) -> Self {
        self.padding(UiPadding::all(value))
    }

    #[must_use]
    pub const fn padding_symmetric(self, vertical: u16, horizontal: u16) -> Self {
        self.padding(UiPadding::symmetric(vertical, horizontal))
    }

    #[must_use]
    pub const fn align(mut self, alignment: UiLayoutAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.nodes.push(node);
        self
    }

    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.nodes.extend(nodes);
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
    pub const fn direction_hint(&self) -> UiLayoutDirection {
        self.direction
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id
    }

    #[must_use]
    pub const fn gap_hint(&self) -> u16 {
        self.gap
    }

    #[must_use]
    pub const fn padding_hint(&self) -> UiPadding {
        self.padding
    }

    #[must_use]
    pub const fn alignment_hint(&self) -> UiLayoutAlignment {
        self.alignment
    }

    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        &self.nodes
    }

    #[must_use]
    pub fn schema(&self) -> UiLayoutSpecSchema<'_> {
        UiLayoutSpecSchema::from_spec(self)
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'_>> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'_>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'_>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in &self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.validate_at(index)?;
        }
        Ok(())
    }

    pub(super) fn preferred_height(&self, width: u16) -> u16 {
        let inner_width = width.saturating_sub(self.padding.horizontal()).max(1);
        let content_height = match self.direction {
            UiLayoutDirection::Column => {
                preferred_semantic_nodes_height_with_gap(&self.nodes, inner_width, self.gap)
            }
            UiLayoutDirection::Row => {
                let count = self.nodes.len().max(1) as u16;
                let total_gap = self.gap.saturating_mul(count.saturating_sub(1));
                let slot_width = inner_width.saturating_sub(total_gap).max(1) / count;
                self.nodes
                    .iter()
                    .map(|node| preferred_semantic_node_height(node, slot_width.max(1)))
                    .max()
                    .unwrap_or(1)
            }
        };
        content_height
            .saturating_add(self.padding.vertical())
            .max(1)
    }

    fn build_as_window(self, default_id: WidgetId) -> Result<WidgetNode, UiSpecError> {
        self.validate()?;
        let base_id = self.id.unwrap_or(default_id);
        let bounds = DEFAULT_WINDOW_BOUNDS;
        let mut window = Window::new(base_id, "Layout", bounds);
        self.build_into_window_at(
            &mut window,
            bounds,
            SemanticLayoutArea::new(0, bounds.size.width),
            2,
            base_id,
        )?;
        Ok(window.into())
    }

    pub(super) fn build_as_children(
        self,
        bounds: Rect,
        start_y: i32,
        default_id: WidgetId,
    ) -> Result<(Vec<WidgetNode>, u16), UiSpecError> {
        self.validate()?;
        let mut children = Vec::new();
        let base_id = self.id.unwrap_or(default_id);
        let used_height = self.build_into_children_at(
            &mut children,
            bounds,
            SemanticLayoutArea::new(0, bounds.size.width),
            start_y,
            base_id,
        )?;
        Ok((children, used_height))
    }

    pub(super) fn build_into_window_at(
        self,
        window: &mut Window,
        bounds: Rect,
        area: SemanticLayoutArea,
        start_y: i32,
        default_id: WidgetId,
    ) -> Result<u16, UiSpecError> {
        self.build_with_target(bounds, area, start_y, default_id, |node, slot, y, id| {
            build_semantic_nodes_into_window_at(vec![node], window, bounds, slot, y, id, 0)
        })
    }

    pub(super) fn build_into_children_at(
        self,
        children: &mut Vec<WidgetNode>,
        bounds: Rect,
        area: SemanticLayoutArea,
        start_y: i32,
        default_id: WidgetId,
    ) -> Result<u16, UiSpecError> {
        self.build_with_target(bounds, area, start_y, default_id, |node, slot, y, id| {
            build_semantic_nodes_into_children_at(vec![node], children, bounds, slot, y, id, 0)
        })
    }

    fn build_with_target<F>(
        self,
        bounds: Rect,
        area: SemanticLayoutArea,
        start_y: i32,
        default_id: WidgetId,
        mut build_node: F,
    ) -> Result<u16, UiSpecError>
    where
        F: FnMut(UiNodeSpec, SemanticLayoutArea, i32, WidgetId) -> Result<i32, UiSpecError>,
    {
        let base_id = self.id.unwrap_or(default_id);
        let padded = area.padded(self.padding);
        let content_y = start_y + i32::from(self.padding.top());
        let used = match self.direction {
            UiLayoutDirection::Column => {
                let mut next_y = content_y;
                for (index, node) in self.nodes.into_iter().enumerate() {
                    if index > 0 {
                        next_y += i32::from(self.gap);
                    }
                    let width = match self.alignment {
                        UiLayoutAlignment::Stretch => padded.width,
                        _ => preferred_semantic_node_width(&node, padded.width),
                    };
                    let slot = padded.aligned(width, self.alignment);
                    let next = build_node(node, slot, next_y, child_layout_id(base_id, index))?;
                    next_y = next;
                }
                height_between(start_y, next_y) + self.padding.bottom()
            }
            UiLayoutDirection::Row => {
                let count = self.nodes.len();
                if count == 0 {
                    self.padding.vertical().max(1)
                } else {
                    let total_gap = self.gap.saturating_mul(count.saturating_sub(1) as u16);
                    let available = padded.width.saturating_sub(total_gap).max(1);
                    let base_width = available / count as u16;
                    let mut remainder = available % count as u16;
                    let mut x = padded.x;
                    let mut max_bottom = content_y;
                    for (index, node) in self.nodes.into_iter().enumerate() {
                        let extra = u16::from(remainder > 0);
                        remainder = remainder.saturating_sub(extra);
                        let slot_width = base_width.saturating_add(extra).max(1);
                        let slot = SemanticLayoutArea::new(x, slot_width);
                        let next =
                            build_node(node, slot, content_y, child_layout_id(base_id, index))?;
                        max_bottom = max_bottom.max(next);
                        x += i32::from(slot_width.saturating_add(self.gap));
                    }
                    height_between(start_y, max_bottom) + self.padding.bottom()
                }
            }
        };
        let _ = bounds;
        Ok(used)
    }

    fn with_tracked_action_commands(mut self) -> Result<Self, UiSpecError> {
        self.nodes = self
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| node.with_tracked_action_commands_at(index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    fn collect_mounted_bindings(
        &self,
        mounted: &mut MountedUi,
        context: String,
    ) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.collect_mounted_bindings_at(mounted, format!("{context}.layout[{index}]"), index)?;
        }
        Ok(())
    }
}

impl Default for UiLayoutSpec {
    fn default() -> Self {
        Self::new(UiLayoutDirection::Column)
    }
}

/// A passive semantic text node in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTextSpec {
    text: String,
    id: Option<WidgetId>,
}

impl UiTextSpec {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            id: None,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id
    }

    pub(super) fn preferred_height(&self, width: u16) -> u16 {
        wrapped_ui_text_line_count(&self.text, width as usize) as u16
    }

    pub(super) fn build_with_bounds(self, default_id: WidgetId, bounds: Rect) -> WidgetNode {
        StaticText::new(self.id.unwrap_or(default_id), bounds, self.text).into()
    }
}

/// A semantic section container in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSectionSpec {
    pub(super) title: String,
    pub(super) id: Option<WidgetId>,
    pub(super) nodes: Vec<UiNodeSpec>,
}

impl UiSectionSpec {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            id: None,
            nodes: Vec::new(),
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.nodes.push(node);
        self
    }

    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.nodes.extend(nodes);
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
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id
    }

    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        &self.nodes
    }

    #[must_use]
    pub fn schema(&self) -> UiSectionSpecSchema<'_> {
        UiSectionSpecSchema::from_spec(self)
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'_>> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'_>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'_>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in &self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.validate_at(index)?;
        }
        Ok(())
    }

    fn build_as_window(self, default_id: WidgetId) -> Result<WidgetNode, UiSpecError> {
        self.validate()?;
        let base_id = self.id.unwrap_or(default_id);
        let bounds = DEFAULT_WINDOW_BOUNDS;
        let mut window = Window::new(base_id, self.title, bounds);
        build_semantic_nodes_into_window(self.nodes, &mut window, bounds, 2, base_id)?;
        Ok(window.into())
    }

    pub(super) fn build_into_window_at(
        self,
        window: &mut Window,
        bounds: Rect,
        area: SemanticLayoutArea,
        start_y: i32,
        default_id: WidgetId,
    ) -> Result<u16, UiSpecError> {
        self.validate()?;
        let base_id = self.id.unwrap_or(default_id);
        let width = area.width.saturating_sub(4).max(1);
        let title = UiTextSpec::new(self.title);
        let height = title.preferred_height(width);
        window.push_child(
            title.build_with_bounds(base_id, Rect::new(area.x + 2, start_y, width, height)),
        );
        let content_y = start_y + i32::from(height) + 1;
        let next_y = build_semantic_nodes_into_window_at(
            self.nodes, window, bounds, area, content_y, base_id, 1,
        )?;
        Ok(height_between(start_y, next_y))
    }

    fn with_tracked_action_commands(mut self) -> Result<Self, UiSpecError> {
        self.nodes = self
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| node.with_tracked_action_commands_at(index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    fn collect_mounted_bindings(
        &self,
        mounted: &mut MountedUi,
        context: String,
    ) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.collect_mounted_bindings_at(
                mounted,
                format!("{context}.section({})[{index}]", self.title),
                index,
            )?;
        }
        Ok(())
    }
}

/// A semantic tabbed container in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTabsSpec {
    pub(super) id: Option<WidgetId>,
    pub(super) bounds: Option<Rect>,
    pub(super) help_ctx: HelpContext,
    pub(super) render_mode: TabRenderMode,
    pub(super) pages: Vec<UiTabPageSpec>,
}

impl UiTabsSpec {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            id: None,
            bounds: None,
            help_ctx: HC_NO_CONTEXT,
            render_mode: TabRenderMode::Wide,
            pages: Vec::new(),
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    #[must_use]
    pub const fn help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn with_help_context(self, help_context: HelpContext) -> Self {
        self.help_ctx(help_context)
    }

    #[must_use]
    pub const fn render_mode(mut self, render_mode: TabRenderMode) -> Self {
        self.render_mode = render_mode;
        self
    }

    #[must_use]
    pub fn page(mut self, page: UiTabPageSpec) -> Self {
        self.pages.push(page);
        self
    }

    #[must_use]
    pub fn pages(mut self, pages: impl IntoIterator<Item = UiTabPageSpec>) -> Self {
        self.pages.extend(pages);
        self
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id
    }

    #[must_use]
    pub const fn bounds_hint(&self) -> Option<Rect> {
        self.bounds
    }

    #[must_use]
    pub const fn help_context(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn render_mode_hint(&self) -> TabRenderMode {
        self.render_mode
    }

    #[must_use]
    pub fn page_specs(&self) -> &[UiTabPageSpec] {
        &self.pages
    }

    #[must_use]
    pub fn schema(&self) -> UiTabsSpecSchema<'_> {
        UiTabsSpecSchema::from_spec(self)
    }

    pub fn page_schema(&self) -> impl Iterator<Item = UiTabPageSpecSchema<'_>> {
        self.pages
            .iter()
            .enumerate()
            .map(|(index, page)| UiTabPageSpecSchema::new(index, page))
    }

    pub fn state_schema(&self) -> std::vec::IntoIter<UiStateField<'_>> {
        self.page_schema()
            .flat_map(|page| page.state_schema().collect::<Vec<_>>())
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub fn action_schema(&self) -> std::vec::IntoIter<UiActionBinding<'_>> {
        self.page_schema()
            .flat_map(|page| page.action_schema().collect::<Vec<_>>())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.pages = self
            .pages
            .into_iter()
            .map(|page| page.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.pages = self
            .pages
            .into_iter()
            .map(|page| page.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for page in &self.pages {
            page.validate_state(state)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        for (page_index, page) in self.pages.iter().enumerate() {
            page.validate()
                .map_err(|source| UiSpecError::InvalidTabPage {
                    index: page_index,
                    source: Box::new(source),
                })?;
        }
        Ok(())
    }

    pub(super) fn preferred_height(&self, width: u16) -> u16 {
        self.bounds.map_or_else(
            || {
                let body_width = width.saturating_sub(2).max(1);
                let body_height = self
                    .pages
                    .iter()
                    .map(|page| page.preferred_body_height(body_width))
                    .max()
                    .unwrap_or(1);
                TAB_HEADER_HEIGHT
                    .saturating_add(1)
                    .saturating_add(body_height)
                    .max(6)
            },
            |bounds| bounds.size.height,
        )
    }

    pub(super) fn build_with_bounds(
        self,
        default_id: WidgetId,
        default_bounds: Rect,
    ) -> Result<WidgetNode, UiSpecError> {
        self.validate()?;
        let id = self.id.unwrap_or(default_id);
        let bounds = self.bounds.unwrap_or(default_bounds);
        let body_bounds = Rect::new(
            0,
            0,
            bounds.size.width.saturating_sub(2).max(1),
            bounds
                .size
                .height
                .saturating_sub(TAB_HEADER_HEIGHT + 1)
                .max(1),
        );
        let mut pages = Vec::with_capacity(self.pages.len());
        for (index, page) in self.pages.into_iter().enumerate() {
            pages.push(page.build(body_bounds, child_page_id(id, index))?);
        }
        Ok(Tab::new(id, bounds, pages)
            .with_help_ctx(self.help_ctx)
            .with_render_mode(self.render_mode)
            .into())
    }

    fn with_tracked_action_commands(mut self) -> Result<Self, UiSpecError> {
        self.pages = self
            .pages
            .into_iter()
            .enumerate()
            .map(|(index, page)| {
                page.with_tracked_action_commands()
                    .map_err(|source| UiSpecError::InvalidTabPage {
                        index,
                        source: Box::new(source),
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    fn collect_mounted_bindings(
        &self,
        mounted: &mut MountedUi,
        context: String,
    ) -> Result<(), UiSpecError> {
        for (index, page) in self.pages.iter().enumerate() {
            page.collect_mounted_bindings(mounted, format!("{context}.tab[{index}]"))?;
        }
        Ok(())
    }
}

impl Default for UiTabsSpec {
    fn default() -> Self {
        Self::new()
    }
}

/// One semantic page in a [`UiTabsSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTabPageSpec {
    pub(super) title: String,
    pub(super) disabled: bool,
    pub(super) shortcut: Option<char>,
    pub(super) default_focus: Option<WidgetId>,
    pub(super) nodes: Vec<UiNodeSpec>,
}

impl UiTabPageSpec {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            disabled: false,
            shortcut: None,
            default_focus: None,
            nodes: Vec::new(),
        }
    }

    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub const fn shortcut(mut self, shortcut: char) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    #[must_use]
    pub const fn default_focus(mut self, default_focus: WidgetId) -> Self {
        self.default_focus = Some(default_focus);
        self
    }

    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.nodes.push(node);
        self
    }

    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.nodes.extend(nodes);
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
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn disabled_hint(&self) -> bool {
        self.disabled
    }

    #[must_use]
    pub const fn shortcut_hint(&self) -> Option<char> {
        self.shortcut
    }

    #[must_use]
    pub const fn default_focus_hint(&self) -> Option<WidgetId> {
        self.default_focus
    }

    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        &self.nodes
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'_>> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'_>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'_>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in &self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.validate_at(index)?;
        }
        Ok(())
    }

    fn preferred_body_height(&self, width: u16) -> u16 {
        preferred_semantic_nodes_height(&self.nodes, width)
    }

    fn build(self, bounds: Rect, base_id: WidgetId) -> Result<TabPage, UiSpecError> {
        self.validate()?;
        let mut children = Vec::new();
        build_semantic_nodes_into_children(self.nodes, &mut children, bounds, 0, base_id)?;
        let mut page = TabPage::new(self.title).with_disabled(self.disabled);
        if let Some(shortcut) = self.shortcut {
            page = page.with_shortcut(shortcut);
        }
        if let Some(default_focus) = self.default_focus {
            page = page.with_default_focus(default_focus);
        }
        for child in children {
            page.push_child(child);
        }
        Ok(page)
    }

    fn with_tracked_action_commands(mut self) -> Result<Self, UiSpecError> {
        self.nodes = self
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| node.with_tracked_action_commands_at(index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    fn collect_mounted_bindings(
        &self,
        mounted: &mut MountedUi,
        context: String,
    ) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.collect_mounted_bindings_at(
                mounted,
                format!("{context}.page({})[{index}]", self.title),
                index,
            )?;
        }
        Ok(())
    }
}

/// A semantic window node in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiWindowSpec {
    pub(super) title: String,
    pub(super) id: Option<WidgetId>,
    pub(super) bounds: Option<Rect>,
    pub(super) help_ctx: HelpContext,
    pub(super) nodes: Vec<UiNodeSpec>,
}

impl UiWindowSpec {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            id: None,
            bounds: None,
            help_ctx: HC_NO_CONTEXT,
            nodes: Vec::new(),
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    #[must_use]
    pub const fn help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn with_help_context(self, help_context: HelpContext) -> Self {
        self.help_ctx(help_context)
    }

    #[must_use]
    pub fn node(mut self, node: UiNodeSpec) -> Self {
        self.nodes.push(node);
        self
    }

    #[must_use]
    pub fn nodes(mut self, nodes: impl IntoIterator<Item = UiNodeSpec>) -> Self {
        self.nodes.extend(nodes);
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
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id
    }

    #[must_use]
    pub const fn bounds_hint(&self) -> Option<Rect> {
        self.bounds
    }

    #[must_use]
    pub const fn help_context(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub fn node_specs(&self) -> &[UiNodeSpec] {
        &self.nodes
    }

    #[must_use]
    pub fn schema(&self) -> UiWindowSpecSchema<'_> {
        UiWindowSpecSchema::from_spec(self)
    }

    pub fn node_schema(&self) -> impl Iterator<Item = UiNodeSchema<'_>> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| UiNodeSchema::new(index, node))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = UiStateField<'_>> {
        self.node_schema().flat_map(|node| node.state_schema())
    }

    pub fn action_schema(&self) -> impl Iterator<Item = UiActionBinding<'_>> {
        self.node_schema().flat_map(|node| node.action_schema())
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.nodes = self
            .nodes
            .into_iter()
            .map(|node| node.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for node in &self.nodes {
            node.validate_state(state)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.validate_at(index)?;
        }
        Ok(())
    }

    pub fn build(self) -> Result<WidgetNode, UiSpecError> {
        self.validate()?;
        let bounds = self.bounds.unwrap_or(DEFAULT_WINDOW_BOUNDS);
        let base_id = self.id.unwrap_or(DEFAULT_WINDOW_ID);
        let mut window = Window::new(base_id, self.title, bounds).with_help_ctx(self.help_ctx);
        build_semantic_nodes_into_window(self.nodes, &mut window, bounds, 2, base_id)?;
        Ok(window.into())
    }

    fn with_tracked_action_commands(mut self) -> Result<Self, UiSpecError> {
        self.nodes = self
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| node.with_tracked_action_commands_at(index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    fn collect_mounted_bindings(
        &self,
        mounted: &mut MountedUi,
        context: String,
    ) -> Result<(), UiSpecError> {
        for (index, node) in self.nodes.iter().enumerate() {
            node.collect_mounted_bindings_at(
                mounted,
                format!("{context}.window({})[{index}]", self.title),
                index,
            )?;
        }
        Ok(())
    }
}

/// Validation error for a component instance node before registry expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiComponentInstanceError {
    EmptyComponentName,
    EmptyBindingScope,
    InvalidBindingScope {
        scope: String,
    },
    EmptyPropertyName {
        index: usize,
    },
    DuplicateProperty {
        name: String,
    },
    InvalidChild {
        index: usize,
        source: Box<UiSpecError>,
    },
}

impl fmt::Display for UiComponentInstanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyComponentName => write!(f, "empty component name"),
            Self::EmptyBindingScope => write!(f, "empty component binding scope"),
            Self::InvalidBindingScope { scope } => {
                write!(f, "invalid component binding scope `{scope}`")
            }
            Self::EmptyPropertyName { index } => {
                write!(f, "empty component property assignment at index {index}")
            }
            Self::DuplicateProperty { name } => {
                write!(f, "duplicate component property assignment `{name}`")
            }
            Self::InvalidChild { index, source } => {
                write!(f, "invalid component child at index {index}: {source}")
            }
        }
    }
}

impl Error for UiComponentInstanceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidChild { source, .. } => Some(source),
            Self::EmptyComponentName
            | Self::EmptyBindingScope
            | Self::InvalidBindingScope { .. }
            | Self::EmptyPropertyName { .. }
            | Self::DuplicateProperty { .. } => None,
        }
    }
}

/// Validation/build error for a semantic declarative UI specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiSpecError {
    UnresolvedChildrenSlot {
        index: usize,
    },
    MultipleChildrenSlots {
        count: usize,
    },
    InvalidComponent {
        index: usize,
        source: UiComponentInstanceError,
    },
    InvalidForm {
        index: usize,
        source: FormSpecError,
    },
    InvalidLayout {
        index: usize,
        source: Box<UiSpecError>,
    },
    InvalidSection {
        index: usize,
        source: Box<UiSpecError>,
    },
    InvalidTabs {
        index: usize,
        source: Box<UiSpecError>,
    },
    InvalidTabPage {
        index: usize,
        source: Box<UiSpecError>,
    },
    InvalidWindow {
        index: usize,
        source: Box<UiSpecError>,
    },
    InvalidRuntimeBindings {
        source: MountedUiError,
    },
    UnresolvedComponent {
        index: usize,
        name: String,
    },
}

impl fmt::Display for UiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnresolvedChildrenSlot { index } => {
                write!(f, "unresolved component child slot at index {index}")
            }
            Self::MultipleChildrenSlots { count } => {
                write!(
                    f,
                    "component template declares {count} child slots; expected at most one"
                )
            }
            Self::InvalidComponent { index, source } => {
                write!(f, "invalid component node at index {index}: {source}")
            }
            Self::InvalidForm { index, source } => {
                write!(f, "invalid form node at index {index}: {source}")
            }
            Self::InvalidLayout { index, source } => {
                write!(f, "invalid layout node at index {index}: {source}")
            }
            Self::InvalidSection { index, source } => {
                write!(f, "invalid section node at index {index}: {source}")
            }
            Self::InvalidTabs { index, source } => {
                write!(f, "invalid tabs node at index {index}: {source}")
            }
            Self::InvalidTabPage { index, source } => {
                write!(f, "invalid tab page at index {index}: {source}")
            }
            Self::InvalidWindow { index, source } => {
                write!(f, "invalid window node at index {index}: {source}")
            }
            Self::InvalidRuntimeBindings { source } => {
                write!(f, "invalid declarative runtime bindings: {source}")
            }
            Self::UnresolvedComponent { index, name } => {
                write!(
                    f,
                    "unresolved component node `{name}` at index {index}; expand with a component registry before building widgets"
                )
            }
        }
    }
}

impl Error for UiSpecError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::UnresolvedChildrenSlot { .. } | Self::MultipleChildrenSlots { .. } => None,
            Self::InvalidComponent { source, .. } => Some(source),
            Self::InvalidForm { source, .. } => Some(source),
            Self::InvalidLayout { source, .. } => Some(source),
            Self::InvalidSection { source, .. } => Some(source),
            Self::InvalidTabs { source, .. } => Some(source),
            Self::InvalidTabPage { source, .. } => Some(source),
            Self::InvalidWindow { source, .. } => Some(source),
            Self::InvalidRuntimeBindings { source } => Some(source),
            Self::UnresolvedComponent { .. } => None,
        }
    }
}

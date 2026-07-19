use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    path::Path,
    sync::Arc,
};

use crate::{
    core::{
        AxisConstraints, AxisSizePolicy, AxisSizeTarget, CommandId, KeyEvent, LayoutAlignment,
        LayoutChildOptions, LayoutInsets, LayoutVisibility,
    },
    widgets::{
        AppStatusText, ArrowGauge, BarGauge, BorderBox, BorderBoxBorder, BrowseButton,
        BrowseInputLine, Button, CheckBoxes, ClockView, ColoredText, CommandCheckBoxes,
        CommandIcon, CommandRadioButtons, Dialog, DropDown, EditWindow, EditableListBox, Editor,
        FileEditor, FilterInput, Gauge, History, InputLine, IntegerInput, Label, ListBox, MenuBar,
        MenuItem, MultiCheckBoxes, ParamText, PercentGauge, ProgressBar, RadioButtons,
        RetainedMutationProbe, Root, ScrollArea, Scroller, SpinnerGauge, StaticText, StatusDef,
        StatusItem, StatusLine, StatusText, Tab, TabPage, TabRenderMode, TreeView, TreeViewNode,
        WidgetId, WidgetNode, Window,
    },
};

use super::{
    ALIGNMENT_TYPE_ID, ActionId, AnalysisOutput, BORDER_STYLE_TYPE_ID, ComponentId,
    ControlRegistry, Diagnostic, ExpressionOperation, MemorySourceResolver, ModelId,
    NormalizedActionCall, NormalizedAssignment, NormalizedBindingKind, NormalizedComponent,
    NormalizedComponentInstance, NormalizedConditional, NormalizedControl, NormalizedDocument,
    NormalizedEventHandler, NormalizedExpression, NormalizedNode, NormalizedProperty, PortableType,
    PropertyDirection, PropertyId, SIZE_TARGET_TYPE_ID, SourceResolver, UiValue, UpdateImpact,
    VISIBILITY_TYPE_ID, analyze, compile,
};

const ACTION_COMMAND_BASE: u32 = 0x9000_0000;
const SYNC_COMMAND_BASE: u32 = 0xa000_0000;

/// Native factory for one portable custom-control schema.
pub trait CustomControlFactory: Send + Sync {
    fn build(
        &self,
        id: WidgetId,
        properties: &BTreeMap<String, UiValue>,
        children: Vec<WidgetNode>,
    ) -> Result<WidgetNode, String>;

    /// Reports whether this factory can update one property after mounting.
    fn supports_update(&self, _property: &str) -> bool {
        false
    }

    /// Validates one reactive update without mutating the retained tree.
    fn validate_update(
        &self,
        _root: &Root,
        _id: WidgetId,
        property: &str,
        _value: &UiValue,
        _impact: UpdateImpact,
    ) -> Result<(), String> {
        Err(format!("custom property `{property}` is construction-only"))
    }

    /// Applies an update that previously passed [`Self::validate_update`].
    ///
    /// Implementations must not reject the value or panic after validation.
    fn apply_update(
        &self,
        _root: &mut Root,
        _id: WidgetId,
        property: &str,
        _value: UiValue,
        _impact: UpdateImpact,
    ) {
        panic!("custom property `{property}` is construction-only")
    }
}

impl<F> CustomControlFactory for F
where
    F: Fn(WidgetId, &BTreeMap<String, UiValue>, Vec<WidgetNode>) -> Result<WidgetNode, String>
        + Send
        + Sync,
{
    fn build(
        &self,
        id: WidgetId,
        properties: &BTreeMap<String, UiValue>,
        children: Vec<WidgetNode>,
    ) -> Result<WidgetNode, String> {
        self(id, properties, children)
    }
}

/// Target-specific factories paired with portable custom schemas.
#[derive(Default, Clone)]
pub struct ControlFactoryRegistry {
    factories: BTreeMap<String, Arc<dyn CustomControlFactory>>,
}

impl fmt::Debug for ControlFactoryRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ControlFactoryRegistry")
            .field("names", &self.factories.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl ControlFactoryRegistry {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            factories: BTreeMap::new(),
        }
    }

    pub fn register<F>(&mut self, name: impl Into<String>, factory: F) -> Result<(), FvuiError>
    where
        F: CustomControlFactory + 'static,
    {
        let name = name.into();
        if self.factories.contains_key(&name) {
            return Err(FvuiError::Lowering(format!(
                "duplicate custom factory `{name}`"
            )));
        }
        self.factories.insert(name, Arc::new(factory));
        Ok(())
    }

    fn get(&self, name: &str) -> Option<&Arc<dyn CustomControlFactory>> {
        self.factories.get(name)
    }
}

/// Full canonical document compilation/mount request.
pub struct FvuiDocumentRequest<'a> {
    pub source_name: String,
    pub source: String,
    pub resolver: &'a dyn SourceResolver,
    pub controls: &'a ControlRegistry,
    pub factories: &'a ControlFactoryRegistry,
    pub initial_properties: BTreeMap<String, UiValue>,
    pub root_properties: BTreeMap<(String, String), UiValue>,
    pub models: BTreeMap<ModelId, super::ObservableModel>,
}

impl<'a> FvuiDocumentRequest<'a> {
    #[must_use]
    pub fn new(
        source_name: impl Into<String>,
        source: impl Into<String>,
        resolver: &'a dyn SourceResolver,
        controls: &'a ControlRegistry,
        factories: &'a ControlFactoryRegistry,
    ) -> Self {
        Self {
            source_name: source_name.into(),
            source: source.into(),
            resolver,
            controls,
            factories,
            initial_properties: BTreeMap::new(),
            root_properties: BTreeMap::new(),
            models: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn initial_property(mut self, name: impl Into<String>, value: UiValue) -> Self {
        let name = name.into();
        if let Some((root, property)) = split_root_property(&name) {
            self.root_properties
                .insert((root.to_owned(), property.to_owned()), value);
        } else {
            self.initial_properties.insert(name, value);
        }
        self
    }

    /// Overrides one host-writable property on a specific semantic root path.
    #[must_use]
    pub fn root_property(
        mut self,
        root: impl Into<String>,
        property: impl Into<String>,
        value: UiValue,
    ) -> Self {
        self.root_properties
            .insert((root.into(), property.into()), value);
        self
    }

    #[must_use]
    pub fn model(mut self, id: ModelId, model: super::ObservableModel) -> Self {
        self.models.insert(id, model);
        self
    }
}

/// Host-owned values used to prepare an already compiled `.fvui` document.
///
/// Build-generated modules accept this request in their configured preparation
/// and mounting helpers. The source-facing runtime request remains
/// [`FvuiDocumentRequest`].
#[derive(Debug, Clone, Default)]
pub struct CompiledFvuiRequest {
    initial_properties: BTreeMap<String, UiValue>,
    root_properties: BTreeMap<(String, String), UiValue>,
    generated_root_properties: BTreeMap<(String, PropertyId), UiValue>,
    models: BTreeMap<ModelId, super::ObservableModel>,
    factories: ControlFactoryRegistry,
}

struct CompiledFvuiParts {
    initial_properties: BTreeMap<String, UiValue>,
    root_properties: BTreeMap<(String, String), UiValue>,
    generated_root_properties: BTreeMap<(String, PropertyId), UiValue>,
    models: BTreeMap<ModelId, super::ObservableModel>,
    factories: ControlFactoryRegistry,
}

impl CompiledFvuiRequest {
    /// Creates an empty request using authored defaults and built-in factories.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides one host-writable property by its stable semantic path.
    #[must_use]
    pub fn initial_property(mut self, name: impl Into<String>, value: UiValue) -> Self {
        let name = name.into();
        if let Some((root, property)) = split_root_property(&name) {
            self.root_properties
                .insert((root.to_owned(), property.to_owned()), value);
        } else {
            self.initial_properties.insert(name, value);
        }
        self
    }

    /// Overrides one host-writable property on a specific semantic root path.
    #[must_use]
    pub fn root_property(
        mut self,
        root: impl Into<String>,
        property: impl Into<String>,
        value: UiValue,
    ) -> Self {
        self.root_properties
            .insert((root.into(), property.into()), value);
        self
    }

    /// Supplies one observable model referenced by an initial model property.
    #[must_use]
    pub fn model(mut self, id: ModelId, model: super::ObservableModel) -> Self {
        self.models.insert(id, model);
        self
    }

    /// Replaces the native custom-control factory registry for preparation.
    #[must_use]
    pub fn factories(mut self, factories: ControlFactoryRegistry) -> Self {
        self.factories = factories;
        self
    }

    /// Returns the factory registry for incremental custom-factory registration.
    pub fn factory_registry_mut(&mut self) -> &mut ControlFactoryRegistry {
        &mut self.factories
    }

    pub(crate) fn generated_root_property(
        &mut self,
        root: String,
        property: PropertyId,
        value: UiValue,
    ) {
        self.generated_root_properties
            .insert((root, property), value);
    }

    pub(crate) fn generated_model(&mut self, id: ModelId, model: super::ObservableModel) {
        self.models.insert(id, model);
    }

    pub(crate) fn generated_register_model(&mut self, model: super::ObservableModel) -> ModelId {
        let next = self
            .models
            .keys()
            .map(|id| id.0)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let id = ModelId(next);
        self.models.insert(id, model);
        id
    }

    fn into_parts(self) -> CompiledFvuiParts {
        CompiledFvuiParts {
            initial_properties: self.initial_properties,
            root_properties: self.root_properties,
            generated_root_properties: self.generated_root_properties,
            models: self.models,
            factories: self.factories,
        }
    }
}

fn split_root_property(name: &str) -> Option<(&str, &str)> {
    let (root, property) = name.rsplit_once('.')?;
    (!root.is_empty() && !property.is_empty()).then_some((root, property))
}

#[derive(Debug)]
pub enum FvuiError {
    Io(std::io::Error),
    Diagnostics(Vec<Diagnostic>),
    Lowering(String),
}

impl fmt::Display for FvuiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::Diagnostics(diagnostics) => {
                write!(
                    formatter,
                    ".fvui compilation failed with {} diagnostic(s)",
                    diagnostics.len()
                )
            }
            Self::Lowering(message) => formatter.write_str(message),
        }
    }
}

impl Error for FvuiError {}

impl From<std::io::Error> for FvuiError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<super::ModelError> for FvuiError {
    fn from(value: super::ModelError) -> Self {
        Self::Lowering(value.to_string())
    }
}

/// Fully built UI that has not mutated an application root yet.
#[derive(Debug)]
pub struct PreparedFvui {
    widgets: Vec<WidgetNode>,
    menu_bar: Option<MenuBar>,
    status_line: Option<StatusLine>,
    command_states: Vec<(CommandId, bool)>,
    mounted: MountedFvui,
}

impl PreparedFvui {
    /// Atomically installs the already-built bundle into the retained root.
    pub fn mount(self, root: &mut Root) -> MountedFvui {
        if let Some(menu_bar) = self.menu_bar {
            root.set_menu_bar(menu_bar);
        }
        if let Some(status_line) = self.status_line {
            root.set_status_line(status_line);
        }
        for widget in self.widgets {
            root.push_child(widget);
        }
        for (command, enabled) in self.command_states {
            root.set_cmd_state([command], enabled);
        }
        self.mounted
    }

    #[must_use]
    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }
}

/// Identity of one retained component instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComponentInstanceId(pub u32);

#[derive(Debug, Clone)]
struct ComponentInstanceState {
    component: ComponentId,
    properties: BTreeMap<PropertyId, UiValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PropertyKey {
    instance: ComponentInstanceId,
    property: PropertyId,
}

#[derive(Debug, Clone)]
enum MutationTarget {
    Control {
        widget: WidgetId,
        property: String,
        control: String,
        command: CommandId,
    },
    Component(PropertyKey),
    Conditional {
        widget: WidgetId,
    },
    Model {
        widget: WidgetId,
        text_field: String,
        kind: ModelTargetKind,
    },
    LayoutChild {
        container: WidgetId,
        child: WidgetId,
        properties: Vec<(String, RuntimeExpression)>,
    },
    Custom {
        widget: WidgetId,
        property: String,
        control: String,
    },
}

#[derive(Debug, Clone)]
struct RuntimeBinding {
    context: ComponentInstanceId,
    expression: RuntimeExpression,
    target: MutationTarget,
    impact: UpdateImpact,
    last_value: EvalValue,
}

#[derive(Debug, Clone)]
struct RuntimeExpression {
    operations: Vec<RuntimeOperation>,
    dependencies: BTreeSet<PropertyId>,
}

#[derive(Debug, Clone)]
enum RuntimeOperation {
    Value(UiValue),
    Property(PropertyId),
    Array(usize),
    Unary(super::UnaryOperator),
    Binary(super::BinaryOperator),
    JumpIfFalse(usize),
    Jump(usize),
    Builtin(RuntimeBuiltin, usize),
}

#[derive(Debug, Clone)]
enum RuntimeBuiltin {
    String,
    Int,
    Length,
    Min,
    Max,
    Clamp,
    Format,
    Index,
    Field(String),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModelTargetKind {
    List,
    Tree,
}

#[derive(Debug, Clone)]
struct ModelTarget {
    widget: WidgetId,
    text_field: String,
    kind: ModelTargetKind,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PreparedMutationKey {
    Control(WidgetId, String),
    Command(CommandId),
    Conditional(WidgetId),
    Model(WidgetId),
    Layout(WidgetId, WidgetId),
    Custom(WidgetId, String),
}

enum PreparedMutation {
    WindowTitle {
        widget: WidgetId,
        value: String,
    },
    StaticText {
        widget: WidgetId,
        value: String,
    },
    ButtonLabel {
        widget: WidgetId,
        value: String,
    },
    CommandEnabled {
        command: CommandId,
        value: bool,
    },
    InputText {
        widget: WidgetId,
        value: String,
    },
    DropDownSelection {
        widget: WidgetId,
        value: usize,
    },
    ClusterValue {
        widget: WidgetId,
        value: u32,
    },
    ListSelection {
        widget: WidgetId,
        value: usize,
    },
    ProgressValue {
        widget: WidgetId,
        value: u32,
    },
    GaugeValue {
        widget: WidgetId,
        value: u32,
    },
    TabPage {
        widget: WidgetId,
        value: usize,
    },
    Conditional {
        widget: WidgetId,
        page: usize,
    },
    ListModel {
        model: ModelId,
        target: ModelTarget,
        items: Vec<String>,
    },
    TreeModel {
        model: ModelId,
        target: ModelTarget,
        tree: TreeViewNode,
    },
    Layout {
        container: WidgetId,
        child: WidgetId,
        options: LayoutChildOptions,
    },
    Custom {
        factory: Arc<dyn CustomControlFactory>,
        widget: WidgetId,
        property: String,
        value: UiValue,
        impact: UpdateImpact,
    },
}

impl PreparedMutation {
    fn key(&self) -> PreparedMutationKey {
        match self {
            Self::WindowTitle { widget, .. }
            | Self::StaticText { widget, .. }
            | Self::ButtonLabel { widget, .. }
            | Self::InputText { widget, .. }
            | Self::DropDownSelection { widget, .. }
            | Self::ClusterValue { widget, .. }
            | Self::ListSelection { widget, .. }
            | Self::ProgressValue { widget, .. }
            | Self::GaugeValue { widget, .. }
            | Self::TabPage { widget, .. } => {
                PreparedMutationKey::Control(*widget, self.property_name().to_string())
            }
            Self::CommandEnabled { command, .. } => PreparedMutationKey::Command(*command),
            Self::Conditional { widget, .. } => PreparedMutationKey::Conditional(*widget),
            Self::ListModel { target, .. } | Self::TreeModel { target, .. } => {
                PreparedMutationKey::Model(target.widget)
            }
            Self::Layout {
                container, child, ..
            } => PreparedMutationKey::Layout(*container, *child),
            Self::Custom {
                widget, property, ..
            } => PreparedMutationKey::Custom(*widget, property.clone()),
        }
    }

    fn property_name(&self) -> &'static str {
        match self {
            Self::WindowTitle { .. } => "title",
            Self::StaticText { .. } | Self::ButtonLabel { .. } => "text",
            Self::InputText { .. } => "value",
            Self::DropDownSelection { .. }
            | Self::ClusterValue { .. }
            | Self::ListSelection { .. } => "selected",
            Self::ProgressValue { .. } | Self::GaugeValue { .. } => "value",
            Self::TabPage { .. } => "active",
            _ => "",
        }
    }
}

#[derive(Default)]
struct TransactionPlan {
    properties: BTreeMap<PropertyKey, UiValue>,
    bindings: BTreeMap<usize, EvalValue>,
    mutations: Vec<PreparedMutation>,
    mutation_indices: BTreeMap<PreparedMutationKey, usize>,
}

impl TransactionPlan {
    fn stage_mutation(&mut self, mutation: PreparedMutation) {
        let key = mutation.key();
        if let Some(index) = self.mutation_indices.get(&key).copied() {
            self.mutations[index] = mutation;
        } else {
            self.mutation_indices.insert(key, self.mutations.len());
            self.mutations.push(mutation);
        }
    }

    fn changed(&self) -> bool {
        !self.properties.is_empty() || !self.bindings.is_empty() || !self.mutations.is_empty()
    }
}

/// Typed action emitted by a mounted `.fvui` component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FvuiActionEvent {
    pub instance: ComponentInstanceId,
    pub action: ActionId,
    pub arguments: Vec<UiValue>,
}

/// Result of routing one implementation event through a mounted `.fvui` tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FvuiDispatchOutcome {
    /// No mounted handler owns the implementation command or control event.
    Unhandled,
    /// A local assignment was handled through the retained property transaction.
    LocalMutation { changed: bool },
    /// A typed semantic action reached the host boundary.
    Action(FvuiActionEvent),
}

type ActionHandler = Box<dyn FnMut(&FvuiActionEvent)>;

/// Mounted canonical component metadata and retained state.
pub struct MountedFvui {
    document: Arc<NormalizedDocument>,
    instances: BTreeMap<ComponentInstanceId, ComponentInstanceState>,
    root_instances: Vec<ComponentInstanceId>,
    instance_paths: BTreeMap<String, ComponentInstanceId>,
    widget_paths: BTreeMap<String, WidgetId>,
    actions: BTreeMap<CommandId, MountedHandler>,
    sync_commands: BTreeMap<CommandId, WidgetId>,
    control_events: BTreeMap<(WidgetId, String), MountedHandler>,
    event_commands: BTreeMap<(WidgetId, String), CommandId>,
    bindings: Vec<RuntimeBinding>,
    dependencies: BTreeMap<PropertyKey, Vec<usize>>,
    equivalences: BTreeMap<PropertyKey, Vec<PropertyKey>>,
    widget_sources: BTreeMap<WidgetId, PropertyKey>,
    handlers: BTreeMap<(ComponentInstanceId, ActionId), Vec<ActionHandler>>,
    models: BTreeMap<ModelId, super::ObservableModel>,
    model_targets: BTreeMap<ModelId, Vec<ModelTarget>>,
    forwards: BTreeMap<(ComponentInstanceId, ActionId), MountedForward>,
    factories: ControlFactoryRegistry,
}

impl fmt::Debug for MountedFvui {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MountedFvui")
            .field("instances", &self.instances)
            .field("root_instances", &self.root_instances)
            .field("instance_paths", &self.instance_paths)
            .field("actions", &self.actions)
            .field("bindings", &self.bindings)
            .field("models", &self.models)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
struct MountedHandler {
    instance: Option<ComponentInstanceId>,
    handler: NormalizedEventHandler,
}

#[derive(Debug, Clone)]
struct MountedForward {
    parent: ComponentInstanceId,
    handler: NormalizedEventHandler,
}

impl MountedFvui {
    #[must_use]
    pub fn document(&self) -> &NormalizedDocument {
        &self.document
    }

    #[must_use]
    pub fn root_instances(&self) -> &[ComponentInstanceId] {
        &self.root_instances
    }

    #[must_use]
    pub fn property(
        &self,
        instance: ComponentInstanceId,
        property: PropertyId,
    ) -> Option<&UiValue> {
        self.instances.get(&instance)?.properties.get(&property)
    }

    #[must_use]
    pub fn action_for_command(&self, command: CommandId) -> Option<ActionId> {
        let handler = &self.actions.get(&command)?.handler;
        let NormalizedEventHandler::Action(call) = handler else {
            return None;
        };
        Some(call.action)
    }

    /// Finds the retained implementation command for one semantic action.
    #[must_use]
    pub fn command_for_action(
        &self,
        instance: ComponentInstanceId,
        name: &str,
    ) -> Option<CommandId> {
        let action = self.action_decl(instance, name).ok()?.id;
        self.actions.iter().find_map(|(command, mounted)| {
            let NormalizedEventHandler::Action(call) = &mounted.handler else {
                return None;
            };
            (mounted.instance == Some(instance) && call.action == action).then_some(*command)
        })
    }

    /// Finds the implementation command for one command-producing control event.
    #[must_use]
    pub fn command_for_control_event(&self, widget: WidgetId, event: &str) -> Option<CommandId> {
        self.event_commands
            .get(&(widget, event.to_string()))
            .copied()
    }

    /// Reports the invalidation class compiled for each retained binding.
    pub fn binding_impacts(&self) -> impl Iterator<Item = UpdateImpact> + '_ {
        self.bindings.iter().map(|binding| binding.impact)
    }

    /// Resolves a mounted component by its stable semantic instance path.
    #[must_use]
    pub fn component(&self, path: &str) -> Option<ComponentInstanceId> {
        self.instance_paths.get(path).copied()
    }

    /// Resolves a keyed control through its portable component-relative path.
    #[must_use]
    pub fn widget(&self, path: &str) -> Option<WidgetId> {
        self.widget_paths.get(path).copied()
    }

    /// Reads a host-visible property by portable name.
    pub fn read_property(
        &self,
        instance: ComponentInstanceId,
        name: &str,
    ) -> Result<&UiValue, FvuiError> {
        let property = self.property_decl(instance, name)?;
        if property.direction == PropertyDirection::Private {
            return Err(FvuiError::Lowering(format!(
                "private property `{name}` is not host-readable"
            )));
        }
        self.property(instance, property.id)
            .ok_or_else(|| FvuiError::Lowering(format!("property `{name}` has no value")))
    }

    pub(crate) fn generated_read_property(
        &self,
        instance: ComponentInstanceId,
        property: PropertyId,
    ) -> Result<&UiValue, FvuiError> {
        let declaration = self.property_decl_by_id(instance, property)?;
        if declaration.direction == PropertyDirection::Private {
            return Err(FvuiError::Lowering(format!(
                "private generated property `{}` is not host-readable",
                declaration.name
            )));
        }
        self.property(instance, property).ok_or_else(|| {
            FvuiError::Lowering(format!(
                "generated property `{}` has no value",
                declaration.name
            ))
        })
    }

    /// Writes a host-writable property and updates dependency-indexed targets.
    pub fn set_property(
        &mut self,
        root: &mut Root,
        instance: ComponentInstanceId,
        name: &str,
        value: UiValue,
    ) -> Result<bool, FvuiError> {
        let property = self.property_decl(instance, name)?.clone();
        if !matches!(
            property.direction,
            PropertyDirection::In | PropertyDirection::InOut
        ) {
            return Err(FvuiError::Lowering(format!(
                "property `{name}` is not host-writable"
            )));
        }
        ensure_value_type(&value, &property.ty)?;
        self.transact(
            root,
            PropertyKey {
                instance,
                property: property.id,
            },
            value,
        )
    }

    pub(crate) fn generated_set_property(
        &mut self,
        root: &mut Root,
        instance: ComponentInstanceId,
        property: PropertyId,
        value: UiValue,
    ) -> Result<bool, FvuiError> {
        let declaration = self.property_decl_by_id(instance, property)?.clone();
        if !matches!(
            declaration.direction,
            PropertyDirection::In | PropertyDirection::InOut
        ) {
            return Err(FvuiError::Lowering(format!(
                "generated property `{}` is not host-writable",
                declaration.name
            )));
        }
        ensure_value_type(&value, &declaration.ty)?;
        self.transact(root, PropertyKey { instance, property }, value)
    }

    /// Pulls an editable retained control through its two-way binding.
    pub fn sync_widget_value(
        &mut self,
        root: &mut Root,
        widget: WidgetId,
    ) -> Result<bool, FvuiError> {
        let Some(key) = self.widget_sources.get(&widget).copied() else {
            return Ok(false);
        };
        let current = self
            .property(key.instance, key.property)
            .ok_or_else(|| FvuiError::Lowering("missing two-way property".into()))?;
        let value = match current {
            UiValue::String(_) => root.input_line_text_value(widget).map(UiValue::String),
            UiValue::Int(_) => root
                .input_line_text_value(widget)
                .and_then(|value| value.parse::<i64>().ok())
                .or_else(|| {
                    root.drop_down_selected_value(widget)
                        .and_then(|value| i64::try_from(value).ok())
                })
                .or_else(|| {
                    root.radio_buttons_selected_value(widget)
                        .and_then(|value| i64::try_from(value).ok())
                })
                .or_else(|| root.cluster_value(widget).map(i64::from))
                .or_else(|| {
                    root.list_selected_value(widget)
                        .and_then(|value| i64::try_from(value).ok())
                })
                .map(UiValue::Int),
            _ => None,
        }
        .ok_or_else(|| FvuiError::Lowering("widget does not expose the bound value".into()))?;
        self.transact(root, key, value)
    }

    /// Registers a typed host callback for one component action.
    pub fn on_action<F>(
        &mut self,
        instance: ComponentInstanceId,
        name: &str,
        handler: F,
    ) -> Result<(), FvuiError>
    where
        F: FnMut(&FvuiActionEvent) + 'static,
    {
        let action = self.action_decl(instance, name)?.id;
        self.handlers
            .entry((instance, action))
            .or_default()
            .push(Box::new(handler));
        Ok(())
    }

    pub(crate) fn generated_on_action<F>(
        &mut self,
        instance: ComponentInstanceId,
        action: ActionId,
        handler: F,
    ) -> Result<(), FvuiError>
    where
        F: FnMut(&FvuiActionEvent) + 'static,
    {
        self.action_decl_by_id(instance, action)?;
        self.handlers
            .entry((instance, action))
            .or_default()
            .push(Box::new(handler));
        Ok(())
    }

    /// Routes an implementation command to a local assignment or typed action.
    ///
    /// Local assignments mutate `root` through the same dependency-directed
    /// transaction used by host property writes and two-way controls.
    pub fn dispatch_command(
        &mut self,
        root: &mut Root,
        command: CommandId,
    ) -> Result<FvuiDispatchOutcome, FvuiError> {
        if let Some(widget) = self.sync_commands.get(&command).copied() {
            return self
                .sync_widget_value(root, widget)
                .map(|changed| FvuiDispatchOutcome::LocalMutation { changed });
        }
        let Some(mounted) = self.actions.get(&command).cloned() else {
            return Ok(FvuiDispatchOutcome::Unhandled);
        };
        self.dispatch_mounted_handler(root, mounted)
    }

    /// Routes a richer retained-control event through the same handler and
    /// outcome model used by command-producing controls.
    pub fn dispatch_control_event(
        &mut self,
        root: &mut Root,
        widget: WidgetId,
        event: &str,
    ) -> Result<FvuiDispatchOutcome, FvuiError> {
        let Some(mounted) = self
            .control_events
            .get(&(widget, event.to_string()))
            .cloned()
        else {
            return Ok(FvuiDispatchOutcome::Unhandled);
        };
        self.dispatch_mounted_handler(root, mounted)
    }

    fn dispatch_mounted_handler(
        &mut self,
        root: &mut Root,
        mounted: MountedHandler,
    ) -> Result<FvuiDispatchOutcome, FvuiError> {
        let instance = mounted
            .instance
            .ok_or_else(|| FvuiError::Lowering("event has no component instance".into()))?;
        match &mounted.handler {
            NormalizedEventHandler::Action(call) => {
                let event = self.action_event(instance, call)?;
                self.forward_action(root, event)
            }
            NormalizedEventHandler::Assignment(assignment) => {
                self.apply_assignment(root, instance, assignment)
            }
        }
    }

    fn action_event(
        &self,
        instance: ComponentInstanceId,
        call: &NormalizedActionCall,
    ) -> Result<FvuiActionEvent, FvuiError> {
        let arguments = call
            .arguments
            .iter()
            .map(|argument| {
                eval_expression(
                    &self.document,
                    &self.models,
                    &self.instances,
                    argument,
                    Some(instance),
                )?
                .into_value()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let declaration = self
            .document
            .components
            .iter()
            .flat_map(|component| component.actions.iter())
            .find(|action| action.id == call.action)
            .ok_or_else(|| FvuiError::Lowering("missing mounted action declaration".into()))?;
        if declaration.parameters.len() != arguments.len() {
            return Err(FvuiError::Lowering(
                "mounted action argument mismatch".into(),
            ));
        }
        for (parameter, value) in declaration.parameters.iter().zip(&arguments) {
            ensure_value_type(value, &parameter.ty)?;
        }
        Ok(FvuiActionEvent {
            instance,
            action: call.action,
            arguments,
        })
    }

    fn apply_assignment(
        &mut self,
        root: &mut Root,
        instance: ComponentInstanceId,
        assignment: &NormalizedAssignment,
    ) -> Result<FvuiDispatchOutcome, FvuiError> {
        let value = eval_expression(
            &self.document,
            &self.models,
            &self.instances,
            &assignment.value,
            Some(instance),
        )?
        .into_value()?;
        let changed = self.transact(
            root,
            PropertyKey {
                instance,
                property: assignment.property,
            },
            value,
        )?;
        Ok(FvuiDispatchOutcome::LocalMutation { changed })
    }

    fn forward_action(
        &mut self,
        root: &mut Root,
        mut event: FvuiActionEvent,
    ) -> Result<FvuiDispatchOutcome, FvuiError> {
        const FORWARD_LIMIT: usize = 128;
        for _ in 0..FORWARD_LIMIT {
            let Some(forward) = self.forwards.get(&(event.instance, event.action)).cloned() else {
                if let Some(handlers) = self.handlers.get_mut(&(event.instance, event.action)) {
                    for handler in handlers {
                        handler(&event);
                    }
                }
                return Ok(FvuiDispatchOutcome::Action(event));
            };
            match &forward.handler {
                NormalizedEventHandler::Action(call) => {
                    event = self.action_event(forward.parent, call)?;
                }
                NormalizedEventHandler::Assignment(assignment) => {
                    return self.apply_assignment(root, forward.parent, assignment);
                }
            }
        }
        Err(FvuiError::Lowering(
            "component action forwarding exceeded its limit".into(),
        ))
    }

    #[must_use]
    pub fn model(&self, id: ModelId) -> Option<&super::ObservableModel> {
        self.models.get(&id)
    }

    pub fn reset_model(
        &mut self,
        root: &mut Root,
        id: ModelId,
        rows: Vec<super::ModelRow>,
    ) -> Result<(), FvuiError> {
        self.models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .reset(rows)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_model(root, id)
    }

    pub fn reset_tree_model(
        &mut self,
        root: &mut Root,
        id: ModelId,
        roots: Vec<super::TreeModelRow>,
    ) -> Result<(), FvuiError> {
        self.models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .reset_tree(roots)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_model(root, id)
    }

    pub fn insert_tree_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        parent: Vec<usize>,
        index: usize,
        row: super::TreeModelRow,
    ) -> Result<(), FvuiError> {
        self.models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .insert_tree(&parent, index, row)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_tree_insert(root, id, &parent, index)
    }

    pub fn remove_tree_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        parent: Vec<usize>,
        index: usize,
    ) -> Result<super::TreeModelRow, FvuiError> {
        let row = self
            .models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .remove_tree(&parent, index)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_tree_remove(root, id, &parent, index)?;
        Ok(row)
    }

    pub fn replace_tree_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        path: Vec<usize>,
        row: super::TreeModelRow,
    ) -> Result<super::TreeModelRow, FvuiError> {
        let previous = self
            .models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .replace_tree(&path, row)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_tree_replace(root, id, &path)?;
        Ok(previous)
    }

    pub fn move_tree_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        parent: Vec<usize>,
        from: usize,
        to: usize,
    ) -> Result<(), FvuiError> {
        self.models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .move_tree(&parent, from, to)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_tree_move(root, id, &parent, from, to)
    }

    pub fn insert_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        index: usize,
        row: super::ModelRow,
    ) -> Result<(), FvuiError> {
        self.models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .insert(index, row)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_list_insert(root, id, index)
    }

    pub fn remove_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        index: usize,
    ) -> Result<super::ModelRow, FvuiError> {
        let row = self
            .models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .remove(index)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_list_remove(root, id, index)?;
        Ok(row)
    }

    pub fn replace_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        index: usize,
        row: super::ModelRow,
    ) -> Result<super::ModelRow, FvuiError> {
        let previous = self
            .models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .replace(index, row)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_list_replace(root, id, index)?;
        Ok(previous)
    }

    pub fn move_model_row(
        &mut self,
        root: &mut Root,
        id: ModelId,
        from: usize,
        to: usize,
    ) -> Result<(), FvuiError> {
        self.models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .move_row(from, to)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_list_move(root, id, from, to)
    }

    pub fn update_model_key(
        &mut self,
        root: &mut Root,
        id: ModelId,
        index: usize,
        key: Option<String>,
    ) -> Result<Option<String>, FvuiError> {
        let mut row = self
            .models
            .get(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .rows()
            .and_then(|rows| rows.get(index))
            .cloned()
            .ok_or(super::ModelError::IndexOutOfRange)?;
        let previous = std::mem::replace(&mut row.key, key);
        self.replace_model_row(root, id, index, row)?;
        Ok(previous)
    }

    pub fn update_tree_model_key(
        &mut self,
        root: &mut Root,
        id: ModelId,
        path: Vec<usize>,
        key: Option<String>,
    ) -> Result<Option<String>, FvuiError> {
        let mut row = tree_model_row_at_path(
            self.models.get(&id).ok_or(super::ModelError::Unknown(id))?,
            &path,
        )?
        .clone();
        let previous = std::mem::replace(&mut row.row.key, key);
        self.replace_tree_model_row(root, id, path, row)?;
        Ok(previous)
    }

    pub fn update_tree_model_expanded(
        &mut self,
        root: &mut Root,
        id: ModelId,
        path: Vec<usize>,
        expanded: bool,
    ) -> Result<bool, FvuiError> {
        let mut row = tree_model_row_at_path(
            self.models.get(&id).ok_or(super::ModelError::Unknown(id))?,
            &path,
        )?
        .clone();
        let previous = std::mem::replace(&mut row.expanded, expanded);
        self.replace_tree_model_row(root, id, path, row)?;
        Ok(previous)
    }

    /// Replaces one named field of a record-backed model row after checking
    /// the canonical record schema, then updates only that retained row.
    pub fn update_model_field(
        &mut self,
        root: &mut Root,
        id: ModelId,
        index: usize,
        field: &str,
        value: UiValue,
    ) -> Result<UiValue, FvuiError> {
        let (field_index, field_type) = model_record_field(
            &self.document,
            self.models.get(&id).ok_or(super::ModelError::Unknown(id))?,
            field,
        )?;
        ensure_value_type(&value, &field_type)?;
        let previous = self
            .models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .replace_record_field(index, field_index, value)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_list_replace(root, id, index)?;
        Ok(previous)
    }

    pub fn update_tree_model_field(
        &mut self,
        root: &mut Root,
        id: ModelId,
        path: Vec<usize>,
        field: &str,
        value: UiValue,
    ) -> Result<UiValue, FvuiError> {
        let (field_index, field_type) = model_record_field(
            &self.document,
            self.models.get(&id).ok_or(super::ModelError::Unknown(id))?,
            field,
        )?;
        ensure_value_type(&value, &field_type)?;
        let previous = self
            .models
            .get_mut(&id)
            .ok_or(super::ModelError::Unknown(id))?
            .replace_tree_record_field(&path, field_index, value)
            .map_err(|error| FvuiError::Lowering(error.to_string()))?;
        self.refresh_tree_replace(root, id, &path)?;
        Ok(previous)
    }

    fn refresh_list_insert(
        &self,
        root: &mut Root,
        id: ModelId,
        index: usize,
    ) -> Result<(), FvuiError> {
        let model = self.models.get(&id).ok_or(super::ModelError::Unknown(id))?;
        let row = model
            .rows()
            .and_then(|rows| rows.get(index))
            .ok_or_else(|| FvuiError::Lowering("inserted model row is missing".into()))?;
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind != ModelTargetKind::List {
                continue;
            }
            let text = model_value_text(&self.document, &row.value, &target.text_field)?;
            if !root.insert_list_item(target.widget, index, text) {
                return Err(FvuiError::Lowering("missing retained list target".into()));
            }
        }
        Ok(())
    }

    fn refresh_list_remove(
        &self,
        root: &mut Root,
        id: ModelId,
        index: usize,
    ) -> Result<(), FvuiError> {
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind == ModelTargetKind::List && !root.remove_list_item(target.widget, index)
            {
                return Err(FvuiError::Lowering("missing retained list target".into()));
            }
        }
        Ok(())
    }

    fn refresh_list_replace(
        &self,
        root: &mut Root,
        id: ModelId,
        index: usize,
    ) -> Result<(), FvuiError> {
        let model = self.models.get(&id).ok_or(super::ModelError::Unknown(id))?;
        let row = model
            .rows()
            .and_then(|rows| rows.get(index))
            .ok_or_else(|| FvuiError::Lowering("replaced model row is missing".into()))?;
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind != ModelTargetKind::List {
                continue;
            }
            let text = model_value_text(&self.document, &row.value, &target.text_field)?;
            if !root.replace_list_item(target.widget, index, text) {
                return Err(FvuiError::Lowering("missing retained list target".into()));
            }
        }
        Ok(())
    }

    fn refresh_list_move(
        &self,
        root: &mut Root,
        id: ModelId,
        from: usize,
        to: usize,
    ) -> Result<(), FvuiError> {
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind == ModelTargetKind::List && !root.move_list_item(target.widget, from, to)
            {
                return Err(FvuiError::Lowering("missing retained list target".into()));
            }
        }
        Ok(())
    }

    fn refresh_tree_insert(
        &self,
        root: &mut Root,
        id: ModelId,
        parent: &[usize],
        index: usize,
    ) -> Result<(), FvuiError> {
        let model = self.models.get(&id).ok_or(super::ModelError::Unknown(id))?;
        let row = tree_model_row(model, parent, index)?;
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind != ModelTargetKind::Tree {
                continue;
            }
            let node = tree_model_node(&self.document, row, &target.text_field)?;
            if !root.insert_tree_node(target.widget, parent.to_vec(), index, node) {
                return Err(FvuiError::Lowering("missing retained tree target".into()));
            }
        }
        Ok(())
    }

    fn refresh_tree_remove(
        &self,
        root: &mut Root,
        id: ModelId,
        parent: &[usize],
        index: usize,
    ) -> Result<(), FvuiError> {
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind == ModelTargetKind::Tree
                && !root.remove_tree_node(target.widget, parent.to_vec(), index)
            {
                return Err(FvuiError::Lowering("missing retained tree target".into()));
            }
        }
        Ok(())
    }

    fn refresh_tree_replace(
        &self,
        root: &mut Root,
        id: ModelId,
        path: &[usize],
    ) -> Result<(), FvuiError> {
        let model = self.models.get(&id).ok_or(super::ModelError::Unknown(id))?;
        let row = tree_model_row_at_path(model, path)?;
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind != ModelTargetKind::Tree {
                continue;
            }
            let node = tree_model_node(&self.document, row, &target.text_field)?;
            if !root.replace_tree_node(target.widget, path.to_vec(), node) {
                return Err(FvuiError::Lowering("missing retained tree target".into()));
            }
        }
        Ok(())
    }

    fn refresh_tree_move(
        &self,
        root: &mut Root,
        id: ModelId,
        parent: &[usize],
        from: usize,
        to: usize,
    ) -> Result<(), FvuiError> {
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            if target.kind == ModelTargetKind::Tree
                && !root.move_tree_node(target.widget, parent.to_vec(), from, to)
            {
                return Err(FvuiError::Lowering("missing retained tree target".into()));
            }
        }
        Ok(())
    }

    fn refresh_model(&mut self, root: &mut Root, id: ModelId) -> Result<(), FvuiError> {
        let model = self.models.get(&id).ok_or(super::ModelError::Unknown(id))?;
        for target in self.model_targets.get(&id).cloned().unwrap_or_default() {
            match target.kind {
                ModelTargetKind::List => {
                    let items = model_texts(&self.document, model, &target.text_field)?;
                    if !root.set_list_items(target.widget, &items) {
                        return Err(FvuiError::Lowering("missing retained list target".into()));
                    }
                }
                ModelTargetKind::Tree => {
                    let tree = model_tree(&self.document, model, &target.text_field)?;
                    if !root.set_tree_root(target.widget, &tree) {
                        return Err(FvuiError::Lowering("missing retained tree target".into()));
                    }
                }
            }
        }
        Ok(())
    }

    fn property_decl(
        &self,
        instance: ComponentInstanceId,
        name: &str,
    ) -> Result<&super::NormalizedProperty, FvuiError> {
        let state = self
            .instances
            .get(&instance)
            .ok_or_else(|| FvuiError::Lowering("unknown component instance".into()))?;
        self.document
            .components
            .iter()
            .find(|component| component.id == state.component)
            .and_then(|component| {
                component
                    .properties
                    .iter()
                    .find(|property| property.name == name)
            })
            .ok_or_else(|| FvuiError::Lowering(format!("unknown property `{name}`")))
    }

    fn property_decl_by_id(
        &self,
        instance: ComponentInstanceId,
        property: PropertyId,
    ) -> Result<&super::NormalizedProperty, FvuiError> {
        let state = self
            .instances
            .get(&instance)
            .ok_or_else(|| FvuiError::Lowering("unknown component instance".into()))?;
        self.document
            .components
            .iter()
            .find(|component| component.id == state.component)
            .and_then(|component| {
                component
                    .properties
                    .iter()
                    .find(|declaration| declaration.id == property)
            })
            .ok_or_else(|| {
                FvuiError::Lowering(format!("unknown generated property #{}", property.0))
            })
    }

    fn action_decl(
        &self,
        instance: ComponentInstanceId,
        name: &str,
    ) -> Result<&super::NormalizedAction, FvuiError> {
        let state = self
            .instances
            .get(&instance)
            .ok_or_else(|| FvuiError::Lowering("unknown component instance".into()))?;
        self.document
            .components
            .iter()
            .find(|component| component.id == state.component)
            .and_then(|component| component.actions.iter().find(|action| action.name == name))
            .ok_or_else(|| FvuiError::Lowering(format!("unknown action `{name}`")))
    }

    fn action_decl_by_id(
        &self,
        instance: ComponentInstanceId,
        action: ActionId,
    ) -> Result<&super::NormalizedAction, FvuiError> {
        let state = self
            .instances
            .get(&instance)
            .ok_or_else(|| FvuiError::Lowering("unknown component instance".into()))?;
        self.document
            .components
            .iter()
            .find(|component| component.id == state.component)
            .and_then(|component| {
                component
                    .actions
                    .iter()
                    .find(|declaration| declaration.id == action)
            })
            .ok_or_else(|| FvuiError::Lowering(format!("unknown generated action #{}", action.0)))
    }

    fn transact(
        &mut self,
        root: &mut Root,
        first: PropertyKey,
        value: UiValue,
    ) -> Result<bool, FvuiError> {
        let plan = self.prepare_transaction(root, first, value)?;
        let changed = plan.changed();
        if changed {
            self.commit_transaction(root, plan);
        }
        Ok(changed)
    }

    fn prepare_transaction(
        &self,
        root: &Root,
        first: PropertyKey,
        value: UiValue,
    ) -> Result<TransactionPlan, FvuiError> {
        const EVALUATION_LIMIT: usize = 4096;
        let mut queue = std::collections::VecDeque::from([(first, value)]);
        let mut plan = TransactionPlan::default();
        let mut evaluations = 0usize;
        while let Some((key, value)) = queue.pop_front() {
            evaluations += 1;
            if evaluations > EVALUATION_LIMIT {
                return Err(FvuiError::Lowering(
                    "reactive transaction exceeded its evaluation limit".into(),
                ));
            }
            let state = self
                .instances
                .get(&key.instance)
                .ok_or_else(|| FvuiError::Lowering("unknown component instance".into()))?;
            let current = plan
                .properties
                .get(&key)
                .or_else(|| state.properties.get(&key.property));
            if current == Some(&value) {
                continue;
            }
            plan.properties.insert(key, value.clone());
            if let Some(equivalent) = self.equivalences.get(&key) {
                queue.extend(
                    equivalent
                        .iter()
                        .copied()
                        .map(|target| (target, value.clone())),
                );
            }
            let affected = self.dependencies.get(&key).cloned().unwrap_or_default();
            for index in affected {
                let (context, expression, target, old) = {
                    let binding = &self.bindings[index];
                    (
                        binding.context,
                        binding.expression.clone(),
                        binding.target.clone(),
                        plan.bindings
                            .get(&index)
                            .cloned()
                            .unwrap_or_else(|| binding.last_value.clone()),
                    )
                };
                let next = eval_runtime_expression(
                    &self.document,
                    &self.models,
                    &self.instances,
                    &plan.properties,
                    &expression,
                    context,
                )?;
                if next == old {
                    continue;
                }
                plan.bindings.insert(index, next.clone());
                if let MutationTarget::Component(target) = target {
                    queue.push_back((target, next.into_value()?));
                }
            }
        }

        plan.properties.retain(|key, value| {
            self.instances
                .get(&key.instance)
                .and_then(|state| state.properties.get(&key.property))
                != Some(value)
        });
        plan.bindings
            .retain(|index, value| self.bindings[*index].last_value != *value);

        let staged_bindings = plan
            .bindings
            .iter()
            .map(|(index, value)| (*index, value.clone()))
            .collect::<Vec<_>>();
        for (index, value) in staged_bindings {
            let binding = &self.bindings[index];
            let mutation = match &binding.target {
                MutationTarget::Component(_) => None,
                MutationTarget::Control {
                    widget,
                    property,
                    control,
                    command,
                } => Some(prepare_control_value(
                    root,
                    *widget,
                    control,
                    property,
                    *command,
                    value.into_value()?,
                )?),
                MutationTarget::Conditional { widget } => {
                    let page = usize::from(!value.as_bool()?);
                    ensure_retained_target(
                        root,
                        *widget,
                        RetainedMutationProbe::TabPage(page),
                        "conditional tab",
                    )?;
                    Some(PreparedMutation::Conditional {
                        widget: *widget,
                        page,
                    })
                }
                MutationTarget::Model {
                    widget,
                    text_field,
                    kind,
                } => {
                    let UiValue::Model(model) = value.into_value()? else {
                        return Err(FvuiError::Lowering(
                            "model target received a non-model value".into(),
                        ));
                    };
                    Some(self.prepare_model_reference(
                        root,
                        model,
                        ModelTarget {
                            widget: *widget,
                            text_field: text_field.clone(),
                            kind: *kind,
                        },
                    )?)
                }
                MutationTarget::LayoutChild {
                    container,
                    child,
                    properties,
                } => {
                    let mut values = BTreeMap::new();
                    for (name, expression) in properties {
                        values.insert(
                            name.clone(),
                            eval_runtime_expression(
                                &self.document,
                                &self.models,
                                &self.instances,
                                &plan.properties,
                                expression,
                                binding.context,
                            )?
                            .into_value()?,
                        );
                    }
                    ensure_retained_target(
                        root,
                        *container,
                        RetainedMutationProbe::LayoutChild(*child),
                        "layout child",
                    )?;
                    Some(PreparedMutation::Layout {
                        container: *container,
                        child: *child,
                        options: layout_child_options(&values)?,
                    })
                }
                MutationTarget::Custom {
                    widget,
                    property,
                    control,
                } => {
                    let value = value.into_value()?;
                    let factory = Arc::clone(self.factories.get(control).ok_or_else(|| {
                        FvuiError::Lowering(format!(
                            "missing native factory `{control}` during update"
                        ))
                    })?);
                    factory
                        .validate_update(root, *widget, property, &value, binding.impact)
                        .map_err(FvuiError::Lowering)?;
                    Some(PreparedMutation::Custom {
                        factory,
                        widget: *widget,
                        property: property.clone(),
                        value,
                        impact: binding.impact,
                    })
                }
            };
            if let Some(mutation) = mutation {
                plan.stage_mutation(mutation);
            }
        }
        Ok(plan)
    }

    fn prepare_model_reference(
        &self,
        root: &Root,
        model: ModelId,
        target: ModelTarget,
    ) -> Result<PreparedMutation, FvuiError> {
        let source = self
            .models
            .get(&model)
            .ok_or(super::ModelError::Unknown(model))?;
        match target.kind {
            ModelTargetKind::List => {
                ensure_retained_target(
                    root,
                    target.widget,
                    RetainedMutationProbe::ListItems,
                    "retained list",
                )?;
                Ok(PreparedMutation::ListModel {
                    model,
                    items: model_texts(&self.document, source, &target.text_field)?,
                    target,
                })
            }
            ModelTargetKind::Tree => {
                ensure_retained_target(
                    root,
                    target.widget,
                    RetainedMutationProbe::TreeRoot,
                    "retained tree",
                )?;
                Ok(PreparedMutation::TreeModel {
                    model,
                    tree: model_tree(&self.document, source, &target.text_field)?,
                    target,
                })
            }
        }
    }

    fn commit_transaction(&mut self, root: &mut Root, plan: TransactionPlan) {
        for (key, value) in plan.properties {
            self.instances
                .get_mut(&key.instance)
                .expect("validated component instance")
                .properties
                .insert(key.property, value);
        }
        for (index, value) in plan.bindings {
            self.bindings[index].last_value = value;
        }
        for mutation in plan.mutations {
            match mutation {
                PreparedMutation::WindowTitle { widget, value } => {
                    let _ = root.set_window_title(widget, value);
                }
                PreparedMutation::StaticText { widget, value } => {
                    let _ = root.set_static_text(widget, value);
                }
                PreparedMutation::ButtonLabel { widget, value } => {
                    let _ = root.set_button_label(widget, value);
                }
                PreparedMutation::CommandEnabled { command, value } => {
                    root.set_cmd_state([command], value);
                }
                PreparedMutation::InputText { widget, value } => {
                    let _ = root.set_input_line_text_value(widget, &value);
                }
                PreparedMutation::DropDownSelection { widget, value } => {
                    let _ = root.set_drop_down_selected_value(widget, value);
                }
                PreparedMutation::ClusterValue { widget, value } => {
                    let _ = root.set_cluster_value(widget, value);
                }
                PreparedMutation::ListSelection { widget, value } => {
                    let _ = root.set_list_selected_value(widget, value);
                }
                PreparedMutation::ProgressValue { widget, value } => {
                    let _ = root.set_progress_bar_position(widget, value);
                }
                PreparedMutation::GaugeValue { widget, value } => {
                    let _ = root.set_gauge_current(widget, value);
                }
                PreparedMutation::TabPage { widget, value } => {
                    let _ = root.set_tab_active_page(widget, value);
                }
                PreparedMutation::Conditional { widget, page } => {
                    let _ = root.set_tab_active_page(widget, page);
                }
                PreparedMutation::ListModel {
                    model,
                    target,
                    items,
                } => {
                    let _ = root.set_list_items(target.widget, &items);
                    self.commit_model_target(model, target);
                }
                PreparedMutation::TreeModel {
                    model,
                    target,
                    tree,
                } => {
                    let _ = root.set_tree_root(target.widget, &tree);
                    self.commit_model_target(model, target);
                }
                PreparedMutation::Layout {
                    container,
                    child,
                    options,
                } => {
                    let _ = root.set_layout_child_options(container, child, options);
                }
                PreparedMutation::Custom {
                    factory,
                    widget,
                    property,
                    value,
                    impact,
                } => factory.apply_update(root, widget, &property, value, impact),
            }
        }
    }

    fn commit_model_target(&mut self, model: ModelId, target: ModelTarget) {
        for targets in self.model_targets.values_mut() {
            targets.retain(|candidate| candidate.widget != target.widget);
        }
        self.model_targets.entry(model).or_default().push(target);
    }
}

/// Compiles and lowers without mutating the application root.
pub fn prepare_fvui(request: FvuiDocumentRequest<'_>) -> Result<PreparedFvui, FvuiError> {
    let frontend = compile(request.source_name, request.source, request.resolver);
    let analysis = analyze(&frontend, request.controls);
    let document = checked_document(analysis)?;
    Lowerer::new(
        Arc::new(document),
        request.factories,
        request.initial_properties,
        request.root_properties,
        BTreeMap::new(),
        request.models,
    )?
    .lower()
}

/// Lowers an already validated document without running the source frontend.
pub(crate) fn prepare_compiled_fvui(
    document: NormalizedDocument,
    request: CompiledFvuiRequest,
) -> Result<PreparedFvui, FvuiError> {
    let request = request.into_parts();
    Lowerer::new(
        Arc::new(document),
        &request.factories,
        request.initial_properties,
        request.root_properties,
        request.generated_root_properties,
        request.models,
    )?
    .lower()
}

/// Self-contained convenience for runtime-loaded source without imports/extensions.
pub fn prepare_fvui_text(source: &str) -> Result<PreparedFvui, FvuiError> {
    let resolver = MemorySourceResolver::new();
    let controls = ControlRegistry::standard();
    let factories = ControlFactoryRegistry::new();
    prepare_fvui(FvuiDocumentRequest::new(
        "inline.fvui",
        source,
        &resolver,
        &controls,
        &factories,
    ))
}

/// Loads one canonical document with imports rooted at its containing directory.
pub fn prepare_fvui_file(path: impl AsRef<Path>) -> Result<PreparedFvui, FvuiError> {
    let path = path.as_ref();
    let root = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            FvuiError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "document path has no UTF-8 file name",
            ))
        })?;
    let source = std::fs::read_to_string(path)?;
    let resolver = super::FileSourceResolver::new(root);
    let controls = ControlRegistry::standard();
    let factories = ControlFactoryRegistry::new();
    prepare_fvui(FvuiDocumentRequest::new(
        name, source, &resolver, &controls, &factories,
    ))
}

fn checked_document(output: AnalysisOutput) -> Result<NormalizedDocument, FvuiError> {
    output
        .document
        .ok_or(FvuiError::Diagnostics(output.diagnostics))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EvalValue {
    Value(UiValue),
    Array(Vec<EvalValue>),
}

type ControlValues = BTreeMap<String, UiValue>;
type ControlArrays = BTreeMap<String, Vec<EvalValue>>;

#[derive(Debug, Clone, Copy)]
struct RootComponent<'a> {
    path: &'a str,
    component: &'a NormalizedComponent,
}

fn resolve_initial_properties(
    document: &NormalizedDocument,
    unqualified: &BTreeMap<String, UiValue>,
    scoped: &BTreeMap<(String, String), UiValue>,
    generated: &BTreeMap<(String, PropertyId), UiValue>,
) -> Result<BTreeMap<String, BTreeMap<PropertyId, UiValue>>, FvuiError> {
    let mut paths = Vec::new();
    collect_root_component_paths(document, &document.root, "ui", &mut paths)?;
    let roots = paths
        .iter()
        .map(|(path, component)| RootComponent { path, component })
        .collect::<Vec<_>>();
    let mut resolved = BTreeMap::<String, BTreeMap<PropertyId, UiValue>>::new();

    for (name, value) in unqualified {
        let matches = roots
            .iter()
            .filter_map(|root| {
                root.component
                    .properties
                    .iter()
                    .find(|property| property.name == *name)
                    .map(|property| (*root, property))
            })
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [] => {
                return Err(FvuiError::Lowering(format!(
                    "initial property `{name}` does not match any root component"
                )));
            }
            [(root, property)] => {
                validate_initial_property(root.path, property, value)?;
                resolved
                    .entry(root.path.to_owned())
                    .or_default()
                    .insert(property.id, value.clone());
            }
            _ => {
                let paths = matches
                    .iter()
                    .map(|(root, _)| root.path)
                    .collect::<Vec<_>>()
                    .join("`, `");
                return Err(FvuiError::Lowering(format!(
                    "initial property `{name}` is ambiguous across roots `{paths}`; use a root-scoped property"
                )));
            }
        }
    }

    for ((path, name), value) in scoped {
        let matching_roots = roots
            .iter()
            .filter(|root| root.path == path)
            .copied()
            .collect::<Vec<_>>();
        let root = match matching_roots.as_slice() {
            [] => {
                return Err(FvuiError::Lowering(format!(
                    "initial property `{path}.{name}` names an unknown root component"
                )));
            }
            [root] => *root,
            _ => {
                return Err(FvuiError::Lowering(format!(
                    "initial property `{path}.{name}` names an ambiguous root path"
                )));
            }
        };
        let property = root
            .component
            .properties
            .iter()
            .find(|property| property.name == *name)
            .ok_or_else(|| {
                FvuiError::Lowering(format!(
                    "root component `{path}` has no initial property `{name}`"
                ))
            })?;
        validate_initial_property(path, property, value)?;
        resolved
            .entry(path.clone())
            .or_default()
            .insert(property.id, value.clone());
    }

    for ((path, property_id), value) in generated {
        let root = roots.iter().find(|root| root.path == path).ok_or_else(|| {
            FvuiError::Lowering(format!(
                "generated initial property names an unknown root component `{path}`"
            ))
        })?;
        let property = root
            .component
            .properties
            .iter()
            .find(|property| property.id == *property_id)
            .ok_or_else(|| {
                FvuiError::Lowering(format!(
                    "root component `{path}` has no generated property id {}",
                    property_id.0
                ))
            })?;
        validate_initial_property(path, property, value)?;
        resolved
            .entry(path.clone())
            .or_default()
            .insert(*property_id, value.clone());
    }

    Ok(resolved)
}

fn collect_root_component_paths<'a>(
    document: &'a NormalizedDocument,
    nodes: &'a [NormalizedNode],
    path: &str,
    output: &mut Vec<(String, &'a NormalizedComponent)>,
) -> Result<(), FvuiError> {
    for (index, node) in nodes.iter().enumerate() {
        let segment = node_key(node).unwrap_or_else(|| index.to_string());
        let child_path = format!("{path}/{segment}");
        match node {
            NormalizedNode::Component(instance) => {
                let component = document
                    .components
                    .iter()
                    .find(|component| component.id == instance.component)
                    .ok_or_else(|| {
                        FvuiError::Lowering("missing normalized root component".into())
                    })?;
                output.push((
                    child_path
                        .strip_prefix("ui/")
                        .unwrap_or(&child_path)
                        .to_owned(),
                    component,
                ));
            }
            NormalizedNode::Control(control) => {
                collect_root_component_paths(document, &control.children, &child_path, output)?;
            }
            NormalizedNode::Conditional(conditional) => {
                collect_root_component_paths(
                    document,
                    &conditional.when_true,
                    &format!("{child_path}/true"),
                    output,
                )?;
                collect_root_component_paths(
                    document,
                    &conditional.when_false,
                    &format!("{child_path}/false"),
                    output,
                )?;
            }
            NormalizedNode::ChildrenSlot(_) => {}
        }
    }
    Ok(())
}

fn validate_initial_property(
    root: &str,
    property: &NormalizedProperty,
    value: &UiValue,
) -> Result<(), FvuiError> {
    if !matches!(
        property.direction,
        PropertyDirection::In | PropertyDirection::InOut
    ) {
        return Err(FvuiError::Lowering(format!(
            "initial property `{root}.{}` is not host-writable",
            property.name
        )));
    }
    ensure_value_type(value, &property.ty).map_err(|_| {
        FvuiError::Lowering(format!(
            "initial property `{root}.{}` has the wrong value type",
            property.name
        ))
    })
}

fn component_default_orders(
    document: &NormalizedDocument,
) -> Result<BTreeMap<ComponentId, Vec<usize>>, FvuiError> {
    document
        .components
        .iter()
        .map(|component| component_default_order(component).map(|order| (component.id, order)))
        .collect()
}

fn component_default_order(component: &NormalizedComponent) -> Result<Vec<usize>, FvuiError> {
    let indices = component
        .properties
        .iter()
        .enumerate()
        .map(|(index, property)| (property.id, index))
        .collect::<BTreeMap<_, _>>();
    let mut dependency_counts = vec![0usize; component.properties.len()];
    let mut dependents = vec![Vec::<usize>::new(); component.properties.len()];
    let mut ready = BTreeSet::new();
    let mut default_count = 0usize;

    for (index, property) in component.properties.iter().enumerate() {
        let Some(default) = &property.default else {
            continue;
        };
        default_count += 1;
        for dependency in &default.dependencies {
            let dependency_index = indices.get(dependency).copied().ok_or_else(|| {
                FvuiError::Lowering(format!(
                    "component `{}` default references unknown property #{}",
                    component.name, dependency.0
                ))
            })?;
            if component.properties[dependency_index].default.is_some() {
                dependency_counts[index] += 1;
                dependents[dependency_index].push(index);
            }
        }
        if dependency_counts[index] == 0 {
            ready.insert(index);
        }
    }

    let mut order = Vec::with_capacity(default_count);
    while let Some(index) = ready.pop_first() {
        order.push(index);
        for dependent in &dependents[index] {
            dependency_counts[*dependent] -= 1;
            if dependency_counts[*dependent] == 0 {
                ready.insert(*dependent);
            }
        }
    }

    if order.len() != default_count {
        return Err(FvuiError::Lowering(format!(
            "component `{}` property defaults contain a dependency cycle",
            component.name
        )));
    }
    Ok(order)
}

struct Lowerer<'a> {
    document: Arc<NormalizedDocument>,
    factories: &'a ControlFactoryRegistry,
    initial_properties: BTreeMap<String, BTreeMap<PropertyId, UiValue>>,
    component_default_orders: BTreeMap<ComponentId, Vec<usize>>,
    instances: BTreeMap<ComponentInstanceId, ComponentInstanceState>,
    root_instances: Vec<ComponentInstanceId>,
    instance_paths: BTreeMap<String, ComponentInstanceId>,
    widget_paths: BTreeMap<String, WidgetId>,
    actions: BTreeMap<CommandId, MountedHandler>,
    sync_commands: BTreeMap<CommandId, WidgetId>,
    control_events: BTreeMap<(WidgetId, String), MountedHandler>,
    event_commands: BTreeMap<(WidgetId, String), CommandId>,
    bindings: Vec<RuntimeBinding>,
    equivalences: BTreeMap<PropertyKey, Vec<PropertyKey>>,
    widget_sources: BTreeMap<WidgetId, PropertyKey>,
    models: BTreeMap<ModelId, super::ObservableModel>,
    model_targets: BTreeMap<ModelId, Vec<ModelTarget>>,
    forwards: BTreeMap<(ComponentInstanceId, ActionId), MountedForward>,
    next_instance: u32,
    next_action_command: u32,
    next_sync_command: u32,
    menu_bar: Option<MenuBar>,
    status_line: Option<StatusLine>,
    command_states: Vec<(CommandId, bool)>,
}

impl<'a> Lowerer<'a> {
    fn new(
        document: Arc<NormalizedDocument>,
        factories: &'a ControlFactoryRegistry,
        initial_properties: BTreeMap<String, UiValue>,
        root_properties: BTreeMap<(String, String), UiValue>,
        generated_root_properties: BTreeMap<(String, PropertyId), UiValue>,
        models: BTreeMap<ModelId, super::ObservableModel>,
    ) -> Result<Self, FvuiError> {
        let initial_properties = resolve_initial_properties(
            &document,
            &initial_properties,
            &root_properties,
            &generated_root_properties,
        )?;
        let component_default_orders = component_default_orders(&document)?;
        Ok(Self {
            document,
            factories,
            initial_properties,
            component_default_orders,
            instances: BTreeMap::new(),
            root_instances: Vec::new(),
            instance_paths: BTreeMap::new(),
            widget_paths: BTreeMap::new(),
            actions: BTreeMap::new(),
            sync_commands: BTreeMap::new(),
            control_events: BTreeMap::new(),
            event_commands: BTreeMap::new(),
            bindings: Vec::new(),
            equivalences: BTreeMap::new(),
            widget_sources: BTreeMap::new(),
            models,
            model_targets: BTreeMap::new(),
            forwards: BTreeMap::new(),
            next_instance: 0,
            next_action_command: 0,
            next_sync_command: 0,
            menu_bar: None,
            status_line: None,
            command_states: Vec::new(),
        })
    }

    fn lower(mut self) -> Result<PreparedFvui, FvuiError> {
        let root = self.document.root.clone();
        let widgets = self.lower_nodes(&root, None, "ui", None)?;
        let mut dependencies = BTreeMap::<PropertyKey, Vec<usize>>::new();
        for (index, binding) in self.bindings.iter().enumerate() {
            for property in &binding.expression.dependencies {
                dependencies
                    .entry(PropertyKey {
                        instance: binding.context,
                        property: *property,
                    })
                    .or_default()
                    .push(index);
            }
        }
        Ok(PreparedFvui {
            widgets,
            menu_bar: self.menu_bar,
            status_line: self.status_line,
            command_states: self.command_states,
            mounted: MountedFvui {
                document: self.document,
                instances: self.instances,
                root_instances: self.root_instances,
                instance_paths: self.instance_paths,
                widget_paths: self.widget_paths,
                actions: self.actions,
                sync_commands: self.sync_commands,
                control_events: self.control_events,
                event_commands: self.event_commands,
                bindings: self.bindings,
                dependencies,
                equivalences: self.equivalences,
                widget_sources: self.widget_sources,
                handlers: BTreeMap::new(),
                models: self.models,
                model_targets: self.model_targets,
                forwards: self.forwards,
                factories: self.factories.clone(),
            },
        })
    }

    fn lower_nodes(
        &mut self,
        nodes: &[NormalizedNode],
        instance: Option<ComponentInstanceId>,
        path: &str,
        projection: Option<(&[NormalizedNode], Option<ComponentInstanceId>)>,
    ) -> Result<Vec<WidgetNode>, FvuiError> {
        let mut widgets = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            let segment = node_key(node).unwrap_or_else(|| index.to_string());
            let child_path = format!("{path}/{segment}");
            widgets.extend(self.lower_node(node, instance, &child_path, projection)?);
        }
        Ok(widgets)
    }

    fn lower_node(
        &mut self,
        node: &NormalizedNode,
        instance: Option<ComponentInstanceId>,
        path: &str,
        projection: Option<(&[NormalizedNode], Option<ComponentInstanceId>)>,
    ) -> Result<Vec<WidgetNode>, FvuiError> {
        match node {
            NormalizedNode::Control(control) => Ok(self
                .lower_control(control, instance, path)?
                .map(|widget| *widget)
                .into_iter()
                .collect()),
            NormalizedNode::Component(component) => self.lower_component(component, instance, path),
            NormalizedNode::Conditional(conditional) => {
                self.lower_conditional(conditional, instance, path, projection)
            }
            NormalizedNode::ChildrenSlot(_) => {
                if let Some((projected, projected_instance)) = projection {
                    self.lower_nodes(
                        projected,
                        projected_instance,
                        &format!("{path}/projected"),
                        None,
                    )
                } else {
                    Ok(Vec::new())
                }
            }
        }
    }

    fn lower_conditional(
        &mut self,
        conditional: &NormalizedConditional,
        instance: Option<ComponentInstanceId>,
        path: &str,
        projection: Option<(&[NormalizedNode], Option<ComponentInstanceId>)>,
    ) -> Result<Vec<WidgetNode>, FvuiError> {
        let active = self.eval(&conditional.condition, instance)?.as_bool()?;
        let true_children = self.lower_nodes(
            &conditional.when_true,
            instance,
            &format!("{path}/true"),
            projection,
        )?;
        let false_children = self.lower_nodes(
            &conditional.when_false,
            instance,
            &format!("{path}/false"),
            projection,
        )?;
        let true_page = TabPage::new("").with_child(wrap_children(
            stable_widget_id(&format!("{path}/true/page")),
            true_children,
        ));
        let false_page = TabPage::new("").with_child(wrap_children(
            stable_widget_id(&format!("{path}/false/page")),
            false_children,
        ));
        let mut tab = Tab::with_pages(stable_widget_id(path), vec![true_page, false_page])
            .with_render_mode(TabRenderMode::Headless);
        let _ = tab.set_active_page(usize::from(!active));
        if let Some(instance) = instance
            && !conditional.condition.dependencies.is_empty()
        {
            self.bindings.push(RuntimeBinding {
                context: instance,
                expression: compile_runtime_expression(&conditional.condition),
                target: MutationTarget::Conditional {
                    widget: stable_widget_id(path),
                },
                impact: UpdateImpact::Structure,
                last_value: EvalValue::Value(UiValue::Bool(active)),
            });
        }
        Ok(vec![tab.into()])
    }

    fn lower_component(
        &mut self,
        instance_spec: &NormalizedComponentInstance,
        parent: Option<ComponentInstanceId>,
        path: &str,
    ) -> Result<Vec<WidgetNode>, FvuiError> {
        let component = self
            .document
            .components
            .iter()
            .find(|component| component.id == instance_spec.component)
            .cloned()
            .ok_or_else(|| FvuiError::Lowering("missing normalized component".into()))?;
        let default_order = self
            .component_default_orders
            .get(&component.id)
            .cloned()
            .ok_or_else(|| FvuiError::Lowering("missing component default order".into()))?;
        let instance_id = ComponentInstanceId(self.next_instance);
        self.next_instance += 1;
        let mut properties = component
            .properties
            .iter()
            .map(|property| (property.id, default_value(&property.ty)))
            .collect::<BTreeMap<_, _>>();
        self.instances.insert(
            instance_id,
            ComponentInstanceState {
                component: component.id,
                properties: properties.clone(),
            },
        );
        for property_index in default_order {
            let property = &component.properties[property_index];
            let default = property.default.as_ref().ok_or_else(|| {
                FvuiError::Lowering(
                    "component default order contains a non-default property".into(),
                )
            })?;
            let value = self.eval(default, Some(instance_id))?.into_value()?;
            properties.insert(property.id, value.clone());
            self.instances
                .get_mut(&instance_id)
                .ok_or_else(|| FvuiError::Lowering("missing component instance state".into()))?
                .properties
                .insert(property.id, value);
        }
        for binding in &instance_spec.properties {
            let property = component
                .properties
                .iter()
                .find(|property| property.name == binding.name)
                .ok_or_else(|| FvuiError::Lowering("missing component property".into()))?;
            let value = self.eval(&binding.value, parent)?.into_value()?;
            properties.insert(property.id, value);
        }
        if parent.is_none() {
            let root_path = path.strip_prefix("ui/").unwrap_or(path);
            if let Some(overrides) = self.initial_properties.get(root_path) {
                properties.extend(
                    overrides
                        .iter()
                        .map(|(property, value)| (*property, value.clone())),
                );
            }
            self.root_instances.push(instance_id);
        }
        self.instance_paths.insert(
            path.strip_prefix("ui/").unwrap_or(path).to_string(),
            instance_id,
        );
        self.instances.get_mut(&instance_id).unwrap().properties = properties;
        if let Some(parent) = parent {
            for binding in &instance_spec.properties {
                let property = component
                    .properties
                    .iter()
                    .find(|property| property.name == binding.name)
                    .ok_or_else(|| FvuiError::Lowering("missing component property".into()))?;
                let target = PropertyKey {
                    instance: instance_id,
                    property: property.id,
                };
                let value = self.eval(&binding.value, Some(parent))?;
                if !binding.value.dependencies.is_empty() {
                    self.bindings.push(RuntimeBinding {
                        context: parent,
                        expression: compile_runtime_expression(&binding.value),
                        target: MutationTarget::Component(target),
                        impact: UpdateImpact::Structure,
                        last_value: value,
                    });
                }
                if binding.kind == NormalizedBindingKind::TwoWay
                    && let ExpressionOperation::Property(source) = binding.value.operation
                {
                    let source = PropertyKey {
                        instance: parent,
                        property: source,
                    };
                    self.equivalences.entry(source).or_default().push(target);
                    self.equivalences.entry(target).or_default().push(source);
                }
            }
            for forwarding in &instance_spec.actions {
                self.forwards.insert(
                    (instance_id, forwarding.child_action),
                    MountedForward {
                        parent,
                        handler: forwarding.parent_handler.clone(),
                    },
                );
            }
        }
        self.lower_nodes(
            &component.nodes,
            Some(instance_id),
            path,
            Some((&instance_spec.projected_children, parent)),
        )
    }

    fn lower_control(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        path: &str,
    ) -> Result<Option<Box<WidgetNode>>, FvuiError> {
        let control_name = self
            .document
            .controls
            .iter()
            .find(|value| value.id == control.control_type)
            .map(|value| value.name.clone())
            .ok_or_else(|| FvuiError::Lowering("unknown normalized control id".into()))?;
        let id = stable_widget_id(path);
        if matches!(control_name.as_str(), "Row" | "Column" | "Grid") {
            self.register_control_path_and_events(control, instance, id);
            return match control_name.as_str() {
                "Row" | "Column" => self
                    .lower_linear_layout(control, instance, path, control_name == "Row")
                    .map(Some),
                "Grid" => self.lower_grid_layout(control, instance, path).map(Some),
                _ => unreachable!(),
            };
        }
        let lowers_children_directly = matches!(
            control_name.as_str(),
            "Tabs" | "Notebook" | "MenuBar" | "StatusLine"
        );
        let tab_pages = if matches!(control_name.as_str(), "Tabs" | "Notebook") {
            Some(self.lower_tab_pages(control, instance, path)?)
        } else {
            None
        };
        let children = if lowers_children_directly {
            Vec::new()
        } else {
            self.lower_nodes(&control.children, instance, path, None)?
        };
        self.lower_prepared_control(control, instance, path, children, tab_pages)
    }

    fn lower_prepared_control(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        path: &str,
        children: Vec<WidgetNode>,
        tab_pages: Option<Vec<TabPage>>,
    ) -> Result<Option<Box<WidgetNode>>, FvuiError> {
        let control_type = self
            .document
            .controls
            .iter()
            .find(|value| value.id == control.control_type)
            .cloned()
            .ok_or_else(|| FvuiError::Lowering("unknown normalized control id".into()))?;
        let mut values = BTreeMap::new();
        let mut arrays = BTreeMap::new();
        for binding in &control.properties {
            match self.eval(&binding.value, instance)? {
                EvalValue::Value(value) => {
                    values.insert(binding.name.clone(), value);
                }
                EvalValue::Array(value) => {
                    arrays.insert(binding.name.clone(), value);
                }
            }
        }
        let id = stable_widget_id(path);
        self.register_control_path_and_events(control, instance, id);
        if control_type.custom {
            let factory = self.factories.get(&control_type.name).ok_or_else(|| {
                FvuiError::Lowering(format!("missing native factory `{}`", control_type.name))
            })?;
            if let Some(instance) = instance {
                for binding in &control.properties {
                    if binding.value.dependencies.is_empty() {
                        continue;
                    }
                    if !factory.supports_update(&binding.name) {
                        return Err(FvuiError::Lowering(format!(
                            "custom property `{}.{}` has no retained update adapter",
                            control_type.name, binding.name
                        )));
                    }
                    if binding.kind == NormalizedBindingKind::TwoWay {
                        return Err(FvuiError::Lowering(format!(
                            "custom property `{}.{}` has no two-way read adapter",
                            control_type.name, binding.name
                        )));
                    }
                    self.bindings.push(RuntimeBinding {
                        context: instance,
                        expression: compile_runtime_expression(&binding.value),
                        target: MutationTarget::Custom {
                            widget: id,
                            property: binding.name.clone(),
                            control: control_type.name.clone(),
                        },
                        impact: binding.impact,
                        last_value: self.eval(&binding.value, Some(instance))?,
                    });
                }
            }
            return factory
                .build(id, &values, children)
                .map(Box::new)
                .map(Some)
                .map_err(FvuiError::Lowering);
        }
        let text = value_string(&values, "text").unwrap_or_default();
        let model_id = match values.get("model") {
            Some(UiValue::Model(id)) if self.models.contains_key(id) => Some(*id),
            Some(UiValue::Model(ModelId(0))) => None,
            Some(UiValue::Model(id)) => {
                return Err(FvuiError::Lowering(format!(
                    "missing observable model #{}",
                    id.0
                )));
            }
            _ => None,
        };
        let text_field = value_string(&values, "text_field").unwrap_or_default();
        let items = if matches!(control_type.name.as_str(), "List" | "EditList")
            && let Some(model_id) = model_id
        {
            let model = self.models.get(&model_id).ok_or_else(|| {
                FvuiError::Lowering(format!("missing observable model #{}", model_id.0))
            })?;
            model_texts(&self.document, model, &text_field)?
        } else {
            value_strings(&arrays, "model")
        };
        let selected = value_int(&values, "selected").unwrap_or(0).max(0) as usize;
        let cluster_value = value_int(&values, "selected")
            .unwrap_or(0)
            .clamp(0, i64::from(u32::MAX)) as u32;
        let min = value_int(&values, "minimum")
            .unwrap_or(0)
            .clamp(0, u32::MAX as i64) as u32;
        let max = value_int(&values, "maximum")
            .unwrap_or(100)
            .clamp(0, u32::MAX as i64) as u32;
        let current = value_int(&values, "value")
            .unwrap_or(min as i64)
            .clamp(0, u32::MAX as i64) as u32;
        let command = self.command_for(control, instance, Some(id));
        if command != CommandId::new(0) {
            let enabled = !matches!(values.get("enabled"), Some(UiValue::Bool(false)));
            self.command_states.push((command, enabled));
        }
        if let Some(instance) = instance {
            for binding in &control.properties {
                if binding.value.dependencies.is_empty() {
                    continue;
                }
                let target = match (control_type.name.as_str(), binding.name.as_str()) {
                    ("List" | "EditList", "model") => MutationTarget::Model {
                        widget: id,
                        text_field: text_field.clone(),
                        kind: ModelTargetKind::List,
                    },
                    ("Tree", "model") => MutationTarget::Model {
                        widget: id,
                        text_field: text_field.clone(),
                        kind: ModelTargetKind::Tree,
                    },
                    _ if supports_control_mutation(&control_type.name, &binding.name) => {
                        MutationTarget::Control {
                            widget: id,
                            property: binding.name.clone(),
                            control: control_type.name.clone(),
                            command,
                        }
                    }
                    _ => continue,
                };
                self.bindings.push(RuntimeBinding {
                    context: instance,
                    expression: compile_runtime_expression(&binding.value),
                    target,
                    impact: binding.impact,
                    last_value: self.eval(&binding.value, Some(instance))?,
                });
                if binding.kind == NormalizedBindingKind::TwoWay
                    && let ExpressionOperation::Property(property) = binding.value.operation
                {
                    self.widget_sources
                        .insert(id, PropertyKey { instance, property });
                }
            }
        }
        if let Some(model_id) = model_id {
            let kind = match control_type.name.as_str() {
                "List" | "EditList" => Some(ModelTargetKind::List),
                "Tree" => Some(ModelTargetKind::Tree),
                _ => None,
            };
            if let Some(kind) = kind {
                self.model_targets
                    .entry(model_id)
                    .or_default()
                    .push(ModelTarget {
                        widget: id,
                        text_field: text_field.clone(),
                        kind,
                    });
            }
        }
        let sync_command = (control_type.name == "CheckGroup"
            && self.widget_sources.contains_key(&id))
        .then(|| self.sync_command_for(id));
        let widget = match control_type.name.as_str() {
            "BorderBox" | "Section" => {
                let mut container = match control_type.name.as_str() {
                    "BorderBox" => BorderBox::bordered(
                        id,
                        border_style(&values).unwrap_or(BorderBoxBorder::DoubleBorder),
                    ),
                    "Section" => BorderBox::bordered(id, BorderBoxBorder::SingleBorder),
                    _ => unreachable!(),
                };
                container = container
                    .with_spacing(nonnegative_u16(
                        value_int(&values, "gap").unwrap_or(0),
                        "gap",
                    )?)
                    .with_padding(LayoutInsets::all(nonnegative_u16(
                        value_int(&values, "padding").unwrap_or(0),
                        "padding",
                    )?));
                for child in children {
                    container.push_child(child);
                }
                container.into()
            }
            "Spacer" => BorderBox::bordered(id, BorderBoxBorder::None).into(),
            "Window" => {
                let mut window =
                    Window::responsive(id, value_string(&values, "title").unwrap_or_default())
                        .with_width_policy(shell_axis_policy(&values, "width")?)
                        .with_height_policy(shell_axis_policy(&values, "height")?)
                        .with_viewport_margin(LayoutInsets::all(nonnegative_u16(
                            value_int(&values, "viewport_margin").unwrap_or(1),
                            "viewport_margin",
                        )?))
                        .with_resizable(value_bool(&values, "resizable").unwrap_or(true));
                for child in children {
                    window.push_child(child);
                }
                window.into()
            }
            "Dialog" => {
                let mut dialog =
                    Dialog::responsive(id, value_string(&values, "title").unwrap_or_default())
                        .with_width_policy(shell_axis_policy(&values, "width")?)
                        .with_height_policy(shell_axis_policy(&values, "height")?)
                        .with_viewport_margin(LayoutInsets::all(nonnegative_u16(
                            value_int(&values, "viewport_margin").unwrap_or(1),
                            "viewport_margin",
                        )?))
                        .with_resizable(value_bool(&values, "resizable").unwrap_or(true));
                for child in children {
                    dialog.push_child(child);
                }
                dialog.into()
            }
            "Text" => StaticText::new(id, text).into(),
            "Label" => Label::new(id, text).into(),
            "ParamText" => {
                ParamText::new(id, value_string(&values, "template").unwrap_or_default()).into()
            }
            "ColoredText" => ColoredText::new(id, text, 0).into(),
            "Indicator" => StaticText::new(id, text).into(),
            "Button" => Button::new(id, text, command).into(),
            "BrowseButton" => BrowseButton::new(id, text, command, id).into(),
            "CommandIcon" => CommandIcon::new(id, text, command).into(),
            "TextInput" => InputLine::new(
                id,
                usize::try_from(value_int(&values, "maximum").unwrap_or(255).max(0))
                    .unwrap_or(usize::MAX),
            )
            .with_text(value_string(&values, "value").unwrap_or_default())
            .into(),
            "IntegerInput" => IntegerInput::new(
                id,
                32,
                value_int(&values, "minimum")
                    .unwrap_or(i64::from(i32::MIN))
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                value_int(&values, "maximum")
                    .unwrap_or(i64::from(i32::MAX))
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            )
            .with_value(
                value_int(&values, "value")
                    .unwrap_or(0)
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            )
            .into(),
            "BrowseInput" => BrowseInputLine::new(id, 255, 0)
                .with_text(value_string(&values, "value").unwrap_or_default())
                .into(),
            "FilterInput" => FilterInput::new(id, 255)
                .with_text(value_string(&values, "value").unwrap_or_default())
                .into(),
            "DropDown" => DropDown::new(id, items).with_selected(selected).into(),
            "HistoryTrigger" => History::new(id, id, 0).into(),
            "RadioGroup" => RadioButtons::new(id, items).with_selected(selected).into(),
            "CheckGroup" => match sync_command {
                Some(command) => {
                    CommandCheckBoxes::new(id, items.into_iter().map(|item| (item, command)))
                        .with_checked_mask(cluster_value)
                        .into()
                }
                None => CheckBoxes::new(id, items)
                    .with_checked_mask(cluster_value)
                    .into(),
            },
            "MultiCheckGroup" => MultiCheckBoxes::new(id, items, 1, " X")
                .with_value(cluster_value)
                .into(),
            "CommandRadioGroup" => {
                CommandRadioButtons::new(id, items.into_iter().map(|item| (item, command))).into()
            }
            "CommandCheckGroup" => {
                CommandCheckBoxes::new(id, items.into_iter().map(|item| (item, command))).into()
            }
            "Editor" => Editor::new(id, value_string(&values, "text").unwrap_or_default()).into(),
            "FileEditor" => {
                FileEditor::new(id, value_string(&values, "text").unwrap_or_default()).into()
            }
            "EditorWindow" => {
                EditWindow::new(id, value_string(&values, "title").unwrap_or_default(), "").into()
            }
            "List" => ListBox::new(id, items).with_selected(selected).into(),
            "EditList" => EditableListBox::new(id, items)
                .with_selected(selected)
                .into(),
            "Tree" => {
                let root = if let Some(model_id) = model_id {
                    model_tree(
                        &self.document,
                        self.models.get(&model_id).ok_or_else(|| {
                            FvuiError::Lowering(format!("missing observable model #{}", model_id.0))
                        })?,
                        &text_field,
                    )?
                } else {
                    TreeViewNode::new("root")
                };
                TreeView::new(id, root).into()
            }
            "Progress" => ProgressBar::new(id, min, max).with_position(current).into(),
            "Gauge" => Gauge::new(id, min, max).with_current(current).into(),
            "PercentGauge" => PercentGauge::new(id, min, max).with_current(current).into(),
            "BarGauge" => BarGauge::new(id, min, max).with_current(current).into(),
            "ArrowGauge" => ArrowGauge::new(id, min, max, false)
                .with_current(current)
                .into(),
            "SpinnerGauge" => SpinnerGauge::new(id).with_current(current).into(),
            "ScrollArea" => {
                let mut area = ScrollArea::new(id);
                for child in children {
                    area.push_child(child);
                }
                area.into()
            }
            "Scroller" => Scroller::new(id, text).into(),
            "Tabs" | "Notebook" => {
                let mode = if control_type.name == "Notebook" {
                    TabRenderMode::Headless
                } else {
                    TabRenderMode::Wide
                };
                Tab::with_pages(
                    id,
                    tab_pages
                        .ok_or_else(|| FvuiError::Lowering("tab pages were not prepared".into()))?,
                )
                .with_render_mode(mode)
                .into()
            }
            "TabPage" => wrap_children(id, children),
            "MenuBar" => {
                self.menu_bar = Some(MenuBar::new(self.lower_menu_items(control, instance)?));
                return Ok(None);
            }
            "StatusLine" => {
                let items = self.lower_status_items(control, instance)?;
                self.status_line =
                    Some(StatusLine::new().with_def(StatusDef::new(0, u32::MAX, items)));
                return Ok(None);
            }
            "Menu" | "MenuItem" | "StatusItem" => return Ok(None),
            "StatusText" => StatusText::new(id, CommandId::new(0), text).into(),
            "AppStatusText" => AppStatusText::new(id, CommandId::new(0), text).into(),
            "Clock" => ClockView::new(id).into(),
            other => {
                return Err(FvuiError::Lowering(format!(
                    "no standard adapter for `{other}`"
                )));
            }
        };
        Ok(Some(Box::new(widget)))
    }

    fn lower_tab_pages(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        path: &str,
    ) -> Result<Vec<TabPage>, FvuiError> {
        control
            .children
            .iter()
            .enumerate()
            .map(|(index, page)| {
                let (title, page_nodes) = match page {
                    NormalizedNode::Control(page) => {
                        let title = page
                            .properties
                            .iter()
                            .find(|binding| binding.name == "title")
                            .and_then(|binding| self.eval(&binding.value, instance).ok())
                            .and_then(|value| value.into_value().ok())
                            .and_then(|value| match value {
                                UiValue::String(value) => Some(value),
                                _ => None,
                            })
                            .unwrap_or_default();
                        (title, page.children.clone())
                    }
                    _ => (String::new(), Vec::new()),
                };
                let child_widgets =
                    self.lower_nodes(&page_nodes, instance, &format!("{path}/page{index}"), None)?;
                Ok(TabPage::new(title).with_child(wrap_children(
                    stable_widget_id(&format!("{path}/page{index}/body")),
                    child_widgets,
                )))
            })
            .collect()
    }

    fn register_control_path_and_events(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        id: WidgetId,
    ) {
        if let (Some(instance), Some(key)) = (instance, control.key.as_ref())
            && let Some(instance_path) = self
                .instance_paths
                .iter()
                .find_map(|(path, candidate)| (*candidate == instance).then_some(path.as_str()))
        {
            self.widget_paths
                .insert(format!("{instance_path}.{key}"), id);
        }
        if let Some(instance) = instance {
            for event in &control.events {
                self.control_events.insert(
                    (id, event.name.clone()),
                    MountedHandler {
                        instance: Some(instance),
                        handler: event.handler.clone(),
                    },
                );
            }
        }
    }

    fn lower_linear_layout(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        path: &str,
        row: bool,
    ) -> Result<Box<WidgetNode>, FvuiError> {
        let mut container = if row {
            BorderBox::row(stable_widget_id(path))
        } else {
            BorderBox::column(stable_widget_id(path))
        };
        let values = self.control_values(control, instance)?.0;
        container = container
            .with_spacing(nonnegative_u16(
                value_int(&values, "gap").unwrap_or(0),
                "gap",
            )?)
            .with_padding(LayoutInsets::all(nonnegative_u16(
                value_int(&values, "padding").unwrap_or(0),
                "padding",
            )?))
            .with_cross_alignment(layout_alignment(&values).unwrap_or(LayoutAlignment::Stretch));

        for (index, child) in control.children.iter().enumerate() {
            let segment = node_key(child).unwrap_or_else(|| index.to_string());
            let child_path = format!("{path}/{segment}");
            if let NormalizedNode::Control(spacer) = child
                && self.control_name(spacer.control_type) == Some("Spacer")
            {
                let spacer_values = self.control_values(spacer, instance)?.0;
                let size = nonnegative_u16(value_int(&spacer_values, "size").unwrap_or(0), "size")?;
                let minimum =
                    nonnegative_u16(value_int(&spacer_values, "minimum").unwrap_or(0), "minimum")?;
                let weight =
                    nonnegative_u16(value_int(&spacer_values, "weight").unwrap_or(0), "weight")?;
                if weight == 0 {
                    container.push_fixed_spacer(stable_widget_id(&child_path), size.max(minimum));
                } else {
                    container.push_weighted_spacer(
                        stable_widget_id(&child_path),
                        minimum.max(size),
                        weight,
                    );
                }
                continue;
            }
            let lowering_parent = if node_key(child).is_some() {
                path.to_string()
            } else {
                format!("{path}/{index}")
            };
            let options = self.layout_options_for_node(child, instance)?;
            for widget in self.lower_nodes(
                std::slice::from_ref(child),
                instance,
                &lowering_parent,
                None,
            )? {
                self.register_layout_bindings(
                    child,
                    instance,
                    stable_widget_id(path),
                    widget.id(),
                )?;
                container.push_layout_child(widget, options);
            }
        }
        Ok(Box::new(container.into()))
    }

    fn lower_grid_layout(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        path: &str,
    ) -> Result<Box<WidgetNode>, FvuiError> {
        let values = self.control_values(control, instance)?.0;
        let columns =
            nonnegative_u16(value_int(&values, "columns").unwrap_or(1), "columns")?.max(1);
        let mut container = BorderBox::grid(stable_widget_id(path), columns)
            .with_spacing(nonnegative_u16(
                value_int(&values, "gap").unwrap_or(0),
                "gap",
            )?)
            .with_padding(LayoutInsets::all(nonnegative_u16(
                value_int(&values, "padding").unwrap_or(0),
                "padding",
            )?));
        for (index, child) in control.children.iter().enumerate() {
            let options = self.layout_options_for_node(child, instance)?;
            let lowering_parent = if node_key(child).is_some() {
                path.to_string()
            } else {
                format!("{path}/{index}")
            };
            for widget in self.lower_nodes(
                std::slice::from_ref(child),
                instance,
                &lowering_parent,
                None,
            )? {
                self.register_layout_bindings(
                    child,
                    instance,
                    stable_widget_id(path),
                    widget.id(),
                )?;
                container.push_layout_child(widget, options);
            }
        }
        Ok(Box::new(container.into()))
    }

    fn layout_options_for_node(
        &self,
        node: &NormalizedNode,
        instance: Option<ComponentInstanceId>,
    ) -> Result<LayoutChildOptions, FvuiError> {
        let NormalizedNode::Control(control) = node else {
            return Ok(LayoutChildOptions::default());
        };
        let values = self.control_values(control, instance)?.0;
        layout_child_options(&values)
    }

    fn register_layout_bindings(
        &mut self,
        node: &NormalizedNode,
        instance: Option<ComponentInstanceId>,
        container: WidgetId,
        child: WidgetId,
    ) -> Result<(), FvuiError> {
        let (NormalizedNode::Control(control), Some(instance)) = (node, instance) else {
            return Ok(());
        };
        let properties = control
            .properties
            .iter()
            .filter(|binding| is_layout_child_property(&binding.name))
            .map(|binding| {
                (
                    binding.name.clone(),
                    compile_runtime_expression(&binding.value),
                )
            })
            .collect::<Vec<_>>();
        if properties.is_empty() {
            return Ok(());
        }
        for binding in control.properties.iter().filter(|binding| {
            is_layout_child_property(&binding.name) && !binding.value.dependencies.is_empty()
        }) {
            self.bindings.push(RuntimeBinding {
                context: instance,
                expression: compile_runtime_expression(&binding.value),
                target: MutationTarget::LayoutChild {
                    container,
                    child,
                    properties: properties.clone(),
                },
                impact: binding.impact,
                last_value: self.eval(&binding.value, Some(instance))?,
            });
        }
        Ok(())
    }

    fn control_values(
        &self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
    ) -> Result<(ControlValues, ControlArrays), FvuiError> {
        let mut values = BTreeMap::new();
        let mut arrays = BTreeMap::new();
        for binding in &control.properties {
            match self.eval(&binding.value, instance)? {
                EvalValue::Value(value) => {
                    values.insert(binding.name.clone(), value);
                }
                EvalValue::Array(value) => {
                    arrays.insert(binding.name.clone(), value);
                }
            }
        }
        Ok((values, arrays))
    }

    fn control_name(&self, id: super::ControlTypeId) -> Option<&str> {
        self.document
            .controls
            .iter()
            .find(|control| control.id == id)
            .map(|control| control.name.as_str())
    }

    fn lower_menu_items(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
    ) -> Result<Vec<MenuItem>, FvuiError> {
        control
            .children
            .iter()
            .filter_map(|node| {
                let NormalizedNode::Control(child) = node else {
                    return None;
                };
                let name = self
                    .document
                    .controls
                    .iter()
                    .find(|value| value.id == child.control_type)?
                    .name
                    .as_str();
                let text = self
                    .binding_string(child, "text", instance)
                    .unwrap_or_default();
                Some(if name == "Menu" {
                    self.lower_menu_items(child, instance)
                        .map(|items| MenuItem::submenu(text, 0, items))
                } else {
                    Ok(MenuItem::new(
                        text,
                        self.command_for(child, instance, None),
                        0,
                    ))
                })
            })
            .collect()
    }

    fn lower_status_items(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
    ) -> Result<Vec<StatusItem>, FvuiError> {
        Ok(control
            .children
            .iter()
            .filter_map(|node| {
                let NormalizedNode::Control(child) = node else {
                    return None;
                };
                Some(StatusItem::new(
                    self.binding_string(child, "text", instance)
                        .unwrap_or_default(),
                    KeyEvent::char('\0'),
                    self.command_for(child, instance, None),
                ))
            })
            .collect())
    }

    fn binding_string(
        &self,
        control: &NormalizedControl,
        name: &str,
        instance: Option<ComponentInstanceId>,
    ) -> Option<String> {
        let binding = control
            .properties
            .iter()
            .find(|binding| binding.name == name)?;
        self.eval(&binding.value, instance)
            .ok()?
            .into_value()
            .ok()
            .and_then(|value| match value {
                UiValue::String(value) => Some(value),
                _ => None,
            })
    }

    fn command_for(
        &mut self,
        control: &NormalizedControl,
        instance: Option<ComponentInstanceId>,
        widget: Option<WidgetId>,
    ) -> CommandId {
        let Some(event) = control
            .events
            .iter()
            .find(|event| event.name == "activated")
        else {
            return CommandId::new(0);
        };
        let command = CommandId::new(ACTION_COMMAND_BASE.saturating_add(self.next_action_command));
        self.next_action_command = self.next_action_command.saturating_add(1);
        self.actions.insert(
            command,
            MountedHandler {
                instance,
                handler: event.handler.clone(),
            },
        );
        if let Some(widget) = widget {
            self.event_commands
                .insert((widget, event.name.clone()), command);
        }
        command
    }

    fn sync_command_for(&mut self, widget: WidgetId) -> CommandId {
        let command = CommandId::new(SYNC_COMMAND_BASE.saturating_add(self.next_sync_command));
        self.next_sync_command = self.next_sync_command.saturating_add(1);
        self.sync_commands.insert(command, widget);
        command
    }

    fn eval(
        &self,
        expression: &NormalizedExpression,
        instance: Option<ComponentInstanceId>,
    ) -> Result<EvalValue, FvuiError> {
        eval_expression(
            &self.document,
            &self.models,
            &self.instances,
            expression,
            instance,
        )
    }
}

fn eval_expression(
    document: &NormalizedDocument,
    models: &BTreeMap<ModelId, super::ObservableModel>,
    instances: &BTreeMap<ComponentInstanceId, ComponentInstanceState>,
    expression: &NormalizedExpression,
    instance: Option<ComponentInstanceId>,
) -> Result<EvalValue, FvuiError> {
    match &expression.operation {
        ExpressionOperation::Constant(value) => Ok(EvalValue::Value(value.clone())),
        ExpressionOperation::Array(values) => values
            .iter()
            .map(|value| eval_expression(document, models, instances, value, instance))
            .collect::<Result<Vec<_>, _>>()
            .map(EvalValue::Array),
        ExpressionOperation::Property(property) => instances
            .get(&instance.ok_or_else(|| {
                FvuiError::Lowering("property reference outside component instance".into())
            })?)
            .and_then(|state| state.properties.get(property))
            .cloned()
            .map(EvalValue::Value)
            .ok_or_else(|| FvuiError::Lowering(format!("uninitialized property #{}", property.0))),
        ExpressionOperation::EnumVariant { ty, variant } => Ok(EvalValue::Value(UiValue::Enum {
            ty: *ty,
            variant: *variant,
        })),
        ExpressionOperation::Unary { operator, value } => {
            let value =
                eval_expression(document, models, instances, value, instance)?.into_value()?;
            match operator {
                super::UnaryOperator::Not => Ok(EvalValue::Value(UiValue::Bool(!as_bool(&value)?))),
                super::UnaryOperator::Negate => value
                    .checked_negate()
                    .map(EvalValue::Value)
                    .map_err(|error| FvuiError::Lowering(error.to_string())),
            }
        }
        ExpressionOperation::Binary {
            operator,
            left,
            right,
        } => {
            let left =
                eval_expression(document, models, instances, left, instance)?.into_value()?;
            let right =
                eval_expression(document, models, instances, right, instance)?.into_value()?;
            eval_binary(*operator, left, right).map(EvalValue::Value)
        }
        ExpressionOperation::Conditional {
            condition,
            when_true,
            when_false,
        } => {
            if eval_expression(document, models, instances, condition, instance)?.as_bool()? {
                eval_expression(document, models, instances, when_true, instance)
            } else {
                eval_expression(document, models, instances, when_false, instance)
            }
        }
        ExpressionOperation::Builtin { name, arguments } => {
            let values = arguments
                .iter()
                .map(|value| eval_expression(document, models, instances, value, instance))
                .collect::<Result<Vec<_>, _>>()?;
            eval_builtin(document, models, name, values)
        }
        ExpressionOperation::Error => Err(FvuiError::Lowering(
            "cannot evaluate erroneous expression".into(),
        )),
    }
}

fn compile_runtime_expression(expression: &NormalizedExpression) -> RuntimeExpression {
    let mut operations = Vec::new();
    append_runtime_operations(expression, &mut operations);
    RuntimeExpression {
        operations,
        dependencies: expression.dependencies.clone(),
    }
}

fn append_runtime_operations(
    expression: &NormalizedExpression,
    operations: &mut Vec<RuntimeOperation>,
) {
    match &expression.operation {
        ExpressionOperation::Constant(value) => {
            operations.push(RuntimeOperation::Value(value.clone()));
        }
        ExpressionOperation::Array(values) => {
            for value in values {
                append_runtime_operations(value, operations);
            }
            operations.push(RuntimeOperation::Array(values.len()));
        }
        ExpressionOperation::Property(property) => {
            operations.push(RuntimeOperation::Property(*property));
        }
        ExpressionOperation::EnumVariant { ty, variant } => {
            operations.push(RuntimeOperation::Value(UiValue::Enum {
                ty: *ty,
                variant: *variant,
            }));
        }
        ExpressionOperation::Unary { operator, value } => {
            append_runtime_operations(value, operations);
            operations.push(RuntimeOperation::Unary(*operator));
        }
        ExpressionOperation::Binary {
            operator,
            left,
            right,
        } => {
            append_runtime_operations(left, operations);
            append_runtime_operations(right, operations);
            operations.push(RuntimeOperation::Binary(*operator));
        }
        ExpressionOperation::Conditional {
            condition,
            when_true,
            when_false,
        } => {
            append_runtime_operations(condition, operations);
            let jump_false = operations.len();
            operations.push(RuntimeOperation::JumpIfFalse(usize::MAX));
            append_runtime_operations(when_true, operations);
            let jump_end = operations.len();
            operations.push(RuntimeOperation::Jump(usize::MAX));
            let false_start = operations.len();
            append_runtime_operations(when_false, operations);
            let end = operations.len();
            operations[jump_false] = RuntimeOperation::JumpIfFalse(false_start);
            operations[jump_end] = RuntimeOperation::Jump(end);
        }
        ExpressionOperation::Builtin { name, arguments } => {
            for argument in arguments {
                append_runtime_operations(argument, operations);
            }
            let builtin = match name.as_str() {
                "string" => RuntimeBuiltin::String,
                "int" => RuntimeBuiltin::Int,
                "length" => RuntimeBuiltin::Length,
                "min" => RuntimeBuiltin::Min,
                "max" => RuntimeBuiltin::Max,
                "clamp" => RuntimeBuiltin::Clamp,
                "format" => RuntimeBuiltin::Format,
                "index" => RuntimeBuiltin::Index,
                name if name.starts_with("field:") => RuntimeBuiltin::Field(
                    name.strip_prefix("field:").unwrap_or_default().to_string(),
                ),
                _ => RuntimeBuiltin::Unknown,
            };
            operations.push(RuntimeOperation::Builtin(builtin, arguments.len()));
        }
        ExpressionOperation::Error => {
            operations.push(RuntimeOperation::Builtin(RuntimeBuiltin::Unknown, 0))
        }
    }
}

fn eval_runtime_expression(
    document: &NormalizedDocument,
    models: &BTreeMap<ModelId, super::ObservableModel>,
    instances: &BTreeMap<ComponentInstanceId, ComponentInstanceState>,
    properties: &BTreeMap<PropertyKey, UiValue>,
    expression: &RuntimeExpression,
    instance: ComponentInstanceId,
) -> Result<EvalValue, FvuiError> {
    let mut stack = Vec::<EvalValue>::with_capacity(expression.operations.len().min(16));
    let mut program_counter = 0usize;
    while program_counter < expression.operations.len() {
        let operation = &expression.operations[program_counter];
        match operation {
            RuntimeOperation::Value(value) => stack.push(EvalValue::Value(value.clone())),
            RuntimeOperation::Property(property) => {
                let key = PropertyKey {
                    instance,
                    property: *property,
                };
                let value = properties
                    .get(&key)
                    .or_else(|| {
                        instances
                            .get(&instance)
                            .and_then(|state| state.properties.get(property))
                    })
                    .cloned()
                    .ok_or_else(|| {
                        FvuiError::Lowering(format!("uninitialized property #{}", property.0))
                    })?;
                stack.push(EvalValue::Value(value));
            }
            RuntimeOperation::Array(count) => {
                if stack.len() < *count {
                    return Err(FvuiError::Lowering(
                        "invalid runtime expression stack".into(),
                    ));
                }
                let start = stack.len() - *count;
                let values = stack.drain(start..).collect();
                stack.push(EvalValue::Array(values));
            }
            RuntimeOperation::Unary(operator) => {
                let value = stack
                    .pop()
                    .ok_or_else(|| FvuiError::Lowering("invalid unary expression".into()))?
                    .into_value()?;
                let value = match operator {
                    super::UnaryOperator::Not => UiValue::Bool(!as_bool(&value)?),
                    super::UnaryOperator::Negate => value
                        .checked_negate()
                        .map_err(|error| FvuiError::Lowering(error.to_string()))?,
                };
                stack.push(EvalValue::Value(value));
            }
            RuntimeOperation::Binary(operator) => {
                let right = stack
                    .pop()
                    .ok_or_else(|| FvuiError::Lowering("missing binary operand".into()))?
                    .into_value()?;
                let left = stack
                    .pop()
                    .ok_or_else(|| FvuiError::Lowering("missing binary operand".into()))?
                    .into_value()?;
                stack.push(EvalValue::Value(eval_binary(*operator, left, right)?));
            }
            RuntimeOperation::JumpIfFalse(target) => {
                let condition = stack
                    .pop()
                    .ok_or_else(|| FvuiError::Lowering("missing condition".into()))?
                    .as_bool()?;
                if !condition {
                    program_counter = *target;
                    continue;
                }
            }
            RuntimeOperation::Jump(target) => {
                program_counter = *target;
                continue;
            }
            RuntimeOperation::Builtin(builtin, count) => {
                if stack.len() < *count {
                    return Err(FvuiError::Lowering("invalid builtin expression".into()));
                }
                let start = stack.len() - *count;
                let arguments = stack.drain(start..).collect();
                let name = match builtin {
                    RuntimeBuiltin::String => "string".to_string(),
                    RuntimeBuiltin::Int => "int".to_string(),
                    RuntimeBuiltin::Length => "length".to_string(),
                    RuntimeBuiltin::Min => "min".to_string(),
                    RuntimeBuiltin::Max => "max".to_string(),
                    RuntimeBuiltin::Clamp => "clamp".to_string(),
                    RuntimeBuiltin::Format => "format".to_string(),
                    RuntimeBuiltin::Index => "index".to_string(),
                    RuntimeBuiltin::Field(field) => format!("field:{field}"),
                    RuntimeBuiltin::Unknown => "<unknown>".to_string(),
                };
                stack.push(eval_builtin(document, models, &name, arguments)?);
            }
        }
        program_counter += 1;
    }
    if stack.len() == 1 {
        Ok(stack.pop().unwrap())
    } else {
        Err(FvuiError::Lowering(
            "runtime expression left an invalid stack".into(),
        ))
    }
}

impl EvalValue {
    fn into_value(self) -> Result<UiValue, FvuiError> {
        match self {
            Self::Value(value) => Ok(value),
            Self::Array(_) => Err(FvuiError::Lowering(
                "array is not a component property value".into(),
            )),
        }
    }

    fn as_bool(&self) -> Result<bool, FvuiError> {
        match self {
            Self::Value(UiValue::Bool(value)) => Ok(*value),
            _ => Err(FvuiError::Lowering("expected bool value".into())),
        }
    }
}

fn node_key(node: &NormalizedNode) -> Option<String> {
    match node {
        NormalizedNode::Control(control) => control.key.clone(),
        NormalizedNode::Component(component) => component.key.clone(),
        NormalizedNode::Conditional(_) | NormalizedNode::ChildrenSlot(_) => None,
    }
}

fn stable_widget_id(path: &str) -> WidgetId {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in path.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    WidgetId::new(hash.max(1))
}

fn supports_control_mutation(control: &str, property: &str) -> bool {
    matches!(
        (control, property),
        ("Window" | "Dialog", "title")
            | ("Text", "text")
            | (
                "Button" | "BrowseButton" | "CommandIcon",
                "text" | "enabled"
            )
            | ("TextInput" | "BrowseInput" | "FilterInput", "value")
            | ("IntegerInput", "value")
            | (
                "DropDown" | "RadioGroup" | "CheckGroup" | "MultiCheckGroup" | "List" | "EditList",
                "selected"
            )
            | ("Editor" | "FileEditor", "text")
            | ("Progress", "value")
            | (
                "Gauge" | "PercentGauge" | "BarGauge" | "ArrowGauge" | "SpinnerGauge",
                "value"
            )
            | ("Tabs" | "Notebook", "active")
    )
}

fn is_layout_child_property(property: &str) -> bool {
    matches!(
        property,
        "visible"
            | "width"
            | "height"
            | "min_width"
            | "max_width"
            | "min_height"
            | "max_height"
            | "width_stretch"
            | "height_stretch"
            | "grid_row"
            | "grid_column"
            | "row_span"
            | "column_span"
    )
}

fn ensure_retained_target(
    root: &Root,
    widget: WidgetId,
    probe: RetainedMutationProbe,
    description: &str,
) -> Result<(), FvuiError> {
    if root.accepts_retained_mutation(widget, probe) {
        Ok(())
    } else {
        Err(FvuiError::Lowering(format!(
            "{description} target rejected its value"
        )))
    }
}

fn prepare_control_value(
    root: &Root,
    widget: WidgetId,
    control: &str,
    property: &str,
    command: CommandId,
    value: UiValue,
) -> Result<PreparedMutation, FvuiError> {
    let mutation = match (control, property, value) {
        ("Window" | "Dialog", "title", UiValue::String(value)) => {
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::WindowTitle,
                "window title",
            )?;
            PreparedMutation::WindowTitle { widget, value }
        }
        ("Text", "text", UiValue::String(value)) => {
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::StaticText,
                "static text",
            )?;
            PreparedMutation::StaticText { widget, value }
        }
        ("Button" | "BrowseButton" | "CommandIcon", "text", UiValue::String(value)) => {
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::ButtonLabel,
                "button label",
            )?;
            PreparedMutation::ButtonLabel { widget, value }
        }
        ("Button" | "BrowseButton" | "CommandIcon", "enabled", UiValue::Bool(value)) => {
            if command == CommandId::new(0) {
                return Err(FvuiError::Lowering(format!(
                    "retained target `{control}.{property}` rejected its value"
                )));
            }
            PreparedMutation::CommandEnabled { command, value }
        }
        ("TextInput" | "BrowseInput" | "FilterInput", "value", UiValue::String(value)) => {
            ensure_retained_target(root, widget, RetainedMutationProbe::InputText, "input")?;
            PreparedMutation::InputText { widget, value }
        }
        ("IntegerInput", "value", UiValue::Int(value)) => {
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::InputText,
                "integer input",
            )?;
            PreparedMutation::InputText {
                widget,
                value: value.to_string(),
            }
        }
        ("Editor" | "FileEditor", "text", UiValue::String(value)) => {
            ensure_retained_target(root, widget, RetainedMutationProbe::InputText, "editor")?;
            PreparedMutation::InputText { widget, value }
        }
        ("DropDown", "selected", UiValue::Int(value)) => {
            let value = usize::try_from(value).map_err(|_| {
                FvuiError::Lowering("dropdown selection is outside the supported range".into())
            })?;
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::DropDownSelection(value),
                "dropdown",
            )?;
            PreparedMutation::DropDownSelection { widget, value }
        }
        ("RadioGroup", "selected", UiValue::Int(value)) => {
            let selected = usize::try_from(value).map_err(|_| {
                FvuiError::Lowering("radio selection is outside the supported range".into())
            })?;
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::RadioSelection(selected),
                "radio group",
            )?;
            PreparedMutation::ClusterValue {
                widget,
                value: u32::try_from(selected).map_err(|_| {
                    FvuiError::Lowering("radio selection is outside the supported range".into())
                })?,
            }
        }
        ("CheckGroup" | "MultiCheckGroup", "selected", UiValue::Int(value)) => {
            let value = u32::try_from(value).map_err(|_| {
                FvuiError::Lowering("cluster value is outside the supported range".into())
            })?;
            ensure_retained_target(root, widget, RetainedMutationProbe::ClusterValue, "cluster")?;
            PreparedMutation::ClusterValue { widget, value }
        }
        ("List" | "EditList", "selected", UiValue::Int(value)) => {
            let value = usize::try_from(value).map_err(|_| {
                FvuiError::Lowering("list selection is outside the supported range".into())
            })?;
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::ListSelection(value),
                "list",
            )?;
            PreparedMutation::ListSelection { widget, value }
        }
        ("Progress", "value", UiValue::Int(value)) => {
            let value = u32::try_from(value).map_err(|_| {
                FvuiError::Lowering("progress value is outside the supported range".into())
            })?;
            ensure_retained_target(
                root,
                widget,
                RetainedMutationProbe::ProgressValue,
                "progress",
            )?;
            PreparedMutation::ProgressValue { widget, value }
        }
        (
            "Gauge" | "PercentGauge" | "BarGauge" | "ArrowGauge" | "SpinnerGauge",
            "value",
            UiValue::Int(value),
        ) => {
            let value = u32::try_from(value).map_err(|_| {
                FvuiError::Lowering("gauge value is outside the supported range".into())
            })?;
            ensure_retained_target(root, widget, RetainedMutationProbe::GaugeValue, "gauge")?;
            PreparedMutation::GaugeValue { widget, value }
        }
        ("Tabs" | "Notebook", "active", UiValue::Int(value)) => {
            let value = usize::try_from(value).map_err(|_| {
                FvuiError::Lowering("tab page is outside the supported range".into())
            })?;
            ensure_retained_target(root, widget, RetainedMutationProbe::TabPage(value), "tab")?;
            PreparedMutation::TabPage { widget, value }
        }
        _ => {
            return Err(FvuiError::Lowering(format!(
                "retained target `{control}.{property}` rejected its value"
            )));
        }
    };
    Ok(mutation)
}

fn model_texts(
    document: &NormalizedDocument,
    model: &super::ObservableModel,
    text_field: &str,
) -> Result<Vec<String>, FvuiError> {
    let rows = model
        .rows()
        .ok_or_else(|| FvuiError::Lowering("tree model cannot back a flat list".into()))?;
    rows.iter()
        .map(|row| model_value_text(document, &row.value, text_field))
        .collect()
}

fn model_tree(
    document: &NormalizedDocument,
    model: &super::ObservableModel,
    text_field: &str,
) -> Result<TreeViewNode, FvuiError> {
    let roots = model
        .roots()
        .ok_or_else(|| FvuiError::Lowering("flat model cannot back a tree".into()))?;
    Ok(TreeViewNode::new("root").with_children(
        roots
            .iter()
            .map(|row| tree_model_node(document, row, text_field))
            .collect::<Result<Vec<_>, _>>()?,
    ))
}

fn tree_model_node(
    document: &NormalizedDocument,
    row: &super::TreeModelRow,
    text_field: &str,
) -> Result<TreeViewNode, FvuiError> {
    let mut node = TreeViewNode::new(model_value_text(document, &row.row.value, text_field)?)
        .with_expanded(row.expanded)
        .with_children(
            row.children
                .iter()
                .map(|child| tree_model_node(document, child, text_field))
                .collect::<Result<Vec<_>, _>>()?,
        );
    if let Some(key) = &row.row.key {
        node = node.with_key(key.clone());
    }
    Ok(node)
}

fn tree_model_row<'a>(
    model: &'a super::ObservableModel,
    parent: &[usize],
    index: usize,
) -> Result<&'a super::TreeModelRow, FvuiError> {
    let mut rows = model
        .roots()
        .ok_or_else(|| FvuiError::Lowering("flat model cannot back a tree".into()))?;
    for segment in parent {
        rows = &rows
            .get(*segment)
            .ok_or_else(|| FvuiError::Lowering("tree model path is out of range".into()))?
            .children;
    }
    rows.get(index)
        .ok_or_else(|| FvuiError::Lowering("tree model path is out of range".into()))
}

fn tree_model_row_at_path<'a>(
    model: &'a super::ObservableModel,
    path: &[usize],
) -> Result<&'a super::TreeModelRow, FvuiError> {
    let (&index, parent) = path
        .split_last()
        .ok_or_else(|| FvuiError::Lowering("tree model path is empty".into()))?;
    tree_model_row(model, parent, index)
}

fn model_record_field(
    document: &NormalizedDocument,
    model: &super::ObservableModel,
    field: &str,
) -> Result<(usize, PortableType), FvuiError> {
    let PortableType::Record(record) = model.item_type() else {
        return Err(FvuiError::Lowering("model rows are not records".into()));
    };
    let fields = document
        .types
        .iter()
        .find_map(|declaration| match declaration {
            super::NormalizedTypeDecl::Record { id, fields, .. } if id == record => Some(fields),
            _ => None,
        })
        .ok_or_else(|| FvuiError::Lowering("missing model record schema".into()))?;
    fields
        .iter()
        .enumerate()
        .find(|(_, declaration)| declaration.name == field)
        .map(|(index, declaration)| (index, declaration.ty.clone()))
        .ok_or_else(|| FvuiError::Lowering(format!("record has no field `{field}`")))
}

fn model_value_text(
    document: &NormalizedDocument,
    value: &UiValue,
    text_field: &str,
) -> Result<String, FvuiError> {
    match value {
        UiValue::String(value) => Ok(value.clone()),
        UiValue::Record { ty, fields } => {
            let declaration = document
                .types
                .iter()
                .find_map(|declaration| match declaration {
                    super::NormalizedTypeDecl::Record {
                        id,
                        fields: declared,
                        ..
                    } if id == ty => Some(declared),
                    _ => None,
                });
            let declared = declaration.ok_or_else(|| {
                FvuiError::Lowering(format!("missing record declaration #{}", ty.0))
            })?;
            let index = if text_field.is_empty() {
                fields
                    .iter()
                    .position(|value| matches!(value, UiValue::String(_)))
            } else {
                declared.iter().position(|field| field.name == text_field)
            }
            .ok_or_else(|| {
                FvuiError::Lowering(format!("record has no text field `{text_field}`"))
            })?;
            fields
                .get(index)
                .ok_or_else(|| FvuiError::Lowering("record field payload is incomplete".into()))?
                .to_portable_string()
                .map_err(|error| FvuiError::Lowering(error.to_string()))
        }
        value => value
            .to_portable_string()
            .map_err(|error| FvuiError::Lowering(error.to_string())),
    }
}

fn ensure_value_type(value: &UiValue, ty: &PortableType) -> Result<(), FvuiError> {
    let matches = match (value, ty) {
        (UiValue::Bool(_), PortableType::Bool)
        | (UiValue::Int(_), PortableType::Int)
        | (UiValue::String(_), PortableType::String)
        | (UiValue::Optional(None), PortableType::Optional(_))
        | (UiValue::Model(_), PortableType::Model(_)) => true,
        (UiValue::Enum { ty: left, .. }, PortableType::Enum(right))
        | (UiValue::Record { ty: left, .. }, PortableType::Record(right)) => left == right,
        (UiValue::Optional(Some(value)), PortableType::Optional(ty)) => {
            ensure_value_type(value, ty).is_ok()
        }
        _ => false,
    };
    if matches {
        Ok(())
    } else {
        Err(FvuiError::Lowering(format!(
            "value does not match portable type {ty:?}"
        )))
    }
}

fn wrap_children(id: WidgetId, children: Vec<WidgetNode>) -> WidgetNode {
    let mut column = BorderBox::column(id);
    for child in children {
        column.push_child(child);
    }
    column.into()
}

fn default_value(ty: &PortableType) -> UiValue {
    match ty {
        PortableType::Bool => UiValue::Bool(false),
        PortableType::Int => UiValue::Int(0),
        PortableType::String => UiValue::String(String::new()),
        PortableType::Enum(ty) => UiValue::Enum {
            ty: *ty,
            variant: 0,
        },
        PortableType::Optional(_) => UiValue::Optional(None),
        PortableType::Record(ty) => UiValue::Record {
            ty: *ty,
            fields: Vec::new(),
        },
        PortableType::Model(_) => UiValue::Model(ModelId(0)),
    }
}

fn value_string(values: &BTreeMap<String, UiValue>, name: &str) -> Option<String> {
    match values.get(name)? {
        UiValue::String(value) => Some(value.clone()),
        _ => None,
    }
}

fn value_int(values: &BTreeMap<String, UiValue>, name: &str) -> Option<i64> {
    match values.get(name)? {
        UiValue::Int(value) => Some(*value),
        UiValue::Optional(Some(value)) => match value.as_ref() {
            UiValue::Int(value) => Some(*value),
            _ => None,
        },
        _ => None,
    }
}

fn value_bool(values: &BTreeMap<String, UiValue>, name: &str) -> Option<bool> {
    match values.get(name)? {
        UiValue::Bool(value) => Some(*value),
        _ => None,
    }
}

fn enum_variant(values: &BTreeMap<String, UiValue>, name: &str, ty: super::TypeId) -> Option<u32> {
    match values.get(name)? {
        UiValue::Enum {
            ty: actual,
            variant,
        } if *actual == ty => Some(*variant),
        _ => None,
    }
}

fn nonnegative_u16(value: i64, property: &str) -> Result<u16, FvuiError> {
    u16::try_from(value).map_err(|_| {
        FvuiError::Lowering(format!(
            "layout property `{property}` must be in 0..={}",
            u16::MAX
        ))
    })
}

fn axis_constraints(
    values: &BTreeMap<String, UiValue>,
    axis: &str,
) -> Result<Option<AxisConstraints>, FvuiError> {
    let minimum_name = format!("min_{axis}");
    let maximum_name = format!("max_{axis}");
    let stretch_name = format!("{axis}_stretch");
    let preferred = value_int(values, axis);
    let minimum = value_int(values, &minimum_name);
    let maximum = value_int(values, &maximum_name);
    let stretch = value_int(values, &stretch_name);
    if preferred.is_none() && minimum.is_none() && maximum.is_none() && stretch.is_none() {
        return Ok(None);
    }
    let minimum = nonnegative_u16(minimum.unwrap_or(0), &minimum_name)?;
    let preferred = nonnegative_u16(preferred.unwrap_or(i64::from(minimum)), axis)?;
    let maximum = maximum
        .map(|value| nonnegative_u16(value, &maximum_name))
        .transpose()?;
    if maximum.is_some_and(|maximum| maximum < minimum) {
        return Err(FvuiError::Lowering(format!(
            "layout property `{maximum_name}` is smaller than `{minimum_name}`"
        )));
    }
    let stretch = nonnegative_u16(stretch.unwrap_or(0), &stretch_name)?;
    Ok(Some(
        AxisConstraints::new(minimum, preferred, maximum).with_stretch(stretch),
    ))
}

fn layout_child_options(
    values: &BTreeMap<String, UiValue>,
) -> Result<LayoutChildOptions, FvuiError> {
    let mut options = LayoutChildOptions::default();
    if let Some(width) = axis_constraints(values, "width")? {
        options = options.with_width_constraints(width);
    }
    if let Some(height) = axis_constraints(values, "height")? {
        options = options.with_height_constraints(height);
    }
    if let Some(variant) = enum_variant(values, "visible", VISIBILITY_TYPE_ID) {
        options = options.with_visibility(match variant {
            0 => LayoutVisibility::Visible,
            1 => LayoutVisibility::Hidden,
            2 => LayoutVisibility::Collapsed,
            _ => return Err(FvuiError::Lowering("unknown Visibility variant".into())),
        });
    }
    let has_grid_placement = ["grid_row", "grid_column", "row_span", "column_span"]
        .iter()
        .any(|name| values.contains_key(*name));
    if has_grid_placement {
        let row = nonnegative_u16(value_int(values, "grid_row").unwrap_or(0), "grid_row")?;
        let column = nonnegative_u16(value_int(values, "grid_column").unwrap_or(0), "grid_column")?;
        let row_span = nonnegative_u16(value_int(values, "row_span").unwrap_or(1), "row_span")?;
        let column_span =
            nonnegative_u16(value_int(values, "column_span").unwrap_or(1), "column_span")?;
        options = options
            .in_grid(row, column)
            .with_span(row_span, column_span);
    }
    Ok(options)
}

fn layout_alignment(values: &BTreeMap<String, UiValue>) -> Option<LayoutAlignment> {
    match enum_variant(values, "align", ALIGNMENT_TYPE_ID)? {
        0 => Some(LayoutAlignment::Start),
        1 => Some(LayoutAlignment::Center),
        2 => Some(LayoutAlignment::End),
        3 => Some(LayoutAlignment::Stretch),
        _ => None,
    }
}

fn border_style(values: &BTreeMap<String, UiValue>) -> Option<BorderBoxBorder> {
    match enum_variant(values, "border", BORDER_STYLE_TYPE_ID)? {
        0 => Some(BorderBoxBorder::None),
        1 => Some(BorderBoxBorder::SingleBorder),
        2 => Some(BorderBoxBorder::DoubleBorder),
        _ => None,
    }
}

fn shell_axis_policy(
    values: &BTreeMap<String, UiValue>,
    axis: &str,
) -> Result<AxisSizePolicy, FvuiError> {
    let target_name = format!("{axis}_target");
    let minimum_name = format!("min_{axis}");
    let maximum_name = format!("max_{axis}");
    let amount = value_int(values, axis)
        .map(|value| nonnegative_u16(value, axis))
        .transpose()?;
    let target = match enum_variant(values, &target_name, SIZE_TARGET_TYPE_ID) {
        None if amount.is_some() => AxisSizeTarget::Cells(amount.unwrap()),
        None | Some(0) => {
            if amount.is_some() {
                return Err(FvuiError::Lowering(format!(
                    "`{axis}` is not used with `{target_name}: SizeTarget.content`"
                )));
            }
            AxisSizeTarget::Content
        }
        Some(1) => AxisSizeTarget::Cells(amount.ok_or_else(|| {
            FvuiError::Lowering(format!(
                "`{target_name}: SizeTarget.cells` requires `{axis}`"
            ))
        })?),
        Some(2) => {
            let percentage = amount.ok_or_else(|| {
                FvuiError::Lowering(format!(
                    "`{target_name}: SizeTarget.percent` requires `{axis}`"
                ))
            })?;
            if percentage > 100 {
                return Err(FvuiError::Lowering(format!(
                    "layout property `{axis}` must be in 0..=100 for a percent target"
                )));
            }
            AxisSizeTarget::Percent(percentage)
        }
        Some(3) => {
            if amount.is_some() {
                return Err(FvuiError::Lowering(format!(
                    "`{axis}` is not used with `{target_name}: SizeTarget.fill`"
                )));
            }
            AxisSizeTarget::Fill
        }
        Some(_) => return Err(FvuiError::Lowering("unknown SizeTarget variant".into())),
    };
    let minimum = nonnegative_u16(value_int(values, &minimum_name).unwrap_or(0), &minimum_name)?;
    let maximum = value_int(values, &maximum_name)
        .map(|value| nonnegative_u16(value, &maximum_name))
        .transpose()?;
    if maximum.is_some_and(|maximum| maximum < minimum) {
        return Err(FvuiError::Lowering(format!(
            "layout property `{maximum_name}` is smaller than `{minimum_name}`"
        )));
    }
    let mut policy = AxisSizePolicy::new(target).with_minimum(minimum);
    if let Some(maximum) = maximum {
        policy = policy.with_maximum(maximum);
    }
    Ok(policy)
}

fn value_strings(values: &BTreeMap<String, Vec<EvalValue>>, name: &str) -> Vec<String> {
    values.get(name).map_or_else(Vec::new, |values| {
        values
            .iter()
            .filter_map(|value| match value {
                EvalValue::Value(UiValue::String(value)) => Some(value.clone()),
                _ => None,
            })
            .collect()
    })
}

fn as_bool(value: &UiValue) -> Result<bool, FvuiError> {
    match value {
        UiValue::Bool(value) => Ok(*value),
        _ => Err(FvuiError::Lowering("expected bool".into())),
    }
}

fn as_int(value: &UiValue) -> Result<i64, FvuiError> {
    match value {
        UiValue::Int(value) => Ok(*value),
        _ => Err(FvuiError::Lowering("expected int".into())),
    }
}

fn eval_binary(
    operator: super::BinaryOperator,
    left: UiValue,
    right: UiValue,
) -> Result<UiValue, FvuiError> {
    use super::BinaryOperator::*;
    let value = match operator {
        Multiply => left.checked_mul(&right),
        Divide => left.checked_div(&right),
        Remainder => left.checked_rem(&right),
        Add => left.checked_add(&right),
        Subtract => left.checked_sub(&right),
        Less => Ok(UiValue::Bool(as_int(&left)? < as_int(&right)?)),
        LessEqual => Ok(UiValue::Bool(as_int(&left)? <= as_int(&right)?)),
        Greater => Ok(UiValue::Bool(as_int(&left)? > as_int(&right)?)),
        GreaterEqual => Ok(UiValue::Bool(as_int(&left)? >= as_int(&right)?)),
        Equal => Ok(UiValue::Bool(left == right)),
        NotEqual => Ok(UiValue::Bool(left != right)),
        And => Ok(UiValue::Bool(as_bool(&left)? && as_bool(&right)?)),
        Or => Ok(UiValue::Bool(as_bool(&left)? || as_bool(&right)?)),
    };
    value.map_err(|error| FvuiError::Lowering(error.to_string()))
}

fn eval_builtin(
    document: &NormalizedDocument,
    models: &BTreeMap<ModelId, super::ObservableModel>,
    name: &str,
    values: Vec<EvalValue>,
) -> Result<EvalValue, FvuiError> {
    match name {
        "string" => Ok(EvalValue::Value(UiValue::String(
            values[0]
                .clone()
                .into_value()?
                .to_portable_string()
                .map_err(|error| FvuiError::Lowering(error.to_string()))?,
        ))),
        "int" => match values[0].clone().into_value()? {
            UiValue::Int(value) => Ok(EvalValue::Value(UiValue::Int(value))),
            UiValue::String(value) => value
                .parse::<i64>()
                .map(|value| EvalValue::Value(UiValue::Int(value)))
                .map_err(|error| FvuiError::Lowering(error.to_string())),
            _ => Err(FvuiError::Lowering("invalid int conversion".into())),
        },
        "length" => {
            let length = match &values[0] {
                EvalValue::Value(UiValue::String(value)) => value.chars().count(),
                EvalValue::Array(values) => values.len(),
                EvalValue::Value(UiValue::Model(id)) => {
                    let model = models
                        .get(id)
                        .ok_or_else(|| FvuiError::Lowering(format!("missing model #{}", id.0)))?;
                    model
                        .rows()
                        .map_or_else(|| model.roots().map_or(0, <[_]>::len), <[_]>::len)
                }
                _ => return Err(FvuiError::Lowering("invalid length value".into())),
            };
            Ok(EvalValue::Value(UiValue::Int(length as i64)))
        }
        "min" => Ok(EvalValue::Value(UiValue::Int(
            as_int(&values[0].clone().into_value()?)?
                .min(as_int(&values[1].clone().into_value()?)?),
        ))),
        "max" => Ok(EvalValue::Value(UiValue::Int(
            as_int(&values[0].clone().into_value()?)?
                .max(as_int(&values[1].clone().into_value()?)?),
        ))),
        "clamp" => {
            let value = as_int(&values[0].clone().into_value()?)?;
            let minimum = as_int(&values[1].clone().into_value()?)?;
            let maximum = as_int(&values[2].clone().into_value()?)?;
            if minimum > maximum {
                return Err(FvuiError::Lowering("clamp minimum exceeds maximum".into()));
            }
            Ok(EvalValue::Value(UiValue::Int(
                value.clamp(minimum, maximum),
            )))
        }
        "format" => {
            let mut output = values[0]
                .clone()
                .into_value()?
                .to_portable_string()
                .map_err(|error| FvuiError::Lowering(error.to_string()))?;
            for value in values.into_iter().skip(1) {
                output = output.replacen(
                    "{}",
                    &value
                        .into_value()?
                        .to_portable_string()
                        .map_err(|error| FvuiError::Lowering(error.to_string()))?,
                    1,
                );
            }
            Ok(EvalValue::Value(UiValue::String(output)))
        }
        "index" => {
            let index = usize::try_from(as_int(&values[1].clone().into_value()?)?)
                .map_err(|_| FvuiError::Lowering("negative model index".into()))?;
            match &values[0] {
                EvalValue::Array(values) => values
                    .get(index)
                    .cloned()
                    .ok_or_else(|| FvuiError::Lowering("array index out of range".into())),
                EvalValue::Value(UiValue::Model(id)) => {
                    let model = models
                        .get(id)
                        .ok_or_else(|| FvuiError::Lowering(format!("missing model #{}", id.0)))?;
                    let value = model
                        .rows()
                        .and_then(|rows| rows.get(index).map(|row| &row.value))
                        .or_else(|| {
                            model
                                .roots()
                                .and_then(|roots| roots.get(index).map(|row| &row.row.value))
                        })
                        .cloned()
                        .ok_or_else(|| FvuiError::Lowering("model index out of range".into()))?;
                    Ok(EvalValue::Value(value))
                }
                _ => Err(FvuiError::Lowering("value is not indexable".into())),
            }
        }
        name if name.starts_with("field:") => {
            let field = name.strip_prefix("field:").unwrap_or_default();
            let UiValue::Record { ty, fields } = values[0].clone().into_value()? else {
                return Err(FvuiError::Lowering("field access requires a record".into()));
            };
            let index = document
                .types
                .iter()
                .find_map(|declaration| match declaration {
                    super::NormalizedTypeDecl::Record {
                        id,
                        fields: declarations,
                        ..
                    } if *id == ty => declarations.iter().position(|value| value.name == field),
                    _ => None,
                })
                .ok_or_else(|| FvuiError::Lowering(format!("record has no field `{field}`")))?;
            fields
                .get(index)
                .cloned()
                .map(EvalValue::Value)
                .ok_or_else(|| FvuiError::Lowering("record field is missing".into()))
        }
        _ => Err(FvuiError::Lowering(format!(
            "unknown normalized operation `{name}`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Event, MouseButton, MouseEvent};
    use std::{
        cell::RefCell,
        rc::Rc,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    struct ReactiveBadgeFactory {
        updates: Arc<AtomicUsize>,
    }

    struct RejectingBadgeFactory {
        updates: Arc<AtomicUsize>,
    }

    impl CustomControlFactory for ReactiveBadgeFactory {
        fn build(
            &self,
            id: WidgetId,
            properties: &BTreeMap<String, UiValue>,
            _children: Vec<WidgetNode>,
        ) -> Result<WidgetNode, String> {
            Ok(StaticText::new(id, value_string(properties, "text").unwrap_or_default()).into())
        }

        fn supports_update(&self, property: &str) -> bool {
            property == "text"
        }

        fn validate_update(
            &self,
            root: &Root,
            id: WidgetId,
            property: &str,
            value: &UiValue,
            _impact: UpdateImpact,
        ) -> Result<(), String> {
            let UiValue::String(_) = value else {
                return Err("badge text must be a string".into());
            };
            if property != "text" {
                return Err("badge only supports text updates".into());
            }
            root.static_text_value(id)
                .map(|_| ())
                .ok_or_else(|| "missing retained badge target".into())
        }

        fn apply_update(
            &self,
            root: &mut Root,
            id: WidgetId,
            _property: &str,
            value: UiValue,
            _impact: UpdateImpact,
        ) {
            let UiValue::String(value) = value else {
                unreachable!("validated badge text")
            };
            self.updates.fetch_add(1, Ordering::Relaxed);
            let _ = root.set_static_text(id, value);
        }
    }

    impl CustomControlFactory for RejectingBadgeFactory {
        fn build(
            &self,
            id: WidgetId,
            properties: &BTreeMap<String, UiValue>,
            _children: Vec<WidgetNode>,
        ) -> Result<WidgetNode, String> {
            Ok(StaticText::new(id, value_string(properties, "text").unwrap_or_default()).into())
        }

        fn supports_update(&self, property: &str) -> bool {
            property == "text"
        }

        fn validate_update(
            &self,
            root: &Root,
            id: WidgetId,
            property: &str,
            value: &UiValue,
            _impact: UpdateImpact,
        ) -> Result<(), String> {
            let UiValue::String(value) = value else {
                return Err("badge text must be a string".into());
            };
            if property != "text" || root.static_text_value(id).is_none() {
                return Err("missing retained badge target".into());
            }
            if value == "reject" {
                return Err("badge rejected the requested text".into());
            }
            Ok(())
        }

        fn apply_update(
            &self,
            root: &mut Root,
            id: WidgetId,
            _property: &str,
            value: UiValue,
            _impact: UpdateImpact,
        ) {
            let UiValue::String(value) = value else {
                unreachable!("validated badge text")
            };
            self.updates.fetch_add(1, Ordering::Relaxed);
            let _ = root.set_static_text(id, value);
        }
    }

    fn normalized(source: &str) -> NormalizedDocument {
        let resolver = MemorySourceResolver::new();
        let frontend = compile("test.fvui", source, &resolver);
        analyze(&frontend, &ControlRegistry::standard())
            .document
            .expect("test source normalizes")
    }

    fn nested_retained_source(depth: usize) -> String {
        nested_retained_control_source(depth, "Column")
    }

    fn nested_retained_control_source(depth: usize, control: &str) -> String {
        assert!(depth > 0);
        let mut source = String::from("fvui 1; ui {");
        for index in 0..depth - 1 {
            source.push_str(&format!(" {control} c{index} {{"));
        }
        source.push_str(" Text leaf { text: \"ok\"; }");
        for _ in 0..depth - 1 {
            source.push_str(" }");
        }
        source.push_str(" }");
        source
    }

    fn nested_retained_component_source(depth: usize) -> String {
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

    fn nested_retained_tab_source(depth: usize) -> String {
        assert!(depth >= 3);
        let tab_count = (depth - 1) / 2;
        let tail_depth = depth - tab_count * 2;
        let mut source = String::from("fvui 1; ui {");
        for index in 0..tab_count {
            source.push_str(&format!(
                " Tabs tabs{index} {{ TabPage page{index} {{ title: \"Page\";"
            ));
        }
        for index in 0..tail_depth - 1 {
            source.push_str(&format!(" Column tail{index} {{"));
        }
        source.push_str(" Text leaf { text: \"ok\"; }");
        for _ in 0..tail_depth - 1 {
            source.push_str(" }");
        }
        for _ in 0..tab_count {
            source.push_str(" } }");
        }
        source.push_str(" }");
        source
    }

    #[test]
    fn component_defaults_use_deterministic_dependency_order() {
        let document = normalized(
            r#"
                fvui 1;
                component Defaults {
                    out property<int> total = self.forward + self.branch;
                    private property<int> forward = self.late + 1;
                    private property<int> branch = self.late + 2;
                    private property<int> late = 4;
                    Text value { text: string(self.total); }
                }
                ui { Defaults main {} }
            "#,
        );
        let component = &document.components[0];
        let names = component_default_order(component)
            .unwrap()
            .into_iter()
            .map(|index| component.properties[index].name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["late", "forward", "branch", "total"]);

        let mounted = prepare_compiled_fvui(document, CompiledFvuiRequest::new())
            .unwrap()
            .mount(&mut Root::new(crate::core::Rect::new(0, 0, 20, 5)));
        let main = mounted.component("main").unwrap();
        assert_eq!(
            mounted.read_property(main, "total").unwrap(),
            &UiValue::Int(11)
        );
    }

    #[test]
    fn component_defaults_observe_type_defaults_before_instance_overrides() {
        let source = r#"
            fvui 1;
            component Defaults {
                in property<int> input;
                out property<int> derived = self.input + 1;
                Text value { text: string(self.derived); }
            }
            ui { Defaults main { input: 9; } }
        "#;
        let mounted = prepare_fvui_text(source)
            .unwrap()
            .mount(&mut Root::new(crate::core::Rect::new(0, 0, 20, 5)));
        let main = mounted.component("main").unwrap();
        assert_eq!(
            mounted.read_property(main, "input").unwrap(),
            &UiValue::Int(9)
        );
        assert_eq!(
            mounted.read_property(main, "derived").unwrap(),
            &UiValue::Int(1)
        );
    }

    #[test]
    fn component_default_failures_abort_preparation() {
        let error = prepare_fvui_text(
            r#"
                fvui 1;
                component Invalid {
                    private property<int> value = 1 / 0;
                    Text text { text: string(self.value); }
                }
                ui { Invalid main {} }
            "#,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("zero"), "{error}");
    }

    #[test]
    fn malformed_compiled_default_cycle_is_recoverable() {
        let mut document = normalized(
            r#"
                fvui 1;
                component Defaults {
                    private property<int> first = 1;
                    private property<int> second = self.first;
                    Text value { text: string(self.second); }
                }
                ui { Defaults main {} }
            "#,
        );
        let component = &mut document.components[0];
        let first = component.properties[0].id;
        let second = component.properties[1].id;
        let default = component.properties[0].default.as_mut().unwrap();
        default.operation = ExpressionOperation::Property(second);
        default.dependencies = BTreeSet::from([second]);
        assert_eq!(
            component.properties[1]
                .default
                .as_ref()
                .unwrap()
                .dependencies,
            BTreeSet::from([first])
        );

        let error = prepare_compiled_fvui(document, CompiledFvuiRequest::new())
            .unwrap_err()
            .to_string();
        assert!(error.contains("dependency cycle"), "{error}");
    }

    #[test]
    fn prepares_static_ui_without_touching_root() {
        let prepared = prepare_fvui_text(
            r#"fvui 1; ui { Window main { title: "Hello"; Column body { Text label { text: "Ready"; } } } }"#,
        )
        .unwrap();
        assert_eq!(prepared.widget_count(), 1);
    }

    #[test]
    fn retained_preparation_is_bounded_before_deep_widget_construction() {
        for source in [
            nested_retained_source(crate::declarative::fvui::MAX_CONTROL_DEPTH),
            nested_retained_control_source(
                crate::declarative::fvui::MAX_CONTROL_DEPTH,
                "BorderBox",
            ),
            nested_retained_tab_source(crate::declarative::fvui::MAX_CONTROL_DEPTH),
            nested_retained_component_source(
                crate::declarative::fvui::MAX_COMPONENT_EXPANSION_DEPTH,
            ),
        ] {
            let prepared = prepare_fvui_text(&source).unwrap();
            assert_eq!(prepared.widget_count(), 1);
        }

        for depth in [crate::declarative::fvui::MAX_CONTROL_DEPTH + 1, 80] {
            let error = prepare_fvui_text(&nested_retained_source(depth)).unwrap_err();
            let FvuiError::Diagnostics(diagnostics) = error else {
                panic!("expected portable depth diagnostics");
            };
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.category.as_str() == "control-depth-limit")
            );
        }
    }

    #[test]
    fn scoped_initial_properties_target_only_the_named_root() {
        let source = r#"
            fvui 1;
            component Panel { in-out property<string> title = "default"; Text text { text: self.title; } }
            ui { Panel left {} Panel right {} }
        "#;
        let request = CompiledFvuiRequest::new()
            .initial_property("left.title", UiValue::String("Left".into()));
        let mounted = prepare_compiled_fvui(normalized(source), request)
            .unwrap()
            .mount(&mut Root::new(crate::core::Rect::new(0, 0, 40, 10)));
        let left = mounted.component("left").unwrap();
        let right = mounted.component("right").unwrap();
        assert_eq!(
            mounted.read_property(left, "title").unwrap(),
            &UiValue::String("Left".into())
        );
        assert_eq!(
            mounted.read_property(right, "title").unwrap(),
            &UiValue::String("default".into())
        );
    }

    #[test]
    fn unqualified_initial_property_requires_one_matching_root() {
        let single = r#"
            fvui 1;
            component Panel { in-out property<int> value = 1; Text text { text: string(self.value); } }
            ui { Panel only {} }
        "#;
        let mounted = prepare_compiled_fvui(
            normalized(single),
            CompiledFvuiRequest::new().initial_property("value", UiValue::Int(7)),
        )
        .unwrap()
        .mount(&mut Root::new(crate::core::Rect::new(0, 0, 20, 5)));
        let only = mounted.component("only").unwrap();
        assert_eq!(
            mounted.read_property(only, "value").unwrap(),
            &UiValue::Int(7)
        );

        let multiple = r#"
            fvui 1;
            component Panel { in-out property<int> value = 1; Text text { text: string(self.value); } }
            ui { Panel left {} Panel right {} }
        "#;
        let error = prepare_compiled_fvui(
            normalized(multiple),
            CompiledFvuiRequest::new().initial_property("value", UiValue::Int(7)),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("ambiguous"));
        assert!(error.contains("left"));
        assert!(error.contains("right"));
    }

    #[test]
    fn invalid_initial_properties_fail_before_mounting() {
        let source = r#"
            fvui 1;
            component Panel {
                out property<int> output = 1;
                in property<int> input = 2;
                Text text { text: string(self.input); }
            }
            ui { Panel main {} }
        "#;
        let document = normalized(source);
        let cases = [
            CompiledFvuiRequest::new().root_property("missing", "input", UiValue::Int(3)),
            CompiledFvuiRequest::new().root_property("main", "missing", UiValue::Int(3)),
            CompiledFvuiRequest::new().root_property("main", "output", UiValue::Int(3)),
            CompiledFvuiRequest::new().root_property(
                "main",
                "input",
                UiValue::String("wrong".into()),
            ),
        ];
        for request in cases {
            assert!(prepare_compiled_fvui(document.clone(), request).is_err());
        }

        let resolver = MemorySourceResolver::new();
        let controls = ControlRegistry::standard();
        let factories = ControlFactoryRegistry::new();
        let request =
            FvuiDocumentRequest::new("test.fvui", source, &resolver, &controls, &factories)
                .root_property("main", "input", UiValue::String("wrong".into()));
        assert!(prepare_fvui(request).is_err());
    }

    #[test]
    fn responsive_layout_fixture_reaches_retained_geometry_and_updates_visibility() {
        let prepared = prepare_fvui_text(include_str!(
            "../../../data/fvui/valid/responsive-layout.fvui"
        ))
        .unwrap();
        let WidgetNode::Dialog(dialog) = &prepared.widgets[0] else {
            panic!("fixture root must lower to a dialog");
        };
        assert_eq!(
            dialog.width_policy(),
            AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(40)
                .with_maximum(120)
        );
        assert_eq!(
            dialog.height_policy(),
            AxisSizePolicy::new(AxisSizeTarget::Fill)
        );
        assert_eq!(dialog.viewport_margin(), LayoutInsets::all(2));

        let mut root = Root::new(crate::core::Rect::new(0, 0, 160, 40));
        let mut mounted = prepared.mount(&mut root);
        let demo = mounted.component("demo").unwrap();
        let shell = stable_widget_id("ui/demo/shell");
        let label = stable_widget_id("ui/demo/shell/body/fields/name_label");
        let input = stable_widget_id("ui/demo/shell/body/fields/name");
        let detail = stable_widget_id("ui/demo/shell/body/detail");
        let shell_bounds = root.widget_bounds_for_test(shell).unwrap();
        assert_eq!(shell_bounds.size.width, 120);
        assert_eq!(shell_bounds.size.height, 36);
        let label_bounds = root.widget_bounds_for_test(label).unwrap();
        let input_bounds = root.widget_bounds_for_test(input).unwrap();
        assert_eq!(label_bounds.top(), input_bounds.top());
        assert!(label_bounds.left() < input_bounds.left());

        let symbols = |root: &Root| {
            root.render()
                .rows()
                .map(|row| {
                    row.iter()
                        .map(|cell| cell.symbol.as_str())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(!symbols(&root).contains("Optional details"));
        assert!(
            mounted
                .set_property(&mut root, demo, "details", UiValue::Bool(true))
                .unwrap()
        );
        assert!(symbols(&root).contains("Optional details"));
        assert!(root.widget_bounds_for_test(detail).unwrap().size.height > 0);
    }

    #[test]
    fn compile_or_factory_failure_is_atomic() {
        let root = Root::new(crate::core::Rect::new(0, 0, 80, 25));
        let before = root.render();
        let result = prepare_fvui_text("fvui 1; ui { Missing value {} }");
        assert!(result.is_err());
        assert_eq!(root.render(), before);
    }

    #[test]
    fn retained_transaction_failure_preserves_properties_targets_focus_and_damage() {
        let source = r#"
            fvui 1;
            component Atomic {
                in-out property<string> raw = "1";
                Window shell {
                    Column body {
                        Text early { text: self.raw; }
                        Progress late { value: int(self.raw); }
                        TextInput input { value <=> self.raw; }
                    }
                }
            }
            ui { Atomic atomic {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 60, 16));
        let mut mounted = prepared.mount(&mut root);
        let atomic = mounted.component("atomic").unwrap();
        let raw = mounted.property_decl(atomic, "raw").unwrap().id;
        let early = mounted.widget("atomic.early").unwrap();
        let input = mounted.widget("atomic.input").unwrap();
        root.set_focus(input);
        let before = root.render_cached_with(Clone::clone);
        let invalidation = root.render_invalidation_state_for_test();

        assert!(
            mounted
                .set_property(&mut root, atomic, "raw", UiValue::String("bad".into()))
                .is_err()
        );
        assert_eq!(
            mounted.read_property(atomic, "raw").unwrap(),
            &UiValue::String("1".into())
        );
        assert_eq!(root.static_text_value(early).as_deref(), Some("1"));
        assert_eq!(root.focused(), Some(input));
        assert_eq!(root.render_invalidation_state_for_test(), invalidation);
        assert_eq!(root.render_cached_with(Clone::clone), before);

        assert!(
            mounted
                .generated_set_property(&mut root, atomic, raw, UiValue::String("also bad".into()),)
                .is_err()
        );
        assert_eq!(
            mounted.read_property(atomic, "raw").unwrap(),
            &UiValue::String("1".into())
        );
        assert_eq!(root.render_invalidation_state_for_test(), invalidation);
    }

    #[test]
    fn unchanged_and_evaluation_limit_transactions_commit_nothing() {
        let source = r#"
            fvui 1;
            component Loop {
                in-out property<int> value = 0;
                Text display { text: string(self.value); }
            }
            ui { Loop loop {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let mut mounted = prepared.mount(&mut root);
        let instance = mounted.component("loop").unwrap();
        let property = mounted.property_decl(instance, "value").unwrap().id;
        let display = mounted.widget("loop.display").unwrap();
        let before = root.render_cached_with(Clone::clone);
        let invalidation = root.render_invalidation_state_for_test();

        assert!(
            !mounted
                .set_property(&mut root, instance, "value", UiValue::Int(0))
                .unwrap()
        );
        assert_eq!(root.render_invalidation_state_for_test(), invalidation);

        let key = PropertyKey { instance, property };
        let index = mounted.bindings.len();
        mounted.bindings.push(RuntimeBinding {
            context: instance,
            expression: RuntimeExpression {
                operations: vec![
                    RuntimeOperation::Property(property),
                    RuntimeOperation::Value(UiValue::Int(1)),
                    RuntimeOperation::Binary(super::super::BinaryOperator::Add),
                ],
                dependencies: BTreeSet::from([property]),
            },
            target: MutationTarget::Component(key),
            impact: UpdateImpact::Paint,
            last_value: EvalValue::Value(UiValue::Int(0)),
        });
        mounted.dependencies.entry(key).or_default().push(index);

        assert!(
            mounted
                .set_property(&mut root, instance, "value", UiValue::Int(1))
                .is_err()
        );
        assert_eq!(
            mounted.read_property(instance, "value").unwrap(),
            &UiValue::Int(0)
        );
        assert_eq!(root.static_text_value(display).as_deref(), Some("0"));
        assert_eq!(root.render_invalidation_state_for_test(), invalidation);
        assert_eq!(root.render_cached_with(Clone::clone), before);
    }

    #[test]
    fn custom_validation_rejection_is_atomic() {
        let source = r#"
            fvui 1;
            component Host {
                in-out property<string> label = "first";
                Window shell {
                    Column body {
                        Text early { text: self.label; }
                        demo.Badge badge { text: self.label; }
                    }
                }
            }
            ui { Host host {} }
        "#;
        let resolver = MemorySourceResolver::new();
        let mut controls = ControlRegistry::standard();
        let mut text = crate::declarative::fvui::schema_property(
            crate::declarative::fvui::SchemaType::String,
            Some(UiValue::String(String::new())),
            UpdateImpact::Paint,
        );
        text.bindable = true;
        controls
            .register(
                crate::declarative::fvui::ControlSchema::custom(
                    "demo.Badge",
                    crate::declarative::fvui::ChildRule::None,
                )
                .property("text", text),
            )
            .unwrap();
        let updates = Arc::new(AtomicUsize::new(0));
        let mut factories = ControlFactoryRegistry::new();
        factories
            .register(
                "demo.Badge",
                RejectingBadgeFactory {
                    updates: Arc::clone(&updates),
                },
            )
            .unwrap();
        let prepared = prepare_fvui(FvuiDocumentRequest::new(
            "atomic-custom.fvui",
            source,
            &resolver,
            &controls,
            &factories,
        ))
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 50, 12));
        let mut mounted = prepared.mount(&mut root);
        let host = mounted.component("host").unwrap();
        let early = mounted.widget("host.early").unwrap();
        let badge = mounted.widget("host.badge").unwrap();
        let before = root.render_cached_with(Clone::clone);
        let invalidation = root.render_invalidation_state_for_test();

        assert!(
            mounted
                .set_property(&mut root, host, "label", UiValue::String("reject".into()),)
                .is_err()
        );
        assert_eq!(
            mounted.read_property(host, "label").unwrap(),
            &UiValue::String("first".into())
        );
        assert_eq!(root.static_text_value(early).as_deref(), Some("first"));
        assert_eq!(root.static_text_value(badge).as_deref(), Some("first"));
        assert_eq!(updates.load(Ordering::Relaxed), 0);
        assert_eq!(root.render_invalidation_state_for_test(), invalidation);
        assert_eq!(root.render_cached_with(Clone::clone), before);
    }

    #[test]
    fn local_forwarded_and_two_way_failures_share_atomic_transactions() {
        let source = r#"
            fvui 1;
            component Child {
                action fire();
                Button trigger { on activated: self.fire(); }
            }
            component Host {
                private property<string> raw = "1";
                Window shell {
                    Column body {
                        Text early { text: self.raw; }
                        Progress late { value: int(self.raw); }
                        TextInput input { value <=> self.raw; }
                        Button local { on activated: self.raw = "bad"; }
                        Child child { on fire: self.raw = "bad"; }
                    }
                }
            }
            ui { Host host {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 60, 16));
        let mut mounted = prepared.mount(&mut root);
        let host = mounted.component("host").unwrap();
        let child = mounted.component("host/shell/body/child").unwrap();
        let early = mounted.widget("host.early").unwrap();
        let input = mounted.widget("host.input").unwrap();
        let local = mounted.widget("host.local").unwrap();
        let local_command = mounted
            .command_for_control_event(local, "activated")
            .unwrap();
        let forwarded_command = mounted.command_for_action(child, "fire").unwrap();

        assert!(mounted.dispatch_command(&mut root, local_command).is_err());
        assert_eq!(
            mounted.property(host, mounted.property_decl(host, "raw").unwrap().id),
            Some(&UiValue::String("1".into()))
        );
        assert_eq!(root.static_text_value(early).as_deref(), Some("1"));

        assert!(
            mounted
                .dispatch_command(&mut root, forwarded_command)
                .is_err()
        );
        assert_eq!(
            mounted.property(host, mounted.property_decl(host, "raw").unwrap().id),
            Some(&UiValue::String("1".into()))
        );

        assert!(root.set_input_line_text_value(input, "bad"));
        let before = root.render_cached_with(Clone::clone);
        let invalidation = root.render_invalidation_state_for_test();
        assert!(mounted.sync_widget_value(&mut root, input).is_err());
        assert_eq!(root.input_line_text_value(input).as_deref(), Some("bad"));
        assert_eq!(
            mounted.property(host, mounted.property_decl(host, "raw").unwrap().id),
            Some(&UiValue::String("1".into()))
        );
        assert_eq!(root.static_text_value(early).as_deref(), Some("1"));
        assert_eq!(root.render_invalidation_state_for_test(), invalidation);
        assert_eq!(root.render_cached_with(Clone::clone), before);
    }

    #[test]
    fn complete_component_updates_retained_targets_and_emits_typed_action() {
        let prepared = prepare_fvui_text(include_str!(
            "../../../data/fvui/valid/complete-component.fvui"
        ))
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 100, 35));
        let mut mounted = prepared.mount(&mut root);
        let profile = mounted.component("profile").unwrap();
        let name_field = stable_widget_id("ui/profile/profile/body/name_field");

        assert!(
            mounted
                .set_property(&mut root, profile, "name", UiValue::String("Ada".into()))
                .unwrap()
        );
        assert_eq!(
            root.input_line_text_value(name_field).as_deref(),
            Some("Ada")
        );
        assert!(
            mounted
                .set_property(&mut root, profile, "advanced", UiValue::Bool(true))
                .unwrap()
        );

        let received = Rc::new(RefCell::new(Vec::new()));
        let capture = Rc::clone(&received);
        mounted
            .on_action(profile, "save", move |event| {
                capture.borrow_mut().push(event.clone());
            })
            .unwrap();
        let command = mounted.command_for_action(profile, "save").unwrap();
        let FvuiDispatchOutcome::Action(event) =
            mounted.dispatch_command(&mut root, command).unwrap()
        else {
            panic!("expected action");
        };
        assert_eq!(event.arguments, vec![UiValue::String("Ada".into())]);
        assert_eq!(received.borrow().as_slice(), &[event]);
    }

    #[test]
    fn richer_control_events_use_typed_action_dispatch() {
        let source = r#"
            fvui 1;
            component Picker {
                action changed(int index);
                DropDown pick {
                    selected: 0;
                    on changed: self.changed(1);
                }
            }
            ui { Picker picker {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let mut mounted = prepared.mount(&mut root);
        let picker = mounted.component("picker").unwrap();
        let widget = stable_widget_id("ui/picker/pick");
        let event = mounted
            .dispatch_control_event(&mut root, widget, "changed")
            .unwrap();
        let FvuiDispatchOutcome::Action(event) = event else {
            panic!("expected action");
        };
        assert_eq!(event.instance, picker);
        assert_eq!(event.arguments, vec![UiValue::Int(1)]);
        assert!(
            mounted
                .dispatch_control_event(&mut root, widget, "missing")
                .unwrap()
                == FvuiDispatchOutcome::Unhandled
        );
    }

    #[test]
    fn finite_choice_controls_accept_static_string_arrays() {
        let source = r#"
            fvui 1;
            component Choices {
                in-out property<int> checks = 1;
                Dialog shell {
                    title: "Choices";
                    Column body {
                        DropDown dropdown { model: ["One", "Two"]; selected: 1; }
                        RadioGroup radio { model: ["One", "Two"]; selected: 1; }
                        CheckGroup checks { model: ["One", "Two"]; selected <=> self.checks; }
                        MultiCheckGroup multi { model: ["One", "Two"]; selected: 2; }
                    }
                }
            }
            ui { Choices choices {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 12));
        let mut mounted = prepared.mount(&mut root);

        assert_eq!(
            root.drop_down_selected_value(stable_widget_id("ui/choices/shell/body/dropdown")),
            Some(1)
        );
        assert_eq!(
            root.radio_buttons_selected_value(stable_widget_id("ui/choices/shell/body/radio")),
            Some(1)
        );
        assert_eq!(
            root.check_boxes_checked_mask_value(stable_widget_id("ui/choices/shell/body/checks")),
            Some(1)
        );
        assert_eq!(
            root.cluster_value(stable_widget_id("ui/choices/shell/body/multi")),
            Some(2)
        );
        assert!(mounted.widget("choices.checks").is_some());

        let checks = stable_widget_id("ui/choices/shell/body/checks");
        let _ = root.render();
        let bounds = root.widget_bounds_for_test(checks).unwrap();
        let position = bounds.origin.offset(1, 0);
        assert_eq!(
            root.handle_event(&Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position,
            })),
            None
        );
        let command = root
            .handle_event(&Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position,
            }))
            .expect("mouse release emits an internal synchronization command");
        assert_eq!(
            mounted.dispatch_command(&mut root, command).unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        assert_eq!(root.check_boxes_checked_mask_value(checks), Some(0));
        assert_eq!(
            mounted
                .read_property(mounted.component("choices").unwrap(), "checks")
                .unwrap(),
            &UiValue::Int(0)
        );
    }

    #[test]
    fn component_instances_keep_independent_property_stores() {
        let source = r#"
            fvui 1;
            component Field {
                in-out property<string> value = "";
                TextInput input { value <=> self.value; }
            }
            ui { Field left {} Field right {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 80, 25));
        let mut mounted = prepared.mount(&mut root);
        let left = mounted.component("left").unwrap();
        let right = mounted.component("right").unwrap();
        mounted
            .set_property(&mut root, left, "value", UiValue::String("left".into()))
            .unwrap();
        assert_eq!(
            mounted.read_property(left, "value").unwrap(),
            &UiValue::String("left".into())
        );
        assert_eq!(
            mounted.read_property(right, "value").unwrap(),
            &UiValue::String(String::new())
        );
    }

    #[test]
    fn chained_transactions_update_existing_targets_without_remounting() {
        let source = r#"
            fvui 1;
            component Child {
                in property<int> value = 0;
                Text display { text: string(self.value); }
            }
            component Host {
                in-out property<int> source = 1;
                Window shell {
                    Column body {
                        Child child { value: self.source + 1; }
                        TextInput untouched { value: "kept"; }
                    }
                }
            }
            ui { Host host {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let mut mounted = prepared.mount(&mut root);
        let host = mounted.component("host").unwrap();
        let child = mounted.component("host/shell/body/child").unwrap();
        let display = stable_widget_id("ui/host/shell/body/child/display");
        let untouched = stable_widget_id("ui/host/shell/body/untouched");
        assert_eq!(
            mounted.read_property(child, "value").unwrap(),
            &UiValue::Int(2)
        );
        assert_eq!(root.static_text_value(display).as_deref(), Some("2"));
        assert!(root.set_input_line_text_value(untouched, "user state"));

        assert!(
            mounted
                .set_property(&mut root, host, "source", UiValue::Int(8))
                .unwrap()
        );
        assert_eq!(
            mounted.read_property(child, "value").unwrap(),
            &UiValue::Int(9)
        );
        assert_eq!(root.static_text_value(display).as_deref(), Some("9"));
        assert_eq!(
            root.input_line_text_value(untouched).as_deref(),
            Some("user state")
        );
        assert!(root.is_widget_active(display));
    }

    #[test]
    fn runtime_model_expressions_are_typed_and_conditional_branches_are_lazy() {
        let source = r#"
            fvui 1;
            record Row { string text; }
            component View {
                in property<model<Row>> rows;
                in-out property<bool> first = true;
                in-out property<int> bad_index = 99;
                Window shell {
                    Column body {
                        Text selected {
                            text: self.first
                                ? self.rows[0].text
                                : self.rows[self.bad_index].text;
                        }
                        Text count { text: string(length(self.rows)); }
                    }
                }
            }
            ui { View view {} }
        "#;
        let model_id = ModelId(12);
        let record = crate::declarative::fvui::TypeId(0);
        let resolver = MemorySourceResolver::new();
        let controls = ControlRegistry::standard();
        let factories = ControlFactoryRegistry::new();
        let prepared = prepare_fvui(
            FvuiDocumentRequest::new("inline.fvui", source, &resolver, &controls, &factories)
                .initial_property("rows", UiValue::Model(model_id))
                .model(
                    model_id,
                    crate::declarative::fvui::ObservableModel::list(
                        PortableType::Record(record),
                        [crate::declarative::fvui::ModelRow::new(UiValue::Record {
                            ty: record,
                            fields: vec![UiValue::String("Alpha".into())],
                        })],
                    ),
                ),
        )
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let mut mounted = prepared.mount(&mut root);
        let view = mounted.component("view").unwrap();
        let selected = stable_widget_id("ui/view/shell/body/selected");
        let count = stable_widget_id("ui/view/shell/body/count");
        assert_eq!(root.static_text_value(selected).as_deref(), Some("Alpha"));
        assert_eq!(root.static_text_value(count).as_deref(), Some("1"));

        assert!(
            mounted
                .set_property(&mut root, view, "bad_index", UiValue::Int(98))
                .unwrap()
        );
        assert_eq!(root.static_text_value(selected).as_deref(), Some("Alpha"));
    }

    #[test]
    fn reversed_clamp_bounds_are_an_error_instead_of_a_panic() {
        let result =
            prepare_fvui_text(r#"fvui 1; ui { Progress value { value: clamp(5, 10, 0); } }"#);
        assert!(matches!(result, Err(FvuiError::Lowering(_))));
    }

    #[test]
    fn integer_two_way_binding_rejects_invalid_editor_text_without_feedback() {
        let source = r#"
            fvui 1;
            component Counter {
                in-out property<int> value = 7;
                IntegerInput input { value <=> self.value; }
            }
            ui { Counter counter {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 30, 6));
        let mut mounted = prepared.mount(&mut root);
        let counter = mounted.component("counter").unwrap();
        let input = stable_widget_id("ui/counter/input");
        assert!(root.set_input_line_text_value(input, "invalid"));
        assert!(mounted.sync_widget_value(&mut root, input).is_err());
        assert_eq!(
            mounted.read_property(counter, "value").unwrap(),
            &UiValue::Int(7)
        );
        assert!(root.set_input_line_text_value(input, "42"));
        assert!(mounted.sync_widget_value(&mut root, input).unwrap());
        assert_eq!(
            mounted.read_property(counter, "value").unwrap(),
            &UiValue::Int(42)
        );
        assert!(!mounted.sync_widget_value(&mut root, input).unwrap());
    }

    #[test]
    fn observable_list_mutations_refresh_only_registered_collection_targets() {
        let source = r#"
            fvui 1;
            record Row { string text; }
            component Rows {
                in property<model<Row>> rows;
                Window shell { List values { model: self.rows; text_field: "text"; } }
            }
            ui { Rows rows {} }
        "#;
        let model_id = ModelId(7);
        let resolver = MemorySourceResolver::new();
        let controls = ControlRegistry::standard();
        let factories = ControlFactoryRegistry::new();
        let prepared = prepare_fvui(
            FvuiDocumentRequest::new("inline.fvui", source, &resolver, &controls, &factories)
                .initial_property("rows", UiValue::Model(model_id))
                .model(
                    model_id,
                    crate::declarative::fvui::ObservableModel::list(
                        PortableType::Record(crate::declarative::fvui::TypeId(0)),
                        [crate::declarative::fvui::ModelRow::new(UiValue::Record {
                            ty: crate::declarative::fvui::TypeId(0),
                            fields: vec![UiValue::String("Alpha".into())],
                        })],
                    ),
                ),
        )
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 60, 15));
        let mut mounted = prepared.mount(&mut root);
        let list = stable_widget_id("ui/rows/shell/values");
        assert_eq!(root.list_items_value(list).unwrap(), ["Alpha"]);
        let mut subscription = mounted.model(model_id).unwrap().subscribe();

        mounted
            .insert_model_row(
                &mut root,
                model_id,
                1,
                crate::declarative::fvui::ModelRow::new(UiValue::Record {
                    ty: crate::declarative::fvui::TypeId(0),
                    fields: vec![UiValue::String("Beta".into())],
                }),
            )
            .unwrap();
        assert_eq!(root.list_items_value(list).unwrap(), ["Alpha", "Beta"]);
        assert_eq!(mounted.model(model_id).unwrap().revision(), 1);
        assert_eq!(
            mounted
                .model(model_id)
                .unwrap()
                .changes_since(&mut subscription)[0]
                .kind,
            super::super::ModelChangeKind::Insert { index: 1 }
        );

        assert_eq!(
            mounted
                .update_model_field(
                    &mut root,
                    model_id,
                    1,
                    "text",
                    UiValue::String("Beta 2".into()),
                )
                .unwrap(),
            UiValue::String("Beta".into())
        );
        assert_eq!(root.list_items_value(list).unwrap(), ["Alpha", "Beta 2"]);
        assert!(
            mounted
                .update_model_field(&mut root, model_id, 1, "text", UiValue::Int(2))
                .is_err()
        );

        assert!(root.set_list_selected_value(list, 1));
        mounted.move_model_row(&mut root, model_id, 1, 0).unwrap();
        assert_eq!(root.list_items_value(list).unwrap(), ["Beta 2", "Alpha"]);
        assert_eq!(root.list_selected_value(list), Some(0));
        mounted.remove_model_row(&mut root, model_id, 1).unwrap();
        assert_eq!(root.list_items_value(list).unwrap(), ["Beta 2"]);
    }

    #[test]
    fn observable_tree_mutations_preserve_keyed_expansion_and_selection() {
        let source = r#"
            fvui 1;
            record Row { string text; }
            component Rows {
                in property<model<Row>> rows;
                Window shell { Tree values { model: self.rows; text_field: "text"; } }
            }
            ui { Rows rows {} }
        "#;
        let record = crate::declarative::fvui::TypeId(0);
        let row = |text: &str| UiValue::Record {
            ty: record,
            fields: vec![UiValue::String(text.into())],
        };
        let alpha = super::super::TreeModelRow::new(row("Alpha"))
            .with_key("alpha")
            .with_child(super::super::TreeModelRow::new(row("Beta")).with_key("beta"));
        let gamma = super::super::TreeModelRow::new(row("Gamma")).with_key("gamma");
        let model_id = ModelId(8);
        let resolver = MemorySourceResolver::new();
        let controls = ControlRegistry::standard();
        let factories = ControlFactoryRegistry::new();
        let prepared = prepare_fvui(
            FvuiDocumentRequest::new("inline.fvui", source, &resolver, &controls, &factories)
                .initial_property("rows", UiValue::Model(model_id))
                .model(
                    model_id,
                    crate::declarative::fvui::ObservableModel::tree(
                        PortableType::Record(record),
                        [alpha.clone(), gamma.clone()],
                    ),
                ),
        )
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 60, 15));
        let mut mounted = prepared.mount(&mut root);
        let tree = stable_widget_id("ui/rows/shell/values");
        assert!(root.set_tree_selected_key(tree, "gamma"));
        assert!(root.set_tree_key_expanded(tree, "alpha", false));
        assert_eq!(root.tree_key_expanded_value(tree, "alpha"), Some(false));

        mounted
            .insert_tree_model_row(
                &mut root,
                model_id,
                vec![0],
                1,
                super::super::TreeModelRow::new(row("Delta")).with_key("delta"),
            )
            .unwrap();
        assert_eq!(root.tree_key_expanded_value(tree, "alpha"), Some(false));
        assert_eq!(root.tree_selected_key_value(tree).as_deref(), Some("gamma"));

        mounted
            .update_tree_model_field(
                &mut root,
                model_id,
                vec![0, 0],
                "text",
                UiValue::String("Beta 2".into()),
            )
            .unwrap();
        mounted
            .move_tree_model_row(&mut root, model_id, Vec::new(), 1, 0)
            .unwrap();
        assert_eq!(root.tree_selected_key_value(tree).as_deref(), Some("gamma"));

        mounted
            .reset_tree_model(&mut root, model_id, vec![gamma, alpha])
            .unwrap();
        assert_eq!(root.tree_key_expanded_value(tree, "alpha"), Some(false));
        assert_eq!(root.tree_selected_key_value(tree).as_deref(), Some("gamma"));
    }

    #[test]
    fn condition_switch_and_two_way_pull_preserve_the_mounted_tree() {
        let prepared = prepare_fvui_text(include_str!(
            "../../../data/fvui/valid/complete-component.fvui"
        ))
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 100, 35));
        let mut mounted = prepared.mount(&mut root);
        let profile = mounted.component("profile").unwrap();
        let conditional = stable_widget_id("ui/profile/profile/body/1/0");
        let input = stable_widget_id("ui/profile/profile/body/name_field");
        assert_eq!(root.tab_active_page(conditional), Some(1));

        let advanced = mounted.property_decl(profile, "advanced").unwrap().id;
        mounted
            .transact(
                &mut root,
                PropertyKey {
                    instance: profile,
                    property: advanced,
                },
                UiValue::Bool(true),
            )
            .unwrap();
        assert_eq!(root.tab_active_page(conditional), Some(0));

        assert!(root.set_input_line_text_value(input, "Grace"));
        mounted.sync_widget_value(&mut root, input).unwrap();
        assert_eq!(
            mounted.read_property(profile, "name").unwrap(),
            &UiValue::String("Grace".into())
        );
    }

    #[test]
    fn nested_conditions_keep_inactive_state_and_skip_unchanged_transactions() {
        let source = r#"
            fvui 1;
            component Branches {
                in-out property<bool> outer = true;
                in-out property<bool> inner = true;
                when self.outer {
                    Column shown {
                        when self.inner {
                            TextInput deep { value: "kept"; }
                        } else {
                            Text inner_off { text: "inner off"; }
                        }
                    }
                } else {
                    Text outer_off { text: "outer off"; }
                }
            }
            ui { Branches branch {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 50, 15));
        let mut mounted = prepared.mount(&mut root);
        let branch = mounted.component("branch").unwrap();
        let outer = stable_widget_id("ui/branch/0");
        let inner = stable_widget_id("ui/branch/0/true/shown/0/0");
        let deep = stable_widget_id("ui/branch/0/true/shown/0/0/true/deep");
        assert_eq!(root.tab_active_page(outer), Some(0));
        assert_eq!(root.tab_active_page(inner), Some(0));
        root.set_focus(deep);

        assert!(
            !mounted
                .set_property(&mut root, branch, "outer", UiValue::Bool(true))
                .unwrap()
        );
        assert_eq!(root.focused(), Some(deep));

        assert!(
            mounted
                .set_property(&mut root, branch, "outer", UiValue::Bool(false))
                .unwrap()
        );
        assert_eq!(root.tab_active_page(outer), Some(1));
        assert_ne!(root.focused(), Some(deep));

        assert!(
            mounted
                .set_property(&mut root, branch, "inner", UiValue::Bool(false))
                .unwrap()
        );
        assert_eq!(root.tab_active_page(inner), Some(1));
        assert_eq!(root.input_line_text_value(deep).as_deref(), Some("kept"));
    }

    #[test]
    fn nested_component_actions_forward_to_the_parent_interface() {
        let source = r#"
            fvui 1;
            component Child {
                action fire();
                Button fire_button { text: "Fire"; on activated: self.fire(); }
            }
            component Parent {
                action done();
                Window shell { Child child { on fire: self.done(); } }
            }
            ui { Parent parent {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 60, 15));
        let mut mounted = prepared.mount(&mut root);
        let parent = mounted.component("parent").unwrap();
        let child = mounted.component("parent/shell/child").unwrap();
        let command = mounted.command_for_action(child, "fire").unwrap();
        let FvuiDispatchOutcome::Action(event) =
            mounted.dispatch_command(&mut root, command).unwrap()
        else {
            panic!("expected action");
        };
        assert_eq!(event.instance, parent);
        assert_eq!(
            event.action,
            mounted.action_decl(parent, "done").unwrap().id
        );
    }

    #[test]
    fn local_assignment_dispatch_updates_current_state_and_reactive_targets() {
        let source = r#"
            fvui 1;
            component Counter {
                private property<int> count = 0;
                private property<bool> shown = false;
                Window shell {
                    Column body {
                        Text display {
                            text: string(self.count);
                        }
                        Text layout_target {
                            text: "layout";
                            visible: self.shown ? Visibility.visible : Visibility.collapsed;
                        }
                        when self.shown { Text detail { text: "visible"; } }
                        Button increment { on activated: self.count = self.count + 1; }
                        Button unchanged { on activated: self.count = self.count; }
                        Button toggle { on activated: self.shown = !self.shown; }
                        Button fail { on activated: self.count = self.count / 0; }
                        DropDown picker { selected: 0; on changed: self.count = self.count + 1; }
                    }
                }
            }
            ui { Counter counter {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 60, 20));
        let mut mounted = prepared.mount(&mut root);
        let counter = mounted.component("counter").unwrap();
        let display = mounted.widget("counter.display").unwrap();
        let detail = mounted.widget("counter.detail").unwrap();
        let layout_target = mounted.widget("counter.layout_target").unwrap();
        let increment = mounted.widget("counter.increment").unwrap();
        let unchanged = mounted.widget("counter.unchanged").unwrap();
        let toggle = mounted.widget("counter.toggle").unwrap();
        let fail = mounted.widget("counter.fail").unwrap();
        let picker = mounted.widget("counter.picker").unwrap();

        assert_eq!(root.static_text_value(display).as_deref(), Some("0"));
        assert!(!root.is_widget_active(detail));
        assert!(root.widget_bounds_for_test(layout_target).is_none());
        let increment_command = mounted
            .command_for_control_event(increment, "activated")
            .unwrap();
        assert_eq!(
            mounted
                .dispatch_command(&mut root, increment_command)
                .unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        assert_eq!(
            mounted
                .dispatch_command(&mut root, increment_command)
                .unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        let count = mounted.property_decl(counter, "count").unwrap().id;
        assert_eq!(mounted.property(counter, count), Some(&UiValue::Int(2)));
        assert_eq!(root.static_text_value(display).as_deref(), Some("2"));

        let unchanged_command = mounted
            .command_for_control_event(unchanged, "activated")
            .unwrap();
        assert_eq!(
            mounted
                .dispatch_command(&mut root, unchanged_command)
                .unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: false }
        );

        let toggle_command = mounted
            .command_for_control_event(toggle, "activated")
            .unwrap();
        assert_eq!(
            mounted.dispatch_command(&mut root, toggle_command).unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        assert!(root.is_widget_active(detail));
        assert!(
            root.widget_bounds_for_test(layout_target)
                .unwrap()
                .size
                .height
                > 0
        );

        assert_eq!(
            mounted
                .dispatch_control_event(&mut root, picker, "changed")
                .unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        assert_eq!(mounted.property(counter, count), Some(&UiValue::Int(3)));

        let fail_command = mounted
            .command_for_control_event(fail, "activated")
            .unwrap();
        assert!(mounted.dispatch_command(&mut root, fail_command).is_err());
        assert_eq!(mounted.property(counter, count), Some(&UiValue::Int(3)));
        assert_eq!(
            mounted
                .dispatch_command(&mut root, CommandId::new(17))
                .unwrap(),
            FvuiDispatchOutcome::Unhandled
        );
    }

    #[test]
    fn local_assignment_is_isolated_between_component_instances() {
        let source = r#"
            fvui 1;
            component Counter {
                private property<int> count = 0;
                Button increment { on activated: self.count = self.count + 1; }
            }
            ui { Counter left {} Counter right {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let mut mounted = prepared.mount(&mut root);
        let left = mounted.component("left").unwrap();
        let right = mounted.component("right").unwrap();
        let left_button = mounted.widget("left.increment").unwrap();
        let command = mounted
            .command_for_control_event(left_button, "activated")
            .unwrap();
        assert_eq!(
            mounted.dispatch_command(&mut root, command).unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        let count = mounted.property_decl(left, "count").unwrap().id;
        assert_eq!(mounted.property(left, count), Some(&UiValue::Int(1)));
        assert_eq!(mounted.property(right, count), Some(&UiValue::Int(0)));
    }

    #[test]
    fn parent_local_assignment_consumes_forwarded_child_action() {
        let source = r#"
            fvui 1;
            component Child {
                action fire();
                Button fire_button { on activated: self.fire(); }
            }
            component Parent {
                private property<int> count = 0;
                Window shell {
                    Column body {
                        Child child { on fire: self.count = self.count + 1; }
                        Text display { text: string(self.count); }
                    }
                }
            }
            ui { Parent parent {} }
        "#;
        let prepared = prepare_fvui_text(source).unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 50, 12));
        let mut mounted = prepared.mount(&mut root);
        let parent = mounted.component("parent").unwrap();
        let child = mounted.component("parent/shell/body/child").unwrap();
        let command = mounted.command_for_action(child, "fire").unwrap();
        assert_eq!(
            mounted.dispatch_command(&mut root, command).unwrap(),
            FvuiDispatchOutcome::LocalMutation { changed: true }
        );
        let count = mounted.property_decl(parent, "count").unwrap().id;
        assert_eq!(mounted.property(parent, count), Some(&UiValue::Int(1)));
        assert_eq!(
            root.static_text_value(mounted.widget("parent.display").unwrap())
                .as_deref(),
            Some("1")
        );
    }

    #[test]
    fn custom_factory_failure_is_atomic_and_duplicate_registration_is_non_destructive() {
        let source = "fvui 1; ui { demo.Badge badge { text: \"ok\"; } }";
        let resolver = MemorySourceResolver::new();
        let mut controls = ControlRegistry::standard();
        controls
            .register(
                crate::declarative::fvui::ControlSchema::custom(
                    "demo.Badge",
                    crate::declarative::fvui::ChildRule::None,
                )
                .property(
                    "text",
                    crate::declarative::fvui::schema_property(
                        crate::declarative::fvui::SchemaType::String,
                        Some(UiValue::String(String::new())),
                        UpdateImpact::MeasureArrange,
                    ),
                ),
            )
            .unwrap();
        let mut factories = ControlFactoryRegistry::new();
        factories
            .register("demo.Badge", |id, values: &BTreeMap<String, UiValue>, _| {
                let text = value_string(values, "text").unwrap_or_default();
                Ok(WidgetNode::from(StaticText::new(id, text)))
            })
            .unwrap();
        assert!(
            factories
                .register("demo.Badge", |_, _: &BTreeMap<String, UiValue>, _| {
                    Err("replacement must not install".into())
                })
                .is_err()
        );
        let prepared = prepare_fvui(FvuiDocumentRequest::new(
            "inline.fvui",
            source,
            &resolver,
            &controls,
            &factories,
        ))
        .unwrap();
        assert_eq!(prepared.widget_count(), 1);

        let missing = ControlFactoryRegistry::new();
        let root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let before = root.render();
        assert!(
            prepare_fvui(FvuiDocumentRequest::new(
                "inline.fvui",
                source,
                &resolver,
                &controls,
                &missing,
            ))
            .is_err()
        );
        assert_eq!(root.render(), before);
    }

    #[test]
    fn custom_factory_can_opt_into_retained_property_updates() {
        let source = r#"
            fvui 1;
            component Host {
                in-out property<string> label = "first";
                Window shell { demo.Badge badge { text: self.label; } }
            }
            ui { Host host {} }
        "#;
        let resolver = MemorySourceResolver::new();
        let mut controls = ControlRegistry::standard();
        let mut text = crate::declarative::fvui::schema_property(
            crate::declarative::fvui::SchemaType::String,
            Some(UiValue::String(String::new())),
            UpdateImpact::Paint,
        );
        text.bindable = true;
        controls
            .register(
                crate::declarative::fvui::ControlSchema::custom(
                    "demo.Badge",
                    crate::declarative::fvui::ChildRule::None,
                )
                .property("text", text),
            )
            .unwrap();
        let updates = Arc::new(AtomicUsize::new(0));
        let mut factories = ControlFactoryRegistry::new();
        factories
            .register(
                "demo.Badge",
                ReactiveBadgeFactory {
                    updates: Arc::clone(&updates),
                },
            )
            .unwrap();
        let prepared = prepare_fvui(FvuiDocumentRequest::new(
            "inline.fvui",
            source,
            &resolver,
            &controls,
            &factories,
        ))
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 40, 10));
        let mut mounted = prepared.mount(&mut root);
        let host = mounted.component("host").unwrap();
        mounted
            .set_property(&mut root, host, "label", UiValue::String("second".into()))
            .unwrap();
        assert_eq!(updates.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn reactive_updates_visit_only_the_dependency_indexed_target() {
        const CONTROL_COUNT: usize = 128;
        let mut source = String::from("fvui 1; component Host {");
        for index in 0..CONTROL_COUNT {
            source.push_str(&format!(
                "in-out property<string> value{index} = \"{index}\";"
            ));
        }
        source.push_str("Window shell { Column body {");
        for index in 0..CONTROL_COUNT {
            source.push_str(&format!(
                "demo.Badge badge{index} {{ text: self.value{index}; }}"
            ));
        }
        source.push_str("} } } ui { Host host {} }");

        let mut controls = ControlRegistry::standard();
        let mut text = crate::declarative::fvui::schema_property(
            crate::declarative::fvui::SchemaType::String,
            Some(UiValue::String(String::new())),
            UpdateImpact::Paint,
        );
        text.bindable = true;
        controls
            .register(
                crate::declarative::fvui::ControlSchema::custom(
                    "demo.Badge",
                    crate::declarative::fvui::ChildRule::None,
                )
                .property("text", text),
            )
            .unwrap();
        let updates = Arc::new(AtomicUsize::new(0));
        let mut factories = ControlFactoryRegistry::new();
        factories
            .register(
                "demo.Badge",
                ReactiveBadgeFactory {
                    updates: Arc::clone(&updates),
                },
            )
            .unwrap();
        let resolver = MemorySourceResolver::new();
        let prepared = prepare_fvui(FvuiDocumentRequest::new(
            "locality.fvui",
            &source,
            &resolver,
            &controls,
            &factories,
        ))
        .unwrap();
        let mut root = Root::new(crate::core::Rect::new(0, 0, 160, 50));
        let mut mounted = prepared.mount(&mut root);
        let host = mounted.component("host").unwrap();

        assert!(
            mounted
                .set_property(
                    &mut root,
                    host,
                    "value73",
                    UiValue::String("changed".into()),
                )
                .unwrap()
        );
        assert_eq!(updates.load(Ordering::Relaxed), 1);
        assert!(
            !mounted
                .set_property(
                    &mut root,
                    host,
                    "value73",
                    UiValue::String("changed".into()),
                )
                .unwrap()
        );
        assert_eq!(updates.load(Ordering::Relaxed), 1);
    }
}

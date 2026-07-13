use super::fvui::{PortableType, UiValue};
use super::*;

/// Retained widgets plus semantic bindings produced by a tracked UI build.
#[derive(Debug, Clone)]
pub struct UiBuildResult {
    widgets: Vec<WidgetNode>,
    mounted_ui: MountedUi,
}

impl UiBuildResult {
    #[must_use]
    pub(super) const fn new(widgets: Vec<WidgetNode>, mounted_ui: MountedUi) -> Self {
        Self {
            widgets,
            mounted_ui,
        }
    }

    #[must_use]
    pub const fn widgets(&self) -> &[WidgetNode] {
        self.widgets.as_slice()
    }

    #[must_use]
    pub const fn mounted_ui(&self) -> &MountedUi {
        &self.mounted_ui
    }

    #[must_use]
    pub fn into_parts(self) -> (Vec<WidgetNode>, MountedUi) {
        (self.widgets, self.mounted_ui)
    }

    #[must_use]
    pub fn into_mounted_ui(self) -> MountedUi {
        self.mounted_ui
    }
}

/// Semantic bindings for one mounted declarative UI snapshot.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MountedUi {
    fields: Vec<MountedUiField>,
    actions: Vec<MountedUiAction>,
}

impl MountedUi {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            fields: Vec::new(),
            actions: Vec::new(),
        }
    }

    #[must_use]
    pub fn fields(&self) -> &[MountedUiField] {
        &self.fields
    }

    #[must_use]
    pub fn actions(&self) -> &[MountedUiAction] {
        &self.actions
    }

    #[must_use]
    pub fn field(&self, key: &str) -> Option<&MountedUiField> {
        self.fields.iter().find(|field| field.key == key)
    }

    #[must_use]
    pub fn action(&self, key: &str) -> Option<&MountedUiAction> {
        self.actions.iter().find(|action| action.key == key)
    }

    #[must_use]
    pub fn action_for_command(&self, command: CommandId) -> Option<&MountedUiAction> {
        self.actions.iter().find(|action| action.command == command)
    }

    #[must_use]
    pub fn action_result_for_command(
        &self,
        command: CommandId,
        root: &Root,
    ) -> Option<MountedUiActionResult> {
        let action = self.action_for_command(command)?;
        Some(MountedUiActionResult::new(
            action.clone(),
            self.read_state(root),
        ))
    }

    pub fn action_result_for_command_checked(
        &self,
        command: CommandId,
        root: &Root,
    ) -> Result<Option<MountedUiActionResult>, MountedUiError> {
        let Some(action) = self.action_for_command(command) else {
            return Ok(None);
        };
        Ok(Some(MountedUiActionResult::new(
            action.clone(),
            self.read_state_checked(root)?,
        )))
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.actions.is_empty()
    }

    #[must_use]
    pub fn read_state(&self, root: &Root) -> FormState {
        let mut state = FormState::new();
        for field in &self.fields {
            if let Some(value) = value_from_root_kind(root, field.widget_id, field.kind) {
                state.set(field.key.clone(), value);
            }
        }
        state
    }

    pub fn read_state_checked(&self, root: &Root) -> Result<FormState, MountedUiError> {
        let mut state = FormState::new();
        for field in &self.fields {
            let value =
                value_from_root_kind(root, field.widget_id, field.kind).ok_or_else(|| {
                    MountedUiError::MissingField {
                        key: field.key.clone(),
                        widget_id: field.widget_id,
                    }
                })?;
            field
                .validate_value(&value)
                .map_err(|source| MountedUiError::InvalidField {
                    key: field.key.clone(),
                    source,
                })?;
            state.set(field.key.clone(), value);
        }
        Ok(state)
    }

    /// Reads a tracked Rust-native form through the portable typed value
    /// boundary used by canonical `.fvui` components.
    ///
    /// Native builders remain language-specific conveniences, but their
    /// supported field kinds do not require callers to reimplement the old
    /// string conversions when interoperating with typed host state.
    pub fn read_typed_state(
        &self,
        root: &Root,
    ) -> Result<BTreeMap<String, UiValue>, MountedUiError> {
        let state = self.read_state_checked(root)?;
        self.fields
            .iter()
            .map(|field| {
                let value = state
                    .get(field.key())
                    .ok_or_else(|| MountedUiError::MissingField {
                        key: field.key.clone(),
                        widget_id: field.widget_id,
                    })?;
                field
                    .typed_value(value)
                    .map(|value| (field.key.clone(), value))
                    .map_err(|source| MountedUiError::InvalidField {
                        key: field.key.clone(),
                        source,
                    })
            })
            .collect()
    }

    pub(super) fn push_field(&mut self, field: MountedUiField) -> Result<(), MountedUiError> {
        if field.key.contains('.')
            && let Some(existing) = self.field(&field.key)
        {
            return Err(MountedUiError::DuplicateFieldKey {
                key: field.key,
                existing_widget_id: existing.widget_id,
                new_widget_id: field.widget_id,
            });
        }
        self.fields.push(field);
        Ok(())
    }

    pub(super) fn push_action(&mut self, action: MountedUiAction) -> Result<(), MountedUiError> {
        if action.key.contains('.')
            && let Some(existing) = self.action(&action.key)
        {
            return Err(MountedUiError::DuplicateActionKey {
                key: action.key,
                existing_command: existing.command,
                new_command: action.command,
            });
        }
        if let Some(existing) = self.action_for_command(action.command)
            && existing.key != action.key
        {
            return Err(MountedUiError::ConflictingActionCommand {
                command: action.command,
                existing_key: existing.key.clone(),
                new_key: action.key,
            });
        }
        self.actions.push(action);
        Ok(())
    }
}

/// Semantic modeless action plus field state captured from a mounted UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountedUiActionResult {
    action: MountedUiAction,
    state: FormState,
}

impl MountedUiActionResult {
    #[must_use]
    pub const fn new(action: MountedUiAction, state: FormState) -> Self {
        Self { action, state }
    }

    #[must_use]
    pub const fn action(&self) -> &MountedUiAction {
        &self.action
    }

    #[must_use]
    pub fn key(&self) -> &str {
        self.action.key()
    }

    #[must_use]
    pub fn action_key(&self) -> &str {
        self.key()
    }

    #[must_use]
    pub fn label(&self) -> &str {
        self.action.label()
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.action.command()
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.action.role()
    }

    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.action.context()
    }

    #[must_use]
    pub const fn state(&self) -> &FormState {
        &self.state
    }

    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.state.get(key)
    }

    #[must_use]
    pub fn is(&self, key: &str) -> bool {
        self.action.key() == key
    }

    #[must_use]
    pub fn into_state(self) -> FormState {
        self.state
    }

    /// Copies this result's captured field values into another state object.
    ///
    /// This uses the state snapshot already stored in the action result. It
    /// does not reread retained widgets or reconcile declarative UI.
    pub fn apply_to_state(&self, state: &mut FormState) -> bool {
        for (key, value) in self.state.values() {
            state.set(key.clone(), value.clone());
        }
        !self.state.values().is_empty()
    }

    /// Updates application data from this result's captured field state.
    ///
    /// This is a convenience wrapper around [`FormData::update_from_form_state`]
    /// and deliberately keeps action policy with the caller: applications still
    /// decide which action keys should commit, ignore, close, or remount.
    pub fn update_data<D: FormData>(&self, data: &mut D) -> Result<(), D::Error> {
        data.update_from_form_state(&self.state)
    }
}

/// One semantic field in a mounted declarative UI snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountedUiField {
    key: String,
    label: String,
    label_id: WidgetId,
    widget_id: WidgetId,
    kind: FormFieldKind,
    state_type: FormStateType,
    required: bool,
    context: Option<String>,
    control: Option<FormControlSpec>,
}

impl MountedUiField {
    #[must_use]
    pub(super) fn from_form_field_spec(
        field: &FormFieldSpec,
        base_id: WidgetId,
        index: usize,
        context: Option<String>,
    ) -> Self {
        Self {
            key: field.key().to_string(),
            label: field.label().to_string(),
            label_id: keyed_or_indexed_widget_id(
                base_id,
                FIELD_LABEL_KEY_NAMESPACE,
                Some(field.key()),
                FIELD_LABEL_OFFSET + index as u64 * FIELD_STRIDE,
            ),
            widget_id: keyed_or_indexed_widget_id(
                base_id,
                FIELD_INPUT_KEY_NAMESPACE,
                Some(field.key()),
                FIELD_INPUT_OFFSET + index as u64 * FIELD_STRIDE,
            ),
            kind: field.kind(),
            state_type: field.state_type(),
            required: field.required_value(),
            context,
            control: Some(field.control().clone()),
        }
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn label_id(&self) -> WidgetId {
        self.label_id
    }

    #[must_use]
    pub const fn widget_id(&self) -> WidgetId {
        self.widget_id
    }

    #[must_use]
    pub const fn control_id(&self) -> WidgetId {
        self.widget_id
    }

    #[must_use]
    pub const fn kind(&self) -> FormFieldKind {
        self.kind
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        self.state_type
    }

    /// Returns the portable type corresponding to this native form field.
    #[must_use]
    pub const fn portable_type(&self) -> PortableType {
        match self.state_type {
            FormStateType::String => PortableType::String,
            FormStateType::I64 | FormStateType::Usize => PortableType::Int,
            FormStateType::Bool => PortableType::Bool,
        }
    }

    #[must_use]
    pub const fn required(&self) -> bool {
        self.required
    }

    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    fn validate_value(&self, value: &str) -> Result<(), FormDataError> {
        if let Some(control) = &self.control {
            control.validate_state_value(&self.key, value)
        } else {
            validate_state_type_value(&self.key, self.state_type, self.required, value)
        }
    }

    fn typed_value(&self, value: &str) -> Result<UiValue, FormDataError> {
        self.validate_value(value)?;
        match self.state_type {
            FormStateType::String => Ok(UiValue::String(value.to_string())),
            FormStateType::I64 => value
                .parse::<i64>()
                .map(UiValue::Int)
                .map_err(|error| FormDataError::invalid_value(&self.key, error)),
            FormStateType::Bool => parse_bool(value)
                .map(UiValue::Bool)
                .ok_or_else(|| FormDataError::invalid_value(&self.key, "expected true or false")),
            FormStateType::Usize => value
                .parse::<usize>()
                .map_err(|error| FormDataError::invalid_value(&self.key, error))
                .and_then(|value| {
                    i64::try_from(value)
                        .map(UiValue::Int)
                        .map_err(|error| FormDataError::invalid_value(&self.key, error))
                }),
        }
    }
}

/// One semantic action in a mounted declarative UI snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountedUiAction {
    key: String,
    label: String,
    button_id: WidgetId,
    command: CommandId,
    role: ButtonRole,
    context: Option<String>,
}

impl MountedUiAction {
    #[must_use]
    pub(super) fn from_form_action_spec(
        action: &FormActionSpec,
        base_id: WidgetId,
        index: usize,
        policy: ActionCommandPolicy,
        context: Option<String>,
    ) -> Option<Self> {
        let key = action.action_key()?;
        Some(Self {
            key: key.to_string(),
            label: action.label().to_string(),
            button_id: keyed_or_indexed_widget_id(
                base_id,
                ACTION_BUTTON_KEY_NAMESPACE,
                Some(key),
                BUTTON_OFFSET + index as u64 * BUTTON_STRIDE,
            ),
            command: action.command_for_policy(base_id, policy),
            role: action.role_value(),
            context,
        })
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn button_id(&self) -> WidgetId {
        self.button_id
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.role
    }

    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }
}

/// Error reported while building or reading tracked declarative UI bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MountedUiError {
    DuplicateFieldKey {
        key: String,
        existing_widget_id: WidgetId,
        new_widget_id: WidgetId,
    },
    DuplicateActionKey {
        key: String,
        existing_command: CommandId,
        new_command: CommandId,
    },
    ConflictingActionCommand {
        command: CommandId,
        existing_key: String,
        new_key: String,
    },
    MissingField {
        key: String,
        widget_id: WidgetId,
    },
    InvalidField {
        key: String,
        source: FormDataError,
    },
}

impl fmt::Display for MountedUiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateFieldKey {
                key,
                existing_widget_id,
                new_widget_id,
            } => write!(
                formatter,
                "duplicate mounted declarative field key `{key}` for widgets {:?} and {:?}",
                existing_widget_id, new_widget_id
            ),
            Self::DuplicateActionKey {
                key,
                existing_command,
                new_command,
            } => write!(
                formatter,
                "duplicate mounted declarative action key `{key}` for commands {:?} and {:?}",
                existing_command, new_command
            ),
            Self::ConflictingActionCommand {
                command,
                existing_key,
                new_key,
            } => write!(
                formatter,
                "conflicting declarative action command {:?}: `{existing_key}` and `{new_key}`",
                command
            ),
            Self::MissingField { key, widget_id } => write!(
                formatter,
                "mounted declarative field `{key}` with widget id {:?} is not present",
                widget_id
            ),
            Self::InvalidField { key, source } => {
                write!(
                    formatter,
                    "invalid mounted declarative field `{key}`: {source}"
                )
            }
        }
    }
}

impl Error for MountedUiError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidField { source, .. } => Some(source),
            Self::DuplicateFieldKey { .. }
            | Self::DuplicateActionKey { .. }
            | Self::ConflictingActionCommand { .. }
            | Self::MissingField { .. } => None,
        }
    }
}

pub(super) fn collect_form_spec_bindings(
    form: &FormSpec,
    mounted: &mut MountedUi,
    context: Option<String>,
    policy: ActionCommandPolicy,
) -> Result<(), MountedUiError> {
    let base_id = form.id_hint().unwrap_or(DEFAULT_DIALOG_ID);
    for (index, field) in form.field_specs().iter().enumerate() {
        mounted.push_field(MountedUiField::from_form_field_spec(
            field,
            base_id,
            index,
            context.clone(),
        ))?;
    }
    for (index, action) in form.action_specs().iter().enumerate() {
        if let Some(action) =
            MountedUiAction::from_form_action_spec(action, base_id, index, policy, context.clone())
        {
            mounted.push_action(action)?;
        }
    }
    Ok(())
}

fn validate_state_type_value(
    key: &str,
    state_type: FormStateType,
    required: bool,
    value: &str,
) -> Result<(), FormDataError> {
    match state_type {
        FormStateType::String if required && value.is_empty() => {
            Err(FormDataError::invalid_value(key, "required value is empty"))
        }
        FormStateType::String => Ok(()),
        FormStateType::I64 => value
            .parse::<i64>()
            .map(|_| ())
            .map_err(|err| FormDataError::invalid_value(key, err)),
        FormStateType::Bool => parse_bool(value)
            .map(|_| ())
            .ok_or_else(|| FormDataError::invalid_value(key, "expected true or false")),
        FormStateType::Usize => value
            .parse::<usize>()
            .map(|_| ())
            .map_err(|err| FormDataError::invalid_value(key, err)),
    }
}

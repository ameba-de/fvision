use super::*;

/// Data-shaped semantic form specification.
///
/// This is intentionally limited to serializable-style values: title, fields,
/// actions, initial values, and sizing hints. Rich Rust-only hooks such as
/// custom validators remain in the builder layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormSpec {
    title: String,
    state_name: Option<String>,
    id: Option<WidgetId>,
    width_policy: Option<AxisSizePolicy>,
    height_policy: Option<AxisSizePolicy>,
    viewport_margin: LayoutInsets,
    help_ctx: HelpContext,
    label_width: Option<u16>,
    input_width: Option<u16>,
    fields: Vec<FormFieldSpec>,
    actions: Vec<FormActionSpec>,
}

/// State value type exposed by a data-shaped form field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormStateType {
    String,
    I64,
    Bool,
    Usize,
}

/// Metadata for one state-backed field in a data-shaped form specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormStateField<'a> {
    key: &'a str,
    label: &'a str,
    state_type: FormStateType,
    required: bool,
}

impl<'a> FormStateField<'a> {
    #[must_use]
    pub const fn new(
        key: &'a str,
        label: &'a str,
        state_type: FormStateType,
        required: bool,
    ) -> Self {
        Self {
            key,
            label,
            state_type,
            required,
        }
    }

    #[must_use]
    pub const fn key(&self) -> &'a str {
        self.key
    }

    #[must_use]
    pub const fn label(&self) -> &'a str {
        self.label
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        self.state_type
    }

    #[must_use]
    pub const fn required(&self) -> bool {
        self.required
    }
}

/// Metadata for one keyed semantic action in a data-shaped form specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormActionBinding<'a> {
    key: &'a str,
    label: &'a str,
    role: ButtonRole,
    command_hint: Option<CommandId>,
    width_hint: Option<u16>,
}

impl<'a> FormActionBinding<'a> {
    #[must_use]
    pub const fn new(
        key: &'a str,
        label: &'a str,
        role: ButtonRole,
        command_hint: Option<CommandId>,
        width_hint: Option<u16>,
    ) -> Self {
        Self {
            key,
            label,
            role,
            command_hint,
            width_hint,
        }
    }

    #[must_use]
    pub const fn key(&self) -> &'a str {
        self.key
    }

    #[must_use]
    pub const fn label(&self) -> &'a str {
        self.label
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.role
    }

    #[must_use]
    pub const fn command_hint(&self) -> Option<CommandId> {
        self.command_hint
    }

    #[must_use]
    pub const fn width_hint(&self) -> Option<u16> {
        self.width_hint
    }
}

/// Borrowed inspection view for a complete data-shaped form specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormSpecSchema<'a> {
    title: &'a str,
    state_name: Option<&'a str>,
    id_hint: Option<WidgetId>,
    width_policy: Option<AxisSizePolicy>,
    height_policy: Option<AxisSizePolicy>,
    viewport_margin: LayoutInsets,
    help_context: HelpContext,
    label_width_hint: Option<u16>,
    input_width_hint: Option<u16>,
    fields: &'a [FormFieldSpec],
    actions: &'a [FormActionSpec],
}

impl<'a> FormSpecSchema<'a> {
    #[must_use]
    pub(super) fn from_spec(spec: &'a FormSpec) -> Self {
        Self {
            title: &spec.title,
            state_name: spec.state_name.as_deref(),
            id_hint: spec.id,
            width_policy: spec.width_policy,
            height_policy: spec.height_policy,
            viewport_margin: spec.viewport_margin,
            help_context: spec.help_ctx,
            label_width_hint: spec.label_width,
            input_width_hint: spec.input_width,
            fields: &spec.fields,
            actions: &spec.actions,
        }
    }

    #[must_use]
    pub const fn title(&self) -> &'a str {
        self.title
    }

    #[must_use]
    pub const fn state_name(&self) -> Option<&'a str> {
        self.state_name
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id_hint
    }

    #[must_use]
    pub const fn width_policy(&self) -> Option<AxisSizePolicy> {
        self.width_policy
    }

    #[must_use]
    pub const fn height_policy(&self) -> Option<AxisSizePolicy> {
        self.height_policy
    }

    #[must_use]
    pub const fn viewport_margin(&self) -> LayoutInsets {
        self.viewport_margin
    }

    #[must_use]
    pub const fn help_context(&self) -> HelpContext {
        self.help_context
    }

    #[must_use]
    pub const fn label_width_hint(&self) -> Option<u16> {
        self.label_width_hint
    }

    #[must_use]
    pub const fn input_width_hint(&self) -> Option<u16> {
        self.input_width_hint
    }

    #[must_use]
    pub const fn field_specs(&self) -> &'a [FormFieldSpec] {
        self.fields
    }

    #[must_use]
    pub const fn action_specs(&self) -> &'a [FormActionSpec] {
        self.actions
    }

    #[must_use]
    pub fn field_spec(&self, key: &str) -> Option<&'a FormFieldSpec> {
        self.fields.iter().find(|field| field.key() == key)
    }

    #[must_use]
    pub fn action_spec(&self, key: &str) -> Option<&'a FormActionSpec> {
        self.actions
            .iter()
            .find(|action| action.action_key() == Some(key))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = FormStateField<'a>> {
        self.fields.iter().map(FormFieldSpec::state_field)
    }

    pub fn action_schema(&self) -> impl Iterator<Item = FormActionBinding<'a>> {
        self.actions
            .iter()
            .filter_map(FormActionSpec::action_binding)
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        for field in self.fields {
            field.validate_state_value(state)?;
        }
        Ok(())
    }
}

impl FormSpec {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            state_name: None,
            id: None,
            width_policy: None,
            height_policy: None,
            viewport_margin: LayoutInsets::all(1),
            help_ctx: HC_NO_CONTEXT,
            label_width: None,
            input_width: None,
            fields: Vec::new(),
            actions: Vec::new(),
        }
    }

    #[must_use]
    pub fn state(mut self, name: impl Into<String>) -> Self {
        self.state_name = Some(name.into());
        self
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn width_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.width_policy = Some(policy);
        self
    }

    #[must_use]
    pub const fn height_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.height_policy = Some(policy);
        self
    }

    #[must_use]
    pub const fn viewport_margin(mut self, margin: LayoutInsets) -> Self {
        self.viewport_margin = margin;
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
    pub const fn label_width(mut self, width: u16) -> Self {
        self.label_width = Some(width);
        self
    }

    #[must_use]
    pub const fn input_width(mut self, width: u16) -> Self {
        self.input_width = Some(width);
        self
    }

    #[must_use]
    pub fn field(mut self, field: FormFieldSpec) -> Self {
        self.fields.push(field);
        self
    }

    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = FormFieldSpec>) -> Self {
        self.fields.extend(fields);
        self
    }

    #[must_use]
    pub fn action(mut self, action: FormActionSpec) -> Self {
        self.actions.push(action);
        self
    }

    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = FormActionSpec>) -> Self {
        self.actions.extend(actions);
        self
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.fields = self
            .fields
            .into_iter()
            .map(|field| field.bind(state))
            .collect();
        self
    }

    pub fn bind_checked(mut self, state: &FormState) -> Result<Self, FormDataError> {
        self.fields = self
            .fields
            .into_iter()
            .map(|field| field.bind_checked(state))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self)
    }

    #[must_use]
    pub fn initial_state(&self) -> FormState {
        FormState::from_pairs(
            self.fields
                .iter()
                .map(|field| (field.key().to_string(), field.initial_value())),
        )
    }

    pub fn state_fields(&self) -> impl Iterator<Item = (&str, FormStateType)> {
        self.fields
            .iter()
            .map(|field| (field.key(), field.state_type()))
    }

    pub fn state_schema(&self) -> impl Iterator<Item = FormStateField<'_>> {
        self.fields.iter().map(FormFieldSpec::state_field)
    }

    pub fn action_bindings(&self) -> impl Iterator<Item = (&str, &str, ButtonRole)> {
        self.actions.iter().filter_map(|action| {
            action
                .action_key()
                .map(|key| (key, action.label(), action.role_value()))
        })
    }

    pub fn action_schema(&self) -> impl Iterator<Item = FormActionBinding<'_>> {
        self.actions
            .iter()
            .filter_map(FormActionSpec::action_binding)
    }

    #[must_use]
    pub fn schema(&self) -> FormSpecSchema<'_> {
        FormSpecSchema::from_spec(self)
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn state_name(&self) -> Option<&str> {
        self.state_name.as_deref()
    }

    #[must_use]
    pub const fn id_value(&self) -> Option<WidgetId> {
        self.id
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.id
    }

    #[must_use]
    pub const fn width_policy_value(&self) -> Option<AxisSizePolicy> {
        self.width_policy
    }

    #[must_use]
    pub const fn height_policy_value(&self) -> Option<AxisSizePolicy> {
        self.height_policy
    }

    #[must_use]
    pub const fn viewport_margin_value(&self) -> LayoutInsets {
        self.viewport_margin
    }

    #[must_use]
    pub const fn help_context(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn label_width_value(&self) -> Option<u16> {
        self.label_width
    }

    #[must_use]
    pub const fn label_width_hint(&self) -> Option<u16> {
        self.label_width
    }

    #[must_use]
    pub const fn input_width_value(&self) -> Option<u16> {
        self.input_width
    }

    #[must_use]
    pub const fn input_width_hint(&self) -> Option<u16> {
        self.input_width
    }

    #[must_use]
    pub fn field_specs(&self) -> &[FormFieldSpec] {
        &self.fields
    }

    #[must_use]
    pub fn action_specs(&self) -> &[FormActionSpec] {
        &self.actions
    }

    #[must_use]
    pub fn field_spec(&self, key: &str) -> Option<&FormFieldSpec> {
        self.fields.iter().find(|field| field.key() == key)
    }

    #[must_use]
    pub fn action_spec(&self, key: &str) -> Option<&FormActionSpec> {
        self.actions
            .iter()
            .find(|action| action.action_key() == Some(key))
    }

    pub fn validate(&self) -> Result<(), FormSpecError> {
        let mut field_keys = BTreeSet::new();
        for (index, field) in self.fields.iter().enumerate() {
            if field.key.is_empty() {
                return Err(FormSpecError::EmptyFieldKey { index });
            }
            if !field_keys.insert(field.key.clone()) {
                return Err(FormSpecError::DuplicateFieldKey {
                    key: field.key.clone(),
                });
            }
            field.control.validate(&field.key)?;
        }

        let mut action_keys = BTreeSet::new();
        for (index, action) in self.actions.iter().enumerate() {
            if let Some(key) = &action.key {
                if key.is_empty() {
                    return Err(FormSpecError::EmptyActionKey { index });
                }
                if !action_keys.insert(key.clone()) {
                    return Err(FormSpecError::DuplicateActionKey { key: key.clone() });
                }
            }
        }

        Ok(())
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        self.schema().validate_state(state)
    }

    pub fn into_model(self) -> Result<FormModel, FormSpecError> {
        self.validate()?;
        let mut model = form(self.title).help_ctx(self.help_ctx);
        if let Some(id) = self.id {
            model = model.id(id);
        }
        if let Some(policy) = self.width_policy {
            model = model.width_policy(policy);
        }
        if let Some(policy) = self.height_policy {
            model = model.height_policy(policy);
        }
        model = model.viewport_margin(self.viewport_margin);
        if let Some(width) = self.label_width {
            model = model.label_width(width);
        }
        if let Some(width) = self.input_width {
            model = model.input_width(width);
        }
        Ok(model
            .fields(self.fields.into_iter().map(FormFieldSpec::into_field))
            .actions(self.actions.into_iter().map(FormActionSpec::into_button)))
    }

    pub fn build(self) -> Result<FormDialog, FormSpecError> {
        Ok(self.into_model()?.build())
    }

    pub(super) fn build_retained_layout(self) -> Result<BorderBox, FormSpecError> {
        Ok(self.into_model()?.into_builder().build_retained_layout())
    }

    pub(super) fn with_action_command_policy(mut self, policy: ActionCommandPolicy) -> Self {
        let base_id = self.id.unwrap_or(DEFAULT_DIALOG_ID);
        for action in &mut self.actions {
            action.apply_command_policy(base_id, policy);
        }
        self
    }

    pub(super) fn with_key_prefix(mut self, prefix: &str) -> Self {
        for field in &mut self.fields {
            field.prefix_key(prefix);
        }
        for action in &mut self.actions {
            action.prefix_key(prefix);
        }
        self
    }

    pub(super) fn preferred_body_height(&self) -> u16 {
        self.clone()
            .into_model()
            .map_or(1, |model| model.preferred_body_height())
    }
}

/// One field in a data-shaped semantic form specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldSpec {
    key: String,
    label: String,
    control: FormControlSpec,
}

impl FormFieldSpec {
    #[must_use]
    pub fn new(key: impl Into<String>, label: impl Into<String>, control: FormControlSpec) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            control,
        }
    }

    #[must_use]
    pub fn text(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self::new(key, label, FormControlSpec::text(value))
    }

    #[must_use]
    pub fn integer(key: impl Into<String>, label: impl Into<String>, value: i64) -> Self {
        Self::new(key, label, FormControlSpec::integer(value))
    }

    #[must_use]
    pub fn checkbox(key: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        Self::new(key, label, FormControlSpec::checkbox(checked))
    }

    #[must_use]
    pub fn choice(
        key: impl Into<String>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self::new(key, label, FormControlSpec::choice(items))
    }

    #[must_use]
    pub fn select(
        key: impl Into<String>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self::new(key, label, FormControlSpec::select(items))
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
    pub const fn control(&self) -> &FormControlSpec {
        &self.control
    }

    #[must_use]
    pub const fn kind(&self) -> FormFieldKind {
        self.control.kind()
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        self.control.state_type()
    }

    #[must_use]
    pub fn state_field(&self) -> FormStateField<'_> {
        FormStateField::new(
            &self.key,
            &self.label,
            self.state_type(),
            self.required_value(),
        )
    }

    #[must_use]
    pub const fn required_value(&self) -> bool {
        self.control.required_value()
    }

    #[must_use]
    pub fn initial_value(&self) -> String {
        self.control.initial_value()
    }

    #[must_use]
    pub fn with_control(mut self, control: FormControlSpec) -> Self {
        self.control = control;
        self
    }

    #[must_use]
    pub fn bind(mut self, state: &FormState) -> Self {
        self.control = self.control.bind(&self.key, state);
        self
    }

    pub fn bind_checked(self, state: &FormState) -> Result<Self, FormDataError> {
        self.validate_state_value(state)?;
        Ok(self.bind(state))
    }

    pub fn validate_state_value(&self, state: &FormState) -> Result<(), FormDataError> {
        match state.get(&self.key) {
            Some(value) => self.control.validate_state_value(&self.key, value),
            None if self.required_value() => Err(FormDataError::missing_key(&self.key)),
            None => Ok(()),
        }
    }

    fn into_field(self) -> FormFieldBuilder {
        field(self.key, self.label, self.control.into_builder())
    }

    fn prefix_key(&mut self, prefix: &str) {
        self.key = format!("{prefix}.{}", self.key);
    }
}

/// One control in a data-shaped semantic form specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormControlSpec {
    Text {
        value: String,
        max_len: usize,
        width: Option<u16>,
        password: bool,
        required: bool,
    },
    Integer {
        value: i64,
        range: Option<(i64, i64)>,
        width: Option<u16>,
    },
    CheckBox {
        checked: bool,
        width: Option<u16>,
    },
    Choice {
        items: Vec<String>,
        selected: usize,
        width: Option<u16>,
        height: Option<u16>,
    },
    Select {
        items: Vec<String>,
        selected: usize,
        width: Option<u16>,
    },
}

impl FormControlSpec {
    #[must_use]
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text {
            value: value.into(),
            max_len: 255,
            width: None,
            password: false,
            required: false,
        }
    }

    #[must_use]
    pub const fn integer(value: i64) -> Self {
        Self::Integer {
            value,
            range: None,
            width: None,
        }
    }

    #[must_use]
    pub const fn checkbox(checked: bool) -> Self {
        Self::CheckBox {
            checked,
            width: None,
        }
    }

    #[must_use]
    pub fn choice(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::Choice {
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            width: None,
            height: None,
        }
    }

    #[must_use]
    pub fn select(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::Select {
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            width: None,
        }
    }

    #[must_use]
    pub const fn kind(&self) -> FormFieldKind {
        match self {
            Self::Text { .. } | Self::Integer { .. } => FormFieldKind::Text,
            Self::CheckBox { .. } => FormFieldKind::Bool,
            Self::Choice { .. } => FormFieldKind::Choice,
            Self::Select { .. } => FormFieldKind::Select,
        }
    }

    #[must_use]
    pub const fn state_type(&self) -> FormStateType {
        match self {
            Self::Text { .. } => FormStateType::String,
            Self::Integer { .. } => FormStateType::I64,
            Self::CheckBox { .. } => FormStateType::Bool,
            Self::Choice { .. } | Self::Select { .. } => FormStateType::Usize,
        }
    }

    #[must_use]
    pub const fn required_value(&self) -> bool {
        match self {
            Self::Text { required, .. } => *required,
            Self::Integer { .. }
            | Self::CheckBox { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => false,
        }
    }

    #[must_use]
    pub fn initial_value(&self) -> String {
        match self {
            Self::Text { value, .. } => value.clone(),
            Self::Integer { value, .. } => value.to_string(),
            Self::CheckBox { checked, .. } => checked.to_string(),
            Self::Choice { selected, .. } | Self::Select { selected, .. } => selected.to_string(),
        }
    }

    #[must_use]
    pub fn text_value(&self) -> Option<&str> {
        match self {
            Self::Text { value, .. } => Some(value),
            Self::Integer { .. }
            | Self::CheckBox { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => None,
        }
    }

    #[must_use]
    pub const fn integer_value(&self) -> Option<i64> {
        match self {
            Self::Integer { value, .. } => Some(*value),
            Self::Text { .. }
            | Self::CheckBox { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => None,
        }
    }

    #[must_use]
    pub const fn checked_value(&self) -> Option<bool> {
        match self {
            Self::CheckBox { checked, .. } => Some(*checked),
            Self::Text { .. }
            | Self::Integer { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => None,
        }
    }

    #[must_use]
    pub fn items(&self) -> Option<&[String]> {
        match self {
            Self::Choice { items, .. } | Self::Select { items, .. } => Some(items),
            Self::Text { .. } | Self::Integer { .. } | Self::CheckBox { .. } => None,
        }
    }

    #[must_use]
    pub const fn selected_value(&self) -> Option<usize> {
        match self {
            Self::Choice { selected, .. } | Self::Select { selected, .. } => Some(*selected),
            Self::Text { .. } | Self::Integer { .. } | Self::CheckBox { .. } => None,
        }
    }

    #[must_use]
    pub const fn max_len_value(&self) -> Option<usize> {
        match self {
            Self::Text { max_len, .. } => Some(*max_len),
            Self::Integer { .. }
            | Self::CheckBox { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => None,
        }
    }

    #[must_use]
    pub const fn password_value(&self) -> bool {
        match self {
            Self::Text { password, .. } => *password,
            Self::Integer { .. }
            | Self::CheckBox { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => false,
        }
    }

    #[must_use]
    pub const fn range_value(&self) -> Option<(i64, i64)> {
        match self {
            Self::Integer { range, .. } => *range,
            Self::Text { .. }
            | Self::CheckBox { .. }
            | Self::Choice { .. }
            | Self::Select { .. } => None,
        }
    }

    #[must_use]
    pub const fn width_value(&self) -> Option<u16> {
        match self {
            Self::Text { width, .. }
            | Self::Integer { width, .. }
            | Self::CheckBox { width, .. }
            | Self::Choice { width, .. }
            | Self::Select { width, .. } => *width,
        }
    }

    #[must_use]
    pub const fn width_hint(&self) -> Option<u16> {
        self.width_value()
    }

    #[must_use]
    pub const fn height_value(&self) -> Option<u16> {
        match self {
            Self::Choice { height, .. } => *height,
            Self::Text { .. }
            | Self::Integer { .. }
            | Self::CheckBox { .. }
            | Self::Select { .. } => None,
        }
    }

    #[must_use]
    pub const fn height_hint(&self) -> Option<u16> {
        self.height_value()
    }

    pub fn validate_state_value(&self, key: &str, value: &str) -> Result<(), FormDataError> {
        match self {
            Self::Text {
                max_len, required, ..
            } => {
                if *required && value.is_empty() {
                    return Err(FormDataError::invalid_value(key, "required value is empty"));
                }
                let len = value.chars().count();
                if len > *max_len {
                    return Err(FormDataError::invalid_value(
                        key,
                        format_args!("text length {len} exceeds maximum {max_len}"),
                    ));
                }
                Ok(())
            }
            Self::Integer { range, .. } => {
                let parsed = value
                    .parse::<i64>()
                    .map_err(|err| FormDataError::invalid_value(key, err))?;
                if let Some((min, max)) = range
                    && (parsed < *min || parsed > *max)
                {
                    return Err(FormDataError::invalid_value(
                        key,
                        format_args!("expected integer in range {min}..={max}"),
                    ));
                }
                Ok(())
            }
            Self::CheckBox { .. } => parse_bool(value)
                .map(|_| ())
                .ok_or_else(|| FormDataError::invalid_value(key, "expected true or false")),
            Self::Choice { items, .. } | Self::Select { items, .. } => {
                let selected = value
                    .parse::<usize>()
                    .map_err(|err| FormDataError::invalid_value(key, err))?;
                if selected >= items.len() {
                    return Err(FormDataError::invalid_value(
                        key,
                        format_args!(
                            "selected index {selected} is out of range for {} items",
                            items.len()
                        ),
                    ));
                }
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn max_len(mut self, new_max_len: usize) -> Self {
        if let Self::Text { max_len, .. } = &mut self {
            *max_len = new_max_len;
        }
        self
    }

    #[must_use]
    pub fn password(mut self, enable: bool) -> Self {
        if let Self::Text { password, .. } = &mut self {
            *password = enable;
        }
        self
    }

    #[must_use]
    pub fn required(mut self) -> Self {
        if let Self::Text { required, .. } = &mut self {
            *required = true;
        }
        self
    }

    #[must_use]
    pub fn range(mut self, min: i64, max: i64) -> Self {
        if let Self::Integer { range, .. } = &mut self {
            *range = Some((min, max));
        }
        self
    }

    #[must_use]
    pub fn selected(mut self, new_selected: usize) -> Self {
        match &mut self {
            Self::Choice { selected, .. } | Self::Select { selected, .. } => {
                *selected = new_selected;
            }
            Self::Text { .. } | Self::Integer { .. } | Self::CheckBox { .. } => {}
        }
        self
    }

    #[must_use]
    pub fn width(mut self, new_width: u16) -> Self {
        match &mut self {
            Self::Text { width, .. }
            | Self::Integer { width, .. }
            | Self::CheckBox { width, .. }
            | Self::Choice { width, .. }
            | Self::Select { width, .. } => *width = Some(new_width),
        }
        self
    }

    #[must_use]
    pub fn height(mut self, new_height: u16) -> Self {
        if let Self::Choice { height, .. } = &mut self {
            *height = Some(new_height);
        }
        self
    }

    #[must_use]
    pub fn bind(mut self, key: &str, state: &FormState) -> Self {
        match &mut self {
            Self::Text { value, .. } => {
                if let Some(bound) = state.get(key) {
                    *value = bound.to_string();
                }
            }
            Self::Integer { value, .. } => {
                if let Ok(Some(bound)) = state.get_i64(key) {
                    *value = bound;
                }
            }
            Self::CheckBox { checked, .. } => {
                if let Some(bound) = state.get_bool(key) {
                    *checked = bound;
                }
            }
            Self::Choice { selected, .. } | Self::Select { selected, .. } => {
                if let Ok(Some(bound)) = state.get_usize(key) {
                    *selected = bound;
                }
            }
        }
        self
    }

    fn validate(&self, key: &str) -> Result<(), FormSpecError> {
        match self {
            Self::Integer {
                range: Some((min, max)),
                ..
            } if min > max => Err(FormSpecError::InvalidIntegerRange {
                key: key.to_string(),
                min: *min,
                max: *max,
            }),
            Self::Choice {
                items, selected, ..
            }
            | Self::Select {
                items, selected, ..
            } => validate_items(key, items, *selected),
            Self::Text { .. } | Self::Integer { .. } | Self::CheckBox { .. } => Ok(()),
        }
    }

    fn into_builder(self) -> FormControlBuilder {
        match self {
            Self::Text {
                value,
                max_len,
                width,
                password,
                required,
            } => {
                let mut input = crate::declarative::input()
                    .text(value)
                    .max_len(max_len)
                    .password(password);
                if let Some(width) = width {
                    input = input.width(width);
                }
                if required {
                    input = input.required();
                }
                input.into()
            }
            Self::Integer {
                value,
                range,
                width,
            } => {
                let mut input = int_input(value);
                if let Some((min, max)) = range {
                    input = input.range(min, max);
                }
                if let Some(width) = width {
                    input = input.width(width);
                }
                input.into()
            }
            Self::CheckBox { checked, width } => {
                let mut checkbox = crate::declarative::checkbox(checked);
                if let Some(width) = width {
                    checkbox = checkbox.width(width);
                }
                checkbox.into()
            }
            Self::Choice {
                items,
                selected,
                width,
                height,
            } => {
                let mut choice = crate::declarative::choice(items).selected(selected);
                if let Some(width) = width {
                    choice = choice.width(width);
                }
                if let Some(height) = height {
                    choice = choice.height(height);
                }
                choice.into()
            }
            Self::Select {
                items,
                selected,
                width,
            } => {
                let mut select = crate::declarative::select(items).selected(selected);
                if let Some(width) = width {
                    select = select.width(width);
                }
                select.into()
            }
        }
    }
}

/// One action button in a data-shaped semantic form specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormActionSpec {
    key: Option<String>,
    label: String,
    command: Option<CommandId>,
    role: ButtonRole,
    width: Option<u16>,
}

impl FormActionSpec {
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            key: None,
            label: label.into(),
            command: None,
            role: ButtonRole::Normal,
            width: None,
        }
    }

    #[must_use]
    pub fn action(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(label).key(key)
    }

    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    #[must_use]
    pub const fn command(mut self, command: CommandId) -> Self {
        self.command = Some(command);
        self
    }

    #[must_use]
    pub const fn role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    #[must_use]
    pub const fn default(mut self) -> Self {
        self.role = ButtonRole::Default;
        self
    }

    #[must_use]
    pub const fn cancel(mut self) -> Self {
        self.role = ButtonRole::Cancel;
        self
    }

    #[must_use]
    pub const fn width(mut self, width: u16) -> Self {
        self.width = Some(width);
        self
    }

    #[must_use]
    pub fn action_key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn role_value(&self) -> ButtonRole {
        self.role
    }

    #[must_use]
    pub const fn command_value(&self) -> Option<CommandId> {
        self.command
    }

    #[must_use]
    pub const fn command_hint(&self) -> Option<CommandId> {
        self.command
    }

    #[must_use]
    pub const fn width_value(&self) -> Option<u16> {
        self.width
    }

    #[must_use]
    pub const fn width_hint(&self) -> Option<u16> {
        self.width
    }

    #[must_use]
    pub fn action_binding(&self) -> Option<FormActionBinding<'_>> {
        self.action_key().map(|key| {
            FormActionBinding::new(key, &self.label, self.role, self.command, self.width)
        })
    }

    pub(super) fn command_for_policy(
        &self,
        base_id: WidgetId,
        policy: ActionCommandPolicy,
    ) -> CommandId {
        if let Some(command) = self.command {
            return command;
        }
        if policy == ActionCommandPolicy::TrackedModeless
            && let Some(key) = self.action_key()
        {
            return generated_action_command(base_id, key);
        }
        if self.role == ButtonRole::Cancel {
            return CM_CANCEL;
        }
        if self.role == ButtonRole::Default {
            return CM_OK;
        }
        if let Some(key) = self.action_key() {
            return generated_action_command(base_id, key);
        }
        CM_OK
    }

    fn apply_command_policy(&mut self, base_id: WidgetId, policy: ActionCommandPolicy) {
        if self.command.is_none() && self.action_key().is_some() {
            self.command = Some(self.command_for_policy(base_id, policy));
        }
    }

    fn prefix_key(&mut self, prefix: &str) {
        if let Some(key) = &mut self.key {
            *key = format!("{prefix}.{key}");
        }
    }

    fn into_button(self) -> ButtonBuilder {
        let mut button = crate::declarative::button(self.label).role(self.role);
        if let Some(key) = self.key {
            button = button.action(key);
        }
        if let Some(command) = self.command {
            button = button.command(command);
        }
        if let Some(width) = self.width {
            button = button.width(width);
        }
        button
    }
}

/// Validation error for a data-shaped form specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormSpecError {
    EmptyFieldKey {
        index: usize,
    },
    DuplicateFieldKey {
        key: String,
    },
    EmptyChoiceItems {
        key: String,
    },
    SelectedIndexOutOfRange {
        key: String,
        selected: usize,
        len: usize,
    },
    InvalidIntegerRange {
        key: String,
        min: i64,
        max: i64,
    },
    EmptyActionKey {
        index: usize,
    },
    DuplicateActionKey {
        key: String,
    },
}

impl fmt::Display for FormSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFieldKey { index } => {
                write!(f, "field at index {index} has an empty key")
            }
            Self::DuplicateFieldKey { key } => write!(f, "duplicate field key '{key}'"),
            Self::EmptyChoiceItems { key } => {
                write!(f, "field '{key}' has no choice items")
            }
            Self::SelectedIndexOutOfRange { key, selected, len } => write!(
                f,
                "field '{key}' selected index {selected} is out of range for {len} items"
            ),
            Self::InvalidIntegerRange { key, min, max } => {
                write!(f, "field '{key}' has invalid integer range {min}..={max}")
            }
            Self::EmptyActionKey { index } => {
                write!(f, "action at index {index} has an empty key")
            }
            Self::DuplicateActionKey { key } => write!(f, "duplicate action key '{key}'"),
        }
    }
}

impl Error for FormSpecError {}

/// Syntax or validation error from [`parse_form_spec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormSpecParseError {
    line: usize,
    column: usize,
    message: String,
}

impl FormSpecParseError {
    #[must_use]
    pub fn new(line: usize, column: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            column,
            message: message.into(),
        }
    }

    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    #[must_use]
    pub const fn column(&self) -> usize {
        self.column
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for FormSpecParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} at {}:{}",
            self.message, self.line, self.column
        )
    }
}

impl Error for FormSpecParseError {}

fn validate_items(key: &str, items: &[String], selected: usize) -> Result<(), FormSpecError> {
    if items.is_empty() {
        return Err(FormSpecError::EmptyChoiceItems {
            key: key.to_string(),
        });
    }
    if selected >= items.len() {
        return Err(FormSpecError::SelectedIndexOutOfRange {
            key: key.to_string(),
            selected,
            len: items.len(),
        });
    }
    Ok(())
}

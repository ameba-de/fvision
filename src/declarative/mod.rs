//! Declarative UI-facing builders.
//!
//! This module is intentionally semantic: callers describe a dialog form in
//! terms of fields and actions, and the builder composes the existing retained
//! widgets underneath.

use std::{borrow::Cow, collections::BTreeMap, num::ParseIntError};

use crate::{
    core::{CM_CANCEL, CM_OK, CommandId, Rect},
    widgets::{
        Button, ButtonRole, Dialog, HC_NO_CONTEXT, HelpContext, InputLine, InputValidator, Label,
        Root, ValidationResult, WidgetId, WidgetNode, Window,
    },
};

const DEFAULT_DIALOG_ID: WidgetId = WidgetId::new(10_000);
const FIELD_LABEL_OFFSET: u64 = 100;
const FIELD_INPUT_OFFSET: u64 = 101;
const FIELD_STRIDE: u64 = 10;
const BUTTON_OFFSET: u64 = 1_000;
const BUTTON_STRIDE: u64 = 10;

/// Starts a semantic dialog builder.
#[must_use]
pub fn dialog(title: impl Into<String>) -> DialogBuilder {
    DialogBuilder::new(title)
}

/// Starts a single-line input builder for use inside semantic forms.
#[must_use]
pub fn input() -> InputLineBuilder {
    InputLineBuilder::new()
}

/// Starts a signed integer input builder for use inside semantic forms.
#[must_use]
pub fn int_input(value: i64) -> InputLineBuilder {
    InputLineBuilder::new().int_value(value)
}

/// Starts a command button builder for use inside semantic forms.
#[must_use]
pub fn button(label: impl Into<String>) -> ButtonBuilder {
    ButtonBuilder::new(label)
}

/// A first minimal declarative node enum.
///
/// This remains intentionally small; richer declarative UI should prefer the
/// semantic builders in this module and compile down to ordinary widgets.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum Node {
    Label(Label),
    Button(Button),
    InputLine(InputLine),
    Dialog(Dialog),
    Window(Window),
}

impl From<Label> for Node {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<Button> for Node {
    fn from(value: Button) -> Self {
        Self::Button(value)
    }
}

impl From<InputLine> for Node {
    fn from(value: InputLine) -> Self {
        Self::InputLine(value)
    }
}

impl From<Dialog> for Node {
    fn from(value: Dialog) -> Self {
        Self::Dialog(value)
    }
}

impl From<Window> for Node {
    fn from(value: Window) -> Self {
        Self::Window(value)
    }
}

/// Builder for a dialog shell before a semantic body is selected.
#[derive(Debug, Clone)]
pub struct DialogBuilder {
    id: Option<WidgetId>,
    title: String,
    bounds: Option<Rect>,
    help_ctx: HelpContext,
}

impl DialogBuilder {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            bounds: None,
            help_ctx: HC_NO_CONTEXT,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    /// Overrides automatic dialog sizing.
    ///
    /// This is an escape hatch for legacy or exact layouts; semantic form
    /// builders compute their own bounds by default.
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
    pub fn form(self) -> FormDialogBuilder {
        FormDialogBuilder::new(self)
    }

    const fn resolved_id(&self) -> WidgetId {
        match self.id {
            Some(id) => id,
            None => DEFAULT_DIALOG_ID,
        }
    }
}

/// Builder for a semantic form dialog.
#[derive(Debug, Clone)]
pub struct FormDialogBuilder {
    dialog: DialogBuilder,
    fields: Vec<FieldSpec>,
    buttons: Vec<ButtonBuilder>,
    label_width: Option<u16>,
    input_width: Option<u16>,
}

impl FormDialogBuilder {
    #[must_use]
    pub fn new(dialog: DialogBuilder) -> Self {
        Self {
            dialog,
            fields: Vec::new(),
            buttons: Vec::new(),
            label_width: None,
            input_width: None,
        }
    }

    #[must_use]
    pub fn id(mut self, id: WidgetId) -> Self {
        self.dialog = self.dialog.id(id);
        self
    }

    /// Overrides automatic dialog sizing.
    ///
    /// Prefer semantic sizing knobs such as [`Self::input_width`] for ordinary
    /// forms; exact bounds exist for interoperability with existing layouts.
    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.dialog = self.dialog.bounds(bounds);
        self
    }

    #[must_use]
    pub fn help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.help_ctx(help_ctx);
        self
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
    pub fn field(mut self, label: impl Into<String>, input: InputLineBuilder) -> Self {
        self.fields.push(FieldSpec {
            key: None,
            label: label.into(),
            input,
        });
        self
    }

    #[must_use]
    pub fn keyed_field(
        mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        input: InputLineBuilder,
    ) -> Self {
        self.fields.push(FieldSpec {
            key: Some(key.into()),
            label: label.into(),
            input,
        });
        self
    }

    #[must_use]
    pub fn bound_field(
        self,
        key: impl Into<String>,
        label: impl Into<String>,
        input: InputLineBuilder,
        state: &FormState,
    ) -> Self {
        let key = key.into();
        let input = input.bind_text(&key, state);
        self.keyed_field(key, label, input)
    }

    #[must_use]
    pub fn button(mut self, button: ButtonBuilder) -> Self {
        self.buttons.push(button);
        self
    }

    #[must_use]
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = ButtonBuilder>) -> Self {
        self.buttons.extend(buttons);
        self
    }

    #[must_use]
    pub fn build(self) -> FormDialog {
        let base_id = self.dialog.resolved_id();
        let fields = self.fields;
        let buttons = if self.buttons.is_empty() {
            vec![
                ButtonBuilder::new("~O~K").default(),
                ButtonBuilder::new("~C~ancel").cancel(),
            ]
        } else {
            self.buttons
        };

        let label_width = self.label_width.unwrap_or_else(|| {
            fields
                .iter()
                .map(|field| marked_width(&field.label) + 1)
                .max()
                .unwrap_or(0)
        });
        let input_width = self.input_width.unwrap_or_else(|| {
            fields
                .iter()
                .map(|field| field.input.preferred_width())
                .max()
                .unwrap_or(30)
        });
        let button_widths: Vec<u16> = buttons.iter().map(ButtonBuilder::preferred_width).collect();
        let button_row_width = row_width(&button_widths, 2);
        let content_width = label_width
            .saturating_add(if fields.is_empty() { 0 } else { 1 })
            .saturating_add(input_width);
        let automatic_width = marked_width(&self.dialog.title)
            .saturating_add(8)
            .max(content_width.saturating_add(4))
            .max(button_row_width.saturating_add(4))
            .max(26);
        let field_rows = fields.len() as u16;
        let automatic_height = field_rows.saturating_mul(2).saturating_add(6).max(6);
        let bounds = self
            .dialog
            .bounds
            .unwrap_or_else(|| Rect::new(0, 0, automatic_width, automatic_height));
        let mut dialog =
            Dialog::new(base_id, self.dialog.title, bounds).with_help_ctx(self.dialog.help_ctx);

        let label_x = 2i32;
        let input_x = label_x + i32::from(label_width) + 1;
        let actual_input_width = bounds
            .size
            .width
            .saturating_sub(input_x.max(0) as u16)
            .saturating_sub(3)
            .max(1);
        let mut field_handles = Vec::with_capacity(fields.len());
        for (index, field) in fields.into_iter().enumerate() {
            let label_id = base_id.child(FIELD_LABEL_OFFSET + index as u64 * FIELD_STRIDE);
            let input_id = field
                .input
                .id
                .unwrap_or_else(|| base_id.child(FIELD_INPUT_OFFSET + index as u64 * FIELD_STRIDE));
            let y = 2 + index as i32 * 2;
            let input = field
                .input
                .build(input_id, Rect::new(input_x, y, actual_input_width, 1));
            let label = Label::new(label_id, Rect::new(label_x, y, label_width, 1), field.label)
                .with_link(input_id);
            let label_text = label.text().to_string();
            dialog.push_child(input.into());
            dialog.push_child(label.into());
            field_handles.push(FormField {
                key: field.key,
                label: label_text,
                label_id,
                input_id,
            });
        }

        let button_y = bounds.size.height.saturating_sub(4) as i32;
        let button_row_width = row_width(&button_widths, 2);
        let mut button_x = ((bounds.size.width.saturating_sub(button_row_width)) / 2) as i32;
        for (index, button) in buttons.into_iter().enumerate() {
            let id = button
                .id
                .unwrap_or_else(|| base_id.child(BUTTON_OFFSET + index as u64 * BUTTON_STRIDE));
            let width = button_widths[index];
            dialog.push_child(
                button
                    .build(id, Rect::new(button_x, button_y, width, 2))
                    .into(),
            );
            button_x += i32::from(width) + 2;
        }

        FormDialog {
            dialog,
            fields: field_handles,
        }
    }
}

/// A semantic form dialog compiled into ordinary widgets.
#[derive(Debug, Clone)]
pub struct FormDialog {
    dialog: Dialog,
    fields: Vec<FormField>,
}

impl FormDialog {
    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub const fn dialog(&self) -> &Dialog {
        &self.dialog
    }

    #[must_use]
    pub fn dialog_mut(&mut self) -> &mut Dialog {
        &mut self.dialog
    }

    #[must_use]
    pub fn fields(&self) -> &[FormField] {
        &self.fields
    }

    #[must_use]
    pub fn field(&self, key: &str) -> Option<&FormField> {
        self.fields
            .iter()
            .find(|field| field.key.as_deref() == Some(key))
    }

    #[must_use]
    pub fn field_input_id(&self, key: &str) -> Option<WidgetId> {
        self.field(key).map(|field| field.input_id)
    }

    #[must_use]
    pub fn values_from_root(&self, root: &Root) -> FormValues {
        FormValues::collect(&self.fields, |input_id| {
            root.input_line_text_value(input_id)
        })
    }

    #[must_use]
    pub fn into_dialog(self) -> Dialog {
        self.dialog
    }
}

impl From<FormDialog> for Dialog {
    fn from(value: FormDialog) -> Self {
        value.dialog
    }
}

impl From<FormDialog> for WidgetNode {
    fn from(value: FormDialog) -> Self {
        WidgetNode::from(value.dialog)
    }
}

/// Stable handles for fields created by a [`FormDialogBuilder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    key: Option<String>,
    label: String,
    label_id: WidgetId,
    input_id: WidgetId,
}

impl FormField {
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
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
    pub const fn input_id(&self) -> WidgetId {
        self.input_id
    }
}

/// One final field value read from a semantic form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldValue {
    key: Option<String>,
    label: String,
    input_id: WidgetId,
    value: String,
}

impl FormFieldValue {
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub const fn input_id(&self) -> WidgetId {
        self.input_id
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Final values read from a semantic form.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FormValues {
    fields: Vec<FormFieldValue>,
    keyed: BTreeMap<String, String>,
}

impl FormValues {
    pub(crate) fn collect(
        fields: &[FormField],
        mut value_for: impl FnMut(WidgetId) -> Option<String>,
    ) -> Self {
        let mut values = Self::default();
        for field in fields {
            let value = value_for(field.input_id).unwrap_or_default();
            if let Some(key) = &field.key {
                values.keyed.insert(key.clone(), value.clone());
            }
            values.fields.push(FormFieldValue {
                key: field.key.clone(),
                label: field.label.clone(),
                input_id: field.input_id,
                value,
            });
        }
        values
    }

    #[must_use]
    pub fn fields(&self) -> &[FormFieldValue] {
        &self.fields
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.keyed.get(key).map(String::as_str)
    }

    pub fn get_i64(&self, key: &str) -> Result<Option<i64>, ParseIntError> {
        self.get(key).map(str::parse).transpose()
    }

    #[must_use]
    pub fn keyed(&self) -> &BTreeMap<String, String> {
        &self.keyed
    }

    #[must_use]
    pub fn into_keyed(self) -> BTreeMap<String, String> {
        self.keyed
    }

    pub fn apply_to_state(&self, state: &mut FormState) -> bool {
        for (key, value) in &self.keyed {
            state.set(key.clone(), value.clone());
        }
        !self.keyed.is_empty()
    }
}

/// Result of executing a semantic form dialog modally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormDialogResult {
    command: Option<CommandId>,
    values: FormValues,
}

impl FormDialogResult {
    #[must_use]
    pub const fn new(command: Option<CommandId>, values: FormValues) -> Self {
        Self { command, values }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        self.command
    }

    #[must_use]
    pub const fn accepted(&self) -> bool {
        matches!(self.command, Some(CM_OK))
    }

    #[must_use]
    pub const fn cancelled(&self) -> bool {
        matches!(self.command, Some(CM_CANCEL))
    }

    #[must_use]
    pub const fn values(&self) -> &FormValues {
        &self.values
    }

    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.values.get(key)
    }

    pub fn value_i64(&self, key: &str) -> Result<Option<i64>, ParseIntError> {
        self.values.get_i64(key)
    }

    #[must_use]
    pub fn into_values(self) -> FormValues {
        self.values
    }

    pub fn apply_to_state(&self, state: &mut FormState) -> bool {
        self.values.apply_to_state(state)
    }

    pub fn apply_accepted_to_state(&self, state: &mut FormState) -> bool {
        if self.accepted() {
            self.apply_to_state(state)
        } else {
            false
        }
    }
}

/// String-backed state for semantic form builders.
///
/// This is the first explicit binding primitive: forms can be initialized from
/// state by key, then accepted results can write their values back to the same
/// state. Live reconciliation will build on a stricter model later.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FormState {
    values: BTreeMap<String, String>,
}

impl FormState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn from_pairs(
        pairs: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        let mut state = Self::new();
        for (key, value) in pairs {
            state.set(key, value);
        }
        state
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    pub fn set_i64(&mut self, key: impl Into<String>, value: i64) {
        self.set(key, value.to_string());
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn get_i64(&self, key: &str) -> Result<Option<i64>, ParseIntError> {
        self.get(key).map(str::parse).transpose()
    }

    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    #[must_use]
    pub fn values(&self) -> &BTreeMap<String, String> {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> BTreeMap<String, String> {
        self.values
    }
}

#[derive(Debug, Clone)]
struct FieldSpec {
    key: Option<String>,
    label: String,
    input: InputLineBuilder,
}

/// Builder for a semantic single-line input field.
#[derive(Debug, Clone)]
pub struct InputLineBuilder {
    id: Option<WidgetId>,
    max_len: usize,
    width: Option<u16>,
    text: String,
    password: bool,
    validator: Option<InputValidator>,
    help_ctx: HelpContext,
}

impl InputLineBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: None,
            max_len: 255,
            width: None,
            text: String::new(),
            password: false,
            validator: None,
            help_ctx: HC_NO_CONTEXT,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn max_len(mut self, max_len: usize) -> Self {
        self.max_len = max_len;
        self
    }

    #[must_use]
    pub const fn width(mut self, width: u16) -> Self {
        self.width = Some(width);
        self
    }

    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    #[must_use]
    pub fn int_value(self, value: i64) -> Self {
        self.text(value.to_string())
    }

    #[must_use]
    pub fn bind_text(mut self, key: &str, state: &FormState) -> Self {
        if let Some(value) = state.get(key) {
            self.text = value.to_string();
        }
        self
    }

    #[must_use]
    pub const fn password(mut self, enable: bool) -> Self {
        self.password = enable;
        self
    }

    #[must_use]
    pub fn validator(mut self, validator: InputValidator) -> Self {
        self.validator = Some(validator);
        self
    }

    #[must_use]
    pub fn range(self, min: i64, max: i64) -> Self {
        self.validator(InputValidator::range(min, max))
    }

    #[must_use]
    pub fn required(mut self) -> Self {
        self.validator = Some(InputValidator::custom(required_text));
        self
    }

    #[must_use]
    pub const fn help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    fn preferred_width(&self) -> u16 {
        self.width.unwrap_or(30).max(1)
    }

    fn build(self, id: WidgetId, bounds: Rect) -> InputLine {
        let mut input = InputLine::new(id, bounds, self.max_len)
            .with_text(self.text)
            .with_password(self.password)
            .with_help_ctx(self.help_ctx);
        if let Some(validator) = self.validator {
            input = input.with_input_validator(validator);
        }
        input
    }
}

impl Default for InputLineBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for a semantic command button.
#[derive(Debug, Clone)]
pub struct ButtonBuilder {
    id: Option<WidgetId>,
    label: String,
    command: Option<CommandId>,
    role: ButtonRole,
    width: Option<u16>,
    help_ctx: HelpContext,
}

impl ButtonBuilder {
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: None,
            label: label.into(),
            command: None,
            role: ButtonRole::Normal,
            width: None,
            help_ctx: HC_NO_CONTEXT,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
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
    pub const fn help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    fn preferred_width(&self) -> u16 {
        self.width
            .unwrap_or_else(|| marked_width(&self.label).saturating_add(4).max(10))
    }

    fn command_or_default(&self) -> CommandId {
        match self.command {
            Some(command) => command,
            None if self.role == ButtonRole::Cancel => CM_CANCEL,
            None => CM_OK,
        }
    }

    fn build(self, id: WidgetId, bounds: Rect) -> Button {
        let command = self.command_or_default();
        Button::new(id, bounds, self.label, command)
            .with_role(self.role)
            .with_help_ctx(self.help_ctx)
    }
}

fn required_text(value: &str) -> ValidationResult {
    if value.trim().is_empty() {
        ValidationResult::Invalid(Cow::Borrowed("Value is required."))
    } else {
        ValidationResult::Valid
    }
}

fn marked_width(text: &str) -> u16 {
    text.chars().filter(|ch| *ch != '~').count() as u16
}

fn row_width(widths: &[u16], gap: u16) -> u16 {
    let controls = widths.iter().copied().sum::<u16>();
    let gaps = gap.saturating_mul(widths.len().saturating_sub(1) as u16);
    controls.saturating_add(gaps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{Event, KeyCode, KeyEvent, Modifiers},
        widgets::Root,
    };

    fn rendered_text(root: &Root) -> String {
        root.render()
            .rows()
            .map(|row| {
                row.iter()
                    .map(|cell| cell.symbol.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn form_dialog_builder_creates_semantic_dialog() {
        let form = dialog("User")
            .id(WidgetId::new(500))
            .form()
            .keyed_field(
                "name",
                "~N~ame",
                input()
                    .id(WidgetId::new(510))
                    .text("Ada")
                    .max_len(40)
                    .required(),
            )
            .keyed_field("city", "~C~ity", input().text("Zuerich").width(20))
            .buttons([button("~O~K").default(), button("~C~ancel").cancel()])
            .build();

        assert_eq!(form.id(), WidgetId::new(500));
        assert_eq!(form.fields().len(), 2);
        assert_eq!(form.field_input_id("name"), Some(WidgetId::new(510)));
        assert_eq!(form.field("city").map(FormField::label), Some("~C~ity"));
        assert!(form.dialog().bounds().size.width >= 26);
        assert!(form.dialog().bounds().size.height >= 10);
    }

    #[test]
    fn form_dialog_renders_existing_controls() {
        let form = dialog("User")
            .id(WidgetId::new(600))
            .form()
            .field("~N~ame", input().text("Ada"))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.into());

        let text = rendered_text(&root);
        assert!(text.contains("User"));
        assert!(text.contains("Name"));
        assert!(text.contains("Ada"));
        assert!(text.contains("OK"));
        assert!(text.contains("Cancel"));
    }

    #[test]
    fn linked_field_mnemonic_focuses_input() {
        let form = dialog("User")
            .id(WidgetId::new(700))
            .form()
            .keyed_field("name", "~N~ame", input().text("Ada"))
            .build();
        let input_id = form.field_input_id("name").expect("field id");
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.into());

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }));
        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }));

        assert_eq!(root.input_line_text_value(input_id).as_deref(), Some("!"));
    }

    #[test]
    fn default_buttons_emit_modal_commands() {
        let form = dialog("User")
            .id(WidgetId::new(800))
            .form()
            .field("~N~ame", input().text("Ada"))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        assert!(root.begin_modal(form.into()));

        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, Some(CM_OK));
    }

    #[test]
    fn required_fields_block_default_completion() {
        let form = dialog("User")
            .id(WidgetId::new(900))
            .form()
            .keyed_field("name", "~N~ame", input().required())
            .build();
        let input_id = form.field_input_id("name").expect("field id");
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        assert!(root.begin_modal(form.into()));

        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, None);
        assert_eq!(root.input_line_text_value(input_id).as_deref(), Some(""));
    }

    #[test]
    fn button_commands_can_be_overridden() {
        let custom = CommandId::new(4242);
        let form = dialog("Action")
            .form()
            .button(button("~R~un").default().command(custom))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 12));
        assert!(root.begin_modal(form.into()));

        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, Some(custom));
    }

    #[test]
    fn bound_fields_read_initial_text_from_state() {
        let state = FormState::from_pairs([("name", "Ada"), ("city", "Berlin")]);
        let form = dialog("User")
            .id(WidgetId::new(950))
            .form()
            .bound_field("name", "~N~ame", input(), &state)
            .bound_field("city", "~C~ity", input(), &state)
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.into());

        let text = rendered_text(&root);
        assert!(text.contains("Ada"));
        assert!(text.contains("Berlin"));
    }

    #[test]
    fn form_values_apply_to_state_by_key() {
        let form = dialog("User")
            .id(WidgetId::new(960))
            .form()
            .keyed_field("name", "~N~ame", input().text("Ada"))
            .keyed_field("city", "~C~ity", input().text("Berlin"))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);
        let mut state = FormState::from_pairs([("name", "Old"), ("other", "Keep")]);

        assert!(values.apply_to_state(&mut state));
        assert_eq!(state.get("name"), Some("Ada"));
        assert_eq!(state.get("city"), Some("Berlin"));
        assert_eq!(state.get("other"), Some("Keep"));
    }

    #[test]
    fn integer_inputs_render_and_parse_values() {
        let form = dialog("User")
            .id(WidgetId::new(970))
            .form()
            .keyed_field("age", "~A~ge", int_input(42).range(0, 120))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());

        let text = rendered_text(&root);
        let values = form.values_from_root(&root);
        assert!(text.contains("42"));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(42));
    }

    #[test]
    fn integer_values_report_parse_errors() {
        let form = dialog("User")
            .id(WidgetId::new(980))
            .form()
            .keyed_field("age", "~A~ge", input().text("oops"))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert!(values.get_i64("age").is_err());
        assert_eq!(values.get_i64("missing").expect("missing is ok"), None);
    }

    #[test]
    fn form_state_supports_integer_values() {
        let mut state = FormState::new();
        state.set_i64("age", 37);
        let form = dialog("User")
            .id(WidgetId::new(990))
            .form()
            .bound_field("age", "~A~ge", input().range(0, 120), &state)
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(state.get_i64("age").expect("state parses"), Some(37));
        assert_eq!(values.get_i64("age").expect("value parses"), Some(37));
    }

    #[test]
    fn form_result_can_apply_only_when_accepted() {
        let values = FormValues::collect(
            &[FormField {
                key: Some("name".to_string()),
                label: "~N~ame".to_string(),
                label_id: WidgetId::new(1),
                input_id: WidgetId::new(2),
            }],
            |_| Some("Ada".to_string()),
        );
        let cancel = FormDialogResult::new(Some(CM_CANCEL), values.clone());
        let ok = FormDialogResult::new(Some(CM_OK), values);
        let mut state = FormState::from_pairs([("name", "Old")]);

        assert!(!cancel.apply_accepted_to_state(&mut state));
        assert_eq!(state.get("name"), Some("Old"));
        assert!(ok.apply_accepted_to_state(&mut state));
        assert_eq!(state.get("name"), Some("Ada"));
    }

    #[test]
    fn explicit_bounds_are_an_escape_hatch() {
        let form = dialog("Exact")
            .form()
            .bounds(Rect::new(3, 4, 42, 9))
            .field("~N~ame", input())
            .build();

        assert_eq!(form.dialog().bounds(), Rect::new(3, 4, 42, 9));
    }

    #[test]
    fn input_width_is_semantic_sizing_not_manual_placement() {
        let form = dialog("Sizing")
            .form()
            .input_width(12)
            .field("~N~ame", input())
            .build();

        assert!(form.dialog().bounds().size.width >= 19);
    }
}

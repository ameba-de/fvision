//! Declarative UI-facing builders.
//!
//! This module is intentionally semantic: callers describe a dialog form in
//! terms of fields and actions, and the builder composes the existing retained
//! widgets underneath.

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    error::Error,
    fmt, fs, io,
    num::ParseIntError,
    path::Path,
};

use crate::{
    core::{CM_CANCEL, CM_OK, CommandId, Rect},
    widgets::{
        Button, ButtonRole, CheckBoxes, Dialog, DropDown, HC_NO_CONTEXT, HelpContext, InputLine,
        InputValidator, Label, RadioButtons, Root, StaticText, Tab, TabPage, TabRenderMode,
        ValidationResult, WidgetId, WidgetNode, Window,
    },
};

const DEFAULT_DIALOG_ID: WidgetId = WidgetId::new(10_000);
const FIELD_LABEL_OFFSET: u64 = 100;
const FIELD_INPUT_OFFSET: u64 = 101;
const FIELD_STRIDE: u64 = 10;
const BUTTON_OFFSET: u64 = 1_000;
const BUTTON_STRIDE: u64 = 10;
const DEFAULT_WINDOW_ID: WidgetId = WidgetId::new(20_000);
const DEFAULT_WINDOW_BOUNDS: Rect = Rect::new(0, 0, 60, 18);
const DEFAULT_TEXT_ID: WidgetId = WidgetId::new(30_000);
const TEXT_OFFSET: u64 = 2_000;
const TEXT_STRIDE: u64 = 10;
const DEFAULT_SECTION_ID: WidgetId = WidgetId::new(40_000);
const SECTION_OFFSET: u64 = 3_000;
const SECTION_STRIDE: u64 = 10;
const DEFAULT_TABS_ID: WidgetId = WidgetId::new(50_000);
const TABS_OFFSET: u64 = 4_000;
const TABS_STRIDE: u64 = 10;
const TAB_HEADER_HEIGHT: u16 = 3;
const ACTION_COMMAND_BASE: u32 = 0x8000_0000;
const FIELD_LABEL_KEY_NAMESPACE: u64 = 0x7b6f_3a41_0000_0001;
const FIELD_INPUT_KEY_NAMESPACE: u64 = 0x7b6f_3a41_0000_0002;
const ACTION_BUTTON_KEY_NAMESPACE: u64 = 0x7b6f_3a41_0000_0003;
const ACTION_COMMAND_KEY_NAMESPACE: u64 = 0x7b6f_3a41_0000_0004;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

mod component;
mod form_spec;
mod macros;
mod parser;
mod schema;
mod ui;

pub use component::*;
pub use form_spec::*;
pub use schema::*;
pub use ui::*;

use parser::FormSpecTextParser;

/// Starts a semantic dialog builder.
#[must_use]
pub fn dialog(title: impl Into<String>) -> DialogBuilder {
    DialogBuilder::new(title)
}

/// Creates a reusable semantic form descriptor.
#[must_use]
pub fn form(title: impl Into<String>) -> FormModel {
    FormModel::new(title)
}

/// Creates a data-shaped semantic form specification.
#[must_use]
pub fn form_spec(title: impl Into<String>) -> FormSpec {
    FormSpec::new(title)
}

/// Creates a named semantic UI component descriptor.
#[must_use]
pub fn component(name: impl Into<String>) -> UiComponentSpec {
    UiComponentSpec::new(name)
}

/// Creates a reusable semantic component instance node.
#[must_use]
pub fn component_instance(name: impl Into<String>) -> UiComponentInstanceSpec {
    UiComponentInstanceSpec::new(name)
}

/// Parses a small text DSL into a data-shaped semantic form specification.
///
/// The syntax intentionally mirrors [`form_spec!`] and stays form-only for now:
/// parse output is still just [`FormSpec`] data, so validation, binding, app
/// data adapters, and widget construction all use the same path as builder and
/// macro-authored forms.
pub fn parse_form_spec(source: &str) -> Result<FormSpec, FormSpecParseError> {
    FormSpecTextParser::new(source)?.parse()
}

/// Parses a text DSL into a semantic declarative UI specification.
///
/// The UI grammar starts small: `ui { form "Title" { ... } }` and
/// `ui { window "Title" { form "Child" { ... } } }` wrap existing semantic
/// controls in a data-shaped [`UiSpec`] root.
pub fn parse_ui_spec(source: &str) -> Result<UiSpec, FormSpecParseError> {
    FormSpecTextParser::new(source)?.parse_ui()
}

/// Parses a named component in the text declarative UI DSL.
///
/// Components are named [`UiSpec`] roots. They do not introduce a second
/// runtime; they provide a stable declaration boundary for future properties,
/// generated adapters, callbacks, and reusable DSL files.
pub fn parse_component_spec(source: &str) -> Result<UiComponentSpec, FormSpecParseError> {
    FormSpecTextParser::new(source)?.parse_component()
}

/// Parses a full declarative UI document with component declarations and a root UI.
pub fn parse_ui_document(source: &str) -> Result<UiDocumentSpec, FormSpecParseError> {
    FormSpecTextParser::new(source)?.parse_document()
}

/// Loads and parses a text declarative form specification from disk.
///
/// File-system errors are returned as-is. Syntax and semantic form validation
/// errors are reported as [`io::ErrorKind::InvalidInput`].
pub fn load_form_spec(path: impl AsRef<Path>) -> io::Result<FormSpec> {
    let source = fs::read_to_string(path)?;
    parse_form_spec(&source).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
}

/// Loads and parses a text declarative UI specification from disk.
///
/// File-system errors are returned as-is. Syntax and semantic validation errors
/// are reported as [`io::ErrorKind::InvalidInput`].
pub fn load_ui_spec(path: impl AsRef<Path>) -> io::Result<UiSpec> {
    let source = fs::read_to_string(path)?;
    parse_ui_spec(&source).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
}

/// Loads and parses a named text declarative UI component from disk.
///
/// File-system errors are returned as-is. Syntax and semantic validation errors
/// are reported as [`io::ErrorKind::InvalidInput`].
pub fn load_component_spec(path: impl AsRef<Path>) -> io::Result<UiComponentSpec> {
    let source = fs::read_to_string(path)?;
    parse_component_spec(&source).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
}

/// Loads and parses a full declarative UI document from disk.
pub fn load_ui_document(path: impl AsRef<Path>) -> io::Result<UiDocumentSpec> {
    let source = fs::read_to_string(path)?;
    parse_ui_document(&source).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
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

/// Starts a checkbox builder for use inside semantic forms.
#[must_use]
pub const fn checkbox(checked: bool) -> CheckBoxBuilder {
    CheckBoxBuilder::new(checked)
}

/// Starts a one-of-many choice builder for use inside semantic forms.
#[must_use]
pub fn choice(items: impl IntoIterator<Item = impl Into<String>>) -> ChoiceBuilder {
    ChoiceBuilder::new(items)
}

/// Starts a compact one-of-many select builder for use inside semantic forms.
#[must_use]
pub fn select(items: impl IntoIterator<Item = impl Into<String>>) -> SelectBuilder {
    SelectBuilder::new(items)
}

/// Creates a reusable keyed semantic form field descriptor.
#[must_use]
pub fn field(
    key: impl Into<String>,
    label: impl Into<String>,
    control: impl Into<FormControlBuilder>,
) -> FormFieldBuilder {
    FormFieldBuilder::new(key, label, control)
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

/// Starts a semantic declarative UI specification.
///
/// This is the first data-shaped root above individual forms. It deliberately
/// compiles into the existing retained widget tree rather than introducing a
/// second runtime.
#[must_use]
pub fn ui() -> UiSpec {
    UiSpec::new()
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

/// Reusable semantic form model.
///
/// This is the form-level descriptor future macros or parsers can target. It
/// stores semantic fields and actions as data, then compiles through the same
/// [`FormDialogBuilder`] path as the fluent builder API.
#[derive(Debug, Clone)]
pub struct FormModel {
    dialog: DialogBuilder,
    fields: Vec<FormFieldBuilder>,
    actions: Vec<ButtonBuilder>,
    label_width: Option<u16>,
    input_width: Option<u16>,
}

impl FormModel {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            dialog: DialogBuilder::new(title),
            fields: Vec::new(),
            actions: Vec::new(),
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
    pub fn field(mut self, field: FormFieldBuilder) -> Self {
        self.fields.push(field);
        self
    }

    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = FormFieldBuilder>) -> Self {
        self.fields.extend(fields);
        self
    }

    #[must_use]
    pub fn action(mut self, action: ButtonBuilder) -> Self {
        self.actions.push(action);
        self
    }

    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = ButtonBuilder>) -> Self {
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

    #[must_use]
    pub fn title(&self) -> &str {
        &self.dialog.title
    }

    #[must_use]
    pub fn field_descriptors(&self) -> &[FormFieldBuilder] {
        &self.fields
    }

    #[must_use]
    pub fn action_descriptors(&self) -> &[ButtonBuilder] {
        &self.actions
    }

    #[must_use]
    pub fn into_builder(self) -> FormDialogBuilder {
        let mut builder = FormDialogBuilder::new(self.dialog).form_fields(self.fields);
        if let Some(width) = self.label_width {
            builder = builder.label_width(width);
        }
        if let Some(width) = self.input_width {
            builder = builder.input_width(width);
        }
        builder.buttons(self.actions)
    }

    #[must_use]
    pub fn build(self) -> FormDialog {
        self.into_builder().build()
    }

    fn preferred_body_height(self) -> u16 {
        let fields = self
            .fields
            .into_iter()
            .map(FormFieldBuilder::into_spec)
            .collect::<Vec<_>>();
        let metrics =
            FormLayoutMetrics::new(&fields, &self.actions, self.label_width, self.input_width);
        metrics
            .field_height
            .saturating_add(if metrics.button_widths.is_empty() {
                0
            } else {
                3
            })
            .max(1)
    }

    fn build_body(self, bounds: Rect, start_y: i32) -> BuiltFormContent {
        let mut builder = FormDialogBuilder::new(self.dialog).form_fields(self.fields);
        if let Some(width) = self.label_width {
            builder = builder.label_width(width);
        }
        if let Some(width) = self.input_width {
            builder = builder.input_width(width);
        }
        builder
            .buttons(self.actions)
            .build_body_content(bounds, FormContentPlacement::Body { start_y })
    }
}

#[derive(Debug, Clone)]
struct BuiltFormContent {
    children: Vec<WidgetNode>,
    fields: Vec<FormField>,
    actions: Vec<FormAction>,
    used_height: u16,
}

#[derive(Debug, Clone, Copy)]
enum FormContentPlacement {
    Dialog,
    Body { start_y: i32 },
}

#[derive(Debug, Clone)]
struct FormLayoutMetrics {
    label_width: u16,
    input_width: u16,
    button_widths: Vec<u16>,
    button_row_width: u16,
    field_height: u16,
}

impl FormLayoutMetrics {
    fn new(
        fields: &[FieldSpec],
        buttons: &[ButtonBuilder],
        label_width_hint: Option<u16>,
        input_width_hint: Option<u16>,
    ) -> Self {
        let label_width = label_width_hint.unwrap_or_else(|| {
            fields
                .iter()
                .filter(|field| field.control.uses_label_column())
                .map(|field| marked_width(&field.label) + 1)
                .max()
                .unwrap_or(0)
        });
        let input_width = input_width_hint.unwrap_or_else(|| {
            fields
                .iter()
                .map(|field| field.control.preferred_width(&field.label))
                .max()
                .unwrap_or(30)
        });
        let button_widths: Vec<u16> = buttons.iter().map(ButtonBuilder::preferred_width).collect();
        let button_row_width = row_width(&button_widths, 2);
        let field_height = fields
            .iter()
            .map(|field| field.control.preferred_height())
            .sum::<u16>()
            .saturating_add(fields.len().saturating_sub(1) as u16);
        Self {
            label_width,
            input_width,
            button_widths,
            button_row_width,
            field_height,
        }
    }

    fn content_width(&self, has_fields: bool) -> u16 {
        self.label_width
            .saturating_add(if has_fields { 1 } else { 0 })
            .saturating_add(self.input_width)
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
            control: FieldControlSpec::Input(input),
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
            control: FieldControlSpec::Input(input),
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
    pub fn checkbox_field(
        mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        checkbox: CheckBoxBuilder,
    ) -> Self {
        self.fields.push(FieldSpec {
            key: Some(key.into()),
            label: label.into(),
            control: FieldControlSpec::CheckBox(checkbox),
        });
        self
    }

    #[must_use]
    pub fn bound_checkbox_field(
        self,
        key: impl Into<String>,
        label: impl Into<String>,
        checkbox: CheckBoxBuilder,
        state: &FormState,
    ) -> Self {
        let key = key.into();
        let checkbox = checkbox.bind_bool(&key, state);
        self.checkbox_field(key, label, checkbox)
    }

    #[must_use]
    pub fn choice_field(
        mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        choice: ChoiceBuilder,
    ) -> Self {
        self.fields.push(FieldSpec {
            key: Some(key.into()),
            label: label.into(),
            control: FieldControlSpec::Choice(choice),
        });
        self
    }

    #[must_use]
    pub fn bound_choice_field(
        self,
        key: impl Into<String>,
        label: impl Into<String>,
        choice: ChoiceBuilder,
        state: &FormState,
    ) -> Self {
        let key = key.into();
        let choice = choice.bind_index(&key, state);
        self.choice_field(key, label, choice)
    }

    #[must_use]
    pub fn select_field(
        mut self,
        key: impl Into<String>,
        label: impl Into<String>,
        select: SelectBuilder,
    ) -> Self {
        self.fields.push(FieldSpec {
            key: Some(key.into()),
            label: label.into(),
            control: FieldControlSpec::Select(select),
        });
        self
    }

    #[must_use]
    pub fn bound_select_field(
        self,
        key: impl Into<String>,
        label: impl Into<String>,
        select: SelectBuilder,
        state: &FormState,
    ) -> Self {
        let key = key.into();
        let select = select.bind_index(&key, state);
        self.select_field(key, label, select)
    }

    #[must_use]
    pub fn form_field(mut self, field: FormFieldBuilder) -> Self {
        self.fields.push(field.into_spec());
        self
    }

    #[must_use]
    pub fn form_fields(mut self, fields: impl IntoIterator<Item = FormFieldBuilder>) -> Self {
        self.fields
            .extend(fields.into_iter().map(FormFieldBuilder::into_spec));
        self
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
        let buttons = if self.buttons.is_empty() {
            vec![
                ButtonBuilder::new("~O~K").default(),
                ButtonBuilder::new("~C~ancel").cancel(),
            ]
        } else {
            self.buttons
        };
        let metrics =
            FormLayoutMetrics::new(&self.fields, &buttons, self.label_width, self.input_width);
        let content_width = metrics.content_width(!self.fields.is_empty());
        let automatic_width = marked_width(&self.dialog.title)
            .saturating_add(8)
            .max(content_width.saturating_add(4))
            .max(metrics.button_row_width.saturating_add(4))
            .max(26);
        let automatic_height = metrics.field_height.saturating_add(7).max(6);
        let bounds = self
            .dialog
            .bounds
            .unwrap_or_else(|| Rect::new(0, 0, automatic_width, automatic_height));
        let mut dialog =
            Dialog::new(base_id, self.dialog.title, bounds).with_help_ctx(self.dialog.help_ctx);
        let content = build_form_content(
            base_id,
            bounds,
            self.fields,
            buttons,
            metrics,
            FormContentPlacement::Dialog,
        );
        for child in content.children {
            dialog.push_child(child);
        }

        FormDialog {
            dialog,
            fields: content.fields,
            actions: content.actions,
        }
    }

    fn build_body_content(self, bounds: Rect, placement: FormContentPlacement) -> BuiltFormContent {
        let metrics = FormLayoutMetrics::new(
            &self.fields,
            &self.buttons,
            self.label_width,
            self.input_width,
        );
        build_form_content(
            self.dialog.resolved_id(),
            bounds,
            self.fields,
            self.buttons,
            metrics,
            placement,
        )
    }
}

fn build_form_content(
    base_id: WidgetId,
    bounds: Rect,
    fields: Vec<FieldSpec>,
    buttons: Vec<ButtonBuilder>,
    metrics: FormLayoutMetrics,
    placement: FormContentPlacement,
) -> BuiltFormContent {
    let label_x = 2i32;
    let input_x = label_x + i32::from(metrics.label_width) + 1;
    let actual_input_width = bounds
        .size
        .width
        .saturating_sub(input_x.max(0) as u16)
        .saturating_sub(3)
        .max(1);
    let mut children = Vec::new();
    let mut field_handles = Vec::with_capacity(fields.len());
    let mut y = match placement {
        FormContentPlacement::Dialog => 2,
        FormContentPlacement::Body { start_y } => start_y,
    };
    for (index, field) in fields.into_iter().enumerate() {
        let label_id = keyed_or_indexed_widget_id(
            base_id,
            FIELD_LABEL_KEY_NAMESPACE,
            field.key.as_deref(),
            FIELD_LABEL_OFFSET + index as u64 * FIELD_STRIDE,
        );
        let control_id = field.control.id().unwrap_or_else(|| {
            keyed_or_indexed_widget_id(
                base_id,
                FIELD_INPUT_KEY_NAMESPACE,
                field.key.as_deref(),
                FIELD_INPUT_OFFSET + index as u64 * FIELD_STRIDE,
            )
        });
        let kind = field.control.kind();
        let label_text = field.label.clone();
        let row_height = field.control.preferred_height();
        match field.control {
            FieldControlSpec::Input(input) => {
                let input = input.build(control_id, Rect::new(input_x, y, actual_input_width, 1));
                let label = Label::new(
                    label_id,
                    Rect::new(label_x, y, metrics.label_width, 1),
                    field.label,
                )
                .with_link(control_id);
                children.push(input.into());
                children.push(label.into());
            }
            FieldControlSpec::CheckBox(checkbox) => {
                let width = actual_input_width.max(marked_width(&field.label).saturating_add(5));
                let checkbox =
                    checkbox.build(control_id, Rect::new(input_x, y, width, 1), field.label);
                children.push(checkbox.into());
            }
            FieldControlSpec::Choice(choice) => {
                let width = actual_input_width.max(choice.preferred_width(&field.label));
                let choice = choice.build(control_id, Rect::new(input_x, y, width, row_height));
                let label = Label::new(
                    label_id,
                    Rect::new(label_x, y, metrics.label_width, 1),
                    field.label,
                )
                .with_link(control_id);
                children.push(choice.into());
                children.push(label.into());
            }
            FieldControlSpec::Select(select) => {
                let width = actual_input_width.max(select.preferred_width(&field.label));
                let select = select.build(control_id, Rect::new(input_x, y, width, 1));
                let label = Label::new(
                    label_id,
                    Rect::new(label_x, y, metrics.label_width, 1),
                    field.label,
                )
                .with_link(control_id);
                children.push(select.into());
                children.push(label.into());
            }
        }
        field_handles.push(FormField {
            key: field.key,
            label: label_text,
            label_id,
            input_id: control_id,
            kind,
        });
        y += i32::from(row_height) + 1;
    }

    let button_y = match placement {
        FormContentPlacement::Dialog => bounds.size.height.saturating_sub(4) as i32,
        FormContentPlacement::Body { start_y } => {
            start_y + i32::from(metrics.field_height) + if buttons.is_empty() { 0 } else { 1 }
        }
    };
    let mut button_x = ((bounds.size.width.saturating_sub(metrics.button_row_width)) / 2) as i32;
    let mut action_handles = Vec::new();
    for (index, button) in buttons.into_iter().enumerate() {
        let id = button.id.unwrap_or_else(|| {
            keyed_or_indexed_widget_id(
                base_id,
                ACTION_BUTTON_KEY_NAMESPACE,
                button.action_key.as_deref(),
                BUTTON_OFFSET + index as u64 * BUTTON_STRIDE,
            )
        });
        let width = metrics.button_widths[index];
        let command = button.resolved_command(base_id);
        if let Some(action_key) = button.action_key.clone() {
            action_handles.push(FormAction {
                key: action_key,
                label: button.label.clone(),
                button_id: id,
                command,
                role: button.role,
            });
        }
        children.push(
            button
                .build_with_command(id, Rect::new(button_x, button_y, width, 2), command)
                .into(),
        );
        button_x += i32::from(width) + 2;
    }

    let used_height = metrics
        .field_height
        .saturating_add(if metrics.button_widths.is_empty() {
            0
        } else {
            3
        });
    BuiltFormContent {
        children,
        fields: field_handles,
        actions: action_handles,
        used_height,
    }
}

/// A semantic form dialog compiled into ordinary widgets.
#[derive(Debug, Clone)]
pub struct FormDialog {
    dialog: Dialog,
    fields: Vec<FormField>,
    actions: Vec<FormAction>,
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
    pub fn actions(&self) -> &[FormAction] {
        &self.actions
    }

    #[must_use]
    pub fn field(&self, key: &str) -> Option<&FormField> {
        self.fields
            .iter()
            .find(|field| field.key.as_deref() == Some(key))
    }

    #[must_use]
    pub fn action(&self, key: &str) -> Option<&FormAction> {
        self.actions.iter().find(|action| action.key == key)
    }

    #[must_use]
    pub fn action_for_command(&self, command: CommandId) -> Option<&FormAction> {
        self.actions.iter().find(|action| action.command == command)
    }

    #[must_use]
    pub fn field_input_id(&self, key: &str) -> Option<WidgetId> {
        self.field(key).map(|field| field.input_id)
    }

    #[must_use]
    pub fn values_from_root(&self, root: &Root) -> FormValues {
        FormValues::collect(&self.fields, |field| value_from_root(root, field))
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
    kind: FormFieldKind,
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

    #[must_use]
    pub const fn control_id(&self) -> WidgetId {
        self.input_id
    }

    #[must_use]
    pub const fn kind(&self) -> FormFieldKind {
        self.kind
    }
}

/// Semantic field control kind used for value extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFieldKind {
    Text,
    Bool,
    Choice,
    Select,
}

/// Stable handle for a semantic form action button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormAction {
    key: String,
    label: String,
    button_id: WidgetId,
    command: CommandId,
    role: ButtonRole,
}

impl FormAction {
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
}

/// Semantic action that ended a form dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormActionResult {
    key: String,
    label: Option<String>,
    command: Option<CommandId>,
    role: Option<ButtonRole>,
}

impl FormActionResult {
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: None,
            command: None,
            role: None,
        }
    }

    #[must_use]
    pub fn from_key_and_command(key: impl Into<String>, command: Option<CommandId>) -> Self {
        Self::new(key).command(command)
    }

    #[must_use]
    pub fn from_action(action: &FormAction) -> Self {
        Self {
            key: action.key.clone(),
            label: Some(action.label.clone()),
            command: Some(action.command),
            role: Some(action.role),
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub const fn command(mut self, command: Option<CommandId>) -> Self {
        self.command = command;
        self
    }

    #[must_use]
    pub const fn role(mut self, role: ButtonRole) -> Self {
        self.role = Some(role);
        self
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    #[must_use]
    pub fn label_value(&self) -> Option<&str> {
        self.label.as_deref()
    }

    #[must_use]
    pub const fn command_value(&self) -> Option<CommandId> {
        self.command
    }

    #[must_use]
    pub const fn role_value(&self) -> Option<ButtonRole> {
        self.role
    }

    #[must_use]
    pub fn is(&self, key: &str) -> bool {
        self.key == key
    }
}

/// One final field value read from a semantic form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldValue {
    key: Option<String>,
    label: String,
    input_id: WidgetId,
    kind: FormFieldKind,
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
    pub const fn control_id(&self) -> WidgetId {
        self.input_id
    }

    #[must_use]
    pub const fn kind(&self) -> FormFieldKind {
        self.kind
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    #[must_use]
    pub fn bool_value(&self) -> Option<bool> {
        match self.value.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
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
        mut value_for: impl FnMut(&FormField) -> Option<String>,
    ) -> Self {
        let mut values = Self::default();
        for field in fields {
            let value = value_for(field).unwrap_or_default();
            if let Some(key) = &field.key {
                values.keyed.insert(key.clone(), value.clone());
            }
            values.fields.push(FormFieldValue {
                key: field.key.clone(),
                label: field.label.clone(),
                input_id: field.input_id,
                kind: field.kind,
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

    pub fn get_usize(&self, key: &str) -> Result<Option<usize>, ParseIntError> {
        self.get(key).map(str::parse).transpose()
    }

    #[must_use]
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(parse_bool)
    }

    pub fn require(&self, key: &str) -> Result<&str, FormDataError> {
        self.get(key).ok_or_else(|| FormDataError::missing_key(key))
    }

    pub fn require_string(&self, key: &str) -> Result<String, FormDataError> {
        Ok(self.require(key)?.to_string())
    }

    pub fn require_i64(&self, key: &str) -> Result<i64, FormDataError> {
        self.require(key)?
            .parse()
            .map_err(|err| FormDataError::invalid_value(key, err))
    }

    pub fn require_usize(&self, key: &str) -> Result<usize, FormDataError> {
        self.require(key)?
            .parse()
            .map_err(|err| FormDataError::invalid_value(key, err))
    }

    pub fn require_bool(&self, key: &str) -> Result<bool, FormDataError> {
        let value = self.require(key)?;
        parse_bool(value).ok_or_else(|| FormDataError::invalid_value(key, "expected true or false"))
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
    action: Option<FormActionResult>,
    values: FormValues,
}

impl FormDialogResult {
    #[must_use]
    pub const fn new(command: Option<CommandId>, values: FormValues) -> Self {
        Self {
            command,
            action: None,
            values,
        }
    }

    #[must_use]
    pub fn new_with_action(
        command: Option<CommandId>,
        action_key: Option<String>,
        values: FormValues,
    ) -> Self {
        Self {
            command,
            action: action_key.map(|key| FormActionResult::from_key_and_command(key, command)),
            values,
        }
    }

    #[must_use]
    pub fn new_with_action_result(
        command: Option<CommandId>,
        action: Option<FormActionResult>,
        values: FormValues,
    ) -> Self {
        Self {
            command,
            action,
            values,
        }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        self.command
    }

    #[must_use]
    pub fn action_key(&self) -> Option<&str> {
        self.action.as_ref().map(FormActionResult::key)
    }

    #[must_use]
    pub const fn action(&self) -> Option<&FormActionResult> {
        self.action.as_ref()
    }

    #[must_use]
    pub fn action_binding<'a>(&self, schema: FormSpecSchema<'a>) -> Option<FormActionBinding<'a>> {
        self.action_key()
            .and_then(|key| schema.action_spec(key))
            .and_then(FormActionSpec::action_binding)
    }

    #[must_use]
    pub fn is_action(&self, key: &str) -> bool {
        self.action.as_ref().is_some_and(|action| action.is(key))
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

    pub fn value_usize(&self, key: &str) -> Result<Option<usize>, ParseIntError> {
        self.values.get_usize(key)
    }

    #[must_use]
    pub fn value_bool(&self, key: &str) -> Option<bool> {
        self.values.get_bool(key)
    }

    pub fn require_value(&self, key: &str) -> Result<&str, FormDataError> {
        self.values.require(key)
    }

    pub fn require_value_string(&self, key: &str) -> Result<String, FormDataError> {
        self.values.require_string(key)
    }

    pub fn require_value_i64(&self, key: &str) -> Result<i64, FormDataError> {
        self.values.require_i64(key)
    }

    pub fn require_value_usize(&self, key: &str) -> Result<usize, FormDataError> {
        self.values.require_usize(key)
    }

    pub fn require_value_bool(&self, key: &str) -> Result<bool, FormDataError> {
        self.values.require_bool(key)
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

/// A reusable semantic form field descriptor.
///
/// This is the first public intermediate representation for declarative forms:
/// builder APIs, future macros, or a parser can produce these descriptors and
/// hand them to [`FormDialogBuilder::form_fields`].
#[derive(Debug, Clone)]
pub struct FormFieldBuilder {
    key: String,
    label: String,
    control: FormControlBuilder,
}

impl FormFieldBuilder {
    #[must_use]
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        control: impl Into<FormControlBuilder>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            control: control.into(),
        }
    }

    #[must_use]
    pub fn bind(self, state: &FormState) -> Self {
        let key = self.key.clone();
        Self {
            control: self.control.bind(&key, state),
            ..self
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
    pub const fn kind(&self) -> FormFieldKind {
        self.control.kind()
    }

    fn into_spec(self) -> FieldSpec {
        FieldSpec {
            key: Some(self.key),
            label: self.label,
            control: self.control.into_spec(),
        }
    }
}

/// Public semantic form control descriptor used by [`FormFieldBuilder`].
#[derive(Debug, Clone)]
pub enum FormControlBuilder {
    Input(InputLineBuilder),
    CheckBox(CheckBoxBuilder),
    Choice(ChoiceBuilder),
    Select(SelectBuilder),
}

impl FormControlBuilder {
    #[must_use]
    pub fn bind(self, key: &str, state: &FormState) -> Self {
        match self {
            Self::Input(input) => Self::Input(input.bind_text(key, state)),
            Self::CheckBox(checkbox) => Self::CheckBox(checkbox.bind_bool(key, state)),
            Self::Choice(choice) => Self::Choice(choice.bind_index(key, state)),
            Self::Select(select) => Self::Select(select.bind_index(key, state)),
        }
    }

    #[must_use]
    pub const fn kind(&self) -> FormFieldKind {
        match self {
            Self::Input(_) => FormFieldKind::Text,
            Self::CheckBox(_) => FormFieldKind::Bool,
            Self::Choice(_) => FormFieldKind::Choice,
            Self::Select(_) => FormFieldKind::Select,
        }
    }

    fn into_spec(self) -> FieldControlSpec {
        match self {
            Self::Input(input) => FieldControlSpec::Input(input),
            Self::CheckBox(checkbox) => FieldControlSpec::CheckBox(checkbox),
            Self::Choice(choice) => FieldControlSpec::Choice(choice),
            Self::Select(select) => FieldControlSpec::Select(select),
        }
    }
}

impl From<InputLineBuilder> for FormControlBuilder {
    fn from(value: InputLineBuilder) -> Self {
        Self::Input(value)
    }
}

impl From<CheckBoxBuilder> for FormControlBuilder {
    fn from(value: CheckBoxBuilder) -> Self {
        Self::CheckBox(value)
    }
}

impl From<ChoiceBuilder> for FormControlBuilder {
    fn from(value: ChoiceBuilder) -> Self {
        Self::Choice(value)
    }
}

impl From<SelectBuilder> for FormControlBuilder {
    fn from(value: SelectBuilder) -> Self {
        Self::Select(value)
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

    pub fn set_usize(&mut self, key: impl Into<String>, value: usize) {
        self.set(key, value.to_string());
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.set(key, value.to_string());
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn get_i64(&self, key: &str) -> Result<Option<i64>, ParseIntError> {
        self.get(key).map(str::parse).transpose()
    }

    pub fn get_usize(&self, key: &str) -> Result<Option<usize>, ParseIntError> {
        self.get(key).map(str::parse).transpose()
    }

    #[must_use]
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(parse_bool)
    }

    pub fn require(&self, key: &str) -> Result<&str, FormDataError> {
        self.get(key).ok_or_else(|| FormDataError::missing_key(key))
    }

    pub fn require_string(&self, key: &str) -> Result<String, FormDataError> {
        Ok(self.require(key)?.to_string())
    }

    pub fn require_i64(&self, key: &str) -> Result<i64, FormDataError> {
        self.require(key)?
            .parse()
            .map_err(|err| FormDataError::invalid_value(key, err))
    }

    pub fn require_usize(&self, key: &str) -> Result<usize, FormDataError> {
        self.require(key)?
            .parse()
            .map_err(|err| FormDataError::invalid_value(key, err))
    }

    pub fn require_bool(&self, key: &str) -> Result<bool, FormDataError> {
        let value = self.require(key)?;
        parse_bool(value).ok_or_else(|| FormDataError::invalid_value(key, "expected true or false"))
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

/// Fallible adapter between plain Rust app data and string-backed form state.
///
/// This keeps the current declarative form boundary small while giving later
/// derive macros or text DSL compilers a stable target: generate a [`FormSpec`],
/// generate or call a [`FormData`] implementation, then let the application
/// helper run the form and commit accepted values.
pub trait FormData {
    type Error: Error + Send + Sync + 'static;

    fn to_form_state(&self) -> FormState;

    fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error>;
}

impl FormData for FormState {
    type Error = Infallible;

    fn to_form_state(&self) -> FormState {
        self.clone()
    }

    fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
        *self = state.clone();
        Ok(())
    }
}

/// Convenience error type for hand-written [`FormData`] implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormDataError {
    message: String,
}

impl FormDataError {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    #[must_use]
    pub fn missing_key(key: impl AsRef<str>) -> Self {
        Self::new(format!("missing form value `{}`", key.as_ref()))
    }

    #[must_use]
    pub fn invalid_value(key: impl AsRef<str>, source: impl fmt::Display) -> Self {
        Self::new(format!(
            "invalid form value for `{}`: {source}",
            key.as_ref()
        ))
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for FormDataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for FormDataError {}

#[derive(Debug, Clone)]
struct FieldSpec {
    key: Option<String>,
    label: String,
    control: FieldControlSpec,
}

#[derive(Debug, Clone)]
enum FieldControlSpec {
    Input(InputLineBuilder),
    CheckBox(CheckBoxBuilder),
    Choice(ChoiceBuilder),
    Select(SelectBuilder),
}

impl FieldControlSpec {
    const fn id(&self) -> Option<WidgetId> {
        match self {
            Self::Input(input) => input.id,
            Self::CheckBox(checkbox) => checkbox.id,
            Self::Choice(choice) => choice.id,
            Self::Select(select) => select.id,
        }
    }

    const fn kind(&self) -> FormFieldKind {
        match self {
            Self::Input(_) => FormFieldKind::Text,
            Self::CheckBox(_) => FormFieldKind::Bool,
            Self::Choice(_) => FormFieldKind::Choice,
            Self::Select(_) => FormFieldKind::Select,
        }
    }

    const fn uses_label_column(&self) -> bool {
        matches!(self, Self::Input(_) | Self::Choice(_) | Self::Select(_))
    }

    fn preferred_width(&self, label: &str) -> u16 {
        match self {
            Self::Input(input) => input.preferred_width(),
            Self::CheckBox(checkbox) => checkbox.preferred_width(label),
            Self::Choice(choice) => choice.preferred_width(label),
            Self::Select(select) => select.preferred_width(label),
        }
    }

    fn preferred_height(&self) -> u16 {
        match self {
            Self::Input(_) | Self::CheckBox(_) | Self::Select(_) => 1,
            Self::Choice(choice) => choice.preferred_height(),
        }
    }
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

/// Builder for a semantic boolean checkbox field.
#[derive(Debug, Clone)]
pub struct CheckBoxBuilder {
    id: Option<WidgetId>,
    checked: bool,
    help_ctx: HelpContext,
    width: Option<u16>,
}

impl CheckBoxBuilder {
    #[must_use]
    pub const fn new(checked: bool) -> Self {
        Self {
            id: None,
            checked,
            help_ctx: HC_NO_CONTEXT,
            width: None,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    #[must_use]
    pub fn bind_bool(mut self, key: &str, state: &FormState) -> Self {
        if let Some(value) = state.get_bool(key) {
            self.checked = value;
        }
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

    fn preferred_width(&self, label: &str) -> u16 {
        self.width
            .unwrap_or_else(|| marked_width(label).saturating_add(5).max(8))
    }

    fn build(self, id: WidgetId, bounds: Rect, label: impl Into<String>) -> CheckBoxes {
        let mut check_boxes =
            CheckBoxes::new(id, bounds, [label.into()]).with_help_ctx(self.help_ctx);
        if self.checked {
            check_boxes = check_boxes.with_checked_item(0);
        }
        check_boxes
    }
}

/// Builder for a semantic one-of-many choice field.
#[derive(Debug, Clone)]
pub struct ChoiceBuilder {
    id: Option<WidgetId>,
    items: Vec<String>,
    selected: usize,
    help_ctx: HelpContext,
    width: Option<u16>,
    height: Option<u16>,
}

impl ChoiceBuilder {
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: None,
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            help_ctx: HC_NO_CONTEXT,
            width: None,
            height: None,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }

    #[must_use]
    pub fn bind_index(mut self, key: &str, state: &FormState) -> Self {
        if let Ok(Some(value)) = state.get_usize(key) {
            self.selected = value;
        }
        self
    }

    #[must_use]
    pub const fn width(mut self, width: u16) -> Self {
        self.width = Some(width);
        self
    }

    #[must_use]
    pub const fn height(mut self, height: u16) -> Self {
        self.height = Some(height);
        self
    }

    #[must_use]
    pub const fn help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    fn preferred_width(&self, _label: &str) -> u16 {
        self.width.unwrap_or_else(|| {
            self.items
                .iter()
                .map(|item| marked_width(item))
                .max()
                .unwrap_or(0)
                .saturating_add(5)
                .max(8)
        })
    }

    fn preferred_height(&self) -> u16 {
        self.height
            .unwrap_or_else(|| (self.items.len() as u16).max(1))
            .max(1)
    }

    fn build(self, id: WidgetId, bounds: Rect) -> RadioButtons {
        RadioButtons::new(id, bounds, self.items)
            .with_selected(self.selected)
            .with_help_ctx(self.help_ctx)
    }
}

/// Builder for a semantic compact select field.
#[derive(Debug, Clone)]
pub struct SelectBuilder {
    id: Option<WidgetId>,
    items: Vec<String>,
    selected: usize,
    help_ctx: HelpContext,
    width: Option<u16>,
}

impl SelectBuilder {
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id: None,
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            help_ctx: HC_NO_CONTEXT,
            width: None,
        }
    }

    #[must_use]
    pub const fn id(mut self, id: WidgetId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub const fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }

    #[must_use]
    pub fn bind_index(mut self, key: &str, state: &FormState) -> Self {
        if let Ok(Some(value)) = state.get_usize(key) {
            self.selected = value;
        }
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

    fn preferred_width(&self, _label: &str) -> u16 {
        self.width.unwrap_or_else(|| {
            self.items
                .iter()
                .map(|item| marked_width(item))
                .max()
                .unwrap_or(0)
                .saturating_add(3)
                .max(8)
        })
    }

    fn build(self, id: WidgetId, bounds: Rect) -> DropDown {
        DropDown::new(id, bounds, self.items)
            .with_selected(self.selected)
            .with_help_ctx(self.help_ctx)
    }
}

/// Builder for a semantic command button.
#[derive(Debug, Clone)]
pub struct ButtonBuilder {
    id: Option<WidgetId>,
    label: String,
    command: Option<CommandId>,
    action_key: Option<String>,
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
            action_key: None,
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
    pub fn action(mut self, key: impl Into<String>) -> Self {
        self.action_key = Some(key.into());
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

    fn resolved_command(&self, base_id: WidgetId) -> CommandId {
        if let Some(command) = self.command {
            return command;
        }
        if self.role == ButtonRole::Cancel {
            return CM_CANCEL;
        }
        if self.role == ButtonRole::Default {
            return CM_OK;
        }
        if let Some(key) = self.action_key.as_deref() {
            return generated_action_command(base_id, key);
        }
        CM_OK
    }

    fn build_with_command(self, id: WidgetId, bounds: Rect, command: CommandId) -> Button {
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

fn value_from_root(root: &Root, field: &FormField) -> Option<String> {
    match field.kind {
        FormFieldKind::Text => root.input_line_text_value(field.input_id),
        FormFieldKind::Bool => root
            .check_boxes_checked_mask_value(field.input_id)
            .map(|mask| (mask & 1 != 0).to_string()),
        FormFieldKind::Choice => root
            .radio_buttons_selected_value(field.input_id)
            .map(|selected| selected.to_string()),
        FormFieldKind::Select => root
            .drop_down_selected_value(field.input_id)
            .map(|selected| selected.to_string()),
    }
}

fn keyed_or_indexed_widget_id(
    base_id: WidgetId,
    namespace: u64,
    key: Option<&str>,
    indexed_offset: u64,
) -> WidgetId {
    key.map_or_else(
        || base_id.child(indexed_offset),
        |key| stable_keyed_widget_id(base_id, namespace, key),
    )
}

fn stable_keyed_widget_id(base_id: WidgetId, namespace: u64, key: &str) -> WidgetId {
    let value = stable_key_hash(base_id, namespace, key);
    WidgetId::new(if value == 0 { namespace } else { value })
}

fn generated_action_command(base_id: WidgetId, key: &str) -> CommandId {
    let value = (stable_key_hash(base_id, ACTION_COMMAND_KEY_NAMESPACE, key) as u32) & 0x7fff_ffff;
    CommandId::new(ACTION_COMMAND_BASE | value)
}

fn stable_key_hash(base_id: WidgetId, namespace: u64, key: &str) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in base_id
        .0
        .to_le_bytes()
        .into_iter()
        .chain(namespace.to_le_bytes())
        .chain(key.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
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

fn build_semantic_nodes_into_window(
    nodes: Vec<UiNodeSpec>,
    window: &mut Window,
    bounds: Rect,
    start_y: i32,
    parent_id: WidgetId,
) -> Result<i32, UiSpecError> {
    let mut next_y = start_y;
    for (index, node) in nodes.into_iter().enumerate() {
        match node {
            UiNodeSpec::Component(component) => {
                return Err(UiSpecError::UnresolvedComponent {
                    index,
                    name: component.name().to_string(),
                });
            }
            UiNodeSpec::Form(form) => {
                let used_height = form
                    .build_into_window(window, bounds, next_y)
                    .map_err(|source| UiSpecError::InvalidForm { index, source })?;
                next_y += i32::from(used_height) + 1;
            }
            UiNodeSpec::Section(section) => {
                let used_height = section
                    .build_into_window(window, bounds, next_y, child_section_id(parent_id, index))
                    .map_err(|source| UiSpecError::InvalidSection {
                        index,
                        source: Box::new(source),
                    })?;
                next_y += i32::from(used_height) + 1;
            }
            UiNodeSpec::Tabs(tabs) => {
                let width = bounds.size.width.saturating_sub(4).max(1);
                let height = tabs.preferred_height(width);
                window.push_child(
                    tabs.build_with_bounds(
                        child_tabs_id(parent_id, index),
                        Rect::new(2, next_y, width, height),
                    )
                    .map_err(|source| UiSpecError::InvalidTabs {
                        index,
                        source: Box::new(source),
                    })?,
                );
                next_y += i32::from(height) + 1;
            }
            UiNodeSpec::Text(text) => {
                let width = bounds.size.width.saturating_sub(4).max(1);
                let height = text.preferred_height(width);
                window.push_child(text.build_with_bounds(
                    child_text_id(parent_id, index),
                    Rect::new(2, next_y, width, height),
                ));
                next_y += i32::from(height) + 1;
            }
            UiNodeSpec::Window(window_node) => {
                window.push_child(window_node.build().map_err(|source| {
                    UiSpecError::InvalidWindow {
                        index,
                        source: Box::new(source),
                    }
                })?);
            }
        }
    }
    Ok(next_y)
}

fn build_semantic_nodes_into_children(
    nodes: Vec<UiNodeSpec>,
    children: &mut Vec<WidgetNode>,
    bounds: Rect,
    start_y: i32,
    parent_id: WidgetId,
) -> Result<i32, UiSpecError> {
    let mut next_y = start_y;
    for (index, node) in nodes.into_iter().enumerate() {
        match node {
            UiNodeSpec::Component(component) => {
                return Err(UiSpecError::UnresolvedComponent {
                    index,
                    name: component.name().to_string(),
                });
            }
            UiNodeSpec::Form(form) => {
                let content = form
                    .into_model()
                    .map_err(|source| UiSpecError::InvalidForm { index, source })?
                    .build_body(bounds, next_y);
                children.extend(content.children);
                next_y += i32::from(content.used_height) + 1;
            }
            UiNodeSpec::Section(section) => {
                let used_height = build_section_into_children(
                    section,
                    children,
                    bounds,
                    next_y,
                    child_section_id(parent_id, index),
                )
                .map_err(|source| UiSpecError::InvalidSection {
                    index,
                    source: Box::new(source),
                })?;
                next_y += i32::from(used_height) + 1;
            }
            UiNodeSpec::Tabs(tabs) => {
                let height = tabs.preferred_height(bounds.size.width);
                children.push(
                    tabs.build_with_bounds(
                        child_tabs_id(parent_id, index),
                        Rect::new(0, next_y, bounds.size.width, height),
                    )
                    .map_err(|source| UiSpecError::InvalidTabs {
                        index,
                        source: Box::new(source),
                    })?,
                );
                next_y += i32::from(height) + 1;
            }
            UiNodeSpec::Text(text) => {
                let height = text.preferred_height(bounds.size.width);
                children.push(text.build_with_bounds(
                    child_text_id(parent_id, index),
                    Rect::new(0, next_y, bounds.size.width, height),
                ));
                next_y += i32::from(height) + 1;
            }
            UiNodeSpec::Window(window) => {
                children.push(
                    window
                        .build()
                        .map_err(|source| UiSpecError::InvalidWindow {
                            index,
                            source: Box::new(source),
                        })?,
                );
            }
        }
    }
    Ok(next_y)
}

fn build_section_into_children(
    section: UiSectionSpec,
    children: &mut Vec<WidgetNode>,
    bounds: Rect,
    start_y: i32,
    default_id: WidgetId,
) -> Result<u16, UiSpecError> {
    section.validate()?;
    let base_id = section.id.unwrap_or(default_id);
    let title = UiTextSpec::new(section.title);
    let height = title.preferred_height(bounds.size.width);
    children
        .push(title.build_with_bounds(base_id, Rect::new(0, start_y, bounds.size.width, height)));
    let content_y = start_y + i32::from(height) + 1;
    let next_y =
        build_semantic_nodes_into_children(section.nodes, children, bounds, content_y, base_id)?;
    Ok(height_between(start_y, next_y))
}

fn preferred_semantic_nodes_height(nodes: &[UiNodeSpec], width: u16) -> u16 {
    let mut height = 0u16;
    for node in nodes {
        let node_height = match node {
            UiNodeSpec::Component(_) => 1,
            UiNodeSpec::Form(form) => form.preferred_body_height(),
            UiNodeSpec::Section(section) => {
                let title = wrapped_ui_text_line_count(section.title(), width as usize) as u16;
                title
                    .saturating_add(1)
                    .saturating_add(preferred_semantic_nodes_height(section.node_specs(), width))
            }
            UiNodeSpec::Tabs(tabs) => tabs.preferred_height(width),
            UiNodeSpec::Text(text) => text.preferred_height(width),
            UiNodeSpec::Window(window) => window
                .bounds_hint()
                .map_or(DEFAULT_WINDOW_BOUNDS.size.height, |bounds| {
                    bounds.size.height
                }),
        };
        height = height
            .saturating_add(node_height)
            .saturating_add(if height == 0 { 0 } else { 1 });
    }
    height.max(1)
}

fn height_between(start_y: i32, next_y: i32) -> u16 {
    next_y
        .saturating_sub(start_y)
        .try_into()
        .unwrap_or(u16::MAX)
}

fn default_text_id(index: usize) -> WidgetId {
    DEFAULT_TEXT_ID.child(index as u64 * TEXT_STRIDE)
}

fn child_text_id(parent: WidgetId, index: usize) -> WidgetId {
    parent.child(TEXT_OFFSET + index as u64 * TEXT_STRIDE)
}

fn default_section_id(index: usize) -> WidgetId {
    DEFAULT_SECTION_ID.child(index as u64 * SECTION_STRIDE)
}

fn child_section_id(parent: WidgetId, index: usize) -> WidgetId {
    parent.child(SECTION_OFFSET + index as u64 * SECTION_STRIDE)
}

fn default_tabs_id(index: usize) -> WidgetId {
    DEFAULT_TABS_ID.child(index as u64 * TABS_STRIDE)
}

fn child_tabs_id(parent: WidgetId, index: usize) -> WidgetId {
    parent.child(TABS_OFFSET + index as u64 * TABS_STRIDE)
}

fn child_page_id(parent: WidgetId, index: usize) -> WidgetId {
    parent.child(TABS_OFFSET + 500 + index as u64 * TABS_STRIDE)
}

fn wrapped_ui_text_line_count(text: &str, width: usize) -> usize {
    if width == 0 {
        return 0;
    }

    let mut count = 0usize;
    for raw_line in text.split('\n') {
        if raw_line.is_empty() {
            count += 1;
            continue;
        }

        let mut remaining = raw_line.trim_end();
        while !remaining.is_empty() {
            let char_count = remaining.chars().count();
            if char_count <= width {
                count += 1;
                break;
            }

            let split_byte = remaining
                .char_indices()
                .nth(width)
                .map_or(remaining.len(), |(index, _)| index);
            let candidate = &remaining[..split_byte];
            let break_at = candidate
                .char_indices()
                .rev()
                .find(|(_, ch)| ch.is_whitespace())
                .map(|(index, _)| index)
                .filter(|index| *index > 0)
                .unwrap_or(split_byte);

            count += 1;
            remaining = remaining[break_at..].trim_start();
        }
    }
    count.max(1)
}

#[cfg(test)]
mod tests;

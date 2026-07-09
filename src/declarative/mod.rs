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
const DEFAULT_LAYOUT_ID: WidgetId = WidgetId::new(60_000);
const LAYOUT_OFFSET: u64 = 5_000;
const LAYOUT_STRIDE: u64 = 10;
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
mod mounted;
mod parser;
mod runtime;
mod schema;
mod ui;

pub use component::*;
pub use form_spec::*;
pub use mounted::*;
pub use runtime::*;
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

/// Creates the default caller-content slot for a declarative component.
///
/// The slot is valid only inside a component definition and is eliminated
/// during component expansion before retained widgets are built.
#[must_use]
pub const fn children_slot() -> UiNodeSpec {
    UiNodeSpec::children_slot()
}

/// Creates a semantic vertical layout container.
#[must_use]
pub const fn column() -> UiLayoutSpec {
    UiLayoutSpec::new(UiLayoutDirection::Column)
}

/// Creates a semantic horizontal layout container.
#[must_use]
pub const fn row() -> UiLayoutSpec {
    UiLayoutSpec::new(UiLayoutDirection::Row)
}

/// Parses a small text DSL into a data-shaped semantic form specification.
///
/// The syntax intentionally mirrors [`crate::form_spec!`] and stays form-only for now:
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
/// runtime; they provide a stable declaration boundary for properties and
/// reusable DSL files. Container components may place `@children` in their
/// template to project semantic child nodes supplied by an instance.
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
    pub const fn with_help_context(self, help_context: HelpContext) -> Self {
        self.help_ctx(help_context)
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

fn required_text(value: &str) -> ValidationResult {
    if value.trim().is_empty() {
        ValidationResult::Invalid(Cow::Borrowed("Value is required."))
    } else {
        ValidationResult::Valid
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ActionCommandPolicy {
    ClassicModal,
    TrackedModeless,
}

fn value_from_root(root: &Root, field: &FormField) -> Option<String> {
    value_from_root_kind(root, field.input_id(), field.kind())
}

fn value_from_root_kind(root: &Root, input_id: WidgetId, kind: FormFieldKind) -> Option<String> {
    match kind {
        FormFieldKind::Text => root.input_line_text_value(input_id),
        FormFieldKind::Bool => root
            .check_boxes_checked_mask_value(input_id)
            .map(|mask| (mask & 1 != 0).to_string()),
        FormFieldKind::Choice => root
            .radio_buttons_selected_value(input_id)
            .map(|selected| selected.to_string()),
        FormFieldKind::Select => root
            .drop_down_selected_value(input_id)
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

#[derive(Debug, Clone, Copy)]
struct SemanticLayoutArea {
    x: i32,
    width: u16,
}

impl SemanticLayoutArea {
    fn new(x: i32, width: u16) -> Self {
        Self {
            x,
            width: if width == 0 { 1 } else { width },
        }
    }

    fn padded(self, padding: UiPadding) -> Self {
        let width = self.width.saturating_sub(padding.horizontal()).max(1);
        Self::new(self.x + padding.left() as i32, width)
    }

    fn aligned(self, child_width: u16, alignment: UiLayoutAlignment) -> Self {
        let width = child_width.min(self.width).max(1);
        let leftover = self.width.saturating_sub(width);
        let offset = match alignment {
            UiLayoutAlignment::Start | UiLayoutAlignment::Stretch => 0,
            UiLayoutAlignment::Center => leftover / 2,
            UiLayoutAlignment::End => leftover,
        };
        Self::new(self.x + offset as i32, width)
    }
}

fn build_semantic_nodes_into_window(
    nodes: Vec<UiNodeSpec>,
    window: &mut Window,
    bounds: Rect,
    start_y: i32,
    parent_id: WidgetId,
) -> Result<i32, UiSpecError> {
    build_semantic_nodes_into_window_at(
        nodes,
        window,
        bounds,
        SemanticLayoutArea::new(0, bounds.size.width),
        start_y,
        parent_id,
        1,
    )
}

fn build_semantic_nodes_into_window_at(
    nodes: Vec<UiNodeSpec>,
    window: &mut Window,
    bounds: Rect,
    area: SemanticLayoutArea,
    start_y: i32,
    parent_id: WidgetId,
    gap: u16,
) -> Result<i32, UiSpecError> {
    let mut next_y = start_y;
    for (index, node) in nodes.into_iter().enumerate() {
        if index > 0 {
            next_y += i32::from(gap);
        }
        match node {
            UiNodeSpec::ChildrenSlot => {
                return Err(UiSpecError::UnresolvedChildrenSlot { index });
            }
            UiNodeSpec::Component(component) => {
                return Err(UiSpecError::UnresolvedComponent {
                    index,
                    name: component.name().to_string(),
                });
            }
            UiNodeSpec::Form(form) => {
                let used_height = form
                    .build_into_window_at(
                        window,
                        Rect::new(0, 0, area.width, bounds.size.height),
                        area.x,
                        next_y,
                    )
                    .map_err(|source| UiSpecError::InvalidForm { index, source })?;
                next_y += i32::from(used_height);
            }
            UiNodeSpec::Layout(layout) => {
                let used_height = layout
                    .build_into_window_at(
                        window,
                        bounds,
                        area,
                        next_y,
                        child_layout_id(parent_id, index),
                    )
                    .map_err(|source| UiSpecError::InvalidLayout {
                        index,
                        source: Box::new(source),
                    })?;
                next_y += i32::from(used_height);
            }
            UiNodeSpec::Section(section) => {
                let used_height = section
                    .build_into_window_at(
                        window,
                        bounds,
                        area,
                        next_y,
                        child_section_id(parent_id, index),
                    )
                    .map_err(|source| UiSpecError::InvalidSection {
                        index,
                        source: Box::new(source),
                    })?;
                next_y += i32::from(used_height);
            }
            UiNodeSpec::Tabs(tabs) => {
                let width = area.width.saturating_sub(4).max(1);
                let height = tabs.preferred_height(width);
                window.push_child(
                    tabs.build_with_bounds(
                        child_tabs_id(parent_id, index),
                        Rect::new(area.x + 2, next_y, width, height),
                    )
                    .map_err(|source| UiSpecError::InvalidTabs {
                        index,
                        source: Box::new(source),
                    })?,
                );
                next_y += i32::from(height);
            }
            UiNodeSpec::Text(text) => {
                let width = area.width.saturating_sub(4).max(1);
                let height = text.preferred_height(width);
                window.push_child(text.build_with_bounds(
                    child_text_id(parent_id, index),
                    Rect::new(area.x + 2, next_y, width, height),
                ));
                next_y += i32::from(height);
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
    build_semantic_nodes_into_children_at(
        nodes,
        children,
        bounds,
        SemanticLayoutArea::new(0, bounds.size.width),
        start_y,
        parent_id,
        1,
    )
}

fn build_semantic_nodes_into_children_at(
    nodes: Vec<UiNodeSpec>,
    children: &mut Vec<WidgetNode>,
    bounds: Rect,
    area: SemanticLayoutArea,
    start_y: i32,
    parent_id: WidgetId,
    gap: u16,
) -> Result<i32, UiSpecError> {
    let mut next_y = start_y;
    for (index, node) in nodes.into_iter().enumerate() {
        if index > 0 {
            next_y += i32::from(gap);
        }
        match node {
            UiNodeSpec::ChildrenSlot => {
                return Err(UiSpecError::UnresolvedChildrenSlot { index });
            }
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
                    .build_body_at(
                        Rect::new(0, 0, area.width, bounds.size.height),
                        area.x,
                        next_y,
                    );
                children.extend(content.children);
                next_y += i32::from(content.used_height);
            }
            UiNodeSpec::Layout(layout) => {
                let used_height = layout
                    .build_into_children_at(
                        children,
                        bounds,
                        area,
                        next_y,
                        child_layout_id(parent_id, index),
                    )
                    .map_err(|source| UiSpecError::InvalidLayout {
                        index,
                        source: Box::new(source),
                    })?;
                next_y += i32::from(used_height);
            }
            UiNodeSpec::Section(section) => {
                let used_height = build_section_into_children(
                    section,
                    children,
                    bounds,
                    area,
                    next_y,
                    child_section_id(parent_id, index),
                )
                .map_err(|source| UiSpecError::InvalidSection {
                    index,
                    source: Box::new(source),
                })?;
                next_y += i32::from(used_height);
            }
            UiNodeSpec::Tabs(tabs) => {
                let height = tabs.preferred_height(area.width);
                children.push(
                    tabs.build_with_bounds(
                        child_tabs_id(parent_id, index),
                        Rect::new(area.x, next_y, area.width, height),
                    )
                    .map_err(|source| UiSpecError::InvalidTabs {
                        index,
                        source: Box::new(source),
                    })?,
                );
                next_y += i32::from(height);
            }
            UiNodeSpec::Text(text) => {
                let height = text.preferred_height(area.width);
                children.push(text.build_with_bounds(
                    child_text_id(parent_id, index),
                    Rect::new(area.x, next_y, area.width, height),
                ));
                next_y += i32::from(height);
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
    area: SemanticLayoutArea,
    start_y: i32,
    default_id: WidgetId,
) -> Result<u16, UiSpecError> {
    section.validate()?;
    let base_id = section.id.unwrap_or(default_id);
    let title = UiTextSpec::new(section.title);
    let height = title.preferred_height(area.width);
    children.push(title.build_with_bounds(base_id, Rect::new(area.x, start_y, area.width, height)));
    let content_y = start_y + i32::from(height) + 1;
    let next_y = build_semantic_nodes_into_children_at(
        section.nodes,
        children,
        bounds,
        area,
        content_y,
        base_id,
        1,
    )?;
    Ok(height_between(start_y, next_y))
}

fn preferred_semantic_nodes_height(nodes: &[UiNodeSpec], width: u16) -> u16 {
    preferred_semantic_nodes_height_with_gap(nodes, width, 1)
}

fn preferred_semantic_nodes_height_with_gap(nodes: &[UiNodeSpec], width: u16, gap: u16) -> u16 {
    let mut height = 0u16;
    for (index, node) in nodes.iter().enumerate() {
        let node_height = preferred_semantic_node_height(node, width);
        height = height
            .saturating_add(node_height)
            .saturating_add(if index == 0 { 0 } else { gap });
    }
    height.max(1)
}

fn preferred_semantic_node_height(node: &UiNodeSpec, width: u16) -> u16 {
    match node {
        UiNodeSpec::ChildrenSlot => 0,
        UiNodeSpec::Component(_) => 1,
        UiNodeSpec::Form(form) => form.preferred_body_height(),
        UiNodeSpec::Layout(layout) => layout.preferred_height(width),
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
    }
}

fn preferred_semantic_node_width(node: &UiNodeSpec, available_width: u16) -> u16 {
    match node {
        UiNodeSpec::Tabs(tabs) => tabs
            .bounds_hint()
            .map_or(available_width, |bounds| bounds.size.width),
        UiNodeSpec::Window(window) => window
            .bounds_hint()
            .map_or(DEFAULT_WINDOW_BOUNDS.size.width, |bounds| bounds.size.width)
            .min(available_width),
        _ => available_width,
    }
    .max(1)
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

fn default_layout_id(index: usize) -> WidgetId {
    DEFAULT_LAYOUT_ID.child(index as u64 * LAYOUT_STRIDE)
}

fn child_layout_id(parent: WidgetId, index: usize) -> WidgetId {
    parent.child(LAYOUT_OFFSET + index as u64 * LAYOUT_STRIDE)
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

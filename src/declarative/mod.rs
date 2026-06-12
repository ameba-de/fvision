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
    str::FromStr,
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

/// Builds a semantic UI specification with a small Rust macro DSL.
///
/// The macro emits [`UiSpec`] data, not retained widgets. Each nested `form`
/// block reuses the [`form_spec!`] grammar so the Rust macro and text DSL stay
/// aligned as the UI root grows.
///
/// ```
/// # use fvision::{ui_spec, widgets::WidgetId};
/// let spec = ui_spec! {
///     form {
///         title: "Profile",
///         id: WidgetId::new(42),
///         fields: {
///             text name: "~N~ame" = "Ada", required, max_len(40);
///         },
///         actions: {
///             default save: "~S~ave";
///         },
///     }
/// };
/// assert!(spec.validate().is_ok());
/// ```
#[macro_export]
macro_rules! ui_spec {
    () => {
        $crate::declarative::UiSpec::new()
    };
    ($($nodes:tt)+) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let mut nodes = ::std::vec::Vec::new();
            $crate::__fvision_ui_spec_push_nodes!(nodes; $($nodes)*);
            $crate::declarative::UiSpec::new().nodes(nodes)
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_push_nodes {
    ($nodes:ident;) => {};
    (
        $nodes:ident;
        text $text:expr ;
        $($rest:tt)*
    ) => {
        $nodes.push($crate::declarative::UiNodeSpec::text(
            $crate::declarative::UiTextSpec::new($text),
        ));
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        section {
            title: $title:expr
            $(, id: $id:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        ,
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_section_node! {
            title: $title
            $(, id: $id)?
            , nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        section {
            title: $title:expr
            $(, id: $id:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_section_node! {
            title: $title
            $(, id: $id)?
            , nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        tabs {
            $(id: $id:expr,)?
            $(bounds: $bounds:expr,)?
            $(help_ctx: $help_ctx:expr,)?
            $(render_mode: $render_mode:expr,)?
            pages: { $($pages:tt)* }
            $(,)?
        }
        ,
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_tabs_node! {
            $(id: $id,)?
            $(bounds: $bounds,)?
            $(help_ctx: $help_ctx,)?
            $(render_mode: $render_mode,)?
            pages: { $($pages)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        tabs {
            $(id: $id:expr,)?
            $(bounds: $bounds:expr,)?
            $(help_ctx: $help_ctx:expr,)?
            $(render_mode: $render_mode:expr,)?
            pages: { $($pages:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_tabs_node! {
            $(id: $id,)?
            $(bounds: $bounds,)?
            $(help_ctx: $help_ctx,)?
            $(render_mode: $render_mode,)?
            pages: { $($pages)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        window {
            title: $title:expr
            $(, id: $id:expr)?
            $(, bounds: $bounds:expr)?
            $(, help_ctx: $help_ctx:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        ,
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_window_node! {
            title: $title
            $(, id: $id)?
            $(, bounds: $bounds)?
            $(, help_ctx: $help_ctx)?
            , nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        window {
            title: $title:expr
            $(, id: $id:expr)?
            $(, bounds: $bounds:expr)?
            $(, help_ctx: $help_ctx:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_window_node! {
            title: $title
            $(, id: $id)?
            $(, bounds: $bounds)?
            $(, help_ctx: $help_ctx)?
            , nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        form { $($form:tt)* }
        ,
        $($rest:tt)*
    ) => {
        $nodes.push($crate::declarative::UiNodeSpec::form($crate::form_spec! { $($form)* }));
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        form { $($form:tt)* }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::declarative::UiNodeSpec::form($crate::form_spec! { $($form)* }));
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_tabs_node {
    (
        $(id: $id:expr,)?
        $(bounds: $bounds:expr,)?
        $(help_ctx: $help_ctx:expr,)?
        $(render_mode: $render_mode:expr,)?
        pages: { $($pages:tt)* }
    ) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let mut pages = ::std::vec::Vec::new();
            $crate::__fvision_ui_spec_push_tab_pages!(pages; $($pages)*);
            $crate::declarative::UiNodeSpec::tabs(
                $crate::declarative::UiTabsSpec::new()
                    $(.id($id))?
                    $(.bounds($bounds))?
                    $(.help_ctx($help_ctx))?
                    $(.render_mode($render_mode))?
                    .pages(pages),
            )
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_push_tab_pages {
    ($pages:ident;) => {};
    (
        $pages:ident;
        page {
            title: $title:expr
            $(, disabled: $disabled:expr)?
            $(, shortcut: $shortcut:expr)?
            $(, default_focus: $default_focus:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        ,
        $($rest:tt)*
    ) => {
        $pages.push($crate::__fvision_ui_spec_tab_page! {
            title: $title
            $(, disabled: $disabled)?
            $(, shortcut: $shortcut)?
            $(, default_focus: $default_focus)?
            , nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_tab_pages!($pages; $($rest)*);
    };
    (
        $pages:ident;
        page {
            title: $title:expr
            $(, disabled: $disabled:expr)?
            $(, shortcut: $shortcut:expr)?
            $(, default_focus: $default_focus:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $pages.push($crate::__fvision_ui_spec_tab_page! {
            title: $title
            $(, disabled: $disabled)?
            $(, shortcut: $shortcut)?
            $(, default_focus: $default_focus)?
            , nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_tab_pages!($pages; $($rest)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_tab_page {
    (
        title: $title:expr
        $(, disabled: $disabled:expr)?
        $(, shortcut: $shortcut:expr)?
        $(, default_focus: $default_focus:expr)?
        , nodes: { $($children:tt)* }
    ) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let mut children = ::std::vec::Vec::new();
            $crate::__fvision_ui_spec_push_nodes!(children; $($children)*);
            $crate::declarative::UiTabPageSpec::new($title)
                $(.disabled($disabled))?
                $(.shortcut($shortcut))?
                $(.default_focus($default_focus))?
                .nodes(children)
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_section_node {
    (
        title: $title:expr
        $(, id: $id:expr)?
        , nodes: { $($children:tt)* }
    ) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let mut children = ::std::vec::Vec::new();
            $crate::__fvision_ui_spec_push_nodes!(children; $($children)*);
            $crate::declarative::UiNodeSpec::section(
                $crate::declarative::UiSectionSpec::new($title)
                    $(.id($id))?
                    .nodes(children),
            )
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_window_node {
    (
        title: $title:expr
        $(, id: $id:expr)?
        $(, bounds: $bounds:expr)?
        $(, help_ctx: $help_ctx:expr)?
        , nodes: { $($children:tt)* }
    ) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let mut children = ::std::vec::Vec::new();
            $crate::__fvision_ui_spec_push_nodes!(children; $($children)*);
            $crate::declarative::UiNodeSpec::window(
                $crate::declarative::UiWindowSpec::new($title)
                    $(.id($id))?
                    $(.bounds($bounds))?
                    $(.help_ctx($help_ctx))?
                    .nodes(children),
            )
        }
    }};
}

/// Builds a validated-data form specification with a small Rust macro DSL.
///
/// The macro emits [`FormSpec`] data, not widgets. That keeps this layer useful
/// as a prototype for future proc macros or text parsers while all validation
/// and widget construction still flow through the normal declarative pipeline.
///
/// ```
/// # use fvision::{form_spec, widgets::WidgetId};
/// let spec = form_spec! {
///     title: "Settings",
///     state: Settings,
///     id: WidgetId::new(42),
///     input_width: 18,
///     fields: {
///         text name: "~N~ame" = "Ada", required, max_len(40);
///         integer age: "~A~ge" = 37, range(0, 120), width(6);
///         checkbox logs: "~L~ogs" = true;
///         select theme: "~T~heme" = ["Light", "Dark"], selected(1);
///     },
///     actions: {
///         default apply: "~A~pply";
///         cancel cancel: "~C~ancel";
///     },
/// };
/// assert!(spec.validate().is_ok());
/// ```
#[macro_export]
macro_rules! form_spec {
    (
        title: $title:expr
        $(, state: $state:path)?
        $(, id: $id:expr)?
        $(, bounds: $bounds:expr)?
        $(, help_ctx: $help_ctx:expr)?
        $(, label_width: $label_width:expr)?
        $(, input_width: $input_width:expr)?
        , fields: { $($fields:tt)* }
        $(, actions: { $($actions:tt)* })?
        $(,)?
    ) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let mut spec = $crate::declarative::FormSpec::new($title)
                $(.state(stringify!($state)))?
                $(.id($id))?
                $(.bounds($bounds))?
                $(.help_ctx($help_ctx))?
                $(.label_width($label_width))?
                $(.input_width($input_width))?;
            let mut fields = ::std::vec::Vec::new();
            $crate::__fvision_form_spec_push_fields!(fields; $($fields)*);
            spec = spec.fields(fields);
            $(
                let mut actions = ::std::vec::Vec::new();
                $crate::__fvision_form_spec_push_actions!(actions; $($actions)*);
                spec = spec.actions(actions);
            )?
            spec
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_form_spec_push_fields {
    ($fields:ident;) => {};
    (
        $fields:ident;
        text $key:ident : $label:literal = $value:expr
        $(, $option:ident $(($($args:expr),* $(,)?))?)* ;
        $($rest:tt)*
    ) => {
        $fields.push($crate::declarative::FormFieldSpec::new(
            stringify!($key),
            $label,
            $crate::__fvision_form_spec_control_options!(
                $crate::declarative::FormControlSpec::text($value)
                $(, $option $(($($args),*))?)*
            ),
        ));
        $crate::__fvision_form_spec_push_fields!($fields; $($rest)*);
    };
    (
        $fields:ident;
        integer $key:ident : $label:literal = $value:expr
        $(, $option:ident $(($($args:expr),* $(,)?))?)* ;
        $($rest:tt)*
    ) => {
        $fields.push($crate::declarative::FormFieldSpec::new(
            stringify!($key),
            $label,
            $crate::__fvision_form_spec_control_options!(
                $crate::declarative::FormControlSpec::integer($value)
                $(, $option $(($($args),*))?)*
            ),
        ));
        $crate::__fvision_form_spec_push_fields!($fields; $($rest)*);
    };
    (
        $fields:ident;
        checkbox $key:ident : $label:literal = $checked:expr
        $(, $option:ident $(($($args:expr),* $(,)?))?)* ;
        $($rest:tt)*
    ) => {
        $fields.push($crate::declarative::FormFieldSpec::new(
            stringify!($key),
            $label,
            $crate::__fvision_form_spec_control_options!(
                $crate::declarative::FormControlSpec::checkbox($checked)
                $(, $option $(($($args),*))?)*
            ),
        ));
        $crate::__fvision_form_spec_push_fields!($fields; $($rest)*);
    };
    (
        $fields:ident;
        choice $key:ident : $label:literal = [$($item:expr),* $(,)?]
        $(, $option:ident $(($($args:expr),* $(,)?))?)* ;
        $($rest:tt)*
    ) => {
        $fields.push($crate::declarative::FormFieldSpec::new(
            stringify!($key),
            $label,
            $crate::__fvision_form_spec_control_options!(
                $crate::declarative::FormControlSpec::choice([$($item),*])
                $(, $option $(($($args),*))?)*
            ),
        ));
        $crate::__fvision_form_spec_push_fields!($fields; $($rest)*);
    };
    (
        $fields:ident;
        select $key:ident : $label:literal = [$($item:expr),* $(,)?]
        $(, $option:ident $(($($args:expr),* $(,)?))?)* ;
        $($rest:tt)*
    ) => {
        $fields.push($crate::declarative::FormFieldSpec::new(
            stringify!($key),
            $label,
            $crate::__fvision_form_spec_control_options!(
                $crate::declarative::FormControlSpec::select([$($item),*])
                $(, $option $(($($args),*))?)*
            ),
        ));
        $crate::__fvision_form_spec_push_fields!($fields; $($rest)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_form_spec_control_options {
    ($control:expr $(,)?) => {
        $control
    };
    ($control:expr, required $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.required() $($rest)*)
    };
    ($control:expr, password $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.password(true) $($rest)*)
    };
    ($control:expr, max_len($max_len:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.max_len($max_len) $($rest)*)
    };
    ($control:expr, range($min:expr, $max:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.range($min, $max) $($rest)*)
    };
    ($control:expr, selected($selected:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.selected($selected) $($rest)*)
    };
    ($control:expr, width($width:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.width($width) $($rest)*)
    };
    ($control:expr, height($height:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_control_options!($control.height($height) $($rest)*)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_form_spec_push_actions {
    ($actions:ident;) => {};
    (
        $actions:ident;
        action $key:ident : $label:literal
        $(, $option:ident ($arg:expr))* ;
        $($rest:tt)*
    ) => {
        $actions.push($crate::__fvision_form_spec_action_options!(
            $crate::declarative::FormActionSpec::action(stringify!($key), $label)
            $(, $option($arg))*
        ));
        $crate::__fvision_form_spec_push_actions!($actions; $($rest)*);
    };
    (
        $actions:ident;
        default $key:ident : $label:literal
        $(, $option:ident ($arg:expr))* ;
        $($rest:tt)*
    ) => {
        $actions.push($crate::__fvision_form_spec_action_options!(
            $crate::declarative::FormActionSpec::action(stringify!($key), $label).default()
            $(, $option($arg))*
        ));
        $crate::__fvision_form_spec_push_actions!($actions; $($rest)*);
    };
    (
        $actions:ident;
        cancel $key:ident : $label:literal
        $(, $option:ident ($arg:expr))* ;
        $($rest:tt)*
    ) => {
        $actions.push($crate::__fvision_form_spec_action_options!(
            $crate::declarative::FormActionSpec::action(stringify!($key), $label).cancel()
            $(, $option($arg))*
        ));
        $crate::__fvision_form_spec_push_actions!($actions; $($rest)*);
    };
    (
        $actions:ident;
        button $label:literal
        $(, $option:ident ($arg:expr))* ;
        $($rest:tt)*
    ) => {
        $actions.push($crate::__fvision_form_spec_action_options!(
            $crate::declarative::FormActionSpec::new($label)
            $(, $option($arg))*
        ));
        $crate::__fvision_form_spec_push_actions!($actions; $($rest)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_form_spec_action_options {
    ($action:expr $(,)?) => {
        $action
    };
    ($action:expr, command($command:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_action_options!($action.command($command) $($rest)*)
    };
    ($action:expr, width($width:expr) $($rest:tt)*) => {
        $crate::__fvision_form_spec_action_options!($action.width($width) $($rest)*)
    };
}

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
        self.ui.validate()
    }

    pub fn build(self) -> Result<Vec<WidgetNode>, UiSpecError> {
        self.ui.build()
    }

    pub fn build_into_root(self, root: &mut Root) -> Result<(), UiSpecError> {
        self.ui.build_into_root(root)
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiComponentInstanceSpec {
    name: String,
    properties: Vec<UiPropertyAssignmentSpec>,
}

impl UiComponentInstanceSpec {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            properties: Vec::new(),
        }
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

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn property_assignments(&self) -> &[UiPropertyAssignmentSpec] {
        &self.properties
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
        let mut stack = Vec::new();
        Ok(UiSpec {
            nodes: self.expand_nodes(ui.node_specs(), &mut stack)?,
        })
    }

    pub fn expand_component(
        &self,
        component: &UiComponentSpec,
    ) -> Result<UiSpec, UiComponentRegistryError> {
        validate_component_definition(component)?;
        let mut stack = vec![component.name().to_string()];
        let bound = component.ui_spec().clone().bind(&component.initial_state());
        Ok(UiSpec {
            nodes: self.expand_nodes(bound.node_specs(), &mut stack)?,
        })
    }

    fn expand_nodes(
        &self,
        nodes: &[UiNodeSpec],
        stack: &mut Vec<String>,
    ) -> Result<Vec<UiNodeSpec>, UiComponentRegistryError> {
        let mut expanded = Vec::new();
        for node in nodes {
            expanded.extend(self.expand_node(node, stack)?);
        }
        Ok(expanded)
    }

    fn expand_node(
        &self,
        node: &UiNodeSpec,
        stack: &mut Vec<String>,
    ) -> Result<Vec<UiNodeSpec>, UiComponentRegistryError> {
        match node {
            UiNodeSpec::Component(component) => self.expand_instance(component, stack),
            UiNodeSpec::Form(form) => Ok(vec![UiNodeSpec::Form(form.clone())]),
            UiNodeSpec::Section(section) => Ok(vec![UiNodeSpec::Section(UiSectionSpec {
                title: section.title.clone(),
                id: section.id,
                nodes: self.expand_nodes(section.node_specs(), stack)?,
            })]),
            UiNodeSpec::Tabs(tabs) => {
                let mut pages = Vec::with_capacity(tabs.pages.len());
                for page in &tabs.pages {
                    pages.push(UiTabPageSpec {
                        title: page.title.clone(),
                        disabled: page.disabled,
                        shortcut: page.shortcut,
                        default_focus: page.default_focus,
                        nodes: self.expand_nodes(page.node_specs(), stack)?,
                    });
                }
                Ok(vec![UiNodeSpec::Tabs(UiTabsSpec {
                    id: tabs.id,
                    bounds: tabs.bounds,
                    help_ctx: tabs.help_ctx,
                    render_mode: tabs.render_mode,
                    pages,
                })])
            }
            UiNodeSpec::Text(text) => Ok(vec![UiNodeSpec::Text(text.clone())]),
            UiNodeSpec::Window(window) => Ok(vec![UiNodeSpec::Window(UiWindowSpec {
                title: window.title.clone(),
                id: window.id,
                bounds: window.bounds,
                help_ctx: window.help_ctx,
                nodes: self.expand_nodes(window.node_specs(), stack)?,
            })]),
        }
    }

    fn expand_instance(
        &self,
        instance: &UiComponentInstanceSpec,
        stack: &mut Vec<String>,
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
        if stack.iter().any(|name| name == component.name()) {
            return Err(UiComponentRegistryError::RecursiveComponent {
                name: component.name().to_string(),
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

        stack.push(component.name().to_string());
        let bound = component.ui_spec().clone().bind(&state);
        let expanded = self.expand_nodes(bound.node_specs(), stack);
        stack.pop();
        expanded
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
            Self::EmptyComponentName
            | Self::DuplicateComponent { .. }
            | Self::EmptyComponentProperty { .. }
            | Self::DuplicateComponentProperty { .. }
            | Self::InvalidComponentPropertyDefault { .. }
            | Self::MissingComponent { .. }
            | Self::RecursiveComponent { .. }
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

/// A semantic declarative UI specification.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UiSpec {
    nodes: Vec<UiNodeSpec>,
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
                other => widgets.push(other.build_at(index)?),
            }
        }
        Ok(widgets)
    }

    pub fn build_into_root(self, root: &mut Root) -> Result<(), UiSpecError> {
        for node in self.build()? {
            root.push_child(node);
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
    Component(UiComponentInstanceSpec),
    Form(FormSpec),
    Section(UiSectionSpec),
    Tabs(UiTabsSpec),
    Text(UiTextSpec),
    Window(UiWindowSpec),
}

impl UiNodeSpec {
    #[must_use]
    pub const fn component(component: UiComponentInstanceSpec) -> Self {
        Self::Component(component)
    }

    #[must_use]
    pub const fn form(form: FormSpec) -> Self {
        Self::Form(form)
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
            Self::Component(_) => UiNodeKind::Component,
            Self::Form(_) => UiNodeKind::Form,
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
            Self::Form(_) | Self::Section(_) | Self::Tabs(_) | Self::Text(_) | Self::Window(_) => {
                None
            }
        }
    }

    #[must_use]
    pub const fn form_spec(&self) -> Option<&FormSpec> {
        match self {
            Self::Form(form) => Some(form),
            Self::Component(_)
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
            Self::Component(_)
            | Self::Form(_)
            | Self::Tabs(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn tabs_spec(&self) -> Option<&UiTabsSpec> {
        match self {
            Self::Tabs(tabs) => Some(tabs),
            Self::Component(_)
            | Self::Form(_)
            | Self::Section(_)
            | Self::Text(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn text_spec(&self) -> Option<&UiTextSpec> {
        match self {
            Self::Text(text) => Some(text),
            Self::Component(_)
            | Self::Form(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Window(_) => None,
        }
    }

    #[must_use]
    pub const fn window_spec(&self) -> Option<&UiWindowSpec> {
        match self {
            Self::Window(window) => Some(window),
            Self::Component(_)
            | Self::Form(_)
            | Self::Section(_)
            | Self::Tabs(_)
            | Self::Text(_) => None,
        }
    }

    #[must_use]
    pub fn bind(self, state: &FormState) -> Self {
        match self {
            Self::Component(component) => Self::Component(component),
            Self::Form(form) => Self::Form(form.bind(state)),
            Self::Section(section) => Self::Section(section.bind(state)),
            Self::Tabs(tabs) => Self::Tabs(tabs.bind(state)),
            Self::Text(text) => Self::Text(text),
            Self::Window(window) => Self::Window(window.bind(state)),
        }
    }

    pub fn bind_checked(self, state: &FormState) -> Result<Self, FormDataError> {
        match self {
            Self::Component(component) => Ok(Self::Component(component)),
            Self::Form(form) => Ok(Self::Form(form.bind_checked(state)?)),
            Self::Section(section) => Ok(Self::Section(section.bind_checked(state)?)),
            Self::Tabs(tabs) => Ok(Self::Tabs(tabs.bind_checked(state)?)),
            Self::Text(text) => Ok(Self::Text(text)),
            Self::Window(window) => Ok(Self::Window(window.bind_checked(state)?)),
        }
    }

    pub fn validate_state(&self, state: &FormState) -> Result<(), FormDataError> {
        match self {
            Self::Component(_) => Ok(()),
            Self::Form(form) => form.validate_state(state),
            Self::Section(section) => section.validate_state(state),
            Self::Tabs(tabs) => tabs.validate_state(state),
            Self::Text(_) => Ok(()),
            Self::Window(window) => window.validate_state(state),
        }
    }

    fn validate_at(&self, index: usize) -> Result<(), UiSpecError> {
        match self {
            Self::Component(component) => component
                .validate()
                .map_err(|source| UiSpecError::InvalidComponent { index, source }),
            Self::Form(form) => form
                .validate()
                .map_err(|source| UiSpecError::InvalidForm { index, source }),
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
            Self::Component(component) => Err(UiSpecError::UnresolvedComponent {
                index: 0,
                name: component.name().to_string(),
            }),
            Self::Form(form) => form
                .build()
                .map(WidgetNode::from)
                .map_err(|source| UiSpecError::InvalidForm { index: 0, source }),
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
            Self::Component(component) => Err(UiSpecError::UnresolvedComponent {
                index,
                name: component.name().to_string(),
            }),
            Self::Form(form) => form
                .build()
                .map(WidgetNode::from)
                .map_err(|source| UiSpecError::InvalidForm { index, source }),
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
    Component,
    Form,
    Section,
    Tabs,
    Text,
    Window,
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

    fn preferred_height(&self, width: u16) -> u16 {
        wrapped_ui_text_line_count(&self.text, width as usize) as u16
    }

    fn build_with_bounds(self, default_id: WidgetId, bounds: Rect) -> WidgetNode {
        StaticText::new(self.id.unwrap_or(default_id), bounds, self.text).into()
    }
}

/// A semantic section container in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSectionSpec {
    title: String,
    id: Option<WidgetId>,
    nodes: Vec<UiNodeSpec>,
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

    fn build_into_window(
        self,
        window: &mut Window,
        bounds: Rect,
        start_y: i32,
        default_id: WidgetId,
    ) -> Result<u16, UiSpecError> {
        self.validate()?;
        let base_id = self.id.unwrap_or(default_id);
        let width = bounds.size.width.saturating_sub(4).max(1);
        let title = UiTextSpec::new(self.title);
        let height = title.preferred_height(width);
        window.push_child(title.build_with_bounds(base_id, Rect::new(2, start_y, width, height)));
        let content_y = start_y + i32::from(height) + 1;
        let next_y =
            build_semantic_nodes_into_window(self.nodes, window, bounds, content_y, base_id)?;
        Ok(height_between(start_y, next_y))
    }
}

/// A semantic tabbed container in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTabsSpec {
    id: Option<WidgetId>,
    bounds: Option<Rect>,
    help_ctx: HelpContext,
    render_mode: TabRenderMode,
    pages: Vec<UiTabPageSpec>,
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

    fn preferred_height(&self, width: u16) -> u16 {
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

    fn build_with_bounds(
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
}

impl Default for UiTabsSpec {
    fn default() -> Self {
        Self::new()
    }
}

/// One semantic page in a [`UiTabsSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTabPageSpec {
    title: String,
    disabled: bool,
    shortcut: Option<char>,
    default_focus: Option<WidgetId>,
    nodes: Vec<UiNodeSpec>,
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
}

/// A semantic window node in a [`UiSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiWindowSpec {
    title: String,
    id: Option<WidgetId>,
    bounds: Option<Rect>,
    help_ctx: HelpContext,
    nodes: Vec<UiNodeSpec>,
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
}

/// Validation error for a component instance node before registry expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiComponentInstanceError {
    EmptyComponentName,
    EmptyPropertyName { index: usize },
    DuplicateProperty { name: String },
}

impl fmt::Display for UiComponentInstanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyComponentName => write!(f, "empty component name"),
            Self::EmptyPropertyName { index } => {
                write!(f, "empty component property assignment at index {index}")
            }
            Self::DuplicateProperty { name } => {
                write!(f, "duplicate component property assignment `{name}`")
            }
        }
    }
}

impl Error for UiComponentInstanceError {}

/// Validation/build error for a semantic declarative UI specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiSpecError {
    InvalidComponent {
        index: usize,
        source: UiComponentInstanceError,
    },
    InvalidForm {
        index: usize,
        source: FormSpecError,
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
    UnresolvedComponent {
        index: usize,
        name: String,
    },
}

impl fmt::Display for UiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidComponent { index, source } => {
                write!(f, "invalid component node at index {index}: {source}")
            }
            Self::InvalidForm { index, source } => {
                write!(f, "invalid form node at index {index}: {source}")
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
            Self::InvalidComponent { source, .. } => Some(source),
            Self::InvalidForm { source, .. } => Some(source),
            Self::InvalidSection { source, .. } => Some(source),
            Self::InvalidTabs { source, .. } => Some(source),
            Self::InvalidTabPage { source, .. } => Some(source),
            Self::InvalidWindow { source, .. } => Some(source),
            Self::UnresolvedComponent { .. } => None,
        }
    }
}

/// Borrowed inspection view for one named semantic UI component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiComponentSpecSchema<'a> {
    component: &'a UiComponentSpec,
}

impl<'a> UiComponentSpecSchema<'a> {
    #[must_use]
    fn from_spec(component: &'a UiComponentSpec) -> Self {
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
    fn from_spec(component: &'a UiComponentInstanceSpec) -> Self {
        Self { component }
    }

    #[must_use]
    pub fn name(&self) -> &'a str {
        self.component.name()
    }

    #[must_use]
    pub fn property_assignments(&self) -> &'a [UiPropertyAssignmentSpec] {
        self.component.property_assignments()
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
    fn from_spec(spec: &'a UiSpec) -> Self {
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
            UiNodeSpec::Component(_)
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
            UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_)
            | UiNodeSpec::Form(_) => None,
        }
    }

    #[must_use]
    pub fn section_schema(&self) -> Option<UiSectionSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Section(section) => Some(UiSectionSpecSchema::from_spec(section)),
            UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn tabs_schema(&self) -> Option<UiTabsSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Tabs(tabs) => Some(UiTabsSpecSchema::from_spec(tabs)),
            UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Text(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn text_schema(&self) -> Option<UiTextSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Text(text) => Some(UiTextSpecSchema::from_spec(text)),
            UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Window(_) => None,
        }
    }

    #[must_use]
    pub fn window_schema(&self) -> Option<UiWindowSpecSchema<'a>> {
        match self.node {
            UiNodeSpec::Component(_)
            | UiNodeSpec::Form(_)
            | UiNodeSpec::Section(_)
            | UiNodeSpec::Tabs(_)
            | UiNodeSpec::Text(_) => None,
            UiNodeSpec::Window(window) => Some(UiWindowSpecSchema::from_spec(window)),
        }
    }

    pub fn state_schema(self) -> std::vec::IntoIter<UiStateField<'a>> {
        let fields = match self.node {
            UiNodeSpec::Component(_) => Vec::new(),
            UiNodeSpec::Form(form) => form
                .state_schema()
                .map(move |field| UiStateField::new(self.index, self.kind(), form.title(), field))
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
            UiNodeSpec::Component(_) => Vec::new(),
            UiNodeSpec::Form(form) => form
                .action_schema()
                .map(move |action| {
                    UiActionBinding::new(self.index, self.kind(), form.title(), action)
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

/// Borrowed inspection view for one semantic section node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiSectionSpecSchema<'a> {
    section: &'a UiSectionSpec,
}

impl<'a> UiSectionSpecSchema<'a> {
    #[must_use]
    fn from_spec(section: &'a UiSectionSpec) -> Self {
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
    fn from_spec(tabs: &'a UiTabsSpec) -> Self {
        Self { tabs }
    }

    #[must_use]
    pub const fn id_hint(&self) -> Option<WidgetId> {
        self.tabs.id_hint()
    }

    #[must_use]
    pub const fn bounds_hint(&self) -> Option<Rect> {
        self.tabs.bounds_hint()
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
    fn from_spec(text: &'a UiTextSpec) -> Self {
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
    fn from_spec(window: &'a UiWindowSpec) -> Self {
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
    pub const fn bounds_hint(&self) -> Option<Rect> {
        self.window.bounds_hint()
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
    bounds: Option<Rect>,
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
    bounds_hint: Option<Rect>,
    help_context: HelpContext,
    label_width_hint: Option<u16>,
    input_width_hint: Option<u16>,
    fields: &'a [FormFieldSpec],
    actions: &'a [FormActionSpec],
}

impl<'a> FormSpecSchema<'a> {
    #[must_use]
    fn from_spec(spec: &'a FormSpec) -> Self {
        Self {
            title: &spec.title,
            state_name: spec.state_name.as_deref(),
            id_hint: spec.id,
            bounds_hint: spec.bounds,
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
    pub const fn bounds_hint(&self) -> Option<Rect> {
        self.bounds_hint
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
            bounds: None,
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
    pub const fn bounds_value(&self) -> Option<Rect> {
        self.bounds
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
        if let Some(bounds) = self.bounds {
            model = model.bounds(bounds);
        }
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

    fn preferred_body_height(&self) -> u16 {
        self.clone()
            .into_model()
            .map_or(1, |model| model.preferred_body_height())
    }

    fn build_into_window(
        self,
        window: &mut Window,
        bounds: Rect,
        start_y: i32,
    ) -> Result<u16, FormSpecError> {
        let content = self.into_model()?.build_body(bounds, start_y);
        for child in content.children {
            window.push_child(child);
        }
        Ok(content.used_height)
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

impl FromStr for FormSpec {
    type Err = FormSpecParseError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse_form_spec(source)
    }
}

impl FromStr for UiSpec {
    type Err = FormSpecParseError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse_ui_spec(source)
    }
}

impl FromStr for UiComponentSpec {
    type Err = FormSpecParseError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse_component_spec(source)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormSpecToken {
    kind: FormSpecTokenKind,
    line: usize,
    column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FormSpecTokenKind {
    Identifier(String),
    String(String),
    Integer(i64),
    Bool(bool),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
    Colon,
    Equal,
    Comma,
    Semicolon,
    DotDot,
    Eof,
}

impl FormSpecTokenKind {
    fn name(&self) -> &'static str {
        match self {
            Self::Identifier(_) => "identifier",
            Self::String(_) => "string",
            Self::Integer(_) => "integer",
            Self::Bool(_) => "boolean",
            Self::LBrace => "`{`",
            Self::RBrace => "`}`",
            Self::LBracket => "`[`",
            Self::RBracket => "`]`",
            Self::LParen => "`(`",
            Self::RParen => "`)`",
            Self::Colon => "`:`",
            Self::Equal => "`=`",
            Self::Comma => "`,`",
            Self::Semicolon => "`;`",
            Self::DotDot => "`..`",
            Self::Eof => "end of input",
        }
    }
}

struct FormSpecTextLexer {
    chars: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
}

impl FormSpecTextLexer {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            index: 0,
            line: 1,
            column: 1,
        }
    }

    fn lex(mut self) -> Result<Vec<FormSpecToken>, FormSpecParseError> {
        let mut tokens = Vec::new();
        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\r' | '\n' => {
                    self.advance();
                }
                '#' => self.skip_line_comment(),
                '/' if self.peek_next() == Some('/') => self.skip_line_comment(),
                '{' => tokens.push(self.symbol(FormSpecTokenKind::LBrace)),
                '}' => tokens.push(self.symbol(FormSpecTokenKind::RBrace)),
                '[' => tokens.push(self.symbol(FormSpecTokenKind::LBracket)),
                ']' => tokens.push(self.symbol(FormSpecTokenKind::RBracket)),
                '(' => tokens.push(self.symbol(FormSpecTokenKind::LParen)),
                ')' => tokens.push(self.symbol(FormSpecTokenKind::RParen)),
                ':' => tokens.push(self.symbol(FormSpecTokenKind::Colon)),
                '=' => tokens.push(self.symbol(FormSpecTokenKind::Equal)),
                ',' => tokens.push(self.symbol(FormSpecTokenKind::Comma)),
                ';' => tokens.push(self.symbol(FormSpecTokenKind::Semicolon)),
                '.' if self.peek_next() == Some('.') => {
                    let line = self.line;
                    let column = self.column;
                    self.advance();
                    self.advance();
                    tokens.push(FormSpecToken {
                        kind: FormSpecTokenKind::DotDot,
                        line,
                        column,
                    });
                }
                '"' => tokens.push(self.string()?),
                '-' if self.peek_next().is_some_and(|next| next.is_ascii_digit()) => {
                    tokens.push(self.integer()?);
                }
                ch if ch.is_ascii_digit() => tokens.push(self.integer()?),
                ch if is_form_spec_identifier_start(ch) => tokens.push(self.identifier()),
                _ => {
                    return Err(FormSpecParseError::new(
                        self.line,
                        self.column,
                        format!("unexpected character `{ch}`"),
                    ));
                }
            }
        }
        tokens.push(FormSpecToken {
            kind: FormSpecTokenKind::Eof,
            line: self.line,
            column: self.column,
        });
        Ok(tokens)
    }

    fn symbol(&mut self, kind: FormSpecTokenKind) -> FormSpecToken {
        let token = FormSpecToken {
            kind,
            line: self.line,
            column: self.column,
        };
        self.advance();
        token
    }

    fn string(&mut self) -> Result<FormSpecToken, FormSpecParseError> {
        let line = self.line;
        let column = self.column;
        self.advance();
        let mut value = String::new();
        while let Some(ch) = self.peek() {
            match ch {
                '"' => {
                    self.advance();
                    return Ok(FormSpecToken {
                        kind: FormSpecTokenKind::String(value),
                        line,
                        column,
                    });
                }
                '\\' => {
                    self.advance();
                    let Some(escaped) = self.peek() else {
                        return Err(FormSpecParseError::new(
                            self.line,
                            self.column,
                            "unterminated escape sequence",
                        ));
                    };
                    value.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        '\\' => '\\',
                        '"' => '"',
                        other => other,
                    });
                    self.advance();
                }
                _ => {
                    value.push(ch);
                    self.advance();
                }
            }
        }
        Err(FormSpecParseError::new(
            line,
            column,
            "unterminated string literal",
        ))
    }

    fn integer(&mut self) -> Result<FormSpecToken, FormSpecParseError> {
        let line = self.line;
        let column = self.column;
        let mut value = String::new();
        if self.peek() == Some('-') {
            value.push('-');
            self.advance();
        }
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                value.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        let parsed = value
            .parse::<i64>()
            .map_err(|err| FormSpecParseError::new(line, column, err.to_string()))?;
        Ok(FormSpecToken {
            kind: FormSpecTokenKind::Integer(parsed),
            line,
            column,
        })
    }

    fn identifier(&mut self) -> FormSpecToken {
        let line = self.line;
        let column = self.column;
        let mut value = String::new();
        while let Some(ch) = self.peek() {
            if is_form_spec_identifier_continue(ch) {
                value.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        let kind = match value.as_str() {
            "true" => FormSpecTokenKind::Bool(true),
            "false" => FormSpecTokenKind::Bool(false),
            _ => FormSpecTokenKind::Identifier(value),
        };
        FormSpecToken { kind, line, column }
    }

    fn skip_line_comment(&mut self) {
        while let Some(ch) = self.peek() {
            self.advance();
            if ch == '\n' {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.index += 1;
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }
}

struct FormSpecTextParser {
    tokens: Vec<FormSpecToken>,
    position: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormSpecOptionArgs {
    Colon,
    Paren,
}

impl FormSpecTextParser {
    fn new(source: &str) -> Result<Self, FormSpecParseError> {
        Ok(Self {
            tokens: FormSpecTextLexer::new(source).lex()?,
            position: 0,
        })
    }

    fn parse(mut self) -> Result<FormSpec, FormSpecParseError> {
        self.expect_keyword("form")?;
        let spec = self.parse_form_after_keyword()?;
        self.expect_symbol(FormSpecTokenKind::Eof)?;
        self.validate_form_spec(spec)
    }

    fn parse_ui(mut self) -> Result<UiSpec, FormSpecParseError> {
        self.expect_keyword("ui")?;
        let spec = self.parse_ui_body()?;
        self.expect_symbol(FormSpecTokenKind::Eof)?;
        self.validate_ui_spec(spec)
    }

    fn parse_component(mut self) -> Result<UiComponentSpec, FormSpecParseError> {
        self.expect_keyword("component")?;
        let component = self.parse_component_after_keyword()?;
        self.expect_symbol(FormSpecTokenKind::Eof)?;
        Ok(component)
    }

    fn parse_document(mut self) -> Result<UiDocumentSpec, FormSpecParseError> {
        let mut components = Vec::new();
        let mut ui = None;
        while !self.peek_is(&FormSpecTokenKind::Eof) {
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "component" => components.push(self.parse_component_after_keyword()?),
                "ui" => {
                    if ui.is_some() {
                        return self.error_at_previous("duplicate root `ui` block");
                    }
                    let spec = self.parse_ui_body()?;
                    ui = Some(self.validate_ui_spec(spec)?);
                }
                _ => {
                    return self.error_at_previous(format!(
                        "expected top-level `component` or `ui`, found `{keyword}`"
                    ));
                }
            }
        }
        let Some(ui) = ui else {
            return self.error("expected root `ui` block");
        };
        Ok(UiDocumentSpec::new(ui).components(components))
    }

    fn parse_component_after_keyword(&mut self) -> Result<UiComponentSpec, FormSpecParseError> {
        let name = self.expect_title()?;
        let component = self.parse_component_body(name)?;
        self.validate_component_spec(component)
    }

    fn parse_ui_body(&mut self) -> Result<UiSpec, FormSpecParseError> {
        let mut spec = UiSpec::new();
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected UI node or `}`");
            }
            let keyword = self.expect_identifier()?;
            spec = spec.node(self.parse_ui_node_after_keyword(&keyword)?);
        }
        Ok(spec)
    }

    fn parse_component_body(
        &mut self,
        name: String,
    ) -> Result<UiComponentSpec, FormSpecParseError> {
        let mut component = UiComponentSpec::new(name);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected component statement or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "property" => {
                    component = component.property(self.parse_property_after_keyword()?);
                }
                _ => {
                    component = component.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
            }
        }
        Ok(component)
    }

    fn validate_ui_spec(&self, spec: UiSpec) -> Result<UiSpec, FormSpecParseError> {
        spec.validate().map_err(|err| {
            let token = self.peek();
            FormSpecParseError::new(
                token.line,
                token.column,
                format!("invalid UI specification: {err}"),
            )
        })?;
        Ok(spec)
    }

    fn validate_component_spec(
        &self,
        component: UiComponentSpec,
    ) -> Result<UiComponentSpec, FormSpecParseError> {
        let mut names = BTreeSet::new();
        for (index, property) in component.property_specs().iter().enumerate() {
            if property.name().is_empty() {
                return self.error(format!("empty component property name at index {index}"));
            }
            if !names.insert(property.name().to_string()) {
                return self.error(format!(
                    "duplicate component property `{}`",
                    property.name()
                ));
            }
            self.validate_property_default(property)?;
        }
        component.validate().map_err(|err| {
            let token = self.peek();
            FormSpecParseError::new(
                token.line,
                token.column,
                format!("invalid component specification: {err}"),
            )
        })?;
        Ok(component)
    }

    fn parse_ui_node_after_keyword(
        &mut self,
        keyword: &str,
    ) -> Result<UiNodeSpec, FormSpecParseError> {
        match keyword {
            "component" => Ok(UiNodeSpec::component(
                self.parse_component_instance_after_keyword()?,
            )),
            "form" => Ok(UiNodeSpec::form(self.parse_form_after_keyword()?)),
            "section" => Ok(UiNodeSpec::section(self.parse_section_after_keyword()?)),
            "tabs" => Ok(UiNodeSpec::tabs(self.parse_tabs_after_keyword()?)),
            "text" => Ok(UiNodeSpec::text(self.parse_text_after_keyword()?)),
            "window" => Ok(UiNodeSpec::window(self.parse_window_after_keyword()?)),
            _ => self.error_at_previous(format!("unknown UI node `{keyword}`")),
        }
    }

    fn parse_text_after_keyword(&mut self) -> Result<UiTextSpec, FormSpecParseError> {
        let text = self.expect_string()?;
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(UiTextSpec::new(text))
    }

    fn parse_property_after_keyword(&mut self) -> Result<UiPropertySpec, FormSpecParseError> {
        let state_type = self.expect_property_type()?;
        let name = self.expect_identifier()?;
        let mut property = UiPropertySpec::new(name, state_type);
        if self.consume_symbol(&FormSpecTokenKind::Equal) {
            let value = match state_type {
                FormStateType::String => self.expect_string()?,
                FormStateType::I64 => self.expect_integer()?.to_string(),
                FormStateType::Bool => self.expect_bool()?.to_string(),
                FormStateType::Usize => self.expect_usize()?.to_string(),
            };
            property = property.default(value);
        }
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(property)
    }

    fn parse_component_instance_after_keyword(
        &mut self,
    ) -> Result<UiComponentInstanceSpec, FormSpecParseError> {
        let name = self.expect_title()?;
        let mut component = UiComponentInstanceSpec::new(name);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected component property assignment or `}`");
            }
            let name = self.expect_identifier()?;
            self.expect_symbol(FormSpecTokenKind::Colon)?;
            let value = self.expect_property_value()?;
            self.expect_symbol(FormSpecTokenKind::Semicolon)?;
            component = component.property(UiPropertyAssignmentSpec::new(name, value));
        }
        Ok(component)
    }

    fn validate_property_default(
        &self,
        property: &UiPropertySpec,
    ) -> Result<(), FormSpecParseError> {
        let Some(value) = property.default_value() else {
            return Ok(());
        };
        match property.state_type() {
            FormStateType::String => Ok(()),
            FormStateType::I64 => value.parse::<i64>().map(|_| ()).map_err(|err| {
                self.previous_error(format!(
                    "invalid default for i64 property `{}`: {err}",
                    property.name()
                ))
            }),
            FormStateType::Bool => value.parse::<bool>().map(|_| ()).map_err(|err| {
                self.previous_error(format!(
                    "invalid default for bool property `{}`: {err}",
                    property.name()
                ))
            }),
            FormStateType::Usize => value.parse::<usize>().map(|_| ()).map_err(|err| {
                self.previous_error(format!(
                    "invalid default for usize property `{}`: {err}",
                    property.name()
                ))
            }),
        }
    }

    fn parse_section_after_keyword(&mut self) -> Result<UiSectionSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut spec = UiSectionSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected section statement or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                "component" | "form" | "section" | "tabs" | "text" | "window" => {
                    spec = spec.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown section statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_tabs_after_keyword(&mut self) -> Result<UiTabsSpec, FormSpecParseError> {
        let mut spec = UiTabsSpec::new();
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected tabs statement or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                "help_ctx" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let help_ctx = self.expect_u32()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.help_ctx(help_ctx);
                }
                "render_mode" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let render_mode = self.expect_tab_render_mode()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.render_mode(render_mode);
                }
                "page" => {
                    spec = spec.page(self.parse_tab_page_after_keyword()?);
                }
                _ => return self.error(format!("unknown tabs statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_tab_page_after_keyword(&mut self) -> Result<UiTabPageSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut page = UiTabPageSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected tab page statement or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "disabled" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let disabled = self.expect_bool()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    page = page.disabled(disabled);
                }
                "shortcut" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let shortcut = self.expect_single_char()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    page = page.shortcut(shortcut);
                }
                "default_focus" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    page = page.default_focus(WidgetId::new(id));
                }
                "component" | "form" | "section" | "tabs" | "text" | "window" => {
                    page = page.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown tab page statement `{keyword}`")),
            }
        }
        Ok(page)
    }

    fn parse_window_after_keyword(&mut self) -> Result<UiWindowSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut spec = UiWindowSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected window statement or `}`");
            }
            let keyword = self.expect_identifier()?;
            match keyword.as_str() {
                "id" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let id = self.expect_u64()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.id(WidgetId::new(id));
                }
                "help_ctx" => {
                    self.expect_symbol(FormSpecTokenKind::Colon)?;
                    let help_ctx = self.expect_u32()?;
                    self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                    spec = spec.help_ctx(help_ctx);
                }
                "component" | "form" | "section" | "tabs" | "text" | "window" => {
                    spec = spec.node(self.parse_ui_node_after_keyword(&keyword)?);
                }
                _ => return self.error(format!("unknown window statement `{keyword}`")),
            }
        }
        Ok(spec)
    }

    fn parse_form_after_keyword(&mut self) -> Result<FormSpec, FormSpecParseError> {
        let title = self.expect_title()?;
        let mut spec = FormSpec::new(title);
        self.expect_symbol(FormSpecTokenKind::LBrace)?;
        while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
            if self.peek_is(&FormSpecTokenKind::Eof) {
                return self.error("expected form statement or `}`");
            }
            spec = self.parse_statement(spec)?;
        }
        Ok(spec)
    }

    fn validate_form_spec(&self, spec: FormSpec) -> Result<FormSpec, FormSpecParseError> {
        spec.validate().map_err(|err| {
            let token = self.peek();
            FormSpecParseError::new(
                token.line,
                token.column,
                format!("invalid form specification: {err}"),
            )
        })?;
        Ok(spec)
    }

    fn parse_statement(&mut self, spec: FormSpec) -> Result<FormSpec, FormSpecParseError> {
        let keyword = self.expect_identifier()?;
        match keyword.as_str() {
            "id" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let id = self.expect_u64()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.id(WidgetId::new(id)))
            }
            "help_ctx" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let help_ctx = self.expect_u32()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.help_ctx(help_ctx))
            }
            "state" => {
                self.consume_symbol(&FormSpecTokenKind::Colon);
                let state_name = self.expect_identifier()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.state(state_name))
            }
            "label_width" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let width = self.expect_u16()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.label_width(width))
            }
            "input_width" => {
                self.expect_symbol(FormSpecTokenKind::Colon)?;
                let width = self.expect_u16()?;
                self.expect_symbol(FormSpecTokenKind::Semicolon)?;
                Ok(spec.input_width(width))
            }
            "text" | "integer" | "checkbox" | "choice" | "select" => {
                Ok(spec.field(self.parse_field(&keyword)?))
            }
            "fields" => {
                self.expect_symbol(FormSpecTokenKind::LBrace)?;
                let mut fields = Vec::new();
                while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
                    if self.peek_is(&FormSpecTokenKind::Eof) {
                        return self.error("expected field row or `}`");
                    }
                    let field_kind = self.expect_identifier()?;
                    if !is_form_spec_field_kind(&field_kind) {
                        return self.error_at_previous(format!(
                            "expected field kind, found `{field_kind}`"
                        ));
                    }
                    fields.push(self.parse_field(&field_kind)?);
                }
                Ok(spec.fields(fields))
            }
            "action" | "default" | "cancel" | "button" => {
                Ok(spec.action(self.parse_action(&keyword)?))
            }
            "actions" => {
                self.expect_symbol(FormSpecTokenKind::LBrace)?;
                let mut actions = Vec::new();
                while !self.consume_symbol(&FormSpecTokenKind::RBrace) {
                    if self.peek_is(&FormSpecTokenKind::Eof) {
                        return self.error("expected action row or `}`");
                    }
                    let action_kind = self.expect_identifier()?;
                    if !is_form_spec_action_kind(&action_kind) {
                        return self.error_at_previous(format!(
                            "expected action kind, found `{action_kind}`"
                        ));
                    }
                    actions.push(self.parse_action(&action_kind)?);
                }
                Ok(spec.actions(actions))
            }
            _ => self.error(format!("unknown form statement `{keyword}`")),
        }
    }

    fn parse_field(&mut self, kind: &str) -> Result<FormFieldSpec, FormSpecParseError> {
        let key = self.expect_identifier()?;
        self.expect_symbol(FormSpecTokenKind::Colon)?;
        let label = self.expect_string()?;
        let mut control = match kind {
            "text" => {
                let value = if self.consume_symbol(&FormSpecTokenKind::Equal) {
                    self.expect_string()?
                } else {
                    String::new()
                };
                FormControlSpec::text(value)
            }
            "integer" => {
                let value = if self.consume_symbol(&FormSpecTokenKind::Equal) {
                    self.expect_integer()?
                } else {
                    0
                };
                FormControlSpec::integer(value)
            }
            "checkbox" => {
                let checked = if self.consume_symbol(&FormSpecTokenKind::Equal) {
                    self.expect_bool()?
                } else {
                    false
                };
                FormControlSpec::checkbox(checked)
            }
            "choice" => {
                self.expect_symbol(FormSpecTokenKind::Equal)?;
                FormControlSpec::choice(self.expect_string_list()?)
            }
            "select" => {
                self.expect_symbol(FormSpecTokenKind::Equal)?;
                FormControlSpec::select(self.expect_string_list()?)
            }
            _ => unreachable!("caller restricts field kind"),
        };
        while self.consume_symbol(&FormSpecTokenKind::Comma) {
            if self.peek_is(&FormSpecTokenKind::Semicolon) {
                break;
            }
            control = self.parse_field_option(kind, control)?;
        }
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(FormFieldSpec::new(key, label, control))
    }

    fn parse_field_option(
        &mut self,
        kind: &str,
        control: FormControlSpec,
    ) -> Result<FormControlSpec, FormSpecParseError> {
        let option = self.expect_identifier()?;
        match option.as_str() {
            "required" if kind == "text" => Ok(control.required()),
            "password" if kind == "text" => Ok(control.password(true)),
            "max_len" if kind == "text" => {
                let args = self.expect_option_args()?;
                let max_len = self.expect_usize()?;
                self.finish_option_args(args)?;
                Ok(control.max_len(max_len))
            }
            "range" if kind == "integer" => {
                let args = self.expect_option_args()?;
                let min = self.expect_integer()?;
                match args {
                    FormSpecOptionArgs::Colon => self.expect_symbol(FormSpecTokenKind::DotDot)?,
                    FormSpecOptionArgs::Paren => self.expect_symbol(FormSpecTokenKind::Comma)?,
                }
                let max = self.expect_integer()?;
                self.finish_option_args(args)?;
                Ok(control.range(min, max))
            }
            "selected" if kind == "choice" || kind == "select" => {
                let args = self.expect_option_args()?;
                let selected = self.expect_usize()?;
                self.finish_option_args(args)?;
                Ok(control.selected(selected))
            }
            "height" if kind == "choice" => {
                let args = self.expect_option_args()?;
                let height = self.expect_u16()?;
                self.finish_option_args(args)?;
                Ok(control.height(height))
            }
            "width" => {
                let args = self.expect_option_args()?;
                let width = self.expect_u16()?;
                self.finish_option_args(args)?;
                Ok(control.width(width))
            }
            _ => self.error(format!("unknown `{kind}` option `{option}`")),
        }
    }

    fn parse_action(&mut self, kind: &str) -> Result<FormActionSpec, FormSpecParseError> {
        let key = if kind == "button" && self.peek_is(&FormSpecTokenKind::Colon) {
            None
        } else {
            Some(self.expect_identifier()?)
        };
        self.expect_symbol(FormSpecTokenKind::Colon)?;
        let label = self.expect_string()?;
        let mut action = match key {
            Some(key) => FormActionSpec::action(key, label),
            None => FormActionSpec::new(label),
        };
        action = match kind {
            "default" => action.default(),
            "cancel" => action.cancel(),
            "action" | "button" => action,
            _ => unreachable!("caller restricts action kind"),
        };
        while self.consume_symbol(&FormSpecTokenKind::Comma) {
            if self.peek_is(&FormSpecTokenKind::Semicolon) {
                break;
            }
            let option = self.expect_identifier()?;
            match option.as_str() {
                "width" => {
                    let args = self.expect_option_args()?;
                    action = action.width(self.expect_u16()?);
                    self.finish_option_args(args)?;
                }
                _ => return self.error(format!("unknown action option `{option}`")),
            }
        }
        self.expect_symbol(FormSpecTokenKind::Semicolon)?;
        Ok(action)
    }

    fn expect_title(&mut self) -> Result<String, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::String(value) | FormSpecTokenKind::Identifier(value) => Ok(value),
            found => self.error_at_previous(format!("expected form title, found {}", found.name())),
        }
    }

    fn expect_identifier(&mut self) -> Result<String, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::Identifier(value) => Ok(value),
            found => self.error_at_previous(format!("expected identifier, found {}", found.name())),
        }
    }

    fn expect_keyword(&mut self, expected: &str) -> Result<(), FormSpecParseError> {
        let found = self.expect_identifier()?;
        if found == expected {
            Ok(())
        } else {
            self.error_at_previous(format!("expected `{expected}`, found `{found}`"))
        }
    }

    fn expect_string(&mut self) -> Result<String, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::String(value) => Ok(value),
            found => self.error_at_previous(format!("expected string, found {}", found.name())),
        }
    }

    fn expect_single_char(&mut self) -> Result<char, FormSpecParseError> {
        let value = self.expect_title()?;
        let mut chars = value.chars();
        let Some(ch) = chars.next() else {
            return self.error_at_previous("expected single character, found empty value");
        };
        if chars.next().is_some() {
            return self.error_at_previous(format!("expected single character, found `{value}`"));
        }
        Ok(ch)
    }

    fn expect_tab_render_mode(&mut self) -> Result<TabRenderMode, FormSpecParseError> {
        let value = self.expect_identifier()?;
        match value.as_str() {
            "wide" => Ok(TabRenderMode::Wide),
            "compact" => Ok(TabRenderMode::Compact),
            _ => self.error_at_previous(format!(
                "expected tab render mode `wide` or `compact`, found `{value}`"
            )),
        }
    }

    fn expect_property_type(&mut self) -> Result<FormStateType, FormSpecParseError> {
        let value = self.expect_identifier()?;
        match value.as_str() {
            "string" => Ok(FormStateType::String),
            "i64" | "int" | "integer" => Ok(FormStateType::I64),
            "bool" | "boolean" => Ok(FormStateType::Bool),
            "usize" | "index" => Ok(FormStateType::Usize),
            _ => self.error_at_previous(format!(
                "expected property type `string`, `i64`, `bool`, or `usize`, found `{value}`"
            )),
        }
    }

    fn expect_property_value(&mut self) -> Result<UiPropertyValueSpec, FormSpecParseError> {
        let token = self.advance();
        match token.kind {
            FormSpecTokenKind::String(value) => Ok(UiPropertyValueSpec::string(value)),
            FormSpecTokenKind::Integer(value) => Ok(UiPropertyValueSpec::i64(value)),
            FormSpecTokenKind::Bool(value) => Ok(UiPropertyValueSpec::bool(value)),
            other => Err(FormSpecParseError::new(
                token.line,
                token.column,
                format!(
                    "expected component property value string, integer, or boolean, found {}",
                    other.name()
                ),
            )),
        }
    }

    fn expect_string_list(&mut self) -> Result<Vec<String>, FormSpecParseError> {
        self.expect_symbol(FormSpecTokenKind::LBracket)?;
        let mut items = Vec::new();
        if !self.peek_is(&FormSpecTokenKind::RBracket) {
            loop {
                items.push(self.expect_string()?);
                if !self.consume_symbol(&FormSpecTokenKind::Comma) {
                    break;
                }
                if self.peek_is(&FormSpecTokenKind::RBracket) {
                    break;
                }
            }
        }
        self.expect_symbol(FormSpecTokenKind::RBracket)?;
        Ok(items)
    }

    fn expect_bool(&mut self) -> Result<bool, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::Bool(value) => Ok(value),
            found => self.error_at_previous(format!("expected boolean, found {}", found.name())),
        }
    }

    fn expect_integer(&mut self) -> Result<i64, FormSpecParseError> {
        match self.advance().kind {
            FormSpecTokenKind::Integer(value) => Ok(value),
            found => self.error_at_previous(format!("expected integer, found {}", found.name())),
        }
    }

    fn expect_usize(&mut self) -> Result<usize, FormSpecParseError> {
        let value = self.expect_integer()?;
        usize::try_from(value).map_err(|_| self.previous_error("expected non-negative integer"))
    }

    fn expect_u16(&mut self) -> Result<u16, FormSpecParseError> {
        let value = self.expect_integer()?;
        u16::try_from(value).map_err(|_| self.previous_error("expected integer from 0 to 65535"))
    }

    fn expect_u32(&mut self) -> Result<u32, FormSpecParseError> {
        let value = self.expect_integer()?;
        u32::try_from(value)
            .map_err(|_| self.previous_error("expected integer from 0 to 4294967295"))
    }

    fn expect_u64(&mut self) -> Result<u64, FormSpecParseError> {
        let value = self.expect_integer()?;
        u64::try_from(value).map_err(|_| self.previous_error("expected non-negative integer"))
    }

    fn expect_symbol(&mut self, expected: FormSpecTokenKind) -> Result<(), FormSpecParseError> {
        if self.peek_is(&expected) {
            self.advance();
            Ok(())
        } else {
            let token = self.peek();
            Err(FormSpecParseError::new(
                token.line,
                token.column,
                format!("expected {}, found {}", expected.name(), token.kind.name()),
            ))
        }
    }

    fn expect_option_args(&mut self) -> Result<FormSpecOptionArgs, FormSpecParseError> {
        if self.consume_symbol(&FormSpecTokenKind::Colon) {
            Ok(FormSpecOptionArgs::Colon)
        } else {
            self.expect_symbol(FormSpecTokenKind::LParen)?;
            Ok(FormSpecOptionArgs::Paren)
        }
    }

    fn finish_option_args(&mut self, args: FormSpecOptionArgs) -> Result<(), FormSpecParseError> {
        match args {
            FormSpecOptionArgs::Colon => Ok(()),
            FormSpecOptionArgs::Paren => self.expect_symbol(FormSpecTokenKind::RParen),
        }
    }

    fn consume_symbol(&mut self, expected: &FormSpecTokenKind) -> bool {
        if self.peek_is(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn peek_is(&self, expected: &FormSpecTokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(expected)
    }

    fn peek(&self) -> &FormSpecToken {
        &self.tokens[self.position]
    }

    fn advance(&mut self) -> FormSpecToken {
        let token = self.tokens[self.position].clone();
        if !matches!(token.kind, FormSpecTokenKind::Eof) {
            self.position += 1;
        }
        token
    }

    fn previous(&self) -> &FormSpecToken {
        &self.tokens[self.position.saturating_sub(1)]
    }

    fn previous_error(&self, message: impl Into<String>) -> FormSpecParseError {
        let token = self.previous();
        FormSpecParseError::new(token.line, token.column, message)
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T, FormSpecParseError> {
        let token = self.peek();
        Err(FormSpecParseError::new(token.line, token.column, message))
    }

    fn error_at_previous<T>(&self, message: impl Into<String>) -> Result<T, FormSpecParseError> {
        Err(self.previous_error(message))
    }
}

fn is_form_spec_identifier_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_form_spec_identifier_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn is_form_spec_field_kind(value: &str) -> bool {
    matches!(value, "text" | "integer" | "checkbox" | "choice" | "select")
}

fn is_form_spec_action_kind(value: &str) -> bool {
    matches!(value, "action" | "default" | "cancel" | "button")
}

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
mod tests {
    use super::*;
    use crate::core::CM_HELP;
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
    fn reusable_field_descriptors_build_form_fields() {
        let name = field("name", "~N~ame", input().text("Ada"));
        let logs = field("logs", "~L~ogs", checkbox(true));
        let form = dialog("User")
            .id(WidgetId::new(620))
            .form()
            .form_fields([name, logs])
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(
            form.field("name").map(FormField::kind),
            Some(FormFieldKind::Text)
        );
        assert_eq!(
            form.field("logs").map(FormField::kind),
            Some(FormFieldKind::Bool)
        );
        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_bool("logs"), Some(true));
    }

    #[test]
    fn reusable_field_descriptors_bind_each_control_kind() {
        let mut state = FormState::new();
        state.set("name", "Ada");
        state.set_bool("logs", true);
        state.set_usize("theme", 1);
        state.set_usize("mode", 2);
        let form = dialog("Settings")
            .id(WidgetId::new(630))
            .form()
            .form_fields([
                field("name", "~N~ame", input()).bind(&state),
                field("logs", "~L~ogs", checkbox(false)).bind(&state),
                field("theme", "~T~heme", choice(["Light", "Dark"])).bind(&state),
                field("mode", "~M~ode", select(["Auto", "Manual", "System"])).bind(&state),
            ])
            .build();
        let mut root = Root::new(Rect::new(0, 0, 70, 22));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
    }

    #[test]
    fn form_model_builds_through_semantic_form_builder() {
        let model = form("Settings")
            .id(WidgetId::new(640))
            .input_width(18)
            .fields([
                field("name", "~N~ame", input().text("Ada")),
                field("logs", "~L~ogs", checkbox(true)),
            ])
            .actions([
                button("~A~pply").default().action("apply"),
                button("~C~ancel").cancel().action("cancel"),
            ]);
        assert_eq!(model.title(), "Settings");
        assert_eq!(model.field_descriptors().len(), 2);
        assert_eq!(model.field_descriptors()[0].key(), "name");

        let form = model.build();
        let mut root = Root::new(Rect::new(0, 0, 70, 20));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(
            form.field("name").map(FormField::kind),
            Some(FormFieldKind::Text)
        );
        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(
            form.action("apply").map(FormAction::role),
            Some(ButtonRole::Default)
        );
        assert_eq!(
            form.action("cancel").map(FormAction::command),
            Some(CM_CANCEL)
        );
    }

    #[test]
    fn form_model_bind_preloads_all_field_descriptors() {
        let mut state = FormState::new();
        state.set("name", "Ada");
        state.set_bool("logs", true);
        state.set_usize("theme", 1);
        let form = form("Settings")
            .id(WidgetId::new(645))
            .fields([
                field("name", "~N~ame", input()),
                field("logs", "~L~ogs", checkbox(false)),
                field("theme", "~T~heme", select(["Light", "Dark"])),
            ])
            .bind(&state)
            .build();
        let mut root = Root::new(Rect::new(0, 0, 70, 20));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    }

    #[test]
    fn form_spec_builds_validated_form_model() {
        let spec = form_spec("Settings")
            .id(WidgetId::new(646))
            .input_width(18)
            .fields([
                FormFieldSpec::new(
                    "name",
                    "~N~ame",
                    FormControlSpec::text("Ada").required().max_len(40),
                ),
                FormFieldSpec::checkbox("logs", "~L~ogs", true),
                FormFieldSpec::new(
                    "age",
                    "~A~ge",
                    FormControlSpec::integer(37).range(0, 120).width(6),
                ),
                FormFieldSpec::new(
                    "theme",
                    "~T~heme",
                    FormControlSpec::select(["Light", "Dark"]).selected(1),
                ),
            ])
            .actions([
                FormActionSpec::action("apply", "~A~pply").default(),
                FormActionSpec::action("cancel", "~C~ancel").cancel(),
            ]);

        assert!(spec.validate().is_ok());
        assert_eq!(spec.title(), "Settings");
        assert_eq!(spec.field_specs()[0].kind(), FormFieldKind::Text);
        assert_eq!(spec.field_specs()[2].state_type(), FormStateType::I64);

        let form = spec.build().expect("valid spec builds");
        let mut root = Root::new(Rect::new(0, 0, 70, 24));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(
            form.action("apply").map(FormAction::role),
            Some(ButtonRole::Default)
        );
        assert_eq!(
            form.action("cancel").map(FormAction::command),
            Some(CM_CANCEL)
        );
    }

    #[test]
    fn ui_spec_builds_semantic_form_nodes_into_widgets() {
        let spec = form_spec("Settings")
            .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
            .action(FormActionSpec::action("save", "~S~ave").default());
        let ui = ui().form(spec.clone());

        assert_eq!(ui.len(), 1);
        assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Form);
        assert_eq!(ui.node_specs()[0].form_spec(), Some(&spec));
        assert!(ui.validate().is_ok());

        let widgets = ui.clone().build().expect("ui spec builds");
        assert_eq!(widgets.len(), 1);
        assert!(matches!(widgets[0], WidgetNode::Dialog(_)));

        let mut root = Root::new(Rect::new(0, 0, 70, 20));
        ui.build_into_root(&mut root)
            .expect("ui spec builds into root");
    }

    #[test]
    fn ui_spec_reports_invalid_child_specs_with_node_index() {
        let bad_form = form_spec("Bad").fields([
            FormFieldSpec::text("name", "~N~ame", "Ada"),
            FormFieldSpec::text("name", "~O~ther", "Grace"),
        ]);
        let ui = ui().form(form_spec("Ok")).form(bad_form);

        assert_eq!(
            ui.validate(),
            Err(UiSpecError::InvalidForm {
                index: 1,
                source: FormSpecError::DuplicateFieldKey {
                    key: "name".to_string()
                }
            })
        );
        assert!(
            ui.build()
                .unwrap_err()
                .to_string()
                .contains("invalid form node at index 1")
        );
    }

    #[test]
    fn ui_spec_builds_window_nodes_with_semantic_children() {
        let form = form_spec("Profile")
            .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
            .action(FormActionSpec::action("save", "~S~ave").default());
        let window = UiWindowSpec::new("Workspace")
            .id(WidgetId::new(654))
            .bounds(Rect::new(1, 1, 64, 20))
            .form(form.clone());
        let ui = ui().window(window.clone());

        assert_eq!(ui.len(), 1);
        assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Window);
        assert_eq!(ui.node_specs()[0].window_spec(), Some(&window));
        assert!(ui.validate().is_ok());

        let widgets = ui.build().expect("window UI spec builds");
        assert_eq!(widgets.len(), 1);
        match &widgets[0] {
            WidgetNode::Window(window) => {
                assert_eq!(window.title(), "Workspace");
                assert_eq!(window.bounds(), Rect::new(1, 1, 64, 20));
            }
            other => panic!("expected window node, got {other:?}"),
        }
    }

    #[test]
    fn ui_window_form_children_render_as_flattened_content() {
        let ui = ui().window(
            UiWindowSpec::new("Workspace")
                .bounds(Rect::new(0, 0, 70, 20))
                .form(
                    form_spec("ProfileTitle")
                        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                        .action(FormActionSpec::action("save", "~S~ave").default()),
                ),
        );
        let mut root = Root::new(Rect::new(0, 0, 80, 25));

        ui.build_into_root(&mut root)
            .expect("window UI spec builds into root");
        let text = rendered_text(&root);

        assert!(text.contains("Workspace"));
        assert!(text.contains("Name"));
        assert!(text.contains("Ada"));
        assert!(text.contains("Save"));
        assert!(!text.contains("ProfileTitle"));
    }

    #[test]
    fn ui_window_multiple_form_children_stack_without_overlapping() {
        let ui = ui().window(
            UiWindowSpec::new("Workspace")
                .bounds(Rect::new(0, 0, 70, 24))
                .form(form_spec("Profile").field(FormFieldSpec::text("name", "~N~ame", "Ada")))
                .form(form_spec("Address").field(FormFieldSpec::text("city", "~C~ity", "Berlin"))),
        );
        let mut root = Root::new(Rect::new(0, 0, 80, 28));

        ui.build_into_root(&mut root)
            .expect("window UI spec builds into root");
        let text = rendered_text(&root);

        assert!(text.contains("Name"));
        assert!(text.contains("Ada"));
        assert!(text.contains("City"));
        assert!(text.contains("Berlin"));
        assert!(!text.contains("Profile"));
        assert!(!text.contains("Address"));
    }

    #[test]
    fn ui_text_nodes_render_as_semantic_window_content() {
        let ui = ui().window(
            UiWindowSpec::new("Workspace")
                .bounds(Rect::new(0, 0, 70, 20))
                .text(UiTextSpec::new("Edit the profile fields below."))
                .form(form_spec("Profile").field(FormFieldSpec::text("name", "~N~ame", "Ada"))),
        );
        let mut root = Root::new(Rect::new(0, 0, 80, 25));

        ui.build_into_root(&mut root)
            .expect("text-bearing window UI spec builds into root");
        let text = rendered_text(&root);

        assert!(text.contains("Workspace"));
        assert!(text.contains("Edit the profile fields below."));
        assert!(text.contains("Name"));
        assert!(text.contains("Ada"));
    }

    #[test]
    fn ui_sections_render_as_semantic_window_content() {
        let ui = ui().window(
            UiWindowSpec::new("Workspace")
                .bounds(Rect::new(0, 0, 70, 22))
                .section(
                    UiSectionSpec::new("Profile")
                        .text(UiTextSpec::new("Edit the profile fields below."))
                        .form(
                            form_spec("Details")
                                .field(FormFieldSpec::text("name", "~N~ame", "Ada")),
                        ),
                ),
        );
        let mut root = Root::new(Rect::new(0, 0, 80, 25));

        ui.build_into_root(&mut root)
            .expect("section-bearing window UI spec builds into root");
        let text = rendered_text(&root);

        assert!(text.contains("Workspace"));
        assert!(text.contains("Profile"));
        assert!(text.contains("Edit the profile fields below."));
        assert!(text.contains("Name"));
        assert!(text.contains("Ada"));
    }

    #[test]
    fn ui_tabs_render_existing_controls_as_semantic_pages() {
        let ui = ui().window(
            UiWindowSpec::new("Workspace")
                .bounds(Rect::new(0, 0, 76, 24))
                .tabs(
                    UiTabsSpec::new()
                        .render_mode(TabRenderMode::Compact)
                        .page(
                            UiTabPageSpec::new("~G~eneral")
                                .text(UiTextSpec::new("Edit profile data"))
                                .form(
                                    form_spec("Profile")
                                        .field(FormFieldSpec::text("name", "~N~ame", "Ada")),
                                ),
                        )
                        .page(
                            UiTabPageSpec::new("~O~ptions").form(
                                form_spec("Options")
                                    .field(FormFieldSpec::checkbox("logs", "~L~ogs", true)),
                            ),
                        ),
                ),
        );
        let mut root = Root::new(Rect::new(0, 0, 80, 28));

        ui.build_into_root(&mut root)
            .expect("tab-bearing window UI spec builds into root");
        let text = rendered_text(&root);

        assert!(text.contains("Workspace"));
        assert!(text.contains("General"));
        assert!(text.contains("Options"));
        assert!(text.contains("Edit profile data"));
        assert!(text.contains("Name"));
        assert!(text.contains("Ada"));
    }

    #[test]
    fn ui_spec_reports_invalid_window_child_specs_with_nested_index() {
        let bad_form = form_spec("Bad").fields([
            FormFieldSpec::text("name", "~N~ame", "Ada"),
            FormFieldSpec::text("name", "~O~ther", "Grace"),
        ]);
        let ui = ui().window(
            UiWindowSpec::new("Workspace")
                .form(form_spec("Ok"))
                .form(bad_form),
        );

        assert_eq!(
            ui.validate(),
            Err(UiSpecError::InvalidWindow {
                index: 0,
                source: Box::new(UiSpecError::InvalidForm {
                    index: 1,
                    source: FormSpecError::DuplicateFieldKey {
                        key: "name".to_string()
                    }
                })
            })
        );
        assert!(
            ui.build()
                .unwrap_err()
                .to_string()
                .contains("invalid window node at index 0: invalid form node at index 1")
        );
    }

    #[test]
    fn ui_spec_binds_form_nodes_from_shared_state() {
        let spec = form_spec("Settings")
            .fields([
                FormFieldSpec::new(
                    "name",
                    "~N~ame",
                    FormControlSpec::text("Ada").required().max_len(5),
                ),
                FormFieldSpec::integer("age", "~A~ge", 37),
            ])
            .action(FormActionSpec::action("save", "~S~ave").default());
        let valid = FormState::from_pairs([("name", "Grace"), ("age", "48")]);
        let bound = ui()
            .form(spec.clone())
            .bind_checked(&valid)
            .expect("valid state binds");
        let initial = bound.node_specs()[0]
            .form_spec()
            .expect("node is a form")
            .initial_state();
        assert_eq!(
            initial.require_string("name").expect("name exists"),
            "Grace"
        );
        assert_eq!(initial.require_i64("age").expect("age parses"), 48);
        assert!(bound.validate_state(&valid).is_ok());

        let invalid = FormState::from_pairs([("name", "Longer"), ("age", "old")]);
        assert!(
            ui().form(spec.clone())
                .bind_checked(&invalid)
                .unwrap_err()
                .message()
                .contains("exceeds maximum 5")
        );

        let tolerant = ui().form(spec).bind(&invalid);
        let initial = tolerant.node_specs()[0]
            .form_spec()
            .expect("node is a form")
            .initial_state();
        assert_eq!(
            initial.require_string("name").expect("name exists"),
            "Longer"
        );
        assert_eq!(initial.require_i64("age").expect("age parses"), 37);
    }

    #[test]
    fn ui_spec_window_nodes_bind_state_through_semantic_children() {
        let spec = form_spec("Settings")
            .field(FormFieldSpec::new(
                "name",
                "~N~ame",
                FormControlSpec::text("Ada").required().max_len(5),
            ))
            .action(FormActionSpec::action("save", "~S~ave").default());
        let valid = FormState::from_pairs([("name", "Grace")]);
        let bound = ui()
            .window(UiWindowSpec::new("Workspace").form(spec.clone()))
            .bind_checked(&valid)
            .expect("valid nested state binds");
        let form = bound.node_specs()[0]
            .window_spec()
            .expect("node is a window")
            .node_specs()[0]
            .form_spec()
            .expect("child node is a form");

        assert_eq!(
            form.initial_state()
                .require_string("name")
                .expect("name exists"),
            "Grace"
        );

        let invalid = FormState::from_pairs([("name", "Longer")]);
        assert!(
            ui().window(UiWindowSpec::new("Workspace").form(spec))
                .bind_checked(&invalid)
                .unwrap_err()
                .message()
                .contains("exceeds maximum 5")
        );
    }

    #[test]
    fn ui_spec_schema_flattens_state_and_action_metadata() {
        let spec = ui()
            .form(
                form_spec("Profile")
                    .state("ProfileState")
                    .fields([
                        FormFieldSpec::new(
                            "name",
                            "~N~ame",
                            FormControlSpec::text("Ada").required(),
                        ),
                        FormFieldSpec::checkbox("logs", "~L~ogs", true),
                    ])
                    .action(FormActionSpec::action("save", "~S~ave").default()),
            )
            .form(
                form_spec("Preferences")
                    .field(FormFieldSpec::new(
                        "theme",
                        "~T~heme",
                        FormControlSpec::select(["Light", "Dark"]).selected(1),
                    ))
                    .action(FormActionSpec::action("close", "~C~lose").cancel()),
            );
        let schema = spec.schema();

        assert_eq!(schema.len(), 2);
        assert!(!schema.is_empty());
        assert_eq!(schema.node_specs(), spec.node_specs());
        let nodes = schema.node_schema().collect::<Vec<_>>();
        assert_eq!(nodes[0].index(), 0);
        assert_eq!(nodes[0].kind(), UiNodeKind::Form);
        assert_eq!(
            nodes[0]
                .form_schema()
                .expect("first node is a form")
                .state_name(),
            Some("ProfileState")
        );
        assert_eq!(
            schema
                .form_schema(1)
                .expect("second node is a form")
                .title(),
            "Preferences"
        );
        assert!(schema.node(2).is_none());
        assert!(schema.form_schema(2).is_none());

        assert_eq!(
            schema
                .state_schema()
                .map(|field| (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.key(),
                    field.label(),
                    field.state_type(),
                    field.required(),
                    field.field(),
                ))
                .collect::<Vec<_>>(),
            vec![
                (
                    0,
                    UiNodeKind::Form,
                    "Profile",
                    "name",
                    "~N~ame",
                    FormStateType::String,
                    true,
                    FormStateField::new("name", "~N~ame", FormStateType::String, true),
                ),
                (
                    0,
                    UiNodeKind::Form,
                    "Profile",
                    "logs",
                    "~L~ogs",
                    FormStateType::Bool,
                    false,
                    FormStateField::new("logs", "~L~ogs", FormStateType::Bool, false),
                ),
                (
                    1,
                    UiNodeKind::Form,
                    "Preferences",
                    "theme",
                    "~T~heme",
                    FormStateType::Usize,
                    false,
                    FormStateField::new("theme", "~T~heme", FormStateType::Usize, false),
                ),
            ]
        );

        assert_eq!(
            spec.action_schema()
                .map(|action| (
                    action.node_index(),
                    action.node_kind(),
                    action.form_title(),
                    action.key(),
                    action.label(),
                    action.role(),
                    action.command_hint(),
                    action.width_hint(),
                    action.action(),
                ))
                .collect::<Vec<_>>(),
            vec![
                (
                    0,
                    UiNodeKind::Form,
                    "Profile",
                    "save",
                    "~S~ave",
                    ButtonRole::Default,
                    None,
                    None,
                    FormActionBinding::new("save", "~S~ave", ButtonRole::Default, None, None),
                ),
                (
                    1,
                    UiNodeKind::Form,
                    "Preferences",
                    "close",
                    "~C~lose",
                    ButtonRole::Cancel,
                    None,
                    None,
                    FormActionBinding::new("close", "~C~lose", ButtonRole::Cancel, None, None),
                ),
            ]
        );

        let valid = FormState::from_pairs([("name", "Grace"), ("theme", "1")]);
        assert!(schema.validate_state(&valid).is_ok());
        assert!(spec.schema().validate_state(&valid).is_ok());

        let invalid = FormState::from_pairs([("theme", "9")]);
        assert!(
            schema
                .validate_state(&invalid)
                .unwrap_err()
                .message()
                .contains("missing form value `name`")
        );
    }

    #[test]
    fn ui_spec_schema_exposes_text_nodes_without_state_or_actions() {
        let spec = ui()
            .text(UiTextSpec::new("Welcome").id(WidgetId::new(659)))
            .form(
                form_spec("Profile")
                    .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                    .action(FormActionSpec::action("save", "~S~ave").default()),
            );
        let schema = spec.schema();

        assert_eq!(schema.len(), 2);
        assert_eq!(
            schema
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
        );
        let text = schema.text_schema(0).expect("first node is text");
        assert_eq!(text.text(), "Welcome");
        assert_eq!(text.id_hint(), Some(WidgetId::new(659)));
        assert!(schema.form_schema(0).is_none());
        assert!(schema.text_schema(1).is_none());
        assert_eq!(
            schema
                .state_schema()
                .map(|field| field.key())
                .collect::<Vec<_>>(),
            vec!["name"]
        );
        assert_eq!(
            schema
                .action_schema()
                .map(|action| action.key())
                .collect::<Vec<_>>(),
            vec!["save"]
        );
    }

    #[test]
    fn ui_spec_schema_exposes_sections_with_flattened_state_and_actions() {
        let spec = ui().section(
            UiSectionSpec::new("Profile section")
                .id(WidgetId::new(660))
                .text(UiTextSpec::new("Edit profile data"))
                .form(
                    form_spec("Profile")
                        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                        .action(FormActionSpec::action("save", "~S~ave").default()),
                ),
        );
        let schema = spec.schema();

        assert_eq!(schema.len(), 1);
        assert_eq!(
            schema
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Section)]
        );
        let section = schema.section_schema(0).expect("first node is a section");
        assert_eq!(section.title(), "Profile section");
        assert_eq!(section.id_hint(), Some(WidgetId::new(660)));
        assert_eq!(
            section
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
        );
        assert_eq!(
            schema
                .state_schema()
                .map(|field| {
                    (
                        field.node_index(),
                        field.node_kind(),
                        field.form_title(),
                        field.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Section, "Profile", "name")]
        );
        assert_eq!(
            schema
                .action_schema()
                .map(|action| {
                    (
                        action.node_index(),
                        action.node_kind(),
                        action.form_title(),
                        action.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Section, "Profile", "save")]
        );
    }

    #[test]
    fn ui_spec_schema_exposes_tabs_pages_with_flattened_state_and_actions() {
        let spec = ui().tabs(
            UiTabsSpec::new()
                .id(WidgetId::new(663))
                .help_ctx(7)
                .render_mode(TabRenderMode::Compact)
                .page(
                    UiTabPageSpec::new("~G~eneral").shortcut('g').form(
                        form_spec("Profile")
                            .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                            .action(FormActionSpec::action("save", "~S~ave").default()),
                    ),
                )
                .page(
                    UiTabPageSpec::new("~A~dvanced")
                        .disabled(true)
                        .text(UiTextSpec::new("Not available")),
                ),
        );
        let schema = spec.schema();

        assert_eq!(
            schema
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Tabs)]
        );
        let tabs = schema.tabs_schema(0).expect("first node is tabs");
        assert_eq!(tabs.id_hint(), Some(WidgetId::new(663)));
        assert_eq!(tabs.help_context(), 7);
        assert_eq!(tabs.render_mode(), TabRenderMode::Compact);
        assert_eq!(tabs.len(), 2);
        let first_page = tabs.page(0).expect("first page exists");
        assert_eq!(first_page.title(), "~G~eneral");
        assert_eq!(first_page.shortcut_hint(), Some('g'));
        assert!(!first_page.disabled());
        assert_eq!(
            first_page
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Form)]
        );
        assert!(tabs.page(1).expect("second page exists").disabled());
        assert_eq!(
            schema
                .state_schema()
                .map(|field| {
                    (
                        field.node_index(),
                        field.node_kind(),
                        field.form_title(),
                        field.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Tabs, "Profile", "name")]
        );
        assert_eq!(
            schema
                .action_schema()
                .map(|action| {
                    (
                        action.node_index(),
                        action.node_kind(),
                        action.form_title(),
                        action.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Tabs, "Profile", "save")]
        );
    }

    #[test]
    fn ui_spec_schema_flattens_window_child_state_and_action_metadata() {
        let spec = ui().window(
            UiWindowSpec::new("Workspace")
                .id(WidgetId::new(655))
                .text(UiTextSpec::new("Profile settings"))
                .form(
                    form_spec("Profile")
                        .field(FormFieldSpec::new(
                            "name",
                            "~N~ame",
                            FormControlSpec::text("Ada").required(),
                        ))
                        .action(FormActionSpec::action("save", "~S~ave").default()),
                )
                .form(
                    form_spec("Preferences")
                        .field(FormFieldSpec::checkbox("logs", "~L~ogs", true))
                        .action(FormActionSpec::action("close", "~C~lose").cancel()),
                ),
        );
        let schema = spec.schema();
        let window_schema = schema.window_schema(0).expect("root node is a window");

        assert_eq!(window_schema.title(), "Workspace");
        assert_eq!(window_schema.id_hint(), Some(WidgetId::new(655)));
        assert_eq!(window_schema.len(), 3);
        assert_eq!(
            window_schema
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![
                (0, UiNodeKind::Text),
                (1, UiNodeKind::Form),
                (2, UiNodeKind::Form),
            ]
        );
        assert_eq!(
            window_schema
                .node_schema()
                .next()
                .and_then(|node| node.text_schema())
                .expect("first child is text")
                .text(),
            "Profile settings"
        );

        assert_eq!(
            schema
                .state_schema()
                .map(|field| (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.key(),
                    field.required(),
                ))
                .collect::<Vec<_>>(),
            vec![
                (0, UiNodeKind::Window, "Profile", "name", true),
                (0, UiNodeKind::Window, "Preferences", "logs", false),
            ]
        );
        assert_eq!(
            spec.action_schema()
                .map(|action| {
                    (
                        action.node_index(),
                        action.node_kind(),
                        action.form_title(),
                        action.key(),
                        action.role(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![
                (
                    0,
                    UiNodeKind::Window,
                    "Profile",
                    "save",
                    ButtonRole::Default,
                ),
                (
                    0,
                    UiNodeKind::Window,
                    "Preferences",
                    "close",
                    ButtonRole::Cancel,
                ),
            ]
        );

        let valid = FormState::from_pairs([("name", "Grace"), ("logs", "false")]);
        assert!(window_schema.validate_state(&valid).is_ok());
        assert!(schema.validate_state(&valid).is_ok());
    }

    #[test]
    fn form_spec_bind_preloads_all_control_kinds_from_state() {
        let mut state = FormState::new();
        state.set("name", "Grace");
        state.set_i64("age", 48);
        state.set_bool("logs", true);
        state.set_usize("theme", 1);
        state.set_usize("mode", 2);
        let spec = crate::form_spec! {
            title: "Settings",
            id: WidgetId::new(648),
            fields: {
                text name: "~N~ame" = "Ada";
                integer age: "~A~ge" = 37, range(0, 120);
                checkbox logs: "~L~ogs" = false;
                choice theme: "~T~heme" = ["Light", "Dark"];
                select mode: "~M~ode" = ["Auto", "Manual", "System"];
            },
        }
        .bind(&state);
        let form = spec.build().expect("bound spec builds");
        let mut root = Root::new(Rect::new(0, 0, 74, 28));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Grace"));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(48));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
    }

    #[test]
    fn form_spec_initial_state_reports_current_field_defaults() {
        let spec = crate::form_spec! {
            title: "Settings",
            fields: {
                text name: "~N~ame" = "Ada";
                integer age: "~A~ge" = 37;
                checkbox logs: "~L~ogs" = true;
                choice theme: "~T~heme" = ["Light", "Dark"], selected(1);
                select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2);
            },
        };

        assert_eq!(spec.field_specs()[0].initial_value(), "Ada");
        assert_eq!(spec.field_specs()[1].initial_value(), "37");
        assert_eq!(spec.field_specs()[2].initial_value(), "true");
        assert_eq!(spec.field_specs()[3].initial_value(), "1");
        assert_eq!(spec.field_specs()[4].initial_value(), "2");

        let initial = spec.initial_state();
        assert_eq!(initial.require_string("name").expect("name exists"), "Ada");
        assert_eq!(initial.require_i64("age").expect("age parses"), 37);
        assert!(initial.require_bool("logs").expect("logs parses"));
        assert_eq!(initial.require_usize("theme").expect("theme parses"), 1);
        assert_eq!(initial.require_usize("mode").expect("mode parses"), 2);
    }

    #[test]
    fn form_spec_state_fields_describe_adapter_schema() {
        let spec = crate::form_spec! {
            title: "Settings",
            state: SettingsState,
            fields: {
                text name: "~N~ame" = "Ada", required;
                integer age: "~A~ge" = 37;
                checkbox logs: "~L~ogs" = true;
                choice theme: "~T~heme" = ["Light", "Dark"], selected(1);
                select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2);
            },
        };

        assert_eq!(
            spec.state_fields().collect::<Vec<_>>(),
            vec![
                ("name", FormStateType::String),
                ("age", FormStateType::I64),
                ("logs", FormStateType::Bool),
                ("theme", FormStateType::Usize),
                ("mode", FormStateType::Usize),
            ]
        );
        assert_eq!(
            spec.state_schema().collect::<Vec<_>>(),
            vec![
                FormStateField::new("name", "~N~ame", FormStateType::String, true),
                FormStateField::new("age", "~A~ge", FormStateType::I64, false),
                FormStateField::new("logs", "~L~ogs", FormStateType::Bool, false),
                FormStateField::new("theme", "~T~heme", FormStateType::Usize, false),
                FormStateField::new("mode", "~M~ode", FormStateType::Usize, false),
            ]
        );
        let name_schema = spec.field_specs()[0].state_field();
        assert_eq!(name_schema.key(), "name");
        assert_eq!(name_schema.label(), "~N~ame");
        assert_eq!(name_schema.state_type(), FormStateType::String);
        assert!(name_schema.required());
        assert!(spec.field_specs()[0].required_value());
        assert_eq!(
            spec.field_specs()[0].control().state_type(),
            FormStateType::String
        );
        assert!(spec.field_specs()[0].control().required_value());
    }

    #[test]
    fn form_control_specs_expose_authored_values_and_hints() {
        let text = FormControlSpec::text("secret")
            .required()
            .password(true)
            .max_len(12)
            .width(20);
        assert_eq!(text.text_value(), Some("secret"));
        assert_eq!(text.max_len_value(), Some(12));
        assert!(text.password_value());
        assert!(text.required_value());
        assert_eq!(text.width_value(), Some(20));
        assert_eq!(text.width_hint(), Some(20));
        assert_eq!(text.integer_value(), None);
        assert_eq!(text.items(), None);

        let integer = FormControlSpec::integer(37).range(0, 120).width(6);
        assert_eq!(integer.integer_value(), Some(37));
        assert_eq!(integer.range_value(), Some((0, 120)));
        assert_eq!(integer.width_value(), Some(6));
        assert_eq!(integer.text_value(), None);
        assert_eq!(integer.checked_value(), None);
        assert_eq!(integer.max_len_value(), None);
        assert!(!integer.password_value());

        let checkbox = FormControlSpec::checkbox(true).width(10);
        assert_eq!(checkbox.checked_value(), Some(true));
        assert_eq!(checkbox.width_hint(), Some(10));
        assert_eq!(checkbox.selected_value(), None);

        let choice = FormControlSpec::choice(["Light", "Dark"])
            .selected(1)
            .width(18)
            .height(2);
        assert_eq!(
            choice.items(),
            Some(&["Light".to_string(), "Dark".to_string()][..])
        );
        assert_eq!(choice.selected_value(), Some(1));
        assert_eq!(choice.width_hint(), Some(18));
        assert_eq!(choice.height_value(), Some(2));
        assert_eq!(choice.height_hint(), Some(2));

        let select = FormControlSpec::select(["Auto", "Manual"])
            .selected(1)
            .width(16);
        assert_eq!(
            select.items(),
            Some(&["Auto".to_string(), "Manual".to_string()][..])
        );
        assert_eq!(select.selected_value(), Some(1));
        assert_eq!(select.width_hint(), Some(16));
        assert_eq!(select.height_hint(), None);
    }

    #[test]
    fn form_spec_schema_exposes_complete_borrowed_metadata() {
        let bounds = Rect::new(4, 5, 42, 14);
        let spec = crate::form_spec! {
            title: "Settings",
            state: SettingsState,
            id: WidgetId::new(902),
            bounds: bounds,
            help_ctx: 88,
            label_width: 12,
            input_width: 20,
            fields: {
                text name: "~N~ame" = "Ada", required;
                select mode: "~M~ode" = ["Auto", "Manual"], selected(1);
            },
            actions: {
                default save: "~S~ave";
                cancel cancel: "~C~ancel";
                button "~H~elp";
            },
        };

        let schema: FormSpecSchema<'_> = spec.schema();
        assert_eq!(schema.title(), "Settings");
        assert_eq!(schema.state_name(), Some("SettingsState"));
        assert_eq!(schema.id_hint(), Some(WidgetId::new(902)));
        assert_eq!(schema.bounds_hint(), Some(bounds));
        assert_eq!(schema.help_context(), 88);
        assert_eq!(schema.label_width_hint(), Some(12));
        assert_eq!(schema.input_width_hint(), Some(20));
        assert_eq!(schema.field_specs(), spec.field_specs());
        assert_eq!(schema.action_specs(), spec.action_specs());
        assert_eq!(
            schema.field_spec("mode").map(FormFieldSpec::label),
            Some("~M~ode")
        );
        assert_eq!(
            schema.action_spec("save").map(FormActionSpec::role_value),
            Some(ButtonRole::Default)
        );
        assert_eq!(
            schema.state_schema().collect::<Vec<_>>(),
            vec![
                FormStateField::new("name", "~N~ame", FormStateType::String, true),
                FormStateField::new("mode", "~M~ode", FormStateType::Usize, false),
            ]
        );
        assert_eq!(
            schema.action_schema().collect::<Vec<_>>(),
            vec![
                FormActionBinding::new("save", "~S~ave", ButtonRole::Default, None, None),
                FormActionBinding::new("cancel", "~C~ancel", ButtonRole::Cancel, None, None),
            ]
        );
    }

    #[test]
    fn form_spec_schema_validates_form_state_values() {
        let spec = crate::form_spec! {
            title: "Settings",
            fields: {
                text name: "~N~ame" = "Ada", required, max_len(5);
                integer age: "~A~ge" = 37, range(0, 120);
                checkbox logs: "~L~ogs" = false;
                select mode: "~M~ode" = ["Auto", "Manual"], selected(1);
            },
        };
        let valid = FormState::from_pairs([
            ("name", "Grace"),
            ("age", "48"),
            ("logs", "true"),
            ("mode", "1"),
        ]);
        assert!(spec.validate_state(&valid).is_ok());
        assert!(spec.schema().validate_state(&valid).is_ok());
        assert!(
            spec.field_spec("age")
                .unwrap()
                .validate_state_value(&valid)
                .is_ok()
        );
        assert!(
            spec.field_spec("mode")
                .unwrap()
                .control()
                .validate_state_value("mode", "0")
                .is_ok()
        );

        let optional_missing = FormState::from_pairs([("name", "Ada")]);
        assert!(spec.validate_state(&optional_missing).is_ok());

        let missing_required = FormState::new();
        assert_eq!(
            spec.validate_state(&missing_required)
                .unwrap_err()
                .message(),
            "missing form value `name`"
        );

        let empty_required = FormState::from_pairs([("name", "")]);
        assert!(
            spec.validate_state(&empty_required)
                .unwrap_err()
                .message()
                .contains("required value is empty")
        );

        let too_long = FormState::from_pairs([("name", "Longer"), ("age", "48")]);
        assert!(
            spec.validate_state(&too_long)
                .unwrap_err()
                .message()
                .contains("exceeds maximum 5")
        );

        let bad_integer = FormState::from_pairs([("name", "Ada"), ("age", "old")]);
        assert!(
            spec.validate_state(&bad_integer)
                .unwrap_err()
                .message()
                .contains("invalid digit")
        );

        let out_of_range = FormState::from_pairs([("name", "Ada"), ("age", "121")]);
        assert!(
            spec.validate_state(&out_of_range)
                .unwrap_err()
                .message()
                .contains("expected integer in range 0..=120")
        );

        let bad_bool = FormState::from_pairs([("name", "Ada"), ("logs", "yes")]);
        assert!(
            spec.validate_state(&bad_bool)
                .unwrap_err()
                .message()
                .contains("expected true or false")
        );

        let bad_selection = FormState::from_pairs([("name", "Ada"), ("mode", "2")]);
        assert!(
            spec.validate_state(&bad_selection)
                .unwrap_err()
                .message()
                .contains("selected index 2 is out of range")
        );
    }

    #[test]
    fn form_spec_exposes_layout_and_runtime_hints() {
        let bounds = Rect::new(2, 3, 40, 12);
        let spec = crate::form_spec! {
            title: "Settings",
            state: SettingsState,
            id: WidgetId::new(901),
            bounds: bounds,
            help_ctx: 77,
            label_width: 11,
            input_width: 18,
            fields: {
                text name: "~N~ame" = "Ada";
            },
        };

        assert_eq!(spec.id_value(), Some(WidgetId::new(901)));
        assert_eq!(spec.id_hint(), Some(WidgetId::new(901)));
        assert_eq!(spec.bounds_value(), Some(bounds));
        assert_eq!(spec.bounds_hint(), Some(bounds));
        assert_eq!(spec.help_context(), 77);
        assert_eq!(spec.label_width_value(), Some(11));
        assert_eq!(spec.label_width_hint(), Some(11));
        assert_eq!(spec.input_width_value(), Some(18));
        assert_eq!(spec.input_width_hint(), Some(18));

        let defaults = form_spec("Defaults");
        assert_eq!(defaults.id_value(), None);
        assert_eq!(defaults.id_hint(), None);
        assert_eq!(defaults.bounds_value(), None);
        assert_eq!(defaults.bounds_hint(), None);
        assert_eq!(defaults.help_context(), HC_NO_CONTEXT);
        assert_eq!(defaults.label_width_value(), None);
        assert_eq!(defaults.label_width_hint(), None);
        assert_eq!(defaults.input_width_value(), None);
        assert_eq!(defaults.input_width_hint(), None);
    }

    #[test]
    fn form_spec_action_bindings_describe_semantic_actions() {
        let spec = crate::form_spec! {
            title: "Settings",
            fields: {
                text name: "~N~ame" = "Ada";
            },
            actions: {
                default save: "~S~ave";
                action preview: "~P~review", command(CM_HELP), width(12);
                cancel cancel: "~C~ancel";
                button "~H~elp";
            },
        };

        assert_eq!(
            spec.action_bindings().collect::<Vec<_>>(),
            vec![
                ("save", "~S~ave", ButtonRole::Default),
                ("preview", "~P~review", ButtonRole::Normal),
                ("cancel", "~C~ancel", ButtonRole::Cancel),
            ]
        );
        assert_eq!(
            spec.action_schema().collect::<Vec<_>>(),
            vec![
                FormActionBinding::new("save", "~S~ave", ButtonRole::Default, None, None),
                FormActionBinding::new(
                    "preview",
                    "~P~review",
                    ButtonRole::Normal,
                    Some(CM_HELP),
                    Some(12),
                ),
                FormActionBinding::new("cancel", "~C~ancel", ButtonRole::Cancel, None, None),
            ]
        );
        let preview = spec.action_spec("preview").expect("preview action exists");
        assert_eq!(preview.command_value(), Some(CM_HELP));
        assert_eq!(preview.command_hint(), Some(CM_HELP));
        assert_eq!(preview.width_value(), Some(12));
        assert_eq!(preview.width_hint(), Some(12));
        let preview_binding = preview
            .action_binding()
            .expect("preview action is semantically keyed");
        assert_eq!(preview_binding.key(), "preview");
        assert_eq!(preview_binding.label(), "~P~review");
        assert_eq!(preview_binding.role(), ButtonRole::Normal);
        assert_eq!(preview_binding.command_hint(), Some(CM_HELP));
        assert_eq!(preview_binding.width_hint(), Some(12));
        assert!(spec.action_specs()[3].action_binding().is_none());
    }

    #[test]
    fn form_spec_keyed_lookup_inspects_data_layer() {
        let spec = crate::form_spec! {
            title: "Settings",
            fields: {
                text name: "~N~ame" = "Ada";
                checkbox logs: "~L~ogs" = true;
            },
            actions: {
                default save: "~S~ave";
                button "~H~elp";
            },
        };

        assert_eq!(
            spec.field_spec("logs").map(FormFieldSpec::state_type),
            Some(FormStateType::Bool)
        );
        assert_eq!(
            spec.field_spec("name").map(FormFieldSpec::initial_value),
            Some("Ada".to_string())
        );
        assert_eq!(
            spec.action_spec("save").map(FormActionSpec::role_value),
            Some(ButtonRole::Default)
        );
        assert!(spec.field_spec("missing").is_none());
        assert!(spec.action_spec("missing").is_none());
        assert!(spec.action_spec("Help").is_none());
    }

    #[test]
    fn bound_form_spec_initial_state_reflects_bound_values() {
        let spec = form_spec("Settings").fields([
            FormFieldSpec::text("name", "~N~ame", "Ada"),
            FormFieldSpec::integer("age", "~A~ge", 37),
            FormFieldSpec::checkbox("logs", "~L~ogs", false),
            FormFieldSpec::select("theme", "~T~heme", ["Light", "Dark"])
                .with_control(FormControlSpec::select(["Light", "Dark"]).selected(1)),
        ]);
        let mut state = FormState::new();
        state.set("name", "Grace");
        state.set_i64("age", 48);
        state.set_bool("logs", true);
        state.set_usize("theme", 0);

        let bound = spec.clone().bind(&state);
        let initial = spec.initial_state();
        let bound_initial = bound.initial_state();

        assert_eq!(initial.require_string("name").expect("name exists"), "Ada");
        assert_eq!(initial.require_i64("age").expect("age parses"), 37);
        assert!(!initial.require_bool("logs").expect("logs parses"));
        assert_eq!(initial.require_usize("theme").expect("theme parses"), 1);
        assert_eq!(
            bound_initial.require_string("name").expect("name exists"),
            "Grace"
        );
        assert_eq!(bound_initial.require_i64("age").expect("age parses"), 48);
        assert!(bound_initial.require_bool("logs").expect("logs parses"));
        assert_eq!(
            bound_initial.require_usize("theme").expect("theme parses"),
            0
        );
    }

    #[test]
    fn form_spec_bind_keeps_defaults_for_missing_or_unparseable_values() {
        let state = FormState::from_pairs([("age", "not-a-number"), ("theme", "also-nope")]);
        let spec = form_spec("Settings")
            .fields([
                FormFieldSpec::integer("age", "~A~ge", 37),
                FormFieldSpec::select("theme", "~T~heme", ["Light", "Dark"])
                    .with_control(FormControlSpec::select(["Light", "Dark"]).selected(1)),
            ])
            .bind(&state);
        let form = spec.build().expect("bound spec builds");
        let mut root = Root::new(Rect::new(0, 0, 70, 20));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    }

    #[test]
    fn form_spec_bind_checked_validates_state_before_binding() {
        let spec = crate::form_spec! {
            title: "Settings",
            fields: {
                text name: "~N~ame" = "Ada", required, max_len(5);
                integer age: "~A~ge" = 37, range(0, 120);
                checkbox logs: "~L~ogs" = false;
                select mode: "~M~ode" = ["Auto", "Manual"], selected(1);
            },
        };

        let valid = FormState::from_pairs([
            ("name", "Grace"),
            ("age", "48"),
            ("logs", "true"),
            ("mode", "0"),
        ]);
        let bound = spec
            .clone()
            .bind_checked(&valid)
            .expect("valid state binds");
        let initial = bound.initial_state();
        assert_eq!(
            initial.require_string("name").expect("name exists"),
            "Grace"
        );
        assert_eq!(initial.require_i64("age").expect("age parses"), 48);
        assert!(initial.require_bool("logs").expect("logs parses"));
        assert_eq!(initial.require_usize("mode").expect("mode parses"), 0);

        let invalid_age = FormState::from_pairs([("name", "Ada"), ("age", "old")]);
        assert!(
            spec.clone()
                .bind_checked(&invalid_age)
                .unwrap_err()
                .message()
                .contains("invalid digit")
        );

        let missing_required = FormState::new();
        assert_eq!(
            spec.clone()
                .bind_checked(&missing_required)
                .unwrap_err()
                .message(),
            "missing form value `name`"
        );

        assert_eq!(
            spec.field_spec("age")
                .unwrap()
                .clone()
                .bind_checked(&invalid_age)
                .unwrap_err()
                .message(),
            "invalid form value for `age`: invalid digit found in string"
        );

        let tolerant = spec.bind(&invalid_age);
        assert_eq!(
            tolerant
                .initial_state()
                .require_i64("age")
                .expect("age parses"),
            37
        );
    }

    #[test]
    fn form_spec_validation_rejects_ambiguous_source_data() {
        let duplicate = form_spec("Bad").fields([
            FormFieldSpec::text("name", "~N~ame", "Ada"),
            FormFieldSpec::text("name", "~O~ther", "Grace"),
        ]);
        assert_eq!(
            duplicate.validate(),
            Err(FormSpecError::DuplicateFieldKey {
                key: "name".to_string()
            })
        );

        let empty_items = form_spec("Bad").field(FormFieldSpec::select(
            "theme",
            "~T~heme",
            Vec::<&str>::new(),
        ));
        assert_eq!(
            empty_items.validate(),
            Err(FormSpecError::EmptyChoiceItems {
                key: "theme".to_string()
            })
        );

        let bad_selection = form_spec("Bad").field(FormFieldSpec::new(
            "theme",
            "~T~heme",
            FormControlSpec::choice(["Light"]).selected(4),
        ));
        assert_eq!(
            bad_selection.validate(),
            Err(FormSpecError::SelectedIndexOutOfRange {
                key: "theme".to_string(),
                selected: 4,
                len: 1
            })
        );

        let bad_range = form_spec("Bad").field(FormFieldSpec::new(
            "age",
            "~A~ge",
            FormControlSpec::integer(37).range(120, 0),
        ));
        assert_eq!(
            bad_range.validate(),
            Err(FormSpecError::InvalidIntegerRange {
                key: "age".to_string(),
                min: 120,
                max: 0
            })
        );

        let duplicate_action = form_spec("Bad").actions([
            FormActionSpec::action("apply", "~A~pply"),
            FormActionSpec::action("apply", "~O~ther"),
        ]);
        assert_eq!(
            duplicate_action.validate(),
            Err(FormSpecError::DuplicateActionKey {
                key: "apply".to_string()
            })
        );
    }

    #[test]
    fn form_spec_macro_builds_validated_form_specs() {
        let spec = crate::form_spec! {
            title: "Settings",
            state: SettingsState,
            id: WidgetId::new(647),
            input_width: 18,
            fields: {
                text name: "~N~ame" = "Ada", required, max_len(40);
                integer age: "~A~ge" = 37, range(0, 120), width(6);
                checkbox logs: "~L~ogs" = true;
                choice theme: "~T~heme" = ["Light", "Dark"], selected(1);
                select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2);
            },
            actions: {
                default apply: "~A~pply";
                action preview: "~P~review";
                cancel cancel: "~C~ancel";
            },
        };

        assert!(spec.validate().is_ok());
        assert_eq!(spec.title(), "Settings");
        assert_eq!(spec.state_name(), Some("SettingsState"));
        assert_eq!(spec.field_specs().len(), 5);
        assert_eq!(spec.field_specs()[0].key(), "name");
        assert_eq!(spec.action_specs().len(), 3);
        assert_eq!(spec.action_specs()[1].action_key(), Some("preview"));

        let form = spec.build().expect("macro spec builds");
        let mut root = Root::new(Rect::new(0, 0, 74, 28));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
        assert_eq!(
            form.action("apply").map(FormAction::role),
            Some(ButtonRole::Default)
        );
        assert!(form.action("preview").is_some());
        assert_eq!(
            form.action("cancel").map(FormAction::command),
            Some(CM_CANCEL)
        );
    }

    #[test]
    fn form_spec_macro_output_uses_regular_spec_validation() {
        let spec = crate::form_spec! {
            title: "Bad",
            fields: {
                select theme: "~T~heme" = ["Light"], selected(2);
            },
        };

        assert_eq!(
            spec.validate(),
            Err(FormSpecError::SelectedIndexOutOfRange {
                key: "theme".to_string(),
                selected: 2,
                len: 1
            })
        );
    }

    #[test]
    fn ui_component_spec_wraps_named_ui_roots() {
        let component = component("ProfileView")
            .property(UiPropertySpec::string("name").default_string("Ada"))
            .property(UiPropertySpec::bool("logs").default_bool(true))
            .text(UiTextSpec::new("Edit profile data"))
            .form(
                form_spec("Profile")
                    .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                    .action(FormActionSpec::action("save", "~S~ave").default()),
            );
        let schema = component.schema();

        assert_eq!(component.name(), "ProfileView");
        assert_eq!(schema.name(), "ProfileView");
        assert_eq!(schema.len(), 2);
        assert_eq!(
            schema
                .property_schema()
                .map(|property| {
                    (
                        property.index(),
                        property.name(),
                        property.state_type(),
                        property.default_value(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![
                (0, "name", FormStateType::String, Some("Ada")),
                (1, "logs", FormStateType::Bool, Some("true")),
            ]
        );
        assert_eq!(
            schema
                .property("name")
                .expect("name property exists")
                .state_type(),
            FormStateType::String
        );
        let defaults = component.initial_state();
        assert_eq!(defaults.get("name"), Some("Ada"));
        assert_eq!(defaults.get_bool("logs"), Some(true));
        assert_eq!(
            schema
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
        );
        assert_eq!(
            schema
                .state_schema()
                .map(|field| (field.form_title(), field.key()))
                .collect::<Vec<_>>(),
            vec![("Profile", "name")]
        );
        assert_eq!(
            schema
                .action_schema()
                .map(|action| (action.form_title(), action.key()))
                .collect::<Vec<_>>(),
            vec![("Profile", "save")]
        );

        let widgets = component.build().expect("component UI builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
        assert!(matches!(widgets[1], WidgetNode::Dialog(_)));
    }

    #[test]
    fn ui_component_instances_are_schema_nodes_until_expanded() {
        let instance = component_instance("ProfileView")
            .property(UiPropertyAssignmentSpec::string("name", "Ada"))
            .property(UiPropertyAssignmentSpec::bool("logs", true))
            .property(UiPropertyAssignmentSpec::usize("theme", 2));
        let ui = ui().component(instance.clone());
        let schema = ui.schema();

        assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Component);
        assert_eq!(ui.node_specs()[0].component_spec(), Some(&instance));
        let component = schema.component_schema(0).expect("component node exists");
        assert_eq!(component.name(), "ProfileView");
        assert_eq!(
            component
                .property_schema()
                .map(|property| (property.index(), property.name(), property.value_kind()))
                .collect::<Vec<_>>(),
            vec![
                (0, "name", UiPropertyValueKind::String),
                (1, "logs", UiPropertyValueKind::Bool),
                (2, "theme", UiPropertyValueKind::Integer),
            ]
        );
        assert_eq!(component.property("name").unwrap().value_text(), "Ada");
        let values = instance.property_values();
        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(2));
        assert!(ui.validate().is_ok());
        assert_eq!(ui.state_schema().collect::<Vec<_>>(), Vec::new());
        assert_eq!(ui.action_schema().collect::<Vec<_>>(), Vec::new());
        assert_eq!(
            ui.build().unwrap_err(),
            UiSpecError::UnresolvedComponent {
                index: 0,
                name: "ProfileView".to_string()
            }
        );
    }

    #[test]
    fn ui_component_instances_reject_duplicate_assignments() {
        let ui = ui().component(
            component_instance("ProfileView")
                .property(UiPropertyAssignmentSpec::string("name", "Ada"))
                .property(UiPropertyAssignmentSpec::string("name", "Grace")),
        );

        assert_eq!(
            ui.validate(),
            Err(UiSpecError::InvalidComponent {
                index: 0,
                source: UiComponentInstanceError::DuplicateProperty {
                    name: "name".to_string()
                }
            })
        );
    }

    #[test]
    fn component_registry_expands_instances_with_property_bindings() {
        let profile = component("ProfileView")
            .property(UiPropertySpec::string("name").default_string("Ada"))
            .property(UiPropertySpec::bool("logs").default_bool(false))
            .window(
                UiWindowSpec::new("Profile")
                    .bounds(Rect::new(0, 0, 60, 18))
                    .form(
                        form_spec("Details")
                            .field(FormFieldSpec::text("name", "~N~ame", ""))
                            .field(FormFieldSpec::checkbox("logs", "~L~ogs", false)),
                    ),
            );
        let registry = UiComponentRegistry::from_components([profile]).expect("registry builds");
        let spec = ui().component(
            component_instance("ProfileView")
                .property(UiPropertyAssignmentSpec::string("name", "Grace"))
                .property(UiPropertyAssignmentSpec::bool("logs", true)),
        );

        let expanded = spec
            .expand_components(&registry)
            .expect("component instance expands");

        assert_eq!(expanded.len(), 1);
        assert_eq!(expanded.node_specs()[0].kind(), UiNodeKind::Window);
        assert_eq!(
            expanded
                .state_schema()
                .map(|field| (field.node_kind(), field.form_title(), field.key()))
                .collect::<Vec<_>>(),
            vec![
                (UiNodeKind::Window, "Details", "name"),
                (UiNodeKind::Window, "Details", "logs"),
            ]
        );
        let mut root = Root::new(Rect::new(0, 0, 70, 22));
        expanded
            .build_into_root(&mut root)
            .expect("expanded component UI builds");
        let text = rendered_text(&root);
        assert!(text.contains("Profile"));
        assert!(text.contains("Grace"));
        assert!(text.contains("Logs"));
    }

    #[test]
    fn component_registry_expands_nested_instances() {
        let inner = component("Inner").text(UiTextSpec::new("Nested body"));
        let outer = component("Outer").component(component_instance("Inner"));
        let registry =
            UiComponentRegistry::from_components([inner, outer]).expect("registry builds");
        let spec = ui().window(
            UiWindowSpec::new("Workspace")
                .bounds(Rect::new(0, 0, 60, 18))
                .component(component_instance("Outer")),
        );

        let expanded = spec
            .expand_components(&registry)
            .expect("nested component expands");

        let window = expanded.node_specs()[0]
            .window_spec()
            .expect("expanded root is a window");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Text);
        let mut root = Root::new(Rect::new(0, 0, 70, 22));
        expanded
            .build_into_root(&mut root)
            .expect("expanded nested component UI builds");
        assert!(rendered_text(&root).contains("Nested body"));
    }

    #[test]
    fn component_registry_rejects_invalid_assignments() {
        let registry = UiComponentRegistry::from_components([component("ProfileView")
            .property(UiPropertySpec::bool("logs"))
            .text(UiTextSpec::new("Body"))])
        .expect("registry builds");
        let spec = ui().component(
            component_instance("ProfileView")
                .property(UiPropertyAssignmentSpec::string("logs", "true")),
        );

        assert_eq!(
            spec.expand_components(&registry),
            Err(UiComponentRegistryError::InvalidPropertyType {
                component: "ProfileView".to_string(),
                property: "logs".to_string(),
                expected: FormStateType::Bool,
                found: UiPropertyValueKind::String,
            })
        );

        let unknown = ui().component(
            component_instance("ProfileView")
                .property(UiPropertyAssignmentSpec::bool("missing", true)),
        );
        assert_eq!(
            unknown.expand_components(&registry),
            Err(UiComponentRegistryError::UnknownProperty {
                component: "ProfileView".to_string(),
                property: "missing".to_string(),
            })
        );
    }

    #[test]
    fn component_registry_rejects_recursive_expansion() {
        let registry = UiComponentRegistry::from_components([
            component("Loop").component(component_instance("Loop"))
        ])
        .expect("registry builds");
        let spec = ui().component(component_instance("Loop"));

        assert_eq!(
            spec.expand_components(&registry),
            Err(UiComponentRegistryError::RecursiveComponent {
                name: "Loop".to_string()
            })
        );
    }

    #[test]
    fn ui_document_parser_expands_and_builds_component_instances() {
        let document = parse_ui_document(
            r#"
            component ProfileView {
                property string name = "Ada";
                property bool logs = false;
                window "Profile" {
                    form "Details" {
                        text name: "~N~ame";
                        checkbox logs: "~L~ogs";
                    }
                }
            }

            ui {
                component ProfileView {
                    name: "Grace";
                    logs: true;
                }
            }
            "#,
        )
        .expect("document parses");

        assert_eq!(document.len(), 1);
        assert!(document.component_spec("ProfileView").is_some());
        assert_eq!(
            document.ui_spec().node_specs()[0].kind(),
            UiNodeKind::Component
        );
        let expanded = document.expand_ui().expect("document expands");
        assert_eq!(expanded.node_specs()[0].kind(), UiNodeKind::Window);

        let mut root = Root::new(Rect::new(0, 0, 70, 22));
        document
            .build_into_root(&mut root)
            .expect("document builds into root");
        let text = rendered_text(&root);
        assert!(text.contains("Profile"));
        assert!(text.contains("Grace"));
        assert!(text.contains("Logs"));
    }

    #[test]
    fn load_ui_document_reads_and_parses_text_files() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-load-ui-document-{}-{}.fvui",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        std::fs::write(
            &path,
            r#"
            component MessageView {
                property string text = "Hello";
                text "Message";
                form "Message" {
                    text text: "~T~ext";
                }
            }
            ui {
                component MessageView {
                    text: "Loaded";
                }
            }
            "#,
        )
        .expect("test document file is written");

        let document = load_ui_document(&path).expect("document file loads");
        let _ = std::fs::remove_file(&path);

        assert_eq!(document.component_specs()[0].name(), "MessageView");
        assert_eq!(
            document
                .expand_ui()
                .expect("document expands")
                .node_specs()
                .iter()
                .map(UiNodeSpec::kind)
                .collect::<Vec<_>>(),
            vec![UiNodeKind::Text, UiNodeKind::Form]
        );
    }

    #[test]
    fn ui_document_parser_rejects_duplicate_root_ui_blocks() {
        let error = parse_ui_document(
            r#"
            ui {
                text "One";
            }
            ui {
                text "Two";
            }
            "#,
        )
        .expect_err("duplicate root UI blocks are rejected");

        assert!(error.message().contains("duplicate root `ui` block"));
    }

    #[test]
    fn ui_spec_macro_builds_validated_ui_specs() {
        let spec = crate::ui_spec! {
            form {
                title: "Profile",
                state: ProfileState,
                id: WidgetId::new(653),
                fields: {
                    text name: "~N~ame" = "Ada", required, max_len(40);
                    checkbox logs: "~L~ogs" = true;
                },
                actions: {
                    default save: "~S~ave";
                },
            },
            form {
                title: "Preferences",
                fields: {
                    select theme: "~T~heme" = ["Light", "Dark"], selected(1);
                },
                actions: {
                    cancel close: "~C~lose";
                },
            }
        };

        assert!(spec.validate().is_ok());
        assert_eq!(spec.len(), 2);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Form);
        assert_eq!(
            spec.node_specs()[0]
                .form_spec()
                .expect("first node is a form")
                .state_name(),
            Some("ProfileState")
        );
        assert_eq!(
            spec.state_schema()
                .map(|field| (field.node_index(), field.form_title(), field.key()))
                .collect::<Vec<_>>(),
            vec![
                (0, "Profile", "name"),
                (0, "Profile", "logs"),
                (1, "Preferences", "theme"),
            ]
        );
        assert_eq!(
            spec.action_schema()
                .map(|action| (action.node_index(), action.form_title(), action.key()))
                .collect::<Vec<_>>(),
            vec![(0, "Profile", "save"), (1, "Preferences", "close")]
        );

        let widgets = spec.build().expect("macro UI spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::Dialog(_)));
        assert!(matches!(widgets[1], WidgetNode::Dialog(_)));
    }

    #[test]
    fn ui_spec_macro_builds_window_nodes_with_nested_forms() {
        let spec = crate::ui_spec! {
            window {
                title: "Workspace",
                id: WidgetId::new(656),
                bounds: Rect::new(1, 1, 64, 20),
                nodes: {
                    form {
                        title: "Profile",
                        fields: {
                            text name: "~N~ame" = "Ada", required;
                        },
                        actions: {
                            default save: "~S~ave";
                        },
                    }
                }
            }
        };

        assert!(spec.validate().is_ok());
        assert_eq!(spec.len(), 1);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Window);
        assert_eq!(
            spec.state_schema()
                .map(|field| {
                    (
                        field.node_index(),
                        field.node_kind(),
                        field.form_title(),
                        field.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Window, "Profile", "name")]
        );
        assert_eq!(
            spec.action_schema()
                .map(|action| {
                    (
                        action.node_index(),
                        action.node_kind(),
                        action.form_title(),
                        action.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Window, "Profile", "save")]
        );

        let widgets = spec.build().expect("macro window UI spec builds");
        assert_eq!(widgets.len(), 1);
        assert!(matches!(widgets[0], WidgetNode::Window(_)));
    }

    #[test]
    fn ui_spec_macro_builds_text_nodes() {
        let spec = crate::ui_spec! {
            text "Welcome";
            window {
                title: "Workspace",
                nodes: {
                    text "Edit the profile fields below.";
                    form {
                        title: "Profile",
                        fields: {
                            text name: "~N~ame" = "Ada";
                        },
                    }
                }
            }
        };

        assert!(spec.validate().is_ok());
        assert_eq!(
            spec.node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Text), (1, UiNodeKind::Window)]
        );
        assert_eq!(
            spec.schema()
                .text_schema(0)
                .expect("first node is text")
                .text(),
            "Welcome"
        );
        let window = spec.node_specs()[1]
            .window_spec()
            .expect("second node is a window");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Text);
        assert_eq!(
            window.node_specs()[0]
                .text_spec()
                .expect("first window child is text")
                .text(),
            "Edit the profile fields below."
        );

        let widgets = spec.build().expect("macro UI text spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn ui_spec_macro_builds_section_nodes() {
        let spec = crate::ui_spec! {
            section {
                title: "Profile",
                id: WidgetId::new(661),
                nodes: {
                    text "Edit profile data";
                    form {
                        title: "Details",
                        fields: {
                            text name: "~N~ame" = "Ada";
                        },
                    }
                }
            }
            window {
                title: "Workspace",
                nodes: {
                    section {
                        title: "Preferences",
                        nodes: {
                            form {
                                title: "Settings",
                                fields: {
                                    checkbox logs: "~L~ogs" = true;
                                },
                            }
                        }
                    }
                }
            }
        };

        assert!(spec.validate().is_ok());
        assert_eq!(
            spec.node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Section), (1, UiNodeKind::Window)]
        );
        let section = spec.schema().section_schema(0).expect("root section");
        assert_eq!(section.title(), "Profile");
        assert_eq!(section.id_hint(), Some(WidgetId::new(661)));
        assert_eq!(section.node_specs()[0].kind(), UiNodeKind::Text);

        let window = spec.node_specs()[1].window_spec().expect("window node");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Section);

        let widgets = spec.build().expect("macro UI section spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::Window(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn ui_spec_macro_builds_tabs_nodes() {
        let spec = crate::ui_spec! {
            tabs {
                id: WidgetId::new(664),
                render_mode: TabRenderMode::Compact,
                pages: {
                    page {
                        title: "~G~eneral",
                        shortcut: 'g',
                        nodes: {
                            text "Edit profile data";
                            form {
                                title: "Profile",
                                fields: {
                                    text name: "~N~ame" = "Ada";
                                },
                            }
                        }
                    }
                    page {
                        title: "~A~dvanced",
                        disabled: true,
                        nodes: {
                            text "Not available";
                        }
                    }
                }
            }
            window {
                title: "Workspace",
                nodes: {
                    tabs {
                        pages: {
                            page {
                                title: "~O~ptions",
                                nodes: {
                                    form {
                                        title: "Options",
                                        fields: {
                                            checkbox logs: "~L~ogs" = true;
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };

        assert!(spec.validate().is_ok());
        assert_eq!(
            spec.node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Tabs), (1, UiNodeKind::Window)]
        );
        let tabs = spec.schema().tabs_schema(0).expect("root tabs");
        assert_eq!(tabs.id_hint(), Some(WidgetId::new(664)));
        assert_eq!(tabs.render_mode(), TabRenderMode::Compact);
        assert_eq!(
            tabs.page(0).expect("first page exists").title(),
            "~G~eneral"
        );

        let window = spec.node_specs()[1].window_spec().expect("window node");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Tabs);

        let widgets = spec.build().expect("macro UI tabs spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::Tab(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn ui_spec_macro_output_uses_regular_ui_validation() {
        let empty = crate::ui_spec! {};
        assert!(empty.is_empty());

        let spec = crate::ui_spec! {
            form {
                title: "Ok",
                fields: {
                    text name: "~N~ame" = "Ada";
                },
            }
            form {
                title: "Bad",
                fields: {
                    select theme: "~T~heme" = ["Light"], selected(2);
                },
            }
        };

        assert_eq!(
            spec.validate(),
            Err(UiSpecError::InvalidForm {
                index: 1,
                source: FormSpecError::SelectedIndexOutOfRange {
                    key: "theme".to_string(),
                    selected: 2,
                    len: 1,
                }
            })
        );
    }

    #[test]
    fn text_form_spec_parser_builds_validated_form_specs() {
        let spec = parse_form_spec(
            r#"
            // A deliberately small, form-only text DSL.
            form "Settings" {
                state: SettingsState;
                id: 649;
                input_width: 18;
                text name: "~N~ame" = "Ada", required, max_len: 40;
                integer age: "~A~ge" = 37, range: 0..120, width: 6;
                checkbox logs: "~L~ogs" = true;
                choice theme: "~T~heme" = ["Light", "Dark"], selected: 1;
                select mode: "~M~ode" = ["Auto", "Manual", "System"], selected: 2;
                default apply: "~A~pply";
                action preview: "~P~review";
                cancel cancel: "~C~ancel";
            }
            "#,
        )
        .expect("text spec parses");

        assert_eq!(spec.title(), "Settings");
        assert_eq!(spec.state_name(), Some("SettingsState"));
        assert_eq!(spec.field_specs().len(), 5);
        assert_eq!(spec.action_specs()[1].action_key(), Some("preview"));

        let form = spec.build().expect("text spec builds");
        let mut root = Root::new(Rect::new(0, 0, 74, 28));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
        assert_eq!(
            form.action("apply").map(FormAction::role),
            Some(ButtonRole::Default)
        );
        assert!(form.action("preview").is_some());
        assert_eq!(
            form.action("cancel").map(FormAction::command),
            Some(CM_CANCEL)
        );
    }

    #[test]
    fn text_form_spec_parser_accepts_colonless_state_name() {
        let spec = parse_form_spec(
            r#"
            form "Profile" {
                state Profile;
                fields {
                    text name: "~N~ame";
                }
            }
            "#,
        )
        .expect("state-bearing text spec parses");

        assert_eq!(spec.state_name(), Some("Profile"));
        assert_eq!(
            spec.initial_state()
                .require_string("name")
                .expect("name exists"),
            ""
        );
    }

    #[test]
    fn text_form_spec_parser_accepts_grouped_fields_and_actions() {
        let spec = parse_form_spec(
            r#"
            form "Settings" {
                input_width: 18;
                fields {
                    text name: "~N~ame" = "Ada", required;
                    integer age: "~A~ge" = 37, range: 0..120;
                    checkbox logs: "~L~ogs" = true;
                    select theme: "~T~heme" = ["Light", "Dark"], selected: 1;
                }
                actions {
                    default apply: "~A~pply";
                    action preview: "~P~review";
                    cancel cancel: "~C~ancel";
                }
            }
            "#,
        )
        .expect("grouped text spec parses");

        assert_eq!(spec.title(), "Settings");
        assert_eq!(spec.field_specs().len(), 4);
        assert_eq!(spec.field_specs()[0].key(), "name");
        assert_eq!(spec.action_specs().len(), 3);
        assert_eq!(spec.action_specs()[1].action_key(), Some("preview"));

        let form = spec.build().expect("grouped text spec builds");
        let mut root = Root::new(Rect::new(0, 0, 74, 26));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(
            form.action("apply").map(FormAction::role),
            Some(ButtonRole::Default)
        );
    }

    #[test]
    fn text_form_spec_parser_defaults_simple_fields_without_initial_values() {
        let spec = parse_form_spec(
            r#"
            form "Settings" {
                fields {
                    text name: "~N~ame", required;
                    integer age: "~A~ge", range: 0..120;
                    checkbox logs: "~L~ogs";
                }
            }
            "#,
        )
        .expect("defaulted simple fields parse");
        let form = spec.build().expect("defaulted spec builds");
        let mut root = Root::new(Rect::new(0, 0, 74, 22));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some(""));
        assert_eq!(values.get_i64("age").expect("age parses"), Some(0));
        assert_eq!(values.get_bool("logs"), Some(false));
    }

    #[test]
    fn text_form_spec_parser_accepts_trailing_commas() {
        let spec = parse_form_spec(
            r#"
            form "Settings" {
                fields {
                    text name: "~N~ame" = "Ada", required, max_len: 40,;
                    select theme: "~T~heme" = ["Light", "Dark",], selected: 1,;
                }
                actions {
                    default apply: "~A~pply", width: 10,;
                    cancel cancel: "~C~ancel",;
                }
            }
            "#,
        )
        .expect("trailing commas parse");

        assert_eq!(spec.field_specs().len(), 2);
        assert_eq!(spec.action_specs().len(), 2);
        let form = spec.build().expect("trailing-comma spec builds");
        let mut root = Root::new(Rect::new(0, 0, 74, 22));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get("name"), Some("Ada"));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(
            form.action("apply").map(FormAction::role),
            Some(ButtonRole::Default)
        );
    }

    #[test]
    fn text_form_spec_parser_accepts_macro_style_option_arguments() {
        let spec = parse_form_spec(
            r#"
            form "Settings" {
                fields {
                    text name: "~N~ame" = "Ada", required, max_len(40), width(20);
                    integer age: "~A~ge" = 37, range(0, 120), width(6);
                    choice theme: "~T~heme" = ["Light", "Dark"], selected(1), height(2);
                    select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2), width(14);
                }
                actions {
                    default apply: "~A~pply", width(10);
                }
            }
            "#,
        )
        .expect("macro-style option arguments parse");

        let text = spec.field_spec("name").unwrap().control();
        assert!(text.required_value());
        assert_eq!(text.max_len_value(), Some(40));
        assert_eq!(text.width_value(), Some(20));

        let integer = spec.field_spec("age").unwrap().control();
        assert_eq!(integer.range_value(), Some((0, 120)));
        assert_eq!(integer.width_value(), Some(6));

        let choice = spec.field_spec("theme").unwrap().control();
        assert_eq!(choice.selected_value(), Some(1));
        assert_eq!(choice.height_value(), Some(2));

        let select = spec.field_spec("mode").unwrap().control();
        assert_eq!(select.selected_value(), Some(2));
        assert_eq!(select.width_value(), Some(14));

        assert_eq!(spec.action_spec("apply").unwrap().width_value(), Some(10));
    }

    #[test]
    fn text_form_spec_parser_rejects_wrong_rows_inside_groups() {
        let error = parse_form_spec(
            r#"
            form "Bad" {
                fields {
                    default ok: "~O~K";
                }
            }
            "#,
        )
        .expect_err("action row is not a field");

        assert_eq!(error.line(), 4);
        assert!(error.message().contains("expected field kind"));
    }

    #[test]
    fn text_form_spec_parser_uses_regular_spec_validation() {
        let error = parse_form_spec(
            r#"
            form "Bad" {
                select theme: "~T~heme" = ["Light"], selected: 2;
            }
            "#,
        )
        .expect_err("bad selected index is rejected");

        assert!(error.message().contains("invalid form specification"));
        assert!(error.message().contains("selected index 2 is out of range"));
    }

    #[test]
    fn text_form_spec_parser_reports_syntax_locations() {
        let error = parse_form_spec(
            r#"
            form "Bad" {
                text name "~N~ame" = "Ada";
            }
            "#,
        )
        .expect_err("missing colon is rejected");

        assert_eq!(error.line(), 3);
        assert_eq!(error.column(), 27);
        assert!(error.message().contains("expected `:`"));
    }

    #[test]
    fn form_spec_implements_from_str_for_text_dsl() {
        let spec = r#"
            form Profile {
                text name: "~N~ame" = "Ada";
                button: "~C~lose";
            }
        "#
        .parse::<FormSpec>()
        .expect("text spec parses via FromStr");

        assert_eq!(spec.title(), "Profile");
        assert_eq!(spec.field_specs()[0].key(), "name");
        assert_eq!(spec.action_specs()[0].action_key(), None);
    }

    #[test]
    fn load_form_spec_reads_and_parses_text_dsl_files() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-load-form-spec-{}-{}.fvui",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        std::fs::write(
            &path,
            r#"
            form Profile {
                text name: "~N~ame" = "Ada";
                default save: "~S~ave";
            }
            "#,
        )
        .expect("test form file is written");

        let spec = load_form_spec(&path).expect("form file loads");
        let _ = std::fs::remove_file(&path);

        assert_eq!(spec.title(), "Profile");
        assert_eq!(spec.field_specs()[0].key(), "name");
        assert_eq!(spec.action_specs()[0].action_key(), Some("save"));
    }

    #[test]
    fn text_ui_spec_parser_builds_ui_specs_with_form_nodes() {
        let spec = parse_ui_spec(
            r#"
            ui {
                form "Profile" {
                    fields {
                        text name: "~N~ame" = "Ada";
                        checkbox logs: "~L~ogs" = true;
                    }
                    actions {
                        default save: "~S~ave";
                    }
                }
                form "Preferences" {
                    fields {
                        select theme: "~T~heme" = ["Light", "Dark"], selected(1);
                    }
                    actions {
                        cancel close: "~C~lose";
                    }
                }
            }
            "#,
        )
        .expect("UI spec parses");

        assert_eq!(spec.len(), 2);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Form);
        assert_eq!(
            spec.node_specs()[0]
                .form_spec()
                .expect("first node is a form")
                .title(),
            "Profile"
        );
        assert_eq!(
            spec.node_specs()[1]
                .form_spec()
                .expect("second node is a form")
                .field_spec("theme")
                .expect("theme field exists")
                .control()
                .selected_value(),
            Some(1)
        );

        let widgets = spec.clone().build().expect("UI spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::Dialog(_)));
        assert!(matches!(widgets[1], WidgetNode::Dialog(_)));

        let mut root = Root::new(Rect::new(0, 0, 80, 28));
        spec.build_into_root(&mut root)
            .expect("UI spec builds into root");
    }

    #[test]
    fn text_ui_spec_parser_builds_window_nodes_with_nested_forms() {
        let spec = parse_ui_spec(
            r#"
            ui {
                window "Workspace" {
                    id: 657;
                    help_ctx: 9;
                    form "Profile" {
                        fields {
                            text name: "~N~ame" = "Ada", required;
                        }
                        actions {
                            default save: "~S~ave";
                        }
                    }
                }
            }
            "#,
        )
        .expect("window UI spec parses");

        assert_eq!(spec.len(), 1);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Window);
        let window = spec.node_specs()[0]
            .window_spec()
            .expect("root node is a window");
        assert_eq!(window.title(), "Workspace");
        assert_eq!(window.id_hint(), Some(WidgetId::new(657)));
        assert_eq!(window.help_context(), 9);
        assert_eq!(
            window.node_specs()[0]
                .form_spec()
                .expect("child node is a form")
                .title(),
            "Profile"
        );
        assert_eq!(
            spec.state_schema()
                .map(|field| {
                    (
                        field.node_index(),
                        field.node_kind(),
                        field.form_title(),
                        field.key(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Window, "Profile", "name")]
        );

        let widgets = spec.build().expect("window UI spec builds");
        assert_eq!(widgets.len(), 1);
        assert!(matches!(widgets[0], WidgetNode::Window(_)));
    }

    #[test]
    fn text_ui_spec_parser_builds_text_nodes() {
        let spec = parse_ui_spec(
            r#"
            ui {
                text "Welcome";
                window "Workspace" {
                    text "Edit the profile fields below.";
                    form "Profile" {
                        text name: "~N~ame" = "Ada";
                    }
                }
            }
            "#,
        )
        .expect("text UI spec parses");

        assert_eq!(spec.len(), 2);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Text);
        assert_eq!(
            spec.node_specs()[0]
                .text_spec()
                .expect("root node is text")
                .text(),
            "Welcome"
        );
        let window = spec.node_specs()[1]
            .window_spec()
            .expect("second node is a window");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Text);
        assert_eq!(
            window.node_specs()[0]
                .text_spec()
                .expect("first window child is text")
                .text(),
            "Edit the profile fields below."
        );
        assert_eq!(
            spec.state_schema()
                .map(|field| field.key())
                .collect::<Vec<_>>(),
            vec!["name"]
        );

        let widgets = spec.build().expect("text UI spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn text_ui_spec_parser_builds_section_nodes() {
        let spec = parse_ui_spec(
            r#"
            ui {
                section "Profile" {
                    id: 662;
                    text "Edit profile data";
                    form "Details" {
                        text name: "~N~ame" = "Ada";
                    }
                }
                window "Workspace" {
                    section "Preferences" {
                        form "Settings" {
                            checkbox logs: "~L~ogs" = true;
                        }
                    }
                }
            }
            "#,
        )
        .expect("section UI spec parses");

        assert_eq!(spec.len(), 2);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Section);
        let section = spec.node_specs()[0]
            .section_spec()
            .expect("first node is a section");
        assert_eq!(section.title(), "Profile");
        assert_eq!(section.id_hint(), Some(WidgetId::new(662)));
        assert_eq!(section.node_specs()[0].kind(), UiNodeKind::Text);

        let window = spec.node_specs()[1]
            .window_spec()
            .expect("second node is a window");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Section);
        assert_eq!(
            spec.state_schema()
                .map(|field| (field.node_kind(), field.form_title(), field.key()))
                .collect::<Vec<_>>(),
            vec![
                (UiNodeKind::Section, "Details", "name"),
                (UiNodeKind::Window, "Settings", "logs"),
            ]
        );

        let widgets = spec.build().expect("section UI spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::Window(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn text_ui_spec_parser_builds_tabs_nodes() {
        let spec = parse_ui_spec(
            r#"
            ui {
                tabs {
                    id: 665;
                    help_ctx: 11;
                    render_mode: compact;
                    page "~G~eneral" {
                        shortcut: "g";
                        text "Edit profile data";
                        form "Profile" {
                            text name: "~N~ame" = "Ada";
                        }
                    }
                    page "~A~dvanced" {
                        disabled: true;
                        text "Not available";
                    }
                }
                window "Workspace" {
                    tabs {
                        page "~O~ptions" {
                            form "Options" {
                                checkbox logs: "~L~ogs" = true;
                            }
                        }
                    }
                }
            }
            "#,
        )
        .expect("tabs UI spec parses");

        assert_eq!(spec.len(), 2);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Tabs);
        let tabs = spec.node_specs()[0]
            .tabs_spec()
            .expect("first node is tabs");
        assert_eq!(tabs.id_hint(), Some(WidgetId::new(665)));
        assert_eq!(tabs.help_context(), 11);
        assert_eq!(tabs.render_mode_hint(), TabRenderMode::Compact);
        assert_eq!(tabs.page_specs()[0].title(), "~G~eneral");
        assert_eq!(tabs.page_specs()[0].shortcut_hint(), Some('g'));
        assert!(tabs.page_specs()[1].disabled_hint());

        let window = spec.node_specs()[1]
            .window_spec()
            .expect("second node is a window");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Tabs);
        assert_eq!(
            spec.state_schema()
                .map(|field| (field.node_kind(), field.form_title(), field.key()))
                .collect::<Vec<_>>(),
            vec![
                (UiNodeKind::Tabs, "Profile", "name"),
                (UiNodeKind::Window, "Options", "logs"),
            ]
        );

        let widgets = spec.build().expect("tabs UI spec builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::Tab(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn text_ui_spec_parser_builds_component_instance_nodes() {
        let spec = parse_ui_spec(
            r#"
            ui {
                component ProfileView {
                    name: "Ada";
                    logs: true;
                    theme: 2;
                }
                window "Workspace" {
                    component ProfileView {
                        name: "Grace";
                    }
                }
            }
            "#,
        )
        .expect("component instance UI spec parses");

        assert_eq!(spec.len(), 2);
        assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Component);
        let root_component = spec
            .schema()
            .component_schema(0)
            .expect("root component node exists");
        assert_eq!(root_component.name(), "ProfileView");
        assert_eq!(
            root_component
                .property_schema()
                .map(|property| (
                    property.name(),
                    property.value_kind(),
                    property.value_text()
                ))
                .collect::<Vec<_>>(),
            vec![
                ("name", UiPropertyValueKind::String, "Ada"),
                ("logs", UiPropertyValueKind::Bool, "true"),
                ("theme", UiPropertyValueKind::Integer, "2"),
            ]
        );
        let window = spec.node_specs()[1]
            .window_spec()
            .expect("second node is a window");
        assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Component);
        assert_eq!(
            window.node_specs()[0]
                .component_spec()
                .expect("window child is a component")
                .property_assignment("name")
                .expect("name assignment exists")
                .value()
                .value(),
            "Grace"
        );
        assert_eq!(
            spec.build().unwrap_err(),
            UiSpecError::UnresolvedComponent {
                index: 0,
                name: "ProfileView".to_string()
            }
        );
    }

    #[test]
    fn text_component_parser_builds_named_components() {
        let component = parse_component_spec(
            r#"
            component ProfileView {
                property string name = "Ada";
                property bool logs = true;
                property usize theme = 2;
                text "Edit profile data";
                window "Workspace" {
                    form "Profile" {
                        text name: "~N~ame" = "Ada";
                        default save: "~S~ave";
                    }
                }
            }
            "#,
        )
        .expect("component spec parses");

        assert_eq!(component.name(), "ProfileView");
        assert_eq!(
            component
                .schema()
                .property_schema()
                .map(|property| (
                    property.name(),
                    property.state_type(),
                    property.default_value()
                ))
                .collect::<Vec<_>>(),
            vec![
                ("name", FormStateType::String, Some("Ada")),
                ("logs", FormStateType::Bool, Some("true")),
                ("theme", FormStateType::Usize, Some("2")),
            ]
        );
        assert_eq!(component.initial_state().get("name"), Some("Ada"));
        assert_eq!(component.len(), 2);
        assert_eq!(
            component
                .node_schema()
                .map(|node| (node.index(), node.kind()))
                .collect::<Vec<_>>(),
            vec![(0, UiNodeKind::Text), (1, UiNodeKind::Window)]
        );
        assert_eq!(
            component
                .state_schema()
                .map(|field| (field.node_kind(), field.form_title(), field.key()))
                .collect::<Vec<_>>(),
            vec![(UiNodeKind::Window, "Profile", "name")]
        );
        assert_eq!(
            component
                .action_schema()
                .map(|action| (action.node_kind(), action.form_title(), action.key()))
                .collect::<Vec<_>>(),
            vec![(UiNodeKind::Window, "Profile", "save")]
        );

        let widgets = component.build().expect("component builds");
        assert_eq!(widgets.len(), 2);
        assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
        assert!(matches!(widgets[1], WidgetNode::Window(_)));
    }

    #[test]
    fn text_component_parser_rejects_duplicate_properties() {
        let error = parse_component_spec(
            r#"
            component Bad {
                property string name;
                property bool name = true;
            }
            "#,
        )
        .expect_err("duplicate component property is rejected");

        assert!(error.message().contains("duplicate component property"));
        assert!(error.message().contains("name"));
    }

    #[test]
    fn component_spec_implements_from_str_and_loads_from_text_files() {
        let component = r#"
            component ProfileView {
                property string name = "Ada";
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
        "#
        .parse::<UiComponentSpec>()
        .expect("component parses via FromStr");
        assert_eq!(component.name(), "ProfileView");
        assert_eq!(
            component.property_spec("name").unwrap().default_value(),
            Some("Ada")
        );
        assert_eq!(component.len(), 1);

        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-load-component-spec-{}-{}.fvui",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        std::fs::write(
            &path,
            r#"
            component ProfileView {
                property string name = "Ada";
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
            "#,
        )
        .expect("test component file is written");

        let loaded = load_component_spec(&path).expect("component file loads");
        let _ = std::fs::remove_file(&path);

        assert_eq!(loaded.name(), "ProfileView");
        assert_eq!(
            loaded
                .schema()
                .property("name")
                .expect("name property exists")
                .default_value(),
            Some("Ada")
        );
        assert_eq!(
            loaded.node_specs()[0]
                .form_spec()
                .expect("component child is a form")
                .title(),
            "Profile"
        );
    }

    #[test]
    fn text_ui_spec_parser_uses_indexed_ui_validation() {
        let error = parse_ui_spec(
            r#"
            ui {
                form "Ok" {
                    text name: "~N~ame";
                }
                form "Bad" {
                    text name: "~N~ame";
                    text name: "~O~ther";
                }
            }
            "#,
        )
        .expect_err("duplicate field in nested form is rejected");

        assert!(error.message().contains("invalid UI specification"));
        assert!(error.message().contains("invalid form node at index 1"));
        assert!(error.message().contains("duplicate field key"));
    }

    #[test]
    fn text_ui_spec_parser_uses_nested_window_validation() {
        let error = parse_ui_spec(
            r#"
            ui {
                window "Workspace" {
                    form "Ok" {
                        text name: "~N~ame";
                    }
                    form "Bad" {
                        text name: "~N~ame";
                        text name: "~O~ther";
                    }
                }
            }
            "#,
        )
        .expect_err("duplicate field in nested window form is rejected");

        assert!(error.message().contains("invalid UI specification"));
        assert!(error.message().contains("invalid window node at index 0"));
        assert!(error.message().contains("invalid form node at index 1"));
        assert!(error.message().contains("duplicate field key"));
    }

    #[test]
    fn text_ui_spec_parser_rejects_unknown_ui_nodes() {
        let error = parse_ui_spec(
            r#"
            ui {
                label "Nope";
            }
            "#,
        )
        .expect_err("unknown UI node is rejected");

        assert_eq!(error.line(), 3);
        assert!(error.message().contains("unknown UI node `label`"));

        let error = parse_ui_spec(
            r#"
            ui {
                window "Workspace" {
                    label: "Nope";
                }
            }
            "#,
        )
        .expect_err("unknown window statement is rejected");

        assert_eq!(error.line(), 4);
        assert!(error.message().contains("unknown window statement `label`"));
    }

    #[test]
    fn ui_spec_implements_from_str_and_loads_from_text_files() {
        let spec = r#"
            ui {
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
        "#
        .parse::<UiSpec>()
        .expect("UI spec parses via FromStr");
        assert_eq!(spec.len(), 1);

        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-load-ui-spec-{}-{}.fvui",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        std::fs::write(
            &path,
            r#"
            ui {
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
            "#,
        )
        .expect("test UI file is written");

        let loaded = load_ui_spec(&path).expect("UI file loads");
        let _ = std::fs::remove_file(&path);

        assert_eq!(loaded.len(), 1);
        assert_eq!(
            loaded.node_specs()[0]
                .form_spec()
                .expect("loaded node is a form")
                .title(),
            "Profile"
        );
    }

    #[test]
    fn keyed_field_widget_ids_are_stable_when_reordered() {
        let first = dialog("User")
            .id(WidgetId::new(650))
            .form()
            .keyed_field("name", "~N~ame", input())
            .keyed_field("city", "~C~ity", input())
            .build();
        let second = dialog("User")
            .id(WidgetId::new(650))
            .form()
            .keyed_field("city", "~C~ity", input())
            .keyed_field("name", "~N~ame", input())
            .build();

        let first_name = first.field("name").expect("first name");
        let second_name = second.field("name").expect("second name");
        assert_eq!(first_name.input_id(), second_name.input_id());
        assert_eq!(first_name.label_id(), second_name.label_id());
        assert_ne!(first.field_input_id("name"), first.field_input_id("city"));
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
    fn action_buttons_expose_semantic_handles() {
        let form = dialog("Actions")
            .id(WidgetId::new(850))
            .form()
            .button(button("~P~review").action("preview"))
            .button(button("~C~ancel").cancel().action("cancel"))
            .build();
        let reordered = dialog("Actions")
            .id(WidgetId::new(850))
            .form()
            .button(button("~C~ancel").cancel().action("cancel"))
            .button(button("~P~review").action("preview"))
            .build();

        let preview = form.action("preview").expect("preview action");
        assert_eq!(preview.key(), "preview");
        assert_eq!(preview.label(), "~P~review");
        assert_ne!(preview.command(), CM_OK);
        assert_ne!(preview.command(), CM_CANCEL);
        assert_eq!(preview.role(), ButtonRole::Normal);
        assert_eq!(
            form.action_for_command(preview.command())
                .map(FormAction::key),
            Some("preview")
        );
        let reordered_preview = reordered.action("preview").expect("reordered preview");
        assert_eq!(preview.button_id(), reordered_preview.button_id());
        assert_eq!(preview.command(), reordered_preview.command());

        let cancel = form.action("cancel").expect("cancel action");
        assert_eq!(cancel.command(), CM_CANCEL);
        assert_eq!(cancel.role(), ButtonRole::Cancel);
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
    fn checkbox_fields_render_and_collect_boolean_values() {
        let form = dialog("Settings")
            .id(WidgetId::new(1_000))
            .form()
            .checkbox_field("logs", "~L~ogs", checkbox(true))
            .checkbox_field("debug", "~D~ebug", checkbox(false))
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());

        let text = rendered_text(&root);
        let values = form.values_from_root(&root);
        assert!(text.contains("[X] Logs"));
        assert!(text.contains("[ ] Debug"));
        assert_eq!(values.get_bool("logs"), Some(true));
        assert_eq!(values.get_bool("debug"), Some(false));
        assert_eq!(
            values
                .fields()
                .iter()
                .find(|field| field.key() == Some("logs"))
                .map(FormFieldValue::kind),
            Some(FormFieldKind::Bool)
        );
    }

    #[test]
    fn bound_checkbox_fields_read_initial_state_and_apply_back() {
        let mut state = FormState::new();
        state.set_bool("logs", true);
        let form = dialog("Settings")
            .id(WidgetId::new(1_010))
            .form()
            .bound_checkbox_field("logs", "~L~ogs", checkbox(false), &state)
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get_bool("logs"), Some(true));
        state.set_bool("logs", false);
        assert!(values.apply_to_state(&mut state));
        assert_eq!(state.get_bool("logs"), Some(true));
    }

    #[test]
    fn choice_fields_render_and_collect_selected_index() {
        let form = dialog("Settings")
            .id(WidgetId::new(1_020))
            .form()
            .choice_field(
                "theme",
                "~T~heme",
                choice(["~L~ight", "~D~ark", "~S~ystem"]).selected(1),
            )
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());

        let text = rendered_text(&root);
        let values = form.values_from_root(&root);
        assert!(text.contains("(*) Dark"));
        assert!(text.contains("( ) Light"));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(
            values
                .fields()
                .iter()
                .find(|field| field.key() == Some("theme"))
                .map(FormFieldValue::kind),
            Some(FormFieldKind::Choice)
        );
    }

    #[test]
    fn bound_choice_fields_read_initial_state_and_apply_back() {
        let mut state = FormState::new();
        state.set_usize("theme", 2);
        let form = dialog("Settings")
            .id(WidgetId::new(1_030))
            .form()
            .bound_choice_field(
                "theme",
                "~T~heme",
                choice(["~L~ight", "~D~ark", "~S~ystem"]),
                &state,
            )
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(2));
        state.set_usize("theme", 0);
        assert!(values.apply_to_state(&mut state));
        assert_eq!(state.get_usize("theme").expect("state parses"), Some(2));
    }

    #[test]
    fn select_fields_render_and_collect_selected_index() {
        let form = dialog("Settings")
            .id(WidgetId::new(1_040))
            .form()
            .select_field(
                "theme",
                "~T~heme",
                select(["Light", "Dark", "System"]).selected(1),
            )
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());

        let text = rendered_text(&root);
        let values = form.values_from_root(&root);
        assert!(text.contains("Dark"));
        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
        assert_eq!(
            values
                .fields()
                .iter()
                .find(|field| field.key() == Some("theme"))
                .map(FormFieldValue::kind),
            Some(FormFieldKind::Select)
        );
    }

    #[test]
    fn bound_select_fields_read_initial_state_and_apply_back() {
        let mut state = FormState::new();
        state.set_usize("theme", 2);
        let form = dialog("Settings")
            .id(WidgetId::new(1_050))
            .form()
            .bound_select_field(
                "theme",
                "~T~heme",
                select(["Light", "Dark", "System"]),
                &state,
            )
            .build();
        let mut root = Root::new(Rect::new(0, 0, 60, 18));
        root.push_child(form.clone().into());
        let values = form.values_from_root(&root);

        assert_eq!(values.get_usize("theme").expect("theme parses"), Some(2));
        state.set_usize("theme", 0);
        assert!(values.apply_to_state(&mut state));
        assert_eq!(state.get_usize("theme").expect("state parses"), Some(2));
    }

    #[test]
    fn form_result_can_apply_only_when_accepted() {
        let values = FormValues::collect(
            &[FormField {
                key: Some("name".to_string()),
                label: "~N~ame".to_string(),
                label_id: WidgetId::new(1),
                input_id: WidgetId::new(2),
                kind: FormFieldKind::Text,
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
    fn form_result_exposes_semantic_action_metadata() {
        let form = dialog("Actions")
            .form()
            .button(button("~P~review").action("preview"))
            .button(button("~C~ancel").cancel().action("cancel"))
            .build();
        let preview = form.action("preview").expect("preview action");
        let action_result = FormActionResult::from_action(preview);
        let result = FormDialogResult::new_with_action_result(
            Some(preview.command()),
            Some(action_result.clone()),
            FormValues::default(),
        );

        assert_eq!(action_result.key(), "preview");
        assert_eq!(action_result.label_value(), Some("~P~review"));
        assert_eq!(action_result.command_value(), Some(preview.command()));
        assert_eq!(action_result.role_value(), Some(ButtonRole::Normal));
        assert_eq!(result.action_key(), Some("preview"));
        assert_eq!(result.action(), Some(&action_result));
        assert!(result.is_action("preview"));

        let spec = form_spec("Actions").actions([
            FormActionSpec::action("preview", "~P~review").command(CM_HELP),
            FormActionSpec::action("cancel", "~C~ancel").cancel(),
        ]);
        let key_only = FormDialogResult::new_with_action(
            Some(CM_HELP),
            Some("preview".to_string()),
            FormValues::default(),
        );
        let binding = key_only
            .action_binding(spec.schema())
            .expect("schema resolves action result");
        assert_eq!(binding.key(), "preview");
        assert_eq!(binding.label(), "~P~review");
        assert_eq!(binding.role(), ButtonRole::Normal);
        assert_eq!(binding.command_hint(), Some(CM_HELP));
    }

    #[test]
    fn form_values_required_accessors_report_typed_errors() {
        let mut values = FormValues::default();
        values.keyed.insert("name".to_string(), "Ada".to_string());
        values.keyed.insert("age".to_string(), "37".to_string());
        values.keyed.insert("logs".to_string(), "true".to_string());
        values.keyed.insert("theme".to_string(), "2".to_string());
        values
            .keyed
            .insert("bad_number".to_string(), "oops".to_string());
        values
            .keyed
            .insert("bad_bool".to_string(), "yes".to_string());

        assert_eq!(values.require("name").expect("name exists"), "Ada");
        assert_eq!(values.require_string("name").expect("name exists"), "Ada");
        assert_eq!(values.require_i64("age").expect("age parses"), 37);
        assert_eq!(values.require_usize("theme").expect("theme parses"), 2);
        assert!(values.require_bool("logs").expect("logs parses"));
        assert_eq!(
            values.require("missing").expect_err("missing is reported"),
            FormDataError::missing_key("missing")
        );
        assert_eq!(
            values
                .require_i64("bad_number")
                .expect_err("bad integer is reported")
                .message(),
            "invalid form value for `bad_number`: invalid digit found in string"
        );
        assert_eq!(
            values
                .require_bool("bad_bool")
                .expect_err("bad bool is reported")
                .message(),
            "invalid form value for `bad_bool`: expected true or false"
        );

        let result = FormDialogResult::new(Some(CM_OK), values);
        assert_eq!(result.require_value("name").expect("name exists"), "Ada");
        assert_eq!(
            result.require_value_string("name").expect("name exists"),
            "Ada"
        );
        assert_eq!(result.require_value_i64("age").expect("age parses"), 37);
        assert_eq!(
            result.require_value_usize("theme").expect("theme parses"),
            2
        );
        assert!(result.require_value_bool("logs").expect("logs parses"));
        assert_eq!(
            result
                .require_value("missing")
                .expect_err("missing is reported"),
            FormDataError::missing_key("missing")
        );
        assert_eq!(
            result
                .require_value_i64("bad_number")
                .expect_err("bad integer is reported")
                .message(),
            "invalid form value for `bad_number`: invalid digit found in string"
        );
        assert_eq!(
            result
                .require_value_bool("bad_bool")
                .expect_err("bad bool is reported")
                .message(),
            "invalid form value for `bad_bool`: expected true or false"
        );
    }

    #[test]
    fn form_state_implements_form_data_adapter() {
        let mut data = FormState::from_pairs([("name", "Old")]);
        let mut state = data.to_form_state();

        state.set("name", "Ada");
        state.set_bool("logs", true);
        data.update_from_form_state(&state)
            .expect("form state update is infallible");

        assert_eq!(data.get("name"), Some("Ada"));
        assert_eq!(data.get_bool("logs"), Some(true));
    }

    #[test]
    fn form_data_error_reports_missing_and_invalid_values() {
        let missing = FormDataError::missing_key("name");
        let invalid = FormDataError::invalid_value("age", "not a number");

        assert_eq!(missing.message(), "missing form value `name`");
        assert_eq!(
            invalid.to_string(),
            "invalid form value for `age`: not a number"
        );
    }

    #[test]
    fn form_state_required_accessors_report_typed_adapter_errors() {
        let state = FormState::from_pairs([
            ("name", "Ada"),
            ("age", "37"),
            ("logs", "true"),
            ("theme", "2"),
            ("bad_number", "oops"),
            ("bad_bool", "yes"),
        ]);

        assert_eq!(state.require("name").expect("name exists"), "Ada");
        assert_eq!(state.require_string("name").expect("name exists"), "Ada");
        assert_eq!(state.require_i64("age").expect("age parses"), 37);
        assert_eq!(state.require_usize("theme").expect("theme parses"), 2);
        assert!(state.require_bool("logs").expect("logs parses"));

        assert_eq!(
            state.require("missing").expect_err("missing is reported"),
            FormDataError::missing_key("missing")
        );
        assert_eq!(
            state
                .require_i64("bad_number")
                .expect_err("bad integer is reported")
                .message(),
            "invalid form value for `bad_number`: invalid digit found in string"
        );
        assert_eq!(
            state
                .require_bool("bad_bool")
                .expect_err("bad bool is reported")
                .message(),
            "invalid form value for `bad_bool`: expected true or false"
        );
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

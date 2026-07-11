/// Builds a semantic UI specification with a small Rust macro DSL.
///
/// The macro emits [`crate::declarative::UiSpec`] data, not retained widgets.
/// Each nested `form` block reuses the [`crate::form_spec!`] grammar so the
/// Rust macro and text DSL stay aligned as the UI root grows.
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
    ($nodes:ident; child { options: $options:expr, node: { $($child:tt)* } } $(,)? $($rest:tt)*) => {
        compile_error!("`child` is valid only inside a retained layout; use the layout's `children` builder for explicit options");
    };
    ($nodes:ident; spacer { size: $size:expr $(,)? } $(,)? $($rest:tt)*) => {
        $nodes.push($crate::declarative::fixed_spacer($size));
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    ($nodes:ident; spacer { weight: $weight:expr $(,)? } $(,)? $($rest:tt)*) => {
        $nodes.push($crate::declarative::weighted_spacer($weight));
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    ($nodes:ident; spacer { minimum: $minimum:expr, weight: $weight:expr $(,)? } $(,)? $($rest:tt)*) => {
        $nodes.push($crate::declarative::weighted_spacer_min($minimum, $weight));
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        grid {
            columns: $columns:expr,
            $(id: $id:expr,)?
            $(gap: $gap:expr,)?
            $(padding: $padding:expr,)?
            $(align: $align:expr,)?
            nodes: { $($children:tt)* }
            $(,)?
        }
        $(,)?
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_layout_node! {
            direction: $crate::declarative::UiLayoutDirection::Grid { columns: $columns },
            $(id: $id,)?
            $(gap: $gap,)?
            $(padding: $padding,)?
            $(align: $align,)?
            nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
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
        column {
            $(id: $id:expr,)?
            $(gap: $gap:expr,)?
            $(padding: $padding:expr,)?
            $(align: $align:expr,)?
            nodes: { $($children:tt)* }
            $(,)?
        }
        ,
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_layout_node! {
            direction: $crate::declarative::UiLayoutDirection::Column,
            $(id: $id,)?
            $(gap: $gap,)?
            $(padding: $padding,)?
            $(align: $align,)?
            nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        column {
            $(id: $id:expr,)?
            $(gap: $gap:expr,)?
            $(padding: $padding:expr,)?
            $(align: $align:expr,)?
            nodes: { $($children:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_layout_node! {
            direction: $crate::declarative::UiLayoutDirection::Column,
            $(id: $id,)?
            $(gap: $gap,)?
            $(padding: $padding,)?
            $(align: $align,)?
            nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        row {
            $(id: $id:expr,)?
            $(gap: $gap:expr,)?
            $(padding: $padding:expr,)?
            $(align: $align:expr,)?
            nodes: { $($children:tt)* }
            $(,)?
        }
        ,
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_layout_node! {
            direction: $crate::declarative::UiLayoutDirection::Row,
            $(id: $id,)?
            $(gap: $gap,)?
            $(padding: $padding,)?
            $(align: $align,)?
            nodes: { $($children)* }
        });
        $crate::__fvision_ui_spec_push_nodes!($nodes; $($rest)*);
    };
    (
        $nodes:ident;
        row {
            $(id: $id:expr,)?
            $(gap: $gap:expr,)?
            $(padding: $padding:expr,)?
            $(align: $align:expr,)?
            nodes: { $($children:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_layout_node! {
            direction: $crate::declarative::UiLayoutDirection::Row,
            $(id: $id,)?
            $(gap: $gap,)?
            $(padding: $padding,)?
            $(align: $align,)?
            nodes: { $($children)* }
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
            $(help_ctx: $help_ctx:expr,)?
            $(render_mode: $render_mode:expr,)?
            pages: { $($pages:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_tabs_node! {
            $(id: $id,)?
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
            $(, width: $width:expr)?
            $(, height: $height:expr)?
            $(, viewport_margin: $viewport_margin:expr)?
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
            $(, width: $width)?
            $(, height: $height)?
            $(, viewport_margin: $viewport_margin)?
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
            $(, width: $width:expr)?
            $(, height: $height:expr)?
            $(, viewport_margin: $viewport_margin:expr)?
            $(, help_ctx: $help_ctx:expr)?
            , nodes: { $($children:tt)* }
            $(,)?
        }
        $($rest:tt)*
    ) => {
        $nodes.push($crate::__fvision_ui_spec_window_node! {
            title: $title
            $(, id: $id)?
            $(, width: $width)?
            $(, height: $height)?
            $(, viewport_margin: $viewport_margin)?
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
macro_rules! __fvision_ui_spec_layout_node {
    (
        direction: $direction:expr,
        $(id: $id:expr,)?
        $(gap: $gap:expr,)?
        $(padding: $padding:expr,)?
        $(align: $align:expr,)?
        nodes: { $($children:tt)* }
    ) => {{
        #[allow(clippy::vec_init_then_push)]
        {
            let layout = $crate::declarative::UiLayoutSpec::new($direction)
                    $(.id($id))?
                    $(.gap($gap))?
                    $(.padding($padding))?
                    $(.align($align))?;
            $crate::declarative::UiNodeSpec::layout(
                $crate::__fvision_ui_spec_layout_children!(layout; $($children)*)
            )
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_layout_children {
    ($layout:ident;) => { $layout };
    ($layout:ident; child { options: $options:expr, node: { $($child:tt)* } } $(,)? $($rest:tt)*) => {{
        let mut child_nodes = ::std::vec::Vec::new();
        $crate::__fvision_ui_spec_push_nodes!(child_nodes; $($child)*);
        let mut next = $layout;
        for child in child_nodes {
            next = next.constrained_node(child, $options);
        }
        $crate::__fvision_ui_spec_layout_children!(next; $($rest)*)
    }};
    ($layout:ident; $($rest:tt)+) => {{
        let mut children = ::std::vec::Vec::new();
        $crate::__fvision_ui_spec_push_nodes!(children; $($rest)+);
        $layout.nodes(children)
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fvision_ui_spec_tabs_node {
    (
        $(id: $id:expr,)?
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
        $(, width: $width:expr)?
        $(, height: $height:expr)?
        $(, viewport_margin: $viewport_margin:expr)?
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
                    $(.width_policy($width))?
                    $(.height_policy($height))?
                    $(.viewport_margin($viewport_margin))?
                    $(.help_ctx($help_ctx))?
                    .nodes(children),
            )
        }
    }};
}

/// Builds a validated-data form specification with a small Rust macro DSL.
///
/// The macro emits [`crate::declarative::FormSpec`] data, not widgets. That
/// keeps this layer useful as a prototype for future proc macros or text
/// parsers while all validation and widget construction still flow through the
/// normal declarative pipeline.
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
        $(, width: $width:expr)?
        $(, height: $height:expr)?
        $(, viewport_margin: $viewport_margin:expr)?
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
                $(.width_policy($width))?
                $(.height_policy($height))?
                $(.viewport_margin($viewport_margin))?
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

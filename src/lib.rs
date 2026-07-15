//! `fvision` is a portable text UI toolkit inspired by Free Vision.
//!
//! The crate is intentionally starting as a single library crate with internal
//! module boundaries. This keeps the public integration story simple for
//! clients while letting the internals evolve as the architecture solidifies.
//!
//! # Public API path
//!
//! The primary declarative source format is the portable `.fvui` 1.0 language.
//! `examples/minimal_declarative.rs` mounts a self-contained document with
//! [`Application::push_fvui_text`], while `examples/fvui_file.rs` loads a
//! standalone file. The `examples/fvui_build` workspace package translates an
//! external file into Rust from `build.rs` and includes it with
//! [`include_fvui!`]. Rust-native semantic builders and macros remain convenient
//! for programmatic construction; `examples/declarative_form.rs` demonstrates
//! their typed [`declarative::FormData`] flow.
//!
//! The retained widget API is constraint-based as well: application code
//! composes [`widgets::BorderBox::row`], [`widgets::BorderBox::column`], and
//! [`widgets::BorderBox::grid`] containers, while controls are constructed
//! without coordinates. Final rectangles are assigned by measure/arrange.
//! Responsive [`widgets::Dialog`] and [`widgets::Window`] shells use
//! [`core::AxisSizePolicy`] plus [`core::LayoutInsets`] to
//! adapt to terminal resize events. Exact child rectangles remain an internal
//! rendering result rather than a second public layout mode.
//!
//! Fixed gaps use [`widgets::BorderBox::push_fixed_spacer`]. Flexible gaps use
//! [`widgets::BorderBox::push_weighted_spacer`], allowing several spacers to share
//! surplus cells proportionally and deterministically.
//!
//! # Driver model
//!
//! The widget/runtime layer is device-agnostic. Applications render into a
//! retained [`Surface`] and consume normalized [`Event`] values, while host
//! integration happens through [`HostDriver`] for whole-host integrations or
//! separate [`InputDriver`] and [`OutputDriver`] traits when an application
//! wants to mix input and output implementations manually.
//!
//! This means a client can:
//! - use the built-in ANSI/VT terminal drivers for ordinary console programs
//! - plug in an emulator that draws an FV screen into a GUI window
//! - map the same UI onto an embedded character display and a few buttons
//! - bypass terminal detection entirely with custom [`InputDriver`] /
//!   [`OutputDriver`] implementations
//!
//! The built-in driver entry points are:
//! - [`AutoHostDriver`] as the platform-neutral default selected by
//!   [`AutoHostDriver::autodetect`]
//! - [`TerminalSessionOptions`] to configure the built-in platform driver
//!   session behavior used by [`Application::run`] and the standard helper
//!   flows, without affecting custom host integrations
//! - [`driver::MemoryDriver`] as a combined scripted host for tests
//! - [`driver::MemoryInputDriver`] / [`driver::MemoryOutputDriver`] for tests
//!   and scripted non-terminal hosts
//!
//! Lower-level built-in terminal drivers and diagnostic types such as
//! [`driver::AnsiTerminalDriver`], [`driver::TerminalDetection`],
//! [`driver::AutoHostDetection`], and [`driver::TerminalSessionPlan`] remain
//! available from the [`driver`] module without crowding the crate root or
//! prelude.
//!
//! [`Application::run_with_driver`] and
//! [`Application::run_until_command_with_driver`] are the main integration
//! points for custom hosts. The lower-level
//! [`Application::run_with_drivers`] and
//! [`Application::run_until_command_with_drivers`] remain available when input
//! and output should be supplied separately.
//! Special hosts, such as a true monochrome LCD with debounced microcontroller
//! buttons, should implement [`InputDriver`] and [`OutputDriver`] for their
//! hardware and combine them with [`DriverPair::new`].
//! Built-in terminal applications can tune session behavior once on
//! [`Application`] with [`Application::set_terminal_session_options`].
//! Convenience helper flows like [`Application::message_box`],
//! [`Application::input_box`], [`Application::timed_message_box`],
//! [`Application::file_dialog`], [`Application::list_dialog`],
//! [`Application::save_as`], and [`Application::select_dir`] mirror the
//! classic FV modal helpers on top of the retained tree.
//!
//! # Example
//!
//! The runnable example at `examples/minimal_declarative.rs` shows the primary
//! semantic/request-object style. `examples/custom_driver.rs` shows the smallest
//! useful custom host: it replays a fixed event sequence and records the final
//! rendered frame instead of talking to a real terminal.

#[path = "backend/mod.rs"]
pub mod driver;

pub mod app;
pub mod core;
pub mod declarative;
pub mod widgets;

/// Includes Rust modules emitted by `fvision-build` from external `.fvui`
/// entry files.
///
/// This macro must be invoked in a crate whose build script successfully ran
/// `fvision_build::compile` or `fvision_build::CompilerConfiguration::compile`.
/// Without that build step, Rust's `env!` diagnostic identifies the missing
/// `FVISION_FVUI_GENERATED` build variable.
#[macro_export]
macro_rules! include_fvui {
    () => {
        include!(env!("FVISION_FVUI_GENERATED"));
    };
}

/// Unstable implementation details referenced only by generated Rust.
#[doc(hidden)]
pub mod __private {
    /// Generated `.fvui` ABI version 1.
    pub mod fvui_codegen_v1 {
        pub use crate::Application;
        pub use crate::declarative::fvui::{
            ActionId, BinaryOperator, CompiledFvuiRequest, ComponentId, ControlTypeId,
            ExpressionOperation, ExpressionType, FvuiError, ModelId, MountedFvui, NormalizedAction,
            NormalizedActionCall, NormalizedActionForward, NormalizedAssignment, NormalizedBinding,
            NormalizedBindingKind, NormalizedComponent, NormalizedComponentInstance,
            NormalizedConditional, NormalizedControl, NormalizedControlType, NormalizedDocument,
            NormalizedEvent, NormalizedEventHandler, NormalizedExpression, NormalizedField,
            NormalizedNode, NormalizedProperty, NormalizedTypeDecl, PortableType, PreparedFvui,
            PropertyDirection, PropertyId, TypeId, UiValue, UnaryOperator, UpdateImpact,
        };

        /// Marker referenced by generated code to make ABI mismatches fail at compile time.
        pub const GENERATED_ABI_VERSION: u32 = 1;

        #[must_use]
        pub const fn span(source: u32, start: usize, end: usize) -> crate::declarative::fvui::Span {
            crate::declarative::fvui::Span::new(
                crate::declarative::fvui::SourceId::from_raw(source),
                start,
                end,
            )
        }

        pub fn prepare(
            document: NormalizedDocument,
            request: CompiledFvuiRequest,
        ) -> Result<PreparedFvui, FvuiError> {
            crate::declarative::fvui::retained::prepare_compiled_fvui(document, request)
        }

        pub fn mount(
            application: &mut Application,
            document: NormalizedDocument,
            request: CompiledFvuiRequest,
        ) -> Result<MountedFvui, FvuiError> {
            prepare(document, request).map(|prepared| prepared.mount(application.root_mut()))
        }
    }
}

/// Common imports for application code.
///
/// The prelude intentionally keeps the broad, convenient import style available
/// without making the crate root an undifferentiated list of every control.
pub mod prelude {
    /// Application runtime and modal helper result types.
    pub mod app {
        pub use crate::app::*;
    }

    /// Core geometry, styling, events, commands, surfaces, and themes.
    pub mod core {
        pub use crate::core::*;
    }

    /// Canonical `.fvui` APIs plus Rust-native declarative builders and macros.
    pub mod declarative {
        pub use crate::declarative::*;
    }

    /// Host/input/output driver traits and built-in driver entry points.
    pub mod driver {
        pub use crate::driver::*;
    }

    /// Retained widget constructors and widget support types.
    pub mod widgets {
        pub use crate::widgets::*;
    }

    pub use crate::app::{
        Application, ChDirDialogResult, ColorDialogResult, CommandPaletteDispatchResult,
        CommandPaletteRequest, CommandPaletteResult, CommandPaletteSource, EditColorsResult,
        FileDialogResult, InputBoxResult, InsertSpecialCharacterResult, ListDialogResult,
        ListDialogState, MessageBoxResult, PushUiRequest, SaveAsCaptions, SaveAsResult,
        SelectDirCaptions, SelectDirResult, SpecialCharDialogResult, UiSource, UiStateBinding,
        WindowListCaptions, WindowListResult,
    };
    pub use crate::core::*;
    pub use crate::declarative::fvui::{
        CompiledFvuiRequest, ComponentInstanceId, ControlFactoryRegistry, ControlRegistry,
        CustomControlFactory, FvuiActionEvent, FvuiDispatchOutcome, FvuiDocumentRequest, FvuiError,
        ModelId, ModelRow, MountedFvui, ObservableModel, PortableType, PreparedFvui, TreeModelRow,
        UiValue,
    };
    pub use crate::declarative::{
        ButtonBuilder, CheckBoxBuilder, ChoiceBuilder, DialogBuilder, FormAction, FormActionResult,
        FormActionSpec, FormControlBuilder, FormControlSpec, FormData, FormDataError, FormDialog,
        FormDialogBuilder, FormDialogResult, FormField, FormFieldBuilder, FormFieldKind,
        FormFieldSpec, FormFieldValue, FormModel, FormSpec, FormSpecError, FormState,
        FormStateType, FormValues, InputLineBuilder, MountedUi, MountedUiAction,
        MountedUiActionResult, MountedUiError, MountedUiField, SelectBuilder, UiBuildResult,
        UiComponentInstanceError, UiComponentInstanceSpec, UiComponentRegistry,
        UiComponentRegistryError, UiComponentSpec, UiDocumentError, UiDocumentSpec,
        UiLayoutAlignment, UiLayoutDirection, UiLayoutSpec, UiNodeKind, UiNodeSpec, UiPadding,
        UiPropertyAssignmentSpec, UiPropertySpec, UiPropertyValueKind, UiPropertyValueSpec,
        UiSectionSpec, UiSpec, UiSpecError, UiTabPageSpec, UiTabsSpec, UiTextSpec, UiWindowSpec,
        button, checkbox, choice, column, component, component_instance, dialog, field, form,
        form_spec, input, int_input, row, select, ui,
    };
    #[cfg(windows)]
    pub use crate::driver::WindowsNativeConsoleDriver;
    pub use crate::driver::{
        AutoHostDriver, DriverPair, HostDriver, InputDriver, MemoryDriver, MemoryInputDriver,
        MemoryOutputDriver, OutputDriver, TerminalSessionOptions,
    };
    pub use crate::widgets::{
        ActionRegistry, AppStatusText, ArrowGauge, BarGauge, BorderBox, BorderBoxBorder,
        BrowseButton, BrowseInputLine, Button, ButtonRole, ChDirDialog, ChDirDialogCaptions,
        CheckBoxes, ClockView, ColorDialog, ColorDialogCaptions, ColorGroupList, ColoredText,
        CommandAction, CommandCheckBoxes, CommandIcon, CommandPalette, CommandPaletteCaptions,
        CommandPaletteEntry, CommandPaletteOptions, CommandRadioButtons, Dialog, DirListBox,
        DropDown, EditChDirDialog, EditListBox, EditWindow, Editor, EditorTabInput,
        FD_CLEAR_BUTTON, FD_HELP_BUTTON, FD_NO_LOAD_DIR, FD_OK_BUTTON, FD_OPEN_BUTTON,
        FD_REPLACE_BUTTON, Feedback, FeedbackLevel, FileDialog, FileDialogCaptions,
        FileDialogOptions, FileEditor, FileInfoPane, FilterInput, FilterValidator, Gauge,
        HC_NO_CONTEXT, HelpContext, History, HistoryId, HistoryViewer, HistoryWindow, Indicator,
        InputBox, InputBoxCaptions, InputLine, InputLong, InputValidator, LD_ALL_BUTTONS,
        LD_DELETE, LD_EDIT, LD_HELP, LD_NEW, LD_NEW_EDIT_DELETE, LD_NO_SCROLLBAR, Label, ListBox,
        ListDialog, ListDialogCaptions, ListDialogOptions, ListDlg, MF_CANCEL_BUTTON,
        MF_CONFIRMATION, MF_ERROR, MF_INFORMATION, MF_NO_BUTTON, MF_OK_BUTTON, MF_OK_CANCEL,
        MF_WARNING, MF_YES_BUTTON, MF_YES_NO_CANCEL, MenuBar, MenuItem, MenuPathItem, MessageBox,
        MessageBoxCaptions, MessageBoxOptions, ModalInputLine, MultiCheckBoxes, ParamText,
        ParamTextArg, PercentGauge, PictureValidator, ProgressBar, RadioButtons, RangeValidator,
        Root, RustLikeSyntaxHighlighter, SD_ALL_BUTTONS, SD_CANCEL_BUTTON, SD_PAUSE_BUTTON,
        SD_RESUME_BUTTON, ScrollArea, ScrollBarOrientation, Scroller, SpecialCharDialog,
        SpecialCharDialogCaptions, SpinnerGauge, StandardScrollBarOptions, StaticText, StatusDef,
        StatusDialog, StatusDialogCaptions, StatusDialogFlags, StatusItem, StatusLine,
        StatusMessageDialog, StatusText, StringLookupValidator, SyntaxAccent, SyntaxColorHint,
        SyntaxHighlighter, SyntaxLineTokens, SyntaxRole, SyntaxScope, SyntaxScopeStyle,
        SyntaxScopeStyleRule, SyntaxState, SyntaxStyle, SyntaxTheme, SyntaxTokenSpan, Tab, TabPage,
        TabRenderMode, TimedDialog, TimedDialogText, TimedMessageBox, TreeView, TreeViewNode,
        ValidationResult, WidgetId, WidgetNode, Window, WindowListEntry,
    };

    /// Broad convenience prelude for examples, prototypes, and small apps.
    ///
    /// Prefer the named modules such as [`widgets`] or [`declarative`] when a
    /// narrower import set makes code easier to scan.
    pub mod all {
        pub use super::app::*;
        pub use super::core::*;
        pub use super::declarative::*;
        pub use super::driver::*;
        pub use super::widgets::*;
    }
}

pub use app::Application;
pub use core::{
    CM_CANCEL, CM_FILTER_CHANGED, CM_HELP, CM_OK, CM_OPEN, CM_QUIT, CM_SAVE, CM_SAVE_AS, Cell,
    Color, CommandId, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, PaletteFamily,
    Point, Rect, RustLikeSyntaxHighlighter, Size, Style, Surface, SyntaxAccent, SyntaxColorHint,
    SyntaxHighlighter, SyntaxLineTokens, SyntaxRole, SyntaxScope, SyntaxScopeStyle,
    SyntaxScopeStyleRule, SyntaxState, SyntaxStyle, SyntaxTheme, SyntaxTokenSpan, Theme, ThemeMode,
};
#[cfg(windows)]
pub use driver::WindowsNativeConsoleDriver;
pub use driver::{
    AutoHostDriver, DriverPair, HostDriver, InputDriver, OutputDriver, TerminalSessionOptions,
};
pub use widgets::{
    Button, ButtonRole, Dialog, InputBox, InputLine, Label, ListBox, MenuBar, MenuItem, MessageBox,
    Root, StaticText, StatusDef, StatusItem, StatusLine, WidgetId, WidgetNode, Window,
};

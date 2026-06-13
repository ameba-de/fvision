//! `fvision` is a portable text UI toolkit inspired by Free Vision.
//!
//! The crate is intentionally starting as a single library crate with internal
//! module boundaries. This keeps the public integration story simple for
//! clients while letting the internals evolve as the architecture solidifies.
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
//! The built-in drivers are:
//! - [`AutoHostDriver`] as the platform-neutral default selected by
//!   [`AutoHostDriver::autodetect`]
//! - [`AutoHostDetection`] / [`TerminalDetection`] for tests and diagnostics
//!   that need to inspect what autodetection selected and why
//! - [`TerminalProfile`] for named diagnostic terminal profiles such as VT100,
//!   Linux console, FreeBSD console, xterm-like, or dumb/monochrome
//! - [`TerminalProfileOverride`] to distinguish unset, recognized, and
//!   unrecognized diagnostic profile overrides
//! - [`TerminalCapabilitySourceKind`] to explain whether capabilities came
//!   from an override, terminfo, or the built-in heuristic
//! - [`TerminalSessionPlan`] to inspect which terminal controls the selected
//!   profile can actually emit before entering an interactive session
//! - [`TerminalSessionOptions`] to configure the built-in platform driver
//!   session behavior used by [`Application::run`] and the standard helper
//!   flows, without affecting custom host integrations
//! - [`AnsiTerminalDriver`] as the combined default ANSI/VT terminal host
//!   created through [`AnsiTerminalDriver::autodetect`]
//! - [`AnsiInputDriver`] / [`AnsiOutputDriver`] for interactive terminals
//! - [`driver::MemoryDriver`] as a combined scripted host for tests
//! - [`driver::MemoryInputDriver`] / [`driver::MemoryOutputDriver`] for tests
//!   and scripted non-terminal hosts
//! - [`driver::WindowsNativeConsoleDriver`] as the current native Windows
//!   console skeleton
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
//! Standard helper flows like [`Application::message_box`],
//! [`Application::input_box`], [`Application::timed_message_box`],
//! [`Application::file_dialog`], [`Application::list_dialog`], and [`Application::save_as`], and
//! [`Application::select_dir`] mirror the
//! classic FV modal helpers on top of the retained tree.
//!
//! # Example
//!
//! The runnable example at `examples/custom_driver.rs` shows the smallest
//! useful custom host: it replays a fixed event sequence and records the final
//! rendered frame instead of talking to a real terminal.

#[path = "backend/mod.rs"]
pub mod driver;

pub mod app;
pub mod core;
pub mod declarative;
pub mod widgets;

/// Common imports for application code.
///
/// The prelude intentionally keeps the broad, convenient import style available
/// without making the crate root an undifferentiated list of every control.
pub mod prelude {
    pub use crate::app::{
        Application, ChDirDialogResult, ColorDialogResult, CommandPaletteDispatchResult,
        CommandPaletteResult, EditColorsResult, FileDialogResult, InputBoxResult,
        InsertSpecialCharacterResult, ListDialogResult, ListDialogState, MessageBoxResult,
        SaveAsCaptions, SaveAsResult, SelectDirCaptions, SelectDirResult, SpecialCharDialogResult,
        WindowListCaptions, WindowListResult,
    };
    pub use crate::core::*;
    pub use crate::declarative::{
        ButtonBuilder, CheckBoxBuilder, ChoiceBuilder, DialogBuilder, FormAction,
        FormActionBinding, FormActionResult, FormActionSpec, FormControlBuilder, FormControlSpec,
        FormData, FormDataError, FormDialog, FormDialogBuilder, FormDialogResult, FormField,
        FormFieldBuilder, FormFieldKind, FormFieldSpec, FormFieldValue, FormModel, FormSpec,
        FormSpecError, FormSpecParseError, FormSpecSchema, FormState, FormStateField,
        FormStateType, FormValues, InputLineBuilder, Node, SelectBuilder, UiActionBinding,
        UiComponentInstanceError, UiComponentInstanceSpec, UiComponentInstanceSpecSchema,
        UiComponentRegistry, UiComponentRegistryError, UiComponentSpec, UiComponentSpecSchema,
        UiDocumentError, UiDocumentSpec, UiNodeKind, UiNodeSchema, UiNodeSpec,
        UiPropertyAssignmentSpec, UiPropertyAssignmentSpecSchema, UiPropertySpec,
        UiPropertySpecSchema, UiPropertyValueKind, UiPropertyValueSpec, UiSectionSpec,
        UiSectionSpecSchema, UiSpec, UiSpecError, UiSpecSchema, UiStateField, UiTabPageSpec,
        UiTabPageSpecSchema, UiTabsSpec, UiTabsSpecSchema, UiTextSpec, UiTextSpecSchema,
        UiWindowSpec, UiWindowSpecSchema, button, checkbox, choice, component, component_instance,
        dialog, field, form, form_spec, input, int_input, load_component_spec, load_form_spec,
        load_ui_document, load_ui_spec, parse_component_spec, parse_form_spec, parse_ui_document,
        parse_ui_spec, select, ui,
    };
    pub use crate::driver::{
        AnsiInputDriver, AnsiOutputDriver, AnsiTerminalDriver, AutoHostDetection, AutoHostDriver,
        AutoHostKind, DriverPair, HostDriver, InputDriver, MemoryDriver, MemoryInputDriver,
        MemoryOutputDriver, OutputDriver, TerminalCapabilities, TerminalCapabilitySourceKind,
        TerminalColorMode, TerminalControlProfile, TerminalDetection, TerminalDetectionKind,
        TerminalFamily, TerminalGlyphMode, TerminalMouseTrackingMode, TerminalProfile,
        TerminalProfileOverride, TerminalRuntimeProbe, TerminalSessionControl,
        TerminalSessionOptions, TerminalSessionPlan,
    };
    #[cfg(windows)]
    pub use crate::driver::{WindowsInputDriver, WindowsNativeConsoleDriver, WindowsOutputDriver};
    pub use crate::widgets::{
        ActionRegistry, AppStatusText, ArrowGauge, BarGauge, BrowseButton, BrowseInputLine, Button,
        ButtonRole, ChDirDialog, ChDirDialogCaptions, CheckBoxes, ClockView, ColorDialog,
        ColorDialogCaptions, ColorGroupList, ColoredText, CommandAction, CommandCheckBoxes,
        CommandIcon, CommandPalette, CommandPaletteCaptions, CommandPaletteEntry,
        CommandPaletteOptions, CommandRadioButtons, Dialog, DirListBox, DropDown, EditChDirDialog,
        EditListBox, EditWindow, Editor, EditorTabInput, FD_CLEAR_BUTTON, FD_HELP_BUTTON,
        FD_NO_LOAD_DIR, FD_OK_BUTTON, FD_OPEN_BUTTON, FD_REPLACE_BUTTON, Feedback, FeedbackLevel,
        FileDialog, FileDialogCaptions, FileDialogOptions, FileEditor, FileInfoPane, FilterInput,
        FilterValidator, Gauge, HC_NO_CONTEXT, HelpContext, History, HistoryId, HistoryViewer,
        HistoryWindow, Indicator, InputBox, InputBoxCaptions, InputLine, InputLong, InputValidator,
        LD_ALL_BUTTONS, LD_DELETE, LD_EDIT, LD_HELP, LD_NEW, LD_NEW_EDIT_DELETE, LD_NO_SCROLLBAR,
        Label, ListBox, ListDialogCaptions, ListDialogOptions, ListDlg, MF_CANCEL_BUTTON,
        MF_CONFIRMATION, MF_ERROR, MF_INFORMATION, MF_NO_BUTTON, MF_OK_BUTTON, MF_OK_CANCEL,
        MF_WARNING, MF_YES_BUTTON, MF_YES_NO_CANCEL, Memo, MenuBar, MenuItem, MenuPathItem,
        MessageBox, MessageBoxCaptions, MessageBoxOptions, ModalInputLine, MultiCheckBoxes,
        ParamText, ParamTextArg, PercentGauge, PictureValidator, ProgressBar, RadioButtons,
        RangeValidator, Root, SD_ALL_BUTTONS, SD_CANCEL_BUTTON, SD_PAUSE_BUTTON, SD_RESUME_BUTTON,
        ScrollArea, ScrollBarOrientation, Scroller, SpecialCharDialog, SpecialCharDialogCaptions,
        SpinnerGauge, StandardScrollBarOptions, StaticText, StatusDef, StatusDialog,
        StatusDialogCaptions, StatusDialogFlags, StatusItem, StatusLine, StatusMessageDialog,
        StatusText, StringLookupValidator, Tab, TabPage, TabRenderMode, TimedDialog,
        TimedDialogText, TimedMessageBox, TreeView, TreeViewNode, ValidationResult, WidgetId,
        WidgetNode, Window, WindowListEntry,
    };
}

pub use app::Application;
pub use core::{
    CM_CANCEL, CM_FILTER_CHANGED, CM_HELP, CM_OK, CM_OPEN, CM_QUIT, CM_SAVE, CM_SAVE_AS, Cell,
    Color, CommandId, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, PaletteFamily,
    Point, Rect, Size, Style, Surface, Theme, ThemeMode,
};
pub use driver::{
    AnsiInputDriver, AnsiOutputDriver, AnsiTerminalDriver, AutoHostDetection, AutoHostDriver,
    AutoHostKind, DriverPair, HostDriver, InputDriver, OutputDriver, TerminalCapabilities,
    TerminalCapabilitySourceKind, TerminalColorMode, TerminalControlProfile, TerminalDetection,
    TerminalDetectionKind, TerminalFamily, TerminalGlyphMode, TerminalMouseTrackingMode,
    TerminalProfile, TerminalProfileOverride, TerminalRuntimeProbe, TerminalSessionControl,
    TerminalSessionOptions, TerminalSessionPlan,
};
#[cfg(windows)]
pub use driver::{WindowsInputDriver, WindowsNativeConsoleDriver, WindowsOutputDriver};
pub use widgets::{
    Button, ButtonRole, Dialog, InputBox, InputLine, Label, ListBox, MenuBar, MenuItem, MessageBox,
    Root, StaticText, StatusDef, StatusItem, StatusLine, WidgetId, WidgetNode, Window,
};

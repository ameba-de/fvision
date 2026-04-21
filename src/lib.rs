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
//! integration happens through separate [`InputDriver`] and [`OutputDriver`]
//! traits.
//!
//! This means a client can:
//! - use the built-in ANSI/VT terminal drivers for ordinary console programs
//! - plug in an emulator that draws an FV screen into a GUI window
//! - map the same UI onto an embedded character display and a few buttons
//!
//! The built-in drivers are:
//! - [`AnsiInputDriver`] / [`AnsiOutputDriver`] for interactive terminals
//! - [`MemoryInputDriver`] / [`MemoryOutputDriver`] for tests and scripted
//!   non-terminal hosts
//! - [`WindowsInputDriver`] / [`WindowsOutputDriver`] as the current public
//!   Windows skeleton
//!
//! [`Application::run_with_drivers`] and
//! [`Application::run_until_command_with_drivers`] are the main integration
//! points for custom hosts.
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

pub use app::Application;
pub use core::*;
pub use driver::{
    AnsiInputDriver, AnsiOutputDriver, InputDriver, MemoryInputDriver, MemoryOutputDriver,
    OutputDriver, WindowsInputDriver, WindowsOutputDriver,
};
pub use widgets::{
    AppStatusText, ArrowGauge, BarGauge, BrowseButton, BrowseInputLine, Button, ButtonRole,
    ChDirDialog, CheckBoxes, ClockView, ColorDialog, ColorGroupList, ColoredText,
    CommandCheckBoxes, CommandIcon, CommandPalette, CommandPaletteEntry, CommandRadioButtons,
    Dialog, DirListBox, DropDown,
    EditChDirDialog, EditListBox, EditWindow, Editor, EditorTabInput, FD_CLEAR_BUTTON, FD_HELP_BUTTON,
    FD_NO_LOAD_DIR, FD_OK_BUTTON, FD_OPEN_BUTTON, FD_REPLACE_BUTTON, Feedback, FeedbackLevel,
    FileDialog, FileDialogOptions, FileEditor, FileHistory, FileInfoPane, FileInputLine,
    FileList, FilterInput, FilterValidator, Gauge, HC_NO_CONTEXT, HelpContext, History,
    HistoryId, HistoryViewer, HistoryWindow,
    Indicator, InputBox, InputLine, InputLong, InputValidator, LD_ALL_BUTTONS, LD_DELETE, LD_EDIT,
    LD_HELP, LD_NEW, LD_NEW_EDIT_DELETE, LD_NO_SCROLLBAR, Label, ListBox, ListDialogOptions,
    ListDlg,
    MF_CANCEL_BUTTON, MF_CONFIRMATION, MF_ERROR, MF_INFORMATION, MF_NO_BUTTON, MF_OK_BUTTON,
    MF_OK_CANCEL, MF_WARNING, MF_YES_BUTTON, MF_YES_NO_CANCEL, Memo, MenuBar, MenuItem,
    MessageBox, MessageBoxOptions, ModalInputLine, MultiCheckBoxes, ParamText, ParamTextArg,
    PercentGauge, PictureValidator, ProgressBar, RadioButtons, RangeValidator, Root,
    SD_ALL_BUTTONS, SD_CANCEL_BUTTON, SD_PAUSE_BUTTON, SD_RESUME_BUTTON, ScrollArea,
    ScrollBarOrientation, Scroller, SortedListBox, SpecialCharDialog, SpinnerGauge,
    StandardScrollBarOptions, StaticText, StatusDef, StatusDialog, StatusDialogFlags,
    StatusItem, StatusLine, StatusMessageDialog, StatusText, StringLookupValidator, Tab,
    TabPage, TabRenderMode, TimedDialog, TimedDialogText, TimedMessageBox, TreeView,
    TreeViewNode, ValidationResult, WidgetId, WidgetNode, Window,
};

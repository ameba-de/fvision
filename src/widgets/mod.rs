//! High-level retained widget building blocks.
//!
//! Public controls start without authored coordinates. Place them inside a
//! [`BorderBox`] row, column, or grid and use [`crate::core::LayoutChildOptions`]
//! for per-child constraints, grid placement, and visibility. Window and
//! dialog geometry is resolved from responsive axis policies; the crate-only
//! `with_bounds` constructors exist solely for low-level rendering tests and
//! specialized composite implementations.

mod actions;
mod border_box;
mod buttons;
mod change_directory_dialogs;
mod clusters;
mod color_dialogs;
mod color_fields;
mod command_controls;
mod command_palette;
mod commands;
mod dialogs;
mod display_text;
mod drop_down;
mod editor;
mod events;
mod file_dialog_support;
mod file_dialogs;
mod gauges;
mod history;
mod history_trigger;
mod identity;
mod indicator;
mod input;
mod label;
mod list;
mod list_dialogs;
mod menu;
mod message_dialogs;
mod options;
mod progress;
mod root;
mod scroll_area;
mod scrollbar;
mod special_chars;
mod status;
mod status_dialogs;
mod status_views;
mod tab;
mod text;
mod tree;
mod validators;
mod visuals;
mod widget_node;
mod window;

pub use actions::{
    ActionRegistry, CommandAction, CommandPaletteOptions, MenuPathItem, ModalShortcutPolicy,
};
pub use border_box::{BorderBox, BorderBoxBorder};
/// Semantic borderless retained layout container.
pub type Layout = BorderBox;
pub use buttons::{BrowseButton, Button};
pub use change_directory_dialogs::{
    ChangeDirectoryDialog, ChangeDirectoryDialogCaptions, DirectoryListBox,
    EditableChangeDirectoryDialog,
};
pub use clusters::{CheckBoxes, MultiCheckBoxes, RadioButtons};
pub use color_dialogs::{ColorDialog, ColorDialogCaptions, ColorGroupList};
pub use command_controls::{CommandCheckBoxes, CommandIcon, CommandRadioButtons};
pub use command_palette::{CommandPalette, CommandPaletteCaptions, CommandPaletteEntry};
pub use dialogs::{Dialog, TimedDialog, TimedDialogText, TimedMessageBox};
pub use display_text::{ColoredText, ParamText, ParamTextArg, StaticText};
pub use drop_down::DropDown;
pub use editor::{EditWindow, Editor, EditorTabInput, FileEditor};
pub use events::{Feedback, FeedbackLevel};
pub use file_dialog_support::FileInfoPane;
pub use file_dialogs::{FileDialog, FileDialogCaptions};
pub use gauges::{ArrowGauge, BarGauge, Gauge, PercentGauge, SpinnerGauge};
pub use history::{HistoryViewer, HistoryWindow};
pub use history_trigger::History;
pub use identity::{ButtonRole, HelpContext, HistoryId, NO_HELP_CONTEXT, WidgetId};
pub use indicator::Indicator;
pub use input::{BrowseInputLine, FilterInput, InputLine, IntegerInput, ModalInputLine};
pub use label::Label;
pub use list::{EditableListBox, ListBox};
pub use list_dialogs::{ListDialog, ListDialogCaptions};
pub use menu::{MenuBar, MenuItem};
pub use message_dialogs::{InputBox, InputBoxCaptions, MessageBox, MessageBoxCaptions};
pub use options::{FileDialogOptions, ListDialogOptions, MessageBoxOptions, StatusDialogFlags};
pub use progress::ProgressBar;
pub use root::{Root, WindowListEntry};
pub use scroll_area::{ScrollArea, Scroller};
pub use scrollbar::{ScrollBarOrientation, StandardScrollBarOptions};
pub use special_chars::{SpecialCharDialog, SpecialCharDialogCaptions};
pub use status::{StatusDef, StatusHintProvider, StatusItem, StatusLine};
pub use status_dialogs::{StatusDialog, StatusDialogCaptions, StatusMessageDialog};
pub use status_views::{AppStatusText, ClockView, StatusText};
pub use tab::{Tab, TabPage, TabRenderMode};
pub use tree::{TreeView, TreeViewNode};
pub use validators::{
    FilterValidator, InputValidator, PictureValidator, RangeValidator, StringLookupValidator,
    ValidationResult,
};
pub use window::Window;

pub use crate::core::{
    RustLikeSyntaxHighlighter, SyntaxAccent, SyntaxColorHint, SyntaxHighlighter, SyntaxLineTokens,
    SyntaxRole, SyntaxScope, SyntaxScopeStyle, SyntaxScopeStyleRule, SyntaxState, SyntaxStyle,
    SyntaxTheme, SyntaxTokenSpan,
};

use actions::{command_palette_key_label, command_palette_label, push_command_palette_entry};
use events::{EventResult, FeedbackUpdate};
pub(crate) use menu::EventDispatch;
use status_views::current_local_time_string;
use text::{colored_text_dos_style, draw_menu_text, marked_text_width, text_mnemonic};
use visuals::{Themed, write_shadow_overlay};

const SHADOW_OFFSET_X: i32 = 2;
const SHADOW_OFFSET_Y: i32 = 1;
const MIN_WINDOW_WIDTH: u16 = 16;
const MIN_WINDOW_HEIGHT: u16 = 6;

pub(crate) use widget_node::RetainedMutationProbe;
pub use widget_node::WidgetNode;

/// Rust-readable alias for builders that already support FVision
/// [`with_help_ctx`](HelpContextBuilderExt::with_help_context).
///
/// The retained-widget API keeps the short `ctx` spelling, while this trait
/// gives application code the same
/// `with_help_context(...)` spelling used by the declarative builders.
pub trait HelpContextBuilderExt: Sized {
    #[must_use]
    fn with_help_context(self, help_context: HelpContext) -> Self;
}

macro_rules! impl_help_context_builder_ext {
    ($($type:ty),+ $(,)?) => {
        $(
            impl HelpContextBuilderExt for $type {
                fn with_help_context(self, help_context: HelpContext) -> Self {
                    self.with_help_ctx(help_context)
                }
            }
        )+
    };
}

impl_help_context_builder_ext!(
    AppStatusText,
    ArrowGauge,
    BarGauge,
    BorderBox,
    BrowseButton,
    BrowseInputLine,
    Button,
    ChangeDirectoryDialog,
    CheckBoxes,
    ClockView,
    ColoredText,
    ColorDialog,
    CommandAction,
    CommandCheckBoxes,
    CommandIcon,
    CommandPalette,
    CommandRadioButtons,
    Dialog,
    DirectoryListBox,
    DropDown,
    EditableChangeDirectoryDialog,
    EditableListBox,
    EditWindow,
    Editor,
    FileDialog,
    FileEditor,
    FileInfoPane,
    FilterInput,
    Gauge,
    History,
    InputBox,
    InputLine,
    IntegerInput,
    Label,
    ListBox,
    ListDialog,
    MessageBox,
    ModalInputLine,
    MultiCheckBoxes,
    ParamText,
    PercentGauge,
    ProgressBar,
    RadioButtons,
    ScrollArea,
    Scroller,
    SpecialCharDialog,
    SpinnerGauge,
    StaticText,
    StatusDialog,
    StatusMessageDialog,
    StatusText,
    Tab,
    TimedDialog,
    TimedDialogText,
    TimedMessageBox,
    TreeView,
    Window,
);

#[cfg(test)]
mod tests;

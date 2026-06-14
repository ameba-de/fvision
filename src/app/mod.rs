//! Top-level application runtime types.

use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{
    core::{
        CM_CANCEL, CM_FILE_CLEAR, CM_FILE_OPEN, CM_FILE_REPLACE, CM_HELP, CM_NO, CM_OK, CM_YES,
        Cell, Color, CommandId, Event, KeyCode, KeyEvent, Modifiers, MouseEvent, Point, Rect, Size,
        Style, Theme, ThemeMode,
    },
    declarative::{
        FormActionResult, FormData, FormDialog, FormDialogResult, FormSpec, FormState, FormValues,
        UiComponentSpec, UiDocumentSpec, UiSpec, load_component_spec, load_form_spec,
        load_ui_document, load_ui_spec, parse_component_spec, parse_form_spec, parse_ui_document,
        parse_ui_spec,
    },
    driver::{AutoHostDriver, HostDriver, InputDriver, OutputDriver, TerminalSessionOptions},
    widgets::{
        ActionRegistry, ChDirDialog, ChDirDialogCaptions, ColorDialog, CommandPalette,
        CommandPaletteEntry, CommandPaletteOptions, EventDispatch, FD_HELP_BUTTON, FD_OK_BUTTON,
        FileDialog, FileDialogCaptions, HC_NO_CONTEXT, HistoryId, InputBox, ListDialogOptions,
        ListDlg, MF_CONFIRMATION, MF_ERROR, MF_OK_BUTTON, MF_OK_CANCEL, MenuBar, MessageBox,
        MessageBoxCaptions, Root, SpecialCharDialog, StatusLine, TimedMessageBox, WidgetId,
        WidgetNode, WindowListEntry,
    },
};

const HC_SAVE_AS: u32 = 0xFF04;
const HC_CHANGE_DIR: u32 = 0xFF06;
const SAVE_AS_DIALOG_ID: u64 = u64::MAX - 100;
const SAVE_AS_MESSAGE_BOX_ID: u64 = u64::MAX - 200;
const CHANGE_DIR_DIALOG_ID: u64 = u64::MAX - 300;
const CHANGE_DIR_MESSAGE_BOX_ID: u64 = u64::MAX - 400;
const COLOR_DIALOG_ID: u64 = u64::MAX - 500;
const WINDOW_LIST_DIALOG_ID: u64 = u64::MAX - 600;
const CM_COLOR_APPLY: CommandId = CommandId::new(0x7F30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveAsCaptions {
    pub dialog_title: String,
    pub file_name_label: String,
    pub file_dialog: FileDialogCaptions,
    pub replace_prompt: String,
    pub replace_message_box: MessageBoxCaptions,
}

impl Default for SaveAsCaptions {
    fn default() -> Self {
        Self {
            dialog_title: "Save As".into(),
            file_name_label: "S~a~ve as...".into(),
            file_dialog: FileDialogCaptions::default(),
            replace_prompt: "Replace file?".into(),
            replace_message_box: MessageBoxCaptions::default(),
        }
    }
}

impl SaveAsCaptions {
    #[must_use]
    pub fn with_dialog_title(mut self, title: impl Into<String>) -> Self {
        self.dialog_title = title.into();
        self
    }

    #[must_use]
    pub fn with_file_name_label(mut self, label: impl Into<String>) -> Self {
        self.file_name_label = label.into();
        self
    }

    #[must_use]
    pub fn with_file_dialog(mut self, captions: FileDialogCaptions) -> Self {
        self.file_dialog = captions;
        self
    }

    #[must_use]
    pub fn with_replace_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.replace_prompt = prompt.into();
        self
    }

    #[must_use]
    pub fn with_replace_message_box(mut self, captions: MessageBoxCaptions) -> Self {
        self.replace_message_box = captions;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectDirCaptions {
    pub dialog: ChDirDialogCaptions,
    pub invalid_directory_message: String,
    pub invalid_directory_message_box: MessageBoxCaptions,
}

impl Default for SelectDirCaptions {
    fn default() -> Self {
        Self {
            dialog: ChDirDialogCaptions::default(),
            invalid_directory_message: "Invalid directory.".into(),
            invalid_directory_message_box: MessageBoxCaptions::default(),
        }
    }
}

impl SelectDirCaptions {
    #[must_use]
    pub fn with_dialog(mut self, captions: ChDirDialogCaptions) -> Self {
        self.dialog = captions;
        self
    }

    #[must_use]
    pub fn with_invalid_directory_message(mut self, message: impl Into<String>) -> Self {
        self.invalid_directory_message = message.into();
        self
    }

    #[must_use]
    pub fn with_invalid_directory_message_box(mut self, captions: MessageBoxCaptions) -> Self {
        self.invalid_directory_message_box = captions;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageBoxResult {
    Yes,
    No,
    Ok,
    Cancel,
    Dismissed,
    Command(CommandId),
}

impl MessageBoxResult {
    #[must_use]
    pub const fn from_command(command: Option<CommandId>) -> Self {
        match command {
            Some(CM_YES) => Self::Yes,
            Some(CM_NO) => Self::No,
            Some(CM_OK) => Self::Ok,
            Some(CM_CANCEL) => Self::Cancel,
            Some(command) => Self::Command(command),
            None => Self::Dismissed,
        }
    }

    #[must_use]
    pub const fn command(self) -> Option<CommandId> {
        match self {
            Self::Yes => Some(CM_YES),
            Self::No => Some(CM_NO),
            Self::Ok => Some(CM_OK),
            Self::Cancel => Some(CM_CANCEL),
            Self::Command(command) => Some(command),
            Self::Dismissed => None,
        }
    }

    #[must_use]
    pub const fn accepted(self) -> bool {
        matches!(self, Self::Yes | Self::Ok)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputBoxResult {
    Ok(String),
    Cancel(String),
    Dismissed(String),
    Command { command: CommandId, text: String },
}

impl InputBoxResult {
    #[must_use]
    pub fn from_command(command: Option<CommandId>, text: String) -> Self {
        match command {
            Some(CM_OK) => Self::Ok(text),
            Some(CM_CANCEL) => Self::Cancel(text),
            Some(command) => Self::Command { command, text },
            None => Self::Dismissed(text),
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Ok(text) | Self::Cancel(text) | Self::Dismissed(text) => text,
            Self::Command { text, .. } => text,
        }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Ok(_) => Some(CM_OK),
            Self::Cancel(_) => Some(CM_CANCEL),
            Self::Command { command, .. } => Some(*command),
            Self::Dismissed(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialogResult {
    Open(String),
    Replace(String),
    Clear(String),
    Cancel(String),
    Help(String),
    Dismissed(String),
    Command { command: CommandId, path: String },
}

impl FileDialogResult {
    #[must_use]
    pub fn from_command(command: Option<CommandId>, path: String) -> Self {
        match command {
            Some(CM_FILE_OPEN) => Self::Open(path),
            Some(CM_FILE_REPLACE) => Self::Replace(path),
            Some(CM_FILE_CLEAR) => Self::Clear(path),
            Some(CM_CANCEL) => Self::Cancel(path),
            Some(CM_HELP) => Self::Help(path),
            Some(command) => Self::Command { command, path },
            None => Self::Dismissed(path),
        }
    }

    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Open(path)
            | Self::Replace(path)
            | Self::Clear(path)
            | Self::Cancel(path)
            | Self::Help(path)
            | Self::Dismissed(path) => path,
            Self::Command { path, .. } => path,
        }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Open(_) => Some(CM_FILE_OPEN),
            Self::Replace(_) => Some(CM_FILE_REPLACE),
            Self::Clear(_) => Some(CM_FILE_CLEAR),
            Self::Cancel(_) => Some(CM_CANCEL),
            Self::Help(_) => Some(CM_HELP),
            Self::Command { command, .. } => Some(*command),
            Self::Dismissed(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListDialogState {
    pub items: Vec<String>,
    pub selected: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListDialogResult {
    Ok(ListDialogState),
    Cancel(ListDialogState),
    Help(ListDialogState),
    Dismissed(ListDialogState),
    Command {
        command: CommandId,
        state: ListDialogState,
    },
}

impl ListDialogResult {
    #[must_use]
    pub fn from_command(
        command: Option<CommandId>,
        items: Vec<String>,
        selected: Option<usize>,
    ) -> Self {
        let state = ListDialogState { items, selected };
        match command {
            Some(CM_OK) => Self::Ok(state),
            Some(CM_CANCEL) => Self::Cancel(state),
            Some(CM_HELP) => Self::Help(state),
            Some(command) => Self::Command { command, state },
            None => Self::Dismissed(state),
        }
    }

    #[must_use]
    pub const fn state(&self) -> &ListDialogState {
        match self {
            Self::Ok(state) | Self::Cancel(state) | Self::Help(state) | Self::Dismissed(state) => {
                state
            }
            Self::Command { state, .. } => state,
        }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Ok(_) => Some(CM_OK),
            Self::Cancel(_) => Some(CM_CANCEL),
            Self::Help(_) => Some(CM_HELP),
            Self::Command { command, .. } => Some(*command),
            Self::Dismissed(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowListCaptions {
    pub title: String,
    pub list_label: String,
    pub hidden_marker: String,
}

impl Default for WindowListCaptions {
    fn default() -> Self {
        Self {
            title: "Window List".into(),
            list_label: "~W~indows".into(),
            hidden_marker: " [hidden]".into(),
        }
    }
}

impl WindowListCaptions {
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    #[must_use]
    pub fn with_list_label(mut self, label: impl Into<String>) -> Self {
        self.list_label = label.into();
        self
    }

    #[must_use]
    pub fn with_hidden_marker(mut self, marker: impl Into<String>) -> Self {
        self.hidden_marker = marker.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowListResult {
    Selected(WindowListEntry),
    Cancel,
    Dismissed,
    NoWindows,
}

impl WindowListResult {
    #[must_use]
    pub const fn selected(&self) -> Option<&WindowListEntry> {
        match self {
            Self::Selected(entry) => Some(entry),
            Self::Cancel | Self::Dismissed | Self::NoWindows => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteResult {
    Selected(CommandId),
    Cancel,
    Dismissed,
    Command(CommandId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteDispatchResult {
    Dispatched(CommandId),
    Bubbled(CommandId),
    Cancel,
    Dismissed,
    Command(CommandId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorDialogResult {
    Ok(Theme),
    Cancel(Theme),
    Dismissed(Theme),
    Command { command: CommandId, theme: Theme },
}

impl ColorDialogResult {
    #[must_use]
    pub fn from_command(command: Option<CommandId>, theme: Theme) -> Self {
        match command {
            Some(CM_OK) => Self::Ok(theme),
            Some(CM_CANCEL) => Self::Cancel(theme),
            Some(command) => Self::Command { command, theme },
            None => Self::Dismissed(theme),
        }
    }

    #[must_use]
    pub const fn theme(&self) -> &Theme {
        match self {
            Self::Ok(theme) | Self::Cancel(theme) | Self::Dismissed(theme) => theme,
            Self::Command { theme, .. } => theme,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecialCharDialogResult {
    Ok(Option<String>),
    Cancel(Option<String>),
    Dismissed(Option<String>),
    Command {
        command: CommandId,
        selected: Option<String>,
    },
}

impl SpecialCharDialogResult {
    #[must_use]
    pub fn from_command(command: Option<CommandId>, selected: Option<String>) -> Self {
        match command {
            Some(CM_OK) => Self::Ok(selected),
            Some(CM_CANCEL) => Self::Cancel(selected),
            Some(command) => Self::Command { command, selected },
            None => Self::Dismissed(selected),
        }
    }

    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        match self {
            Self::Ok(selected) | Self::Cancel(selected) | Self::Dismissed(selected) => {
                selected.as_deref()
            }
            Self::Command { selected, .. } => selected.as_deref(),
        }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Ok(_) => Some(CM_OK),
            Self::Cancel(_) => Some(CM_CANCEL),
            Self::Command { command, .. } => Some(*command),
            Self::Dismissed(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InsertSpecialCharacterResult {
    Inserted(String),
    AcceptedNotInserted(String),
    Cancel(Option<String>),
    Dismissed(Option<String>),
    Command {
        command: CommandId,
        selected: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChDirDialogResult {
    Ok(String),
    Cancel(String),
    Dismissed(String),
    Command {
        command: CommandId,
        directory: String,
    },
}

impl ChDirDialogResult {
    #[must_use]
    pub fn from_command(command: Option<CommandId>, directory: String) -> Self {
        match command {
            Some(CM_OK) => Self::Ok(directory),
            Some(CM_CANCEL) => Self::Cancel(directory),
            Some(command) => Self::Command { command, directory },
            None => Self::Dismissed(directory),
        }
    }

    #[must_use]
    pub fn directory(&self) -> &str {
        match self {
            Self::Ok(directory) | Self::Cancel(directory) | Self::Dismissed(directory) => directory,
            Self::Command { directory, .. } => directory,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveAsResult {
    Saved(String),
    Cancel(String),
}

impl SaveAsResult {
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Saved(path) | Self::Cancel(path) => path,
        }
    }

    #[must_use]
    pub const fn saved(&self) -> bool {
        matches!(self, Self::Saved(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectDirResult {
    Selected(String),
    Cancel(String),
}

impl SelectDirResult {
    #[must_use]
    pub fn directory(&self) -> &str {
        match self {
            Self::Selected(directory) | Self::Cancel(directory) => directory,
        }
    }

    #[must_use]
    pub const fn selected(&self) -> bool {
        matches!(self, Self::Selected(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditColorsResult {
    Accepted(Theme),
    Cancel(Theme),
}

impl EditColorsResult {
    #[must_use]
    pub const fn theme(&self) -> &Theme {
        match self {
            Self::Accepted(theme) | Self::Cancel(theme) => theme,
        }
    }

    #[must_use]
    pub const fn accepted(&self) -> bool {
        matches!(self, Self::Accepted(_))
    }
}

/// The root application object.
///
/// This owns the retained widget tree plus the small top-level lifecycle code
/// that ties rendering and event routing together.
#[derive(Debug, Clone)]
pub struct Application {
    title: String,
    bounds: Rect,
    root: Root,
    terminal_session_options: TerminalSessionOptions,
    last_mouse_position: Option<Point>,
}

impl Application {
    #[must_use]
    pub fn new(title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            title: title.into(),
            bounds,
            root: Root::new(bounds),
            terminal_session_options: TerminalSessionOptions::default(),
            last_mouse_position: None,
        }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn root(&self) -> &Root {
        &self.root
    }

    pub fn root_mut(&mut self) -> &mut Root {
        &mut self.root
    }

    /// Validates and pushes a semantic declarative UI specification into the
    /// application root.
    ///
    /// This is an additive build step, not live reconciliation. It compiles the
    /// semantic spec into ordinary retained widgets and appends them to the
    /// current root tree.
    pub fn push_ui_spec(&mut self, ui_spec: UiSpec) -> io::Result<()> {
        ui_spec
            .build_into_root(&mut self.root)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
    }

    /// Parses, validates, and pushes a text declarative UI specification into
    /// the application root.
    pub fn push_ui_text(&mut self, source: &str) -> io::Result<()> {
        let ui_spec = parse_ui_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_ui_spec(ui_spec)
    }

    /// Loads, parses, validates, and pushes a text declarative UI
    /// specification from disk into the application root.
    pub fn push_ui_file<P: AsRef<Path>>(&mut self, path: P) -> io::Result<()> {
        self.push_ui_spec(load_ui_spec(path)?)
    }

    /// Expands, validates, and pushes a full declarative UI document into the
    /// application root.
    pub fn push_ui_document(&mut self, document: UiDocumentSpec) -> io::Result<()> {
        document
            .build_into_root(&mut self.root)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
    }

    /// Parses, expands, validates, and pushes a full text declarative UI
    /// document into the application root.
    pub fn push_ui_document_text(&mut self, source: &str) -> io::Result<()> {
        let document = parse_ui_document(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_ui_document(document)
    }

    /// Loads, parses, expands, validates, and pushes a full declarative UI
    /// document from disk into the application root.
    pub fn push_ui_document_file<P: AsRef<Path>>(&mut self, path: P) -> io::Result<()> {
        self.push_ui_document(load_ui_document(path)?)
    }

    /// Validates and pushes a named semantic UI component into the application
    /// root.
    ///
    /// This is the same additive build step as [`Self::push_ui_spec`], with a
    /// component declaration boundary preserved for parsers and generated code.
    pub fn push_component_spec(&mut self, component: UiComponentSpec) -> io::Result<()> {
        component
            .build_into_root(&mut self.root)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
    }

    /// Parses, validates, and pushes a named text declarative UI component into
    /// the application root.
    pub fn push_component_text(&mut self, source: &str) -> io::Result<()> {
        let component = parse_component_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_component_spec(component)
    }

    /// Loads, parses, validates, and pushes a named text declarative UI
    /// component from disk into the application root.
    pub fn push_component_file<P: AsRef<Path>>(&mut self, path: P) -> io::Result<()> {
        self.push_component_spec(load_component_spec(path)?)
    }

    /// Binds initial values from state into a semantic declarative UI root,
    /// then validates and pushes it into the application root.
    ///
    /// This pre-populates retained widgets during the additive build step. It
    /// does not establish live or two-way binding after the widgets are pushed.
    pub fn push_ui_spec_with_state(
        &mut self,
        ui_spec: UiSpec,
        state: &FormState,
    ) -> io::Result<()> {
        self.push_ui_spec(ui_spec.bind(state))
    }

    /// Strictly validates state against a semantic declarative UI root, binds
    /// the initial values, then pushes it into the application root.
    ///
    /// If validation fails, the application root is left unchanged.
    pub fn push_ui_spec_checked_with_state(
        &mut self,
        ui_spec: UiSpec,
        state: &FormState,
    ) -> io::Result<()> {
        let ui_spec = ui_spec
            .bind_checked(state)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_ui_spec(ui_spec)
    }

    /// Parses a text declarative UI specification, binds initial values from
    /// state, and pushes it into the application root.
    pub fn push_ui_text_with_state(&mut self, source: &str, state: &FormState) -> io::Result<()> {
        let ui_spec = parse_ui_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_ui_spec_with_state(ui_spec, state)
    }

    /// Loads a text declarative UI specification from disk, binds initial
    /// values from state, and pushes it into the application root.
    pub fn push_ui_file_with_state<P: AsRef<Path>>(
        &mut self,
        path: P,
        state: &FormState,
    ) -> io::Result<()> {
        self.push_ui_spec_with_state(load_ui_spec(path)?, state)
    }

    /// Binds initial values from state into a named semantic UI component, then
    /// validates and pushes it into the application root.
    pub fn push_component_spec_with_state(
        &mut self,
        component: UiComponentSpec,
        state: &FormState,
    ) -> io::Result<()> {
        self.push_component_spec(component.bind(state))
    }

    /// Strictly validates state against a named semantic UI component, binds
    /// the initial values, then pushes it into the application root.
    pub fn push_component_spec_checked_with_state(
        &mut self,
        component: UiComponentSpec,
        state: &FormState,
    ) -> io::Result<()> {
        let component = component
            .bind_checked(state)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_component_spec(component)
    }

    /// Parses a named text declarative UI component, binds initial values from
    /// state, and pushes it into the application root.
    pub fn push_component_text_with_state(
        &mut self,
        source: &str,
        state: &FormState,
    ) -> io::Result<()> {
        let component = parse_component_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.push_component_spec_with_state(component, state)
    }

    /// Loads a named text declarative UI component from disk, binds initial
    /// values from state, and pushes it into the application root.
    pub fn push_component_file_with_state<P: AsRef<Path>>(
        &mut self,
        path: P,
        state: &FormState,
    ) -> io::Result<()> {
        self.push_component_spec_with_state(load_component_spec(path)?, state)
    }

    /// Converts plain app data to form state, binds initial values into a
    /// semantic declarative UI root, and pushes it into the application root.
    ///
    /// This is an initial-value bridge only. Unlike modal form helpers, it does
    /// not write retained widget changes back to the app data.
    pub fn push_ui_spec_with_data<D: FormData + ?Sized>(
        &mut self,
        ui_spec: UiSpec,
        data: &D,
    ) -> io::Result<()> {
        let state = data.to_form_state();
        self.push_ui_spec_with_state(ui_spec, &state)
    }

    /// Parses a text declarative UI specification, converts plain app data to
    /// form state, and pushes the initially-bound UI into the application root.
    pub fn push_ui_text_with_data<D: FormData + ?Sized>(
        &mut self,
        source: &str,
        data: &D,
    ) -> io::Result<()> {
        let state = data.to_form_state();
        self.push_ui_text_with_state(source, &state)
    }

    /// Loads a text declarative UI specification from disk, converts plain app
    /// data to form state, and pushes the initially-bound UI into the
    /// application root.
    pub fn push_ui_file_with_data<P: AsRef<Path>, D: FormData + ?Sized>(
        &mut self,
        path: P,
        data: &D,
    ) -> io::Result<()> {
        let state = data.to_form_state();
        self.push_ui_file_with_state(path, &state)
    }

    /// Converts plain app data to form state, binds initial values into a named
    /// semantic UI component, and pushes it into the application root.
    pub fn push_component_spec_with_data<D: FormData + ?Sized>(
        &mut self,
        component: UiComponentSpec,
        data: &D,
    ) -> io::Result<()> {
        let state = data.to_form_state();
        self.push_component_spec_with_state(component, &state)
    }

    /// Parses a named text declarative UI component, converts plain app data to
    /// form state, and pushes the initially-bound component into the root.
    pub fn push_component_text_with_data<D: FormData + ?Sized>(
        &mut self,
        source: &str,
        data: &D,
    ) -> io::Result<()> {
        let state = data.to_form_state();
        self.push_component_text_with_state(source, &state)
    }

    /// Loads a named text declarative UI component from disk, converts plain app
    /// data to form state, and pushes the initially-bound component into the
    /// application root.
    pub fn push_component_file_with_data<P: AsRef<Path>, D: FormData + ?Sized>(
        &mut self,
        path: P,
        data: &D,
    ) -> io::Result<()> {
        let state = data.to_form_state();
        self.push_component_file_with_state(path, &state)
    }

    /// Session behavior used by built-in platform-driver helpers.
    ///
    /// This only affects methods that open [`AutoHostDriver`] internally, such
    /// as [`Self::run`], [`Self::render_once`], and the standard modal helper
    /// methods. Callers that pass custom drivers keep complete control through
    /// the `*_with_driver` and `*_with_drivers` APIs.
    #[must_use]
    pub const fn terminal_session_options(&self) -> TerminalSessionOptions {
        self.terminal_session_options
    }

    /// Sets session behavior for built-in platform-driver helpers.
    pub fn set_terminal_session_options(&mut self, options: TerminalSessionOptions) {
        self.terminal_session_options = options;
    }

    /// Builds the application with session behavior for built-in platform-driver helpers.
    #[must_use]
    pub const fn with_terminal_session_options(mut self, options: TerminalSessionOptions) -> Self {
        self.terminal_session_options = options;
        self
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.root.set_theme(theme);
    }

    pub fn set_status_line(&mut self, status_line: StatusLine) {
        self.root.set_status_line(status_line);
    }

    pub fn set_menu_bar(&mut self, menu_bar: MenuBar) {
        self.root.set_menu_bar(menu_bar);
    }

    /// Routes an event into the retained tree and returns a command when a
    /// focused widget activates one.
    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        self.root.handle_event(event)
    }

    fn inject_typed_text(&mut self, text: &str) -> bool {
        let mut inserted_any = false;
        for ch in text.chars() {
            inserted_any |= matches!(
                self.root.dispatch_event(&Event::Key(KeyEvent {
                    code: KeyCode::Char(ch),
                    modifiers: Modifiers::default(),
                })),
                EventDispatch::Consumed(_)
            );
        }
        inserted_any
    }

    fn set_display_size(&mut self, size: Size) {
        if self.bounds.size == size {
            return;
        }

        let bounds = Rect::new(
            self.bounds.left(),
            self.bounds.top(),
            size.width,
            size.height,
        );
        self.bounds = bounds;
        self.root.set_bounds(bounds);
    }

    /// Renders the current application state once with a caller-supplied
    /// output driver.
    ///
    /// The retained widget tree only ever produces a `Surface`, so alternate
    /// hosts can reuse the same UI without pretending to be an ANSI terminal.
    pub fn render_with_output<O: OutputDriver + ?Sized>(&self, output: &mut O) -> io::Result<()> {
        if self.root.take_full_repaint_requested() {
            output.invalidate_render_cache();
        }
        self.root.render_cached_with(|surface| {
            let cursor_position = self.root.text_cursor_position();
            if output.uses_software_mouse_cursor()
                && let Some(mouse_position) = self.last_mouse_position
            {
                let mut surface = surface.clone();
                overlay_software_mouse_cursor(&mut surface, mouse_position);
                return output.render(&surface, cursor_position);
            }
            output.render(surface, cursor_position)
        })
    }

    /// Renders the current application state once through a combined host
    /// driver.
    pub fn render_with_driver<D: HostDriver + ?Sized>(&self, driver: &mut D) -> io::Result<()> {
        let (_, output) = driver.try_split()?;
        self.render_with_output(output)
    }

    /// Renders the current application state once using the built-in platform
    /// output driver.
    pub fn render_once(&self) -> io::Result<()> {
        let mut driver = AutoHostDriver::autodetect_with_options(self.terminal_session_options);
        let (_, output) = driver.try_split()?;
        with_output_driver(output, |output| self.render_with_output(output))
    }

    /// Runs the application with caller-supplied input and output drivers.
    ///
    /// This is the public driver seam for alternative hosts such as emulated
    /// FV windows or embedded character displays with custom input hardware.
    pub fn run_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<()> {
        self.run_with_loop(input, output, |_| false).map(|_| ())
    }

    /// Runs the application with a caller-supplied combined host driver.
    pub fn run_with_driver<D: HostDriver + ?Sized>(&mut self, driver: &mut D) -> io::Result<()> {
        let (input, output) = driver.try_split()?;
        self.run_with_drivers(input, output)
    }

    /// Runs until the user exits explicitly or a widget emits a command while
    /// using caller-supplied drivers.
    pub fn run_until_command_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        self.run_with_loop(input, output, |_| true)
    }

    /// Runs until the user exits explicitly or a widget emits a command while
    /// using a combined host driver.
    pub fn run_until_command_with_driver<D: HostDriver + ?Sized>(
        &mut self,
        driver: &mut D,
    ) -> io::Result<Option<CommandId>> {
        let (input, output) = driver.try_split()?;
        self.run_until_command_with_drivers(input, output)
    }

    /// Runs one persistent command loop with caller-supplied drivers.
    ///
    /// Unlike repeatedly calling `run_until_command_with_drivers`, this keeps
    /// the driver session open across commands, which avoids unnecessary
    /// terminal teardown/re-entry and is therefore a better fit for nested
    /// modal helpers and slower connections.
    pub fn run_command_loop_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
        F: FnMut(&mut Self, CommandId, &mut I, &mut O) -> io::Result<bool>,
    >(
        &mut self,
        input: &mut I,
        output: &mut O,
        mut on_command: F,
    ) -> io::Result<()> {
        with_output_driver(output, |output| {
            let result = with_input_driver(input, |input| {
                self.set_display_size(output.size()?);
                loop {
                    let Some(command) = self.run_with_active_drivers(input, output, |_| true)?
                    else {
                        return Ok(());
                    };
                    if !on_command(self, command, input, output)? {
                        return Ok(());
                    }
                }
            });
            finish_with_cleanup(result, output.finish_session())
        })
    }

    /// Runs one persistent command loop with a combined host driver.
    pub fn run_command_loop_with_driver<
        D: HostDriver + ?Sized,
        F: FnMut(
            &mut Self,
            CommandId,
            &mut dyn InputDriver,
            &mut dyn OutputDriver,
        ) -> io::Result<bool>,
    >(
        &mut self,
        driver: &mut D,
        mut on_command: F,
    ) -> io::Result<()> {
        let (input, output) = driver.try_split()?;
        self.run_command_loop_with_drivers(input, output, |app, command, input, output| {
            on_command(app, command, input, output)
        })
    }

    /// Runs the application with the built-in platform driver.
    pub fn run(&mut self) -> io::Result<()> {
        let mut driver = AutoHostDriver::autodetect_with_options(self.terminal_session_options);
        self.run_with_driver(&mut driver)
    }

    /// Runs until the user exits explicitly or a widget emits a command using
    /// the built-in platform driver.
    pub fn run_until_command(&mut self) -> io::Result<Option<CommandId>> {
        let mut driver = AutoHostDriver::autodetect_with_options(self.terminal_session_options);
        self.run_until_command_with_driver(&mut driver)
    }

    fn with_auto_host_drivers<R>(
        &mut self,
        f: impl FnOnce(&mut Self, &mut dyn InputDriver, &mut dyn OutputDriver) -> io::Result<R>,
    ) -> io::Result<R> {
        let mut driver = AutoHostDriver::autodetect_with_options(self.terminal_session_options);
        let (input, output) = driver.try_split()?;
        f(self, input, output)
    }

    /// Executes one dialog-like child modally and returns the terminating
    /// command.
    ///
    /// This is the main Pascal-style nested dialog helper for callers that
    /// want a ready-made modal flow instead of managing retained-tree state
    /// manually.
    pub fn execute_modal_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        child: impl Into<WidgetNode>,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        let child = child.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }

        let result = self.run_with_loop(input, output, |_| true);
        let _ = self.root.end_modal(child_id);
        result
    }

    /// Executes one dialog-like child modally using the built-in platform
    /// drivers.
    pub fn execute_modal(&mut self, child: impl Into<WidgetNode>) -> io::Result<Option<CommandId>> {
        self.with_auto_host_drivers(|app, input, output| {
            app.execute_modal_with_drivers(child, input, output)
        })
    }

    /// Displays a standard FV-style message box and returns a typed result.
    pub fn message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: MessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<MessageBoxResult> {
        self.execute_modal_with_drivers(message_box, input, output)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FV-style message box with the built-in platform
    /// drivers.
    pub fn message_box(&mut self, message_box: MessageBox) -> io::Result<MessageBoxResult> {
        self.execute_modal(message_box)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FV-style timed message box and returns a typed result.
    pub fn timed_message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: TimedMessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<MessageBoxResult> {
        self.execute_modal_with_drivers(message_box, input, output)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FV-style timed message box with the built-in platform
    /// drivers.
    pub fn timed_message_box(
        &mut self,
        message_box: TimedMessageBox,
    ) -> io::Result<MessageBoxResult> {
        self.execute_modal(message_box)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FV-style input box and returns a typed result with
    /// the final text.
    pub fn input_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input_box: InputBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<InputBoxResult> {
        let input_id = input_box.input_id();
        let child: WidgetNode = input_box.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .input_line_text_value(input_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(InputBoxResult::from_command(result, value))
    }

    /// Displays a standard FV-style input box with the built-in platform drivers.
    pub fn input_box(&mut self, input_box: InputBox) -> io::Result<InputBoxResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.input_box_with_drivers(input_box, input, output)
        })
    }

    /// Displays a semantic declarative form dialog and returns its final field
    /// values together with the terminating command.
    pub fn form_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        form_dialog: FormDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let fields = form_dialog.fields().to_vec();
        let actions = form_dialog.actions().to_vec();
        let child: WidgetNode = form_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let values = FormValues::collect(&fields, |field| match field.kind() {
            crate::declarative::FormFieldKind::Text => {
                self.root.input_line_text_value(field.control_id())
            }
            crate::declarative::FormFieldKind::Bool => self
                .root
                .check_boxes_checked_mask_value(field.control_id())
                .map(|mask| (mask & 1 != 0).to_string()),
            crate::declarative::FormFieldKind::Choice => self
                .root
                .radio_buttons_selected_value(field.control_id())
                .map(|selected| selected.to_string()),
            crate::declarative::FormFieldKind::Select => self
                .root
                .drop_down_selected_value(field.control_id())
                .map(|selected| selected.to_string()),
        });
        let _ = self.root.end_modal(child_id);
        let result = result?;
        let action = result.and_then(|command| {
            actions
                .iter()
                .find(|action| action.command() == command)
                .map(FormActionResult::from_action)
        });
        Ok(FormDialogResult::new_with_action_result(
            result, action, values,
        ))
    }

    /// Displays a semantic declarative form dialog with the built-in platform
    /// drivers.
    pub fn form_dialog(&mut self, form_dialog: FormDialog) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_dialog_with_drivers(form_dialog, input, output)
        })
    }

    /// Validates, builds, and displays a semantic declarative form
    /// specification using the supplied drivers.
    pub fn form_spec_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        form_spec: FormSpec,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let form_dialog = form_spec
            .build()
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.form_dialog_with_drivers(form_dialog, input, output)
    }

    /// Validates, builds, and displays a semantic declarative form
    /// specification with the built-in platform drivers.
    pub fn form_spec(&mut self, form_spec: FormSpec) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_spec_with_drivers(form_spec, input, output)
        })
    }

    /// Parses, validates, builds, and displays a text declarative form
    /// specification using the supplied drivers.
    pub fn form_text_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        source: &str,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let form_spec = parse_form_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.form_spec_with_drivers(form_spec, input, output)
    }

    /// Parses, validates, builds, and displays a text declarative form
    /// specification with the built-in platform drivers.
    pub fn form_text(&mut self, source: &str) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_text_with_drivers(source, input, output)
        })
    }

    /// Loads, parses, validates, builds, and displays a text declarative form
    /// specification from disk using the supplied drivers.
    pub fn form_file_with_drivers<
        P: AsRef<Path>,
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        path: P,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        self.form_spec_with_drivers(load_form_spec(path)?, input, output)
    }

    /// Loads, parses, validates, builds, and displays a text declarative form
    /// specification from disk with the built-in platform drivers.
    pub fn form_file<P: AsRef<Path>>(&mut self, path: P) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_file_with_drivers(path, input, output)
        })
    }

    /// Binds a semantic declarative form specification from state, displays it
    /// using the supplied drivers, and writes accepted results back to state.
    pub fn form_spec_with_state_and_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        form_spec: FormSpec,
        state: &mut FormState,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let result = self.form_spec_with_drivers(form_spec.bind(state), input, output)?;
        let _ = result.apply_accepted_to_state(state);
        Ok(result)
    }

    /// Binds a semantic declarative form specification from state, displays it
    /// with the built-in platform drivers, and writes accepted results back to
    /// state.
    pub fn form_spec_with_state(
        &mut self,
        form_spec: FormSpec,
        state: &mut FormState,
    ) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_spec_with_state_and_drivers(form_spec, state, input, output)
        })
    }

    /// Parses a text declarative form specification, binds it from state,
    /// displays it using the supplied drivers, and writes accepted results back
    /// to state.
    pub fn form_text_with_state_and_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        source: &str,
        state: &mut FormState,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let form_spec = parse_form_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.form_spec_with_state_and_drivers(form_spec, state, input, output)
    }

    /// Parses a text declarative form specification, binds it from state,
    /// displays it with the built-in platform drivers, and writes accepted
    /// results back to state.
    pub fn form_text_with_state(
        &mut self,
        source: &str,
        state: &mut FormState,
    ) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_text_with_state_and_drivers(source, state, input, output)
        })
    }

    /// Loads a text declarative form specification from disk, binds it from
    /// state, displays it using the supplied drivers, and writes accepted
    /// results back to state.
    pub fn form_file_with_state_and_drivers<
        P: AsRef<Path>,
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        path: P,
        state: &mut FormState,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        self.form_spec_with_state_and_drivers(load_form_spec(path)?, state, input, output)
    }

    /// Loads a text declarative form specification from disk, binds it from
    /// state, displays it with the built-in platform drivers, and writes
    /// accepted results back to state.
    pub fn form_file_with_state<P: AsRef<Path>>(
        &mut self,
        path: P,
        state: &mut FormState,
    ) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_file_with_state_and_drivers(path, state, input, output)
        })
    }

    /// Converts plain app data to form state, displays a semantic declarative
    /// form using the supplied drivers, and writes accepted results back to the
    /// app data.
    pub fn form_spec_with_data_and_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
        D: FormData + ?Sized,
    >(
        &mut self,
        form_spec: FormSpec,
        data: &mut D,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let mut state = data.to_form_state();
        let result = self.form_spec_with_state_and_drivers(form_spec, &mut state, input, output)?;
        if result.accepted() {
            data.update_from_form_state(&state)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        }
        Ok(result)
    }

    /// Converts plain app data to form state, displays a semantic declarative
    /// form with the built-in platform drivers, and writes accepted results
    /// back to the app data.
    pub fn form_spec_with_data<D: FormData + ?Sized>(
        &mut self,
        form_spec: FormSpec,
        data: &mut D,
    ) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_spec_with_data_and_drivers(form_spec, data, input, output)
        })
    }

    /// Parses a text declarative form specification, converts plain app data to
    /// form state, displays it using the supplied drivers, and writes accepted
    /// results back to the app data.
    pub fn form_text_with_data_and_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
        D: FormData + ?Sized,
    >(
        &mut self,
        source: &str,
        data: &mut D,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        let form_spec = parse_form_spec(source)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        self.form_spec_with_data_and_drivers(form_spec, data, input, output)
    }

    /// Parses a text declarative form specification, converts plain app data to
    /// form state, displays it with the built-in platform drivers, and writes
    /// accepted results back to the app data.
    pub fn form_text_with_data<D: FormData + ?Sized>(
        &mut self,
        source: &str,
        data: &mut D,
    ) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_text_with_data_and_drivers(source, data, input, output)
        })
    }

    /// Loads a text declarative form specification from disk, converts plain app
    /// data to form state, displays it using the supplied drivers, and writes
    /// accepted results back to the app data.
    pub fn form_file_with_data_and_drivers<
        P: AsRef<Path>,
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
        D: FormData + ?Sized,
    >(
        &mut self,
        path: P,
        data: &mut D,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FormDialogResult> {
        self.form_spec_with_data_and_drivers(load_form_spec(path)?, data, input, output)
    }

    /// Loads a text declarative form specification from disk, converts plain app
    /// data to form state, displays it with the built-in platform drivers, and
    /// writes accepted results back to the app data.
    pub fn form_file_with_data<P: AsRef<Path>, D: FormData + ?Sized>(
        &mut self,
        path: P,
        data: &mut D,
    ) -> io::Result<FormDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.form_file_with_data_and_drivers(path, data, input, output)
        })
    }

    /// Displays an FV-style file dialog and returns a typed result with the
    /// resolved selected path.
    pub fn file_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        file_dialog: FileDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<FileDialogResult> {
        let dialog_id = file_dialog.id();
        let child: WidgetNode = file_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .file_dialog_selected_path_value(dialog_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(FileDialogResult::from_command(result, value))
    }

    /// Displays an FV-style file dialog with the built-in platform drivers.
    pub fn file_dialog(&mut self, file_dialog: FileDialog) -> io::Result<FileDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.file_dialog_with_drivers(file_dialog, input, output)
        })
    }

    /// Displays an FV-style list dialog and returns a typed result with the
    /// final item set and currently selected row.
    pub fn list_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        list_dialog: ListDlg,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<ListDialogResult> {
        let dialog_id = list_dialog.id();
        let child: WidgetNode = list_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let items = self
            .root
            .list_dlg_items_value(dialog_id)
            .unwrap_or_default();
        let selected = self.root.list_dlg_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(ListDialogResult::from_command(result, items, selected))
    }

    /// Displays an FV-style list dialog with the built-in platform drivers.
    pub fn list_dialog(&mut self, list_dialog: ListDlg) -> io::Result<ListDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.list_dialog_with_drivers(list_dialog, input, output)
        })
    }

    /// Displays an FV-style window list and raises the selected top-level
    /// window/edit-window on `OK`.
    pub fn window_list_with_drivers_and_captions<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        input: &mut I,
        output: &mut O,
        captions: WindowListCaptions,
    ) -> io::Result<WindowListResult> {
        let entries = self.root.top_level_window_entries();
        if entries.is_empty() {
            return Ok(WindowListResult::NoWindows);
        }

        let labels = entries
            .iter()
            .map(|entry| {
                if entry.hidden {
                    format!("{}{}", entry.title, captions.hidden_marker)
                } else {
                    entry.title.clone()
                }
            })
            .collect::<Vec<_>>();
        let result = self.list_dialog_with_drivers(
            ListDlg::new(
                WidgetId::new(WINDOW_LIST_DIALOG_ID),
                captions.title,
                captions.list_label,
                labels,
                ListDialogOptions::empty(),
            ),
            input,
            output,
        )?;

        match result {
            ListDialogResult::Ok(state) => {
                let Some(entry) = state.selected.and_then(|index| entries.get(index)).cloned()
                else {
                    return Ok(WindowListResult::Dismissed);
                };
                let _ = self.root.activate_top_level_window(entry.id);
                Ok(WindowListResult::Selected(entry))
            }
            ListDialogResult::Cancel(_) => Ok(WindowListResult::Cancel),
            ListDialogResult::Dismissed(_) => Ok(WindowListResult::Dismissed),
            ListDialogResult::Help(_) | ListDialogResult::Command { .. } => {
                Ok(WindowListResult::Dismissed)
            }
        }
    }

    /// Displays an FV-style window list using default English captions.
    pub fn window_list_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<WindowListResult> {
        self.window_list_with_drivers_and_captions(input, output, WindowListCaptions::default())
    }

    /// Displays an FV-style window list with the built-in platform drivers.
    pub fn window_list(&mut self) -> io::Result<WindowListResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.window_list_with_drivers(input, output)
        })
    }

    /// Displays an FV-style window list with custom captions using the
    /// built-in platform drivers.
    pub fn window_list_with_captions(
        &mut self,
        captions: WindowListCaptions,
    ) -> io::Result<WindowListResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.window_list_with_drivers_and_captions(input, output, captions)
        })
    }

    /// Builds command-palette entries from the current menu bar and active
    /// status-line definition.
    #[must_use]
    pub fn command_palette_entries(&self) -> Vec<CommandPaletteEntry> {
        self.command_palette_entries_with_options(CommandPaletteOptions::default())
    }

    /// Builds command-palette entries from selected command surfaces.
    #[must_use]
    pub fn command_palette_entries_with_options(
        &self,
        options: CommandPaletteOptions,
    ) -> Vec<CommandPaletteEntry> {
        self.root.command_palette_entries_with_options(options)
    }

    /// Builds command-palette entries from application action metadata.
    #[must_use]
    pub fn command_palette_entries_from_actions(
        &self,
        actions: &ActionRegistry,
    ) -> Vec<CommandPaletteEntry> {
        self.command_palette_entries_from_actions_with_options(
            actions,
            CommandPaletteOptions::default(),
        )
    }

    /// Builds command-palette entries from application action metadata with
    /// explicit palette options.
    #[must_use]
    pub fn command_palette_entries_from_actions_with_options(
        &self,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> Vec<CommandPaletteEntry> {
        actions.command_palette_entries_with_options(options)
    }

    /// Builds command-palette entries from menu/status surfaces and then
    /// supplements them with action-registry metadata.
    #[must_use]
    pub fn command_palette_entries_with_actions(
        &self,
        actions: &ActionRegistry,
    ) -> Vec<CommandPaletteEntry> {
        self.command_palette_entries_with_actions_and_options(
            actions,
            CommandPaletteOptions::default(),
        )
    }

    /// Builds command-palette entries from menu/status surfaces and then
    /// supplements them with action-registry metadata using explicit palette
    /// options.
    #[must_use]
    pub fn command_palette_entries_with_actions_and_options(
        &self,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> Vec<CommandPaletteEntry> {
        self.root
            .command_palette_entries_with_actions(actions, options)
    }

    /// Creates a command palette from the current menu/status command surface.
    ///
    /// Applications can append custom commands with
    /// [`CommandPalette::with_entries`] before executing the palette.
    #[must_use]
    pub fn command_palette_from_surfaces(
        &self,
        id: WidgetId,
        title: impl Into<String>,
    ) -> CommandPalette {
        self.command_palette_from_surfaces_with_options(id, title, CommandPaletteOptions::default())
    }

    /// Creates a command palette from selected command surfaces.
    #[must_use]
    pub fn command_palette_from_surfaces_with_options(
        &self,
        id: WidgetId,
        title: impl Into<String>,
        options: CommandPaletteOptions,
    ) -> CommandPalette {
        CommandPalette::new(
            id,
            title,
            self.command_palette_entries_with_options(options),
        )
        .with_full_command_path(options.show_full_command_path())
        .with_hotkeys(options.show_hotkeys())
    }

    /// Creates a command palette from application action metadata.
    #[must_use]
    pub fn command_palette_from_actions(
        &self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
    ) -> CommandPalette {
        self.command_palette_from_actions_with_options(
            id,
            title,
            actions,
            CommandPaletteOptions::default(),
        )
    }

    /// Creates a command palette from application action metadata with
    /// explicit palette options.
    #[must_use]
    pub fn command_palette_from_actions_with_options(
        &self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> CommandPalette {
        CommandPalette::new(
            id,
            title,
            self.command_palette_entries_from_actions_with_options(actions, options),
        )
        .with_full_command_path(options.show_full_command_path())
        .with_hotkeys(options.show_hotkeys())
    }

    /// Creates a command palette from menu/status surfaces plus action
    /// registry metadata.
    #[must_use]
    pub fn command_palette_from_surfaces_and_actions(
        &self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
    ) -> CommandPalette {
        self.command_palette_from_surfaces_and_actions_with_options(
            id,
            title,
            actions,
            CommandPaletteOptions::default(),
        )
    }

    /// Creates a command palette from menu/status surfaces plus action
    /// registry metadata with explicit palette options.
    #[must_use]
    pub fn command_palette_from_surfaces_and_actions_with_options(
        &self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> CommandPalette {
        CommandPalette::new(
            id,
            title,
            self.command_palette_entries_with_actions_and_options(actions, options),
        )
        .with_full_command_path(options.show_full_command_path())
        .with_hotkeys(options.show_hotkeys())
    }

    fn dispatch_command_palette_selection(
        &mut self,
        command: CommandId,
    ) -> CommandPaletteDispatchResult {
        match self.root.handle_event(&Event::Command(command)) {
            Some(bubbled) => CommandPaletteDispatchResult::Bubbled(bubbled),
            None => CommandPaletteDispatchResult::Dispatched(command),
        }
    }

    /// Displays a live-filtered command palette and returns the selected
    /// command on `OK`.
    pub fn command_palette_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        command_palette: CommandPalette,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteResult> {
        let command_palette =
            command_palette.with_command_filter(|command| self.root.is_command_enabled(command));
        let dialog_id = command_palette.id();
        let child: WidgetNode = command_palette.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let selected = self.root.command_palette_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(match result {
            Some(CM_OK) => selected
                .map(CommandPaletteResult::Selected)
                .unwrap_or(CommandPaletteResult::Dismissed),
            Some(CM_CANCEL) => CommandPaletteResult::Cancel,
            Some(command) => CommandPaletteResult::Command(command),
            None => CommandPaletteResult::Dismissed,
        })
    }

    /// Displays a command palette with the built-in platform drivers.
    pub fn command_palette(
        &mut self,
        command_palette: CommandPalette,
    ) -> io::Result<CommandPaletteResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.command_palette_with_drivers(command_palette, input, output)
        })
    }

    /// Displays a command palette and dispatches the selected command through
    /// the retained root command path.
    pub fn dispatch_command_palette_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        command_palette: CommandPalette,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let result = self.command_palette_with_drivers(command_palette, input, output)?;
        Ok(match result {
            CommandPaletteResult::Selected(command) => {
                self.dispatch_command_palette_selection(command)
            }
            CommandPaletteResult::Cancel => CommandPaletteDispatchResult::Cancel,
            CommandPaletteResult::Dismissed => CommandPaletteDispatchResult::Dismissed,
            CommandPaletteResult::Command(command) => {
                CommandPaletteDispatchResult::Command(command)
            }
        })
    }

    /// Displays a command palette with the built-in platform drivers and dispatches
    /// the selected command through the retained root command path.
    pub fn dispatch_command_palette(
        &mut self,
        command_palette: CommandPalette,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.dispatch_command_palette_with_drivers(command_palette, input, output)
        })
    }

    /// Displays a surface-derived command palette and dispatches the selected
    /// command through the retained root command path.
    pub fn dispatch_command_palette_from_surfaces_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette = self.command_palette_from_surfaces(id, title);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays a surface-derived command palette with explicit palette
    /// options and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_from_surfaces_with_options_and_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        options: CommandPaletteOptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette = self.command_palette_from_surfaces_with_options(id, title, options);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays an action-registry command palette and dispatches the selected
    /// command through the retained root command path.
    pub fn dispatch_command_palette_from_actions_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette = self.command_palette_from_actions(id, title, actions);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays an action-registry command palette with explicit palette
    /// options and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_from_actions_with_options_and_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette =
            self.command_palette_from_actions_with_options(id, title, actions, options);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays a surface/action-derived command palette and dispatches the
    /// selected command through the retained root command path.
    pub fn dispatch_command_palette_from_surfaces_and_actions_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette = self.command_palette_from_surfaces_and_actions(id, title, actions);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays a surface/action-derived command palette with explicit palette
    /// options and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_from_surfaces_and_actions_with_options_and_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette = self
            .command_palette_from_surfaces_and_actions_with_options(id, title, actions, options);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays a surface-derived command palette with the built-in platform
    /// drivers and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_from_surfaces(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.dispatch_command_palette_from_surfaces_with_options(
            id,
            title,
            CommandPaletteOptions::default(),
        )
    }

    /// Displays a surface-derived command palette with the built-in platform
    /// drivers and explicit palette options, then dispatches the selected
    /// command through the retained root command path.
    pub fn dispatch_command_palette_from_surfaces_with_options(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        options: CommandPaletteOptions,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.dispatch_command_palette_from_surfaces_with_options_and_drivers(
                id, title, options, input, output,
            )
        })
    }

    /// Displays an action-registry command palette with the built-in platform
    /// drivers and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_from_actions(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.dispatch_command_palette_from_actions_with_options(
            id,
            title,
            actions,
            CommandPaletteOptions::default(),
        )
    }

    /// Displays an action-registry command palette with the built-in platform
    /// drivers and explicit palette options, then dispatches the selected
    /// command through the retained root command path.
    pub fn dispatch_command_palette_from_actions_with_options(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.dispatch_command_palette_from_actions_with_options_and_drivers(
                id, title, actions, options, input, output,
            )
        })
    }

    /// Displays a surface/action-derived command palette with the built-in platform
    /// drivers and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_from_surfaces_and_actions(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.dispatch_command_palette_from_surfaces_and_actions_with_options(
            id,
            title,
            actions,
            CommandPaletteOptions::default(),
        )
    }

    /// Displays a surface/action-derived command palette with the built-in platform
    /// drivers and explicit palette options, then dispatches the selected
    /// command through the retained root command path.
    pub fn dispatch_command_palette_from_surfaces_and_actions_with_options(
        &mut self,
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.dispatch_command_palette_from_surfaces_and_actions_with_options_and_drivers(
                id, title, actions, options, input, output,
            )
        })
    }

    /// Displays an FV-style color dialog and returns a typed result with the
    /// currently edited theme.
    pub fn color_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        color_dialog: ColorDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<ColorDialogResult> {
        if color_dialog.theme().mode != ThemeMode::Color {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "color dialog is only available when the dialog theme uses ThemeMode::Color",
            ));
        }
        let dialog_id = color_dialog.id();
        let child: WidgetNode = color_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let theme = self
            .root
            .color_dialog_theme_value(dialog_id)
            .unwrap_or_else(|| *self.root.theme());
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(ColorDialogResult::from_command(result, theme))
    }

    /// Displays an FV-style color dialog with the built-in platform drivers.
    pub fn color_dialog(&mut self, color_dialog: ColorDialog) -> io::Result<ColorDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.color_dialog_with_drivers(color_dialog, input, output)
        })
    }

    /// Displays a special-character picker dialog and returns a typed result
    /// with the currently selected character snapshot.
    pub fn special_char_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        special_char_dialog: SpecialCharDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<SpecialCharDialogResult> {
        let dialog_id = special_char_dialog.id();
        let child: WidgetNode = special_char_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let selected = self.root.special_char_dialog_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(SpecialCharDialogResult::from_command(result, selected))
    }

    /// Displays a special-character picker dialog with the built-in platform
    /// drivers.
    pub fn special_char_dialog(
        &mut self,
        special_char_dialog: SpecialCharDialog,
    ) -> io::Result<SpecialCharDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.special_char_dialog_with_drivers(special_char_dialog, input, output)
        })
    }

    /// Displays a special-character picker and, on `OK`, injects the selected
    /// character into the currently focused widget as ordinary typed input.
    pub fn insert_special_character_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        special_char_dialog: SpecialCharDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<InsertSpecialCharacterResult> {
        let result = self.special_char_dialog_with_drivers(special_char_dialog, input, output)?;
        Ok(match result {
            SpecialCharDialogResult::Ok(Some(text)) => {
                if self.inject_typed_text(&text) {
                    InsertSpecialCharacterResult::Inserted(text)
                } else {
                    InsertSpecialCharacterResult::AcceptedNotInserted(text)
                }
            }
            SpecialCharDialogResult::Ok(None) => InsertSpecialCharacterResult::Dismissed(None),
            SpecialCharDialogResult::Cancel(selected) => {
                InsertSpecialCharacterResult::Cancel(selected)
            }
            SpecialCharDialogResult::Dismissed(selected) => {
                InsertSpecialCharacterResult::Dismissed(selected)
            }
            SpecialCharDialogResult::Command { command, selected } => {
                InsertSpecialCharacterResult::Command { command, selected }
            }
        })
    }

    /// Displays a special-character picker with the built-in platform drivers and,
    /// on `OK`, injects the selected character into the currently focused
    /// widget as ordinary typed input.
    pub fn insert_special_character(
        &mut self,
        special_char_dialog: SpecialCharDialog,
    ) -> io::Result<InsertSpecialCharacterResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.insert_special_character_with_drivers(special_char_dialog, input, output)
        })
    }

    /// Displays an FV-style change-directory dialog and returns a typed result
    /// with the selected directory string.
    pub fn ch_dir_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        ch_dir_dialog: ChDirDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<ChDirDialogResult> {
        let dialog_id = ch_dir_dialog.id();
        let child: WidgetNode = ch_dir_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .ch_dir_dialog_selected_directory_value(dialog_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(ChDirDialogResult::from_command(result, value))
    }

    /// Displays an FV-style change-directory dialog with the built-in platform
    /// drivers.
    pub fn ch_dir_dialog(&mut self, ch_dir_dialog: ChDirDialog) -> io::Result<ChDirDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.ch_dir_dialog_with_drivers(ch_dir_dialog, input, output)
        })
    }

    /// Displays the standard FV-style `SaveAs` helper and returns whether the
    /// user completed it successfully plus the resulting file path.
    pub fn save_as_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<SaveAsResult> {
        self.save_as_with_drivers_and_captions(
            initial_path,
            history_id,
            SaveAsCaptions::default(),
            input,
            output,
        )
    }

    /// Displays the standard FV-style `SaveAs` helper with translatable
    /// built-in dialog and message-box captions.
    pub fn save_as_with_drivers_and_captions<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
        captions: SaveAsCaptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<SaveAsResult> {
        let initial_path = initial_path.into();
        let dialog = FileDialog::new(
            WidgetId::new(SAVE_AS_DIALOG_ID),
            "*",
            captions.dialog_title.clone(),
            captions.file_name_label.clone(),
            FD_OK_BUTTON | FD_HELP_BUTTON,
            history_id,
        )
        .with_captions(captions.file_dialog.clone())
        .with_file_name_text(initial_path.clone())
        .with_help_ctx(HC_SAVE_AS);
        let path = match self.file_dialog_with_drivers(dialog, input, output)? {
            FileDialogResult::Open(path) => path,
            result => return Ok(SaveAsResult::Cancel(result.path().to_string())),
        };
        if !Path::new(&path).exists() {
            return Ok(SaveAsResult::Saved(path));
        }

        let replace_prompt = format!(
            "{}\n\n{}",
            captions.replace_prompt,
            shrink_path_for_prompt(&path, 33)
        );
        let confirmation = self.message_box_with_drivers(
            MessageBox::new(
                WidgetId::new(SAVE_AS_MESSAGE_BOX_ID),
                replace_prompt,
                MF_CONFIRMATION | MF_OK_CANCEL,
            )
            .with_captions(captions.replace_message_box)
            .with_help_ctx(HC_NO_CONTEXT),
            input,
            output,
        )?;
        if confirmation == MessageBoxResult::Ok {
            Ok(SaveAsResult::Saved(path))
        } else {
            Ok(SaveAsResult::Cancel(path))
        }
    }

    /// Displays the standard FV-style `SaveAs` helper with the built-in platform
    /// drivers.
    pub fn save_as(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
    ) -> io::Result<SaveAsResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.save_as_with_drivers(initial_path, history_id, input, output)
        })
    }

    /// Displays the standard FV-style `SaveAs` helper with the built-in platform
    /// drivers and translatable built-in captions.
    pub fn save_as_with_captions(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
        captions: SaveAsCaptions,
    ) -> io::Result<SaveAsResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.save_as_with_drivers_and_captions(initial_path, history_id, captions, input, output)
        })
    }

    /// Displays the standard FV-style `SelectDir` helper and returns whether
    /// the user completed it successfully plus the resulting directory.
    pub fn select_dir_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<SelectDirResult> {
        self.select_dir_with_drivers_and_captions(
            initial_directory,
            history_id,
            SelectDirCaptions::default(),
            input,
            output,
        )
    }

    /// Displays the standard FV-style `SelectDir` helper with translatable
    /// built-in dialog and message-box captions.
    pub fn select_dir_with_drivers_and_captions<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
        captions: SelectDirCaptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<SelectDirResult> {
        let old_directory =
            std::env::current_dir().unwrap_or_else(|_| Path::new("/").to_path_buf());
        let mut seed = initial_directory.into();
        if seed.trim().is_empty() {
            seed = old_directory.display().to_string();
        }

        loop {
            let dialog = ChDirDialog::new(WidgetId::new(CHANGE_DIR_DIALOG_ID), history_id)
                .with_captions(captions.dialog.clone())
                .with_help_ctx(HC_CHANGE_DIR)
                .with_directory(&seed);
            let directory = match self.ch_dir_dialog_with_drivers(dialog, input, output)? {
                ChDirDialogResult::Ok(directory) => directory,
                result => {
                    let _ = std::env::set_current_dir(&old_directory);
                    return Ok(SelectDirResult::Cancel(result.directory().to_string()));
                }
            };

            if std::env::set_current_dir(Path::new(&directory)).is_ok() {
                let selected = std::env::current_dir()
                    .unwrap_or_else(|_| Path::new(&directory).to_path_buf())
                    .display()
                    .to_string();
                let _ = std::env::set_current_dir(&old_directory);
                return Ok(SelectDirResult::Selected(
                    if selected.ends_with(std::path::MAIN_SEPARATOR) {
                        selected
                    } else {
                        format!("{selected}{}", std::path::MAIN_SEPARATOR)
                    },
                ));
            }

            let _ = self.message_box_with_drivers(
                MessageBox::new(
                    WidgetId::new(CHANGE_DIR_MESSAGE_BOX_ID),
                    captions.invalid_directory_message.clone(),
                    MF_ERROR | MF_OK_BUTTON,
                )
                .with_captions(captions.invalid_directory_message_box.clone())
                .with_help_ctx(HC_NO_CONTEXT),
                input,
                output,
            )?;
            seed = directory;
            let _ = std::env::set_current_dir(&old_directory);
        }
    }

    /// Displays the standard FV-style `SelectDir` helper with the built-in
    /// platform drivers.
    pub fn select_dir(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
    ) -> io::Result<SelectDirResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.select_dir_with_drivers(initial_directory, history_id, input, output)
        })
    }

    /// Displays the standard FV-style `SelectDir` helper with the built-in
    /// platform drivers and translatable built-in captions.
    pub fn select_dir_with_captions(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
        captions: SelectDirCaptions,
    ) -> io::Result<SelectDirResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.select_dir_with_drivers_and_captions(
                initial_directory,
                history_id,
                captions,
                input,
                output,
            )
        })
    }

    /// Opens the standard FV-style color dialog seeded from the current app
    /// theme and returns a typed result with the accepted or restored theme.
    pub fn edit_colors_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<EditColorsResult> {
        let original_theme = *self.root.theme();
        if original_theme.mode != ThemeMode::Color {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "color dialog is only available when the application uses ThemeMode::Color",
            ));
        }
        let dialog = ColorDialog::new(WidgetId::new(COLOR_DIALOG_ID), original_theme);
        let dialog_id = dialog.id();
        let child: WidgetNode = dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }

        loop {
            let result = self.run_with_loop(input, output, |_| true)?;
            let theme = self
                .root
                .color_dialog_theme_value(dialog_id)
                .unwrap_or(original_theme);

            match result {
                Some(CM_COLOR_APPLY) => {
                    self.set_theme(theme);
                }
                Some(CM_OK) => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(theme);
                    return Ok(EditColorsResult::Accepted(theme));
                }
                Some(CM_CANCEL) | None => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(original_theme);
                    return Ok(EditColorsResult::Cancel(original_theme));
                }
                Some(_) => {}
            }
        }
    }

    /// Opens the standard FV-style color dialog with the built-in platform
    /// drivers.
    pub fn edit_colors(&mut self) -> io::Result<EditColorsResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.edit_colors_with_drivers(input, output)
        })
    }

    fn run_with_loop<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
        stop_on_command: impl Fn(CommandId) -> bool,
    ) -> io::Result<Option<CommandId>> {
        with_output_driver(output, |output| {
            let result = with_input_driver(input, |input| {
                self.set_display_size(output.size()?);
                self.run_with_active_drivers(input, output, stop_on_command)
            });
            finish_with_cleanup(result, output.finish_session())
        })
    }

    fn run_with_active_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
        stop_on_command: impl Fn(CommandId) -> bool,
    ) -> io::Result<Option<CommandId>> {
        loop {
            self.render_with_output(output)?;

            if let EventDispatch::Consumed(Some(command)) = self.root.dispatch_periodic() {
                if stop_on_command(command) {
                    return Ok(Some(command));
                }
                continue;
            }

            let event = if let Some(timeout) = periodic_redraw_timeout(&self.root) {
                match input.read_event_timeout(timeout)? {
                    Some(event) => event,
                    None => match self.root.dispatch_periodic() {
                        EventDispatch::Consumed(Some(command)) => {
                            if stop_on_command(command) {
                                return Ok(Some(command));
                            }
                            continue;
                        }
                        EventDispatch::Consumed(None) | EventDispatch::Continue => continue,
                    },
                }
            } else {
                input.read_event()?
            };
            if let Event::Resize(size) = event {
                self.set_display_size(size);
                self.last_mouse_position = None;
                continue;
            }
            if let Event::Mouse(mouse) = event {
                self.last_mouse_position = Some(mouse_event_position(mouse));
            }

            match self.root.dispatch_event(&event) {
                EventDispatch::Consumed(Some(command)) => {
                    if stop_on_command(command) {
                        return Ok(Some(command));
                    }
                }
                EventDispatch::Consumed(None) => continue,
                EventDispatch::Continue => {
                    if should_exit(&event) {
                        return Ok(None);
                    }
                }
            }
        }
    }
}

impl Default for Application {
    fn default() -> Self {
        Self::new("fvision", Rect::new(0, 0, 80, 25))
    }
}

fn should_exit(event: &Event) -> bool {
    matches!(
        event,
        Event::Key(KeyEvent {
            code: KeyCode::Char('q' | 'Q'),
            modifiers,
        }) if *modifiers == Modifiers::default()
    )
}

fn mouse_event_position(mouse: MouseEvent) -> Point {
    match mouse {
        MouseEvent::Down { position, .. }
        | MouseEvent::Up { position, .. }
        | MouseEvent::Move { position }
        | MouseEvent::Drag { position, .. }
        | MouseEvent::ScrollUp { position }
        | MouseEvent::ScrollDown { position } => position,
    }
}

fn overlay_software_mouse_cursor(surface: &mut crate::core::Surface, position: Point) {
    if position.x < 0 || position.y < 0 {
        return;
    }
    let (x, y) = (position.x as u16, position.y as u16);
    let Some(cell) = surface.get(x, y).cloned() else {
        return;
    };
    let _ = surface.set(
        x,
        y,
        Cell {
            symbol: cell.symbol,
            style: software_mouse_cursor_style(),
        },
    );
}

const fn software_mouse_cursor_style() -> Style {
    Style::new(Color::Rgb(0x00, 0x00, 0x00), Color::Rgb(0xFF, 0xFF, 0xFF))
}

fn periodic_redraw_timeout(root: &Root) -> Option<Duration> {
    if !root.has_periodic_updates() {
        return None;
    }

    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let nanos = elapsed.subsec_nanos();
    Some(if nanos == 0 {
        Duration::from_secs(1)
    } else {
        Duration::from_nanos(1_000_000_000_u64 - u64::from(nanos))
    })
}

fn shrink_path_for_prompt(path: &str, width: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= width {
        return path.to_string();
    }
    if width <= 3 {
        return chars.into_iter().take(width).collect();
    }
    let left = (width - 1) / 2;
    let right = width - left - 1;
    let mut output: String = chars.iter().take(left).collect();
    output.push('~');
    output.extend(chars.iter().rev().take(right).rev());
    output
}

fn with_input_driver<I: InputDriver + ?Sized, T>(
    input: &mut I,
    operation: impl FnOnce(&mut I) -> io::Result<T>,
) -> io::Result<T> {
    input.enter()?;
    let result = operation(input);
    finish_with_cleanup(result, input.exit())
}

fn with_output_driver<O: OutputDriver + ?Sized, T>(
    output: &mut O,
    operation: impl FnOnce(&mut O) -> io::Result<T>,
) -> io::Result<T> {
    output.enter()?;
    let result = operation(output);
    finish_with_cleanup(result, output.exit())
}

fn finish_with_cleanup<T>(result: io::Result<T>, cleanup: io::Result<()>) -> io::Result<T> {
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error),
        (Err(error), Ok(())) | (Err(error), Err(_)) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::{Mutex, OnceLock},
    };

    use crate::{
        core::{CM_HIDE, CM_TILE, CM_WINDOW_LIST, Point},
        declarative::{
            FormData, FormDataError, FormState, button, checkbox, choice, dialog, input, select,
        },
        driver::{MemoryDriver, MemoryInputDriver, MemoryOutputDriver},
        widgets::{
            ActionRegistry, ButtonRole, ClockView, CommandAction, CommandPaletteEntry, Dialog,
            InputLine, LD_NEW_EDIT_DELETE, MF_OK_BUTTON, MenuBar, MenuItem, MessageBox,
            TimedDialog, WidgetId, Window,
        },
    };

    fn cwd_test_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn lock_cwd() -> std::sync::MutexGuard<'static, ()> {
        cwd_test_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    const USER_TEXT_FORM: &str = r#"
        form "User" {
            id: 185;
            text name: "~N~ame" = "";
            text city: "~C~ity" = "Berlin";
            default ok: "~O~K";
            cancel cancel: "~C~ancel";
        }
    "#;

    const USER_TEXT_UI: &str = r#"
        ui {
            form "User" {
                id: 186;
                text name: "~N~ame" = "Ada";
                default ok: "~O~K";
            }
        }
    "#;

    const USER_TEXT_COMPONENT: &str = r#"
        component UserView {
            form "User" {
                id: 187;
                text name: "~N~ame" = "Ada";
                default ok: "~O~K";
            }
        }
    "#;

    const USER_TEXT_DOCUMENT: &str = r#"
        component UserView {
            property string name = "Ada";
            form "User" {
                id: 188;
                text name: "~N~ame";
                default ok: "~O~K";
            }
        }

        ui {
            component UserView {
                name: "Grace";
            }
        }
    "#;

    fn write_user_text_form_file(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-{name}-{}-{}.fvui",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        fs::write(&path, USER_TEXT_FORM).expect("test form file is written");
        path
    }

    fn write_user_text_ui_file(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-{name}-{}-{}.fvui",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        fs::write(&path, USER_TEXT_UI).expect("test UI file is written");
        path
    }

    fn write_user_text_component_file(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-{name}-{}-{}.fvui",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        fs::write(&path, USER_TEXT_COMPONENT).expect("test component file is written");
        path
    }

    fn write_user_text_document_file(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "fvision-{name}-{}-{}.fvui",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is after unix epoch")
                .as_nanos()
        ));
        fs::write(&path, USER_TEXT_DOCUMENT).expect("test document file is written");
        path
    }

    fn output_contains(output: &MemoryOutputDriver, needle: &str) -> bool {
        output.surface().is_some_and(|surface| {
            surface.rows().any(|row| {
                row.iter()
                    .map(|cell| cell.symbol.as_str())
                    .collect::<String>()
                    .contains(needle)
            })
        })
    }

    fn rendered_dialog_origin(app: &Application, origin: Point) -> bool {
        app.root()
            .render()
            .get(origin.x as u16, origin.y as u16)
            .is_some_and(|cell| cell.symbol == "╔")
    }

    fn output_has_frame_origin(output: &MemoryOutputDriver, origin: Point) -> bool {
        output
            .surface()
            .and_then(|surface| surface.get(origin.x as u16, origin.y as u16))
            .is_some_and(|cell| cell.symbol == "╔")
    }

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers: Modifiers::default(),
        })
    }

    fn char_key(ch: char) -> Event {
        key(KeyCode::Char(ch))
    }

    fn normalized_expected_path(path: &Path) -> String {
        if path.exists() {
            return path
                .canonicalize()
                .unwrap_or_else(|_| path.to_path_buf())
                .display()
                .to_string();
        }

        let file_name = path.file_name().map(|name| name.to_os_string());
        let parent = path.parent().unwrap_or_else(|| Path::new(""));
        let normalized_parent = if parent.as_os_str().is_empty() {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        } else if parent.exists() {
            parent
                .canonicalize()
                .unwrap_or_else(|_| parent.to_path_buf())
        } else if parent.is_absolute() {
            parent.to_path_buf()
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(parent)
        };

        match file_name {
            Some(file_name) => normalized_parent.join(file_name).display().to_string(),
            None => normalized_parent.display().to_string(),
        }
    }

    #[test]
    fn escape_does_not_exit_loop() {
        assert!(!should_exit(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        })));
    }

    #[test]
    fn q_exits_loop() {
        assert!(should_exit(&Event::Key(KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: Modifiers::default(),
        })));
    }

    #[test]
    fn tab_does_not_exit_loop() {
        assert!(!should_exit(&Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        })));
    }

    #[test]
    fn application_builtin_host_session_options_are_configurable() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        assert_eq!(
            app.terminal_session_options(),
            TerminalSessionOptions::default()
        );

        let options = TerminalSessionOptions {
            mouse_reporting: false,
            focus_reporting: false,
            hide_cursor: false,
            alternate_screen: true,
            ..TerminalSessionOptions::default()
        };
        app.set_terminal_session_options(options);
        assert_eq!(app.terminal_session_options(), options);

        let app = Application::new("fvision", Rect::new(0, 0, 80, 25))
            .with_terminal_session_options(options);
        assert_eq!(app.terminal_session_options(), options);
    }

    #[test]
    fn resize_updates_application_and_root_bounds() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));

        app.set_display_size(Size::new(100, 30));

        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert_eq!(app.root().bounds(), Rect::new(0, 0, 100, 30));
    }

    #[test]
    fn same_size_display_probe_does_not_recenter_existing_dialog() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut()
            .push_child(Dialog::new(WidgetId::new(1), "Main", Rect::new(3, 2, 20, 6)).into());

        app.set_display_size(Size::new(80, 25));

        assert!(rendered_dialog_origin(&app, Point::new(3, 2)));
    }

    #[test]
    fn execute_modal_with_same_output_size_preserves_existing_dialog_position() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut()
            .push_child(Dialog::new(WidgetId::new(10), "Main", Rect::new(3, 2, 20, 6)).into());
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .execute_modal_with_drivers(
                MessageBox::new(WidgetId::new(20), "Hi", MF_OK_BUTTON),
                &mut input,
                &mut output,
            )
            .expect("modal message box executes");

        assert_eq!(result, Some(CM_OK));
        assert!(rendered_dialog_origin(&app, Point::new(3, 2)));
        assert!(output_has_frame_origin(&output, Point::new(20, 8)));
    }

    #[test]
    fn form_dialog_with_drivers_returns_keyed_values() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let form = dialog("User")
            .id(WidgetId::new(100))
            .form()
            .keyed_field("name", "~N~ame", input())
            .keyed_field("city", "~C~ity", input().text("Berlin"))
            .buttons([button("~O~K").default(), button("~C~ancel").cancel()])
            .build();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('A'),
            char_key('d'),
            char_key('a'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic form executes");

        assert!(result.accepted());
        assert_eq!(result.command(), Some(CM_OK));
        assert_eq!(result.value("name"), Some("Ada"));
        assert_eq!(result.value("city"), Some("Berlin"));
        assert_eq!(result.values().fields().len(), 2);
    }

    #[test]
    fn form_dialog_cancel_returns_current_values() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let form = dialog("User")
            .id(WidgetId::new(110))
            .form()
            .keyed_field("name", "~N~ame", input().text("Ada"))
            .build();
        let mut input =
            MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Escape)]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic form cancels");

        assert!(result.cancelled());
        assert_eq!(result.command(), Some(CM_CANCEL));
        assert_eq!(result.value("name"), Some("Ada"));
    }

    #[test]
    fn form_dialog_result_reports_semantic_action_key() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let form = dialog("Actions")
            .id(WidgetId::new(115))
            .form()
            .button(button("~A~pply").default().action("apply"))
            .button(button("~C~ancel").cancel().action("cancel"))
            .build();
        let mut input =
            MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Enter)]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic action form executes");

        assert!(result.accepted());
        assert_eq!(result.command(), Some(CM_OK));
        assert_eq!(result.action_key(), Some("apply"));
        assert!(result.is_action("apply"));
        let action = result.action().expect("semantic action result");
        assert_eq!(action.key(), "apply");
        assert_eq!(action.label_value(), Some("~A~pply"));
        assert_eq!(action.command_value(), Some(CM_OK));
        assert_eq!(action.role_value(), Some(ButtonRole::Default));
    }

    #[test]
    fn form_dialog_result_updates_bound_state_when_accepted() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut state = FormState::from_pairs([("name", "Ada")]);
        let form = dialog("User")
            .id(WidgetId::new(120))
            .form()
            .bound_field("name", "~N~ame", input(), &state)
            .build();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic form executes");

        assert!(result.apply_accepted_to_state(&mut state));
        assert_eq!(state.get("name"), Some("Grace"));
    }

    #[test]
    fn form_dialog_checkbox_field_returns_boolean_value() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let form = dialog("Settings")
            .id(WidgetId::new(130))
            .form()
            .checkbox_field("logs", "~L~ogs", checkbox(false))
            .build();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key(' '),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic checkbox form executes");

        assert!(result.accepted());
        assert_eq!(result.value_bool("logs"), Some(true));
    }

    #[test]
    fn form_dialog_choice_field_returns_selected_index() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let form = dialog("Settings")
            .id(WidgetId::new(140))
            .form()
            .choice_field(
                "theme",
                "~T~heme",
                choice(["~L~ight", "~D~ark"]).selected(0),
            )
            .build();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            key(KeyCode::Down),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic choice form executes");

        assert!(result.accepted());
        assert_eq!(result.value_usize("theme").expect("theme parses"), Some(1));
    }

    #[test]
    fn form_dialog_select_field_returns_selected_index() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let form = dialog("Settings")
            .id(WidgetId::new(150))
            .form()
            .select_field("theme", "~T~heme", select(["Light", "Dark"]).selected(0))
            .build();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            key(KeyCode::Down),
            key(KeyCode::Down),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_dialog_with_drivers(form, &mut input, &mut output)
            .expect("semantic select form executes");

        assert!(result.accepted());
        assert_eq!(result.value_usize("theme").expect("theme parses"), Some(1));
    }

    #[test]
    fn form_spec_with_drivers_validates_builds_and_executes_spec() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let spec = crate::form_spec! {
            title: "Settings",
            id: WidgetId::new(160),
            fields: {
                text name: "~N~ame" = "";
                checkbox logs: "~L~ogs" = false;
            },
            actions: {
                default apply: "~A~pply";
                cancel cancel: "~C~ancel";
            },
        };
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('A'),
            char_key('d'),
            char_key('a'),
            key(KeyCode::Tab),
            char_key(' '),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_spec_with_drivers(spec, &mut input, &mut output)
            .expect("semantic form spec executes");

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("apply"));
        assert_eq!(result.value("name"), Some("Ada"));
        assert_eq!(result.value_bool("logs"), Some(true));
    }

    #[test]
    fn form_spec_with_drivers_rejects_invalid_spec_before_modal_execution() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let spec = crate::form_spec! {
            title: "Bad",
            id: WidgetId::new(165),
            fields: {
                select theme: "~T~heme" = ["Light"], selected(2);
            },
        };
        let mut input =
            MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Enter)]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .form_spec_with_drivers(spec, &mut input, &mut output)
            .expect_err("invalid spec is rejected");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(output.render_count(), 0);
    }

    #[test]
    fn form_text_with_drivers_parses_builds_and_executes_spec() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('A'),
            char_key('d'),
            char_key('a'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_text_with_drivers(USER_TEXT_FORM, &mut input, &mut output)
            .expect("text form spec executes");

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(result.value("name"), Some("Ada"));
        assert_eq!(result.value("city"), Some("Berlin"));
    }

    #[test]
    fn form_text_with_drivers_rejects_invalid_text_before_modal_execution() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let source = r#"
            form "Bad" {
                select theme: "~T~heme" = ["Light"], selected: 2;
            }
        "#;
        let mut input =
            MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Enter)]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .form_text_with_drivers(source, &mut input, &mut output)
            .expect_err("invalid text spec is rejected");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(output.render_count(), 0);
    }

    #[test]
    fn form_file_with_drivers_loads_parses_and_executes_spec() {
        let path = write_user_text_form_file("plain-file-form");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('A'),
            char_key('d'),
            char_key('a'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_file_with_drivers(&path, &mut input, &mut output)
            .expect("file form spec executes");
        let _ = fs::remove_file(&path);

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(result.value("name"), Some("Ada"));
        assert_eq!(result.value("city"), Some("Berlin"));
    }

    #[test]
    fn render_with_output_leaves_mouse_position_out_of_normal_outputs() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 12, 5));
        app.last_mouse_position = Some(Point::new(2, 2));
        let mut output = MemoryOutputDriver::new(Size::new(12, 5));

        app.render_with_output(&mut output)
            .expect("application renders");

        assert_ne!(
            output.surface().unwrap().get(2, 2).unwrap().style,
            software_mouse_cursor_style()
        );
    }

    #[test]
    fn render_with_output_overlays_software_mouse_cursor_for_console_outputs() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 12, 5));
        app.last_mouse_position = Some(Point::new(2, 2));
        let mut output = MemoryOutputDriver::new(Size::new(12, 5));
        output.set_software_mouse_cursor(true);

        app.render_with_output(&mut output)
            .expect("application renders");

        assert_eq!(
            output.surface().unwrap().get(2, 2).unwrap().style,
            software_mouse_cursor_style()
        );
    }

    #[test]
    fn push_ui_spec_builds_widgets_into_application_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let spec = crate::declarative::ui().form(crate::form_spec! {
            title: "User",
            id: WidgetId::new(190),
            fields: {
                text name: "~N~ame" = "Ada";
            },
            actions: {
                default ok: "~O~K";
            },
        });
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_spec(spec).expect("UI spec pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed UI renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Ada"));
    }

    #[test]
    fn push_ui_text_parses_and_pushes_widgets_into_application_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_text(USER_TEXT_UI)
            .expect("UI text pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed UI renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Ada"));
    }

    #[test]
    fn push_ui_text_rejects_invalid_specs_before_mutating_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let source = r#"
            ui {
                form "Ok" {
                    text name: "~N~ame";
                }
                form "Bad" {
                    select theme: "~T~heme" = ["Light"], selected(2);
                }
            }
        "#;
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .push_ui_text(source)
            .expect_err("invalid UI text is rejected");
        app.render_with_output(&mut output)
            .expect("empty root renders");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(!output_contains(&output, "Ok"));
        assert!(!output_contains(&output, "Bad"));
    }

    #[test]
    fn push_ui_file_loads_parses_and_pushes_widgets_into_application_root() {
        let path = write_user_text_ui_file("plain-file-ui");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_file(&path).expect("UI file pushes into root");
        let _ = fs::remove_file(&path);
        app.render_with_output(&mut output)
            .expect("pushed UI renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Ada"));
    }

    #[test]
    fn push_component_text_parses_and_pushes_widgets_into_application_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_component_text(USER_TEXT_COMPONENT)
            .expect("component text pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed component renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Ada"));
    }

    #[test]
    fn push_component_file_loads_parses_and_pushes_widgets_into_application_root() {
        let path = write_user_text_component_file("plain-file-component");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_component_file(&path)
            .expect("component file pushes into root");
        let _ = fs::remove_file(&path);
        app.render_with_output(&mut output)
            .expect("pushed component renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Ada"));
    }

    #[test]
    fn push_ui_document_text_expands_and_pushes_widgets_into_application_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_document_text(USER_TEXT_DOCUMENT)
            .expect("document text pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed document renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
    }

    #[test]
    fn push_ui_document_file_loads_expands_and_pushes_widgets_into_application_root() {
        let path = write_user_text_document_file("plain-file-document");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_document_file(&path)
            .expect("document file pushes into root");
        let _ = fs::remove_file(&path);
        app.render_with_output(&mut output)
            .expect("pushed document renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
    }

    #[test]
    fn push_ui_document_rejects_invalid_component_references_before_mutating_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let source = r#"
            ui {
                component MissingView {
                    name: "Ada";
                }
            }
        "#;
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .push_ui_document_text(source)
            .expect_err("missing component is rejected");
        app.render_with_output(&mut output)
            .expect("empty root renders");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(!output_contains(&output, "Ada"));
    }

    #[test]
    fn push_ui_spec_with_state_binds_initial_values_into_application_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let state = FormState::from_pairs([("name", "Grace")]);
        let spec = crate::declarative::ui().form(crate::form_spec! {
            title: "User",
            id: WidgetId::new(191),
            fields: {
                text name: "~N~ame" = "Ada";
            },
            actions: {
                default ok: "~O~K";
            },
        });
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_spec_with_state(spec, &state)
            .expect("state-bound UI spec pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed UI renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
        assert!(!output_contains(&output, "Ada"));
    }

    #[test]
    fn push_ui_spec_checked_with_state_rejects_invalid_state_before_mutating_root() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let invalid_state = FormState::from_pairs([("name", "Grace Hopper")]);
        let spec = crate::declarative::ui().form(crate::form_spec! {
            title: "User",
            id: WidgetId::new(192),
            fields: {
                text name: "~N~ame" = "Ada", required, max_len(5);
            },
            actions: {
                default ok: "~O~K";
            },
        });
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .push_ui_spec_checked_with_state(spec, &invalid_state)
            .expect_err("invalid state is rejected");
        app.render_with_output(&mut output)
            .expect("empty root renders");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(!output_contains(&output, "User"));
        assert!(!output_contains(&output, "Grace"));
    }

    #[test]
    fn push_ui_text_with_state_parses_binds_and_pushes_widgets() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let state = FormState::from_pairs([("name", "Grace")]);
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_text_with_state(USER_TEXT_UI, &state)
            .expect("state-bound UI text pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed UI renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
        assert!(!output_contains(&output, "Ada"));
    }

    #[test]
    fn push_component_text_with_state_parses_binds_and_pushes_widgets() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let state = FormState::from_pairs([("name", "Grace")]);
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_component_text_with_state(USER_TEXT_COMPONENT, &state)
            .expect("state-bound component text pushes into root");
        app.render_with_output(&mut output)
            .expect("pushed component renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
        assert!(!output_contains(&output, "Ada"));
    }

    #[test]
    fn push_ui_file_with_data_loads_binds_and_pushes_widgets() {
        #[derive(Debug)]
        struct UserProfile {
            name: String,
        }

        impl FormData for UserProfile {
            type Error = FormDataError;

            fn to_form_state(&self) -> FormState {
                FormState::from_pairs([("name", self.name.as_str())])
            }

            fn update_from_form_state(&mut self, _state: &FormState) -> Result<(), Self::Error> {
                Ok(())
            }
        }

        let path = write_user_text_ui_file("data-file-ui");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let profile = UserProfile {
            name: "Grace".to_string(),
        };
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_ui_file_with_data(&path, &profile)
            .expect("data-bound UI file pushes into root");
        let _ = fs::remove_file(&path);
        app.render_with_output(&mut output)
            .expect("pushed UI renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
        assert!(!output_contains(&output, "Ada"));
    }

    #[test]
    fn push_component_file_with_data_loads_binds_and_pushes_widgets() {
        #[derive(Debug)]
        struct UserProfile {
            name: String,
        }

        impl FormData for UserProfile {
            type Error = FormDataError;

            fn to_form_state(&self) -> FormState {
                FormState::from_pairs([("name", self.name.as_str())])
            }

            fn update_from_form_state(&mut self, _state: &FormState) -> Result<(), Self::Error> {
                Ok(())
            }
        }

        let path = write_user_text_component_file("data-file-component");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let profile = UserProfile {
            name: "Grace".to_string(),
        };
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.push_component_file_with_data(&path, &profile)
            .expect("data-bound component file pushes into root");
        let _ = fs::remove_file(&path);
        app.render_with_output(&mut output)
            .expect("pushed component renders");

        assert!(output_contains(&output, "User"));
        assert!(output_contains(&output, "Grace"));
        assert!(!output_contains(&output, "Ada"));
    }

    #[test]
    fn form_spec_with_state_commits_accepted_values_to_state() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut state = FormState::from_pairs([("name", "Ada"), ("city", "Berlin")]);
        let spec = crate::form_spec! {
            title: "User",
            id: WidgetId::new(170),
            fields: {
                text name: "~N~ame" = "";
                text city: "~C~ity" = "";
            },
            actions: {
                default ok: "~O~K";
                cancel cancel: "~C~ancel";
            },
        };
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_spec_with_state_and_drivers(spec, &mut state, &mut input, &mut output)
            .expect("stateful spec executes");

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(state.get("name"), Some("Grace"));
        assert_eq!(state.get("city"), Some("Berlin"));
    }

    #[test]
    fn form_spec_with_state_leaves_state_unchanged_when_cancelled() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut state = FormState::from_pairs([("name", "Ada")]);
        let spec = crate::form_spec! {
            title: "User",
            id: WidgetId::new(175),
            fields: {
                text name: "~N~ame" = "";
            },
        };
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            key(KeyCode::Escape),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_spec_with_state_and_drivers(spec, &mut state, &mut input, &mut output)
            .expect("stateful spec cancels");

        assert!(result.cancelled());
        assert_eq!(result.value("name"), Some("G"));
        assert_eq!(state.get("name"), Some("Ada"));
    }

    #[test]
    fn form_text_with_state_commits_accepted_values_to_state() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut state = FormState::from_pairs([("name", "Ada"), ("city", "Paris")]);
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_text_with_state_and_drivers(USER_TEXT_FORM, &mut state, &mut input, &mut output)
            .expect("stateful text spec executes");

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(state.get("name"), Some("Grace"));
        assert_eq!(state.get("city"), Some("Paris"));
    }

    #[test]
    fn form_file_with_state_commits_accepted_values_to_state() {
        let path = write_user_text_form_file("state-file-form");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut state = FormState::from_pairs([("name", "Ada"), ("city", "Paris")]);
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_file_with_state_and_drivers(&path, &mut state, &mut input, &mut output)
            .expect("stateful file spec executes");
        let _ = fs::remove_file(&path);

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(state.get("name"), Some("Grace"));
        assert_eq!(state.get("city"), Some("Paris"));
    }

    #[test]
    fn form_spec_with_data_commits_accepted_values_to_app_data() {
        #[derive(Debug, PartialEq, Eq)]
        struct UserProfile {
            name: String,
        }

        impl FormData for UserProfile {
            type Error = FormDataError;

            fn to_form_state(&self) -> FormState {
                FormState::from_pairs([("name", self.name.as_str())])
            }

            fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
                self.name = state
                    .get("name")
                    .ok_or_else(|| FormDataError::missing_key("name"))?
                    .to_string();
                Ok(())
            }
        }

        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut profile = UserProfile {
            name: "Ada".to_string(),
        };
        let spec = crate::form_spec! {
            title: "User",
            id: WidgetId::new(180),
            fields: {
                text name: "~N~ame" = "";
            },
            actions: {
                default ok: "~O~K";
                cancel cancel: "~C~ancel";
            },
        };
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_spec_with_data_and_drivers(spec, &mut profile, &mut input, &mut output)
            .expect("data-backed spec executes");

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(
            profile,
            UserProfile {
                name: "Grace".to_string()
            }
        );
    }

    #[test]
    fn form_file_with_data_commits_accepted_values_to_app_data() {
        #[derive(Debug, PartialEq, Eq)]
        struct UserProfile {
            name: String,
        }

        impl FormData for UserProfile {
            type Error = FormDataError;

            fn to_form_state(&self) -> FormState {
                FormState::from_pairs([("name", self.name.as_str())])
            }

            fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
                self.name = state
                    .get("name")
                    .ok_or_else(|| FormDataError::missing_key("name"))?
                    .to_string();
                Ok(())
            }
        }

        let path = write_user_text_form_file("data-file-form");
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut profile = UserProfile {
            name: "Ada".to_string(),
        };
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_file_with_data_and_drivers(&path, &mut profile, &mut input, &mut output)
            .expect("data-backed file spec executes");
        let _ = fs::remove_file(&path);

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(
            profile,
            UserProfile {
                name: "Grace".to_string()
            }
        );
    }

    #[test]
    fn form_text_with_data_commits_accepted_values_to_app_data() {
        #[derive(Debug, PartialEq, Eq)]
        struct UserProfile {
            name: String,
        }

        impl FormData for UserProfile {
            type Error = FormDataError;

            fn to_form_state(&self) -> FormState {
                FormState::from_pairs([("name", self.name.as_str())])
            }

            fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
                self.name = state
                    .get("name")
                    .ok_or_else(|| FormDataError::missing_key("name"))?
                    .to_string();
                Ok(())
            }
        }

        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut profile = UserProfile {
            name: "Ada".to_string(),
        };
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            char_key('G'),
            char_key('r'),
            char_key('a'),
            char_key('c'),
            char_key('e'),
            key(KeyCode::Enter),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .form_text_with_data_and_drivers(USER_TEXT_FORM, &mut profile, &mut input, &mut output)
            .expect("data-backed text spec executes");

        assert!(result.accepted());
        assert_eq!(result.action_key(), Some("ok"));
        assert_eq!(
            profile,
            UserProfile {
                name: "Grace".to_string()
            }
        );
    }

    #[test]
    fn render_with_output_uses_supplied_driver() {
        let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.render_with_output(&mut output)
            .expect("rendering through test driver succeeds");

        assert_eq!(output.render_count(), 1);
    }

    #[test]
    fn render_with_driver_uses_combined_host_output() {
        let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut driver = MemoryDriver::new(
            MemoryInputDriver::default(),
            MemoryOutputDriver::new(Size::new(80, 25)),
        );

        app.render_with_driver(&mut driver)
            .expect("rendering through combined test host succeeds");

        assert_eq!(driver.output().render_count(), 1);
    }

    #[test]
    fn run_with_drivers_enters_and_exits_both_drivers() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Resize(Size::new(100, 30)),
            Event::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(90, 28));

        app.run_with_drivers(&mut input, &mut output)
            .expect("driver-backed run succeeds");

        assert_eq!(input.enter_count(), 1);
        assert_eq!(input.exit_count(), 1);
        assert_eq!(output.enter_count(), 1);
        assert_eq!(output.finish_count(), 1);
        assert_eq!(output.exit_count(), 1);
        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert!(output.render_count() >= 1);
    }

    #[test]
    fn run_with_driver_enters_and_exits_combined_host() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut driver = MemoryDriver::new(
            MemoryInputDriver::new(std::collections::VecDeque::from(vec![
                Event::Resize(Size::new(100, 30)),
                Event::Key(KeyEvent {
                    code: KeyCode::Char('q'),
                    modifiers: Modifiers::default(),
                }),
            ])),
            MemoryOutputDriver::new(Size::new(90, 28)),
        );

        app.run_with_driver(&mut driver)
            .expect("combined driver-backed run succeeds");

        assert_eq!(driver.input().enter_count(), 1);
        assert_eq!(driver.input().exit_count(), 1);
        assert_eq!(driver.output().enter_count(), 1);
        assert_eq!(driver.output().finish_count(), 1);
        assert_eq!(driver.output().exit_count(), 1);
        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert!(driver.output().render_count() >= 1);
    }

    #[test]
    fn clock_views_enable_periodic_redraws() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        assert_eq!(periodic_redraw_timeout(app.root()), None);

        app.root_mut()
            .push_child(ClockView::new(WidgetId::new(1), Rect::new(0, 0, 8, 1)).into());

        assert!(periodic_redraw_timeout(app.root()).is_some());
    }

    #[test]
    fn menu_bar_clock_enables_periodic_redraws() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.set_menu_bar(MenuBar::new(vec![]).with_show_clock(true));

        assert!(periodic_redraw_timeout(app.root()).is_some());
    }

    #[test]
    fn expired_timed_dialog_cancels_immediately() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .execute_modal_with_drivers(
                TimedDialog::with_deadline(
                    WidgetId::new(99),
                    "Timed",
                    Rect::new(0, 0, 20, 6),
                    UNIX_EPOCH,
                ),
                &mut input,
                &mut output,
            )
            .expect("expired timed dialog executes");

        assert_eq!(result, Some(CM_CANCEL));
    }

    #[test]
    fn execute_modal_with_drivers_restores_non_modal_tree_after_completion() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .execute_modal_with_drivers(
                MessageBox::new(WidgetId::new(1), "Hi", MF_OK_BUTTON),
                &mut input,
                &mut output,
            )
            .expect("modal message box executes");

        assert_eq!(result, Some(CM_OK));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn save_as_returns_true_for_new_path() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let path = unique_test_path("save-as-new");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .save_as_with_drivers(
                path.to_string_lossy().to_string(),
                9,
                &mut input,
                &mut output,
            )
            .expect("save_as succeeds");

        assert_eq!(result, SaveAsResult::Saved(normalized_expected_path(&path)));
    }

    #[test]
    fn save_as_returns_full_resolved_path_for_relative_name() {
        let _cwd_guard = lock_cwd();
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let directory = unique_test_directory("save-as-relative");
        let old_directory = std::env::current_dir().expect("current dir");
        std::env::set_current_dir(&directory).expect("switch into dialog directory");

        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .save_as_with_drivers("demo.txt", 9, &mut input, &mut output)
            .expect("save_as succeeds");

        let expected_result_path = directory
            .canonicalize()
            .unwrap_or_else(|_| directory.clone())
            .join("demo.txt")
            .display()
            .to_string();

        let _ = std::env::set_current_dir(&old_directory);
        let _ = fs::remove_dir_all(&directory);

        assert_eq!(result, SaveAsResult::Saved(expected_result_path));
    }

    #[test]
    fn save_as_helper_accepts_translated_dialog_captions() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let path = unique_test_path("save-as-translated");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .save_as_with_drivers_and_captions(
                path.to_string_lossy().to_string(),
                9,
                SaveAsCaptions::default()
                    .with_dialog_title("Speichern unter")
                    .with_file_name_label("Datei~n~ame")
                    .with_file_dialog(
                        FileDialogCaptions::default()
                            .with_ok("~S~peichern")
                            .with_help("~H~ilfe"),
                    ),
                &mut input,
                &mut output,
            )
            .expect("save_as succeeds");

        assert_eq!(result, SaveAsResult::Saved(normalized_expected_path(&path)));
        assert!(output_contains(&output, "Speichern unter"));
        assert!(output_contains(&output, "Dateiname"));
        assert!(output_contains(&output, "Speichern"));
    }

    #[test]
    fn file_dialog_ok_button_returns_selected_path() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let path = unique_test_path("file-dialog-ok");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .file_dialog_with_drivers(
                FileDialog::new(WidgetId::new(700), "*", "Open", "~N~ame", FD_OK_BUTTON, 9)
                    .with_file_name_text(path.to_string_lossy().to_string()),
                &mut input,
                &mut output,
            )
            .expect("file_dialog succeeds");

        assert_eq!(
            result,
            FileDialogResult::Open(normalized_expected_path(&path))
        );
    }

    #[test]
    fn edit_colors_cancel_restores_original_theme_and_clears_modal() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let original = *app.root().theme();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .edit_colors_with_drivers(&mut input, &mut output)
            .expect("edit_colors succeeds");

        assert_eq!(result, EditColorsResult::Cancel(original));
        assert_eq!(app.root().theme(), &original);
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn edit_colors_ok_keeps_modal_result_theme_and_clears_modal() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let original = *app.root().theme();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .edit_colors_with_drivers(&mut input, &mut output)
            .expect("edit_colors succeeds");

        assert_eq!(result, EditColorsResult::Accepted(original));
        assert_eq!(app.root().theme(), &original);
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn edit_colors_rejects_non_color_theme_modes() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.set_theme(Theme::monochrome());
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .edit_colors_with_drivers(&mut input, &mut output)
            .expect_err("edit_colors should reject monochrome mode");

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert_eq!(app.root().modal_child(), None);
        assert_eq!(app.root().theme().mode, ThemeMode::Monochrome);
    }

    #[test]
    fn color_dialog_rejects_non_color_theme_modes() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let error = app
            .color_dialog_with_drivers(
                ColorDialog::new(WidgetId::new(999), Theme::monochrome()),
                &mut input,
                &mut output,
            )
            .expect_err("color_dialog should reject monochrome mode");

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn list_dialog_returns_items_and_selection() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .list_dialog_with_drivers(
                ListDlg::new(
                    WidgetId::new(705),
                    "List",
                    "~I~tems",
                    ["Alpha", "Beta"],
                    LD_NEW_EDIT_DELETE,
                ),
                &mut input,
                &mut output,
            )
            .expect("list_dialog succeeds");

        assert_eq!(
            result,
            ListDialogResult::Ok(ListDialogState {
                items: vec!["Alpha".to_string(), "Beta".to_string()],
                selected: Some(0),
            })
        );
    }

    #[test]
    fn window_list_selects_and_activates_window() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut()
            .push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 20, 6)).into());
        app.root_mut()
            .push_child(Window::new(WidgetId::new(2), "Two", Rect::new(25, 1, 20, 6)).into());
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .window_list_with_drivers(&mut input, &mut output)
            .expect("window list succeeds");

        assert_eq!(
            result,
            WindowListResult::Selected(WindowListEntry {
                id: WidgetId::new(2),
                title: "Two".to_string(),
                hidden: false,
            })
        );
        assert_eq!(app.root().focused(), Some(WidgetId::new(2)));
    }

    #[test]
    fn window_list_marks_and_restores_hidden_windows() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut()
            .push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 20, 6)).into());
        app.root_mut()
            .push_child(Window::new(WidgetId::new(2), "Two", Rect::new(25, 1, 20, 6)).into());
        app.root_mut().set_focus(WidgetId::new(1));
        let _ = app.root_mut().handle_event(&Event::Command(CM_HIDE));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .window_list_with_drivers_and_captions(
                &mut input,
                &mut output,
                WindowListCaptions::default().with_hidden_marker(" <hidden>"),
            )
            .expect("window list succeeds");

        let frame_text = output
            .surface()
            .expect("window list should render")
            .rows()
            .map(|row| {
                row.iter()
                    .map(|cell| cell.symbol.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(frame_text.contains("One <hidden>"));
        assert_eq!(
            result,
            WindowListResult::Selected(WindowListEntry {
                id: WidgetId::new(1),
                title: "One".to_string(),
                hidden: true,
            })
        );
        assert_eq!(app.root().focused(), Some(WidgetId::new(1)));
    }

    #[test]
    fn window_list_returns_no_windows_without_modal() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .window_list_with_drivers(&mut input, &mut output)
            .expect("window list succeeds");

        assert_eq!(result, WindowListResult::NoWindows);
        assert_eq!(app.root().modal_child(), None);
        assert_eq!(output.render_count(), 0);
    }

    #[test]
    fn command_palette_returns_selected_command_on_enter() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .command_palette_with_drivers(
                CommandPalette::new(
                    WidgetId::new(708),
                    "Commands",
                    [
                        CommandPaletteEntry::new("Open", CommandId::new(900)),
                        CommandPaletteEntry::new("Save", CommandId::new(901)),
                    ],
                ),
                &mut input,
                &mut output,
            )
            .expect("command_palette succeeds");

        assert_eq!(result, CommandPaletteResult::Selected(CommandId::new(900)));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn command_palette_filters_out_disabled_commands_automatically() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut().disable_commands([CommandId::new(900)]);
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .command_palette_with_drivers(
                CommandPalette::new(
                    WidgetId::new(709),
                    "Commands",
                    [
                        CommandPaletteEntry::new("Open", CommandId::new(900)),
                        CommandPaletteEntry::new("Save", CommandId::new(901)),
                    ],
                ),
                &mut input,
                &mut output,
            )
            .expect("command_palette succeeds");

        assert_eq!(result, CommandPaletteResult::Selected(CommandId::new(901)));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn command_palette_filters_window_commands_from_current_root_state() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut()
            .push_child(Window::new(WidgetId::new(1), "Hidden", Rect::new(1, 1, 20, 6)).into());
        app.root_mut().set_focus(WidgetId::new(1));
        let _ = app.root_mut().handle_event(&Event::Command(CM_HIDE));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .command_palette_with_drivers(
                CommandPalette::new(
                    WidgetId::new(710),
                    "Commands",
                    [
                        CommandPaletteEntry::new("Tile Windows", CM_TILE),
                        CommandPaletteEntry::new("Window List", CM_WINDOW_LIST),
                    ],
                ),
                &mut input,
                &mut output,
            )
            .expect("command_palette succeeds");

        assert_eq!(result, CommandPaletteResult::Selected(CM_WINDOW_LIST));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn command_palette_from_surfaces_uses_installed_menu_commands() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let command = CommandId::new(950);
        app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
            "~F~ile",
            1,
            vec![MenuItem::new("~O~pen", command, 2)],
        )]));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .command_palette_with_drivers(
                app.command_palette_from_surfaces(WidgetId::new(711), "Commands"),
                &mut input,
                &mut output,
            )
            .expect("command_palette succeeds");

        assert_eq!(result, CommandPaletteResult::Selected(command));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn dispatch_command_palette_dispatches_root_consumed_commands() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.root_mut()
            .push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 20, 6)).into());
        app.root_mut().set_focus(WidgetId::new(1));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .dispatch_command_palette_with_drivers(
                CommandPalette::new(
                    WidgetId::new(712),
                    "Commands",
                    [CommandPaletteEntry::new("Hide", CM_HIDE)],
                ),
                &mut input,
                &mut output,
            )
            .expect("command_palette dispatch succeeds");

        assert_eq!(result, CommandPaletteDispatchResult::Dispatched(CM_HIDE));
        assert!(!app.root().is_command_enabled(CM_HIDE));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn dispatch_command_palette_reports_bubbled_commands() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let command = CommandId::new(951);
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .dispatch_command_palette_with_drivers(
                CommandPalette::new(
                    WidgetId::new(713),
                    "Commands",
                    [CommandPaletteEntry::new("App Command", command)],
                ),
                &mut input,
                &mut output,
            )
            .expect("command_palette dispatch succeeds");

        assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn dispatch_command_palette_from_surfaces_reports_bubbled_menu_commands() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let command = CommandId::new(952);
        app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
            "~F~ile",
            1,
            vec![MenuItem::new("~O~pen", command, 2)],
        )]));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .dispatch_command_palette_from_surfaces_with_drivers(
                WidgetId::new(714),
                "Commands",
                &mut input,
                &mut output,
            )
            .expect("command_palette dispatch succeeds");

        assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn command_palette_from_actions_uses_registry_metadata() {
        let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let command = CommandId::new(953);
        let actions = ActionRegistry::new().with_action(
            CommandAction::new("Message ~B~ox", command)
                .with_full_label_path(["File", "Samples"])
                .with_hotkey_label("Alt+B")
                .with_keyword("dialog"),
        );

        let palette = app.command_palette_from_actions_with_options(
            WidgetId::new(715),
            "Commands",
            &actions,
            CommandPaletteOptions::default().with_full_command_path(true),
        );

        assert_eq!(palette.selected_command(), Some(command));
        let entries = app.command_palette_entries_from_actions(&actions);
        assert_eq!(
            entries[0].full_label(),
            Some("File / Samples / Message Box")
        );
        assert_eq!(entries[0].hotkey_label(), Some("Alt+B"));
    }

    #[test]
    fn dispatch_command_palette_from_actions_reports_bubbled_commands() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let command = CommandId::new(954);
        let actions = ActionRegistry::new().with_action(CommandAction::new("App Command", command));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .dispatch_command_palette_from_actions_with_drivers(
                WidgetId::new(716),
                "Commands",
                &actions,
                &mut input,
                &mut output,
            )
            .expect("action command palette dispatch succeeds");

        assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn special_char_dialog_returns_first_character_on_enter() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .special_char_dialog_with_drivers(
                SpecialCharDialog::new(WidgetId::new(706)),
                &mut input,
                &mut output,
            )
            .expect("special_char_dialog succeeds");

        assert!(matches!(result, SpecialCharDialogResult::Ok(Some(ref text)) if !text.is_empty()));
    }

    #[test]
    fn special_char_dialog_cancels_with_escape() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .special_char_dialog_with_drivers(
                SpecialCharDialog::new(WidgetId::new(707)),
                &mut input,
                &mut output,
            )
            .expect("special_char_dialog succeeds");

        assert!(
            matches!(result, SpecialCharDialogResult::Cancel(Some(ref text)) if !text.is_empty())
        );
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn insert_special_character_injects_into_focused_input_line() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let input_id = WidgetId::new(900);
        app.root_mut()
            .push_child(InputLine::new(input_id, Rect::new(2, 2, 12, 1), 10).into());
        app.root_mut().set_focus(input_id);

        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .insert_special_character_with_drivers(
                SpecialCharDialog::new(WidgetId::new(708)),
                &mut input,
                &mut output,
            )
            .expect("insert_special_character succeeds");

        let InsertSpecialCharacterResult::Inserted(inserted) = result else {
            panic!("expected inserted special character");
        };
        assert!(!inserted.is_empty());
        assert_eq!(
            app.root().input_line_text_value(input_id).as_deref(),
            Some(inserted.as_str())
        );
    }

    #[test]
    fn file_dialog_list_navigation_then_ok_returns_full_resolved_path() {
        let _cwd_guard = lock_cwd();
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let directory = unique_test_directory("file-dialog-list-ok");
        let file_path = directory.join("report.txt");
        fs::write(&file_path, b"demo").expect("create file");

        let old_directory = std::env::current_dir().expect("current dir");
        std::env::set_current_dir(&directory).expect("switch into dialog directory");

        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .file_dialog_with_drivers(
                FileDialog::new(WidgetId::new(710), "*", "Open", "~N~ame", FD_OK_BUTTON, 9),
                &mut input,
                &mut output,
            )
            .expect("file_dialog succeeds");

        let expected_path = normalized_expected_path(&file_path);

        let _ = std::env::set_current_dir(&old_directory);
        let _ = fs::remove_dir_all(&directory);

        assert_eq!(result, FileDialogResult::Open(expected_path));
    }

    #[test]
    fn save_as_requires_replace_confirmation_for_existing_file() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let path = unique_test_path("save-as-existing");
        fs::write(&path, b"existing").expect("create test file");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .save_as_with_drivers(
                path.to_string_lossy().to_string(),
                9,
                &mut input,
                &mut output,
            )
            .expect("save_as succeeds");

        assert_eq!(
            result,
            SaveAsResult::Cancel(normalized_expected_path(&path))
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn save_as_helper_accepts_translated_replace_confirmation() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let path = unique_test_path("save-as-confirm-translated");
        fs::write(&path, b"existing").expect("create test file");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .save_as_with_drivers_and_captions(
                path.to_string_lossy().to_string(),
                9,
                SaveAsCaptions::default()
                    .with_replace_prompt("Datei ersetzen?")
                    .with_replace_message_box(
                        MessageBoxCaptions::default()
                            .with_confirmation_title("Bestaetigen")
                            .with_ok("~J~a")
                            .with_cancel("~N~ein"),
                    ),
                &mut input,
                &mut output,
            )
            .expect("save_as succeeds");

        assert_eq!(
            result,
            SaveAsResult::Cancel(normalized_expected_path(&path))
        );
        assert!(output_contains(&output, "Bestaetigen"));
        assert!(output_contains(&output, "Datei ersetzen?"));
        assert!(output_contains(&output, "Nein"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn select_dir_returns_directory_and_restores_previous_working_directory() {
        let _cwd_guard = lock_cwd();
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let old_directory = std::env::current_dir().expect("current dir");
        let directory = unique_test_directory("select-dir");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .select_dir_with_drivers(
                directory.to_string_lossy().to_string(),
                9,
                &mut input,
                &mut output,
            )
            .expect("select_dir succeeds");
        let resolved_directory = directory.canonicalize().expect("canonical test directory");

        assert_eq!(
            result,
            SelectDirResult::Selected(format!(
                "{}{}",
                resolved_directory.display(),
                std::path::MAIN_SEPARATOR
            ))
        );
        assert_eq!(
            std::env::current_dir().expect("cwd restored"),
            old_directory
        );
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn select_dir_helper_accepts_translated_dialog_captions() {
        let _cwd_guard = lock_cwd();
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let old_directory = std::env::current_dir().expect("current dir");
        let directory = unique_test_directory("select-dir-translated");
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            }),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .select_dir_with_drivers_and_captions(
                directory.to_string_lossy().to_string(),
                9,
                SelectDirCaptions::default().with_dialog(
                    ChDirDialogCaptions::default()
                        .with_title("Ordnerwahl")
                        .with_directory_name("Ordner~n~ame")
                        .with_directory_tree("Ordner~b~aum")
                        .with_chdir("~W~echseln")
                        .with_revert("~R~uecksetzen"),
                ),
                &mut input,
                &mut output,
            )
            .expect("select_dir succeeds");

        assert!(result.selected());
        assert!(output_contains(&output, "Ordnerwahl"));
        assert!(output_contains(&output, "Ordnername"));
        assert!(output_contains(&output, "Ordnerbaum"));
        assert_eq!(
            std::env::current_dir().expect("cwd restored"),
            old_directory
        );
        let _ = fs::remove_dir_all(&directory);
    }

    fn unique_test_path(prefix: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_nanos();
        std::env::temp_dir().join(format!("fvision-{prefix}-{stamp}.tmp"))
    }

    fn unique_test_directory(prefix: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fvision-{prefix}-{stamp}"));
        fs::create_dir_all(&path).expect("create test directory");
        path
    }
}

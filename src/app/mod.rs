//! Top-level application runtime types.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{
    core::{
        Cell, Color, CommandId, Event, KeyCode, KeyEvent, Modifiers, MouseEvent, Point, Rect, Size,
        Style, Theme, ThemeMode,
    },
    declarative::{
        FormActionResult, FormData, FormDialog, FormDialogResult, FormSpec, FormState, FormValues,
        MountedUi, UiComponentSpec, UiDocumentSpec, UiSpec,
    },
    driver::{AutoHostDriver, HostDriver, InputDriver, OutputDriver, TerminalSessionOptions},
    widgets::{
        ActionRegistry, ChangeDirectoryDialog, ChangeDirectoryDialogCaptions, ColorDialog,
        CommandPalette, CommandPaletteEntry, CommandPaletteOptions, EventDispatch, FileDialog,
        FileDialogCaptions, FileDialogOptions, HistoryId, InputBox, ListDialog, ListDialogOptions,
        MenuBar, MessageBox, MessageBoxCaptions, MessageBoxOptions, NO_HELP_CONTEXT, Root,
        SpecialCharDialog, StatusLine, TimedMessageBox, WidgetId, WidgetNode, WindowListEntry,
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
const COLOR_APPLY_COMMAND: CommandId = CommandId::new(0x7F30);
const RESIZE_QUIET_PERIOD: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Eq)]
enum ResizeBurstOutcome {
    Present(Size),
    Interrupted { size: Size, event: Event },
}

fn supports_color_dialog(mode: ThemeMode) -> bool {
    matches!(mode, ThemeMode::Classic | ThemeMode::Dark)
}

/// Declarative UI input accepted by [`Application::push_ui`].
///
/// This request-oriented layer is exclusively for Rust-native semantic specs.
/// Portable source uses [`Application::push_fvui`] or
/// [`Application::push_fvui_text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiSource {
    Spec(UiSpec),
    Document(UiDocumentSpec),
    Component(UiComponentSpec),
}

impl UiSource {
    #[must_use]
    pub fn spec(spec: UiSpec) -> Self {
        Self::Spec(spec)
    }

    #[must_use]
    pub fn document(document: UiDocumentSpec) -> Self {
        Self::Document(document)
    }

    #[must_use]
    pub fn component(component: UiComponentSpec) -> Self {
        Self::Component(component)
    }

    #[must_use]
    pub fn with_state(self, state: impl std::borrow::Borrow<FormState>) -> PushUiRequest {
        PushUiRequest::new(self).with_state(state)
    }

    #[must_use]
    pub fn with_checked_state(self, state: impl std::borrow::Borrow<FormState>) -> PushUiRequest {
        PushUiRequest::new(self).with_checked_state(state)
    }

    #[must_use]
    pub fn with_data<D: FormData + ?Sized>(self, data: &D) -> PushUiRequest {
        PushUiRequest::new(self).with_data(data)
    }
}

impl From<UiSpec> for UiSource {
    fn from(value: UiSpec) -> Self {
        Self::Spec(value)
    }
}

impl From<UiDocumentSpec> for UiSource {
    fn from(value: UiDocumentSpec) -> Self {
        Self::Document(value)
    }
}

impl From<UiComponentSpec> for UiSource {
    fn from(value: UiComponentSpec) -> Self {
        Self::Component(value)
    }
}

/// Optional initial-value binding for [`PushUiRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiStateBinding {
    None,
    Lenient(FormState),
    Checked(FormState),
}

impl UiStateBinding {
    #[must_use]
    pub const fn is_checked(&self) -> bool {
        matches!(self, Self::Checked(_))
    }

    #[must_use]
    pub const fn state(&self) -> Option<&FormState> {
        match self {
            Self::None => None,
            Self::Lenient(state) | Self::Checked(state) => Some(state),
        }
    }
}

/// Request object for pushing declarative UI into an [`Application`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushUiRequest {
    source: UiSource,
    binding: UiStateBinding,
}

impl PushUiRequest {
    #[must_use]
    pub const fn new(source: UiSource) -> Self {
        Self {
            source,
            binding: UiStateBinding::None,
        }
    }

    #[must_use]
    pub fn with_state(mut self, state: impl std::borrow::Borrow<FormState>) -> Self {
        self.binding = UiStateBinding::Lenient(state.borrow().clone());
        self
    }

    #[must_use]
    pub fn with_checked_state(mut self, state: impl std::borrow::Borrow<FormState>) -> Self {
        self.binding = UiStateBinding::Checked(state.borrow().clone());
        self
    }

    #[must_use]
    pub fn with_data<D: FormData + ?Sized>(self, data: &D) -> Self {
        self.with_state(data.to_form_state())
    }

    #[must_use]
    pub const fn source(&self) -> &UiSource {
        &self.source
    }

    #[must_use]
    pub const fn binding(&self) -> &UiStateBinding {
        &self.binding
    }
}

impl From<UiSource> for PushUiRequest {
    fn from(value: UiSource) -> Self {
        Self::new(value)
    }
}

impl From<UiSpec> for PushUiRequest {
    fn from(value: UiSpec) -> Self {
        Self::new(UiSource::from(value))
    }
}

impl From<UiDocumentSpec> for PushUiRequest {
    fn from(value: UiDocumentSpec) -> Self {
        Self::new(UiSource::from(value))
    }
}

impl From<UiComponentSpec> for PushUiRequest {
    fn from(value: UiComponentSpec) -> Self {
        Self::new(UiSource::from(value))
    }
}

/// Source metadata for a command palette request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPaletteSource {
    Surfaces,
    Actions(ActionRegistry),
    SurfacesAndActions(ActionRegistry),
}

/// Request object for creating or dispatching a command palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteRequest {
    id: WidgetId,
    title: String,
    source: CommandPaletteSource,
    options: CommandPaletteOptions,
}

impl CommandPaletteRequest {
    #[must_use]
    pub fn from_surfaces(id: WidgetId, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            source: CommandPaletteSource::Surfaces,
            options: CommandPaletteOptions::default(),
        }
    }

    #[must_use]
    pub fn from_actions(id: WidgetId, title: impl Into<String>, actions: &ActionRegistry) -> Self {
        Self {
            id,
            title: title.into(),
            source: CommandPaletteSource::Actions(actions.clone()),
            options: CommandPaletteOptions::default(),
        }
    }

    #[must_use]
    pub fn from_surfaces_and_actions(
        id: WidgetId,
        title: impl Into<String>,
        actions: &ActionRegistry,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            source: CommandPaletteSource::SurfacesAndActions(actions.clone()),
            options: CommandPaletteOptions::default(),
        }
    }

    #[must_use]
    pub const fn with_options(mut self, options: CommandPaletteOptions) -> Self {
        self.options = options;
        self
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.id
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn source(&self) -> &CommandPaletteSource {
        &self.source
    }

    #[must_use]
    pub const fn options(&self) -> CommandPaletteOptions {
        self.options
    }
}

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
    pub dialog: ChangeDirectoryDialogCaptions,
    pub invalid_directory_message: String,
    pub invalid_directory_message_box: MessageBoxCaptions,
}

impl Default for SelectDirCaptions {
    fn default() -> Self {
        Self {
            dialog: ChangeDirectoryDialogCaptions::default(),
            invalid_directory_message: "Invalid directory.".into(),
            invalid_directory_message_box: MessageBoxCaptions::default(),
        }
    }
}

impl SelectDirCaptions {
    #[must_use]
    pub fn with_dialog(mut self, captions: ChangeDirectoryDialogCaptions) -> Self {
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
            Some(CommandId::YES) => Self::Yes,
            Some(CommandId::NO) => Self::No,
            Some(CommandId::OK) => Self::Ok,
            Some(CommandId::CANCEL) => Self::Cancel,
            Some(command) => Self::Command(command),
            None => Self::Dismissed,
        }
    }

    #[must_use]
    pub const fn command(self) -> Option<CommandId> {
        match self {
            Self::Yes => Some(CommandId::YES),
            Self::No => Some(CommandId::NO),
            Self::Ok => Some(CommandId::OK),
            Self::Cancel => Some(CommandId::CANCEL),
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
            Some(CommandId::OK) => Self::Ok(text),
            Some(CommandId::CANCEL) => Self::Cancel(text),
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
            Self::Ok(_) => Some(CommandId::OK),
            Self::Cancel(_) => Some(CommandId::CANCEL),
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
            Some(CommandId::FILE_OPEN) => Self::Open(path),
            Some(CommandId::FILE_REPLACE) => Self::Replace(path),
            Some(CommandId::FILE_CLEAR) => Self::Clear(path),
            Some(CommandId::CANCEL) => Self::Cancel(path),
            Some(CommandId::HELP) => Self::Help(path),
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
            Self::Open(_) => Some(CommandId::FILE_OPEN),
            Self::Replace(_) => Some(CommandId::FILE_REPLACE),
            Self::Clear(_) => Some(CommandId::FILE_CLEAR),
            Self::Cancel(_) => Some(CommandId::CANCEL),
            Self::Help(_) => Some(CommandId::HELP),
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
            Some(CommandId::OK) => Self::Ok(state),
            Some(CommandId::CANCEL) => Self::Cancel(state),
            Some(CommandId::HELP) => Self::Help(state),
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
            Self::Ok(_) => Some(CommandId::OK),
            Self::Cancel(_) => Some(CommandId::CANCEL),
            Self::Help(_) => Some(CommandId::HELP),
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
    Command(CommandId),
}

impl WindowListResult {
    #[must_use]
    pub const fn selected(&self) -> Option<&WindowListEntry> {
        match self {
            Self::Selected(entry) => Some(entry),
            Self::Cancel | Self::Dismissed | Self::NoWindows | Self::Command(_) => None,
        }
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Selected(_) | Self::Cancel | Self::Dismissed | Self::NoWindows => None,
            Self::Command(command) => Some(*command),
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
            Some(CommandId::OK) => Self::Ok(theme),
            Some(CommandId::CANCEL) => Self::Cancel(theme),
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
            Some(CommandId::OK) => Self::Ok(selected),
            Some(CommandId::CANCEL) => Self::Cancel(selected),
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
            Self::Ok(_) => Some(CommandId::OK),
            Self::Cancel(_) => Some(CommandId::CANCEL),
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

impl InsertSpecialCharacterResult {
    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Command { command, .. } => Some(*command),
            Self::Inserted(_)
            | Self::AcceptedNotInserted(_)
            | Self::Cancel(_)
            | Self::Dismissed(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeDirectoryDialogResult {
    Ok(String),
    Cancel(String),
    Dismissed(String),
    Command {
        command: CommandId,
        directory: String,
    },
}

impl ChangeDirectoryDialogResult {
    #[must_use]
    pub fn from_command(command: Option<CommandId>, directory: String) -> Self {
        match command {
            Some(CommandId::OK) => Self::Ok(directory),
            Some(CommandId::CANCEL) => Self::Cancel(directory),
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

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Ok(_) => Some(CommandId::OK),
            Self::Cancel(_) => Some(CommandId::CANCEL),
            Self::Command { command, .. } => Some(*command),
            Self::Dismissed(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveAsResult {
    Saved(String),
    Cancel(String),
    Command { command: CommandId, path: String },
}

impl SaveAsResult {
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Saved(path) | Self::Cancel(path) | Self::Command { path, .. } => path,
        }
    }

    #[must_use]
    pub const fn saved(&self) -> bool {
        matches!(self, Self::Saved(_))
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Command { command, .. } => Some(*command),
            Self::Saved(_) | Self::Cancel(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectDirResult {
    Selected(String),
    Cancel(String),
    Command {
        command: CommandId,
        directory: String,
    },
}

impl SelectDirResult {
    #[must_use]
    pub fn directory(&self) -> &str {
        match self {
            Self::Selected(directory) | Self::Cancel(directory) => directory,
            Self::Command { directory, .. } => directory,
        }
    }

    #[must_use]
    pub const fn selected(&self) -> bool {
        matches!(self, Self::Selected(_))
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Command { command, .. } => Some(*command),
            Self::Selected(_) | Self::Cancel(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditColorsResult {
    Accepted(Theme),
    Cancel(Theme),
    Command { command: CommandId, theme: Theme },
}

impl EditColorsResult {
    #[must_use]
    pub const fn theme(&self) -> &Theme {
        match self {
            Self::Accepted(theme) | Self::Cancel(theme) | Self::Command { theme, .. } => theme,
        }
    }

    #[must_use]
    pub const fn accepted(&self) -> bool {
        matches!(self, Self::Accepted(_))
    }

    #[must_use]
    pub const fn command(&self) -> Option<CommandId> {
        match self {
            Self::Command { command, .. } => Some(*command),
            Self::Accepted(_) | Self::Cancel(_) => None,
        }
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
    action_registry: ActionRegistry,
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
            action_registry: ActionRegistry::new(),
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

    /// Returns the application actions used for runtime shortcut routing.
    #[must_use]
    pub const fn action_registry(&self) -> &ActionRegistry {
        &self.action_registry
    }

    /// Installs application actions as the runtime shortcut source.
    ///
    /// Menu and status-line widgets remain presentation surfaces. Installed
    /// actions can also provide shortcuts without a visible surface, and an
    /// action marked with [`crate::widgets::ModalShortcutPolicy::Interrupt`]
    /// may terminate an active modal flow.
    pub fn set_action_registry(&mut self, actions: ActionRegistry) {
        self.action_registry = actions;
    }

    /// Builds the application with actions installed for runtime shortcuts.
    #[must_use]
    pub fn with_action_registry(mut self, actions: ActionRegistry) -> Self {
        self.set_action_registry(actions);
        self
    }

    /// Compiles and atomically mounts one canonical `.fvui` 1.0 request.
    pub fn push_fvui(
        &mut self,
        request: crate::declarative::fvui::FvuiDocumentRequest<'_>,
    ) -> Result<crate::declarative::fvui::MountedFvui, crate::declarative::fvui::FvuiError> {
        crate::declarative::fvui::prepare_fvui(request)
            .map(|prepared| prepared.mount(&mut self.root))
    }

    /// Compiles and atomically mounts a self-contained canonical source string.
    pub fn push_fvui_text(
        &mut self,
        source: &str,
    ) -> Result<crate::declarative::fvui::MountedFvui, crate::declarative::fvui::FvuiError> {
        crate::declarative::fvui::prepare_fvui_text(source)
            .map(|prepared| prepared.mount(&mut self.root))
    }

    /// Pushes declarative UI from a request object into the application root.
    ///
    /// This request is for Rust-native `UiSpec`, component, and document
    /// helpers. Canonical portable source uses [`Self::push_fvui`] or
    /// [`Self::push_fvui_text`] and retains typed mounted state.
    pub fn push_ui(&mut self, request: impl Into<PushUiRequest>) -> io::Result<()> {
        let PushUiRequest { source, binding } = request.into();
        match binding {
            UiStateBinding::None => self.push_ui_source(source),
            UiStateBinding::Lenient(state) => self.push_ui_source_with_state(source, &state, false),
            UiStateBinding::Checked(state) => self.push_ui_source_with_state(source, &state, true),
        }
    }

    /// Pushes declarative UI and returns semantic runtime bindings for the
    /// mounted retained widgets.
    ///
    /// This is the tracked counterpart to [`Self::push_ui`]. It accepts the
    /// same request/source forms and applies the same optional initial-state
    /// binding, but keyed modeless actions receive distinct semantic commands
    /// so later commands can be resolved through the returned [`MountedUi`].
    pub fn push_tracked_ui(&mut self, request: impl Into<PushUiRequest>) -> io::Result<MountedUi> {
        let PushUiRequest { source, binding } = request.into();
        let spec = match binding {
            UiStateBinding::None => self.resolve_ui_source(source)?,
            UiStateBinding::Lenient(state) => self.resolve_ui_source(source)?.bind(&state),
            UiStateBinding::Checked(state) => self
                .resolve_ui_source(source)?
                .bind_checked(&state)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?,
        };
        self.push_tracked_ui_spec(spec)
    }

    /// Validates and pushes a semantic declarative UI specification, returning
    /// a snapshot of its mounted semantic runtime bindings.
    pub fn push_tracked_ui_spec(&mut self, ui_spec: UiSpec) -> io::Result<MountedUi> {
        ui_spec
            .build_tracked_into_root(&mut self.root)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
    }

    fn resolve_ui_source(&self, source: UiSource) -> io::Result<UiSpec> {
        match source {
            UiSource::Spec(spec) => Ok(spec),
            UiSource::Document(document) => document
                .expand_ui()
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err)),
            UiSource::Component(component) => component
                .into_root_ui_spec()
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err)),
        }
    }

    fn push_ui_source(&mut self, source: UiSource) -> io::Result<()> {
        match source {
            UiSource::Spec(spec) => self.push_ui_spec(spec),
            UiSource::Document(document) => self.push_ui_document(document),
            UiSource::Component(component) => self.push_component_spec(component),
        }
    }

    fn push_ui_source_with_state(
        &mut self,
        source: UiSource,
        state: &FormState,
        checked: bool,
    ) -> io::Result<()> {
        match source {
            UiSource::Spec(spec) if checked => self.push_ui_spec_checked_with_state(spec, state),
            UiSource::Spec(spec) => self.push_ui_spec_with_state(spec, state),
            UiSource::Document(document) => {
                let spec = document
                    .expand_ui()
                    .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
                self.push_ui_source_with_state(UiSource::Spec(spec), state, checked)
            }
            UiSource::Component(component) if checked => {
                self.push_component_spec_checked_with_state(component, state)
            }
            UiSource::Component(component) => self.push_component_spec_with_state(component, state),
        }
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

    /// Compiles and mounts a self-contained canonical `.fvui` document.
    ///
    /// Prefer [`Self::push_fvui_text`] when mounted typed properties and
    /// actions are needed after insertion.
    pub fn push_ui_text(&mut self, source: &str) -> io::Result<()> {
        self.push_fvui_text(source)
            .map(|_| ())
            .map_err(io::Error::other)
    }

    /// Compiles and mounts a canonical `.fvui` file.
    pub fn push_ui_file<P: AsRef<Path>>(&mut self, path: P) -> io::Result<()> {
        crate::declarative::fvui::prepare_fvui_file(path)
            .map(|prepared| {
                let _ = prepared.mount(&mut self.root);
            })
            .map_err(io::Error::other)
    }

    /// Expands, validates, and pushes a full declarative UI document into the
    /// application root.
    pub fn push_ui_document(&mut self, document: UiDocumentSpec) -> io::Result<()> {
        document
            .build_into_root(&mut self.root)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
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
        match self.dispatch_event_with_actions(event) {
            EventDispatch::Consumed(command) => command,
            EventDispatch::Continue => None,
        }
    }

    fn registered_shortcut_command(
        &self,
        event: &Event,
        modal_interrupt_only: bool,
    ) -> Option<CommandId> {
        let Event::Key(key) = event else {
            return None;
        };
        let command = self
            .action_registry
            .command_for_hotkey(*key, modal_interrupt_only)?;
        self.root.is_command_enabled(command).then_some(command)
    }

    fn dispatch_event_with_actions(&mut self, event: &Event) -> EventDispatch {
        let modal_active = self.root.modal_child().is_some();
        if modal_active && let Some(command) = self.registered_shortcut_command(event, true) {
            return EventDispatch::Consumed(Some(command));
        }
        if modal_active {
            let actions = &self.action_registry;
            if let Some(command) = self
                .root
                .handle_modal_interrupt_status_event(event, &|command| {
                    actions.is_enabled_modal_interrupt_command(command)
                })
            {
                return EventDispatch::Consumed(command);
            }
        }

        let dispatch = self.root.dispatch_event_with_sync(event);
        if !modal_active
            && matches!(dispatch, EventDispatch::Continue)
            && let Some(command) = self.registered_shortcut_command(event, false)
        {
            return EventDispatch::Consumed(Some(command));
        }
        dispatch
    }

    fn inject_typed_text(&mut self, text: &str) -> bool {
        let mut inserted_any = false;
        for ch in text.chars() {
            inserted_any |= matches!(
                self.root.dispatch_event_with_sync(&Event::Key(KeyEvent {
                    code: KeyCode::Char(ch),
                    modifiers: Modifiers::default(),
                })),
                EventDispatch::Consumed(_)
            );
        }
        inserted_any
    }

    fn set_display_size(&mut self, size: Size) {
        if size.is_empty() || self.bounds.size == size {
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
    /// FVision windows or embedded character displays with custom input hardware.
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

    /// Runs one persistent command loop with the built-in platform driver.
    pub fn run_command_loop<
        F: FnMut(
            &mut Self,
            CommandId,
            &mut dyn InputDriver,
            &mut dyn OutputDriver,
        ) -> io::Result<bool>,
    >(
        &mut self,
        on_command: F,
    ) -> io::Result<()> {
        let mut driver = AutoHostDriver::autodetect_with_options(self.terminal_session_options);
        self.run_command_loop_with_driver(&mut driver, on_command)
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
    /// This is the main nested-dialog helper for callers that want a ready-made
    /// modal flow instead of managing retained-tree state manually.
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

    /// Displays a standard FVision message box and returns a typed result.
    pub fn message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: MessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<MessageBoxResult> {
        self.execute_modal_with_drivers(message_box, input, output)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FVision message box with the built-in platform
    /// drivers.
    pub fn message_box(&mut self, message_box: MessageBox) -> io::Result<MessageBoxResult> {
        self.execute_modal(message_box)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FVision timed message box and returns a typed result.
    pub fn timed_message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: TimedMessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<MessageBoxResult> {
        self.execute_modal_with_drivers(message_box, input, output)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FVision timed message box with the built-in platform
    /// drivers.
    pub fn timed_message_box(
        &mut self,
        message_box: TimedMessageBox,
    ) -> io::Result<MessageBoxResult> {
        self.execute_modal(message_box)
            .map(MessageBoxResult::from_command)
    }

    /// Displays a standard FVision input box and returns a typed result with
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

    /// Displays a standard FVision input box with the built-in platform drivers.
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

    /// Displays an FVision file dialog and returns a typed result with the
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

    /// Displays an FVision file dialog with the built-in platform drivers.
    pub fn file_dialog(&mut self, file_dialog: FileDialog) -> io::Result<FileDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.file_dialog_with_drivers(file_dialog, input, output)
        })
    }

    /// Displays an FVision list dialog and returns a typed result with the
    /// final item set and currently selected row.
    pub fn list_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        list_dialog: ListDialog,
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
            .list_dialog_items_value(dialog_id)
            .unwrap_or_default();
        let selected = self.root.list_dialog_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(ListDialogResult::from_command(result, items, selected))
    }

    /// Displays an FVision list dialog with the built-in platform drivers.
    pub fn list_dialog(&mut self, list_dialog: ListDialog) -> io::Result<ListDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.list_dialog_with_drivers(list_dialog, input, output)
        })
    }

    /// Displays an FVision window list and raises the selected top-level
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
            ListDialog::new(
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
            ListDialogResult::Help(_) => Ok(WindowListResult::Dismissed),
            ListDialogResult::Command { command, .. } => Ok(WindowListResult::Command(command)),
        }
    }

    /// Displays an FVision window list using default English captions.
    pub fn window_list_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<WindowListResult> {
        self.window_list_with_drivers_and_captions(input, output, WindowListCaptions::default())
    }

    /// Displays an FVision window list with the built-in platform drivers.
    pub fn window_list(&mut self) -> io::Result<WindowListResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.window_list_with_drivers(input, output)
        })
    }

    /// Displays an FVision window list with custom captions using the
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

    /// Creates a command palette from a request object.
    #[must_use]
    pub fn command_palette_from_request(&self, request: CommandPaletteRequest) -> CommandPalette {
        let CommandPaletteRequest {
            id,
            title,
            source,
            options,
        } = request;
        match source {
            CommandPaletteSource::Surfaces => {
                self.command_palette_from_surfaces_with_options(id, title, options)
            }
            CommandPaletteSource::Actions(actions) => {
                self.command_palette_from_actions_with_options(id, title, &actions, options)
            }
            CommandPaletteSource::SurfacesAndActions(actions) => self
                .command_palette_from_surfaces_and_actions_with_options(
                    id, title, &actions, options,
                ),
        }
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
            Some(CommandId::OK) => selected
                .map(CommandPaletteResult::Selected)
                .unwrap_or(CommandPaletteResult::Dismissed),
            Some(CommandId::CANCEL) => CommandPaletteResult::Cancel,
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

    /// Displays a request-derived command palette and dispatches the selected
    /// command through the retained root command path.
    pub fn dispatch_command_palette_request_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        request: CommandPaletteRequest,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<CommandPaletteDispatchResult> {
        let command_palette = self.command_palette_from_request(request);
        self.dispatch_command_palette_with_drivers(command_palette, input, output)
    }

    /// Displays a request-derived command palette with the built-in platform
    /// drivers and dispatches the selected command through the retained root
    /// command path.
    pub fn dispatch_command_palette_request(
        &mut self,
        request: CommandPaletteRequest,
    ) -> io::Result<CommandPaletteDispatchResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.dispatch_command_palette_request_with_drivers(request, input, output)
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

    /// Displays an FVision color dialog and returns a typed result with the
    /// currently edited theme.
    pub fn color_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        color_dialog: ColorDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<ColorDialogResult> {
        if !supports_color_dialog(color_dialog.theme().mode) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "color dialog is only available for editable color themes",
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

    /// Displays an FVision color dialog with the built-in platform drivers.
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

    /// Displays an FVision change-directory dialog and returns a typed result
    /// with the selected directory string.
    pub fn change_directory_dialog_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        change_directory_dialog: ChangeDirectoryDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<ChangeDirectoryDialogResult> {
        let dialog_id = change_directory_dialog.id();
        let child: WidgetNode = change_directory_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::other("a modal dialog is already active"));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .change_directory_dialog_selected_directory_value(dialog_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok(ChangeDirectoryDialogResult::from_command(result, value))
    }

    /// Displays an FVision change-directory dialog with the built-in platform
    /// drivers.
    pub fn change_directory_dialog(
        &mut self,
        change_directory_dialog: ChangeDirectoryDialog,
    ) -> io::Result<ChangeDirectoryDialogResult> {
        self.with_auto_host_drivers(|app, input, output| {
            app.change_directory_dialog_with_drivers(change_directory_dialog, input, output)
        })
    }

    /// Displays the standard FVision `SaveAs` helper and returns whether the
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

    /// Displays the standard FVision `SaveAs` helper with translatable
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
            FileDialogOptions::OK_BUTTON | FileDialogOptions::HELP_BUTTON,
            history_id,
        )
        .with_captions(captions.file_dialog.clone())
        .with_file_name_text(initial_path.clone())
        .with_help_ctx(HC_SAVE_AS);
        let path = match self.file_dialog_with_drivers(dialog, input, output)? {
            FileDialogResult::Open(path) => path,
            FileDialogResult::Command { command, path } => {
                return Ok(SaveAsResult::Command { command, path });
            }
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
                MessageBoxOptions::CONFIRMATION | MessageBoxOptions::OK_CANCEL,
            )
            .with_captions(captions.replace_message_box)
            .with_help_ctx(NO_HELP_CONTEXT),
            input,
            output,
        )?;
        match confirmation {
            MessageBoxResult::Ok => Ok(SaveAsResult::Saved(path)),
            MessageBoxResult::Command(command) => Ok(SaveAsResult::Command { command, path }),
            _ => Ok(SaveAsResult::Cancel(path)),
        }
    }

    /// Displays the standard FVision `SaveAs` helper with the built-in platform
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

    /// Displays the standard FVision `SaveAs` helper with the built-in platform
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

    /// Displays the standard FVision `SelectDir` helper and returns whether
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

    /// Displays the standard FVision `SelectDir` helper with translatable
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
            let dialog =
                ChangeDirectoryDialog::new(WidgetId::new(CHANGE_DIR_DIALOG_ID), history_id)
                    .with_captions(captions.dialog.clone())
                    .with_help_ctx(HC_CHANGE_DIR)
                    .with_directory(&seed);
            let directory =
                match self.change_directory_dialog_with_drivers(dialog, input, output)? {
                    ChangeDirectoryDialogResult::Ok(directory) => directory,
                    ChangeDirectoryDialogResult::Command { command, directory } => {
                        let _ = std::env::set_current_dir(&old_directory);
                        return Ok(SelectDirResult::Command { command, directory });
                    }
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

            let message_result = self.message_box_with_drivers(
                MessageBox::new(
                    WidgetId::new(CHANGE_DIR_MESSAGE_BOX_ID),
                    captions.invalid_directory_message.clone(),
                    MessageBoxOptions::ERROR | MessageBoxOptions::OK_BUTTON,
                )
                .with_captions(captions.invalid_directory_message_box.clone())
                .with_help_ctx(NO_HELP_CONTEXT),
                input,
                output,
            )?;
            if let MessageBoxResult::Command(command) = message_result {
                let _ = std::env::set_current_dir(&old_directory);
                return Ok(SelectDirResult::Command { command, directory });
            }
            seed = directory;
            let _ = std::env::set_current_dir(&old_directory);
        }
    }

    /// Displays the standard FVision `SelectDir` helper with the built-in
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

    /// Displays the standard FVision `SelectDir` helper with the built-in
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

    /// Opens the standard FVision color dialog seeded from the current app
    /// theme and returns a typed result with the accepted or restored theme.
    pub fn edit_colors_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<EditColorsResult> {
        let original_theme = *self.root.theme();
        if !supports_color_dialog(original_theme.mode) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "color dialog is only available for editable color themes",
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
                Some(COLOR_APPLY_COMMAND) => {
                    self.set_theme(theme);
                }
                Some(CommandId::OK) => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(theme);
                    return Ok(EditColorsResult::Accepted(theme));
                }
                Some(CommandId::CANCEL) | None => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(original_theme);
                    return Ok(EditColorsResult::Cancel(original_theme));
                }
                Some(command) => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(original_theme);
                    return Ok(EditColorsResult::Command {
                        command,
                        theme: original_theme,
                    });
                }
            }
        }
    }

    /// Opens the standard FVision color dialog with the built-in platform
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

            let mut event = if let Some(timeout) = periodic_redraw_timeout(&self.root) {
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
                if size.is_empty() {
                    continue;
                }
                if !input.supports_event_timeout() || !output.blank_for_resize(size)? {
                    self.set_display_size(size);
                    self.last_mouse_position = None;
                    continue;
                }

                match wait_for_stable_resize(input, output, size)? {
                    ResizeBurstOutcome::Present(size) => {
                        self.set_display_size(size);
                        self.last_mouse_position = None;
                        continue;
                    }
                    ResizeBurstOutcome::Interrupted {
                        size,
                        event: interrupted,
                    } => {
                        self.set_display_size(size);
                        self.last_mouse_position = None;
                        self.render_with_output(output)?;
                        event = interrupted;
                    }
                }
            }
            if let Event::Mouse(mouse) = event {
                self.last_mouse_position = Some(mouse_event_position(mouse));
            }

            match self.dispatch_event_with_actions(&event) {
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

fn wait_for_stable_resize<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
    input: &mut I,
    output: &mut O,
    initial_size: Size,
) -> io::Result<ResizeBurstOutcome> {
    let mut latest_size = initial_size;
    let mut quiet_deadline = Instant::now() + RESIZE_QUIET_PERIOD;
    loop {
        let now = Instant::now();
        if now >= quiet_deadline {
            return Ok(ResizeBurstOutcome::Present(latest_size));
        }
        match input.read_event_timeout(quiet_deadline.saturating_duration_since(now))? {
            Some(Event::Resize(size)) => {
                if !size.is_empty() {
                    let _ = output.blank_for_resize(size)?;
                    latest_size = size;
                }
                quiet_deadline = Instant::now() + RESIZE_QUIET_PERIOD;
            }
            Some(event) => {
                return Ok(ResizeBurstOutcome::Interrupted {
                    size: latest_size,
                    event,
                });
            }
            None => return Ok(ResizeBurstOutcome::Present(latest_size)),
        }
    }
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
mod tests;

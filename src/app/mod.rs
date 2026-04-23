//! Top-level application runtime types.

use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{
    core::{
        CM_CANCEL, CM_FILE_OPEN, CM_OK, CommandId, Event, KeyCode, KeyEvent, Modifiers, Rect, Size,
        Theme, ThemeMode,
    },
    driver::{AnsiInputDriver, AnsiOutputDriver, InputDriver, OutputDriver},
    widgets::{
        ChDirDialog, ChDirDialogCaptions, ColorDialog, CommandPalette, EventDispatch,
        FD_HELP_BUTTON, FD_OK_BUTTON, FileDialog, FileDialogCaptions, HC_NO_CONTEXT, HistoryId,
        InputBox, ListDlg, MF_CONFIRMATION, MF_ERROR, MF_OK_BUTTON, MF_OK_CANCEL, MenuBar,
        MessageBox, MessageBoxCaptions, Root, SpecialCharDialog, StatusLine, TimedMessageBox,
        WidgetId, WidgetNode,
    },
};

const HC_SAVE_AS: u32 = 0xFF04;
const HC_CHANGE_DIR: u32 = 0xFF06;
const SAVE_AS_DIALOG_ID: u64 = u64::MAX - 100;
const SAVE_AS_MESSAGE_BOX_ID: u64 = u64::MAX - 200;
const CHANGE_DIR_DIALOG_ID: u64 = u64::MAX - 300;
const CHANGE_DIR_MESSAGE_BOX_ID: u64 = u64::MAX - 400;
const COLOR_DIALOG_ID: u64 = u64::MAX - 500;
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

/// The root application object.
///
/// This owns the retained widget tree plus the small top-level lifecycle code
/// that ties rendering and event routing together.
#[derive(Debug, Clone)]
pub struct Application {
    title: String,
    bounds: Rect,
    root: Root,
}

impl Application {
    #[must_use]
    pub fn new(title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            title: title.into(),
            bounds,
            root: Root::new(bounds),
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
        let surface = self.root.render();
        output.render(&surface, self.root.text_cursor_position())
    }

    /// Renders the current application state once using the built-in ANSI
    /// output driver.
    pub fn render_once(&self) -> io::Result<()> {
        let mut output = AnsiOutputDriver::new();
        with_output_driver(&mut output, |output| self.render_with_output(output))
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

    /// Runs until the user exits explicitly or a widget emits a command while
    /// using caller-supplied drivers.
    pub fn run_until_command_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        self.run_with_loop(input, output, |_| true)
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

    /// Runs the application with the built-in ANSI terminal drivers.
    pub fn run(&mut self) -> io::Result<()> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.run_with_drivers(&mut input, &mut output)
    }

    /// Runs until the user exits explicitly or a widget emits a command using
    /// the built-in ANSI terminal drivers.
    pub fn run_until_command(&mut self) -> io::Result<Option<CommandId>> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.run_until_command_with_drivers(&mut input, &mut output)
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
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }

        let result = self.run_with_loop(input, output, |_| true);
        let _ = self.root.end_modal(child_id);
        result
    }

    /// Executes one dialog-like child modally using the built-in ANSI
    /// drivers.
    pub fn execute_modal(&mut self, child: impl Into<WidgetNode>) -> io::Result<Option<CommandId>> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.execute_modal_with_drivers(child, &mut input, &mut output)
    }

    /// Displays a standard FV-style message box and returns its command.
    pub fn message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: MessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        self.execute_modal_with_drivers(message_box, input, output)
    }

    /// Displays a standard FV-style message box with the built-in ANSI
    /// drivers.
    pub fn message_box(&mut self, message_box: MessageBox) -> io::Result<Option<CommandId>> {
        self.execute_modal(message_box)
    }

    /// Displays a standard FV-style timed message box and returns its command.
    pub fn timed_message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: TimedMessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        self.execute_modal_with_drivers(message_box, input, output)
    }

    /// Displays a standard FV-style timed message box with the built-in ANSI
    /// drivers.
    pub fn timed_message_box(
        &mut self,
        message_box: TimedMessageBox,
    ) -> io::Result<Option<CommandId>> {
        self.execute_modal(message_box)
    }

    /// Displays a standard FV-style input box and returns both the dialog
    /// command and the resulting text.
    pub fn input_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input_box: InputBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, String)> {
        let input_id = input_box.input_id();
        let child: WidgetNode = input_box.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .input_line_text_value(input_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, value))
    }

    /// Displays a standard FV-style input box with the built-in ANSI drivers.
    pub fn input_box(&mut self, input_box: InputBox) -> io::Result<(Option<CommandId>, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.input_box_with_drivers(input_box, &mut input, &mut output)
    }

    /// Displays an FV-style file dialog and returns both the terminating
    /// command and the resolved selected path.
    pub fn file_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        file_dialog: FileDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, String)> {
        let dialog_id = file_dialog.id();
        let child: WidgetNode = file_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .file_dialog_selected_path_value(dialog_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, value))
    }

    /// Displays an FV-style file dialog with the built-in ANSI drivers.
    pub fn file_dialog(
        &mut self,
        file_dialog: FileDialog,
    ) -> io::Result<(Option<CommandId>, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.file_dialog_with_drivers(file_dialog, &mut input, &mut output)
    }

    /// Displays an FV-style list dialog and returns the terminating command,
    /// final item set, and currently selected row.
    pub fn list_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        list_dialog: ListDlg,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, Vec<String>, Option<usize>)> {
        let dialog_id = list_dialog.id();
        let child: WidgetNode = list_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let items = self
            .root
            .list_dlg_items_value(dialog_id)
            .unwrap_or_default();
        let selected = self.root.list_dlg_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, items, selected))
    }

    /// Displays an FV-style list dialog with the built-in ANSI drivers.
    pub fn list_dialog(
        &mut self,
        list_dialog: ListDlg,
    ) -> io::Result<(Option<CommandId>, Vec<String>, Option<usize>)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.list_dialog_with_drivers(list_dialog, &mut input, &mut output)
    }

    /// Displays a live-filtered command palette and returns the selected
    /// command on `OK`.
    pub fn command_palette_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        command_palette: CommandPalette,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        let command_palette =
            command_palette.with_command_filter(|command| self.root.is_command_enabled(command));
        let dialog_id = command_palette.id();
        let child: WidgetNode = command_palette.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let selected = self.root.command_palette_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result == Some(CM_OK)).then_some(selected).flatten())
    }

    /// Displays a command palette with the built-in ANSI drivers.
    pub fn command_palette(
        &mut self,
        command_palette: CommandPalette,
    ) -> io::Result<Option<CommandId>> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.command_palette_with_drivers(command_palette, &mut input, &mut output)
    }

    /// Displays an FV-style color dialog and returns the terminating command
    /// plus the currently edited theme.
    pub fn color_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        color_dialog: ColorDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, Theme)> {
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
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let theme = self
            .root
            .color_dialog_theme_value(dialog_id)
            .unwrap_or_else(|| self.root.theme().clone());
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, theme))
    }

    /// Displays an FV-style color dialog with the built-in ANSI drivers.
    pub fn color_dialog(
        &mut self,
        color_dialog: ColorDialog,
    ) -> io::Result<(Option<CommandId>, Theme)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.color_dialog_with_drivers(color_dialog, &mut input, &mut output)
    }

    /// Displays a special-character picker dialog and returns the terminating
    /// command plus the currently selected character snapshot.
    pub fn special_char_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        special_char_dialog: SpecialCharDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, Option<String>)> {
        let dialog_id = special_char_dialog.id();
        let child: WidgetNode = special_char_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let selected = self.root.special_char_dialog_selected_value(dialog_id);
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, selected))
    }

    /// Displays a special-character picker dialog with the built-in ANSI
    /// drivers.
    pub fn special_char_dialog(
        &mut self,
        special_char_dialog: SpecialCharDialog,
    ) -> io::Result<(Option<CommandId>, Option<String>)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.special_char_dialog_with_drivers(special_char_dialog, &mut input, &mut output)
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
    ) -> io::Result<(bool, bool, Option<String>)> {
        let (result, selected) =
            self.special_char_dialog_with_drivers(special_char_dialog, input, output)?;
        let accepted = result == Some(CM_OK);
        let inserted = if accepted {
            selected
                .as_deref()
                .is_some_and(|text| self.inject_typed_text(text))
        } else {
            false
        };
        Ok((accepted, inserted, selected))
    }

    /// Displays a special-character picker with the built-in ANSI drivers and,
    /// on `OK`, injects the selected character into the currently focused
    /// widget as ordinary typed input.
    pub fn insert_special_character(
        &mut self,
        special_char_dialog: SpecialCharDialog,
    ) -> io::Result<(bool, bool, Option<String>)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.insert_special_character_with_drivers(special_char_dialog, &mut input, &mut output)
    }

    /// Displays an FV-style change-directory dialog and returns both the
    /// terminating command and the selected directory string.
    pub fn ch_dir_dialog_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        ch_dir_dialog: ChDirDialog,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, String)> {
        let dialog_id = ch_dir_dialog.id();
        let child: WidgetNode = ch_dir_dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .ch_dir_dialog_selected_directory_value(dialog_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, value))
    }

    /// Displays an FV-style change-directory dialog with the built-in ANSI
    /// drivers.
    pub fn ch_dir_dialog(
        &mut self,
        ch_dir_dialog: ChDirDialog,
    ) -> io::Result<(Option<CommandId>, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.ch_dir_dialog_with_drivers(ch_dir_dialog, &mut input, &mut output)
    }

    /// Displays the standard FV-style `SaveAs` helper and returns whether the
    /// user completed it successfully plus the resulting file path.
    pub fn save_as_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(bool, String)> {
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
    ) -> io::Result<(bool, String)> {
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
        let (result, path) = self.file_dialog_with_drivers(dialog, input, output)?;
        if result != Some(CM_FILE_OPEN) {
            return Ok((false, path));
        }
        if !Path::new(&path).exists() {
            return Ok((true, path));
        }

        let replace_prompt = format!(
            "{}\n\n{}",
            captions.replace_prompt,
            shrink_path_for_prompt(&path, 33)
        );
        let confirmation = self.message_box_with_drivers(
            MessageBox::new(
                WidgetId::new(SAVE_AS_MESSAGE_BOX_ID),
                WidgetId::new(SAVE_AS_MESSAGE_BOX_ID + 1),
                WidgetId::new(SAVE_AS_MESSAGE_BOX_ID + 10),
                replace_prompt,
                MF_CONFIRMATION | MF_OK_CANCEL,
            )
            .with_captions(captions.replace_message_box)
            .with_help_ctx(HC_NO_CONTEXT),
            input,
            output,
        )?;
        Ok((confirmation == Some(CM_OK), path))
    }

    /// Displays the standard FV-style `SaveAs` helper with translatable
    /// built-in dialog and message-box captions.
    ///
    /// Prefer [`Application::save_as_with_drivers_and_captions`]; this alias is
    /// retained for compatibility with the initial localization API.
    pub fn save_as_with_captions_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
        captions: SaveAsCaptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(bool, String)> {
        self.save_as_with_drivers_and_captions(initial_path, history_id, captions, input, output)
    }

    /// Displays the standard FV-style `SaveAs` helper with the built-in ANSI
    /// drivers.
    pub fn save_as(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
    ) -> io::Result<(bool, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.save_as_with_drivers(initial_path, history_id, &mut input, &mut output)
    }

    /// Displays the standard FV-style `SaveAs` helper with the built-in ANSI
    /// drivers and translatable built-in captions.
    pub fn save_as_with_captions(
        &mut self,
        initial_path: impl Into<String>,
        history_id: HistoryId,
        captions: SaveAsCaptions,
    ) -> io::Result<(bool, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.save_as_with_drivers_and_captions(
            initial_path,
            history_id,
            captions,
            &mut input,
            &mut output,
        )
    }

    /// Displays the standard FV-style `SelectDir` helper and returns whether
    /// the user completed it successfully plus the resulting directory.
    pub fn select_dir_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(bool, String)> {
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
    ) -> io::Result<(bool, String)> {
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
            let (result, directory) = self.ch_dir_dialog_with_drivers(dialog, input, output)?;
            if result != Some(CM_OK) {
                let _ = std::env::set_current_dir(&old_directory);
                return Ok((false, directory));
            }

            if std::env::set_current_dir(Path::new(&directory)).is_ok() {
                let selected = std::env::current_dir()
                    .unwrap_or_else(|_| Path::new(&directory).to_path_buf())
                    .display()
                    .to_string();
                let _ = std::env::set_current_dir(&old_directory);
                return Ok((
                    true,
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
                    WidgetId::new(CHANGE_DIR_MESSAGE_BOX_ID + 1),
                    WidgetId::new(CHANGE_DIR_MESSAGE_BOX_ID + 10),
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

    /// Displays the standard FV-style `SelectDir` helper with translatable
    /// built-in dialog and message-box captions.
    ///
    /// Prefer [`Application::select_dir_with_drivers_and_captions`]; this alias
    /// is retained for compatibility with the initial localization API.
    pub fn select_dir_with_captions_with_drivers<
        I: InputDriver + ?Sized,
        O: OutputDriver + ?Sized,
    >(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
        captions: SelectDirCaptions,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(bool, String)> {
        self.select_dir_with_drivers_and_captions(
            initial_directory,
            history_id,
            captions,
            input,
            output,
        )
    }

    /// Displays the standard FV-style `SelectDir` helper with the built-in
    /// ANSI drivers.
    pub fn select_dir(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
    ) -> io::Result<(bool, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.select_dir_with_drivers(initial_directory, history_id, &mut input, &mut output)
    }

    /// Displays the standard FV-style `SelectDir` helper with the built-in
    /// ANSI drivers and translatable built-in captions.
    pub fn select_dir_with_captions(
        &mut self,
        initial_directory: impl Into<String>,
        history_id: HistoryId,
        captions: SelectDirCaptions,
    ) -> io::Result<(bool, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.select_dir_with_drivers_and_captions(
            initial_directory,
            history_id,
            captions,
            &mut input,
            &mut output,
        )
    }

    /// Opens the standard FV-style color dialog seeded from the current app
    /// theme and returns whether the user accepted it plus the resulting
    /// theme.
    pub fn edit_colors_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(bool, Theme)> {
        let original_theme = self.root.theme().clone();
        if original_theme.mode != ThemeMode::Color {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "color dialog is only available when the application uses ThemeMode::Color",
            ));
        }
        let dialog = ColorDialog::new(WidgetId::new(COLOR_DIALOG_ID), original_theme.clone());
        let dialog_id = dialog.id();
        let child: WidgetNode = dialog.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }

        loop {
            let result = self.run_with_loop(input, output, |_| true)?;
            let theme = self
                .root
                .color_dialog_theme_value(dialog_id)
                .unwrap_or_else(|| original_theme.clone());

            match result {
                Some(CM_COLOR_APPLY) => {
                    self.set_theme(theme);
                }
                Some(CM_OK) => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(theme.clone());
                    return Ok((true, theme));
                }
                Some(CM_CANCEL) | None => {
                    let _ = self.root.end_modal(child_id);
                    self.set_theme(original_theme.clone());
                    return Ok((false, original_theme));
                }
                Some(_) => {}
            }
        }
    }

    /// Opens the standard FV-style color dialog with the built-in ANSI
    /// drivers.
    pub fn edit_colors(&mut self) -> io::Result<(bool, Theme)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.edit_colors_with_drivers(&mut input, &mut output)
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
                continue;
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
        driver::{MemoryInputDriver, MemoryOutputDriver},
        widgets::{
            ClockView, CommandPaletteEntry, InputLine, LD_NEW_EDIT_DELETE, MF_OK_BUTTON, MenuBar,
            MessageBox, TimedDialog, WidgetId,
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
    fn resize_updates_application_and_root_bounds() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));

        app.set_display_size(Size::new(100, 30));

        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert_eq!(app.root().bounds(), Rect::new(0, 0, 100, 30));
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
                MessageBox::new(
                    WidgetId::new(1),
                    WidgetId::new(2),
                    WidgetId::new(10),
                    "Hi",
                    MF_OK_BUTTON,
                ),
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

        assert_eq!(result, (true, normalized_expected_path(&path)));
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

        assert_eq!(result, (true, expected_result_path));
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

        assert_eq!(result, (true, normalized_expected_path(&path)));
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
            (Some(CM_FILE_OPEN), normalized_expected_path(&path))
        );
    }

    #[test]
    fn edit_colors_cancel_restores_original_theme_and_clears_modal() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let original = app.root().theme().clone();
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

        assert_eq!(result, (false, original.clone()));
        assert_eq!(app.root().theme(), &original);
        assert_eq!(app.root().modal_child(), None);
    }

    #[test]
    fn edit_colors_ok_keeps_modal_result_theme_and_clears_modal() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let original = app.root().theme().clone();
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let (accepted, theme) = app
            .edit_colors_with_drivers(&mut input, &mut output)
            .expect("edit_colors succeeds");

        assert!(accepted);
        assert_eq!(theme, original);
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
            (
                Some(CM_OK),
                vec!["Alpha".to_string(), "Beta".to_string()],
                Some(0),
            )
        );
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

        assert_eq!(result, Some(CommandId::new(900)));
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

        assert_eq!(result, Some(CommandId::new(901)));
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

        assert_eq!(result.0, Some(CM_OK));
        assert!(result.1.as_ref().is_some_and(|text| !text.is_empty()));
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

        assert_eq!(result.0, Some(CM_CANCEL));
        assert!(result.1.as_ref().is_some_and(|text| !text.is_empty()));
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

        assert!(result.0);
        assert!(result.1);
        assert!(result.2.as_ref().is_some_and(|text| !text.is_empty()));
        assert_eq!(
            app.root().input_line_text_value(input_id).as_deref(),
            result.2.as_deref()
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

        assert_eq!(result, (Some(CM_FILE_OPEN), expected_path));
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

        assert_eq!(result, (false, normalized_expected_path(&path)));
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

        assert_eq!(result, (false, normalized_expected_path(&path)));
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
            (
                true,
                format!(
                    "{}{}",
                    resolved_directory.display(),
                    std::path::MAIN_SEPARATOR
                )
            )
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

        assert!(result.0);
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

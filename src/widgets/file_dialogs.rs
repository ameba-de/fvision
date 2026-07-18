//! Standard file-open/save dialog builder.

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

use crate::core::{
    AxisSizePolicy, AxisSizeTarget, CommandId, ControlThemeContext, Event, KeyCode, KeyEvent,
    MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Surface, Theme,
};

use super::{
    Button, ButtonRole, Feedback, FileDialogOptions, HelpContext, History, HistoryId, InputLine,
    Label, ListBox, NO_HELP_CONTEXT, WidgetId, Window,
    buttons::{draw_button_group, set_button_label},
    events::{EventResult, FeedbackUpdate},
    file_dialog_support::{FileDialogEntry, FileInfoPane},
    text::marked_text_width,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogCaptions {
    pub files: String,
    pub open: String,
    pub ok: String,
    pub replace: String,
    pub clear: String,
    pub cancel: String,
    pub help: String,
}

impl Default for FileDialogCaptions {
    fn default() -> Self {
        Self {
            files: "~F~iles".into(),
            open: "~O~pen".into(),
            ok: "~O~K".into(),
            replace: "~R~eplace".into(),
            clear: "~C~lear".into(),
            cancel: "Cancel".into(),
            help: "~H~elp".into(),
        }
    }
}

impl FileDialogCaptions {
    #[must_use]
    pub fn with_files(mut self, label: impl Into<String>) -> Self {
        self.files = label.into();
        self
    }

    #[must_use]
    pub fn with_open(mut self, label: impl Into<String>) -> Self {
        self.open = label.into();
        self
    }

    #[must_use]
    pub fn with_ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }

    #[must_use]
    pub fn with_replace(mut self, label: impl Into<String>) -> Self {
        self.replace = label.into();
        self
    }

    #[must_use]
    pub fn with_clear(mut self, label: impl Into<String>) -> Self {
        self.clear = label.into();
        self
    }

    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }

    #[must_use]
    pub fn with_help(mut self, label: impl Into<String>) -> Self {
        self.help = label.into();
        self
    }
}

/// A first-pass FVision standard file dialog.
///
/// This keeps the original `StdDlg` idea intact: a modal chooser built from an
/// input line, history button, file list, side buttons, and a live info pane.
#[derive(Debug, Clone)]
pub struct FileDialog {
    pub(super) window: Window,
    pub(super) help_ctx: HelpContext,
    pub(super) palette_family: PaletteFamily,
    pub(super) file_name: InputLine,
    pub(super) input_label: Label,
    pub(super) file_history: History,
    pub(super) file_list: ListBox,
    pub(super) files_label: Label,
    pub(super) buttons: Vec<Button>,
    pub(super) info_pane: FileInfoPane,
    pub(super) file_entries: Vec<FileDialogEntry>,
    pub(super) last_clicked_item: Option<usize>,
    pub(super) wildcard: String,
    pub(super) directory: PathBuf,
    pub(super) captions: FileDialogCaptions,
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    requested_size: Option<Size>,
}

impl FileDialog {
    const FILE_NAME_OFFSET: u64 = 1;
    const INPUT_LABEL_OFFSET: u64 = 2;
    const FILE_HISTORY_OFFSET: u64 = 3;
    const FILE_LIST_OFFSET: u64 = 4;
    const FILES_LABEL_OFFSET: u64 = 5;
    const INFO_PANE_OFFSET: u64 = 6;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(
        id: WidgetId,
        wildcard: impl Into<String>,
        title: impl Into<String>,
        input_name: impl Into<String>,
        options: FileDialogOptions,
        history_id: HistoryId,
    ) -> Self {
        let bounds = Rect::new(0, 0, 51, 19);
        let wildcard = wildcard.into();
        let title = title.into();
        let input_name = input_name.into();
        let (directory, wildcard_mask) = parse_wildcard_spec(&wildcard);
        let theme = Theme::default();
        let captions = FileDialogCaptions::default();

        let mut window = Window::new(id, title, bounds);
        window.apply_frame_theme(&theme.dialog);
        window.show_zoom = false;
        window.show_grow = true;

        let file_name_id = WidgetId::new(id.0 + Self::FILE_NAME_OFFSET);
        let file_list_id = WidgetId::new(id.0 + Self::FILE_LIST_OFFSET);

        let mut dialog = Self {
            help_ctx: NO_HELP_CONTEXT,
            window,
            palette_family: PaletteFamily::Primary,
            // Follow FVision's file-dialog geometry closely here: the control block
            // starts high in the dialog, the text strip is a touch wider than
            // our first pass, and the file list / history strip line up with a
            // single spacer before the side-button column.
            file_name: InputLine::with_bounds(file_name_id, Rect::new(1, 2, 29, 1), 255)
                .with_text(wildcard.clone()),
            input_label: Label::with_bounds(
                WidgetId::new(id.0 + Self::INPUT_LABEL_OFFSET),
                Rect::new(1, 1, marked_text_width(&input_name) as u16 + 1, 1),
                input_name,
            )
            .with_link(file_name_id),
            file_history: History::with_bounds(
                WidgetId::new(id.0 + Self::FILE_HISTORY_OFFSET),
                Rect::new(30, 2, 3, 1),
                file_name_id,
                history_id,
            ),
            file_list: ListBox::with_bounds(
                file_list_id,
                Rect::new(1, 5, 31, 8),
                std::iter::empty::<&str>(),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            files_label: Label::with_bounds(
                WidgetId::new(id.0 + Self::FILES_LABEL_OFFSET),
                Rect::new(1, 4, (marked_text_width(&captions.files) + 1) as u16, 1),
                captions.files.clone(),
            )
            .with_link(file_list_id),
            buttons: build_file_dialog_buttons(id, options, &captions),
            info_pane: FileInfoPane::with_bounds(
                WidgetId::new(id.0 + Self::INFO_PANE_OFFSET),
                Rect::new(0, 15, 47, 2),
            ),
            file_entries: Vec::new(),
            last_clicked_item: None,
            wildcard: wildcard_mask,
            directory,
            captions,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(70))
                .with_minimum(51)
                .with_maximum(100),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(19)
                .with_maximum(35),
            requested_size: None,
        };
        dialog.arrange_controls();
        dialog.apply_theme(&theme);
        if (options & FileDialogOptions::NO_LOAD_DIR) == 0 {
            dialog.read_directory();
            let _ = dialog.file_name.set_text_content(&wildcard);
            dialog.sync_info_pane();
        } else {
            dialog.sync_info_pane();
        }
        dialog
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.window.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.window.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.window = self.window.with_title(title);
        self
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn file_name_id(&self) -> WidgetId {
        self.file_name.id()
    }

    #[must_use]
    pub const fn file_history_id(&self) -> WidgetId {
        self.file_history.id()
    }

    #[must_use]
    pub const fn file_list_id(&self) -> WidgetId {
        self.file_list.id()
    }

    #[must_use]
    pub const fn info_pane_id(&self) -> WidgetId {
        self.info_pane.id()
    }

    #[must_use]
    pub fn selected_path(&self) -> String {
        let resolved = self.resolve_input_path(self.file_name.text());
        normalize_file_dialog_path(&resolved).display().to_string()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self.window = self.window.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub const fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.palette_family = family;
        self
    }

    #[must_use]
    pub fn with_file_name_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        let _ = self.file_name.set_text_content(&text);
        self.sync_info_pane();
        self
    }

    #[must_use]
    pub fn with_text(self, text: impl Into<String>) -> Self {
        self.with_file_name_text(text)
    }

    #[must_use]
    pub fn with_captions(mut self, captions: FileDialogCaptions) -> Self {
        self.files_label = self.files_label.with_text(captions.files.clone());
        self.files_label
            .set_width((marked_text_width(&captions.files) + 1) as u16);
        for button in &mut self.buttons {
            if button.label() == self.captions.open {
                button.label = captions.open.clone();
            } else if button.label() == self.captions.ok {
                button.label = captions.ok.clone();
            }
        }
        set_button_label(
            &mut self.buttons,
            CommandId::FILE_REPLACE,
            &captions.replace,
        );
        set_button_label(&mut self.buttons, CommandId::FILE_CLEAR, &captions.clear);
        set_button_label(&mut self.buttons, CommandId::CANCEL, &captions.cancel);
        set_button_label(&mut self.buttons, CommandId::HELP, &captions.help);
        self.captions = captions;
        self
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let context = ControlThemeContext::Dialog(self.palette_family);
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        let controls = theme.control_themes(context);
        self.file_name.apply_control_theme(&controls);
        self.input_label.apply_control_theme(&controls);
        self.file_history.apply_control_theme(&controls);
        self.file_list
            .apply_theme_in_context(theme, context, &controls);
        self.files_label.apply_control_theme(&controls);
        for button in &mut self.buttons {
            button.apply_control_theme(&controls);
        }
        self.info_pane.apply_theme(&controls);
    }

    pub(super) fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.window.desktop_bounds = desktop_bounds;
        let width_policy = self
            .requested_size
            .map_or(self.width_policy, |size| AxisSizePolicy {
                target: AxisSizeTarget::Cells(size.width),
                ..self.width_policy
            });
        let height_policy = self
            .requested_size
            .map_or(self.height_policy, |size| AxisSizePolicy {
                target: AxisSizeTarget::Cells(size.height),
                ..self.height_policy
            });
        let width = width_policy.resolve(desktop_bounds.size.width, 51, desktop_bounds.size.width);
        let height =
            height_policy.resolve(desktop_bounds.size.height, 19, desktop_bounds.size.height);
        let centered_x =
            desktop_bounds.left() + i32::from(desktop_bounds.size.width.saturating_sub(width) / 2);
        let centered_y =
            desktop_bounds.top() + i32::from(desktop_bounds.size.height.saturating_sub(height) / 2);
        self.window
            .locate(Rect::new(centered_x, centered_y, width, height));
        self.arrange_controls();
    }

    fn arrange_controls(&mut self) {
        let width = self.window.bounds.size.width.saturating_sub(2);
        let height = self.window.bounds.size.height.saturating_sub(2);
        let side_x = width.saturating_sub(14) as i32;
        let left_width = side_x.saturating_sub(3).max(8) as u16;
        self.input_label.bounds.origin = Point::new(1, 1);
        self.file_name.bounds = Rect::new(1, 2, left_width.saturating_sub(3), 1);
        self.file_history.bounds = Rect::new(i32::from(left_width.saturating_sub(2)), 2, 3, 1);
        self.files_label.bounds.origin = Point::new(1, 4);
        let info_y = height.saturating_sub(2) as i32;
        let list_height = info_y.saturating_sub(7).max(1) as u16;
        self.file_list.bounds = Rect::new(1, 5, left_width.saturating_sub(1), list_height);
        self.info_pane.bounds = Rect::new(0, info_y, width.saturating_sub(2), 2);
        for (index, button) in self.buttons.iter_mut().enumerate() {
            button.bounds = Rect::new(side_x, 2 + index as i32 * 3, 11, 2);
        }
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id() {
            return Some(self.help_ctx);
        }
        if target == self.file_name.id() {
            return Some(self.file_name.help_ctx());
        }
        if target == self.input_label.id() {
            return Some(self.input_label.help_ctx());
        }
        if target == self.file_history.id() {
            return Some(self.file_history.help_ctx());
        }
        if target == self.file_list.id() {
            return Some(self.file_list.help_ctx());
        }
        if target == self.files_label.id() {
            return Some(self.files_label.help_ctx());
        }
        if target == self.info_pane.id() {
            return Some(self.info_pane.help_ctx());
        }
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::help_ctx)
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.file_name.id()
            || id == self.input_label.id()
            || id == self.file_history.id()
            || id == self.file_list.id()
            || id == self.files_label.id()
            || id == self.info_pane.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.file_name.id())
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.file_name.id());
        ids.push(self.file_list.id());
        ids.extend(self.buttons.iter().map(Button::id));
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.input_label
            .matches_mnemonic(key)
            .or_else(|| self.files_label.matches_mnemonic(key))
    }

    pub(super) fn read_directory(&mut self) {
        let entries = read_directory_entries(&self.directory, &self.wildcard);
        let selected_name = self.focused_entry().map(|entry| entry.name.clone());
        self.file_list.items = entries.iter().map(FileDialogEntry::display_name).collect();
        self.file_list.focused_item = selected_name
            .and_then(|name| entries.iter().position(|entry| entry.name == name))
            .unwrap_or(0);
        self.file_list.top_item = 0;
        self.file_list.horizontal_offset = 0;
        self.file_list.clamp_state();
        self.file_entries = entries;
        self.sync_list_focus_to_input();
        self.sync_info_pane();
    }

    pub(super) fn focused_entry(&self) -> Option<&FileDialogEntry> {
        self.file_list
            .selected()
            .and_then(|index| self.file_entries.get(index))
    }

    pub(super) fn sync_list_focus_to_input(&mut self) {
        if let Some(entry) = self.focused_entry() {
            let _ = self.file_name.set_text_content(entry.display_name());
        }
    }

    pub(super) fn sync_info_pane(&mut self) {
        let selected = self.focused_entry().cloned();
        self.info_pane
            .update(&self.directory, &self.wildcard, selected.as_ref());
    }

    pub(super) fn set_directory_and_mask(&mut self, directory: PathBuf, wildcard: String) {
        self.directory = directory;
        self.wildcard = if wildcard.is_empty() {
            all_files_pattern().to_string()
        } else {
            wildcard
        };
        self.read_directory();
    }

    pub(super) fn resolve_input_path(&self, text: &str) -> PathBuf {
        let trimmed = text.trim();
        let path = Path::new(trimmed);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.directory.join(path)
        }
    }

    pub(super) fn handle_submit(&mut self, command: CommandId) -> EventResult {
        if command == CommandId::CANCEL {
            return EventResult::command(CommandId::CANCEL);
        }

        if command == CommandId::FILE_CLEAR {
            let _ = self.file_name.set_text_content("");
            self.sync_info_pane();
            return EventResult::command(CommandId::FILE_CLEAR).with_focus(self.file_name.id());
        }

        let raw = self.file_name.text().trim().to_string();
        if raw.is_empty() {
            return EventResult::handled().with_feedback(FeedbackUpdate::Set(
                Feedback::error("Please enter or select a file name.")
                    .with_source(self.file_name.id()),
            ));
        }

        if contains_wildcards(&raw) {
            let (directory, wildcard) = parse_wildcard_spec_from_base(&raw, &self.directory);
            self.set_directory_and_mask(directory, wildcard.clone());
            let _ = self.file_name.set_text_content(&raw);
            return EventResult::handled().with_focus(self.file_list.id());
        }

        let path = self.resolve_input_path(&raw);
        if path.is_dir() {
            self.set_directory_and_mask(path, self.wildcard.clone());
            let _ = self.file_name.set_text_content(all_files_pattern());
            return EventResult::handled().with_focus(self.file_list.id());
        }

        EventResult::command(command)
            .with_focus(self.file_name.id())
            .with_record_history()
    }

    pub(super) fn activate_focused_entry(&mut self, command: CommandId) -> EventResult {
        let Some(entry) = self.focused_entry().cloned() else {
            return EventResult::ignored();
        };
        if entry.is_dir {
            let next_directory = if entry.name == ".." {
                self.directory
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| self.directory.clone())
            } else {
                self.directory.join(&entry.name)
            };
            self.set_directory_and_mask(next_directory, self.wildcard.clone());
            let _ = self.file_name.set_text_content(all_files_pattern());
            EventResult::handled().with_focus(self.file_list.id())
        } else {
            let _ = self.file_name.set_text_content(&entry.name);
            EventResult::command(command)
                .with_focus(self.file_name.id())
                .with_record_history()
        }
    }

    pub(super) fn contains_focus(&self, focused: Option<WidgetId>) -> bool {
        let Some(focused) = focused else {
            return false;
        };
        self.contains_id(focused)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let window_focused = if self.contains_focus(focused) {
            Some(self.window.id())
        } else {
            focused
        };
        self.window
            .draw(surface, parent_origin, clip, surface_origin, window_focused);

        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return;
        };
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.file_name.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.input_label.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.file_history.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.file_list.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.files_label.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        draw_button_group(
            &self.buttons,
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.info_pane
            .draw(surface, content_origin, content_clip, surface_origin);
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        if focused != Some(self.file_name.id()) {
            return None;
        }
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.file_name
            .text_cursor_position(content_origin, content_clip, focused)
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.role() == role)
            .map(Button::id)
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::command)
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::role)
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        let _ = target;
        None
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.file_name.first_invalid()
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.file_list.id() {
            self.last_clicked_item = None;
            return self.file_list.cancel_pointer_interaction(target);
        }
        if target == self.file_history.id() {
            return self.file_history.cancel_pointer_interaction(target);
        }
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            return button.cancel_pointer_interaction(target);
        }
        if target == self.id() {
            self.window.close_pressed = false;
            self.window.zoom_pressed = false;
            self.window.finish_drag();
            return true;
        }
        false
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if point.y == absolute_bounds.top() && absolute_bounds.contains(point) {
            return Some(self.id());
        }
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.file_name
            .hit_test(point, content_origin, content_clip)
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.file_history
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| self.file_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.files_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| absolute_bounds.contains(point).then_some(self.id()))
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.file_name
            .hit_test(point, content_origin, content_clip)
            .map(|_| self.file_name.id())
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.file_name.id())
            })
            .or_else(|| {
                self.file_history
                    .focus_target_at(point, content_origin, content_clip)
            })
            .or_else(|| self.file_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.files_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.file_list.id())
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| self.first_focusable())
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        let _ = clipboard;
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target)
            && button.command() == command
        {
            return self.handle_submit(command);
        }
        EventResult::ignored()
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        let _ = clipboard_available;
        if !self.contains_id(target) {
            return None;
        }
        self.buttons
            .iter()
            .find(|button| button.command() == command)
            .map(|_| match command {
                CommandId::FILE_OPEN | CommandId::FILE_REPLACE => {
                    !self.file_name.text().trim().is_empty()
                }
                CommandId::FILE_CLEAR => !self.file_name.text().is_empty(),
                CommandId::CANCEL => true,
                _ => true,
            })
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            let previous_size = self.window.bounds.size;
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                if self.window.bounds.size != previous_size {
                    self.requested_size = Some(self.window.bounds.size);
                    self.arrange_controls();
                }
                return drag_result;
            }
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.file_list.id() => {
                self.last_clicked_item = None;
                return self.activate_focused_entry(CommandId::FILE_OPEN);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.file_name.id() => {
                self.last_clicked_item = None;
                let submit_command = self
                    .find_button_by_role(ButtonRole::Default)
                    .and_then(|button_id| self.command_for(button_id))
                    .unwrap_or(CommandId::FILE_OPEN);
                return self.handle_submit(submit_command);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some()
                    && let Some(button) =
                        self.buttons.iter_mut().find(|button| button.id() == target)
                {
                    let result = button.route_event_to(target, event);
                    if let Some(command) = result.command_id() {
                        return self.handle_submit(command);
                    }
                    return result;
                }
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default)
                    && let Some(button) = self
                        .buttons
                        .iter_mut()
                        .find(|button| button.id() == default_button)
                {
                    let result = button.route_event_to(default_button, event);
                    if let Some(command) = result.command_id() {
                        return self.handle_submit(command);
                    }
                    return result;
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => {
                self.last_clicked_item = None;
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel)
                    && let Some(command) = self.command_for(cancel_button)
                {
                    return EventResult::command(command);
                }
            }
            _ => {}
        }

        let previous_selection = self.file_list.selected();
        let result = if target == self.file_name.id() {
            self.file_name.route_event_to(target, event)
        } else if target == self.file_history.id() {
            self.file_history.route_event_to(target, event)
        } else if target == self.file_list.id() {
            self.file_list.route_event_to(target, event)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_event_to(target, event)
        } else {
            EventResult::ignored()
        };

        if target == self.file_list.id() && self.file_list.selected() != previous_selection {
            self.sync_list_focus_to_input();
            self.sync_info_pane();
        }

        if let Some(command) = result.command_id() {
            return self.handle_submit(command);
        }
        result
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if target == self.id() {
            let absolute_bounds = self
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let Some(window_clip) = absolute_bounds.intersect(clip) else {
                return EventResult::ignored();
            };
            let close_activated = matches!(
                mouse,
                MouseEvent::Up {
                    button: MouseButton::Left,
                    position,
                } if self
                    .window
                    .close_pressed
                    && self
                        .window
                        .close_button_bounds(absolute_bounds)
                        .and_then(|bounds| bounds.intersect(window_clip))
                        .is_some_and(|bounds| bounds.contains(position))
            );
            let previous_size = self.window.bounds.size;
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            if self.window.bounds.size != previous_size {
                self.requested_size = Some(self.window.bounds.size);
                self.arrange_controls();
            }
            if close_activated {
                return EventResult::command(CommandId::CANCEL);
            }
            return result;
        }

        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return EventResult::ignored();
        };
        let clicked_item = match mouse {
            MouseEvent::Down { position, .. } | MouseEvent::Up { position, .. } => {
                self.file_list.item_at_position(
                    position,
                    self.file_list
                        .bounds
                        .translate(content_origin.x, content_origin.y),
                )
            }
            MouseEvent::Move { .. }
            | MouseEvent::Drag { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        let previous_selection = self.file_list.selected();
        let result = if target == self.file_name.id() {
            self.last_clicked_item = None;
            self.file_name
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.input_label.id() {
            self.last_clicked_item = None;
            self.input_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.file_history.id() {
            self.last_clicked_item = None;
            self.file_history
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.file_list.id() {
            let result =
                self.file_list
                    .route_mouse_event_to(target, mouse, content_origin, content_clip);
            match mouse {
                MouseEvent::Down {
                    button: MouseButton::Left,
                    ..
                } => {
                    if clicked_item.is_none() {
                        self.last_clicked_item = None;
                    }
                }
                MouseEvent::Up {
                    button: MouseButton::Left,
                    ..
                } => {
                    if let Some(item) = clicked_item {
                        if self.last_clicked_item == Some(item) {
                            self.last_clicked_item = None;
                            return self.activate_focused_entry(CommandId::FILE_OPEN);
                        }
                        self.last_clicked_item = Some(item);
                    } else {
                        self.last_clicked_item = None;
                    }
                }
                MouseEvent::Move { .. }
                | MouseEvent::Drag { .. }
                | MouseEvent::ScrollUp { .. }
                | MouseEvent::ScrollDown { .. }
                | MouseEvent::Down { .. }
                | MouseEvent::Up { .. } => {}
            }
            result
        } else if target == self.files_label.id() {
            self.last_clicked_item = None;
            self.files_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            self.last_clicked_item = None;
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            self.last_clicked_item = None;
            EventResult::ignored()
        };

        if target == self.file_list.id() && self.file_list.selected() != previous_selection {
            self.sync_list_focus_to_input();
            self.sync_info_pane();
        }

        if let Some(command) = result.command_id() {
            return self.handle_submit(command);
        }
        result
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        if previous == Some(self.file_name.id()) {
            self.file_name.set_focus_state(false);
        }
        if current == Some(self.file_name.id()) {
            self.file_name.set_focus_state(true);
        }
    }
}

fn build_file_dialog_buttons(
    id: WidgetId,
    options: FileDialogOptions,
    captions: &FileDialogCaptions,
) -> Vec<Button> {
    let mut buttons = Vec::new();
    let mut y = 2;
    let mut role = ButtonRole::Default;
    for (label, command, enabled) in [
        (
            captions.open.as_str(),
            CommandId::FILE_OPEN,
            (options & FileDialogOptions::OPEN_BUTTON) != 0,
        ),
        (
            captions.ok.as_str(),
            CommandId::FILE_OPEN,
            (options & FileDialogOptions::OK_BUTTON) != 0,
        ),
        (
            captions.replace.as_str(),
            CommandId::FILE_REPLACE,
            (options & FileDialogOptions::REPLACE_BUTTON) != 0,
        ),
        (
            captions.clear.as_str(),
            CommandId::FILE_CLEAR,
            (options & FileDialogOptions::CLEAR_BUTTON) != 0,
        ),
    ] {
        if !enabled {
            continue;
        }
        let mut button = Button::with_bounds(
            WidgetId::new(id.0 + FileDialog::BUTTON_BASE_OFFSET + buttons.len() as u64),
            Rect::new(35, y, 11, 2),
            label,
            command,
        )
        .with_role(role);
        if role == ButtonRole::Default {
            button = button.default();
            role = ButtonRole::Normal;
        }
        buttons.push(button);
        y += 3;
    }
    buttons.push(
        Button::with_bounds(
            WidgetId::new(id.0 + FileDialog::BUTTON_BASE_OFFSET + buttons.len() as u64),
            Rect::new(35, y, 11, 2),
            captions.cancel.as_str(),
            CommandId::CANCEL,
        )
        .cancel(),
    );
    y += 3;
    if (options & FileDialogOptions::HELP_BUTTON) != 0 {
        buttons.push(Button::with_bounds(
            WidgetId::new(id.0 + FileDialog::BUTTON_BASE_OFFSET + buttons.len() as u64),
            Rect::new(35, y, 11, 2),
            captions.help.as_str(),
            CommandId::HELP,
        ));
    }
    buttons
}

pub(super) fn all_files_pattern() -> &'static str {
    #[cfg(unix)]
    {
        "*"
    }
    #[cfg(not(unix))]
    {
        "*.*"
    }
}

pub(super) fn contains_wildcards(text: &str) -> bool {
    text.contains('*') || text.contains('?') || text.contains(';')
}

pub(super) fn parse_wildcard_spec(spec: &str) -> (PathBuf, String) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    parse_wildcard_spec_from_base(spec, &cwd)
}

pub(super) fn parse_wildcard_spec_from_base(spec: &str, base: &Path) -> (PathBuf, String) {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return (base.to_path_buf(), all_files_pattern().to_string());
    }

    let path = Path::new(trimmed);
    if !contains_wildcards(trimmed) && path.is_dir() {
        return (path.to_path_buf(), all_files_pattern().to_string());
    }

    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| {
            if parent.is_absolute() {
                parent.to_path_buf()
            } else {
                base.join(parent)
            }
        })
        .unwrap_or_else(|| base.to_path_buf());
    let wildcard = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(all_files_pattern())
        .to_string();
    (directory, wildcard)
}

pub(super) fn normalize_file_dialog_path(path: &Path) -> PathBuf {
    if path.exists() {
        return path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    }

    let file_name = path.file_name().map(OsStr::to_os_string);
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
        Some(file_name) => normalized_parent.join(file_name),
        None => normalized_parent,
    }
}

pub(super) fn read_directory_entries(directory: &Path, wildcard: &str) -> Vec<FileDialogEntry> {
    let mut entries = Vec::new();
    entries.push(FileDialogEntry {
        name: "..".to_string(),
        is_dir: true,
        size: 0,
        modified: None,
    });
    if let Ok(read_dir) = fs::read_dir(directory) {
        for item in read_dir.flatten() {
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            let name = item.file_name().to_string_lossy().to_string();
            if name == "." || name == ".." {
                continue;
            }
            if file_type.is_dir() || matches_mask_list(&name, wildcard) {
                let metadata = item.metadata().ok();
                entries.push(FileDialogEntry {
                    name,
                    is_dir: file_type.is_dir(),
                    size: metadata.as_ref().map_or(0, |meta| meta.len()),
                    modified: metadata.and_then(|meta| meta.modified().ok()),
                });
            }
        }
    }
    entries.sort_by(|left, right| {
        use std::cmp::Ordering;
        if left.name == ".." {
            return Ordering::Less;
        }
        if right.name == ".." {
            return Ordering::Greater;
        }
        match (left.is_dir, right.is_dir) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => compare_file_names(&left.name, &right.name),
        }
    });
    entries
}

pub(super) fn compare_file_names(left: &str, right: &str) -> std::cmp::Ordering {
    #[cfg(unix)]
    {
        left.cmp(right)
    }
    #[cfg(not(unix))]
    {
        left.to_ascii_lowercase().cmp(&right.to_ascii_lowercase())
    }
}

pub(super) fn matches_mask_list(name: &str, masks: &str) -> bool {
    masks
        .split(';')
        .any(|mask| wildcard_match(mask.trim(), name))
}

pub(super) fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t, mut star, mut match_index) = (0usize, 0usize, None, 0usize);

    while t < text.len() {
        let chars_equal = p < pattern.len() && char_eq(pattern[p], text[t]);
        if p < pattern.len() && (pattern[p] == '?' || chars_equal) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            p += 1;
            match_index = t;
        } else if let Some(star_index) = star {
            p = star_index + 1;
            match_index += 1;
            t = match_index;
        } else {
            return false;
        }
    }

    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

pub(super) fn char_eq(left: char, right: char) -> bool {
    #[cfg(unix)]
    {
        left == right
    }
    #[cfg(not(unix))]
    {
        left.eq_ignore_ascii_case(&right)
    }
}

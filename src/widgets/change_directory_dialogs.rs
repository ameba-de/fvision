//! Change-directory dialog and directory tree helpers.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::core::{
    AxisSizePolicy, AxisSizeTarget, CommandId, ControlThemeContext, ControlThemeSet, Event,
    KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size,
    Surface, Theme,
};

use super::{
    Button, ButtonRole, Feedback, HelpContext, History, HistoryId, InputLine, Label,
    NO_HELP_CONTEXT, TreeView, TreeViewNode, WidgetId, WidgetNode, Window,
    buttons::{draw_button_group, set_button_label},
    events::{EventResult, FeedbackUpdate},
    file_dialogs::compare_file_names,
    text::marked_text_width,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeDirectoryDialogCaptions {
    pub title: String,
    pub directory_name: String,
    pub directory_tree: String,
    pub ok: String,
    pub change_directory: String,
    pub revert: String,
}

impl Default for ChangeDirectoryDialogCaptions {
    fn default() -> Self {
        Self {
            title: "Change Directory".into(),
            directory_name: "Directory ~n~ame".into(),
            directory_tree: "Directory ~t~ree".into(),
            ok: "~O~K".into(),
            change_directory: "~C~hdir".into(),
            revert: "~R~evert".into(),
        }
    }
}

impl ChangeDirectoryDialogCaptions {
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    #[must_use]
    pub fn with_directory_name(mut self, label: impl Into<String>) -> Self {
        self.directory_name = label.into();
        self
    }

    #[must_use]
    pub fn with_directory_tree(mut self, label: impl Into<String>) -> Self {
        self.directory_tree = label.into();
        self
    }

    #[must_use]
    pub fn with_ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }

    #[must_use]
    pub fn with_change_directory(mut self, label: impl Into<String>) -> Self {
        self.change_directory = label.into();
        self
    }

    #[must_use]
    pub fn with_revert(mut self, label: impl Into<String>) -> Self {
        self.revert = label.into();
        self
    }
}

fn build_change_directory_dialog_buttons(
    id: WidgetId,
    captions: &ChangeDirectoryDialogCaptions,
) -> Vec<Button> {
    let mut buttons = Vec::new();
    let mut y = 5;
    for (index, (label, command, role)) in [
        (captions.ok.as_str(), CommandId::OK, ButtonRole::Default),
        (
            captions.change_directory.as_str(),
            CommandId::CHANGE_DIR,
            ButtonRole::Normal,
        ),
        (
            captions.revert.as_str(),
            CommandId::REVERT,
            ButtonRole::Normal,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut button = Button::with_bounds(
            WidgetId::new(id.0 + ChangeDirectoryDialog::BUTTON_BASE_OFFSET + index as u64),
            Rect::new(34, y, 10, 2),
            label,
            command,
        )
        .with_role(role);
        if role == ButtonRole::Default {
            button = button.default();
        }
        buttons.push(button);
        y += 3;
    }
    buttons
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DirListEntry {
    pub(super) outline_path: Vec<usize>,
    pub(super) directory: PathBuf,
}

pub(super) fn normalize_directory_path(path: &Path) -> PathBuf {
    if path.as_os_str().is_empty() {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from(Path::new("/")));
    }
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

pub(super) fn directory_string_without_trailing_separator(path: &Path) -> String {
    let display = path.display().to_string();
    if display.len() > 1 && display.ends_with(std::path::MAIN_SEPARATOR) {
        display
            .trim_end_matches(std::path::MAIN_SEPARATOR)
            .to_string()
    } else {
        display
    }
}

pub(super) fn directory_string_with_trailing_separator(path: &Path) -> String {
    let display = path.display().to_string();
    if display.ends_with(std::path::MAIN_SEPARATOR) {
        display
    } else {
        format!("{display}{}", std::path::MAIN_SEPARATOR)
    }
}

fn outline_node_at_path_mut<'a>(
    node: &'a mut TreeViewNode,
    path: &[usize],
) -> Option<&'a mut TreeViewNode> {
    let mut current = node;
    for index in path {
        current = current.children.get_mut(*index)?;
    }
    Some(current)
}

fn directory_tree_parts(directory: &Path) -> (PathBuf, String, Vec<OsString>) {
    let mut root_path = PathBuf::new();
    let mut normal_components = Vec::new();

    for component in directory.components() {
        match component {
            std::path::Component::Prefix(prefix) => root_path.push(prefix.as_os_str()),
            std::path::Component::RootDir => root_path.push(component.as_os_str()),
            std::path::Component::Normal(name) => normal_components.push(name.to_os_string()),
            std::path::Component::CurDir | std::path::Component::ParentDir => {}
        }
    }

    if root_path.as_os_str().is_empty() {
        root_path = PathBuf::from(std::path::MAIN_SEPARATOR.to_string());
    }

    let root_label = directory_string_with_trailing_separator(&root_path);
    (root_path, root_label, normal_components)
}

fn child_directories(directory: &Path) -> Vec<(String, PathBuf)> {
    let mut children = Vec::new();
    if let Ok(read_dir) = fs::read_dir(directory) {
        for item in read_dir.flatten() {
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            let name = item.file_name().to_string_lossy().to_string();
            if name == "." || name == ".." {
                continue;
            }
            children.push((name, item.path()));
        }
    }
    children.sort_by(|left, right| compare_file_names(&left.0, &right.0));
    children
}

fn directory_has_subdirectories(directory: &Path) -> bool {
    fs::read_dir(directory)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|item| item.file_type().ok())
        .any(|file_type| file_type.is_dir())
}

pub(super) fn build_directory_tree_outline(
    directory: &Path,
) -> (TreeViewNode, Vec<DirListEntry>, Vec<usize>) {
    let directory = normalize_directory_path(directory);
    let (mut current, root_label, normal_components) = directory_tree_parts(&directory);
    let mut root = TreeViewNode::new(root_label).with_expanded(true);
    let mut entries = Vec::new();
    let mut current_path = Vec::new();

    entries.push(DirListEntry {
        outline_path: current_path.clone(),
        directory: current.clone(),
    });

    for component in normal_components {
        let name = component.to_string_lossy().to_string();
        current.push(&component);
        let parent =
            outline_node_at_path_mut(&mut root, &current_path).expect("parent outline path");
        let child_index = parent.children.len();
        parent.push_child(TreeViewNode::new(name).with_expanded(true));
        current_path.push(child_index);
        entries.push(DirListEntry {
            outline_path: current_path.clone(),
            directory: current.clone(),
        });
    }

    for (name, path) in child_directories(&directory) {
        let has_subdirs = directory_has_subdirectories(&path);
        let parent =
            outline_node_at_path_mut(&mut root, &current_path).expect("current outline path");
        let child_index = parent.children.len();
        parent.push_child(
            TreeViewNode::new(name)
                .with_expanded(false)
                .with_has_children_hint(has_subdirs),
        );
        let mut child_path = current_path.clone();
        child_path.push(child_index);
        entries.push(DirListEntry {
            outline_path: child_path,
            directory: path,
        });
    }

    (root, entries, current_path)
}

/// FVision directory tree list used by [`ChangeDirectoryDialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryListBox {
    pub(super) id: WidgetId,
    pub(super) bounds: Rect,
    pub(super) help_ctx: HelpContext,
    pub(super) outline: TreeView,
    pub(super) entries: Vec<DirListEntry>,
    pub(super) current_directory: PathBuf,
    pub(super) last_clicked_item: Option<usize>,
}

impl DirectoryListBox {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect) -> Self {
        let current_directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let mut dir_list = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            outline: TreeView::with_bounds(id, bounds, TreeViewNode::new("/"))
                .with_vertical_scrollbar(),
            entries: Vec::new(),
            current_directory,
            last_clicked_item: None,
        };
        dir_list.set_directory(std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")));
        dir_list
    }
    #[must_use]
    pub fn new(id: WidgetId) -> Self {
        Self::with_bounds(id, Rect::default())
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self.outline = self.outline.with_help_ctx(help_ctx);
        self
    }

    pub(super) fn apply_theme_in_context(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.outline
            .apply_theme_in_context(theme, context, controls);
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.outline.is_focusable()
    }

    pub(super) fn set_directory(&mut self, directory: impl AsRef<Path>) {
        let directory = normalize_directory_path(directory.as_ref());
        let (root, entries, current_path) = build_directory_tree_outline(&directory);
        self.current_directory = directory;
        self.entries = entries;
        self.outline.root = root;
        let current_index = self
            .outline
            .visible_entries()
            .iter()
            .position(|entry| entry.path == current_path)
            .unwrap_or(0);
        self.outline.focused_item = current_index;
        self.outline.top_item = current_index.saturating_sub(self.outline.visible_rows() / 2);
        self.outline.horizontal_offset = 0;
        self.outline.clamp_state();
        self.last_clicked_item = None;
    }

    pub(super) fn selected_directory(&self) -> Option<PathBuf> {
        let path = self.outline.current_path()?;
        self.entries
            .iter()
            .find(|entry| entry.outline_path == path)
            .map(|entry| entry.directory.clone())
    }

    #[cfg(test)]
    pub(super) fn focus_directory(&mut self, directory: &Path) -> bool {
        let target = normalize_directory_path(directory);
        let Some(entry) = self.entries.iter().find(|entry| entry.directory == target) else {
            return false;
        };
        let Some(index) = self
            .outline
            .visible_entries()
            .iter()
            .position(|visible| visible.path == entry.outline_path)
        else {
            return false;
        };
        self.outline.focus_item(index)
    }

    pub(super) fn selected_directory_has_subdirectories(&self) -> bool {
        let Some(directory) = self.selected_directory() else {
            return false;
        };
        fs::read_dir(&directory)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|item| item.file_type().ok())
            .any(|file_type| file_type.is_dir())
    }

    pub(super) fn enter_selected_directory(&mut self) -> bool {
        let Some(directory) = self.selected_directory() else {
            return false;
        };
        if directory == self.current_directory {
            return false;
        }
        self.set_directory(directory);
        true
    }

    pub(super) fn collapse_selected_directory(&mut self) -> bool {
        let Some(directory) = self.selected_directory() else {
            return false;
        };

        let target = if directory == self.current_directory {
            self.current_directory.parent().map(Path::to_path_buf)
        } else if self.current_directory.starts_with(&directory) {
            Some(directory)
        } else {
            None
        };

        let Some(target) = target else {
            return false;
        };
        let target = normalize_directory_path(&target);
        if target == self.current_directory {
            return false;
        }
        self.set_directory(target);
        true
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                return EventResult::command(CommandId::CHANGE_DIR).with_focus(self.id);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right | KeyCode::Char('+'),
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                if self.enter_selected_directory() {
                    return EventResult::handled().with_focus(self.id);
                }
                if self.selected_directory_has_subdirectories() {
                    return EventResult::handled().with_focus(self.id);
                }
                return EventResult::ignored();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Left | KeyCode::Char('-'),
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                return if self.collapse_selected_directory() {
                    EventResult::handled().with_focus(self.id)
                } else {
                    EventResult::ignored()
                };
            }
            _ => {}
        }

        self.outline.route_event_to(target, event)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clicked_item = match mouse {
            MouseEvent::Down { position, .. } | MouseEvent::Up { position, .. } => {
                self.outline.item_at_position(position, absolute_bounds)
            }
            MouseEvent::Move { .. }
            | MouseEvent::Drag { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        let result = self
            .outline
            .route_mouse_event_to(target, mouse, parent_origin, clip);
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
                        return EventResult::command(CommandId::CHANGE_DIR).with_focus(self.id);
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
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.outline.hit_test(point, parent_origin, clip)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.last_clicked_item = None;
        self.outline.cancel_pointer_interaction(target)
    }
}

/// FVision change-directory dialog.
#[derive(Debug, Clone)]
pub struct ChangeDirectoryDialog {
    pub(super) window: Window,
    pub(super) help_ctx: HelpContext,
    pub(super) palette_family: PaletteFamily,
    pub(super) dir_input: InputLine,
    pub(super) input_label: Label,
    pub(super) dir_history: History,
    pub(super) dir_list: DirectoryListBox,
    pub(super) dir_list_label: Label,
    pub(super) buttons: Vec<Button>,
    pub(super) captions: ChangeDirectoryDialogCaptions,
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    requested_size: Option<Size>,
}

impl ChangeDirectoryDialog {
    const DIR_INPUT_OFFSET: u64 = 1;
    const INPUT_LABEL_OFFSET: u64 = 2;
    const DIR_HISTORY_OFFSET: u64 = 3;
    const DIR_LIST_OFFSET: u64 = 4;
    const DIR_LIST_LABEL_OFFSET: u64 = 5;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(id: WidgetId, history_id: HistoryId) -> Self {
        let bounds = Rect::new(0, 0, 48, 18);
        let theme = Theme::default();
        let captions = ChangeDirectoryDialogCaptions::default();
        let mut window = Window::new(id, captions.title.clone(), bounds);
        window.apply_frame_theme(&theme.dialog);
        window.show_zoom = false;
        window.show_grow = true;

        let dir_input_id = WidgetId::new(id.0 + Self::DIR_INPUT_OFFSET);
        let dir_list_id = WidgetId::new(id.0 + Self::DIR_LIST_OFFSET);

        let mut dialog = Self {
            window,
            help_ctx: NO_HELP_CONTEXT,
            palette_family: PaletteFamily::Primary,
            dir_input: InputLine::with_bounds(dir_input_id, Rect::new(2, 2, 27, 1), 259),
            input_label: Label::with_bounds(
                WidgetId::new(id.0 + Self::INPUT_LABEL_OFFSET),
                Rect::new(
                    1,
                    1,
                    (marked_text_width(&captions.directory_name) + 1) as u16,
                    1,
                ),
                captions.directory_name.clone(),
            )
            .with_link(dir_input_id),
            dir_history: History::with_bounds(
                WidgetId::new(id.0 + Self::DIR_HISTORY_OFFSET),
                Rect::new(29, 2, 3, 1),
                dir_input_id,
                history_id,
            ),
            dir_list: DirectoryListBox::with_bounds(
                WidgetId::new(id.0 + Self::DIR_LIST_OFFSET),
                Rect::new(2, 5, 29, 10),
            ),
            dir_list_label: Label::with_bounds(
                WidgetId::new(id.0 + Self::DIR_LIST_LABEL_OFFSET),
                Rect::new(
                    1,
                    4,
                    (marked_text_width(&captions.directory_tree) + 1) as u16,
                    1,
                ),
                captions.directory_tree.clone(),
            )
            .with_link(dir_list_id),
            buttons: build_change_directory_dialog_buttons(id, &captions),
            captions,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(65))
                .with_minimum(48)
                .with_maximum(90),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(18)
                .with_maximum(35),
            requested_size: None,
        };
        dialog.arrange_controls();
        dialog.apply_theme(&theme);
        dialog.reload_from_system_directory();
        dialog.update_button_roles(Some(dialog.dir_input.id()));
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
    pub fn with_directory(mut self, directory: impl AsRef<Path>) -> Self {
        self.set_directory(directory.as_ref());
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: ChangeDirectoryDialogCaptions) -> Self {
        self.window = self.window.with_title(captions.title.clone());
        self.input_label = self.input_label.with_text(captions.directory_name.clone());
        self.input_label
            .set_width((marked_text_width(&captions.directory_name) + 1) as u16);
        self.dir_list_label = self
            .dir_list_label
            .with_text(captions.directory_tree.clone());
        self.dir_list_label
            .set_width((marked_text_width(&captions.directory_tree) + 1) as u16);
        set_button_label(&mut self.buttons, CommandId::OK, &captions.ok);
        set_button_label(
            &mut self.buttons,
            CommandId::CHANGE_DIR,
            &captions.change_directory,
        );
        set_button_label(&mut self.buttons, CommandId::REVERT, &captions.revert);
        self.captions = captions;
        self
    }

    #[must_use]
    pub fn selected_directory(&self) -> String {
        let resolved = self.resolve_input_directory();
        let normalized = resolved.canonicalize().unwrap_or(resolved);
        directory_string_with_trailing_separator(&normalized)
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let context = ControlThemeContext::Dialog(self.palette_family);
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        let controls = theme.control_themes(context);
        self.dir_input.apply_control_theme(&controls);
        self.input_label.apply_control_theme(&controls);
        self.dir_history.apply_control_theme(&controls);
        self.dir_list
            .apply_theme_in_context(theme, context, &controls);
        self.dir_list_label.apply_control_theme(&controls);
        for button in &mut self.buttons {
            button.apply_control_theme(&controls);
        }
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
        let width = width_policy.resolve(desktop_bounds.size.width, 48, desktop_bounds.size.width);
        let height =
            height_policy.resolve(desktop_bounds.size.height, 18, desktop_bounds.size.height);
        let x =
            desktop_bounds.left() + i32::from(desktop_bounds.size.width.saturating_sub(width) / 2);
        let y =
            desktop_bounds.top() + i32::from(desktop_bounds.size.height.saturating_sub(height) / 2);
        self.window.locate(Rect::new(x, y, width, height));
        self.arrange_controls();
    }

    fn arrange_controls(&mut self) {
        let width = self.window.bounds.size.width.saturating_sub(2);
        let height = self.window.bounds.size.height.saturating_sub(2);
        let side_x = width.saturating_sub(12) as i32;
        let left_width = side_x.saturating_sub(2).max(8) as u16;
        self.input_label.bounds.origin = Point::new(1, 1);
        self.dir_input.bounds = Rect::new(2, 2, left_width.saturating_sub(5), 1);
        self.dir_history.bounds = Rect::new(i32::from(left_width.saturating_sub(3)), 2, 3, 1);
        self.dir_list_label.bounds.origin = Point::new(1, 4);
        self.dir_list.bounds =
            Rect::new(2, 5, left_width.saturating_sub(3), height.saturating_sub(6));
        for (index, button) in self.buttons.iter_mut().enumerate() {
            button.bounds = Rect::new(side_x, 5 + index as i32 * 3, 10, 2);
        }
    }

    pub(super) fn set_directory(&mut self, directory: &Path) {
        let directory = normalize_directory_path(directory);
        self.dir_list.set_directory(&directory);
        let _ = self
            .dir_input
            .set_text_content(directory_string_without_trailing_separator(&directory));
    }

    pub(super) fn sync_selected_directory_to_input(&mut self) {
        if let Some(directory) = self.dir_list.selected_directory() {
            let _ = self
                .dir_input
                .set_text_content(directory_string_without_trailing_separator(&directory));
        }
    }

    fn reload_from_system_directory(&mut self) {
        let current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        self.set_directory(&current);
    }

    pub(super) fn resolve_input_directory(&self) -> PathBuf {
        let text = self.dir_input.text().trim();
        if text.is_empty() {
            return self.dir_list.current_directory.clone();
        }
        let path = Path::new(text);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.dir_list.current_directory.join(path)
        }
    }

    pub(super) fn handle_internal_command(&mut self, command: CommandId) -> EventResult {
        match command {
            CommandId::CHANGE_DIR => {
                let Some(directory) = self.dir_list.selected_directory() else {
                    return EventResult::ignored();
                };
                self.set_directory(&directory);
                EventResult::handled().with_focus(self.dir_list.id())
            }
            CommandId::REVERT => {
                self.reload_from_system_directory();
                EventResult::handled().with_focus(self.dir_list.id())
            }
            CommandId::OK | CommandId::CANCEL => {
                EventResult::command(command).with_focus(if command == CommandId::OK {
                    self.dir_input.id()
                } else {
                    self.dir_list.id()
                })
            }
            _ => EventResult::ignored(),
        }
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id() {
            return Some(self.help_ctx);
        }
        if target == self.dir_input.id() {
            return Some(self.dir_input.help_ctx());
        }
        if target == self.input_label.id() {
            return Some(self.input_label.help_ctx());
        }
        if target == self.dir_history.id() {
            return Some(self.dir_history.help_ctx());
        }
        if target == self.dir_list.id() {
            return Some(self.dir_list.help_ctx());
        }
        if target == self.dir_list_label.id() {
            return Some(self.dir_list_label.help_ctx());
        }
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::help_ctx)
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.dir_input.id()
            || id == self.input_label.id()
            || id == self.dir_history.id()
            || id == self.dir_list.id()
            || id == self.dir_list_label.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.dir_input.id())
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.dir_input.id());
        if self.dir_list.is_focusable() {
            ids.push(self.dir_list.id());
        }
        ids.extend(self.buttons.iter().map(Button::id));
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.input_label
            .matches_mnemonic(key)
            .or_else(|| self.dir_list_label.matches_mnemonic(key))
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

        self.dir_input.draw(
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
        self.dir_history.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.dir_list.outline.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.dir_list_label.draw(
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
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        if focused != Some(self.dir_input.id()) {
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
        self.dir_input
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

    pub(super) fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.dir_input.first_invalid()
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.dir_list.id() {
            return self.dir_list.cancel_pointer_interaction(target);
        }
        if target == self.dir_history.id() {
            return self.dir_history.cancel_pointer_interaction(target);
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
        self.dir_input
            .hit_test(point, content_origin, content_clip)
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.dir_history
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| self.dir_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.dir_list_label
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
        self.dir_input
            .hit_test(point, content_origin, content_clip)
            .map(|_| self.dir_input.id())
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.dir_input.id())
            })
            .or_else(|| {
                self.dir_history
                    .focus_target_at(point, content_origin, content_clip)
            })
            .or_else(|| self.dir_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.dir_list_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.dir_list.id())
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
            return self.handle_internal_command(command);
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
                CommandId::OK => self.resolve_input_directory().is_dir(),
                CommandId::CHANGE_DIR => self.dir_list.selected_directory().is_some(),
                CommandId::REVERT => true,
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
            }) if target == self.dir_input.id() => {
                let directory = self.resolve_input_directory();
                if directory.is_dir() {
                    self.set_directory(&directory);
                    return EventResult::handled().with_focus(self.dir_list.id());
                }
                return EventResult::handled()
                    .with_focus(self.dir_input.id())
                    .with_feedback(FeedbackUpdate::Set(
                        Feedback::error("Invalid directory.").with_source(self.dir_input.id()),
                    ));
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.dir_list.id() => {
                return self.handle_internal_command(CommandId::CHANGE_DIR);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default)
                    && let Some(button) = self
                        .buttons
                        .iter_mut()
                        .find(|button| button.id() == default_button)
                {
                    let result = button.route_event_to(default_button, event);
                    if let Some(command) = result.command_id() {
                        return self.handle_internal_command(command);
                    }
                    return result;
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => return EventResult::command(CommandId::CANCEL),
            _ => {}
        }

        let previous_selection = if target == self.dir_list.id() {
            self.dir_list.selected_directory()
        } else {
            None
        };

        let result = if target == self.dir_input.id() {
            self.dir_input.route_event_to(target, event)
        } else if target == self.dir_history.id() {
            self.dir_history.route_event_to(target, event)
        } else if target == self.dir_list.id() {
            self.dir_list.route_event_to(target, event)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_event_to(target, event)
        } else {
            EventResult::ignored()
        };

        if target == self.dir_list.id() && self.dir_list.selected_directory() != previous_selection
        {
            self.sync_selected_directory_to_input();
        }

        if let Some(command) = result.command_id() {
            return self.handle_internal_command(command);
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

        let previous_selection = if target == self.dir_list.id() {
            self.dir_list.selected_directory()
        } else {
            None
        };

        let result = if target == self.dir_input.id() {
            self.dir_input
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.input_label.id() {
            self.input_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.dir_history.id() {
            self.dir_history
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.dir_list.id() {
            self.dir_list
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.dir_list_label.id() {
            self.dir_list_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            EventResult::ignored()
        };

        if target == self.dir_list.id() && self.dir_list.selected_directory() != previous_selection
        {
            self.sync_selected_directory_to_input();
        }

        if let Some(command) = result.command_id() {
            return self.handle_internal_command(command);
        }
        result
    }

    pub(super) fn update_button_roles(&mut self, focused: Option<WidgetId>) {
        let list_focused = focused == Some(self.dir_list.id());
        for button in &mut self.buttons {
            if button.command() == CommandId::OK {
                button.role = if list_focused {
                    ButtonRole::Normal
                } else {
                    ButtonRole::Default
                };
            } else if button.command() == CommandId::CHANGE_DIR {
                button.role = if list_focused {
                    ButtonRole::Default
                } else {
                    ButtonRole::Normal
                };
            }
        }
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        if previous == Some(self.dir_input.id()) {
            self.dir_input.set_focus_state(false);
        }
        if current == Some(self.dir_input.id()) {
            self.dir_input.set_focus_state(true);
        }
        self.update_button_roles(current);
    }
}

/// FVision editable change-directory dialog wrapper.
#[derive(Debug, Clone)]
pub struct EditableChangeDirectoryDialog {
    inner: ChangeDirectoryDialog,
}

impl EditableChangeDirectoryDialog {
    #[must_use]
    pub fn new(id: WidgetId, history_id: HistoryId) -> Self {
        Self {
            inner: ChangeDirectoryDialog::new(id, history_id),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.inner.id()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.inner = self.inner.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.inner = self.inner.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: ChangeDirectoryDialogCaptions) -> Self {
        self.inner = self.inner.with_captions(captions);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.inner = self.inner.with_palette_family(family);
        self
    }

    #[must_use]
    pub fn with_directory(mut self, directory: impl AsRef<Path>) -> Self {
        self.inner = self.inner.with_directory(directory);
        self
    }
}

impl From<EditableChangeDirectoryDialog> for WidgetNode {
    fn from(value: EditableChangeDirectoryDialog) -> Self {
        Self::ChangeDirectoryDialog(value.inner)
    }
}

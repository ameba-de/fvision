//! Standard editable list dialog builder.

use crate::core::{
    AxisSizePolicy, AxisSizeTarget, CommandId, ControlThemeContext, Event, KeyCode, KeyEvent,
    MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Surface, Theme,
};

use super::{
    Button, ButtonRole, EditableListBox, HelpContext, Label, ListDialogOptions, WidgetId, Window,
    buttons::{draw_button_group, set_button_label},
    events::EventResult,
    text::marked_text_width,
};

const HC_LIST_DIALOG: HelpContext = 0xFF0A;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListDialogCaptions {
    pub new: String,
    pub edit: String,
    pub delete: String,
    pub ok: String,
    pub cancel: String,
    pub help: String,
}

impl Default for ListDialogCaptions {
    fn default() -> Self {
        Self {
            new: "~N~ew".into(),
            edit: "~E~dit".into(),
            delete: "~D~elete".into(),
            ok: "~O~K".into(),
            cancel: "Cancel".into(),
            help: "~H~elp".into(),
        }
    }
}

impl ListDialogCaptions {
    #[must_use]
    pub fn with_new(mut self, label: impl Into<String>) -> Self {
        self.new = label.into();
        self
    }

    #[must_use]
    pub fn with_edit(mut self, label: impl Into<String>) -> Self {
        self.edit = label.into();
        self
    }

    #[must_use]
    pub fn with_delete(mut self, label: impl Into<String>) -> Self {
        self.delete = label.into();
        self
    }

    #[must_use]
    pub fn with_ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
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

/// An editable list dialog with standard New, Edit, Delete, and Help commands.
///
/// It builds on [`EditableListBox`] and keeps command events payload-free.
#[derive(Debug, Clone)]
pub struct ListDialog {
    pub(super) window: Window,
    help_ctx: HelpContext,
    palette_family: PaletteFamily,
    list_label: Option<Label>,
    pub(super) list_box: EditableListBox,
    pub(super) buttons: Vec<Button>,
    last_clicked_item: Option<usize>,
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    requested_size: Option<Size>,
}

impl ListDialog {
    const LIST_LABEL_OFFSET: u64 = 1;
    const LIST_BOX_OFFSET: u64 = 2;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        items_label: impl Into<String>,
        items: impl IntoIterator<Item = impl Into<String>>,
        options: ListDialogOptions,
    ) -> Self {
        let list_box = EditableListBox::with_bounds(
            WidgetId::new(id.0 + Self::LIST_BOX_OFFSET),
            Rect::new(0, 0, 28, 8),
            items,
        )
        .without_divider();
        Self::with_list_box(id, title, items_label, options, list_box)
    }

    #[must_use]
    pub fn with_list_box(
        id: WidgetId,
        title: impl Into<String>,
        items_label: impl Into<String>,
        options: ListDialogOptions,
        mut list_box: EditableListBox,
    ) -> Self {
        let title = title.into();
        let items_label = items_label.into();
        let theme = Theme::default();
        let has_buttons = (options & ListDialogOptions::ALL_BUTTONS) != 0;
        let has_scrollbar = (options & ListDialogOptions::NO_SCROLLBAR) == 0;
        let has_items_label = !items_label.is_empty();

        let mut list_bounds = list_box.bounds();
        let button_count = 2
            + usize::from((options & ListDialogOptions::NEW) != 0)
            + usize::from((options & ListDialogOptions::EDIT) != 0)
            + usize::from((options & ListDialogOptions::DELETE) != 0)
            + usize::from((options & ListDialogOptions::HELP) != 0);
        if has_buttons && list_bounds.size.height < (button_count * 2) as u16 {
            list_bounds.size.height = (button_count * 2) as u16;
        }

        let mut dialog_width = list_bounds.size.width + 2;
        let mut dialog_height = list_bounds.size.height + 2;
        if has_buttons {
            dialog_width += 14;
            dialog_height = dialog_height.max((button_count as u16 * 2) + 5);
        }
        if has_items_label {
            dialog_height += 1;
        }
        dialog_width += 1;
        dialog_height = dialog_height.saturating_sub(1);

        let mut window = Window::new(id, title, Rect::new(0, 0, dialog_width, dialog_height));
        window.apply_frame_theme(&theme.dialog);
        window.show_zoom = false;
        window.show_grow = true;

        list_box.list_box.bounds.origin = if has_items_label {
            Point::new(1, 2)
        } else {
            Point::new(1, 1)
        };
        list_box.list_box.bounds.size = list_bounds.size;
        if has_scrollbar {
            list_box = list_box.with_vertical_scrollbar();
        }

        let list_label = has_items_label.then(|| {
            Label::with_bounds(
                WidgetId::new(id.0 + Self::LIST_LABEL_OFFSET),
                Rect::new(1, 1, (marked_text_width(&items_label) + 1) as u16, 1),
                items_label,
            )
            .with_link(list_box.id())
        });

        let buttons = if has_buttons {
            build_list_dialog_buttons(
                id,
                options,
                dialog_width as i32,
                dialog_height as i32,
                &ListDialogCaptions::default(),
            )
        } else {
            Vec::new()
        };

        let mut dialog = Self {
            window,
            help_ctx: HC_LIST_DIALOG,
            palette_family: PaletteFamily::Primary,
            list_label,
            list_box,
            buttons,
            last_clicked_item: None,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(60))
                .with_minimum(dialog_width)
                .with_maximum(120),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(60))
                .with_minimum(dialog_height)
                .with_maximum(45),
            requested_size: None,
        };
        dialog.arrange_controls();
        dialog.apply_theme(&theme);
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
    pub const fn list_box_id(&self) -> WidgetId {
        self.list_box.id()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.list_box.selected()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.list_box.selected_text()
    }

    #[must_use]
    pub fn items(&self) -> &[String] {
        self.list_box.items()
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
    pub fn with_captions(mut self, captions: ListDialogCaptions) -> Self {
        set_button_label(&mut self.buttons, CommandId::NEW, &captions.new);
        set_button_label(&mut self.buttons, CommandId::EDIT, &captions.edit);
        set_button_label(&mut self.buttons, CommandId::DELETE, &captions.delete);
        set_button_label(&mut self.buttons, CommandId::OK, &captions.ok);
        set_button_label(&mut self.buttons, CommandId::CANCEL, &captions.cancel);
        set_button_label(&mut self.buttons, CommandId::HELP, &captions.help);
        self
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let context = ControlThemeContext::Dialog(self.palette_family);
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        let controls = theme.control_themes(context);
        if let Some(label) = &mut self.list_label {
            label.apply_control_theme(&controls);
        }
        self.list_box
            .apply_theme_in_context(theme, context, &controls);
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
        let minimum_width = self.width_policy.minimum.max(1);
        let minimum_height = self.height_policy.minimum.max(1);
        let width = width_policy.resolve(
            desktop_bounds.size.width,
            minimum_width,
            desktop_bounds.size.width,
        );
        let height = height_policy.resolve(
            desktop_bounds.size.height,
            minimum_height,
            desktop_bounds.size.height,
        );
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
        let list_y = if self.list_label.is_some() { 2 } else { 1 };
        let list_width = if self.buttons.is_empty() {
            width.saturating_sub(2)
        } else {
            width.saturating_sub(15)
        };
        self.list_box.list_box.bounds = Rect::new(
            1,
            list_y,
            list_width,
            height.saturating_sub(list_y as u16).saturating_sub(1),
        );
        if let Some(label) = &mut self.list_label {
            label.bounds.origin = Point::new(1, 1);
        }
        let button_x = width.saturating_sub(11) as i32;
        for button in &mut self.buttons {
            button.bounds.origin.x = button_x;
        }
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id() {
            return Some(self.help_ctx);
        }
        if let Some(label) = &self.list_label
            && target == label.id()
        {
            return Some(label.help_ctx());
        }
        if target == self.list_box.id() {
            return Some(self.list_box.help_ctx());
        }
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::help_ctx)
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || self
                .list_label
                .as_ref()
                .is_some_and(|label| label.id() == id)
            || id == self.list_box.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.list_box
            .is_focusable()
            .then_some(self.list_box.id())
            .or_else(|| self.buttons.first().map(Button::id))
            .or(Some(self.id()))
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        let start_len = ids.len();
        if self.list_box.is_focusable() {
            ids.push(self.list_box.id());
        }
        ids.extend(self.buttons.iter().map(Button::id));
        if ids.len() == start_len {
            ids.push(self.id());
        }
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.list_label
            .as_ref()
            .and_then(|label| label.matches_mnemonic(key))
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.matches_mnemonic(key))
            .map(Button::id)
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

    fn button_enabled(&self, target: WidgetId) -> Option<bool> {
        let command = self.command_for(target)?;
        Some(match command {
            CommandId::NEW => true,
            CommandId::EDIT | CommandId::DELETE | CommandId::OK => {
                self.list_box.selected().is_some()
            }
            CommandId::CANCEL | CommandId::HELP => true,
            _ => true,
        })
    }

    fn delete_selected(&mut self) -> bool {
        let Some(index) = self.list_box.selected() else {
            return false;
        };
        if index >= self.list_box.list_box.items.len() {
            return false;
        }
        self.list_box.list_box.items.remove(index);
        self.list_box.list_box.clamp_state();
        self.last_clicked_item = None;
        true
    }

    fn add_new_item(&mut self) -> bool {
        self.list_box.list_box.items.push(String::new());
        let index = self.list_box.list_box.items.len() - 1;
        let _ = self.list_box.list_box.focus_item(index);
        self.list_box.list_box.clamp_state();
        let _ = self
            .list_box
            .route_command_to(self.list_box.id(), CommandId::EDIT, &mut None);
        self.last_clicked_item = None;
        true
    }

    fn edit_selected(&mut self) -> bool {
        self.last_clicked_item = None;
        self.list_box
            .route_command_to(self.list_box.id(), CommandId::EDIT, &mut None)
            .is_handled()
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let window_focused = if self.contains_id(focused.unwrap_or(WidgetId::new(u64::MAX))) {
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

        if let Some(label) = &self.list_label {
            label.draw(
                surface,
                content_origin,
                content_clip,
                surface_origin,
                focused,
            );
        }
        self.list_box.draw(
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
        self.list_box
            .text_cursor_position(content_origin, content_clip, focused)
    }

    fn route_event_to_target(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if target == self.list_box.id() {
            self.list_box.route_event_to(target, event)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_event_to(target, event)
        } else {
            EventResult::ignored()
        }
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
            if key.modifiers.alt {
                let result = self.route_event_to_target(target, event);
                if result.is_handled() {
                    if let Some(command) = result.command_id() {
                        return self.handle_button_command(command);
                    }
                    return result;
                }
                if let Some(button_id) = self.button_hotkey_target(*key)
                    && let Some(command) = self.command_for(button_id)
                {
                    return self.handle_button_command(command);
                }
                return result;
            }
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) if self.list_box.editor.is_none() => {
                self.last_clicked_item = None;
                return EventResult::command(CommandId::CANCEL);
            }
            _ => {}
        }

        let is_enter = matches!(
            event,
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            })
        );

        let result = self.route_event_to_target(target, event);

        if is_enter {
            if result.is_handled() {
                return result;
            }
            if target == self.list_box.id() && self.list_box.editor.is_none() {
                self.last_clicked_item = None;
                return EventResult::command(CommandId::OK);
            }
            if self.command_for(target).is_some() {
                if let Some(command) = result.command_id() {
                    return self.handle_button_command(command);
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
                    return self.handle_button_command(command);
                }
                return result;
            }
        }

        if let Some(command) = result.command_id() {
            return self.handle_button_command(command);
        }
        result
    }

    pub(super) fn handle_button_command(&mut self, command: CommandId) -> EventResult {
        match command {
            CommandId::NEW => {
                let _ = self.add_new_item();
                EventResult::handled().with_focus(self.list_box.id())
            }
            CommandId::EDIT => {
                let _ = self.edit_selected();
                EventResult::handled().with_focus(self.list_box.id())
            }
            CommandId::DELETE => {
                let _ = self.delete_selected();
                EventResult::handled().with_focus(self.list_box.id())
            }
            CommandId::OK | CommandId::CANCEL | CommandId::HELP => EventResult::command(command),
            _ => EventResult::command(command),
        }
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        let _ = clipboard;
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if target == self.list_box.id() {
            let result = self.list_box.route_command_to(target, command, &mut None);
            if let Some(command) = result.command_id() {
                return self.handle_button_command(command);
            }
            return result;
        }
        if self.buttons.iter().any(|button| button.id() == target) {
            return self.handle_button_command(command);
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
        if let Some(button) = self
            .buttons
            .iter()
            .find(|button| button.command() == command)
        {
            return self.button_enabled(button.id());
        }
        if target == self.list_box.id() {
            return self
                .list_box
                .command_enabled_for(target, command, false)
                .or_else(|| {
                    (command == CommandId::OK).then_some(self.list_box.selected().is_some())
                });
        }
        if self.buttons.iter().any(|button| button.id() == target) {
            return self.button_enabled(target);
        }
        None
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
                self.list_box.list_box.item_at_position(
                    position,
                    self.list_box
                        .bounds()
                        .translate(content_origin.x, content_origin.y),
                )
            }
            MouseEvent::Move { .. }
            | MouseEvent::Drag { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        let result = if target == self.list_box.id() {
            let result =
                self.list_box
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
                } if self.list_box.editor.is_none() => {
                    if let Some(item) = clicked_item {
                        if self.last_clicked_item == Some(item) {
                            self.last_clicked_item = None;
                            return EventResult::command(CommandId::OK);
                        }
                        self.last_clicked_item = Some(item);
                    } else {
                        self.last_clicked_item = None;
                    }
                }
                _ => {}
            }
            result
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            self.last_clicked_item = None;
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if let Some(label) = &mut self.list_label {
            if label.id() == target {
                self.last_clicked_item = None;
                label.route_mouse_event_to(target, mouse, content_origin, content_clip)
            } else {
                EventResult::ignored()
            }
        } else {
            EventResult::ignored()
        };

        if let Some(command) = result.command_id() {
            return self.handle_button_command(command);
        }
        result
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
        self.list_label
            .as_ref()
            .and_then(|label| label.hit_test(point, content_origin, content_clip))
            .or_else(|| self.list_box.hit_test(point, content_origin, content_clip))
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
        self.list_label
            .as_ref()
            .and_then(|label| {
                label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.list_box.id())
            })
            .or_else(|| {
                self.list_box
                    .focus_target_at(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| self.first_focusable())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.list_box.id() {
            self.last_clicked_item = None;
            return self.list_box.cancel_pointer_interaction(target);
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

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        self.list_box.apply_focus_change(previous, current);
    }
}

fn build_list_dialog_buttons(
    id: WidgetId,
    options: ListDialogOptions,
    dialog_width: i32,
    dialog_height: i32,
    captions: &ListDialogCaptions,
) -> Vec<Button> {
    let optional_count = usize::from((options & ListDialogOptions::NEW) != 0)
        + usize::from((options & ListDialogOptions::EDIT) != 0)
        + usize::from((options & ListDialogOptions::DELETE) != 0)
        + usize::from((options & ListDialogOptions::HELP) != 0);
    let mut gap = ((dialog_height - 2) / (optional_count as i32 + 2)).max(2);
    if gap < 2 {
        gap = 2;
    }
    let mut line = 2;
    let mut buttons = Vec::new();
    let push_button = |buttons: &mut Vec<Button>,
                       line: i32,
                       label: &str,
                       command: CommandId,
                       role: ButtonRole| {
        let id = WidgetId::new(id.0 + ListDialog::BUTTON_BASE_OFFSET + buttons.len() as u64);
        let mut button = Button::with_bounds(
            id,
            Rect::new(dialog_width.saturating_sub(13), line, 10, 2),
            label,
            command,
        )
        .with_role(role);
        if role == ButtonRole::Default {
            button = button.default();
        } else if role == ButtonRole::Cancel {
            button = button.cancel();
        }
        buttons.push(button);
    };

    if (options & ListDialogOptions::NEW) != 0 {
        push_button(
            &mut buttons,
            line,
            &captions.new,
            CommandId::NEW,
            ButtonRole::Normal,
        );
        line += gap;
    }
    if (options & ListDialogOptions::EDIT) != 0 {
        push_button(
            &mut buttons,
            line,
            &captions.edit,
            CommandId::EDIT,
            ButtonRole::Normal,
        );
        line += gap;
    }
    if (options & ListDialogOptions::DELETE) != 0 {
        push_button(
            &mut buttons,
            line,
            &captions.delete,
            CommandId::DELETE,
            ButtonRole::Normal,
        );
        line += gap;
    }
    push_button(
        &mut buttons,
        line,
        &captions.ok,
        CommandId::OK,
        ButtonRole::Default,
    );
    line += gap;
    push_button(
        &mut buttons,
        line,
        &captions.cancel,
        CommandId::CANCEL,
        ButtonRole::Cancel,
    );
    if (options & ListDialogOptions::HELP) != 0 {
        line += gap;
        push_button(
            &mut buttons,
            line,
            &captions.help,
            CommandId::HELP,
            ButtonRole::Normal,
        );
    }
    buttons
}

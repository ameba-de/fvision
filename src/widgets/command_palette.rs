use crate::core::{
    AxisSizePolicy, AxisSizeTarget, CommandId, ControlThemeContext, Event, KeyCode, KeyEvent,
    MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Surface, Theme,
};

use super::Window;
use super::buttons::{Button, draw_button_group, set_button_label};
use super::clusters::CheckBoxes;
use super::events::{EventResult, Feedback};
use super::identity::{ButtonRole, HelpContext, NO_HELP_CONTEXT, WidgetId};
use super::input::FilterInput;
use super::list::ListBox;

/// One selectable command in a command palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteEntry {
    label: String,
    full_label: Option<String>,
    hotkey_label: Option<String>,
    command: CommandId,
    keywords: Vec<String>,
}

impl CommandPaletteEntry {
    #[must_use]
    pub fn new(label: impl Into<String>, command: CommandId) -> Self {
        Self {
            label: label.into(),
            full_label: None,
            hotkey_label: None,
            command,
            keywords: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    #[must_use]
    pub fn with_full_label(mut self, label: impl Into<String>) -> Self {
        self.full_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_hotkey_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        if !label.is_empty() {
            self.hotkey_label = Some(label);
        }
        self
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn full_label(&self) -> Option<&str> {
        self.full_label.as_deref()
    }

    #[must_use]
    pub fn hotkey_label(&self) -> Option<&str> {
        self.hotkey_label.as_deref()
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.command
    }

    fn display_label(&self, full_path: bool, show_hotkey: bool) -> String {
        let label = if full_path {
            self.full_label.as_deref().unwrap_or(&self.label)
        } else {
            &self.label
        };
        if show_hotkey && let Some(hotkey) = &self.hotkey_label {
            return format!("{label}    {hotkey}");
        }
        label.to_string()
    }

    pub(super) fn merge_missing_metadata(&mut self, other: CommandPaletteEntry) {
        if self.full_label.is_none() {
            self.full_label = other.full_label;
        }
        if self.hotkey_label.is_none() {
            self.hotkey_label = other.hotkey_label;
        }
        for keyword in other.keywords {
            if !self.keywords.contains(&keyword) {
                self.keywords.push(keyword);
            }
        }
    }

    fn matches_label_query(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }

        let query = query.to_ascii_lowercase();
        self.label.to_ascii_lowercase().contains(&query)
            || self
                .full_label
                .as_ref()
                .is_some_and(|label| label.to_ascii_lowercase().contains(&query))
    }

    fn matches_keyword_query(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }

        let query = query.to_ascii_lowercase();
        self.keywords
            .iter()
            .any(|keyword| keyword.to_ascii_lowercase().contains(&query))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteCaptions {
    pub filter: String,
    pub commands: String,
    pub display_options: String,
    pub full_command_path: String,
    pub show_hotkeys: String,
    pub open: String,
    pub cancel: String,
}

impl Default for CommandPaletteCaptions {
    fn default() -> Self {
        Self {
            filter: "Filter".into(),
            commands: "Commands".into(),
            display_options: "Display options".into(),
            full_command_path: "Full command path".into(),
            show_hotkeys: "Show hotkeys".into(),
            open: "~O~pen".into(),
            cancel: "Cancel".into(),
        }
    }
}

impl CommandPaletteCaptions {
    #[must_use]
    pub fn with_filter(mut self, label: impl Into<String>) -> Self {
        self.filter = label.into();
        self
    }

    #[must_use]
    pub fn with_commands(mut self, label: impl Into<String>) -> Self {
        self.commands = label.into();
        self
    }

    #[must_use]
    pub fn with_display_options(mut self, label: impl Into<String>) -> Self {
        self.display_options = label.into();
        self
    }

    #[must_use]
    pub fn with_full_command_path(mut self, label: impl Into<String>) -> Self {
        self.full_command_path = label.into();
        self
    }

    #[must_use]
    pub fn with_show_hotkeys(mut self, label: impl Into<String>) -> Self {
        self.show_hotkeys = label.into();
        self
    }

    #[must_use]
    pub fn with_open(mut self, label: impl Into<String>) -> Self {
        self.open = label.into();
        self
    }

    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
}

/// A reusable modal command palette with live filtering.
#[derive(Debug, Clone)]
pub struct CommandPalette {
    pub(super) window: Window,
    pub(super) help_ctx: HelpContext,
    pub(super) palette_family: PaletteFamily,
    pub(super) filter: FilterInput,
    pub(super) list: ListBox,
    pub(super) display_options: CheckBoxes,
    pub(super) buttons: Vec<Button>,
    pub(super) entries: Vec<CommandPaletteEntry>,
    pub(super) visible_entries: Vec<usize>,
    pub(super) captions: CommandPaletteCaptions,
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    requested_size: Option<Size>,
}

impl CommandPalette {
    const FILTER_OFFSET: u64 = 1;
    const LIST_OFFSET: u64 = 2;
    const FULL_PATH_OFFSET: u64 = 3;
    const BUTTON_BASE_OFFSET: u64 = 10;

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        entries: impl IntoIterator<Item = CommandPaletteEntry>,
    ) -> Self {
        let bounds = Rect::new(0, 0, 60, 20);
        let mut window = Window::new(id, title, bounds);
        window.apply_frame_theme(&Theme::default().dialog);
        window.show_zoom = false;
        window.show_grow = true;
        let captions = CommandPaletteCaptions::default();

        let mut palette = Self {
            window,
            help_ctx: NO_HELP_CONTEXT,
            palette_family: PaletteFamily::Primary,
            filter: FilterInput::with_bounds(
                WidgetId::new(id.0 + Self::FILTER_OFFSET),
                Rect::new(1, 2, bounds.size.width.saturating_sub(15), 1),
                40,
            ),
            list: ListBox::with_bounds(
                WidgetId::new(id.0 + Self::LIST_OFFSET),
                Rect::new(1, 5, bounds.size.width.saturating_sub(16), 8),
                std::iter::empty::<&str>(),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            display_options: CheckBoxes::with_bounds(
                WidgetId::new(id.0 + Self::FULL_PATH_OFFSET),
                Rect::new(1, 15, bounds.size.width.saturating_sub(16), 2),
                [
                    captions.full_command_path.as_str(),
                    captions.show_hotkeys.as_str(),
                ],
            ),
            buttons: build_command_palette_buttons(id, bounds.size.width as i32, &captions),
            entries: entries.into_iter().collect(),
            visible_entries: Vec::new(),
            captions,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(60))
                .with_minimum(60)
                .with_maximum(100),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(50))
                .with_minimum(20)
                .with_maximum(35),
            requested_size: None,
        };
        palette.arrange_controls();
        palette.sync_visible_entries(None);
        palette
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
        self.filter = self.filter.with_help_ctx(help_ctx);
        self.list = self.list.with_help_ctx(help_ctx);
        self.display_options = self.display_options.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub const fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.palette_family = family;
        self
    }

    #[must_use]
    pub fn selected_command(&self) -> Option<CommandId> {
        let visible_index = self.list.selected()?;
        let entry_index = *self.visible_entries.get(visible_index)?;
        self.entries
            .get(entry_index)
            .map(CommandPaletteEntry::command)
    }

    #[must_use]
    pub fn with_command_filter<F>(mut self, mut is_enabled: F) -> Self
    where
        F: FnMut(CommandId) -> bool,
    {
        self.entries.retain(|entry| is_enabled(entry.command()));
        self.sync_visible_entries(None);
        self
    }

    #[must_use]
    pub fn with_entries(mut self, entries: impl IntoIterator<Item = CommandPaletteEntry>) -> Self {
        self.entries.extend(entries);
        self.sync_visible_entries(None);
        self
    }

    #[must_use]
    pub fn with_full_command_path(mut self, enabled: bool) -> Self {
        self.display_options.set_checked(0, enabled);
        self.sync_visible_entries(self.selected_command());
        self
    }

    #[must_use]
    pub fn with_hotkeys(mut self, enabled: bool) -> Self {
        self.display_options.set_checked(1, enabled);
        self.sync_visible_entries(self.selected_command());
        self
    }

    #[must_use]
    pub fn with_filter_text(mut self, text: impl Into<String>) -> Self {
        self.filter = self.filter.with_text(text);
        self.sync_visible_entries(None);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: CommandPaletteCaptions) -> Self {
        set_button_label(&mut self.buttons, CommandId::OK, &captions.open);
        set_button_label(&mut self.buttons, CommandId::CANCEL, &captions.cancel);
        self.display_options = CheckBoxes::with_bounds(
            self.display_options.id(),
            self.display_options.bounds(),
            [
                captions.full_command_path.as_str(),
                captions.show_hotkeys.as_str(),
            ],
        )
        .with_help_ctx(self.help_ctx)
        .with_checked_mask(self.display_options.checked_mask());
        self.captions = captions;
        self
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let context = ControlThemeContext::Dialog(self.palette_family);
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        let controls = theme.control_themes(context);
        self.filter.apply_control_theme(&controls);
        self.list.apply_theme_in_context(theme, context, &controls);
        self.display_options.apply_control_theme(&controls);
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
        let width = width_policy.resolve(desktop_bounds.size.width, 60, desktop_bounds.size.width);
        let height =
            height_policy.resolve(desktop_bounds.size.height, 20, desktop_bounds.size.height);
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
        let side_x = width.saturating_sub(11) as i32;
        let main_width = width.saturating_sub(15).max(20);
        let list_height = height.saturating_sub(10).max(8);
        self.filter.input_line.bounds = Rect::new(1, 2, main_width, 1);
        self.list.bounds = Rect::new(1, 5, main_width, list_height);
        self.display_options.cluster.bounds =
            Rect::new(1, 7 + i32::from(list_height), main_width, 2);
        for (index, button) in self.buttons.iter_mut().enumerate() {
            button.bounds = Rect::new(side_x, 2 + index as i32 * 3, 10, 2);
        }
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.filter.id()
            || id == self.list.id()
            || id == self.display_options.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.filter.id())
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.filter.id());
        if self.list.is_focusable() {
            ids.push(self.list.id());
        }
        if self.display_options.is_focusable() {
            ids.push(self.display_options.id());
        }
        ids.extend(self.buttons.iter().map(Button::id));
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

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.matches_mnemonic(key))
            .map(Button::id)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        self.contains_id(target).then_some(self.help_ctx)
    }

    pub(super) fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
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

        let label_style = self.window.active_content_style.resolve();
        surface.write_text(
            content_origin.offset(1, 1),
            &self.captions.filter,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(1, 4),
            &self.captions.commands,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(1, self.display_options.bounds().top() - 1),
            &self.captions.display_options,
            label_style,
            surface_origin,
            content_clip,
        );

        self.filter.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.list.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.display_options.draw(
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
        self.filter
            .text_cursor_position(content_origin, content_clip, focused)
    }

    fn route_event_to_target(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if target == self.filter.id() {
            self.filter.route_event_to(target, event)
        } else if target == self.list.id() {
            self.list.route_event_to(target, event)
        } else if target == self.display_options.id() {
            let before = self.display_options.checked_mask();
            let result = self.display_options.route_event_to(target, event);
            if self.display_options.checked_mask() != before {
                EventResult::command(self.filter.change_command()).with_focus(target)
            } else {
                result
            }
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
                self.sync_selection_side_effects(target, &result);
                let result = self.absorb_internal_command(result);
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
            }) => {
                let result = self.route_event_to_target(target, event);
                self.sync_selection_side_effects(target, &result);
                let result = self.absorb_internal_command(result);
                if result.is_handled() {
                    return result;
                }
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel)
                    && let Some(command) = self.command_for(cancel_button)
                {
                    return EventResult::command(command);
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some() {
                    let result = self.route_event_to_target(target, event);
                    if let Some(command) = result.command_id() {
                        return self.handle_button_command(command);
                    }
                    return result;
                }
                let result = self.route_event_to_target(target, event);
                self.sync_selection_side_effects(target, &result);
                let result = self.absorb_internal_command(result);
                if result.is_handled() {
                    return result;
                }
                if self.selected_command().is_some() {
                    return EventResult::command(CommandId::OK);
                }
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default)
                    && let Some(command) = self.command_for(default_button)
                {
                    return self.handle_button_command(command);
                }
            }
            _ => {}
        }

        let result = self.route_event_to_target(target, event);
        self.sync_selection_side_effects(target, &result);
        let result = self.absorb_internal_command(result);
        if let Some(command) = result.command_id() {
            return self.handle_button_command(command);
        }
        result
    }

    fn sync_selection_side_effects(&mut self, target: WidgetId, result: &EventResult) {
        if (target == self.filter.id() || target == self.display_options.id())
            && result.command_id() == Some(self.filter.change_command())
        {
            self.sync_visible_entries(self.selected_command());
        }
    }

    fn absorb_internal_command(&self, result: EventResult) -> EventResult {
        if result.command_id() != Some(self.filter.change_command()) {
            return result;
        }

        let mut handled =
            EventResult::handled().with_focus(result.focus().unwrap_or(self.filter.id()));
        if let Some(feedback) = result.feedback().cloned() {
            handled = handled.with_feedback(feedback);
        }
        handled
    }

    fn handle_button_command(&mut self, command: CommandId) -> EventResult {
        match command {
            CommandId::OK if self.selected_command().is_some() => {
                EventResult::command(CommandId::OK)
            }
            CommandId::CANCEL => EventResult::command(CommandId::CANCEL),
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
        self.buttons
            .iter()
            .find(|button| button.command() == command)
            .map(|_| command != CommandId::OK || self.selected_command().is_some())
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
                MouseEvent::Up { button: MouseButton::Left, position }
                    if self.window.close_pressed
                        && self.window.close_button_bounds(absolute_bounds)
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

        let result = if target == self.filter.id() {
            self.filter
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.list.id() {
            self.list
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.display_options.id() {
            let before = self.display_options.checked_mask();
            let result = self.display_options.route_mouse_event_to(
                target,
                mouse,
                content_origin,
                content_clip,
            );
            if self.display_options.checked_mask() != before {
                EventResult::command(self.filter.change_command()).with_focus(target)
            } else {
                result
            }
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            EventResult::ignored()
        };
        self.sync_selection_side_effects(target, &result);
        let result = self.absorb_internal_command(result);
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
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;

        if self
            .filter
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.filter.id());
        }
        if self
            .list
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.list.id());
        }
        if self
            .display_options
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.display_options.id());
        }
        if let Some(button_id) = self.buttons.iter().find_map(|button| {
            button
                .hit_test(point, content_origin, content_clip)
                .map(|_| button.id())
        }) {
            return Some(button_id);
        }
        Some(self.id())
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
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;

        if self
            .filter
            .focus_target_at(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.filter.id());
        }
        if self
            .list
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.list.id());
        }
        if self
            .display_options
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.display_options.id());
        }
        if let Some(button_id) = self.buttons.iter().find_map(|button| {
            button
                .hit_test(point, content_origin, content_clip)
                .map(|_| button.id())
        }) {
            return Some(button_id);
        }
        Some(self.id())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.id() {
            return false;
        }
        if target == self.filter.id() {
            return false;
        }
        if target == self.list.id() {
            return self.list.cancel_pointer_interaction(target);
        }
        if target == self.display_options.id() {
            return self.display_options.cancel_pointer_interaction(target);
        }
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            return button.cancel_pointer_interaction(target);
        }
        false
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        if previous == Some(self.filter.id()) {
            self.filter.set_focus_state(false);
        }
        if current == Some(self.filter.id()) {
            self.filter.set_focus_state(true);
        }
    }

    fn sync_visible_entries(&mut self, preferred_command: Option<CommandId>) {
        let query = self.filter.text();
        let show_full_path = self.display_options.is_checked(0);
        let show_hotkeys = self.display_options.is_checked(1);
        let label_matches: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| entry.matches_label_query(query).then_some(index))
            .collect();
        self.visible_entries = if !label_matches.is_empty() || query.is_empty() {
            label_matches
        } else {
            self.entries
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| entry.matches_keyword_query(query).then_some(index))
                .collect()
        };
        self.list.items = self
            .visible_entries
            .iter()
            .filter_map(|index| {
                self.entries
                    .get(*index)
                    .map(|entry| entry.display_label(show_full_path, show_hotkeys))
            })
            .collect();
        self.list.focused_item = preferred_command
            .and_then(|command| {
                self.visible_entries.iter().position(|index| {
                    self.entries
                        .get(*index)
                        .is_some_and(|entry| entry.command == command)
                })
            })
            .unwrap_or(0);
        self.list.top_item = 0;
        self.list.horizontal_offset = 0;
        self.list.clamp_state();
    }
}

fn build_command_palette_buttons(
    id: WidgetId,
    dialog_width: i32,
    captions: &CommandPaletteCaptions,
) -> Vec<Button> {
    vec![
        Button::with_bounds(
            WidgetId::new(id.0 + CommandPalette::BUTTON_BASE_OFFSET),
            Rect::new(dialog_width - 13, 2, 10, 2),
            captions.open.as_str(),
            CommandId::OK,
        )
        .default(),
        Button::with_bounds(
            WidgetId::new(id.0 + CommandPalette::BUTTON_BASE_OFFSET + 1),
            Rect::new(dialog_width - 13, 5, 10, 2),
            captions.cancel.as_str(),
            CommandId::CANCEL,
        )
        .cancel(),
    ]
}

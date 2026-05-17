use crate::core::{
    CM_CANCEL, CM_NO, CM_OK, CM_YES, Cell, CommandId, ControlThemeContext, ControlThemeSet, Event,
    KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Style,
    Surface, Theme,
};
use std::time::{Duration, SystemTime};

use super::message_dialogs::{centered_button_row_start, message_box_buttons};
use super::visuals::FrameVisualState;
use super::{
    Button, ButtonRole, EventResult, Feedback, FeedbackUpdate, HC_NO_CONTEXT, HelpContext,
    MessageBoxCaptions, MessageBoxOptions, StaticText, Themed, WidgetId, WidgetNode, Window,
};

/// A modal-oriented framed container with dialog semantics.
///
/// Free Vision dialogs inherit a lot of rendering machinery from windows, but
/// they change the meaning of `Enter`, `Esc`, and the available frame
/// controls. Keeping `Dialog` distinct in Rust preserves that behavioral seam
/// instead of burying it inside a generic window type.
#[derive(Debug, Clone)]
pub struct Dialog {
    pub(super) window: Window,
    pub(super) palette_family: PaletteFamily,
}

impl Dialog {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        let mut window = Window::new(id, title, bounds);
        window.apply_frame_theme(&Theme::default().dialog_frame_theme(PaletteFamily::Primary));
        window.show_zoom = false;
        window.show_grow = false;

        Self {
            window,
            palette_family: PaletteFamily::Primary,
        }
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
    pub const fn id(&self) -> WidgetId {
        self.window.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.window.help_ctx()
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.window.push_child(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.window = self.window.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_custom_frame_theme(mut self, theme: crate::core::FrameTheme) -> Self {
        self.window = self.window.with_custom_frame_theme(theme);
        self
    }

    #[must_use]
    pub const fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.palette_family = family;
        self
    }

    pub(super) fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.window.desktop_bounds = desktop_bounds;
        let width = self.window.bounds.size.width as i32;
        let height = self.window.bounds.size.height as i32;
        let centered_x = desktop_bounds.left() + ((desktop_bounds.size.width as i32 - width) / 2);
        let centered_y = desktop_bounds.top() + ((desktop_bounds.size.height as i32 - height) / 2);

        self.window.bounds.origin = self.window.clamp_origin(Rect::new(
            centered_x,
            centered_y,
            self.window.bounds.size.width,
            self.window.bounds.size.height,
        ));
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        self.window.collect_focusable_ids(ids);
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        for child in &mut self.window.children {
            child.apply_theme_in_context(theme, ControlThemeContext::Dialog(self.palette_family));
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                return drag_result;
            }

            if *key
                == (KeyEvent {
                    code: KeyCode::Function(5),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                })
            {
                self.window.begin_keyboard_drag();
                return EventResult::handled();
            }

            if key.modifiers.alt {
                let result = self.window.route_event_to(target, event);
                if result.is_handled() {
                    return self.finalize_dialog_result(target, result);
                }
                if let Some(button_id) = self.button_hotkey_target(*key) {
                    if let Some(command) = self.command_for(button_id) {
                        return self.finalize_dialog_result(
                            button_id,
                            EventResult::command(command).with_record_history(),
                        );
                    }
                }
                return self.finalize_dialog_result(target, result);
            }
        }

        match event {
            // In Free Vision, Enter in a dialog activates the dialog's
            // default action only when focus is not already on a button.
            // Focused buttons still own Enter themselves.
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some() {
                    let result = self.window.route_event_to(target, event);
                    return self.finalize_dialog_result(target, result);
                }
                let result = self.window.route_event_to(target, event);
                if result.is_handled() {
                    return self.finalize_dialog_result(target, result);
                }
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default) {
                    let result = self.window.route_event_to(default_button, event);
                    return self.finalize_dialog_result(default_button, result);
                }
                return self.finalize_dialog_result(target, result);
            }
            // Escape is dialog cancellation. Returning the cancel command lets
            // the application loop stop modally without hard-wiring the dialog
            // into the runner.
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => {
                let result = self.window.route_event_to(target, event);
                if result.is_handled() {
                    return self.finalize_dialog_result(target, result);
                }
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel) {
                    if let Some(command) = self.command_for(cancel_button) {
                        return EventResult::command(command);
                    }
                }
                return self.finalize_dialog_result(target, result);
            }
            _ => {}
        }

        let result = self.window.route_event_to(target, event);
        self.finalize_dialog_result(target, result)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        let result = self.window.route_command_to(target, command, clipboard);
        self.finalize_dialog_result(target, result)
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if !self.window.contains_id(target) && self.id() != target {
            return None;
        }

        self.window
            .command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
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
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            if close_activated {
                return EventResult::command(CM_CANCEL);
            }
            return result;
        }

        let result = self
            .window
            .route_mouse_event_to(target, mouse, parent_origin, clip);
        self.finalize_dialog_result(target, result)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.window.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.window.focus_target_at(point, parent_origin, clip)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.window.first_focusable()
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.window.cancel_pointer_interaction(target)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.window
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.window
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.window.find_button_by_role(role)
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.window.command_for(target)
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.window.role_for(target)
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.window.first_invalid()
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.window.feedback_for(target)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        self.window.help_ctx_for(target)
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.window.label_hotkey_target(key)
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.window.button_hotkey_target(key)
    }

    fn finalize_dialog_result(&mut self, source: WidgetId, result: EventResult) -> EventResult {
        let Some(command) = result.command_id() else {
            return result;
        };
        let record_history = result.should_record_history();

        if self.role_for(source) == Some(ButtonRole::Cancel) {
            let result = EventResult::command(command);
            return if record_history {
                result.with_record_history()
            } else {
                result
            };
        }

        // Dialog acceptance should be vetoable by validating child controls.
        // Returning a focus target instead of a command keeps the modal loop
        // alive and steers the user back to the field that needs attention.
        if let Some(invalid) = self.first_invalid() {
            let feedback = self
                .feedback_for(invalid)
                .unwrap_or_else(|| Feedback::error("Input is not valid.").with_source(invalid));
            return EventResult::handled()
                .with_focus(invalid)
                .with_feedback(FeedbackUpdate::Set(feedback));
        }

        let result = EventResult::command(command);
        if record_history {
            result.with_record_history()
        } else {
            result
        }
    }
}

fn whole_epoch_secs(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn countdown_deadline_from_secs(secs: u16) -> SystemTime {
    let deadline_secs = whole_epoch_secs(SystemTime::now()).saturating_add(u64::from(secs));
    SystemTime::UNIX_EPOCH + Duration::from_secs(deadline_secs)
}

fn remaining_secs_until(deadline: SystemTime) -> u16 {
    whole_epoch_secs(deadline)
        .saturating_sub(whole_epoch_secs(SystemTime::now()))
        .min(u64::from(u16::MAX)) as u16
}

/// FV-style countdown text used inside timed dialogs.
#[derive(Debug, Clone)]
pub struct TimedDialogText {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    pub(super) deadline: SystemTime,
    style: Themed<Style>,
}

impl TimedDialogText {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, secs: u16) -> Self {
        Self::with_deadline(id, bounds, countdown_deadline_from_secs(secs))
    }

    #[must_use]
    pub fn with_deadline(id: WidgetId, bounds: Rect, deadline: SystemTime) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            deadline,
            style: Themed::new(theme.desktop_controls.static_text_style),
        }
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
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn deadline(&self) -> SystemTime {
        self.deadline
    }

    #[must_use]
    pub fn remaining_secs(&self) -> u16 {
        remaining_secs_until(self.deadline)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.static_text_style);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let width = absolute_bounds.size.width as usize;
        let style = self.style.resolve();
        let text = self.remaining_secs().to_string();
        let text_width = text.chars().count();
        let x = if text_width < width {
            absolute_bounds.left() + ((width - text_width) / 2) as i32
        } else {
            absolute_bounds.left()
        };

        surface.write_text(
            Point::new(x, absolute_bounds.top()),
            &text,
            style,
            surface_origin,
            clipped_bounds,
        );
    }

    pub(super) fn has_live_timer(&self) -> bool {
        self.remaining_secs() > 0
    }
}

/// FV-style dialog wrapper with a countdown that auto-cancels on timeout.
#[derive(Debug, Clone)]
pub struct TimedDialog {
    pub(super) dialog: Dialog,
    deadline: SystemTime,
}

impl TimedDialog {
    fn timed_close_bounds(&self, absolute_bounds: Rect) -> Option<Rect> {
        let base_bounds = self.dialog.window.close_button_bounds(absolute_bounds)?;
        let digit_width = self.remaining_secs().to_string().chars().count() as u16;
        let width = digit_width.saturating_add(2).max(base_bounds.size.width);
        Some(Rect::new(
            base_bounds.left(),
            base_bounds.top(),
            width,
            base_bounds.size.height,
        ))
    }

    fn normalize_timed_close_mouse(&self, mouse: MouseEvent, absolute_bounds: Rect) -> MouseEvent {
        let Some(timed_bounds) = self.timed_close_bounds(absolute_bounds) else {
            return mouse;
        };
        let Some(base_bounds) = self.dialog.window.close_button_bounds(absolute_bounds) else {
            return mouse;
        };
        if timed_bounds.size.width <= base_bounds.size.width {
            return mouse;
        }

        let remap_position = |position: Point| {
            if timed_bounds.contains(position) && !base_bounds.contains(position) {
                Point::new(base_bounds.left() + 1, base_bounds.top())
            } else {
                position
            }
        };

        match mouse {
            MouseEvent::Down { button, position } => MouseEvent::Down {
                button,
                position: remap_position(position),
            },
            MouseEvent::Move { position } => MouseEvent::Move {
                position: remap_position(position),
            },
            MouseEvent::Drag {
                button,
                position,
                modifiers,
            } => MouseEvent::Drag {
                button,
                position: remap_position(position),
                modifiers,
            },
            MouseEvent::Up { button, position } => MouseEvent::Up {
                button,
                position: remap_position(position),
            },
            MouseEvent::ScrollUp { position } => MouseEvent::ScrollUp {
                position: remap_position(position),
            },
            MouseEvent::ScrollDown { position } => MouseEvent::ScrollDown {
                position: remap_position(position),
            },
        }
    }

    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect, secs: u16) -> Self {
        Self::with_deadline(id, title, bounds, countdown_deadline_from_secs(secs))
    }

    #[must_use]
    pub fn with_deadline(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        deadline: SystemTime,
    ) -> Self {
        Self {
            dialog: Dialog::new(id, title, bounds),
            deadline,
        }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.with_title(title);
        self
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.dialog.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.dialog.help_ctx()
    }

    #[must_use]
    pub const fn deadline(&self) -> SystemTime {
        self.deadline
    }

    #[must_use]
    pub fn remaining_secs(&self) -> u16 {
        remaining_secs_until(self.deadline)
    }

    #[must_use]
    pub fn is_expired(&self) -> bool {
        self.remaining_secs() == 0
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.dialog.push_child(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.dialog = self.dialog.with_palette_family(family);
        self
    }

    pub(super) fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.dialog.recenter_within(desktop_bounds);
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        self.dialog.collect_focusable_ids(ids);
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.dialog.apply_theme(theme);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.dialog.route_event_to(target, event)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        self.dialog.route_command_to(target, command, clipboard)
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        self.dialog
            .command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if target == self.id() {
            let absolute_bounds = self
                .dialog
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let mouse = self.normalize_timed_close_mouse(mouse, absolute_bounds);
            return self
                .dialog
                .route_mouse_event_to(target, mouse, parent_origin, clip);
        }

        self.dialog
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.dialog.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.dialog.focus_target_at(point, parent_origin, clip)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.dialog.first_focusable()
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.dialog.cancel_pointer_interaction(target)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.dialog
            .draw(surface, parent_origin, clip, surface_origin, focused);

        let remaining = self.remaining_secs();
        if remaining == 0 {
            return;
        }

        let absolute_bounds = self
            .dialog
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(close_bounds) = self.timed_close_bounds(absolute_bounds) else {
            return;
        };
        let Some(close_clip) = close_bounds.intersect(clip) else {
            return;
        };

        let frame_state = self.dialog.window.frame_visual_state(focused);
        let frame_style = match frame_state {
            FrameVisualState::Inactive => self.dialog.window.inactive_frame_style.resolve(),
            FrameVisualState::Active => self.dialog.window.active_frame_style.resolve(),
            FrameVisualState::Dragging => self.dialog.window.dragging_frame_style.resolve(),
        };
        let icon_style = self.dialog.window.timed_icon_style.resolve();

        let digits = remaining.to_string();
        let digit_width = digits.chars().count() as i32;
        let left = close_bounds.left();
        let right = left + digit_width + 1;

        for x in (left + 1)..right {
            let _ = surface.write_cell(
                Point::new(x, close_bounds.top()),
                Cell::new(" ", icon_style),
                surface_origin,
                close_clip,
            );
        }

        let _ = surface.write_cell(
            Point::new(left, close_bounds.top()),
            Cell::new("[", frame_style),
            surface_origin,
            close_clip,
        );
        let _ = surface.write_cell(
            Point::new(right, close_bounds.top()),
            Cell::new("]", frame_style),
            surface_origin,
            close_clip,
        );
        surface.write_text(
            Point::new(left + 1, close_bounds.top()),
            &digits,
            icon_style,
            surface_origin,
            close_clip,
        );
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.dialog
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.dialog.find_button_by_role(role)
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.dialog.command_for(target)
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.dialog.role_for(target)
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.dialog.first_invalid()
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.dialog.feedback_for(target)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        self.dialog.help_ctx_for(target)
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.dialog.label_hotkey_target(key)
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.dialog.button_hotkey_target(key)
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        self.dialog.window.contains_id(id) || self.id() == id
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        for child in &mut self.dialog.window.children {
            child.apply_focus_change(previous, current);
        }
    }

    pub(super) fn has_live_timer(&self) -> bool {
        !self.is_expired()
    }

    pub(super) fn periodic_command(&self) -> Option<CommandId> {
        self.is_expired().then_some(CM_CANCEL)
    }
}

/// Builder-style timed message box helper backed by `TimedDialog`.
#[derive(Debug, Clone)]
pub struct TimedMessageBox {
    pub(super) dialog: TimedDialog,
    pub(super) options: MessageBoxOptions,
}

impl TimedMessageBox {
    const MESSAGE_OFFSET: u64 = 1;
    const TIMED_TEXT_OFFSET: u64 = 2;
    const BUTTON_BASE_OFFSET: u64 = 10;

    #[must_use]
    pub fn new(
        id: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
        secs: u16,
    ) -> Self {
        Self::with_bounds(id, Rect::new(0, 0, 40, 9), message, options, secs)
    }

    #[must_use]
    pub fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        message: impl Into<String>,
        options: MessageBoxOptions,
        secs: u16,
    ) -> Self {
        Self::with_widget_ids(
            id,
            bounds,
            id.child(Self::MESSAGE_OFFSET),
            id.child(Self::TIMED_TEXT_OFFSET),
            id.child(Self::BUTTON_BASE_OFFSET),
            message,
            options,
            secs,
        )
    }

    #[must_use]
    pub fn new_with_widget_ids(
        id: WidgetId,
        message_id: WidgetId,
        timed_text_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
        secs: u16,
    ) -> Self {
        Self::with_widget_ids(
            id,
            Rect::new(0, 0, 40, 9),
            message_id,
            timed_text_id,
            button_id_base,
            message,
            options,
            secs,
        )
    }

    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn with_widget_ids(
        id: WidgetId,
        bounds: Rect,
        message_id: WidgetId,
        timed_text_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
        secs: u16,
    ) -> Self {
        let captions = MessageBoxCaptions::default();
        let mut dialog = TimedDialog::new(id, captions.title_for(options), bounds, secs);
        let _ = timed_text_id;
        dialog.push_child(
            StaticText::new(
                message_id,
                Rect::new(
                    3,
                    2,
                    bounds.size.width.saturating_sub(5),
                    bounds.size.height.saturating_sub(5),
                ),
                message,
            )
            .into(),
        );

        let buttons = message_box_buttons(options, &captions);
        let button_y = bounds.size.height as i32 - 4;
        let button_labels = buttons
            .iter()
            .map(|(label, _, _)| label.as_str())
            .collect::<Vec<_>>();
        let mut button_x = centered_button_row_start(bounds.size.width, &button_labels);
        for (index, (label, command, role)) in buttons.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button = Button::new(id, Rect::new(button_x, button_y, 10, 2), label, command)
                .with_role(role);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            dialog.push_child(button.into());
            button_x += 12;
        }

        Self { dialog, options }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: MessageBoxCaptions) -> Self {
        self.dialog = self.dialog.with_title(captions.title_for(self.options));
        for child in &mut self.dialog.dialog.window.children {
            if let WidgetNode::Button(button) = child {
                match button.command() {
                    CM_YES => button.label = captions.yes.clone(),
                    CM_NO => button.label = captions.no.clone(),
                    CM_OK => button.label = captions.ok.clone(),
                    CM_CANCEL => button.label = captions.cancel.clone(),
                    _ => {}
                }
            }
        }
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.dialog = self.dialog.with_palette_family(family);
        self
    }
}

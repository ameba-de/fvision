use crate::core::{
    AxisSizePolicy, AxisSizeTarget, CM_CANCEL, CM_CLOSE, CM_NO, CM_OK, CM_YES, Cell, CommandId,
    ControlThemeContext, ControlThemeSet, Event, KeyCode, KeyEvent, LayoutInsets, Modifiers,
    MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Style, Surface, Theme,
};
use std::time::{Duration, SystemTime};

use super::message_dialogs::message_box_buttons;
use super::visuals::FrameVisualState;
use super::{
    BorderBox, Button, ButtonRole, EventResult, Feedback, FeedbackUpdate, HC_NO_CONTEXT,
    HelpContext, MessageBoxCaptions, MessageBoxOptions, StaticText, Themed, WidgetId, WidgetNode,
    Window,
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
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    viewport_margin: LayoutInsets,
    requested_size: Option<Size>,
}

impl Dialog {
    #[must_use]
    pub(crate) fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        let mut window = Window::new(id, title, bounds);
        window.apply_frame_theme(&Theme::default().dialog_frame_theme(PaletteFamily::Primary));
        window.show_zoom = false;
        window.show_grow = false;

        Self {
            window,
            palette_family: PaletteFamily::Primary,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Cells(bounds.size.width))
                .with_minimum(bounds.size.width)
                .with_maximum(bounds.size.width),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Cells(bounds.size.height))
                .with_minimum(bounds.size.height)
                .with_maximum(bounds.size.height),
            viewport_margin: LayoutInsets::ZERO,
            requested_size: None,
        }
    }

    /// Creates a content-sized dialog backed by retained layout.
    #[must_use]
    pub fn responsive(id: WidgetId, title: impl Into<String>) -> Self {
        let mut dialog = Self::new(id, title, Rect::new(0, 0, 1, 1));
        dialog.width_policy = AxisSizePolicy::default();
        dialog.height_policy = AxisSizePolicy::default();
        dialog.sync_resize_affordance();
        dialog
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

    #[must_use]
    pub const fn with_width_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.width_policy = policy;
        self.sync_resize_affordance();
        self
    }

    #[must_use]
    pub const fn with_height_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.height_policy = policy;
        self.sync_resize_affordance();
        self
    }

    #[must_use]
    pub const fn with_viewport_margin(mut self, margin: LayoutInsets) -> Self {
        self.viewport_margin = margin;
        self
    }

    /// Enables or disables user-driven resizing while retaining responsive
    /// sizing for terminal changes.
    #[must_use]
    pub const fn with_resizable(mut self, resizable: bool) -> Self {
        self.window.show_grow = resizable;
        self
    }

    #[must_use]
    pub const fn width_policy(&self) -> AxisSizePolicy {
        self.width_policy
    }

    #[must_use]
    pub const fn height_policy(&self) -> AxisSizePolicy {
        self.height_policy
    }

    #[must_use]
    pub const fn viewport_margin(&self) -> LayoutInsets {
        self.viewport_margin
    }

    #[must_use]
    pub(super) const fn is_responsive(&self) -> bool {
        !matches!(self.width_policy.maximum, Some(max) if max == self.width_policy.minimum)
            || !matches!(self.height_policy.maximum, Some(max) if max == self.height_policy.minimum)
            || self.viewport_margin.horizontal() != 0
            || self.viewport_margin.vertical() != 0
    }

    #[must_use]
    pub const fn requested_size(&self) -> Option<Size> {
        self.requested_size
    }

    pub fn reset_requested_size(&mut self) {
        self.requested_size = None;
        self.recenter_within(self.window.desktop_bounds);
    }

    /// Resolves authored sizing policies and arranges retained content inside
    /// the supplied usable desktop rectangle.
    pub fn resolve_within(&mut self, desktop_bounds: Rect) {
        self.recenter_within(desktop_bounds);
    }

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        self.window.push_child(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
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
        let physical_width = desktop_bounds
            .size
            .width
            .saturating_sub(self.viewport_margin.horizontal());
        let physical_height = desktop_bounds
            .size
            .height
            .saturating_sub(self.viewport_margin.vertical());
        let content = self
            .window
            .layout_content_constraints(Size::new(physical_width, physical_height))
            .map_or(self.window.content_size(), |constraints| {
                constraints.preferred_size()
            });
        let authored_width = self.width_policy;
        let authored_height = self.height_policy;
        let width_policy = self
            .requested_size
            .map_or(authored_width, |size| AxisSizePolicy {
                target: AxisSizeTarget::Cells(size.width),
                ..authored_width
            });
        let height_policy = self
            .requested_size
            .map_or(authored_height, |size| AxisSizePolicy {
                target: AxisSizeTarget::Cells(size.height),
                ..authored_height
            });
        let width = width_policy.resolve(
            desktop_bounds.size.width,
            content.width.saturating_add(2),
            physical_width,
        );
        let height = height_policy.resolve(
            desktop_bounds.size.height,
            content.height.saturating_add(2),
            physical_height,
        );
        let area_left = desktop_bounds.left() + i32::from(self.viewport_margin.left);
        let area_top = desktop_bounds.top() + i32::from(self.viewport_margin.top);
        let centered_x = area_left + i32::from(physical_width.saturating_sub(width) / 2);
        let centered_y = area_top + i32::from(physical_height.saturating_sub(height) / 2);

        self.window
            .locate(Rect::new(centered_x, centered_y, width, height));
    }

    const fn sync_resize_affordance(&mut self) {
        let width_fixed =
            matches!(self.width_policy.maximum, Some(max) if max == self.width_policy.minimum);
        let height_fixed =
            matches!(self.height_policy.maximum, Some(max) if max == self.height_policy.minimum);
        self.window.show_grow = !(width_fixed && height_fixed);
    }

    fn record_manual_resize(&mut self, previous: Size) {
        let current = self.window.bounds.size;
        if current == previous {
            return;
        }
        self.requested_size = Some(current);
        let desktop = self.window.desktop_bounds;
        let physical_width = desktop
            .size
            .width
            .saturating_sub(self.viewport_margin.horizontal());
        let physical_height = desktop
            .size
            .height
            .saturating_sub(self.viewport_margin.vertical());
        self.window.bounds.size = Size::new(
            AxisSizePolicy {
                target: AxisSizeTarget::Cells(current.width),
                ..self.width_policy
            }
            .resolve(desktop.size.width, current.width, physical_width),
            AxisSizePolicy {
                target: AxisSizeTarget::Cells(current.height),
                ..self.height_policy
            }
            .resolve(desktop.size.height, current.height, physical_height),
        );
        self.window.sync_standard_scrollbar_bindings();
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
            let previous_size = self.window.bounds.size;
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                self.record_manual_resize(previous_size);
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
                if let Some(button_id) = self.button_hotkey_target(*key)
                    && let Some(command) = self.command_for(button_id)
                {
                    return self.finalize_dialog_result(
                        button_id,
                        EventResult::command(command).with_record_history(),
                    );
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
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel)
                    && let Some(command) = self.command_for(cancel_button)
                {
                    return EventResult::command(command);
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
            let previous_size = self.window.bounds.size;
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
            self.record_manual_resize(previous_size);
            if close_activated {
                return EventResult::command(CM_CLOSE);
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
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    pub(super) deadline: SystemTime,
    style: Themed<Style>,
}

impl TimedDialogText {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, secs: u16) -> Self {
        Self::with_deadline_and_bounds(id, bounds, countdown_deadline_from_secs(secs))
    }
    #[must_use]
    pub fn new(id: WidgetId, secs: u16) -> Self {
        Self::with_bounds(id, Rect::default(), secs)
    }

    #[must_use]
    pub(crate) fn with_deadline_and_bounds(
        id: WidgetId,
        bounds: Rect,
        deadline: SystemTime,
    ) -> Self {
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
    pub fn with_deadline(id: WidgetId, deadline: SystemTime) -> Self {
        Self::with_deadline_and_bounds(id, Rect::default(), deadline)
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
    pub fn new(id: WidgetId, title: impl Into<String>, secs: u16) -> Self {
        Self::with_deadline(id, title, countdown_deadline_from_secs(secs))
    }

    #[must_use]
    pub fn with_deadline(id: WidgetId, title: impl Into<String>, deadline: SystemTime) -> Self {
        let content = BorderBox::column(id.child(1_000))
            .with_padding(LayoutInsets::symmetric(1, 2))
            .with_spacing(1);
        let mut dialog = Dialog::responsive(id, title)
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Content)
                    .with_minimum(28)
                    .with_maximum(100),
            )
            .with_height_policy(
                AxisSizePolicy::new(AxisSizeTarget::Content)
                    .with_minimum(7)
                    .with_maximum(40),
            )
            .with_viewport_margin(LayoutInsets::all(1))
            .with_child(content);
        dialog.resolve_within(Rect::new(0, 0, 80, 24));
        Self { dialog, deadline }
    }

    #[must_use]
    pub fn with_width_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.dialog = self.dialog.with_width_policy(policy);
        self
    }

    #[must_use]
    pub fn with_height_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.dialog = self.dialog.with_height_policy(policy);
        self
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

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        if let Some(WidgetNode::BorderBox(content)) = self.dialog.window.children.first_mut() {
            content.push_child(child);
            self.dialog
                .resolve_within(self.dialog.window.desktop_bounds);
        }
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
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
    button_ids: Vec<(WidgetId, CommandId)>,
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
        Self::with_widget_ids(
            id,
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
        message_id: WidgetId,
        timed_text_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: MessageBoxOptions,
        secs: u16,
    ) -> Self {
        let captions = MessageBoxCaptions::default();
        let mut dialog = TimedDialog::new(id, captions.title_for(options), secs)
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Cells(40))
                    .with_minimum(28)
                    .with_maximum(60),
            )
            .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(9));
        let _ = timed_text_id;
        dialog.push_child(StaticText::with_bounds(
            message_id,
            Rect::default(),
            message,
        ));

        let buttons = message_box_buttons(options, &captions);
        let mut row = BorderBox::row(id.child(2_000)).with_spacing(2);
        row.push_weighted_spacer(id.child(2_001), 0, 1);
        let mut button_ids = Vec::with_capacity(buttons.len());
        for (index, (label, command, role)) in buttons.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button =
                Button::with_bounds(id, Rect::new(0, 0, 10, 2), label, command).with_role(role);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            row.push_child(button);
            button_ids.push((id, command));
        }
        row.push_weighted_spacer(id.child(2_002), 0, 1);
        dialog.push_child(row);

        Self {
            dialog,
            options,
            button_ids,
        }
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
        for (id, command) in &self.button_ids {
            let label = match *command {
                CM_YES => &captions.yes,
                CM_NO => &captions.no,
                CM_OK => &captions.ok,
                CM_CANCEL => &captions.cancel,
                _ => continue,
            };
            for child in &mut self.dialog.dialog.window.children {
                child.set_button_label(*id, label);
                child.refresh_retained_layout();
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

#[cfg(test)]
mod responsive_tests {
    use super::*;
    use crate::core::{AxisSizePolicy, AxisSizeTarget, LayoutInsets};
    use crate::widgets::{BorderBox, StaticText};

    fn responsive_dialog() -> Dialog {
        let mut content = BorderBox::column(WidgetId::new(2));
        content.push_child(StaticText::with_bounds(
            WidgetId::new(3),
            Rect::default(),
            "responsive",
        ));
        Dialog::responsive(WidgetId::new(1), "Responsive")
            .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Percent(50)))
            .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(10)))
            .with_viewport_margin(LayoutInsets::symmetric(2, 4))
            .with_child(content)
    }

    #[test]
    fn percentage_dialog_resolves_against_usable_desktop() {
        let mut dialog = responsive_dialog();
        dialog.recenter_within(Rect::new(0, 0, 200, 50));
        assert_eq!(dialog.bounds().size, Size::new(100, 10));
        assert_eq!(dialog.bounds().origin, Point::new(50, 20));
        assert!(dialog.window.show_grow);
    }

    #[test]
    fn viewport_envelope_wins_on_tiny_terminal() {
        let mut dialog = responsive_dialog();
        dialog.recenter_within(Rect::new(0, 0, 10, 6));
        assert_eq!(dialog.bounds(), Rect::new(4, 2, 2, 2));
    }

    #[test]
    fn requested_size_is_restored_after_temporary_clamp() {
        let mut dialog = responsive_dialog();
        dialog.requested_size = Some(Size::new(90, 30));
        dialog.recenter_within(Rect::new(0, 0, 70, 20));
        assert_eq!(dialog.bounds().size, Size::new(62, 16));
        assert_eq!(dialog.requested_size(), Some(Size::new(90, 30)));

        dialog.recenter_within(Rect::new(0, 0, 200, 60));
        assert_eq!(dialog.bounds().size, Size::new(90, 30));
    }

    #[test]
    fn legacy_exact_dialog_has_no_resize_affordance() {
        let dialog = Dialog::new(WidgetId::new(9), "Fixed", Rect::new(0, 0, 40, 10));
        assert!(!dialog.window.show_grow);
    }
}

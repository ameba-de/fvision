use crate::core::{
    ButtonChrome, Cell, CommandId, ControlThemeSet, Event, KeyCode, KeyEvent, MouseButton,
    MouseEvent, Point, Rect, Style, Surface, TextEmphasis, Theme,
};

use super::{
    ButtonRole, EventResult, HelpContext, NO_HELP_CONTEXT, Themed, WidgetId, draw_menu_text,
    marked_text_width, text_mnemonic,
};

/// A command-emitting button widget.
///
/// Buttons are modeled in terms of commands because that mirrors FVision's
/// architecture and keeps widgets decoupled from application-specific logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    id: WidgetId,
    pub(super) bounds: Rect,
    authored_height: Option<u16>,
    help_ctx: HelpContext,
    pub(super) label: String,
    command: CommandId,
    pub(super) role: ButtonRole,
    style: Themed<Style>,
    default_style: Themed<Style>,
    focused_style: Themed<Style>,
    disabled_style: Themed<Style>,
    pressed_style: Themed<Style>,
    shadow_style: Themed<Style>,
    chrome: Themed<ButtonChrome>,
    default_emphasis: Themed<TextEmphasis>,
    hotkey_style: Themed<Style>,
    hotkey_emphasis: Themed<TextEmphasis>,
    shadows_enabled: Themed<bool>,
    disabled: bool,
    pressed: bool,
}

impl Button {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        label: impl Into<String>,
        command: CommandId,
    ) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            authored_height: (bounds.size.height != 0).then_some(bounds.size.height),
            help_ctx: NO_HELP_CONTEXT,
            label: label.into(),
            command,
            role: ButtonRole::Normal,
            style: Themed::new(theme.desktop_controls.button.normal_style),
            default_style: Themed::new(theme.desktop_controls.button.default_style),
            focused_style: Themed::new(theme.desktop_controls.button.focused_style),
            disabled_style: Themed::new(theme.desktop_controls.button.disabled_style),
            pressed_style: Themed::new(theme.desktop_controls.button.pressed_style),
            shadow_style: Themed::new(theme.desktop_controls.button.shadow_style),
            chrome: Themed::new(theme.desktop_controls.button.chrome),
            default_emphasis: Themed::new(theme.desktop_controls.button.default_emphasis),
            hotkey_style: Themed::new(theme.desktop_controls.button.hotkey_style),
            hotkey_emphasis: Themed::new(theme.desktop_controls.button.hotkey_emphasis),
            shadows_enabled: Themed::new(theme.desktop_controls.button.shadows_enabled),
            disabled: false,
            pressed: false,
        }
    }

    /// Creates a command button whose geometry is assigned by its parent layout.
    #[must_use]
    pub fn new(id: WidgetId, label: impl Into<String>, command: CommandId) -> Self {
        Self::with_bounds(id, Rect::default(), label, command)
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Updates the visible label, returning whether the text changed.
    pub fn set_label(&mut self, label: impl Into<String>) -> bool {
        let label = label.into();
        if self.label == label {
            false
        } else {
            self.label = label;
            true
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
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.role
    }

    #[must_use]
    pub fn with_style(mut self, style: Style) -> Self {
        self.style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_focused_style(mut self, style: Style) -> Self {
        self.focused_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_pressed_style(mut self, style: Style) -> Self {
        self.pressed_style.set_override(style);
        self
    }

    #[must_use]
    pub const fn with_role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn default(mut self) -> Self {
        self.role = ButtonRole::Default;
        self
    }

    #[must_use]
    pub const fn cancel(mut self) -> Self {
        self.role = ButtonRole::Cancel;
        self
    }

    pub(super) fn matches_mnemonic(&self, key: KeyEvent) -> bool {
        let KeyEvent {
            code: KeyCode::Char(ch),
            modifiers,
        } = key
        else {
            return false;
        };
        if !modifiers.alt || modifiers.shift || modifiers.control {
            return false;
        }

        text_mnemonic(&self.label).is_some_and(|mnemonic| mnemonic == ch.to_ascii_uppercase())
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.button.normal_style);
        self.default_style
            .apply_theme(controls.button.default_style);
        self.focused_style
            .apply_theme(controls.button.focused_style);
        self.disabled_style
            .apply_theme(controls.button.disabled_style);
        self.pressed_style
            .apply_theme(controls.button.pressed_style);
        self.shadow_style.apply_theme(controls.button.shadow_style);
        self.chrome.apply_theme(controls.button.chrome);
        self.default_emphasis
            .apply_theme(controls.button.default_emphasis);
        self.hotkey_style.apply_theme(controls.button.hotkey_style);
        self.hotkey_emphasis
            .apply_theme(controls.button.hotkey_emphasis);
        self.shadows_enabled
            .apply_theme(controls.button.shadows_enabled);
    }

    pub(super) fn intrinsic_height(&self) -> u16 {
        self.authored_height.unwrap_or(2)
    }

    pub(super) fn visual_damage_bounds(&self, absolute_bounds: Rect) -> Rect {
        if self.chrome.resolve() == ButtonChrome::MONO || self.shadows_enabled.resolve() {
            Rect::new(
                absolute_bounds.left(),
                absolute_bounds.top(),
                absolute_bounds.size.width.saturating_add(1),
                absolute_bounds.size.height,
            )
        } else {
            absolute_bounds
        }
    }

    fn resolved_hotkey_style(&self, base_style: Style) -> Style {
        if self.disabled {
            return base_style;
        }
        let hotkey = self.hotkey_style.resolve();
        self.hotkey_emphasis.resolve().apply(Style {
            foreground: hotkey.foreground,
            background: base_style.background,
            bold: hotkey.bold,
            underline: hotkey.underline,
            reverse: hotkey.reverse,
        })
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.draw_with_default_visuals(surface, parent_origin, clip, surface_origin, focused, true);
    }

    pub(super) fn draw_with_default_visuals(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
        show_default_visuals: bool,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        if absolute_bounds.size.width == 0 || absolute_bounds.size.height == 0 {
            return;
        }

        let focused = focused == Some(self.id) && !self.disabled;
        let show_default_visuals =
            show_default_visuals && self.role == ButtonRole::Default && !focused;
        let style = if self.disabled {
            self.disabled_style.resolve()
        } else if focused {
            self.focused_style.resolve()
        } else if show_default_visuals {
            self.default_emphasis
                .resolve()
                .apply(self.default_style.resolve())
        } else {
            self.style.resolve()
        };

        let chrome = self.chrome.resolve();
        let (state_left, state_right) = if self.pressed || self.disabled {
            (' ', ' ')
        } else if focused {
            (chrome.focused_left, chrome.focused_right)
        } else if show_default_visuals {
            (chrome.default_left, chrome.default_right)
        } else {
            (' ', ' ')
        };
        let inline_markers = chrome == ButtonChrome::MONO && state_left != ' ';
        let (left_chrome, right_chrome) = if inline_markers {
            (state_left, state_right)
        } else {
            (chrome.normal_left, chrome.normal_right)
        };
        let (marker_left, marker_right) = if inline_markers {
            (' ', ' ')
        } else {
            (state_left, state_right)
        };

        let use_shadow_body = self.shadows_enabled.resolve()
            && left_chrome == ' '
            && right_chrome == ' '
            && absolute_bounds.size.width >= 2;
        if use_shadow_body {
            let visual_bounds = Rect::new(
                absolute_bounds.left(),
                absolute_bounds.top(),
                absolute_bounds.size.width.saturating_add(1),
                absolute_bounds.size.height,
            );
            let Some(clipped_bounds) = visual_bounds.intersect(clip) else {
                return;
            };
            self.draw_shadow_button(
                surface,
                absolute_bounds,
                clipped_bounds,
                surface_origin,
                style,
            );
            return;
        }

        let pressed_mono_offset = self.pressed && !self.disabled && chrome == ButtonChrome::MONO;
        let draw_bounds = if pressed_mono_offset {
            absolute_bounds.translate(1, 0)
        } else {
            absolute_bounds
        };
        let Some(clipped_bounds) = draw_bounds.intersect(clip) else {
            return;
        };
        let marker_clip = Rect::new(
            draw_bounds.left() - 1,
            draw_bounds.top(),
            draw_bounds.size.width.saturating_add(2),
            draw_bounds.size.height,
        )
        .intersect(clip);

        for x in draw_bounds.left()..draw_bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, draw_bounds.top()),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        if let Some(marker_clip) = marker_clip {
            let marker_style = self.pressed_style.resolve();
            if marker_left != ' ' {
                let _ = surface.write_cell(
                    Point::new(draw_bounds.left() - 1, draw_bounds.top()),
                    Cell::new(marker_left.to_string(), marker_style),
                    surface_origin,
                    marker_clip,
                );
            }
            if marker_right != ' ' {
                let _ = surface.write_cell(
                    Point::new(draw_bounds.right(), draw_bounds.top()),
                    Cell::new(marker_right.to_string(), marker_style),
                    surface_origin,
                    marker_clip,
                );
            }
        }

        let mut text_left = draw_bounds.left();
        let mut text_right = draw_bounds.right();
        if self.pressed && !self.disabled && !pressed_mono_offset && text_left < text_right {
            let _ = surface.write_cell(
                Point::new(text_left, draw_bounds.top()),
                Cell::new(" ", self.shadow_style.resolve()),
                surface_origin,
                clipped_bounds,
            );
            text_left += 1;
        }

        let chrome_style = style;
        if left_chrome != ' ' && text_left < text_right {
            let _ = surface.write_cell(
                Point::new(text_left, draw_bounds.top()),
                Cell::new(left_chrome.to_string(), chrome_style),
                surface_origin,
                clipped_bounds,
            );
            text_left += 1;
        }
        if right_chrome != ' ' && text_left < text_right {
            text_right -= 1;
            let _ = surface.write_cell(
                Point::new(text_right, draw_bounds.top()),
                Cell::new(right_chrome.to_string(), chrome_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let available_width = (text_right - text_left).max(0);
        let label_width = marked_text_width(&self.label) as i32;
        let label_x = text_left + ((available_width - label_width).max(0) / 2);

        draw_menu_text(
            surface,
            Point::new(label_x, draw_bounds.top()),
            &self.label,
            style,
            self.resolved_hotkey_style(style),
            surface_origin,
            clipped_bounds,
        );
    }

    pub(super) fn draw_shadow_button(
        &self,
        surface: &mut Surface,
        absolute_bounds: Rect,
        clipped_bounds: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        let width = absolute_bounds.size.width as i32;
        let height = absolute_bounds.size.height as i32;
        let shadow_style = self.shadow_style.resolve();
        let top_y = absolute_bounds.top();
        let bottom_y = absolute_bounds.top() + 1;

        // The bounds describe the complete button face. The right-hand shadow is
        // one cell of visual overflow, just as a pressed face moves one cell right.
        if self.pressed && !self.disabled {
            if height > 1 {
                for x in (absolute_bounds.left() + 1)..=absolute_bounds.right() {
                    let _ = surface.write_cell(
                        Point::new(x, bottom_y),
                        Cell::new(" ", style),
                        surface_origin,
                        clipped_bounds,
                    );
                }

                let label_width = marked_text_width(&self.label) as i32;
                let label_x = absolute_bounds.left() + 1 + ((width - label_width).max(0) / 2);
                draw_menu_text(
                    surface,
                    Point::new(label_x, bottom_y),
                    &self.label,
                    style,
                    self.resolved_hotkey_style(style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            return;
        }

        let label_width = marked_text_width(&self.label) as i32;
        let label_x = absolute_bounds.left() + ((width - label_width).max(0) / 2);
        for x in absolute_bounds.left()..absolute_bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, top_y),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right(), top_y),
            Cell::new(" ", shadow_style),
            surface_origin,
            clipped_bounds,
        );

        draw_menu_text(
            surface,
            Point::new(label_x, top_y),
            &self.label,
            style,
            self.resolved_hotkey_style(style),
            surface_origin,
            clipped_bounds,
        );

        if height <= 1 {
            return;
        }

        let _ = surface.write_cell(
            Point::new(absolute_bounds.left(), bottom_y),
            Cell::new(" ", shadow_style),
            surface_origin,
            clipped_bounds,
        );
        for x in (absolute_bounds.left() + 1)..=absolute_bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, bottom_y),
                Cell::new("▀", shadow_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right(), top_y),
            Cell::new("▄", shadow_style),
            surface_origin,
            clipped_bounds,
        );
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }
        if self.disabled {
            self.pressed = false;
            return EventResult::ignored();
        }

        match event {
            Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                ..
            }) => {
                self.pressed = true;
                EventResult::handled()
            }
            Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                ..
            }) => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed {
                    EventResult::command(self.command).with_record_history()
                } else {
                    EventResult::handled()
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                ..
            }) => EventResult::command(self.command).with_record_history(),
            _ => EventResult::ignored(),
        }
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
        if self.disabled {
            self.pressed = false;
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.pressed = hit_bounds.contains(position);
                EventResult::handled()
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                let now_pressed = hit_bounds.contains(position);
                if self.pressed != now_pressed {
                    self.pressed = now_pressed;
                }
                EventResult::handled()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && hit_bounds.contains(position) {
                    EventResult::command(self.command).with_record_history()
                } else {
                    EventResult::handled()
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }

        self.pressed = false;
        true
    }

    pub(super) fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        if disabled {
            self.pressed = false;
        }
    }

    #[cfg(test)]
    pub(super) const fn is_disabled(&self) -> bool {
        self.disabled
    }

    #[cfg(test)]
    pub(super) fn default_background(&self) -> crate::core::Color {
        self.default_style.resolve().background
    }
}

pub(super) fn set_button_label(buttons: &mut [Button], command: CommandId, label: &str) {
    for button in buttons {
        if button.command() == command {
            button.label = label.to_string();
        }
    }
}

pub(super) fn draw_button_group(
    buttons: &[Button],
    surface: &mut Surface,
    parent_origin: Point,
    clip: Rect,
    surface_origin: Point,
    focused: Option<WidgetId>,
) {
    let button_has_focus = focused.is_some_and(|target| {
        buttons
            .iter()
            .any(|button| button.id() == target && !button.disabled)
    });
    for button in buttons {
        button.draw_with_default_visuals(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused,
            !button_has_focus,
        );
    }
}

/// FVision browse button linked to a browse input line.
///
/// Command ids are payload-free, so the relationship to the input line is
/// exposed explicitly through [`BrowseButton::linked_to`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseButton {
    pub(super) button: Button,
    linked_to: WidgetId,
}

impl BrowseButton {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        label: impl Into<String>,
        command: CommandId,
        linked_to: WidgetId,
    ) -> Self {
        Self {
            button: Button::with_bounds(id, bounds, label, command),
            linked_to,
        }
    }
    #[must_use]
    pub fn new(
        id: WidgetId,
        label: impl Into<String>,
        command: CommandId,
        linked_to: WidgetId,
    ) -> Self {
        Self::with_bounds(id, Rect::default(), label, command, linked_to)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.button.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.button.bounds()
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.button.command()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.button.help_ctx()
    }

    #[must_use]
    pub const fn linked_to(&self) -> WidgetId {
        self.linked_to
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.button = self.button.with_help_ctx(help_ctx);
        self
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.button.apply_control_theme(controls);
    }

    pub(super) fn set_disabled(&mut self, disabled: bool) {
        self.button.set_disabled(disabled);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.button
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.button.route_event_to(target, event)
    }

    pub(super) fn matches_mnemonic(&self, key: KeyEvent) -> bool {
        self.button.matches_mnemonic(key)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.button
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.button.hit_test(point, parent_origin, clip)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.button.cancel_pointer_interaction(target)
    }
}

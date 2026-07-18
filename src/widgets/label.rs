use crate::core::{
    Cell, ControlThemeSet, KeyCode, KeyEvent, MouseButton, MouseEvent, Point, Rect, Style, Surface,
    Theme,
};

use super::{EventResult, HelpContext, NO_HELP_CONTEXT, Themed, WidgetId, draw_menu_text};

/// A linked/static text widget with mnemonic behavior.
///
/// Labels use bounds relative to their parent content area, not the global
/// screen. That keeps coordinate translation local to the retained tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    text: String,
    linked_to: Option<WidgetId>,
    show_markers: bool,
    normal_style: Themed<Style>,
    light_style: Themed<Style>,
    hotkey_style: Themed<Style>,
    marker_char: Themed<char>,
}

impl Label {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            text: text.into(),
            linked_to: None,
            show_markers: false,
            normal_style: Themed::new(theme.desktop_controls.label.normal_style),
            light_style: Themed::new(theme.desktop_controls.label.light_style),
            hotkey_style: Themed::new(theme.desktop_controls.label.hotkey_style),
            marker_char: Themed::new(theme.desktop_controls.label.marker_char),
        }
    }

    /// Creates a linked label whose geometry is assigned by its parent layout.
    #[must_use]
    pub fn new(id: WidgetId, text: impl Into<String>) -> Self {
        Self::with_bounds(id, Rect::default(), text)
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
    pub fn with_style(mut self, style: Style) -> Self {
        self.normal_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_light_style(mut self, style: Style) -> Self {
        self.light_style.set_override(style);
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    #[must_use]
    pub const fn with_link(mut self, target: WidgetId) -> Self {
        self.linked_to = Some(target);
        self
    }

    #[must_use]
    pub const fn with_markers(mut self, show_markers: bool) -> Self {
        self.show_markers = show_markers;
        self
    }

    #[cfg(test)]
    pub(super) const fn show_markers(&self) -> bool {
        self.show_markers
    }

    pub(super) fn set_width(&mut self, width: u16) {
        self.bounds.size.width = width;
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.label.normal_style);
        self.light_style.apply_theme(controls.label.light_style);
        self.hotkey_style.apply_theme(controls.label.hotkey_style);
        self.marker_char.apply_theme(controls.label.marker_char);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let linked_is_focused = self.linked_to.is_some_and(|target| Some(target) == focused);
        let style = if linked_is_focused {
            self.light_style.resolve()
        } else {
            self.normal_style.resolve()
        };
        let text_origin = if self.show_markers {
            let marker = if linked_is_focused {
                self.marker_char.resolve()
            } else {
                ' '
            };
            let _ = surface.write_cell(
                absolute_bounds.origin,
                Cell::new(marker.to_string(), style),
                surface_origin,
                clipped_bounds,
            );
            absolute_bounds.origin.offset(1, 0)
        } else {
            absolute_bounds.origin
        };

        draw_menu_text(
            surface,
            text_origin,
            &self.text,
            style,
            self.hotkey_style.resolve(),
            surface_origin,
            clipped_bounds,
        );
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => self
                .linked_to
                .map(|target| EventResult::handled().with_focus(target))
                .unwrap_or_else(EventResult::handled),
            _ => EventResult::ignored(),
        }
    }

    pub(super) fn matches_mnemonic(&self, key: KeyEvent) -> Option<WidgetId> {
        let KeyEvent {
            code: KeyCode::Char(ch),
            modifiers,
        } = key
        else {
            return None;
        };
        if !modifiers.alt || modifiers.shift || modifiers.control {
            return None;
        }

        let mut chars = self.text.chars();
        while let Some(current) = chars.next() {
            if current == '~' {
                let mnemonic = chars.next()?.to_ascii_uppercase();
                return (mnemonic == ch.to_ascii_uppercase())
                    .then_some(self.linked_to)
                    .flatten();
            }
        }

        None
    }
}

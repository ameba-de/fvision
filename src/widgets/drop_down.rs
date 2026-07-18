use crate::core::{
    Cell, CommandId, ControlThemeSet, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent,
    Point, Rect, Style, Surface, Theme,
};

use super::{EventResult, FeedbackUpdate, HelpContext, NO_HELP_CONTEXT, Themed, WidgetId};

/// A read-only single-line chooser that opens a popup list.
///
/// FVision does not ship a stock dropdown, but the history chooser pieces
/// already give us the right interaction model for a compact "closed field
/// opens list window" control. The widget itself owns stable item ordering,
/// while the popup window is reused from the history family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropDown {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    items: Vec<String>,
    selected: usize,
    pressed: bool,
    normal_style: Themed<Style>,
    focused_style: Themed<Style>,
    divider_style: Themed<Style>,
    arrow_style: Themed<Style>,
}

impl DropDown {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        let mut drop_down = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            items,
            selected: 0,
            pressed: false,
            normal_style: Themed::new(theme.desktop_controls.drop_down.normal_style),
            focused_style: Themed::new(theme.desktop_controls.drop_down.focused_style),
            divider_style: Themed::new(theme.desktop_controls.drop_down.divider_style),
            arrow_style: Themed::new(theme.desktop_controls.drop_down.arrow_style),
        };
        drop_down.clamp_selected();
        drop_down
    }

    #[must_use]
    pub fn new(id: WidgetId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::with_bounds(id, Rect::default(), items)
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
    pub fn items(&self) -> &[String] {
        &self.items
    }

    #[must_use]
    pub const fn selected_index(&self) -> usize {
        self.selected
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.items.get(self.selected).map(String::as_str)
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self.clamp_selected();
        self
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style
            .apply_theme(controls.drop_down.normal_style);
        self.focused_style
            .apply_theme(controls.drop_down.focused_style);
        self.divider_style
            .apply_theme(controls.drop_down.divider_style);
        self.arrow_style.apply_theme(controls.drop_down.arrow_style);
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
        if self.bounds.size.width == 0 {
            return;
        }

        let has_focus = focused == Some(self.id);
        let field_style = if has_focus {
            self.focused_style.resolve()
        } else {
            self.normal_style.resolve()
        };
        let arrow_style = self.arrow_style.resolve();
        let width = self.bounds.size.width as usize;
        let text_width = width.saturating_sub(3);

        for offset in 0..width {
            let position = absolute_bounds.origin.offset(offset as i32, 0);
            let style = match offset {
                idx if idx + 2 == width => field_style,
                idx if idx + 1 == width => arrow_style,
                _ => field_style,
            };
            let symbol = match offset {
                idx if idx + 2 == width => " ",
                idx if idx + 1 == width => "▼",
                _ => " ",
            };
            let _ = surface.write_cell(
                position,
                Cell::new(symbol, style),
                surface_origin,
                clipped_bounds,
            );
        }

        if let Some(text) = self.selected_text() {
            let visible_text: String = text.chars().take(text_width).collect();
            surface.write_text(
                Point::new(absolute_bounds.left() + 1, absolute_bounds.top()),
                &visible_text,
                field_style,
                surface_origin,
                clipped_bounds,
            );
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                EventResult::command(CommandId::OPEN_DROP_DOWN).with_focus(self.id)
            }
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

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                self.pressed = true;
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.pressed {
                    self.pressed = hit_bounds.contains(position);
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && hit_bounds.contains(position) {
                    EventResult::command(CommandId::OPEN_DROP_DOWN).with_focus(self.id)
                } else {
                    EventResult::ignored()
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

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.hit_test(point, parent_origin, clip)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }
        self.pressed = false;
        true
    }

    pub(super) fn set_selected(&mut self, selected: usize) -> bool {
        if self.items.is_empty() {
            self.selected = 0;
            return false;
        }
        let selected = selected.min(self.items.len() - 1);
        let changed = self.selected != selected;
        self.selected = selected;
        changed
    }

    pub(super) fn set_text_selection(&mut self, text: &str) -> FeedbackUpdate {
        if let Some(index) = self.items.iter().position(|item| item == text) {
            self.selected = index;
        }
        FeedbackUpdate::ClearFrom(self.id)
    }

    fn clamp_selected(&mut self) {
        if self.items.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.items.len() - 1);
        }
    }
}

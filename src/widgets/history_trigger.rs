use crate::core::{
    Cell, CommandId, ControlThemeSet, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent,
    Point, Rect, Style, Surface, Theme,
};

use super::{EventResult, HelpContext, HistoryId, NO_HELP_CONTEXT, Themed, WidgetId};

/// A small linked history trigger placed next to an input line.
///
/// In FVision this is a dedicated control rather than a generic button. It exists
/// to advertise that a field has stored values and to open the transient
/// history chooser without making the input line itself visually heavier.
#[derive(Debug, Clone)]
pub struct History {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    linked_to: WidgetId,
    history_id: HistoryId,
    pressed: bool,
    side_style: Themed<Style>,
    arrow_style: Themed<Style>,
}

impl History {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        linked_to: WidgetId,
        history_id: HistoryId,
    ) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            linked_to,
            history_id,
            pressed: false,
            side_style: Themed::new(theme.desktop_controls.history.side_style),
            arrow_style: Themed::new(theme.desktop_controls.history.arrow_style),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, linked_to: WidgetId, history_id: HistoryId) -> Self {
        Self::with_bounds(id, Rect::default(), linked_to, history_id)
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
    pub const fn linked_to(&self) -> WidgetId {
        self.linked_to
    }

    #[must_use]
    pub const fn history_id(&self) -> HistoryId {
        self.history_id
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.side_style.apply_theme(controls.history.side_style);
        self.arrow_style.apply_theme(controls.history.arrow_style);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        _focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let symbols = [" ", "▼", " "];

        for offset in 0..self.bounds.size.width as i32 {
            let position = absolute_bounds.origin.offset(offset, 0);
            let symbol = symbols.get(offset as usize).copied().unwrap_or(" ");
            let style = if offset == 1 {
                self.arrow_style.resolve()
            } else {
                self.side_style.resolve()
            };
            let _ = surface.write_cell(
                position,
                Cell::new(symbol, style),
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
                EventResult::command(CommandId::FILE_HISTORY).with_focus(self.linked_to)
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
                EventResult::handled().with_focus(self.linked_to)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && hit_bounds.contains(position) {
                    EventResult::command(CommandId::FILE_HISTORY).with_focus(self.linked_to)
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.pressed {
                    self.pressed = hit_bounds.contains(position);
                    return EventResult::handled().with_focus(self.linked_to);
                }
                EventResult::ignored()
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
            .map(|_| self.linked_to)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }
        self.pressed = false;
        true
    }
}

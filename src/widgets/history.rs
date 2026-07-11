use crate::core::{
    Cell, ControlThemeContext, Event, MouseEvent, PaletteFamily, Point, Rect, Surface, Theme,
};

use super::{EventResult, HelpContext, HistoryId, ListBox, WidgetId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HistorySpec {
    pub(super) widget_id: WidgetId,
    pub(super) linked_input: WidgetId,
    pub(super) history_id: HistoryId,
    pub(super) help_ctx: HelpContext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DropDownPopupData {
    pub(super) widget_id: WidgetId,
    pub(super) bounds: Rect,
    pub(super) help_ctx: HelpContext,
    pub(super) items: Vec<String>,
    pub(super) selected: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PopupTarget {
    HistoryInput(WidgetId),
    DropDown(WidgetId),
}

/// FV-style list viewer used inside a history chooser.
///
/// The Pascal implementation derives `THistoryViewer` from `TListViewer`.
/// Rust keeps it as a thin wrapper over `ListBox` so we can expose a stable
/// public type now while still reusing the already-tested list mechanics.
#[derive(Debug, Clone)]
pub struct HistoryViewer {
    history_id: HistoryId,
    pub(super) list_box: ListBox,
}

impl HistoryViewer {
    const ID: WidgetId = WidgetId(0xF0_0001);

    #[must_use]
    pub(crate) fn new(
        bounds: Rect,
        history_id: HistoryId,
        items: Vec<String>,
        initial_selected: usize,
        theme: &Theme,
    ) -> Self {
        let list_width = bounds.size.width.saturating_sub(3);
        let max_item_width = items
            .iter()
            .map(|item| item.chars().count())
            .max()
            .unwrap_or(0);
        let horizontal_needed = max_item_width > list_width.saturating_sub(2) as usize;
        let visible_rows = bounds
            .size
            .height
            .saturating_sub(if horizontal_needed { 3 } else { 2 });
        let mut list_box =
            ListBox::with_bounds(Self::ID, Rect::new(1, 1, list_width, visible_rows), items)
                .without_divider()
                .with_vertical_scrollbar();
        if horizontal_needed {
            list_box = list_box.with_horizontal_scrollbar();
        }
        if !list_box.items.is_empty() {
            let _ = list_box.focus_item(initial_selected.min(list_box.items.len() - 1));
        }
        Self::apply_list_box_theme(&mut list_box, theme);
        Self {
            history_id,
            list_box,
        }
    }

    #[must_use]
    pub const fn history_id(&self) -> HistoryId {
        self.history_id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.list_box.bounds()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.list_box.selected()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.selected()
            .and_then(|index| self.list_box.items.get(index).map(String::as_str))
    }

    pub fn apply_theme(&mut self, theme: &Theme) {
        Self::apply_list_box_theme(&mut self.list_box, theme);
    }

    fn apply_list_box_theme(list_box: &mut ListBox, theme: &Theme) {
        let context = ControlThemeContext::Dialog(PaletteFamily::Primary);
        let controls = theme.control_themes(context);
        list_box.apply_theme_in_context(theme, context, &controls);
        list_box
            .normal_style
            .apply_theme(controls.input_line.normal_style);
        list_box
            .focused_style
            .apply_theme(controls.input_line.selection_style);
        list_box
            .selected_style
            .apply_theme(controls.input_line.selection_style);
        list_box
            .divider_style
            .apply_theme(controls.input_line.normal_style);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        self.list_box
            .draw(surface, parent_origin, clip, surface_origin, Some(Self::ID));
    }

    pub(super) fn route_event(&mut self, event: &Event) -> EventResult {
        self.list_box.route_event_to(Self::ID, event)
    }

    pub(super) fn route_mouse_event(
        &mut self,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.list_box
            .route_mouse_event_to(Self::ID, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> bool {
        self.list_box.hit_test(point, parent_origin, clip).is_some()
    }

    pub(super) fn cancel_pointer_interaction(&mut self) {
        let _ = self.list_box.cancel_pointer_interaction(Self::ID);
    }
}

/// A framed FV-style history chooser window.
///
/// FV executes this as a separate modal window. Rust still keeps the modal
/// ownership in `Root` for now, but exposing a real `HistoryWindow` type keeps
/// the public model aligned with the Pascal design.
#[derive(Debug, Clone)]
pub struct HistoryWindow {
    linked_input: WidgetId,
    help_ctx: HelpContext,
    pub(super) bounds: Rect,
    pub(super) viewer: HistoryViewer,
    pub(super) pointer_capture: bool,
    pub(super) close_pressed: bool,
    pub(super) last_clicked_item: Option<usize>,
}

impl HistoryWindow {
    #[must_use]
    pub(crate) fn new(
        bounds: Rect,
        linked_input: WidgetId,
        history_id: HistoryId,
        help_ctx: HelpContext,
        items: Vec<String>,
        initial_selected: usize,
        theme: &Theme,
    ) -> Self {
        Self {
            linked_input,
            help_ctx,
            bounds,
            viewer: HistoryViewer::new(bounds, history_id, items, initial_selected, theme),
            pointer_capture: false,
            close_pressed: false,
            last_clicked_item: None,
        }
    }

    #[must_use]
    pub const fn linked_input(&self) -> WidgetId {
        self.linked_input
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn viewer(&self) -> &HistoryViewer {
        &self.viewer
    }

    #[must_use]
    pub fn selection(&self) -> Option<&str> {
        self.viewer.selected_text()
    }

    #[must_use]
    pub fn clicked_item_at(&self, position: Point, root_origin: Point) -> Option<usize> {
        let absolute_bounds = self.bounds.translate(root_origin.x, root_origin.y);
        let viewer_bounds = self
            .viewer
            .bounds()
            .translate(absolute_bounds.origin.x, absolute_bounds.origin.y);
        self.viewer
            .list_box
            .item_at_position(position, viewer_bounds)
    }

    pub fn apply_theme(&mut self, theme: &Theme) {
        self.viewer.apply_theme(theme);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        root_origin: Point,
        clip: Rect,
        theme: &Theme,
    ) {
        let absolute_bounds = self.bounds.translate(root_origin.x, root_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let frame_glyphs = theme.window.active_glyphs;
        let frame_style = theme.dialog_controls.input_line.normal_style;
        let fill_style = theme.dialog_controls.input_line.normal_style;
        let icon_style = theme.window.active_icon_style;

        for y in absolute_bounds.top()..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let symbol = if y == absolute_bounds.top() && x == absolute_bounds.left() {
                    frame_glyphs.top_left
                } else if y == absolute_bounds.top() && x == absolute_bounds.right() - 1 {
                    frame_glyphs.top_right
                } else if y == absolute_bounds.bottom() - 1 && x == absolute_bounds.left() {
                    frame_glyphs.bottom_left
                } else if y == absolute_bounds.bottom() - 1 && x == absolute_bounds.right() - 1 {
                    frame_glyphs.bottom_right
                } else if y == absolute_bounds.top() || y == absolute_bounds.bottom() - 1 {
                    frame_glyphs.horizontal
                } else if x == absolute_bounds.left() || x == absolute_bounds.right() - 1 {
                    frame_glyphs.vertical
                } else {
                    ' '
                };
                let style = if x == absolute_bounds.left()
                    || x == absolute_bounds.right() - 1
                    || y == absolute_bounds.top()
                    || y == absolute_bounds.bottom() - 1
                {
                    frame_style
                } else {
                    fill_style
                };

                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(symbol.to_string(), style),
                    root_origin,
                    clipped_bounds,
                );
            }
        }

        let close_x = absolute_bounds.left() + 2;
        let top_y = absolute_bounds.top();
        let _ = surface.write_cell(
            Point::new(close_x, top_y),
            Cell::new("[", frame_style),
            root_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(close_x + 1, top_y),
            Cell::new(
                if self.close_pressed {
                    "*".to_string()
                } else {
                    frame_glyphs.close.to_string()
                },
                icon_style,
            ),
            root_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(close_x + 2, top_y),
            Cell::new("]", frame_style),
            root_origin,
            clipped_bounds,
        );

        self.viewer
            .draw(surface, absolute_bounds.origin, clipped_bounds, root_origin);
    }

    pub(super) fn close_button_bounds(&self, root_origin: Point) -> Rect {
        let absolute_bounds = self.bounds.translate(root_origin.x, root_origin.y);
        Rect::new(absolute_bounds.left() + 2, absolute_bounds.top(), 3, 1)
    }
}

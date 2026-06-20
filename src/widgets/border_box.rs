use crate::core::{
    Cell, CommandId, ControlThemeContext, ControlThemeSet, Event, FrameGlyphs, KeyEvent,
    MouseEvent, Point, Rect, Style, Surface, Theme,
};

use super::{
    ButtonRole, EventResult, Feedback, HC_NO_CONTEXT, HelpContext, Themed, WidgetId, WidgetNode,
};

/// Border shape used by [`BorderBox`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderBoxBorder {
    SingleBorder,
    DoubleBorder,
}

/// A lightweight bordered container with its own client coordinate space.
#[derive(Debug, Clone)]
pub struct BorderBox {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    border: BorderBoxBorder,
    frame_style: Themed<Style>,
    content_style: Themed<Style>,
    single_glyphs: Themed<FrameGlyphs>,
    double_glyphs: Themed<FrameGlyphs>,
    pub(super) children: Vec<WidgetNode>,
}

impl BorderBox {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, border: BorderBoxBorder) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            border,
            frame_style: Themed::new(theme.window.active_frame_style),
            content_style: Themed::new(theme.dialog_controls.static_text_style),
            single_glyphs: Themed::new(FrameGlyphs::WINDOW_INACTIVE),
            double_glyphs: Themed::new(FrameGlyphs::WINDOW_ACTIVE),
            children: Vec::new(),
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
    pub const fn border(&self) -> BorderBoxBorder {
        self.border
    }

    pub fn set_border(&mut self, border: BorderBoxBorder) {
        self.border = border;
    }

    #[must_use]
    pub const fn with_border(mut self, border: BorderBoxBorder) -> Self {
        self.border = border;
        self
    }

    #[must_use]
    pub const fn client_bounds(&self) -> Rect {
        Rect::new(
            1,
            1,
            self.bounds.size.width.saturating_sub(2),
            self.bounds.size.height.saturating_sub(2),
        )
    }

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        self.children.push(child.into());
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
        self.push_child(child);
        self
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme, context: ControlThemeContext) {
        self.apply_theme_with_controls(theme, context, theme.control_themes(context));
    }

    pub(super) fn apply_theme_with_controls(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: ControlThemeSet,
    ) {
        let frame_theme = match context {
            ControlThemeContext::Desktop => theme.window,
            ControlThemeContext::Window(family) => theme.window_frame_theme(family),
            ControlThemeContext::Dialog(family) => theme.dialog_frame_theme(family),
        };
        self.frame_style.apply_theme(frame_theme.active_frame_style);
        self.content_style.apply_theme(controls.static_text_style);
        self.single_glyphs.apply_theme(frame_theme.dragging_glyphs);
        self.double_glyphs.apply_theme(frame_theme.active_glyphs);

        for child in &mut self.children {
            child.apply_theme_with_controls(theme, context, &controls);
        }
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id || self.children.iter().any(|child| child.contains_id(id))
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.children.iter().find_map(WidgetNode::first_focusable)
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) || target == self.id {
            return EventResult::ignored();
        }
        for child in &mut self.children {
            let result = child.route_event_to(target, event);
            if result.is_handled() {
                return result;
            }
        }
        EventResult::ignored()
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if !self.contains_id(target) || target == self.id {
            return EventResult::ignored();
        }
        for child in &mut self.children {
            let result = child.route_command_to(target, command, clipboard);
            if result.is_handled() {
                return result;
            }
        }
        EventResult::ignored()
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if !self.contains_id(target) || target == self.id {
            return None;
        }
        self.children
            .iter()
            .find_map(|child| child.command_enabled_for(target, command, clipboard_available))
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.contains_id(target) || target == self.id {
            return EventResult::ignored();
        }
        let Some((client_origin, child_clip)) = self.child_origin_and_clip(parent_origin, clip)
        else {
            return EventResult::ignored();
        };
        for child in &mut self.children {
            let result = child.route_mouse_event_to(target, mouse, client_origin, child_clip);
            if result.is_handled() {
                return result;
            }
        }
        EventResult::ignored()
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }
        if let Some((client_origin, child_clip)) = self.child_origin_and_clip(parent_origin, clip) {
            for child in self.children.iter().rev() {
                if let Some(target) = child.hit_test(point, client_origin, child_clip) {
                    return Some(target);
                }
            }
        }
        Some(self.id)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }
        let (client_origin, child_clip) = self.child_origin_and_clip(parent_origin, clip)?;
        for child in self.children.iter().rev() {
            if let Some(target) = child.focus_target_at(point, client_origin, child_clip) {
                return Some(target);
            }
        }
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
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let glyphs = self.glyphs();
        let frame_style = self.frame_style.resolve();
        self.draw_border(
            surface,
            absolute_bounds,
            clipped_bounds,
            surface_origin,
            glyphs,
            frame_style,
        );
        self.draw_client(surface, absolute_bounds, clipped_bounds, surface_origin);

        let Some((client_origin, child_clip)) = self.child_origin_and_clip(parent_origin, clip)
        else {
            return;
        };
        for child in &self.children {
            child.draw(surface, client_origin, child_clip, surface_origin, focused);
        }
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        for child in &mut self.children {
            child.apply_focus_change(previous, current);
        }
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.children.iter_mut().find_map(WidgetNode::first_invalid)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id {
            return Some(self.help_ctx);
        }
        self.children
            .iter()
            .find_map(|child| child.help_ctx_for(target))
            .or(Some(self.help_ctx))
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.label_hotkey_target(key))
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.button_hotkey_target(key))
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.children
            .iter()
            .find_map(|child| child.feedback_for(target))
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let (client_origin, child_clip) = self.child_origin_and_clip(parent_origin, clip)?;
        self.children
            .iter()
            .find_map(|child| child.text_cursor_position(client_origin, child_clip, focused))
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.find_button_by_role(role))
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.children
            .iter()
            .find_map(|child| child.role_for(target))
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.children
            .iter_mut()
            .any(|child| child.cancel_pointer_interaction(target))
    }

    pub(super) fn child_origin_and_clip(
        &self,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<(Point, Rect)> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        let client_origin = absolute_bounds.origin.offset(1, 1);
        let client_bounds = Rect::new(
            client_origin.x,
            client_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds.size.height.saturating_sub(2),
        );
        let child_clip = client_bounds.intersect(clipped)?;
        Some((client_origin, child_clip))
    }

    fn glyphs(&self) -> FrameGlyphs {
        match self.border {
            BorderBoxBorder::SingleBorder => self.single_glyphs.resolve(),
            BorderBoxBorder::DoubleBorder => self.double_glyphs.resolve(),
        }
    }

    fn draw_client(&self, surface: &mut Surface, bounds: Rect, clip: Rect, surface_origin: Point) {
        if bounds.size.width < 3 || bounds.size.height < 3 {
            return;
        }
        let style = self.content_style.resolve();
        for y in bounds.top() + 1..bounds.bottom() - 1 {
            for x in bounds.left() + 1..bounds.right() - 1 {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    fn draw_border(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        glyphs: FrameGlyphs,
        style: Style,
    ) {
        if bounds.size.width == 0 || bounds.size.height == 0 {
            return;
        }

        if bounds.size.height == 1 {
            for x in bounds.left()..bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, bounds.top()),
                    Cell::new(glyphs.horizontal.to_string(), style),
                    surface_origin,
                    clip,
                );
            }
            return;
        }

        if bounds.size.width == 1 {
            for y in bounds.top()..bounds.bottom() {
                let _ = surface.write_cell(
                    Point::new(bounds.left(), y),
                    Cell::new(glyphs.vertical.to_string(), style),
                    surface_origin,
                    clip,
                );
            }
            return;
        }

        let left = bounds.left();
        let right = bounds.right() - 1;
        let top = bounds.top();
        let bottom = bounds.bottom() - 1;

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), style),
            surface_origin,
            clip,
        );

        for x in left + 1..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), style),
                surface_origin,
                clip,
            );
        }

        for y in top + 1..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), style),
                surface_origin,
                clip,
            );
        }
    }
}

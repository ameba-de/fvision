use crate::core::{
    Cell, CommandId, ControlThemeContext, ControlThemeSet, Event, KeyCode, KeyEvent, Modifiers,
    MouseButton, MouseEvent, Point, Rect, Size, Style, Surface, Theme,
};

use super::{
    ButtonRole, EventResult, Feedback, HC_NO_CONTEXT, HelpContext, Themed, WidgetId, WidgetNode,
    scrollbar::{StandardScrollBar, StandardScrollBarOptions},
};

/// A scrolling text viewport with FV-style `Delta`/`Limit` state.
///
/// In Pascal, `TScroller` is the reusable ancestor that reacts to scrollbar
/// changes and keeps the visible origin (`Delta`) separate from the total
/// content extent (`Limit`). This first Rust version uses scrollable text as a
/// concrete payload, but it keeps the same state model so later owner-drawn or
/// editor-style scrollers can grow from the same runtime seam.
#[derive(Debug, Clone)]
pub struct ScrollArea {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    pub(super) children: Vec<WidgetNode>,
    delta: Point,
    horizontal_scrollbar: StandardScrollBar,
    vertical_scrollbar: StandardScrollBar,
    background_style: Themed<Style>,
}

impl ScrollArea {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            children: Vec::new(),
            delta: Point::new(0, 0),
            horizontal_scrollbar: StandardScrollBar::new(
                StandardScrollBarOptions::horizontal(),
                &theme,
                ControlThemeContext::Desktop,
            ),
            vertical_scrollbar: StandardScrollBar::new(
                StandardScrollBarOptions::vertical(),
                &theme,
                ControlThemeContext::Desktop,
            ),
            background_style: Themed::new(theme.dialog_controls.static_text_style),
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

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
        self.clamp_delta();
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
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
        self.background_style
            .apply_theme(controls.static_text_style);
        self.horizontal_scrollbar
            .apply_theme_in_context(theme, context);
        self.vertical_scrollbar
            .apply_theme_in_context(theme, context);
        for child in &mut self.children {
            child.apply_theme_with_controls(theme, context, &controls);
        }
    }

    pub(super) fn content_extent(&self) -> Point {
        let width = self
            .children
            .iter()
            .map(WidgetNode::bounds)
            .map(|bounds| (bounds.origin.x.max(0) + bounds.size.width as i32).max(0))
            .max()
            .unwrap_or(0);
        let height = self
            .children
            .iter()
            .map(WidgetNode::bounds)
            .map(|bounds| (bounds.origin.y.max(0) + bounds.size.height as i32).max(0))
            .max()
            .unwrap_or(0);
        Point::new(width, height)
    }

    pub(super) fn viewport_size_for(&self, show_horizontal: bool, show_vertical: bool) -> Size {
        Size::new(
            self.bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            self.bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        )
    }

    pub(super) fn scrollbar_visibility(&self) -> (bool, bool) {
        let extent = self.content_extent();
        let mut show_horizontal = false;
        let mut show_vertical = false;
        loop {
            let viewport = self.viewport_size_for(show_horizontal, show_vertical);
            let next_horizontal = extent.x > viewport.width as i32;
            let next_vertical = extent.y > viewport.height as i32;
            if next_horizontal == show_horizontal && next_vertical == show_vertical {
                return (show_horizontal, show_vertical);
            }
            show_horizontal = next_horizontal;
            show_vertical = next_vertical;
        }
    }

    pub(super) fn viewport_size(&self) -> Size {
        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        self.viewport_size_for(show_horizontal, show_vertical)
    }

    pub(super) fn max_delta_x(&self) -> i32 {
        let viewport = self.viewport_size();
        (self.content_extent().x - viewport.width as i32).max(0)
    }

    pub(super) fn max_delta_y(&self) -> i32 {
        let viewport = self.viewport_size();
        (self.content_extent().y - viewport.height as i32).max(0)
    }

    pub(super) fn clamp_delta(&mut self) {
        self.delta = Point::new(
            self.delta.x.clamp(0, self.max_delta_x()),
            self.delta.y.clamp(0, self.max_delta_y()),
        );
        self.sync_scrollbars();
    }

    pub(super) fn scroll_to(&mut self, x: i32, y: i32) -> bool {
        let clamped = Point::new(
            x.clamp(0, self.max_delta_x()),
            y.clamp(0, self.max_delta_y()),
        );
        if clamped == self.delta {
            return false;
        }
        self.delta = clamped;
        self.sync_scrollbars();
        true
    }

    pub(super) fn scroll_by(&mut self, dx: i32, dy: i32) -> bool {
        self.scroll_to(self.delta.x + dx, self.delta.y + dy)
    }

    pub(super) fn sync_scrollbars(&mut self) {
        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = self.viewport_size_for(show_horizontal, show_vertical);
        let max_delta_x = (self.content_extent().x - viewport.width as i32).max(0);
        let max_delta_y = (self.content_extent().y - viewport.height as i32).max(0);
        self.delta = Point::new(
            self.delta.x.clamp(0, max_delta_x),
            self.delta.y.clamp(0, max_delta_y),
        );
        self.horizontal_scrollbar.set_params(
            self.delta.x,
            0,
            max_delta_x,
            (viewport.width.saturating_sub(1) as i32).max(1),
            1,
        );
        self.vertical_scrollbar.set_params(
            self.delta.y,
            0,
            max_delta_y,
            (viewport.height.saturating_sub(1) as i32).max(1),
            1,
        );
    }

    pub(super) fn horizontal_scrollbar_bounds(
        &self,
        absolute_bounds: Rect,
        show_vertical: bool,
    ) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom() - 1,
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            1,
        )
    }

    pub(super) fn vertical_scrollbar_bounds(
        &self,
        absolute_bounds: Rect,
        show_horizontal: bool,
    ) -> Rect {
        Rect::new(
            absolute_bounds.right() - 1,
            absolute_bounds.top(),
            1,
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        )
    }

    pub(super) fn child_origin_and_clip(
        &self,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<(Point, Rect)> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let area_clip = absolute_bounds.intersect(clip)?;
        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        );
        let viewport_clip = viewport.intersect(area_clip)?;
        let child_origin = viewport.origin.offset(-self.delta.x, -self.delta.y);
        Some((child_origin, viewport_clip))
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id || self.children.iter().any(|child| child.contains_id(id))
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(WidgetNode::first_focusable)
            .or(Some(self.id))
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        let start_len = ids.len();
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
        if ids.len() == start_len {
            ids.push(self.id);
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if target == self.id {
            return match event {
                Event::Key(KeyEvent {
                    code: KeyCode::Left,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_by(-1, 0);
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::Right,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_by(1, 0);
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::Up,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_by(0, -1);
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::Down,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_by(0, 1);
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::PageUp,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_by(0, -(self.viewport_size().height as i32).max(1));
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::PageDown,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_by(0, (self.viewport_size().height as i32).max(1));
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::Home,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_to(0, 0);
                    EventResult::handled()
                }
                Event::Key(KeyEvent {
                    code: KeyCode::End,
                    modifiers,
                }) if *modifiers == Modifiers::default() => {
                    let _ = self.scroll_to(self.max_delta_x(), self.max_delta_y());
                    EventResult::handled()
                }
                _ => EventResult::ignored(),
            };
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
        if target == self.id || !self.contains_id(target) {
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
        if target == self.id || !self.contains_id(target) {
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
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(area_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        );
        let viewport_clip = viewport.intersect(area_clip);

        if target == self.id {
            if show_horizontal {
                let bounds = self.horizontal_scrollbar_bounds(absolute_bounds, show_vertical);
                if self.horizontal_scrollbar.handle_mouse(mouse, bounds) {
                    self.delta.x = self.horizontal_scrollbar.value;
                    self.sync_scrollbars();
                    return EventResult::handled();
                }
            }
            if show_vertical {
                let bounds = self.vertical_scrollbar_bounds(absolute_bounds, show_horizontal);
                if self.vertical_scrollbar.handle_mouse(mouse, bounds) {
                    self.delta.y = self.vertical_scrollbar.value;
                    self.sync_scrollbars();
                    return EventResult::handled();
                }
            }
            return match mouse {
                MouseEvent::ScrollUp { position }
                    if viewport_clip
                        .is_some_and(|viewport_clip| viewport_clip.contains(position)) =>
                {
                    let _ = self.scroll_by(0, -1);
                    EventResult::handled()
                }
                MouseEvent::ScrollDown { position }
                    if viewport_clip
                        .is_some_and(|viewport_clip| viewport_clip.contains(position)) =>
                {
                    let _ = self.scroll_by(0, 1);
                    EventResult::handled()
                }
                MouseEvent::Down {
                    button: MouseButton::Left,
                    position,
                } if viewport_clip
                    .is_some_and(|viewport_clip| viewport_clip.contains(position)) =>
                {
                    EventResult::handled()
                }
                _ => EventResult::ignored(),
            };
        }

        let Some(viewport_clip) = viewport_clip else {
            return EventResult::ignored();
        };
        let child_origin = viewport.origin.offset(-self.delta.x, -self.delta.y);
        for child in &mut self.children {
            let result = child.route_mouse_event_to(target, mouse, child_origin, viewport_clip);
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
        let area_clip = absolute_bounds.intersect(clip)?;
        if !area_clip.contains(point) {
            return None;
        }

        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        );
        if let Some(viewport_clip) = viewport.intersect(area_clip) {
            let child_origin = viewport.origin.offset(-self.delta.x, -self.delta.y);
            for child in self.children.iter().rev() {
                if let Some(target) = child.hit_test(point, child_origin, viewport_clip) {
                    return Some(target);
                }
            }
            if viewport_clip.contains(point) {
                return Some(self.id);
            }
        }

        if show_horizontal
            && self
                .horizontal_scrollbar_bounds(absolute_bounds, show_vertical)
                .intersect(area_clip)
                .is_some_and(|bounds| bounds.contains(point))
        {
            return Some(self.id);
        }
        if show_vertical
            && self
                .vertical_scrollbar_bounds(absolute_bounds, show_horizontal)
                .intersect(area_clip)
                .is_some_and(|bounds| bounds.contains(point))
        {
            return Some(self.id);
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
        let area_clip = absolute_bounds.intersect(clip)?;
        if !area_clip.contains(point) {
            return None;
        }

        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        );
        if let Some(viewport_clip) = viewport.intersect(area_clip) {
            let child_origin = viewport.origin.offset(-self.delta.x, -self.delta.y);
            for child in self.children.iter().rev() {
                if let Some(target) = child.focus_target_at(point, child_origin, viewport_clip) {
                    return Some(target);
                }
            }
            if viewport_clip.contains(point) {
                return Some(self.id);
            }
        }

        if show_horizontal
            && self
                .horizontal_scrollbar_bounds(absolute_bounds, show_vertical)
                .intersect(area_clip)
                .is_some_and(|bounds| bounds.contains(point))
        {
            return Some(self.id);
        }
        if show_vertical
            && self
                .vertical_scrollbar_bounds(absolute_bounds, show_horizontal)
                .intersect(area_clip)
                .is_some_and(|bounds| bounds.contains(point))
        {
            return Some(self.id);
        }

        self.first_focusable()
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
        let Some(area_clip) = absolute_bounds.intersect(clip) else {
            return;
        };

        let style = self.background_style.resolve();
        for y in absolute_bounds.top()..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    area_clip,
                );
            }
        }

        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        );
        if let Some(viewport_clip) = viewport.intersect(area_clip) {
            let child_origin = viewport.origin.offset(-self.delta.x, -self.delta.y);
            for child in &self.children {
                child.draw(
                    surface,
                    child_origin,
                    viewport_clip,
                    surface_origin,
                    focused,
                );
            }
        }

        if show_horizontal {
            self.horizontal_scrollbar.draw(
                surface,
                self.horizontal_scrollbar_bounds(absolute_bounds, show_vertical),
                area_clip,
                surface_origin,
            );
        }
        if show_vertical {
            self.vertical_scrollbar.draw(
                surface,
                self.vertical_scrollbar_bounds(absolute_bounds, show_horizontal),
                area_clip,
                surface_origin,
            );
        }
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let focused = focused?;
        if focused == self.id || !self.contains_id(focused) {
            return None;
        }
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let area_clip = absolute_bounds.intersect(clip)?;
        let (show_horizontal, show_vertical) = self.scrollbar_visibility();
        let viewport = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            absolute_bounds
                .size
                .width
                .saturating_sub(u16::from(show_vertical)),
            absolute_bounds
                .size
                .height
                .saturating_sub(u16::from(show_horizontal)),
        );
        let viewport_clip = viewport.intersect(area_clip)?;
        let child_origin = viewport.origin.offset(-self.delta.x, -self.delta.y);
        self.children.iter().find_map(|child| {
            child.text_cursor_position(child_origin, viewport_clip, Some(focused))
        })
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.find_button_by_role(role))
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.children
            .iter()
            .find_map(|child| child.role_for(target))
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.children.iter_mut().find_map(WidgetNode::first_invalid)
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.children
            .iter()
            .find_map(|child| child.feedback_for(target))
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id {
            return Some(self.help_ctx);
        }
        self.children
            .iter()
            .find_map(|child| child.help_ctx_for(target))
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
}

/// A scrolling text viewport with FV-style `Delta`/`Limit` state.
///
/// In Pascal, `TScroller` is the reusable ancestor that reacts to scrollbar
/// changes and keeps the visible origin (`Delta`) separate from the total
/// content extent (`Limit`). This first Rust version uses scrollable text as a
/// concrete payload, but it keeps the same state model so later owner-drawn or
/// editor-style scrollers can grow from the same runtime seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scroller {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    lines: Vec<String>,
    delta: Point,
    limit: Point,
    bind_horizontal_standard_scrollbar: bool,
    bind_vertical_standard_scrollbar: bool,
    style: Themed<Style>,
}

impl Scroller {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        let mut scroller = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            lines: Vec::new(),
            delta: Point::new(0, 0),
            limit: Point::new(0, 0),
            bind_horizontal_standard_scrollbar: false,
            bind_vertical_standard_scrollbar: false,
            style: Themed::new(theme.desktop_controls.static_text_style),
        };
        scroller.set_text(text);
        scroller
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
    pub const fn with_horizontal_standard_scrollbar(mut self) -> Self {
        self.bind_horizontal_standard_scrollbar = true;
        self
    }

    #[must_use]
    pub const fn with_vertical_standard_scrollbar(mut self) -> Self {
        self.bind_vertical_standard_scrollbar = true;
        self
    }

    #[must_use]
    pub const fn with_standard_scrollbars(mut self) -> Self {
        self.bind_horizontal_standard_scrollbar = true;
        self.bind_vertical_standard_scrollbar = true;
        self
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.lines = text.lines().map(str::to_owned).collect();
        if text.is_empty() {
            self.lines.push(String::new());
        } else if text.ends_with('\n') {
            self.lines.push(String::new());
        }
        self.recalculate_limit();
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.static_text_style);
    }

    pub(super) fn binds_standard_scrollbars(&self) -> bool {
        self.bind_horizontal_standard_scrollbar || self.bind_vertical_standard_scrollbar
    }

    pub(super) fn horizontal_scrollbar_params(&self) -> Option<(i32, i32, i32, i32, i32)> {
        self.bind_horizontal_standard_scrollbar.then(|| {
            (
                self.delta.x,
                0,
                self.max_delta_x(),
                (self.bounds.size.width.saturating_sub(1) as i32).max(1),
                1,
            )
        })
    }

    pub(super) fn vertical_scrollbar_params(&self) -> Option<(i32, i32, i32, i32, i32)> {
        self.bind_vertical_standard_scrollbar.then(|| {
            (
                self.delta.y,
                0,
                self.max_delta_y(),
                (self.bounds.size.height.saturating_sub(1) as i32).max(1),
                1,
            )
        })
    }

    pub(super) fn apply_standard_scrollbar_values(
        &mut self,
        horizontal: Option<i32>,
        vertical: Option<i32>,
    ) {
        let x = if self.bind_horizontal_standard_scrollbar {
            horizontal.unwrap_or(0)
        } else {
            self.delta.x
        };
        let y = if self.bind_vertical_standard_scrollbar {
            vertical.unwrap_or(0)
        } else {
            self.delta.y
        };
        self.scroll_to(x, y);
    }

    pub(super) fn resize_to_fit_content_area(&mut self, content_size: Size) {
        let available_width =
            (content_size.width as i32 - self.bounds.origin.x.max(0)).max(1) as u16;
        let available_height =
            (content_size.height as i32 - self.bounds.origin.y.max(0)).max(1) as u16;
        self.bounds.size = Size::new(available_width, available_height);
        self.recalculate_limit();
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        // `TScroller` itself primarily reacts to scrollbar notifications.
        // We keep direct key handling intentionally small here and leave most
        // keyboard scrolling to bound scrollbars or future concrete scrollers.
        match event {
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_by(0, -self.vertical_page_step());
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_by(0, self.vertical_page_step());
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_to(self.delta.x, 0);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_to(self.delta.x, self.max_delta_y());
                EventResult::handled()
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
            } if hit_bounds.contains(position) => EventResult::handled(),
            MouseEvent::ScrollUp { position } if hit_bounds.contains(position) => {
                let _ = self.scroll_by(0, -1);
                EventResult::handled()
            }
            MouseEvent::ScrollDown { position } if hit_bounds.contains(position) => {
                let _ = self.scroll_by(0, 1);
                EventResult::handled()
            }
            _ => EventResult::ignored(),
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

        for y in absolute_bounds.top()..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", self.style.resolve()),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let vertical_offset = self.delta.y.max(0) as usize;
        let horizontal_offset = self.delta.x.max(0) as usize;
        let visible_height = absolute_bounds.size.height as usize;
        let visible_width = absolute_bounds.size.width as usize;

        for (row, line) in self
            .lines
            .iter()
            .skip(vertical_offset)
            .take(visible_height)
            .enumerate()
        {
            let visible_text: String = line
                .chars()
                .skip(horizontal_offset)
                .take(visible_width)
                .collect();
            surface.write_text(
                Point::new(absolute_bounds.left(), absolute_bounds.top() + row as i32),
                &visible_text,
                self.style.resolve(),
                surface_origin,
                clipped_bounds,
            );
        }
    }

    pub(super) fn recalculate_limit(&mut self) {
        let max_width = self
            .lines
            .iter()
            .map(|line| line.chars().count() as i32)
            .max()
            .unwrap_or(0);
        self.limit = Point::new(max_width, self.lines.len() as i32);
        let _ = self.scroll_to(self.delta.x, self.delta.y);
    }

    pub(super) fn scroll_by(&mut self, dx: i32, dy: i32) -> bool {
        self.scroll_to(self.delta.x + dx, self.delta.y + dy)
    }

    pub(super) fn scroll_to(&mut self, x: i32, y: i32) -> bool {
        let clamped = Point::new(
            x.clamp(0, self.max_delta_x()),
            y.clamp(0, self.max_delta_y()),
        );
        if clamped == self.delta {
            return false;
        }
        self.delta = clamped;
        true
    }

    pub(super) fn max_delta_x(&self) -> i32 {
        (self.limit.x - self.bounds.size.width as i32).max(0)
    }

    pub(super) fn max_delta_y(&self) -> i32 {
        (self.limit.y - self.bounds.size.height as i32).max(0)
    }

    pub(super) fn vertical_page_step(&self) -> i32 {
        (self.bounds.size.height.saturating_sub(1) as i32).max(1)
    }
}

use crate::core::{
    AxisConstraints, Cell, CommandId, ControlThemeContext, ControlThemeSet, Event, KeyCode,
    KeyEvent, MeasureContext, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size,
    SizeConstraints, Style, Surface, Theme, ThemeMode,
};

use super::widget_node::child_index_containing;
use super::{
    EventResult, Feedback, HelpContext, NO_HELP_CONTEXT, Themed, WidgetId, WidgetNode,
    text::{draw_menu_text, marked_text_width, text_mnemonic},
};

/// One page definition inside a tabbed container.
#[derive(Debug, Clone)]
pub struct TabPage {
    pub(super) title: String,
    pub(super) shortcut: Option<char>,
    pub(super) disabled: bool,
    pub(super) default_focus: Option<WidgetId>,
    pub(super) children: Vec<WidgetNode>,
}

impl TabPage {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            shortcut: text_mnemonic(&title),
            title,
            disabled: false,
            default_focus: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_shortcut(mut self, shortcut: char) -> Self {
        self.shortcut = Some(shortcut.to_ascii_uppercase());
        self
    }

    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub const fn with_default_focus(mut self, target: WidgetId) -> Self {
        self.default_focus = Some(target);
        self
    }

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        self.children.push(child.into());
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
        self.push_child(child);
        self
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| child.contains_id(id))
    }

    fn focusable_contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| {
            let mut ids = Vec::new();
            child.collect_focusable_ids(&mut ids);
            ids.contains(&id)
        })
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.default_focus
            .filter(|target| self.focusable_contains_id(*target))
            .or_else(|| self.children.iter().find_map(WidgetNode::first_focusable))
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
    }
}

/// Header rendering variants for a tab control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRenderMode {
    Wide,
    Compact,
    Headless,
}

#[derive(Debug, Clone, Copy)]
struct TabHeaderLayout {
    left: i32,
    right: i32,
    text_x: i32,
    draw_left_edge: bool,
    draw_right_edge: bool,
}

/// FVision tabbed group container.
#[derive(Debug, Clone)]
pub struct Tab {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    pub(super) pages: Vec<TabPage>,
    active_page: usize,
    frame_style: Themed<Style>,
    content_style: Themed<Style>,
    inactive_tab_style: Themed<Style>,
    inactive_hotkey_style: Themed<Style>,
    active_tab_style: Themed<Style>,
    active_hotkey_style: Themed<Style>,
    disabled_tab_style: Themed<Style>,
    render_mode: TabRenderMode,
}

impl Tab {
    pub(super) const HEADER_HEIGHT: u16 = 3;

    pub(super) fn disabled_label_style(controls: ControlThemeSet) -> Style {
        let disabled = controls.cluster.disabled_style;
        Style {
            foreground: disabled.foreground,
            background: controls.static_text_style.background,
            bold: disabled.bold,
            underline: disabled.underline,
            reverse: disabled.reverse,
        }
    }

    #[must_use]
    pub(crate) fn new(id: WidgetId, bounds: Rect, pages: Vec<TabPage>) -> Self {
        let theme = Theme::default();
        let controls = theme.dialog_control_themes(PaletteFamily::Primary);
        let mut tab = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            pages,
            active_page: 0,
            frame_style: Themed::new(
                theme
                    .dialog_frame_theme(PaletteFamily::Primary)
                    .active_frame_style,
            ),
            content_style: Themed::new(controls.static_text_style),
            inactive_tab_style: Themed::new(controls.static_text_style),
            inactive_hotkey_style: Themed::new(controls.label.hotkey_style),
            active_tab_style: Themed::new(
                theme
                    .dialog_frame_theme(PaletteFamily::Primary)
                    .active_frame_style,
            ),
            active_hotkey_style: Themed::new(
                theme
                    .dialog_frame_theme(PaletteFamily::Primary)
                    .active_frame_style,
            ),
            disabled_tab_style: Themed::new(Self::disabled_label_style(controls)),
            render_mode: TabRenderMode::Wide,
        };
        tab.ensure_valid_active_page();
        tab.arrange_page_layouts();
        tab
    }

    /// Creates a retained tab control whose bounds are assigned by its parent layout.
    #[must_use]
    pub fn with_pages(id: WidgetId, pages: Vec<TabPage>) -> Self {
        Self::new(id, Rect::default(), pages)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    pub(super) fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.arrange_page_layouts();
    }

    pub(super) fn layout_constraints(&self, context: MeasureContext) -> SizeConstraints {
        let (horizontal_chrome, vertical_chrome) = match self.render_mode {
            TabRenderMode::Wide | TabRenderMode::Compact => (2, Self::HEADER_HEIGHT + 1),
            TabRenderMode::Headless => (0, 0),
        };
        let body_available = Size::new(
            context.available.width.saturating_sub(horizontal_chrome),
            context.available.height.saturating_sub(vertical_chrome),
        );
        let mut body = SizeConstraints::new(AxisConstraints::fixed(1), AxisConstraints::fixed(1));
        for page in &self.pages {
            for child in &page.children {
                if let Some(constraints) =
                    child.layout_root_constraints(MeasureContext::new(body_available))
                {
                    body.width.minimum = body.width.minimum.max(constraints.width.minimum);
                    body.width.preferred = body.width.preferred.max(constraints.width.preferred);
                    body.height.minimum = body.height.minimum.max(constraints.height.minimum);
                    body.height.preferred = body.height.preferred.max(constraints.height.preferred);
                }
            }
        }
        SizeConstraints::new(
            AxisConstraints::new(
                body.width.minimum.saturating_add(horizontal_chrome),
                body.width.preferred.saturating_add(horizontal_chrome),
                None,
            )
            .with_stretch(1),
            AxisConstraints::new(
                body.height.minimum.saturating_add(vertical_chrome),
                body.height.preferred.saturating_add(vertical_chrome),
                None,
            )
            .with_stretch(1),
        )
    }

    fn arrange_page_layouts(&mut self) {
        let size = match self.render_mode {
            TabRenderMode::Wide | TabRenderMode::Compact => crate::core::Size::new(
                self.bounds.size.width.saturating_sub(2),
                self.bounds
                    .size
                    .height
                    .saturating_sub(Self::HEADER_HEIGHT + 1),
            ),
            TabRenderMode::Headless => self.bounds.size,
        };
        let bounds = Rect::new(0, 0, size.width, size.height);
        for page in &mut self.pages {
            for child in &mut page.children {
                let _ = child.arrange_layout_root(bounds);
            }
        }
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
    pub const fn active_page(&self) -> usize {
        self.active_page
    }

    #[must_use]
    pub fn with_render_mode(mut self, render_mode: TabRenderMode) -> Self {
        self.render_mode = render_mode;
        self.arrange_page_layouts();
        self
    }

    /// Selects a page programmatically.
    ///
    /// Disabled pages and out-of-range indices are ignored. The returned id is
    /// the focus target the caller should activate after a successful switch.
    pub fn set_active_page(&mut self, index: usize) -> Option<WidgetId> {
        self.select_tab(index)
    }

    pub(super) fn can_activate_page(&self, index: usize) -> bool {
        self.pages.get(index).is_some_and(|page| !page.disabled)
    }

    pub(super) fn child_origin_and_clip(
        &self,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<(Point, Rect)> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped_bounds = absolute_bounds.intersect(clip)?;
        let (body_origin, body_size) = match self.render_mode {
            TabRenderMode::Wide | TabRenderMode::Compact => (
                absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32),
                (
                    self.bounds.size.width.saturating_sub(2),
                    self.bounds
                        .size
                        .height
                        .saturating_sub(Self::HEADER_HEIGHT + 1),
                ),
            ),
            TabRenderMode::Headless => (
                absolute_bounds.origin,
                (self.bounds.size.width, self.bounds.size.height),
            ),
        };
        let body_bounds = Rect::new(body_origin.x, body_origin.y, body_size.0, body_size.1);
        Some((body_origin, body_bounds.intersect(clipped_bounds)?))
    }

    fn tab_title_width(page: &TabPage) -> i32 {
        marked_text_width(&page.title) as i32
    }

    fn tab_slot_width(&self, index: usize) -> i32 {
        let title_width = Self::tab_title_width(&self.pages[index]);
        match self.render_mode {
            TabRenderMode::Wide => title_width + 4,
            TabRenderMode::Compact => {
                if index == self.active_page {
                    title_width + 2
                } else {
                    title_width + 1
                }
            }
            TabRenderMode::Headless => 0,
        }
    }

    fn tab_spacing_after(&self, _index: usize) -> i32 {
        match self.render_mode {
            TabRenderMode::Wide => 1,
            TabRenderMode::Compact | TabRenderMode::Headless => 0,
        }
    }

    fn tab_layouts(&self, left_edge: i32, right_limit: i32) -> Vec<TabHeaderLayout> {
        if self.render_mode == TabRenderMode::Headless {
            return Vec::new();
        }
        let mut layouts = Vec::with_capacity(self.pages.len());
        let mut header_x = left_edge;
        for (index, _page) in self.pages.iter().enumerate() {
            let width = self.tab_slot_width(index);
            let right = (header_x + width - 1).min(right_limit);
            let (draw_left_edge, draw_right_edge, text_x) = match self.render_mode {
                TabRenderMode::Wide => (true, true, header_x + 2),
                TabRenderMode::Compact => {
                    if index < self.active_page {
                        (true, false, header_x + 1)
                    } else if index == self.active_page {
                        (true, true, header_x + 1)
                    } else {
                        (false, true, header_x)
                    }
                }
                TabRenderMode::Headless => unreachable!("headless tabs have no header layouts"),
            };
            layouts.push(TabHeaderLayout {
                left: header_x,
                right,
                text_x,
                draw_left_edge,
                draw_right_edge,
            });
            header_x = right + 1 + self.tab_spacing_after(index);
            if header_x > right_limit {
                break;
            }
        }
        layouts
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
        let window_frame_style = match context {
            ControlThemeContext::Desktop => theme.window.active_frame_style,
            ControlThemeContext::Window(family) => {
                theme.window_frame_theme(family).active_frame_style
            }
            ControlThemeContext::Dialog(family) => {
                theme.dialog_frame_theme(family).active_frame_style
            }
        };
        self.frame_style.apply_theme(match context {
            ControlThemeContext::Desktop => theme.window.active_frame_style,
            ControlThemeContext::Window(_) => window_frame_style,
            ControlThemeContext::Dialog(_) => window_frame_style,
        });
        self.content_style.apply_theme(controls.static_text_style);
        self.inactive_tab_style
            .apply_theme(controls.static_text_style);
        self.inactive_hotkey_style
            .apply_theme(controls.label.hotkey_style);
        self.active_tab_style.apply_theme(match context {
            ControlThemeContext::Desktop => theme.window.active_frame_style,
            ControlThemeContext::Window(_) => window_frame_style,
            ControlThemeContext::Dialog(_) => window_frame_style,
        });
        self.active_hotkey_style
            .apply_theme(if theme.mode == ThemeMode::Monochrome {
                controls.label.hotkey_style
            } else {
                match context {
                    ControlThemeContext::Desktop => theme.window.active_frame_style,
                    ControlThemeContext::Window(_) => window_frame_style,
                    ControlThemeContext::Dialog(_) => window_frame_style,
                }
            });
        self.disabled_tab_style
            .apply_theme(Self::disabled_label_style(controls));

        for page in &mut self.pages {
            for child in &mut page.children {
                child.apply_theme_with_controls(theme, context, &controls);
            }
        }
    }

    pub(super) fn active_page_ref(&self) -> Option<&TabPage> {
        self.pages.get(self.active_page)
    }

    pub(super) fn active_page_mut(&mut self) -> Option<&mut TabPage> {
        self.pages.get_mut(self.active_page)
    }

    fn ensure_valid_active_page(&mut self) {
        if self.pages.is_empty() {
            self.active_page = 0;
            return;
        }
        if self.active_page >= self.pages.len() || self.pages[self.active_page].disabled {
            self.active_page = self
                .pages
                .iter()
                .position(|page| !page.disabled)
                .unwrap_or(0);
        }
    }

    fn select_tab(&mut self, index: usize) -> Option<WidgetId> {
        if index >= self.pages.len() || self.pages[index].disabled {
            return None;
        }
        self.active_page = index;
        self.active_page_ref()
            .and_then(TabPage::first_focusable)
            .or(Some(self.id))
    }

    fn switch_relative(&mut self, delta: i32) -> Option<WidgetId> {
        if self.pages.is_empty() {
            return None;
        }
        let selectable: Vec<usize> = self
            .pages
            .iter()
            .enumerate()
            .filter_map(|(index, page)| (!page.disabled).then_some(index))
            .collect();
        if selectable.is_empty() {
            return None;
        }
        let current_slot = selectable
            .iter()
            .position(|index| *index == self.active_page)
            .unwrap_or(0) as i32;
        let next_slot = (current_slot + delta).rem_euclid(selectable.len() as i32) as usize;
        self.select_tab(selectable[next_slot])
    }

    fn tab_shortcut_index(&self, key: KeyEvent) -> Option<usize> {
        if self.render_mode == TabRenderMode::Headless {
            return None;
        }
        if !key.modifiers.alt {
            return None;
        }
        let KeyCode::Char(ch) = key.code else {
            return None;
        };
        let upper = ch.to_ascii_uppercase();
        self.pages
            .iter()
            .enumerate()
            .find(|(_, page)| !page.disabled && page.shortcut == Some(upper))
            .map(|(index, _)| index)
    }

    pub(super) fn tab_index_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<usize> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if self.render_mode == TabRenderMode::Headless {
            return None;
        }
        if !clipped.contains(point) {
            return None;
        }
        if point.y < absolute_bounds.top() || point.y > absolute_bounds.top() + 1 {
            return None;
        }
        let local = Point::new(
            point.x - absolute_bounds.left(),
            point.y - absolute_bounds.top(),
        );
        for (index, layout) in self
            .tab_layouts(0, self.bounds.size.width as i32 - 2)
            .iter()
            .enumerate()
        {
            if local.x >= layout.left && local.x <= layout.right {
                return Some(index);
            }
        }
        None
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id || self.pages.iter().any(|page| page.contains_id(id))
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.active_page_ref()
            .and_then(TabPage::first_focusable)
            .or_else(|| self.active_page_ref().map(|_| self.id))
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        if let Some(page) = self.active_page_ref() {
            let start_len = ids.len();
            page.collect_focusable_ids(ids);
            if ids.len() == start_len {
                ids.push(self.id);
            }
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if let Event::Key(key) = event {
            if let Some(index) = self.tab_shortcut_index(*key)
                && index < self.pages.len()
                && !self.pages[index].disabled
            {
                return self
                    .select_tab(index)
                    .map_or_else(EventResult::handled, |focus| {
                        EventResult::handled()
                            .with_focus(focus)
                            .with_damage(self.id)
                    });
            }
            match key.code {
                KeyCode::PageUp
                    if self.render_mode != TabRenderMode::Headless
                        && key.modifiers.control
                        && self.pages.iter().any(|page| !page.disabled) =>
                {
                    return self
                        .switch_relative(-1)
                        .map_or_else(EventResult::handled, |focus| {
                            EventResult::handled()
                                .with_focus(focus)
                                .with_damage(self.id)
                        });
                }
                KeyCode::PageDown
                    if self.render_mode != TabRenderMode::Headless
                        && key.modifiers.control
                        && self.pages.iter().any(|page| !page.disabled) =>
                {
                    return self
                        .switch_relative(1)
                        .map_or_else(EventResult::handled, |focus| {
                            EventResult::handled()
                                .with_focus(focus)
                                .with_damage(self.id)
                        });
                }
                _ => {}
            }
        }

        if target == self.id {
            return EventResult::ignored();
        }

        let Some(page) = self.active_page_mut() else {
            return EventResult::ignored();
        };
        let Some(index) = child_index_containing(&page.children, target) else {
            return EventResult::ignored();
        };
        page.children[index].route_event_to(target, event)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if target == self.id {
            return EventResult::ignored();
        }
        let Some(page) = self.active_page_mut() else {
            return EventResult::ignored();
        };
        let Some(index) = child_index_containing(&page.children, target) else {
            return EventResult::ignored();
        };
        page.children[index].route_command_to(target, command, clipboard)
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if target == self.id {
            return None;
        }
        let page = self.active_page_ref()?;
        let index = child_index_containing(&page.children, target)?;
        page.children[index].command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if target == self.id {
            if let MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } = mouse
                && let Some(index) = self.tab_index_at(position, parent_origin, clip)
                && index < self.pages.len()
                && !self.pages[index].disabled
            {
                return self
                    .select_tab(index)
                    .map_or_else(EventResult::handled, |focus| {
                        EventResult::handled()
                            .with_focus(focus)
                            .with_damage(self.id)
                    });
            }
            return EventResult::ignored();
        }

        let Some((body_origin, body_clip)) = self.child_origin_and_clip(parent_origin, clip) else {
            return EventResult::ignored();
        };

        let Some(page) = self.active_page_mut() else {
            return EventResult::ignored();
        };
        let Some(index) = child_index_containing(&page.children, target) else {
            return EventResult::ignored();
        };
        page.children[index].route_mouse_event_to(target, mouse, body_origin, body_clip)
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

        if self.tab_index_at(point, parent_origin, clip).is_some() {
            return Some(self.id);
        }

        let (body_origin, body_clip) = self.child_origin_and_clip(parent_origin, clipped)?;
        if let Some(page) = self.active_page_ref() {
            for child in page.children.iter().rev() {
                if let Some(target) = child.hit_test(point, body_origin, body_clip) {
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

        if self.tab_index_at(point, parent_origin, clip).is_some() {
            return self
                .tab_index_at(point, parent_origin, clip)
                .and_then(|index| self.pages.get(index))
                .and_then(TabPage::first_focusable);
        }

        let (body_origin, body_clip) = self.child_origin_and_clip(parent_origin, clipped)?;
        if let Some(page) = self.active_page_ref() {
            for child in page.children.iter().rev() {
                if let Some(target) = child.focus_target_at(point, body_origin, body_clip) {
                    return Some(target);
                }
            }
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
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let frame_style = self.frame_style.resolve();
        let content_style = self.content_style.resolve();

        if self.render_mode == TabRenderMode::Headless {
            for y in absolute_bounds.top()..absolute_bounds.bottom() {
                for x in absolute_bounds.left()..absolute_bounds.right() {
                    let _ = surface.write_cell(
                        Point::new(x, y),
                        Cell::new(" ", content_style),
                        surface_origin,
                        clipped_bounds,
                    );
                }
            }
            if let Some((body_origin, body_clip)) =
                self.child_origin_and_clip(parent_origin, clipped_bounds)
                && let Some(page) = self.active_page_ref()
            {
                for child in &page.children {
                    child.draw(surface, body_origin, body_clip, surface_origin, focused);
                }
            }
            return;
        }

        for y in absolute_bounds.top() + Self::HEADER_HEIGHT as i32..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", content_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let top_y = absolute_bounds.top() + Self::HEADER_HEIGHT as i32 - 1;
        for x in absolute_bounds.left() + 1..absolute_bounds.right() - 1 {
            let _ = surface.write_cell(
                Point::new(x, top_y),
                Cell::new("─", frame_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.left(), top_y),
            Cell::new("┌", frame_style),
            surface_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right() - 1, top_y),
            Cell::new("┐", frame_style),
            surface_origin,
            clipped_bounds,
        );
        for y in top_y + 1..absolute_bounds.bottom() - 1 {
            let _ = surface.write_cell(
                Point::new(absolute_bounds.left(), y),
                Cell::new("│", frame_style),
                surface_origin,
                clipped_bounds,
            );
            let _ = surface.write_cell(
                Point::new(absolute_bounds.right() - 1, y),
                Cell::new("│", frame_style),
                surface_origin,
                clipped_bounds,
            );
        }
        for x in absolute_bounds.left() + 1..absolute_bounds.right() - 1 {
            let _ = surface.write_cell(
                Point::new(x, absolute_bounds.bottom() - 1),
                Cell::new("─", frame_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.left(), absolute_bounds.bottom() - 1),
            Cell::new("└", frame_style),
            surface_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right() - 1, absolute_bounds.bottom() - 1),
            Cell::new("┘", frame_style),
            surface_origin,
            clipped_bounds,
        );

        let layouts = self.tab_layouts(absolute_bounds.left(), absolute_bounds.right() - 2);
        for (index, page) in self.pages.iter().enumerate() {
            let Some(layout) = layouts.get(index) else {
                break;
            };
            let (tab_style, hotkey_style) = if page.disabled {
                (
                    self.disabled_tab_style.resolve(),
                    self.disabled_tab_style.resolve(),
                )
            } else if index == self.active_page {
                (
                    self.active_tab_style.resolve(),
                    self.active_hotkey_style.resolve(),
                )
            } else {
                (
                    self.inactive_tab_style.resolve(),
                    self.inactive_hotkey_style.resolve(),
                )
            };
            let left = layout.left;
            let right = layout.right;
            let top = absolute_bounds.top();
            let mid = absolute_bounds.top() + 1;

            for x in left..=right {
                let _ = surface.write_cell(
                    Point::new(x, top),
                    Cell::new("─", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_left_edge {
                let _ = surface.write_cell(
                    Point::new(left, top),
                    Cell::new("┌", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_right_edge {
                let _ = surface.write_cell(
                    Point::new(right, top),
                    Cell::new("┐", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            for x in left..=right {
                let _ = surface.write_cell(
                    Point::new(x, mid),
                    Cell::new(" ", tab_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_left_edge {
                let _ = surface.write_cell(
                    Point::new(left, mid),
                    Cell::new("│", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_right_edge {
                let _ = surface.write_cell(
                    Point::new(right, mid),
                    Cell::new("│", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            draw_menu_text(
                surface,
                Point::new(layout.text_x, mid),
                &page.title,
                tab_style,
                hotkey_style,
                surface_origin,
                clipped_bounds,
            );
            if index == self.active_page {
                let left_gap_glyph = if left == absolute_bounds.left() {
                    "│"
                } else {
                    "┘"
                };
                let _ = surface.write_cell(
                    Point::new(left, top_y),
                    Cell::new(left_gap_glyph, frame_style),
                    surface_origin,
                    clipped_bounds,
                );
                for x in left + 1..right {
                    let _ = surface.write_cell(
                        Point::new(x, top_y),
                        Cell::new(" ", content_style),
                        surface_origin,
                        clipped_bounds,
                    );
                }
                let _ = surface.write_cell(
                    Point::new(right, top_y),
                    Cell::new("└", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let Some((body_origin, body_clip)) =
            self.child_origin_and_clip(parent_origin, clipped_bounds)
        else {
            return;
        };

        if let Some(page) = self.active_page_ref() {
            for child in &page.children {
                child.draw(surface, body_origin, body_clip, surface_origin, focused);
            }
        }
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        for page in &mut self.pages {
            for child in &mut page.children {
                child.apply_focus_change(previous, current);
            }
        }
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.active_page_mut()?
            .children
            .iter_mut()
            .find_map(WidgetNode::first_invalid)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id {
            return Some(self.help_ctx);
        }
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.help_ctx_for(target))
            .or(Some(self.help_ctx))
    }

    pub(super) fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.label_hotkey_target(key))
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.button_hotkey_target(key))
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.feedback_for(target))
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped_bounds = absolute_bounds.intersect(clip)?;
        let body_origin = absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds
                .size
                .height
                .saturating_sub(Self::HEADER_HEIGHT + 1),
        );
        let body_clip = body_bounds.intersect(clipped_bounds)?;
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.text_cursor_position(body_origin, body_clip, focused))
    }
}

use crate::core::{
    AxisSizePolicy, AxisSizeTarget, CM_CLOSE, CM_HIDE, CM_NEXT, CM_PREV, CM_RESIZE, CM_ZOOM, Cell,
    CommandId, ControlThemeContext, ControlThemeSet, Event, FrameGlyphs, KeyCode, KeyEvent,
    LayoutInsets, Modifiers, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Style,
    Surface, Theme,
};

use super::commands::is_window_shell_command;
use super::events::{EventResult, Feedback};
use super::identity::{ButtonRole, HC_NO_CONTEXT, HelpContext, WidgetId};
use super::scrollbar::{ScrollBarOrientation, StandardScrollBar, StandardScrollBarOptions};
use super::visuals::{
    DragInteraction, FrameVisualState, Themed, clamp_dialog_origin, clamp_window_origin,
    write_shadow_overlay,
};
use super::widget_node::child_index_containing;
use super::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, SHADOW_OFFSET_X, SHADOW_OFFSET_Y, WidgetNode};

/// A top-level framed region that can host other widgets.
///
/// This is the Rust starting point for the `TWindow` family in Free Vision.
#[derive(Debug, Clone)]
pub struct Window {
    pub(super) id: WidgetId,
    pub(super) title: String,
    pub(super) bounds: Rect,
    pub(super) desktop_bounds: Rect,
    pub(super) help_ctx: HelpContext,
    pub(super) palette_family: PaletteFamily,
    pub(super) control_theme_override: Option<ControlThemeSet>,
    pub(super) active_frame_style: Themed<Style>,
    pub(super) inactive_frame_style: Themed<Style>,
    pub(super) dragging_frame_style: Themed<Style>,
    pub(super) active_icon_style: Themed<Style>,
    pub(super) inactive_icon_style: Themed<Style>,
    pub(super) dragging_icon_style: Themed<Style>,
    pub(super) timed_icon_style: Themed<Style>,
    pub(super) active_title_style: Themed<Style>,
    pub(super) inactive_title_style: Themed<Style>,
    pub(super) dragging_title_style: Themed<Style>,
    pub(super) active_content_style: Themed<Style>,
    pub(super) inactive_content_style: Themed<Style>,
    pub(super) dragging_content_style: Themed<Style>,
    pub(super) shadow_style: Themed<Style>,
    pub(super) active_glyphs: Themed<FrameGlyphs>,
    pub(super) inactive_glyphs: Themed<FrameGlyphs>,
    pub(super) dragging_glyphs: Themed<FrameGlyphs>,
    pub(super) has_shadow: Themed<bool>,
    pub(super) hidden: bool,
    pub(super) is_dragging: bool,
    pub(super) drag_interaction: Option<DragInteraction>,
    pub(super) close_pressed: bool,
    pub(super) zoom_pressed: bool,
    pub(super) show_close: bool,
    pub(super) show_zoom: bool,
    pub(super) show_grow: bool,
    pub(super) number: u16,
    pub(super) zoom_rect: Option<Rect>,
    pub(super) horizontal_scrollbar: Option<StandardScrollBar>,
    pub(super) vertical_scrollbar: Option<StandardScrollBar>,
    pub(super) children: Vec<WidgetNode>,
    responsive_width: Option<AxisSizePolicy>,
    responsive_height: Option<AxisSizePolicy>,
    viewport_margin: LayoutInsets,
    requested_size: Option<Size>,
}

impl Window {
    pub(super) const fn command_enabled_here(&self, command: CommandId) -> bool {
        match command {
            CM_CLOSE => self.show_close,
            CM_HIDE => !self.hidden,
            CM_ZOOM => self.show_zoom,
            CM_RESIZE => !self.hidden,
            CM_NEXT | CM_PREV => true,
            _ => false,
        }
    }

    #[must_use]
    pub(crate) fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            title: title.into(),
            bounds,
            desktop_bounds: bounds,
            help_ctx: HC_NO_CONTEXT,
            palette_family: PaletteFamily::Primary,
            control_theme_override: None,
            active_frame_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .active_frame_style,
            ),
            inactive_frame_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .inactive_frame_style,
            ),
            dragging_frame_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .dragging_frame_style,
            ),
            active_icon_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .active_icon_style,
            ),
            inactive_icon_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .inactive_icon_style,
            ),
            dragging_icon_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .dragging_icon_style,
            ),
            timed_icon_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .timed_icon_style,
            ),
            active_title_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .active_title_style,
            ),
            inactive_title_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .inactive_title_style,
            ),
            dragging_title_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .dragging_title_style,
            ),
            active_content_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .active_content_style,
            ),
            inactive_content_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .inactive_content_style,
            ),
            dragging_content_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .dragging_content_style,
            ),
            shadow_style: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .shadow_style,
            ),
            active_glyphs: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .active_glyphs,
            ),
            inactive_glyphs: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .inactive_glyphs,
            ),
            dragging_glyphs: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .dragging_glyphs,
            ),
            has_shadow: Themed::new(
                theme
                    .window_frame_theme(PaletteFamily::Primary)
                    .shadows_enabled,
            ),
            hidden: false,
            is_dragging: false,
            drag_interaction: None,
            close_pressed: false,
            zoom_pressed: false,
            show_close: true,
            show_zoom: true,
            show_grow: true,
            number: 0,
            zoom_rect: None,
            horizontal_scrollbar: None,
            vertical_scrollbar: None,
            children: Vec::new(),
            responsive_width: None,
            responsive_height: None,
            viewport_margin: LayoutInsets::ZERO,
            requested_size: None,
        }
    }

    /// Creates a retained content-sized window that responds to root resize.
    #[must_use]
    pub fn responsive(id: WidgetId, title: impl Into<String>) -> Self {
        let mut window = Self::new(id, title, Rect::new(0, 0, 1, 1));
        window.responsive_width = Some(AxisSizePolicy::default());
        window.responsive_height = Some(AxisSizePolicy::default());
        window.viewport_margin = LayoutInsets::all(1);
        window
    }

    #[must_use]
    pub const fn with_width_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.responsive_width = Some(policy);
        self
    }

    #[must_use]
    pub const fn with_height_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.responsive_height = Some(policy);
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
        self.show_grow = resizable;
        self
    }

    #[must_use]
    pub const fn width_policy(&self) -> Option<AxisSizePolicy> {
        self.responsive_width
    }

    #[must_use]
    pub const fn height_policy(&self) -> Option<AxisSizePolicy> {
        self.responsive_height
    }

    #[must_use]
    pub const fn viewport_margin(&self) -> LayoutInsets {
        self.viewport_margin
    }

    #[must_use]
    pub(super) const fn is_responsive(&self) -> bool {
        self.responsive_width.is_some() && self.responsive_height.is_some()
    }

    pub fn reset_requested_size(&mut self) {
        self.requested_size = None;
        self.resolve_within(self.desktop_bounds);
    }

    pub fn resolve_within(&mut self, desktop_bounds: Rect) {
        self.desktop_bounds = desktop_bounds;
        let (Some(authored_width), Some(authored_height)) =
            (self.responsive_width, self.responsive_height)
        else {
            self.keep_grabbable_within(desktop_bounds);
            return;
        };
        let physical_width = desktop_bounds
            .size
            .width
            .saturating_sub(self.viewport_margin.horizontal());
        let physical_height = desktop_bounds
            .size
            .height
            .saturating_sub(self.viewport_margin.vertical());
        let content = self
            .layout_content_constraints(Size::new(physical_width, physical_height))
            .map_or(self.content_size(), |constraints| {
                constraints.preferred_size()
            });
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
        let x = desktop_bounds.left()
            + i32::from(self.viewport_margin.left)
            + i32::from(physical_width.saturating_sub(width) / 2);
        let y = desktop_bounds.top()
            + i32::from(self.viewport_margin.top)
            + i32::from(physical_height.saturating_sub(height) / 2);
        self.locate(Rect::new(x, y, width, height));
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub(super) fn set_title(&mut self, title: impl Into<String>) -> bool {
        let title = title.into();
        if self.title == title {
            return false;
        }
        self.title = title;
        true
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
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn hide(&mut self) -> bool {
        if self.hidden {
            return false;
        }
        self.hidden = true;
        self.finish_drag();
        self.close_pressed = false;
        self.zoom_pressed = false;
        true
    }

    pub fn show(&mut self) -> bool {
        if !self.hidden {
            return false;
        }
        self.hidden = false;
        true
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn with_number(mut self, number: u16) -> Self {
        self.number = number;
        self
    }

    #[must_use]
    pub const fn number(&self) -> u16 {
        self.number
    }

    pub(super) fn set_desktop_bounds(&mut self, desktop_bounds: Rect) {
        self.desktop_bounds = desktop_bounds;
    }

    pub(super) fn locate(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.zoom_rect = None;
        self.finish_drag();
        self.sync_standard_scrollbar_bindings();
    }

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        self.children.push(child.into());
        self.sync_standard_scrollbar_bindings();
    }

    #[must_use]
    pub fn with_child(mut self, child: impl Into<WidgetNode>) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_shadow(mut self, has_shadow: bool) -> Self {
        self.has_shadow.set_override(has_shadow);
        self
    }

    #[must_use]
    pub fn with_standard_scrollbar(mut self, options: StandardScrollBarOptions) -> Self {
        self.set_standard_scrollbar(options);
        self
    }

    #[must_use]
    pub fn with_active_frame_style(mut self, style: Style) -> Self {
        self.active_frame_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_inactive_frame_style(mut self, style: Style) -> Self {
        self.inactive_frame_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_custom_frame_theme(mut self, theme: crate::core::FrameTheme) -> Self {
        self.active_frame_style
            .set_override(theme.active_frame_style);
        self.inactive_frame_style
            .set_override(theme.inactive_frame_style);
        self.dragging_frame_style
            .set_override(theme.dragging_frame_style);
        self.active_icon_style.set_override(theme.active_icon_style);
        self.inactive_icon_style
            .set_override(theme.inactive_icon_style);
        self.dragging_icon_style
            .set_override(theme.dragging_icon_style);
        self.timed_icon_style.set_override(theme.timed_icon_style);
        self.active_title_style
            .set_override(theme.active_title_style);
        self.inactive_title_style
            .set_override(theme.inactive_title_style);
        self.dragging_title_style
            .set_override(theme.dragging_title_style);
        self.active_content_style
            .set_override(theme.active_content_style);
        self.inactive_content_style
            .set_override(theme.inactive_content_style);
        self.dragging_content_style
            .set_override(theme.dragging_content_style);
        self.shadow_style.set_override(theme.shadow_style);
        self.active_glyphs.set_override(theme.active_glyphs);
        self.inactive_glyphs.set_override(theme.inactive_glyphs);
        self.dragging_glyphs.set_override(theme.dragging_glyphs);
        self.has_shadow.set_override(theme.shadows_enabled);
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.palette_family = family;
        self
    }

    #[must_use]
    pub const fn with_custom_control_theme(mut self, controls: ControlThemeSet) -> Self {
        self.control_theme_override = Some(controls);
        self
    }

    pub fn set_standard_scrollbar(&mut self, options: StandardScrollBarOptions) {
        let scrollbar = StandardScrollBar::new(
            options,
            &Theme::default(),
            ControlThemeContext::Window(self.palette_family),
        );
        match options.orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_scrollbar = Some(scrollbar),
            ScrollBarOrientation::Vertical => self.vertical_scrollbar = Some(scrollbar),
        }
        self.sync_standard_scrollbar_bindings();
    }

    pub fn set_scrollbar_params(
        &mut self,
        orientation: ScrollBarOrientation,
        value: i32,
        min: i32,
        max: i32,
        page_step: i32,
        arrow_step: i32,
    ) {
        let target = match orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_scrollbar.as_mut(),
            ScrollBarOrientation::Vertical => self.vertical_scrollbar.as_mut(),
        };
        if let Some(scrollbar) = target {
            scrollbar.set_params(value, min, max, page_step, arrow_step);
        }
        self.sync_bound_scroller_from_standard_scrollbars();
    }

    pub(super) fn apply_frame_theme(&mut self, theme: &crate::core::FrameTheme) {
        self.active_frame_style
            .apply_theme(theme.active_frame_style);
        self.inactive_frame_style
            .apply_theme(theme.inactive_frame_style);
        self.dragging_frame_style
            .apply_theme(theme.dragging_frame_style);
        self.active_icon_style.apply_theme(theme.active_icon_style);
        self.inactive_icon_style
            .apply_theme(theme.inactive_icon_style);
        self.dragging_icon_style
            .apply_theme(theme.dragging_icon_style);
        self.timed_icon_style.apply_theme(theme.timed_icon_style);
        self.active_title_style
            .apply_theme(theme.active_title_style);
        self.inactive_title_style
            .apply_theme(theme.inactive_title_style);
        self.dragging_title_style
            .apply_theme(theme.dragging_title_style);
        self.active_content_style
            .apply_theme(theme.active_content_style);
        self.inactive_content_style
            .apply_theme(theme.inactive_content_style);
        self.dragging_content_style
            .apply_theme(theme.dragging_content_style);
        self.shadow_style.apply_theme(theme.shadow_style);
        self.active_glyphs.apply_theme(theme.active_glyphs);
        self.inactive_glyphs.apply_theme(theme.inactive_glyphs);
        self.dragging_glyphs.apply_theme(theme.dragging_glyphs);
        self.has_shadow.apply_theme(theme.shadows_enabled);
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.apply_frame_theme(&theme.window_frame_theme(self.palette_family));
        let controls = self
            .control_theme_override
            .unwrap_or(theme.window_control_themes(self.palette_family));
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar
                .apply_theme_in_context(theme, ControlThemeContext::Window(self.palette_family));
        }
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar
                .apply_theme_in_context(theme, ControlThemeContext::Window(self.palette_family));
        }
        for child in &mut self.children {
            child.apply_theme_with_controls(
                theme,
                ControlThemeContext::Window(self.palette_family),
                &controls,
            );
        }
        self.sync_standard_scrollbar_bindings();
    }

    pub(super) fn keep_grabbable_within(&mut self, desktop_bounds: Rect) {
        self.desktop_bounds = desktop_bounds;
        self.bounds.origin = clamp_window_origin(self.bounds, desktop_bounds);
    }

    pub(super) fn clamp_origin(&self, bounds: Rect) -> Point {
        clamp_dialog_origin(bounds, self.desktop_bounds)
    }

    pub(super) fn clamp_size(
        &self,
        origin: Point,
        requested: crate::core::Size,
    ) -> crate::core::Size {
        let available_width = (self.desktop_bounds.right() - origin.x).max(1) as u16;
        let available_height = (self.desktop_bounds.bottom() - origin.y).max(1) as u16;
        let min_width = MIN_WINDOW_WIDTH.min(available_width);
        let min_height = MIN_WINDOW_HEIGHT.min(available_height);

        crate::core::Size::new(
            requested.width.clamp(min_width, available_width),
            requested.height.clamp(min_height, available_height),
        )
    }

    pub(super) fn content_size(&self) -> crate::core::Size {
        crate::core::Size::new(
            self.bounds.size.width.saturating_sub(2),
            self.bounds.size.height.saturating_sub(2),
        )
    }

    pub(super) fn layout_content_constraints(
        &self,
        available: crate::core::Size,
    ) -> Option<crate::core::SizeConstraints> {
        self.children.iter().find_map(|child| {
            child.layout_root_constraints(crate::core::MeasureContext::new(available))
        })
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
        if let Event::Key(key) = event {
            let drag_result = self.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                return drag_result;
            }

            if self
                .horizontal_scrollbar
                .as_mut()
                .is_some_and(|scrollbar| scrollbar.handle_key(*key))
                || self
                    .vertical_scrollbar
                    .as_mut()
                    .is_some_and(|scrollbar| scrollbar.handle_key(*key))
            {
                self.sync_bound_scroller_from_standard_scrollbars();
                return EventResult::handled();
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
                self.begin_keyboard_drag();
                return EventResult::handled();
            }
        }

        if target == self.id {
            return EventResult::ignored();
        }

        let Some(index) = child_index_containing(&self.children, target) else {
            return EventResult::ignored();
        };
        let result = self.children[index].route_event_to(target, event);
        if result.is_handled() {
            self.sync_standard_scrollbar_bindings();
        }
        result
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

        let Some(index) = child_index_containing(&self.children, target) else {
            return EventResult::ignored();
        };
        let result = self.children[index].route_command_to(target, command, clipboard);
        if result.is_handled() {
            self.sync_standard_scrollbar_bindings();
        }
        result
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if is_window_shell_command(command) {
            return (target == self.id || child_index_containing(&self.children, target).is_some())
                .then_some(self.command_enabled_here(command));
        }
        if target == self.id {
            return None;
        }

        let index = child_index_containing(&self.children, target)?;
        self.children[index].command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        if target == self.id {
            return self.handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return EventResult::ignored();
        };

        let Some(index) = child_index_containing(&self.children, target) else {
            return EventResult::ignored();
        };
        self.children[index].route_mouse_event_to(target, mouse, content_origin, content_clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip);

        if let Some(content_clip) = content_clip {
            for child in self.children.iter().rev() {
                if let Some(target) = child.hit_test(point, content_origin, content_clip) {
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
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip);

        if let Some(content_clip) = content_clip {
            for child in self.children.iter().rev() {
                if let Some(target) = child.focus_target_at(point, content_origin, content_clip) {
                    return Some(target);
                }
            }
        }

        self.first_focusable()
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(WidgetNode::first_focusable)
            .or(Some(self.id))
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| child.contains_id(id))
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
        if self.id == target {
            return Some(self.help_ctx);
        }

        let child_ctx = self
            .children
            .iter()
            .find_map(|child| child.help_ctx_for(target))?;
        if child_ctx == HC_NO_CONTEXT {
            Some(self.help_ctx)
        } else {
            Some(child_ctx)
        }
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

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id == target {
            self.close_pressed = false;
            self.zoom_pressed = false;
            self.finish_drag();
            return true;
        }

        for child in &mut self.children {
            if child.cancel_pointer_interaction(target) {
                return true;
            }
        }

        false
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
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return;
        };

        let frame_state = self.frame_visual_state(focused);
        let frame_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_frame_style.resolve(),
            FrameVisualState::Active => self.active_frame_style.resolve(),
            FrameVisualState::Dragging => self.dragging_frame_style.resolve(),
        };
        let icon_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_icon_style.resolve(),
            FrameVisualState::Active => self.active_icon_style.resolve(),
            FrameVisualState::Dragging => self.dragging_icon_style.resolve(),
        };
        let title_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_title_style.resolve(),
            FrameVisualState::Active => self.active_title_style.resolve(),
            FrameVisualState::Dragging => self.dragging_title_style.resolve(),
        };
        let content_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_content_style.resolve(),
            FrameVisualState::Active => self.active_content_style.resolve(),
            FrameVisualState::Dragging => self.dragging_content_style.resolve(),
        };
        let glyphs = match frame_state {
            FrameVisualState::Inactive => self.inactive_glyphs.resolve(),
            FrameVisualState::Active => self.active_glyphs.resolve(),
            FrameVisualState::Dragging => self.dragging_glyphs.resolve(),
        };

        if self.has_shadow.resolve() {
            self.draw_shadow(surface, absolute_bounds, clip, surface_origin);
        }
        self.draw_frame(
            surface,
            absolute_bounds,
            window_clip,
            surface_origin,
            frame_style,
            icon_style,
            title_style,
            glyphs,
            frame_state != FrameVisualState::Inactive,
        );

        // Child coordinates are relative to the inner content area, not the
        // outer frame, so widgets do not need to care about border thickness.
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.draw_content_background(
            surface,
            content_bounds,
            content_clip,
            surface_origin,
            content_style,
        );

        let show_default_button_visuals =
            focused.and_then(|target| self.role_for(target)).is_none();
        for child in &self.children {
            child.draw_with_default_button_visuals(
                surface,
                content_origin,
                content_clip,
                surface_origin,
                focused,
                show_default_button_visuals,
            );
        }
    }

    pub(super) fn contains_focus(&self, focused: Option<WidgetId>) -> bool {
        let Some(focused) = focused else {
            return false;
        };

        focused == self.id || self.children.iter().any(|child| child.contains_id(focused))
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;

        self.children
            .iter()
            .find_map(|child| child.text_cursor_position(content_origin, content_clip, focused))
    }

    pub(super) fn frame_visual_state(&self, focused: Option<WidgetId>) -> FrameVisualState {
        if self.is_dragging {
            FrameVisualState::Dragging
        } else if self.contains_focus(focused) {
            FrameVisualState::Active
        } else {
            FrameVisualState::Inactive
        }
    }

    pub(super) fn draw_shadow(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
    ) {
        // Turbo Vision shadows affect cells outside the window proper. We keep
        // that idea here so later shadow refinement can stay compatible with
        // the Pascal rendering model instead of being bolted on afterwards.
        let vertical_shadow_x = bounds.right();
        let vertical_shadow_top = bounds.top() + SHADOW_OFFSET_Y;
        let vertical_shadow_bottom = bounds.bottom() + SHADOW_OFFSET_Y;

        for y in vertical_shadow_top..vertical_shadow_bottom {
            for x in vertical_shadow_x..(vertical_shadow_x + SHADOW_OFFSET_X) {
                write_shadow_overlay(
                    surface,
                    Point::new(x, y),
                    self.shadow_style.resolve(),
                    surface_origin,
                    clip,
                );
            }
        }

        let horizontal_shadow_y = bounds.bottom();
        for y in horizontal_shadow_y..(horizontal_shadow_y + SHADOW_OFFSET_Y) {
            for x in (bounds.left() + SHADOW_OFFSET_X)..(bounds.right() + SHADOW_OFFSET_X) {
                write_shadow_overlay(
                    surface,
                    Point::new(x, y),
                    self.shadow_style.resolve(),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    pub(super) fn draw_content_background(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        // The client area is a real painted surface in Free Vision, not just
        // “whatever cells happen to remain after drawing the frame”.
        for y in bounds.top()..bounds.bottom() {
            for x in bounds.left()..bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_frame(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        frame_style: Style,
        icon_style: Style,
        title_style: Style,
        glyphs: FrameGlyphs,
        show_active_controls: bool,
    ) {
        if bounds.size.width < 2 || bounds.size.height < 2 {
            return;
        }

        let left = bounds.left();
        let right = bounds.right() - 1;
        let top = bounds.top();
        let bottom = bounds.bottom() - 1;

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), frame_style),
            surface_origin,
            clip,
        );

        for x in (left + 1)..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }

        for y in (top + 1)..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }

        if show_active_controls {
            self.draw_border_controls(
                surface,
                bounds,
                clip,
                surface_origin,
                frame_style,
                icon_style,
                glyphs,
            );
        }
        self.draw_title(surface, bounds, clip, surface_origin, title_style);
        self.draw_window_number(surface, bounds, clip, surface_origin, frame_style);
        self.draw_standard_scrollbars(surface, bounds, clip, surface_origin);

        if self.show_grow && show_active_controls {
            // FV overlays the last two bottom-row cells with a highlighted
            // single-line grow mark (`─┘` in CP437 terms), replacing the
            // double-line corner instead of drawing a separate ornament.
            let _ = surface.write_cell(
                Point::new(right - 1, bottom),
                Cell::new(glyphs.grow_left.to_string(), icon_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, bottom),
                Cell::new(glyphs.grow_right.to_string(), icon_style),
                surface_origin,
                clip,
            );
        }
    }

    pub(super) fn draw_standard_scrollbars(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
    ) {
        if let Some(scrollbar) = &self.horizontal_scrollbar {
            scrollbar.draw(surface, scrollbar.bounds_in(bounds), clip, surface_origin);
        }
        if let Some(scrollbar) = &self.vertical_scrollbar {
            scrollbar.draw(surface, scrollbar.bounds_in(bounds), clip, surface_origin);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_border_controls(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        frame_style: Style,
        icon_style: Style,
        glyphs: FrameGlyphs,
    ) {
        if self.show_close {
            let close_char = if self.close_pressed {
                '*'
            } else {
                glyphs.close
            };
            let close_x = bounds.left() + 2;
            let y = bounds.top();
            let _ = surface.write_cell(
                Point::new(close_x, y),
                Cell::new("[", frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(close_x + 1, y),
                Cell::new(close_char.to_string(), icon_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(close_x + 2, y),
                Cell::new("]", frame_style),
                surface_origin,
                clip,
            );
        }

        if self.show_zoom {
            let zoom_char = if self.zoom_pressed {
                '*'
            } else if self.is_zoomed() {
                glyphs.restore
            } else {
                glyphs.zoom
            };
            let zoom_x = bounds.right() - 5;
            let y = bounds.top();
            let _ = surface.write_cell(
                Point::new(zoom_x, y),
                Cell::new("[", frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(zoom_x + 1, y),
                Cell::new(zoom_char.to_string(), icon_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(zoom_x + 2, y),
                Cell::new("]", frame_style),
                surface_origin,
                clip,
            );
        }
    }

    pub(super) fn close_button_bounds(&self, bounds: Rect) -> Option<Rect> {
        self.show_close
            .then(|| Rect::new(bounds.left() + 2, bounds.top(), 3, 1))
    }

    pub(super) fn zoom_button_bounds(&self, bounds: Rect) -> Option<Rect> {
        self.show_zoom
            .then(|| Rect::new(bounds.right() - 5, bounds.top(), 3, 1))
    }

    pub(super) fn grow_bounds(&self, bounds: Rect) -> Option<Rect> {
        self.show_grow
            .then(|| Rect::new(bounds.right() - 2, bounds.bottom() - 1, 2, 1))
    }

    pub(super) fn is_zoomed(&self) -> bool {
        self.zoom_rect.is_some()
    }

    pub(super) fn begin_keyboard_drag(&mut self) {
        if self.drag_interaction.is_none() {
            self.drag_interaction = Some(DragInteraction::KeyboardResizeMove {
                original_bounds: self.bounds,
                original_zoom_rect: self.zoom_rect,
                allow_resize: self.show_grow,
            });
        }
        self.is_dragging = true;
    }

    pub(super) fn finish_drag(&mut self) {
        self.is_dragging = false;
        self.drag_interaction = None;
    }

    pub(super) fn toggle_zoom(&mut self) {
        if let Some(restore_bounds) = self.zoom_rect.take() {
            self.bounds = restore_bounds;
            self.sync_standard_scrollbar_bindings();
            return;
        }

        self.zoom_rect = Some(self.bounds);
        self.bounds = self.desktop_bounds;
        self.sync_standard_scrollbar_bindings();
    }

    pub(super) fn update_drag_position(&mut self, origin: Point) {
        let moved_bounds = Rect::new(
            origin.x,
            origin.y,
            self.bounds.size.width,
            self.bounds.size.height,
        );
        self.bounds.origin = self.clamp_origin(moved_bounds);
        self.zoom_rect = None;
    }

    pub(super) fn update_drag_size(&mut self, requested: crate::core::Size) {
        self.bounds.size = self.clamp_size(self.bounds.origin, requested);
        if self.responsive_width.is_some() && self.responsive_height.is_some() {
            self.requested_size = Some(self.bounds.size);
        }
        self.zoom_rect = None;
        self.sync_standard_scrollbar_bindings();
    }

    pub(super) fn arrange_layout_children(&mut self) {
        let content_size = self.content_size();
        let bounds = Rect::new(0, 0, content_size.width, content_size.height);
        for child in &mut self.children {
            let _ = child.arrange_layout_root(bounds);
        }
    }

    pub(super) fn sync_standard_scrollbar_bindings(&mut self) {
        self.arrange_layout_children();
        let horizontal_value = self
            .horizontal_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);
        let vertical_value = self
            .vertical_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);
        let content_size = self.content_size();

        let mut horizontal_params = None;
        let mut vertical_params = None;
        if let Some(scroller) = self
            .children
            .iter_mut()
            .find_map(WidgetNode::as_scroller_mut)
            .filter(|scroller| scroller.binds_standard_scrollbars())
        {
            scroller.resize_to_fit_content_area(content_size);
            scroller.apply_standard_scrollbar_values(horizontal_value, vertical_value);
            horizontal_params = scroller.horizontal_scrollbar_params();
            vertical_params = scroller.vertical_scrollbar_params();
        }

        if let (Some(scrollbar), Some((value, min, max, page_step, arrow_step))) =
            (&mut self.horizontal_scrollbar, horizontal_params)
        {
            scrollbar.set_params(value, min, max, page_step, arrow_step);
        }

        if let (Some(scrollbar), Some((value, min, max, page_step, arrow_step))) =
            (&mut self.vertical_scrollbar, vertical_params)
        {
            scrollbar.set_params(value, min, max, page_step, arrow_step);
        }
    }

    pub(super) fn sync_bound_scroller_from_standard_scrollbars(&mut self) {
        let horizontal_value = self
            .horizontal_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);
        let vertical_value = self
            .vertical_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);

        if let Some(scroller) = self
            .children
            .iter_mut()
            .find_map(WidgetNode::as_scroller_mut)
            .filter(|scroller| scroller.binds_standard_scrollbars())
        {
            scroller.apply_standard_scrollbar_values(horizontal_value, vertical_value);
            self.sync_standard_scrollbar_bindings();
        }
    }

    pub(super) fn handle_drag_key_event(&mut self, key: KeyEvent) -> EventResult {
        let Some(drag_interaction) = self.drag_interaction else {
            return EventResult::ignored();
        };
        let DragInteraction::KeyboardResizeMove {
            original_bounds,
            original_zoom_rect,
            allow_resize,
        } = drag_interaction
        else {
            return EventResult::ignored();
        };

        match key {
            KeyEvent {
                code: KeyCode::Enter,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.finish_drag();
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Escape,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.bounds = original_bounds;
                self.zoom_rect = original_zoom_rect;
                self.sync_standard_scrollbar_bindings();
                self.finish_drag();
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Left,
                modifiers,
            } => {
                let delta: i16 = if modifiers.control { -8 } else { -1 };
                if modifiers.shift && allow_resize {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width.saturating_add_signed(delta),
                        self.bounds.size.height,
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(delta as i32, 0));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Right,
                modifiers,
            } => {
                let delta: i16 = if modifiers.control { 8 } else { 1 };
                if modifiers.shift && allow_resize {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width.saturating_add_signed(delta),
                        self.bounds.size.height,
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(delta as i32, 0));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Up,
                modifiers,
            } if !modifiers.alt => {
                let delta: i16 = if modifiers.control { -8 } else { -1 };
                if modifiers.shift && allow_resize {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width,
                        self.bounds.size.height.saturating_add_signed(delta),
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(0, delta as i32));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Down,
                modifiers,
            } if !modifiers.alt => {
                let delta: i16 = if modifiers.control { 8 } else { 1 };
                if modifiers.shift && allow_resize {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width,
                        self.bounds.size.height.saturating_add_signed(delta),
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(0, delta as i32));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Home,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.desktop_bounds.left(),
                    self.bounds.origin.y,
                ));
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::End,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.desktop_bounds.right() - self.bounds.size.width as i32,
                    self.bounds.origin.y,
                ));
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.bounds.origin.x,
                    self.desktop_bounds.top(),
                ));
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.bounds.origin.x,
                    self.desktop_bounds.bottom() - self.bounds.size.height as i32,
                ));
                EventResult::handled()
            }
            _ => EventResult::handled(),
        }
    }

    pub(super) fn handle_frame_mouse_event(
        &mut self,
        mouse: MouseEvent,
        absolute_bounds: Rect,
        clip: Rect,
    ) -> EventResult {
        let horizontal_scrollbar_bounds = self
            .horizontal_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.bounds_in(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let vertical_scrollbar_bounds = self
            .vertical_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.bounds_in(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let close_bounds = self.close_button_bounds(absolute_bounds);
        let zoom_bounds = self.zoom_button_bounds(absolute_bounds);
        let grow_bounds = self.grow_bounds(absolute_bounds);
        let close_hit_bounds = close_bounds.and_then(|bounds| bounds.intersect(clip));
        let zoom_hit_bounds = zoom_bounds.and_then(|bounds| bounds.intersect(clip));
        let grow_hit_bounds = grow_bounds.and_then(|bounds| bounds.intersect(clip));

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.horizontal_scrollbar, horizontal_scrollbar_bounds)
                    && scrollbar.handle_mouse(mouse, bounds)
                {
                    self.sync_bound_scroller_from_standard_scrollbars();
                    return EventResult::handled();
                }
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.vertical_scrollbar, vertical_scrollbar_bounds)
                    && scrollbar.handle_mouse(mouse, bounds)
                {
                    self.sync_bound_scroller_from_standard_scrollbars();
                    return EventResult::handled();
                }
                self.close_pressed =
                    close_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                self.zoom_pressed = zoom_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                if self.close_pressed || self.zoom_pressed {
                    EventResult::handled()
                } else if grow_hit_bounds.is_some_and(|bounds| bounds.contains(position)) {
                    self.drag_interaction = Some(DragInteraction::MouseGrow {
                        resize_offset: Point::new(
                            self.bounds.size.width as i32 - (position.x - absolute_bounds.left()),
                            self.bounds.size.height as i32 - (position.y - absolute_bounds.top()),
                        ),
                        original_bounds: self.bounds,
                    });
                    self.is_dragging = true;
                    EventResult::handled()
                } else if position.y == absolute_bounds.top() {
                    self.drag_interaction = Some(DragInteraction::MouseMove {
                        offset: Point::new(
                            absolute_bounds.left() - position.x,
                            absolute_bounds.top() - position.y,
                        ),
                    });
                    self.is_dragging = true;
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.horizontal_scrollbar, horizontal_scrollbar_bounds)
                    && scrollbar.handle_mouse(mouse, bounds)
                {
                    self.sync_bound_scroller_from_standard_scrollbars();
                    return EventResult::handled();
                }
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.vertical_scrollbar, vertical_scrollbar_bounds)
                    && scrollbar.handle_mouse(mouse, bounds)
                {
                    self.sync_bound_scroller_from_standard_scrollbars();
                    return EventResult::handled();
                }
                if self.close_pressed {
                    self.close_pressed =
                        close_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                    EventResult::handled()
                } else if self.zoom_pressed {
                    self.zoom_pressed =
                        zoom_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                    EventResult::handled()
                } else if let Some(DragInteraction::MouseMove { offset }) = self.drag_interaction {
                    self.update_drag_position(Point::new(
                        position.x + offset.x,
                        position.y + offset.y,
                    ));
                    EventResult::handled()
                } else if let Some(DragInteraction::MouseGrow { resize_offset, .. }) =
                    self.drag_interaction
                {
                    self.update_drag_size(crate::core::Size::new(
                        (position.x - absolute_bounds.left() + resize_offset.x).max(1) as u16,
                        (position.y - absolute_bounds.top() + resize_offset.y).max(1) as u16,
                    ));
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.horizontal_scrollbar, horizontal_scrollbar_bounds)
                    && scrollbar.handle_mouse(mouse, bounds)
                {
                    self.sync_bound_scroller_from_standard_scrollbars();
                    return EventResult::handled();
                }
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.vertical_scrollbar, vertical_scrollbar_bounds)
                    && scrollbar.handle_mouse(mouse, bounds)
                {
                    self.sync_bound_scroller_from_standard_scrollbars();
                    return EventResult::handled();
                }
                let close_was_pressed = self.close_pressed;
                let zoom_was_pressed = self.zoom_pressed;
                self.close_pressed = false;
                self.zoom_pressed = false;
                if let Some(DragInteraction::MouseMove { .. }) = self.drag_interaction {
                    self.finish_drag();
                    EventResult::handled()
                } else if let Some(DragInteraction::MouseGrow {
                    resize_offset,
                    original_bounds: _,
                }) = self.drag_interaction
                {
                    self.update_drag_size(crate::core::Size::new(
                        (position.x - absolute_bounds.left() + resize_offset.x).max(1) as u16,
                        (position.y - absolute_bounds.top() + resize_offset.y).max(1) as u16,
                    ));
                    self.finish_drag();
                    EventResult::handled()
                } else if close_was_pressed
                    && close_hit_bounds.is_some_and(|bounds| bounds.contains(position))
                {
                    EventResult::command(CM_CLOSE)
                } else if zoom_was_pressed
                    && zoom_hit_bounds.is_some_and(|bounds| bounds.contains(position))
                {
                    EventResult::command(CM_ZOOM)
                } else if close_was_pressed || zoom_was_pressed {
                    EventResult::handled()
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

    pub(super) fn draw_title(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        let mut available = bounds.size.width.saturating_sub(10) as usize;
        if self.show_close || self.show_zoom {
            available = available.saturating_sub(6);
        }
        if (1..10).contains(&self.number) {
            available = available.saturating_sub(4);
        }
        if available == 0 || self.title.is_empty() {
            return;
        }

        let title: String = self.title.chars().take(available).collect();
        let title_width = title.chars().count() as i32;
        let title_x = bounds.left() + ((bounds.size.width as i32 - title_width) / 2);

        let left_pad = Point::new(title_x - 1, bounds.top());
        let right_pad = Point::new(title_x + title_width, bounds.top());

        let _ = surface.write_cell(left_pad, Cell::new(" ", style), surface_origin, clip);
        surface.write_text(
            Point::new(title_x, bounds.top()),
            &title,
            style,
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(right_pad, Cell::new(" ", style), surface_origin, clip);
    }

    pub(super) fn draw_window_number(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        if !(1..10).contains(&self.number) {
            return;
        }

        let digit_x = bounds.left() + bounds.size.width as i32 - if self.show_zoom { 7 } else { 3 };
        let _ = surface.write_cell(
            Point::new(digit_x, bounds.top()),
            Cell::new(
                char::from_digit(self.number as u32, 10)
                    .unwrap()
                    .to_string(),
                style,
            ),
            surface_origin,
            clip,
        );
    }
}

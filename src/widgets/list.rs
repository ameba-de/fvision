use crate::core::{
    CM_CANCEL, CM_EDIT, CM_OK, Cell, CommandId, ControlThemeContext, ControlThemeSet, Event,
    KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, Point, Rect, Style, Surface, Theme,
};

use super::{
    Feedback, HC_NO_CONTEXT, HelpContext, InputValidator, Themed, ValidationResult, WidgetId,
    events::{EventResult, FeedbackUpdate},
    input::ModalInputLine,
    scrollbar::{StandardScrollBar, StandardScrollBarOptions},
};

/// A one-column scrolling chooser modeled after FV's `TListBox`.
///
/// The Pascal implementation is built on top of `TListViewer`, but for the
/// first Rust pass we keep the public control concrete and predictable:
/// a list of strings with FV-style focus, top-item scrolling, and palette
/// roles. That gives dialogs a very common control now without locking us out
/// of a later `TListViewer` extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListBox {
    id: WidgetId,
    pub(super) bounds: Rect,
    pub(super) help_ctx: HelpContext,
    pub(super) items: Vec<String>,
    pub(super) focused_item: usize,
    pub(super) top_item: usize,
    pub(super) horizontal_offset: usize,
    pub(super) pressed_item: Option<usize>,
    pub(super) show_divider: bool,
    pub(super) horizontal_scrollbar: Option<StandardScrollBar>,
    pub(super) vertical_scrollbar: Option<StandardScrollBar>,
    pub(super) normal_style: Themed<Style>,
    pub(super) focused_style: Themed<Style>,
    pub(super) selected_style: Themed<Style>,
    pub(super) divider_style: Themed<Style>,
}

impl ListBox {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        let mut list_box = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            items,
            focused_item: 0,
            top_item: 0,
            horizontal_offset: 0,
            pressed_item: None,
            show_divider: true,
            horizontal_scrollbar: None,
            vertical_scrollbar: None,
            normal_style: Themed::new(theme.desktop_controls.list_viewer.normal_style),
            focused_style: Themed::new(theme.desktop_controls.list_viewer.focused_style),
            selected_style: Themed::new(theme.desktop_controls.list_viewer.selected_style),
            divider_style: Themed::new(theme.desktop_controls.list_viewer.divider_style),
        };
        list_box.clamp_state();
        list_box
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
    pub fn selected(&self) -> Option<usize> {
        (!self.items.is_empty()).then_some(self.focused_item)
    }

    #[must_use]
    pub fn items(&self) -> &[String] {
        &self.items
    }

    #[must_use]
    pub fn top_item(&self) -> usize {
        self.top_item
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.focus_item(selected);
        self
    }

    /// Replaces model rows while preserving the nearest valid selection and
    /// scroll position.
    pub fn set_items(&mut self, items: impl IntoIterator<Item = impl Into<String>>) {
        self.items = items.into_iter().map(Into::into).collect();
        self.clamp_state();
    }

    /// Moves the retained selection without replacing the row model.
    pub fn set_selected(&mut self, selected: usize) -> bool {
        if selected >= self.items.len() {
            return false;
        }
        self.focus_item(selected)
    }

    /// Inserts one model row while keeping the same logical selection and
    /// scroll anchor whenever their row still exists.
    pub fn insert_item(&mut self, index: usize, item: impl Into<String>) -> bool {
        if index > self.items.len() {
            return false;
        }
        if self.focused_item >= index && !self.items.is_empty() {
            self.focused_item += 1;
        }
        if self.top_item >= index && !self.items.is_empty() {
            self.top_item += 1;
        }
        self.items.insert(index, item.into());
        self.clamp_state();
        true
    }

    pub fn remove_item(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.items.remove(index);
        if self.focused_item > index {
            self.focused_item -= 1;
        }
        if self.top_item > index {
            self.top_item -= 1;
        }
        self.clamp_state();
        true
    }

    pub fn replace_item(&mut self, index: usize, item: impl Into<String>) -> bool {
        let Some(current) = self.items.get_mut(index) else {
            return false;
        };
        *current = item.into();
        self.clamp_state();
        true
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() {
            return false;
        }
        if from == to {
            return true;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        self.focused_item = remap_moved_index(self.focused_item, from, to);
        self.top_item = remap_moved_index(self.top_item, from, to);
        self.clamp_state();
        true
    }

    #[must_use]
    pub const fn without_divider(mut self) -> Self {
        self.show_divider = false;
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.horizontal_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::horizontal(),
            &Theme::default(),
            ControlThemeContext::Desktop,
        ));
        self.sync_horizontal_scrollbar();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.vertical_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::vertical(),
            &Theme::default(),
            ControlThemeContext::Desktop,
        ));
        self.sync_vertical_scrollbar();
        self
    }

    pub(super) fn is_focusable(&self) -> bool {
        !self.items.is_empty() && !self.bounds.size.is_empty()
    }

    pub(super) fn apply_theme_in_context(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.normal_style
            .apply_theme(controls.list_viewer.normal_style);
        self.focused_style
            .apply_theme(controls.list_viewer.focused_style);
        self.selected_style
            .apply_theme(controls.list_viewer.selected_style);
        self.divider_style
            .apply_theme(controls.list_viewer.divider_style);
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme_in_context(theme, context);
        }
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme_in_context(theme, context);
        }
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
        if self.bounds.size.is_empty() {
            return;
        }

        let rows = self.visible_rows();
        let divider_x = self.show_divider.then_some(absolute_bounds.right() - 1);
        let row_right = divider_x.unwrap_or_else(|| absolute_bounds.right());
        let text_width = self.content_text_width();
        let has_focus = focused == Some(self.id);

        for row in 0..rows {
            let item_index = self.top_item + row;
            let row_y = absolute_bounds.top() + row as i32;
            let row_style = if item_index == self.focused_item && item_index < self.items.len() {
                if has_focus {
                    self.focused_style.resolve()
                } else {
                    self.selected_style.resolve()
                }
            } else {
                self.normal_style.resolve()
            };

            for x in absolute_bounds.left()..row_right {
                let _ = surface.write_cell(
                    Point::new(x, row_y),
                    Cell::new(" ", row_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if let Some(divider_x) = divider_x {
                let _ = surface.write_cell(
                    Point::new(divider_x, row_y),
                    Cell::new("│", self.divider_style.resolve()),
                    surface_origin,
                    clipped_bounds,
                );
            }

            if let Some(text) = self.items.get(item_index) {
                let visible_text: String = text
                    .chars()
                    .skip(self.horizontal_offset)
                    .take(text_width)
                    .collect();
                surface.write_text(
                    Point::new(absolute_bounds.left() + 1, row_y),
                    &visible_text,
                    row_style,
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        if self.has_active_horizontal_scrollbar()
            && let Some(scrollbar) = &self.horizontal_scrollbar
        {
            scrollbar.draw(
                surface,
                self.horizontal_scrollbar_bounds(absolute_bounds),
                clip,
                surface_origin,
            );
        }
        if let Some(scrollbar) = &self.vertical_scrollbar {
            scrollbar.draw(
                surface,
                self.vertical_scrollbar_bounds(absolute_bounds),
                clip,
                surface_origin,
            );
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        let handled = match event {
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item_relative(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item_relative(1),
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item_relative(-(self.visible_rows() as i32))
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item_relative(self.visible_rows() as i32)
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item(0),
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item(self.items.len().saturating_sub(1))
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if modifiers.control => self.focus_item(0),
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if modifiers.control => self.focus_item(self.items.len().saturating_sub(1)),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.scroll_horizontal(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.scroll_horizontal(1),
            _ => false,
        };

        if handled {
            EventResult::handled()
        } else {
            EventResult::ignored()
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
        let horizontal_scrollbar_hit_bounds = self
            .horizontal_scrollbar
            .as_ref()
            .filter(|_| self.has_active_horizontal_scrollbar())
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let vertical_scrollbar_hit_bounds = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));

        let horizontal_scrollbar_value = if let (Some(scrollbar), Some(bounds)) = (
            &mut self.horizontal_scrollbar,
            horizontal_scrollbar_hit_bounds,
        ) {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value.max(0) as usize)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = horizontal_scrollbar_value {
            self.horizontal_offset = value.min(self.max_horizontal_offset());
            return EventResult::handled().with_focus(self.id);
        }

        let scrollbar_value = if let (Some(scrollbar), Some(bounds)) =
            (&mut self.vertical_scrollbar, vertical_scrollbar_hit_bounds)
        {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value.max(0) as usize)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = scrollbar_value {
            // FV pairs a list viewer with a neighboring scrollbar, so the
            // mouse interaction should stay local to the list control even
            // though the scrollbar lives just outside the item rectangle.
            let _ = self.focus_item(value);
            return EventResult::handled().with_focus(self.id);
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                if let Some(item) = self.item_at_position(position, absolute_bounds) {
                    self.focus_item(item);
                    self.pressed_item = Some(item);
                }
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.pressed_item.is_some() && hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        self.focus_item(item);
                    }
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed_item.take();
                if hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        self.focus_item(item);
                    }
                    if was_pressed.is_some() {
                        return EventResult::handled().with_focus(self.id);
                    }
                }
                EventResult::ignored()
            }
            MouseEvent::ScrollUp { position }
                if hit_bounds.contains(position)
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                let _ = self.focus_item_relative(-1);
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::ScrollDown { position }
                if hit_bounds.contains(position)
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                let _ = self.focus_item_relative(1);
                EventResult::handled().with_focus(self.id)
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
        let content_hit = absolute_bounds
            .intersect(clip)
            .is_some_and(|bounds| bounds.contains(point));
        let scrollbar_hit = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip))
            .is_some_and(|bounds| bounds.contains(point));
        let horizontal_scrollbar_hit = self
            .horizontal_scrollbar
            .as_ref()
            .filter(|_| self.has_active_horizontal_scrollbar())
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip))
            .is_some_and(|bounds| bounds.contains(point));

        (content_hit || scrollbar_hit || horizontal_scrollbar_hit).then_some(self.id)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }

        self.pressed_item = None;
        true
    }

    pub(super) fn visible_rows(&self) -> usize {
        self.bounds.size.height as usize
    }

    pub(super) fn content_text_width(&self) -> usize {
        // FV list-style rows keep a one-cell left margin before the text.
        // When the explicit divider is suppressed, we still leave a matching
        // trailing margin so long entries do not butt directly against the
        // right edge or an attached scrollbar.
        self.bounds.size.width.saturating_sub(2) as usize
    }

    pub(super) fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom(),
            absolute_bounds.size.width,
            1,
        )
    }

    pub(super) fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right(),
            absolute_bounds.top(),
            1,
            absolute_bounds.size.height,
        )
    }

    pub(super) fn max_horizontal_offset(&self) -> usize {
        self.items
            .iter()
            .map(|item| item.chars().count())
            .max()
            .unwrap_or(0)
            .saturating_sub(self.content_text_width())
    }

    pub(super) fn has_active_horizontal_scrollbar(&self) -> bool {
        self.horizontal_scrollbar.is_some() && self.max_horizontal_offset() > 0
    }

    pub(super) fn max_top_item(&self) -> usize {
        self.items.len().saturating_sub(self.visible_rows())
    }

    pub(super) fn clamp_state(&mut self) {
        if self.items.is_empty() {
            self.focused_item = 0;
            self.top_item = 0;
            self.horizontal_offset = 0;
            return;
        }

        self.focused_item = self.focused_item.min(self.items.len() - 1);
        self.top_item = self.top_item.min(self.max_top_item());
        self.horizontal_offset = self.horizontal_offset.min(self.max_horizontal_offset());
        self.sync_horizontal_scrollbar();
        self.sync_vertical_scrollbar();
    }

    pub(super) fn focus_item_relative(&mut self, delta: i32) -> bool {
        if self.items.is_empty() {
            return false;
        }

        let next = (self.focused_item as i32 + delta).clamp(0, self.items.len() as i32 - 1);
        self.focus_item(next as usize)
    }

    pub(super) fn focus_item(&mut self, item: usize) -> bool {
        if self.items.is_empty() {
            self.focused_item = 0;
            self.top_item = 0;
            return false;
        }

        let item = item.min(self.items.len() - 1);
        let changed = self.focused_item != item;
        self.focused_item = item;
        if item < self.top_item {
            self.top_item = item;
        } else {
            let visible_rows = self.visible_rows();
            if visible_rows > 0 && item >= self.top_item + visible_rows {
                self.top_item = item + 1 - visible_rows;
            }
        }
        self.top_item = self.top_item.min(self.max_top_item());
        self.sync_vertical_scrollbar();
        changed
    }

    pub(super) fn scroll_horizontal(&mut self, delta: i32) -> bool {
        if !self.has_active_horizontal_scrollbar() {
            return false;
        }

        let max = self.max_horizontal_offset();
        let new_offset = (self.horizontal_offset as i32 + delta).clamp(0, max as i32) as usize;
        let changed = self.horizontal_offset != new_offset;
        self.horizontal_offset = new_offset;
        self.sync_horizontal_scrollbar();
        changed
    }

    pub(super) fn item_at_position(&self, position: Point, absolute_bounds: Rect) -> Option<usize> {
        if !absolute_bounds.contains(position) {
            return None;
        }

        let local_y = (position.y - absolute_bounds.top()) as usize;
        let item = self.top_item + local_y;
        (item < self.items.len()).then_some(item)
    }

    pub(super) fn sync_vertical_scrollbar(&mut self) {
        let max = self.items.len().saturating_sub(1) as i32;
        let page_step = self.visible_rows().saturating_sub(1).max(1) as i32;
        let value = self.focused_item as i32;
        let Some(scrollbar) = &mut self.vertical_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }

    pub(super) fn sync_horizontal_scrollbar(&mut self) {
        let max = self.max_horizontal_offset() as i32;
        let page_step = self.content_text_width().saturating_sub(1).max(1) as i32;
        let value = self.horizontal_offset as i32;
        let Some(scrollbar) = &mut self.horizontal_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }
}

fn remap_moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < to && index > from && index <= to {
        index - 1
    } else if to < from && index >= to && index < from {
        index + 1
    } else {
        index
    }
}

/// FV-style list box with inline modal field editing.
///
/// The original `TEditListBox` opens a `TModalInputLine` over the focused row
/// when `Alt+E` is pressed. Rust keeps the first public version intentionally
/// concrete: a one-column editable list that reuses `ListBox` for scrolling
/// and `ModalInputLine` for the transient edit session.
#[derive(Debug, Clone)]
pub struct EditListBox {
    pub(super) list_box: ListBox,
    pub(super) validator: Option<InputValidator>,
    pub(super) editor: Option<ModalInputLine>,
}

impl EditListBox {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            list_box: ListBox::with_bounds(id, bounds, items),
            validator: None,
            editor: None,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::with_bounds(id, Rect::default(), items)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.list_box.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.list_box.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.list_box.help_ctx()
    }

    #[must_use]
    pub fn items(&self) -> &[String] {
        &self.list_box.items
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

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.list_box = self.list_box.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.list_box = self.list_box.with_selected(selected);
        self
    }

    #[must_use]
    pub fn without_divider(mut self) -> Self {
        self.list_box = self.list_box.without_divider();
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.list_box = self.list_box.with_horizontal_scrollbar();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.list_box = self.list_box.with_vertical_scrollbar();
        self
    }

    #[must_use]
    pub fn with_validator(mut self, validator: fn(&str) -> ValidationResult) -> Self {
        self.validator = Some(InputValidator::custom(validator));
        self
    }

    #[must_use]
    pub fn with_input_validator(mut self, validator: InputValidator) -> Self {
        self.validator = Some(validator);
        self
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.list_box.is_focusable()
    }

    pub(super) fn apply_theme_in_context(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.list_box
            .apply_theme_in_context(theme, context, controls);
        if let Some(editor) = &mut self.editor {
            editor.apply_control_theme(controls);
        }
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.list_box
            .draw(surface, parent_origin, clip, surface_origin, focused);
        if let Some(editor) = &self.editor {
            let editor_focus = (focused == Some(self.id())).then_some(editor.id());
            editor.draw(surface, parent_origin, clip, surface_origin, editor_focus);
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        if self.editor.is_some() {
            return self.route_event_to_editor(event);
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Char('e') | KeyCode::Char('E'),
                modifiers,
            }) if modifiers.alt && !modifiers.control => {
                return if self.start_editing() {
                    EventResult::handled().with_focus(self.id())
                } else {
                    EventResult::ignored()
                };
            }
            _ => {}
        }

        self.list_box.route_event_to(target, event)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        if self.editor.is_some() {
            return self.route_mouse_event_to_editor(mouse, parent_origin, clip);
        }

        self.list_box
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        if self.editor.is_some() {
            return clip.contains(point).then_some(self.id());
        }
        self.list_box.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        if self.editor.is_some() {
            return clip.contains(point).then_some(self.id());
        }
        self.list_box.hit_test(point, parent_origin, clip)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.editor.is_some() {
            return self.id() == target;
        }
        self.list_box.cancel_pointer_interaction(target)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        _clipboard: &mut Option<String>,
    ) -> EventResult {
        if self.id() == target && command == CM_EDIT && self.start_editing() {
            return EventResult::handled().with_focus(self.id());
        }
        EventResult::ignored()
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        _clipboard_available: bool,
    ) -> Option<bool> {
        (self.id() == target && command == CM_EDIT).then_some(self.selected().is_some())
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.editor.as_ref()?.feedback_for(target)
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let editor = self.editor.as_ref()?;
        if focused != Some(self.id()) {
            return None;
        }
        editor.text_cursor_position(parent_origin, clip, Some(editor.id()))
    }

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        let id = self.id();
        let Some(editor) = &mut self.editor else {
            return;
        };
        if previous == Some(id) {
            editor.set_focus_state(false);
        }
        if current == Some(id) {
            editor.set_focus_state(true);
        }
    }

    pub(super) fn editor_widget_id(&self) -> WidgetId {
        WidgetId::new(self.id().0 ^ (1_u64 << 63))
    }

    pub(super) fn editor_bounds(&self) -> Option<Rect> {
        let selected = self.selected()?;
        if selected < self.list_box.top_item
            || selected >= self.list_box.top_item + self.list_box.visible_rows()
        {
            return None;
        }
        let row = (selected - self.list_box.top_item) as i32;
        Some(Rect::new(
            self.list_box.bounds.origin.x,
            self.list_box.bounds.origin.y + row,
            self.list_box.bounds.size.width,
            1,
        ))
    }

    pub(super) fn start_editing(&mut self) -> bool {
        let Some(index) = self.selected() else {
            return false;
        };
        let Some(bounds) = self.editor_bounds() else {
            return false;
        };
        let mut editor = ModalInputLine::with_bounds(
            self.editor_widget_id(),
            bounds,
            self.list_box.bounds.size.width.saturating_sub(2) as usize,
        )
        .with_help_ctx(self.help_ctx())
        .with_text(self.list_box.items[index].clone());
        if let Some(validator) = &self.validator {
            editor = editor.with_input_validator(validator.clone());
        }
        editor.input_line.cursor = editor.text().chars().count();
        editor.set_focus_state(true);
        self.editor = Some(editor);
        true
    }

    pub(super) fn route_event_to_editor(&mut self, event: &Event) -> EventResult {
        let Some(editor_id) = self.editor.as_ref().map(ModalInputLine::id) else {
            return EventResult::ignored();
        };
        let result = self
            .editor
            .as_mut()
            .map(|editor| editor.route_event_to(editor_id, event))
            .unwrap_or_else(EventResult::ignored);
        self.finish_editor_result(result)
    }

    pub(super) fn route_mouse_event_to_editor(
        &mut self,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        let Some(editor_id) = self.editor.as_ref().map(ModalInputLine::id) else {
            return EventResult::ignored();
        };
        let result = self
            .editor
            .as_mut()
            .map(|editor| editor.route_mouse_event_to(editor_id, mouse, parent_origin, clip))
            .unwrap_or_else(EventResult::ignored);
        self.finish_editor_result(result)
    }

    pub(super) fn finish_editor_result(&mut self, result: EventResult) -> EventResult {
        match result {
            EventResult::Command { command: CM_OK, .. } => {
                let feedback_source = self.editor.as_ref().map(ModalInputLine::id);
                self.commit_edit();
                let mut handled = EventResult::handled().with_focus(self.id());
                if let Some(source) = feedback_source {
                    handled = handled.with_feedback(FeedbackUpdate::ClearFrom(source));
                }
                handled
            }
            EventResult::Command {
                command: CM_CANCEL, ..
            } => {
                let feedback_source = self.editor.as_ref().map(ModalInputLine::id);
                self.editor = None;
                let mut handled = EventResult::handled().with_focus(self.id());
                if let Some(source) = feedback_source {
                    handled = handled.with_feedback(FeedbackUpdate::ClearFrom(source));
                }
                handled
            }
            EventResult::Handled { feedback, .. } => {
                let mut handled = EventResult::handled().with_focus(self.id());
                if let Some(feedback) = feedback {
                    handled = handled.with_feedback(feedback);
                }
                handled
            }
            EventResult::Ignored => EventResult::ignored(),
            EventResult::Command {
                command, feedback, ..
            } => {
                let mut command_result = EventResult::command(command).with_focus(self.id());
                if let Some(feedback) = feedback {
                    command_result = command_result.with_feedback(feedback);
                }
                command_result
            }
        }
    }

    pub(super) fn commit_edit(&mut self) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        let Some(index) = self.selected() else {
            return;
        };
        if let Some(item) = self.list_box.items.get_mut(index) {
            *item = editor.text().to_string();
        }
        self.list_box.clamp_state();
    }
}

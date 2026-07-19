use crate::core::{
    AxisConstraints, Cell, ControlThemeSet, Event, KeyCode, KeyEvent, MouseButton, MouseEvent,
    Point, Rect, SizeConstraints, Style, Surface, Theme,
};

use super::{
    EventResult, HelpContext, NO_HELP_CONTEXT, Themed, WidgetId, draw_menu_text, marked_text_width,
    text_mnemonic,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClusterItem {
    text: String,
    enabled: bool,
}

/// Shared layout and state for grouped choice controls.
///
/// FVision's radio and checkbox controls all use the same multi-column item grid,
/// keyboard navigation, and hotkey lookup rules. Keeping that behavior in one
/// place now avoids re-implementing the same edge cases for each concrete
/// control later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ClusterState {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    items: Vec<ClusterItem>,
    selected: usize,
    pressed_item: Option<usize>,
    normal_style: Themed<Style>,
    normal_hotkey_style: Themed<Style>,
    selected_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
    disabled_style: Themed<Style>,
}

impl ClusterState {
    fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
        controls: &ControlThemeSet,
    ) -> Self {
        let items: Vec<ClusterItem> = items
            .into_iter()
            .map(|text| ClusterItem {
                text: text.into(),
                enabled: true,
            })
            .collect();
        let mut state = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            items,
            selected: 0,
            pressed_item: None,
            normal_style: Themed::new(controls.cluster.normal_style),
            normal_hotkey_style: Themed::new(controls.cluster.normal_hotkey_style),
            selected_style: Themed::new(controls.cluster.selected_style),
            selected_hotkey_style: Themed::new(controls.cluster.selected_hotkey_style),
            disabled_style: Themed::new(controls.cluster.disabled_style),
        };
        state.ensure_selectable_selection();
        state
    }

    const fn id(&self) -> WidgetId {
        self.id
    }

    const fn bounds(&self) -> Rect {
        self.bounds
    }

    const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.cluster.normal_style);
        self.normal_hotkey_style
            .apply_theme(controls.cluster.normal_hotkey_style);
        self.selected_style
            .apply_theme(controls.cluster.selected_style);
        self.selected_hotkey_style
            .apply_theme(controls.cluster.selected_hotkey_style);
        self.disabled_style
            .apply_theme(controls.cluster.disabled_style);
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.items.iter().any(|item| item.enabled)
    }

    fn set_help_ctx(&mut self, help_ctx: HelpContext) {
        self.help_ctx = help_ctx;
    }

    fn set_selected(&mut self, selected: usize) {
        self.selected = selected.min(self.items.len().saturating_sub(1));
        self.ensure_selectable_selection();
    }

    fn set_item_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(item) = self.items.get_mut(index) {
            item.enabled = enabled;
            self.ensure_selectable_selection();
        }
    }

    fn selected(&self) -> Option<usize> {
        self.items.get(self.selected).map(|_| self.selected)
    }

    fn ensure_selectable_selection(&mut self) {
        if self.items.is_empty() {
            self.selected = 0;
            self.pressed_item = None;
            return;
        }

        if self.item_enabled(self.selected) {
            return;
        }

        if let Some(next) = self.first_enabled_item() {
            self.selected = next;
        }
    }

    fn first_enabled_item(&self) -> Option<usize> {
        self.items.iter().position(|item| item.enabled)
    }

    fn item_enabled(&self, index: usize) -> bool {
        self.items.get(index).is_some_and(|item| item.enabled)
    }

    pub(super) fn layout_constraints(&self) -> SizeConstraints {
        let width = self
            .items
            .iter()
            .map(|item| marked_text_width(&item.text).saturating_add(5))
            .max()
            .unwrap_or(0)
            .min(u16::MAX as usize) as u16;
        let height = self.items.len().max(1).min(u16::MAX as usize) as u16;
        SizeConstraints::new(
            AxisConstraints::fixed(width),
            AxisConstraints::fixed(height),
        )
    }

    fn rows_per_column(&self) -> usize {
        usize::from(self.bounds.size.height.max(1))
    }

    fn column_starts(&self) -> Vec<i32> {
        let rows = self.rows_per_column();
        if self.items.is_empty() {
            return vec![0];
        }

        let mut starts = Vec::new();
        let mut col = 0_i32;
        let mut index = 0_usize;
        while index < self.items.len() {
            starts.push(col);
            let width = self.items[index..(index + rows).min(self.items.len())]
                .iter()
                .map(|item| marked_text_width(&item.text))
                .max()
                .unwrap_or(0) as i32;
            col += width + 6;
            index += rows;
        }
        starts
    }

    fn column_for_item(&self, item: usize) -> i32 {
        let rows = self.rows_per_column();
        self.column_starts()[item / rows]
    }

    fn segment_end_for_item(&self, item: usize) -> i32 {
        let rows = self.rows_per_column();
        let starts = self.column_starts();
        starts
            .get((item / rows) + 1)
            .copied()
            .unwrap_or(self.bounds.size.width as i32)
    }

    fn row_for_item(&self, item: usize) -> i32 {
        (item % self.rows_per_column()) as i32
    }

    fn item_at_local_point(&self, point: Point) -> Option<usize> {
        if point.x < 0
            || point.y < 0
            || point.x >= self.bounds.size.width as i32
            || point.y >= self.bounds.size.height as i32
        {
            return None;
        }

        let rows = self.rows_per_column();
        let starts = self.column_starts();
        let mut column_index = 0_usize;
        while column_index + 1 < starts.len() && point.x >= starts[column_index + 1] {
            column_index += 1;
        }

        let item = column_index * rows + point.y as usize;
        (item < self.items.len()).then_some(item)
    }

    fn move_selection(&mut self, key: KeyCode) -> bool {
        let Some(mut selected) = self.selected().map(|value| value as i32) else {
            return false;
        };
        if !self.is_focusable() {
            return false;
        }

        let count = self.items.len() as i32;
        let rows = self.rows_per_column() as i32;
        let mut visited = 0_i32;

        while visited <= count {
            visited += 1;
            match key {
                KeyCode::Up => selected -= 1,
                KeyCode::Down => selected += 1,
                KeyCode::Right => {
                    selected += rows;
                    if selected >= count {
                        selected = (selected + 1).rem_euclid(rows);
                    }
                }
                KeyCode::Left => {
                    selected -= rows;
                    if selected < 0 {
                        selected = (((count + rows - 1) / rows) * rows) + selected - 1;
                    }
                }
                _ => return false,
            }

            if selected >= count {
                selected = 0;
            }
            if selected < 0 {
                selected = count - 1;
            }

            if self.item_enabled(selected as usize) {
                self.selected = selected as usize;
                return true;
            }
        }

        false
    }

    fn activate_mnemonic(&mut self, key: KeyEvent) -> bool {
        let KeyEvent {
            code: KeyCode::Char(ch),
            modifiers,
        } = key
        else {
            return false;
        };
        if modifiers.control {
            return false;
        }

        let needle = ch.to_ascii_uppercase();
        let Some(index) = self.items.iter().position(|item| {
            item.enabled && text_mnemonic(&item.text).is_some_and(|mnemonic| mnemonic == needle)
        }) else {
            return false;
        };
        self.selected = index;
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_multibox(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: bool,
        icon: &str,
        marker_for_item: impl Fn(usize) -> char,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let normal_style = self.normal_style.resolve();
        for y in 0..absolute_bounds.size.height as i32 {
            for x in 0..absolute_bounds.size.width as i32 {
                let _ = surface.write_cell(
                    Point::new(absolute_bounds.left() + x, absolute_bounds.top() + y),
                    Cell::new(" ", normal_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let icon_chars: Vec<char> = icon.chars().collect();
        for item_index in 0..self.items.len() {
            let item = &self.items[item_index];
            let local_x = self.column_for_item(item_index);
            let local_y = self.row_for_item(item_index);
            if local_x >= self.bounds.size.width as i32 {
                continue;
            }

            let base_style = if !item.enabled {
                self.disabled_style.resolve()
            } else if focused && self.selected == item_index {
                self.selected_style.resolve()
            } else {
                self.normal_style.resolve()
            };
            let hotkey_style = if !item.enabled {
                self.disabled_style.resolve()
            } else if focused && self.selected == item_index {
                self.selected_hotkey_style.resolve()
            } else {
                self.normal_hotkey_style.resolve()
            };

            let segment_end = self
                .segment_end_for_item(item_index)
                .min(self.bounds.size.width as i32);
            for fill_x in local_x..segment_end {
                let _ = surface.write_cell(
                    Point::new(
                        absolute_bounds.left() + fill_x,
                        absolute_bounds.top() + local_y,
                    ),
                    Cell::new(" ", base_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            for (offset, ch) in icon_chars.iter().enumerate() {
                let draw_x = local_x + offset as i32;
                if draw_x >= self.bounds.size.width as i32 {
                    break;
                }
                let _ = surface.write_cell(
                    Point::new(
                        absolute_bounds.left() + draw_x,
                        absolute_bounds.top() + local_y,
                    ),
                    Cell::new(ch.to_string(), base_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            let marker_x = local_x + 2;
            if marker_x < self.bounds.size.width as i32 {
                let _ = surface.write_cell(
                    Point::new(
                        absolute_bounds.left() + marker_x,
                        absolute_bounds.top() + local_y,
                    ),
                    Cell::new(marker_for_item(item_index).to_string(), base_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            draw_menu_text(
                surface,
                Point::new(
                    absolute_bounds.left() + local_x + 5,
                    absolute_bounds.top() + local_y,
                ),
                &item.text,
                base_style,
                hotkey_style,
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A one-of-many option group.
///
/// Radio buttons are the first concrete member of the cluster family. They
/// intentionally reuse the shared cluster grid so later checkboxes and
/// multi-state boxes can adopt the same navigation and palette behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioButtons {
    pub(super) cluster: ClusterState,
}

impl RadioButtons {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        Self {
            cluster: ClusterState::new(id, bounds, items, &theme.desktop_controls),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::with_bounds(id, Rect::default(), items)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.cluster.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.cluster.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.cluster.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.cluster.selected()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.cluster.set_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.cluster.set_selected(selected);
        self
    }

    pub(super) fn set_selected(&mut self, selected: usize) {
        self.cluster.set_selected(selected);
    }

    pub(super) fn can_select(&self, selected: usize) -> bool {
        self.cluster
            .items
            .get(selected)
            .is_some_and(|item| item.enabled)
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.cluster.set_item_enabled(index, false);
        self
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.cluster.is_focusable()
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.cluster.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.cluster.draw_multibox(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused == Some(self.id()),
            " ( ) ",
            |item_index| {
                if self.selected() == Some(item_index) {
                    '*'
                } else {
                    ' '
                }
            },
        );
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent { code, .. })
                if matches!(
                    code,
                    KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
                ) =>
            {
                let _ = self.cluster.move_selection(*code);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => EventResult::handled(),
            Event::Key(key) if self.cluster.activate_mnemonic(*key) => EventResult::handled(),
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
        if self.id() != target {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item.filter(|item| self.cluster.item_enabled(*item)) {
                    self.cluster.selected = item;
                    self.cluster.pressed_item = Some(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { .. } | MouseEvent::Drag { .. } => EventResult::handled(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.cluster.pressed_item;
                self.cluster.pressed_item = None;
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item
                    .filter(|item| self.cluster.item_enabled(*item))
                    .filter(|item| Some(*item) == was_pressed)
                {
                    self.cluster.selected = item;
                    EventResult::handled()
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
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id() != target {
            return false;
        }

        self.cluster.pressed_item = None;
        true
    }
}

/// A many-of-many option group.
///
/// FVision stores checkbox state as a bit mask. Keeping that shape here
/// makes later data exchange and command-surface work much more predictable
/// than hiding the selection inside an unrelated collection type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckBoxes {
    pub(super) cluster: ClusterState,
    value: u32,
}

impl CheckBoxes {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        Self {
            cluster: ClusterState::new(id, bounds, items, &theme.desktop_controls),
            value: 0,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::with_bounds(id, Rect::default(), items)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.cluster.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.cluster.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.cluster.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.cluster.selected()
    }

    #[must_use]
    pub const fn checked_mask(&self) -> u32 {
        self.value
    }

    #[must_use]
    pub fn is_checked(&self, index: usize) -> bool {
        self.mask_for(index)
            .is_some_and(|mask| self.value & mask != 0)
    }

    #[cfg(test)]
    pub(super) fn item_text(&self, index: usize) -> Option<&str> {
        self.cluster.items.get(index).map(|item| item.text.as_str())
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.cluster.set_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.cluster.set_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.cluster.set_item_enabled(index, false);
        self
    }

    #[must_use]
    pub fn with_checked_item(mut self, index: usize) -> Self {
        self.set_checked(index, true);
        self
    }

    #[must_use]
    pub fn with_checked_mask(mut self, value: u32) -> Self {
        self.value = value;
        self.clear_unused_bits();
        self
    }

    pub(super) fn set_checked_mask(&mut self, value: u32) {
        self.value = value;
        self.clear_unused_bits();
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.cluster.is_focusable()
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.cluster.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.cluster.draw_multibox(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused == Some(self.id()),
            " [ ] ",
            |item_index| {
                if self.is_checked(item_index) {
                    'X'
                } else {
                    ' '
                }
            },
        );
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent { code, .. })
                if matches!(
                    code,
                    KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
                ) =>
            {
                let _ = self.cluster.move_selection(*code);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.toggle_item(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            Event::Key(key) if self.cluster.activate_mnemonic(*key) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.toggle_item(item);
                }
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
        if self.id() != target {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item.filter(|item| self.cluster.item_enabled(*item)) {
                    self.cluster.set_selected(item);
                    self.cluster.pressed_item = Some(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { .. } | MouseEvent::Drag { .. } => EventResult::handled(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.cluster.pressed_item;
                self.cluster.pressed_item = None;
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item
                    .filter(|item| self.cluster.item_enabled(*item))
                    .filter(|item| Some(*item) == was_pressed)
                {
                    self.cluster.set_selected(item);
                    self.toggle_item(item);
                }
                EventResult::handled()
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
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id() != target {
            return false;
        }

        self.cluster.pressed_item = None;
        true
    }

    fn toggle_item(&mut self, index: usize) {
        if let Some(mask) = self.mask_for(index) {
            self.value ^= mask;
        }
    }

    pub(super) fn set_checked(&mut self, index: usize, checked: bool) {
        let Some(mask) = self.mask_for(index) else {
            return;
        };

        if checked {
            self.value |= mask;
        } else {
            self.value &= !mask;
        }
    }

    fn clear_unused_bits(&mut self) {
        let item_count = self.cluster.items.len().min(u32::BITS as usize);
        self.value &= match item_count {
            0 => 0,
            count if count == u32::BITS as usize => u32::MAX,
            count => (1_u32 << count) - 1,
        };
    }

    fn mask_for(&self, index: usize) -> Option<u32> {
        (index < self.cluster.items.len() && index < u32::BITS as usize).then(|| 1_u32 << index)
    }
}

/// A multi-state checkbox group.
///
/// Each item owns a small state field inside one packed `u32` value. FVision
/// cycles these states downward through a marker table, so this widget keeps
/// the same packed representation instead of flattening it into separate
/// booleans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiCheckBoxes {
    pub(super) cluster: ClusterState,
    value: u32,
    bits_per_item: u8,
    state_count: u8,
    marker_states: Vec<char>,
}

impl MultiCheckBoxes {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
        bits_per_item: u8,
        marker_states: impl Into<String>,
    ) -> Self {
        let theme = Theme::default();
        let marker_states: Vec<char> = marker_states.into().chars().collect();
        let bits_per_item = bits_per_item.max(1);
        let state_count = marker_states.len().clamp(1, u8::MAX as usize) as u8;
        Self {
            cluster: ClusterState::new(id, bounds, items, &theme.desktop_controls),
            value: 0,
            bits_per_item,
            state_count,
            marker_states,
        }
    }
    #[must_use]
    pub fn new(
        id: WidgetId,
        items: impl IntoIterator<Item = impl Into<String>>,
        bits_per_item: u8,
        marker_states: impl Into<String>,
    ) -> Self {
        Self::with_bounds(id, Rect::default(), items, bits_per_item, marker_states)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.cluster.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.cluster.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.cluster.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.cluster.selected()
    }

    #[must_use]
    pub const fn value(&self) -> u32 {
        self.value
    }

    #[must_use]
    pub const fn bits_per_item(&self) -> u8 {
        self.bits_per_item
    }

    #[must_use]
    pub const fn state_count(&self) -> u8 {
        self.state_count
    }

    #[must_use]
    pub fn state_for(&self, index: usize) -> u8 {
        self.mask_and_shift_for(index)
            .map_or(0, |(mask, shift)| ((self.value >> shift) & mask) as u8)
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.cluster.set_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.cluster.set_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.cluster.set_item_enabled(index, false);
        self
    }

    #[must_use]
    pub fn with_value(mut self, value: u32) -> Self {
        self.value = value;
        self.clear_unused_bits();
        self
    }

    pub(super) fn set_value(&mut self, value: u32) {
        self.value = value;
        self.clear_unused_bits();
    }

    pub(super) fn is_focusable(&self) -> bool {
        self.cluster.is_focusable()
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.cluster.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.cluster.draw_multibox(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused == Some(self.id()),
            " [ ] ",
            |item_index| self.marker_for_state(self.state_for(item_index)),
        );
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent { code, .. })
                if matches!(
                    code,
                    KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
                ) =>
            {
                let _ = self.cluster.move_selection(*code);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.cycle_item(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            Event::Key(key) if self.cluster.activate_mnemonic(*key) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.cycle_item(item);
                }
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
        if self.id() != target {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item.filter(|item| self.cluster.item_enabled(*item)) {
                    self.cluster.set_selected(item);
                    self.cluster.pressed_item = Some(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { .. } | MouseEvent::Drag { .. } => EventResult::handled(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.cluster.pressed_item;
                self.cluster.pressed_item = None;
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item
                    .filter(|item| self.cluster.item_enabled(*item))
                    .filter(|item| Some(*item) == was_pressed)
                {
                    self.cluster.set_selected(item);
                    self.cycle_item(item);
                }
                EventResult::handled()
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
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id() != target {
            return false;
        }

        self.cluster.pressed_item = None;
        true
    }

    fn cycle_item(&mut self, index: usize) {
        let current = self.state_for(index) as i16 - 1;
        let next = if current >= self.state_count as i16 || current < 0 {
            self.state_count.saturating_sub(1)
        } else {
            current as u8
        };
        self.set_state(index, next);
    }

    fn set_state(&mut self, index: usize, state: u8) {
        let Some((mask, shift)) = self.mask_and_shift_for(index) else {
            return;
        };

        let bounded = state
            .min(self.max_encodable_state())
            .min(self.state_count.saturating_sub(1));
        self.value = (self.value & !(mask << shift)) | ((u32::from(bounded) & mask) << shift);
    }

    fn marker_for_state(&self, state: u8) -> char {
        self.marker_states
            .get(state as usize)
            .copied()
            .unwrap_or(' ')
    }

    fn clear_unused_bits(&mut self) {
        let used_bits = self
            .cluster
            .items
            .len()
            .saturating_mul(self.bits_per_item as usize)
            .min(u32::BITS as usize);
        self.value &= match used_bits {
            0 => 0,
            bits if bits == u32::BITS as usize => u32::MAX,
            bits => (1_u32 << bits) - 1,
        };
    }

    fn max_encodable_state(&self) -> u8 {
        if self.bits_per_item >= u8::BITS as u8 {
            u8::MAX
        } else {
            ((1_u16 << self.bits_per_item) - 1) as u8
        }
    }

    fn mask_and_shift_for(&self, index: usize) -> Option<(u32, u32)> {
        let shift = index.checked_mul(self.bits_per_item as usize)?;
        if index >= self.cluster.items.len()
            || shift >= u32::BITS as usize
            || self.bits_per_item == 0
            || self.bits_per_item > u32::BITS as u8
        {
            return None;
        }

        let mask = if self.bits_per_item as u32 >= u32::BITS {
            u32::MAX
        } else {
            (1_u32 << self.bits_per_item) - 1
        };
        Some((mask, shift as u32))
    }
}

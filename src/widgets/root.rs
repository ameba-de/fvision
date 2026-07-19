use crate::core::{
    Cell, CommandId, Event, KeyCode, KeyEvent, LayoutChildOptions, LayoutInvalidation, Modifiers,
    MouseButton, MouseEvent, Point, Rect, Surface, Theme,
};
use std::{
    cell::{Cell as FlagCell, RefCell},
    collections::BTreeMap,
};

use super::commands::{
    CommandContext, command_set_insert, command_set_remove, default_command_set,
};
use super::events::{EventResult, Feedback, FeedbackUpdate};
use super::history::{DropDownPopupData, HistorySpec, HistoryWindow, PopupTarget};
use super::identity::{HistoryId, WidgetId};
use super::menu::{
    EventDispatch, MenuBarAction, MenuPopup, PopupAction, PopupDispatch, PopupStack,
};
use super::widget_node::{RetainedMutationProbe, child_contains_target};
use super::{
    ActionRegistry, CommandPaletteEntry, CommandPaletteOptions, EditorTabInput, HelpContext,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, MenuBar, NO_HELP_CONTEXT, ParamTextArg, SHADOW_OFFSET_X,
    SHADOW_OFFSET_Y, StatusLine, WidgetNode,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowListEntry {
    pub id: WidgetId,
    pub title: String,
    pub hidden: bool,
}

/// The root of the retained tree.
///
/// The root establishes the coordinate space that a rendered surface covers and
/// owns the top-level widgets that will later correspond to desktop contents.
#[derive(Debug, Clone)]
pub struct Root {
    pub(super) bounds: Rect,
    pub(super) theme: Theme,
    pub(super) children: Vec<WidgetNode>,
    pub(super) top_level_focus_order: Vec<WidgetId>,
    pub(super) command_set: Vec<u32>,
    pub(super) command_set_default_enabled: bool,
    pub(super) background: Cell,
    pub(super) focused: Option<WidgetId>,
    pub(super) modal_child: Option<WidgetId>,
    pub(super) pre_modal_focus: Option<Option<WidgetId>>,
    pub(super) pointer_capture: Option<WidgetId>,
    pub(super) feedback: Option<Feedback>,
    pub(super) clipboard: Option<String>,
    pub(super) menu_bar: Option<MenuBar>,
    pub(super) menu_popup: PopupStack,
    pub(super) status_line: Option<StatusLine>,
    pub(super) history_store: BTreeMap<HistoryId, Vec<String>>,
    pub(super) history_popup: Option<HistoryWindow>,
    pub(super) history_popup_target: Option<PopupTarget>,
    pub(super) full_repaint_requested: FlagCell<bool>,
    pub(super) render_cache_dirty: FlagCell<bool>,
    pub(super) render_cache: RefCell<Option<Surface>>,
    pub(super) render_damage: RefCell<Vec<Rect>>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct RootRenderCacheMetrics {
    pub(super) rebuilt: bool,
    pub(super) damage_regions: usize,
    pub(super) damage_cells: u32,
}

impl Root {
    pub(super) const MAX_RENDER_DAMAGE_REGIONS: usize = 16;

    #[must_use]
    pub fn new(bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            bounds,
            theme,
            children: Vec::new(),
            top_level_focus_order: Vec::new(),
            command_set: default_command_set(),
            command_set_default_enabled: true,
            background: Cell::new(theme.background_pattern.to_string(), theme.background_style),
            focused: None,
            modal_child: None,
            pre_modal_focus: None,
            pointer_capture: None,
            feedback: None,
            clipboard: None,
            menu_bar: None,
            menu_popup: PopupStack::default(),
            status_line: None,
            history_store: BTreeMap::new(),
            history_popup: None,
            history_popup_target: None,
            full_repaint_requested: FlagCell::new(false),
            render_cache_dirty: FlagCell::new(true),
            render_cache: RefCell::new(None),
            render_damage: RefCell::new(Vec::new()),
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Installs a new global theme for existing and future widgets.
    ///
    /// The root owns theme propagation because it is the one place that sees
    /// the whole retained tree, menu chrome, and desktop background together.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.background = Cell::new(theme.background_pattern.to_string(), theme.background_style);
        self.full_repaint_requested.set(true);
        self.mark_render_dirty();
        let content_bounds = self.content_bounds();
        for child in &mut self.children {
            child.apply_theme(&theme);
            child.refresh_retained_layout();
            child.apply_mount_layout(content_bounds);
        }
        if let Some(menu_bar) = self.menu_bar.as_mut() {
            menu_bar.apply_theme(&theme);
        }
        if let Some(status_line) = self.status_line.as_mut() {
            status_line.apply_theme(&theme);
        }
        for popup in &mut self.menu_popup.0 {
            popup.apply_theme(&theme);
        }
        if let Some(history_popup) = self.history_popup.as_mut() {
            history_popup.apply_theme(&theme);
        }
    }

    pub(crate) fn take_full_repaint_requested(&self) -> bool {
        self.full_repaint_requested.replace(false)
    }

    pub(super) fn mark_render_dirty(&self) {
        self.render_cache_dirty.set(true);
        self.render_damage.borrow_mut().clear();
    }

    pub(super) fn invalidate_render_cache(&self) {
        self.render_cache_dirty.set(true);
        *self.render_cache.borrow_mut() = None;
        self.render_damage.borrow_mut().clear();
    }

    pub(super) fn mark_render_damage(&self, damage: Rect) {
        if self.render_cache_dirty.get() {
            return;
        }
        if self.render_cache.borrow().is_none() {
            self.mark_render_dirty();
            return;
        }
        if let Some(damage) = damage.intersect(self.bounds) {
            self.render_damage.borrow_mut().push(damage);
        }
    }

    pub(super) fn mark_status_line_damage(&self) {
        if self.status_line.is_some() {
            self.mark_render_damage(self.status_line_bounds());
        }
    }

    pub(super) fn expanded_top_level_damage(&self, bounds: Rect) -> Option<Rect> {
        let absolute = bounds.translate(self.bounds.origin.x, self.bounds.origin.y);
        let expanded = Rect::new(
            absolute.left(),
            absolute.top(),
            absolute.size.width.saturating_add(SHADOW_OFFSET_X as u16),
            absolute.size.height.saturating_add(SHADOW_OFFSET_Y as u16),
        );
        expanded.intersect(self.bounds)
    }

    pub(super) fn mark_top_level_damage(&self, before: Rect, after: Rect) {
        if let Some(before) = self.expanded_top_level_damage(before) {
            self.mark_render_damage(before);
        }
        if let Some(after) = self.expanded_top_level_damage(after) {
            self.mark_render_damage(after);
        }
    }

    pub(super) fn mark_widget_damage(&self, target: WidgetId) {
        if let Some(index) = self
            .children
            .iter()
            .position(|child| child_contains_target(child, target))
            && let Some(damage) = self.expanded_top_level_damage(self.children[index].bounds())
        {
            self.mark_render_damage(damage);
        }
    }

    pub(super) fn mark_exact_widget_damage(&self, target: WidgetId) {
        let damage = self.children.iter().rev().find_map(|child| {
            child.absolute_damage_bounds_for(target, self.bounds.origin, self.bounds)
        });
        if let Some(damage) = damage {
            self.mark_render_damage(damage);
        } else {
            self.mark_widget_damage(target);
        }
    }

    pub(super) fn top_level_index_for(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .position(|child| child_contains_target(child, target))
    }

    pub(super) fn mark_focus_damage(&self, previous: Option<WidgetId>, current: Option<WidgetId>) {
        let previous_top = previous.and_then(|target| self.top_level_index_for(target));
        let current_top = current.and_then(|target| self.top_level_index_for(target));
        let use_exact_damage = previous_top == current_top;

        if let Some(previous) = previous {
            if use_exact_damage {
                self.mark_exact_widget_damage(previous);
            } else {
                self.mark_widget_damage(previous);
            }
        }
        if let Some(current) = current {
            if use_exact_damage {
                self.mark_exact_widget_damage(current);
            } else {
                self.mark_widget_damage(current);
            }
        }
    }

    pub(super) fn mark_command_state_damage(&self) {
        for child in &self.children {
            if let Some(damage) = self.expanded_top_level_damage(child.bounds()) {
                self.mark_render_damage(damage);
            }
        }
        if self.menu_bar.is_some() {
            self.mark_render_damage(self.menu_bar_bounds());
        }
        self.mark_status_line_damage();
        if self.menu_popup.is_some() {
            self.mark_render_dirty();
        }
    }

    pub(super) fn coalesced_render_damage(mut damage: Vec<Rect>) -> Vec<Rect> {
        damage.retain(|rect| !rect.size.is_empty());
        damage.sort_by_key(|rect| (rect.top(), rect.left(), rect.bottom(), rect.right()));

        let mut merged: Vec<Rect> = Vec::new();
        'next_damage: for rect in damage {
            for existing in &mut merged {
                if Self::rects_touch_or_overlap(*existing, rect) {
                    *existing = Self::union_rect(*existing, rect);
                    continue 'next_damage;
                }
            }
            merged.push(rect);
        }

        let mut index = 0;
        while index < merged.len() {
            let mut other_index = index + 1;
            while other_index < merged.len() {
                if Self::rects_touch_or_overlap(merged[index], merged[other_index]) {
                    merged[index] = Self::union_rect(merged[index], merged[other_index]);
                    merged.remove(other_index);
                } else {
                    other_index += 1;
                }
            }
            index += 1;
        }

        if merged.len() > Self::MAX_RENDER_DAMAGE_REGIONS {
            let union = merged
                .into_iter()
                .reduce(Self::union_rect)
                .expect("damage list is non-empty after threshold check");
            return vec![union];
        }

        merged
    }

    pub(super) fn rects_touch_or_overlap(a: Rect, b: Rect) -> bool {
        let x_overlaps = a.left() < b.right() && b.left() < a.right();
        let y_overlaps = a.top() < b.bottom() && b.top() < a.bottom();
        let x_touches_or_overlaps = a.left() <= b.right() && b.left() <= a.right();
        let y_touches_or_overlaps = a.top() <= b.bottom() && b.top() <= a.bottom();

        (x_touches_or_overlaps && y_overlaps) || (x_overlaps && y_touches_or_overlaps)
    }

    pub(super) fn union_rect(a: Rect, b: Rect) -> Rect {
        let left = a.left().min(b.left());
        let top = a.top().min(b.top());
        let right = a.right().max(b.right());
        let bottom = a.bottom().max(b.bottom());
        Rect::new(left, top, (right - left) as u16, (bottom - top) as u16)
    }

    /// Updates the root coordinate space after the terminal itself changes.
    ///
    /// Resizing is a terminal-level concern, so the root treats it as a layout
    /// reset point: transient chrome like popups and pointer capture are
    /// cleared because their coordinates are no longer trustworthy.
    pub(crate) fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.invalidate_render_cache();
        let desktop_bounds = self.content_bounds();
        for child in &mut self.children {
            child.apply_root_resize(desktop_bounds);
        }
        self.pointer_capture = None;
        self.reset_menu_state();
        self.history_popup = None;
        self.history_popup_target = None;
        self.ensure_focus();
    }

    pub fn push_child(&mut self, child: impl Into<WidgetNode>) {
        self.mark_render_dirty();
        let mut child = child.into();
        let child_id = child.id();
        child.update_desktop_bounds(self.content_bounds());
        child.apply_theme(&self.theme);
        child.apply_mount_layout(self.content_bounds());
        let commands = CommandContext::new(
            &self.command_set,
            self.command_set_default_enabled,
            self.clipboard.is_some(),
        );
        child.sync_button_disabled_states(commands);
        self.children.push(child);
        self.register_top_level_focus_order(child_id);
        self.ensure_focus();
    }

    /// Inserts one child as the active modal view.
    ///
    /// While a modal child is active, keyboard focus, hit testing, and focus
    /// traversal stay confined to that one top-level subtree.
    pub fn begin_modal(&mut self, child: WidgetNode) -> bool {
        if self.modal_child.is_some() {
            return false;
        }

        self.mark_render_dirty();
        let mut child = child;
        child.apply_root_resize(self.content_bounds());
        let modal_id = child.id();
        self.pre_modal_focus = Some(self.focused);
        self.pointer_capture = None;
        self.reset_menu_state();
        self.history_popup = None;
        self.history_popup_target = None;
        self.push_child(child);
        self.modal_child = Some(modal_id);
        self.ensure_focus();
        true
    }

    /// Removes the active modal child and restores pre-modal focus when
    /// possible.
    pub fn end_modal(&mut self, target: WidgetId) -> bool {
        if self.modal_child != Some(target) {
            return false;
        }

        let Some(target_index) = self.children.iter().position(|child| child.id() == target) else {
            self.modal_child = None;
            self.pre_modal_focus = None;
            self.ensure_focus();
            return false;
        };

        self.pointer_capture = None;
        self.unregister_top_level_focus_order(target);
        self.children.remove(target_index);
        self.mark_render_dirty();
        self.modal_child = None;
        let restore_focus = self.pre_modal_focus.take().flatten();
        self.ensure_focus();
        if let Some(restore_focus) = restore_focus
            && self.focusable_ids().contains(&restore_focus)
        {
            self.change_focus(Some(restore_focus));
        }
        true
    }

    #[must_use]
    pub const fn modal_child(&self) -> Option<WidgetId> {
        self.modal_child
    }

    pub fn set_status_line(&mut self, status_line: StatusLine) {
        self.mark_render_dirty();
        let mut status_line = status_line;
        status_line.apply_theme(&self.theme);
        self.status_line = Some(status_line);
    }

    #[must_use]
    pub fn status_line(&self) -> Option<&StatusLine> {
        self.status_line.as_ref()
    }

    pub fn set_menu_bar(&mut self, menu_bar: MenuBar) {
        self.mark_render_dirty();
        let mut menu_bar = menu_bar;
        menu_bar.apply_theme(&self.theme);
        self.menu_bar = Some(menu_bar);
    }

    #[must_use]
    pub fn menu_bar(&self) -> Option<&MenuBar> {
        self.menu_bar.as_ref()
    }

    #[must_use]
    pub const fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    /// Reports whether a retained widget participates in the currently
    /// visible branch hierarchy.
    #[must_use]
    pub fn is_widget_active(&self, target: WidgetId) -> bool {
        self.children
            .iter()
            .any(|child| child.contains_active_id(target))
    }

    pub(crate) fn accepts_retained_mutation(
        &self,
        target: WidgetId,
        probe: RetainedMutationProbe,
    ) -> bool {
        self.children
            .iter()
            .any(|child| child.accepts_retained_mutation(target, probe))
    }

    #[cfg(test)]
    pub(crate) fn render_invalidation_state_for_test(&self) -> (bool, usize) {
        (
            self.render_cache_dirty.get(),
            self.render_damage.borrow().len(),
        )
    }

    #[cfg(test)]
    pub(crate) fn widget_bounds_for_test(&self, target: WidgetId) -> Option<Rect> {
        self.children
            .iter()
            .rev()
            .find_map(|child| child.absolute_bounds_for(target, self.bounds.origin, self.bounds))
    }

    /// Moves keyboard focus to a specific widget if it is currently focusable.
    ///
    /// This gives applications an explicit way to choose the startup focus of
    /// composite screens instead of relying entirely on top-level insertion
    /// order.
    pub fn set_focus(&mut self, target: WidgetId) {
        self.ensure_focus();
        if self.focusable_ids().contains(&target) {
            self.activate_focus(Some(target));
        }
    }

    /// Replaces the FVision shared command set.
    pub fn set_commands<I>(&mut self, commands: I)
    where
        I: IntoIterator<Item = CommandId>,
    {
        let mut next = Vec::new();
        for command in commands {
            let _ = command_set_insert(&mut next, false, command);
        }
        if self.command_set != next || self.command_set_default_enabled {
            self.command_set = next;
            self.command_set_default_enabled = false;
            self.sync_button_disabled_states();
            self.full_repaint_requested.set(true);
            self.mark_render_dirty();
        }
    }

    /// Enables one or more commands in the shared FVision command set.
    pub fn enable_commands<I>(&mut self, commands: I)
    where
        I: IntoIterator<Item = CommandId>,
    {
        let mut changed = false;
        for command in commands {
            changed |= command_set_insert(
                &mut self.command_set,
                self.command_set_default_enabled,
                command,
            );
        }
        if changed {
            self.sync_button_disabled_states();
            self.mark_command_state_damage();
        }
    }

    /// Disables one or more commands in the shared FVision command set.
    pub fn disable_commands<I>(&mut self, commands: I)
    where
        I: IntoIterator<Item = CommandId>,
    {
        let mut changed = false;
        for command in commands {
            changed |= command_set_remove(
                &mut self.command_set,
                self.command_set_default_enabled,
                command,
            );
        }
        if changed {
            self.sync_button_disabled_states();
            self.mark_command_state_damage();
        }
    }

    /// Convenience wrapper matching FVision's `SetCmdState`.
    pub fn set_cmd_state<I>(&mut self, commands: I, enable: bool)
    where
        I: IntoIterator<Item = CommandId>,
    {
        if enable {
            self.enable_commands(commands);
        } else {
            self.disable_commands(commands);
        }
    }

    /// Adds one entry to an FVision history list.
    ///
    /// This is useful for examples, tests, and applications that want to seed
    /// known history values before the user opens a linked history chooser.
    pub fn add_history_entry(&mut self, history_id: HistoryId, text: &str) {
        self.history_add(history_id, text);
        self.mark_render_dirty();
    }

    /// Reads the current contents of a specific input-like widget.
    ///
    /// This is primarily useful for examples and small applications that want
    /// to react to dialog state without reaching into the retained tree.
    #[must_use]
    pub fn input_line_text_value(&self, target: WidgetId) -> Option<String> {
        self.input_line_text(target)
    }

    /// Replaces the contents of an input-like widget by id.
    ///
    /// Declarative runtimes use this as a retained mutation target; ordinary
    /// applications may also use it when synchronizing external state.
    pub fn set_input_line_text_value(&mut self, target: WidgetId, text: &str) -> bool {
        for child in &mut self.children {
            if let Some(feedback) = child.set_input_line_text(target, text) {
                if let Some(feedback) = feedback {
                    self.apply_feedback_update(feedback);
                }
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Reads the resolved selection from a file dialog by widget id.
    ///
    /// The returned value uses the dialog's current directory plus the active
    /// file-name field, so callers do not need to reconstruct relative paths
    /// themselves after a modal file chooser closes.
    #[must_use]
    pub fn file_dialog_selected_path_value(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.file_dialog_selected_path_owned(target))
    }

    /// Reads the selected item index from a radio-button style cluster by id.
    #[must_use]
    pub fn radio_buttons_selected_value(&self, target: WidgetId) -> Option<usize> {
        self.radio_buttons_selected(target)
    }

    /// Reads the selected item index from a compact dropdown by id.
    #[must_use]
    pub fn drop_down_selected_value(&self, target: WidgetId) -> Option<usize> {
        self.drop_down_selected(target)
    }

    /// Selects an item in a retained dropdown by widget id.
    pub fn set_drop_down_selected_value(&mut self, target: WidgetId, selected: usize) -> bool {
        for child in &mut self.children {
            if child.set_drop_down_selected(target, selected) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Sets the selected radio index or packed check-state value by widget id.
    pub fn set_cluster_value(&mut self, target: WidgetId, value: u32) -> bool {
        for child in &mut self.children {
            if child.set_cluster_value(target, value) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Reads a radio selection or packed check-state value by widget id.
    #[must_use]
    pub fn cluster_value(&self, target: WidgetId) -> Option<u32> {
        self.children
            .iter()
            .find_map(|child| child.cluster_value_owned(target))
    }

    /// Moves a retained list selection without replacing its rows.
    pub fn set_list_selected_value(&mut self, target: WidgetId, selected: usize) -> bool {
        for child in &mut self.children {
            if child.set_list_selected(target, selected) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Reads the selected row of a retained list control by widget id.
    #[must_use]
    pub fn list_selected_value(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .find_map(|child| child.list_selected_owned(target))
    }

    /// Replaces the rows of a retained list control by widget id.
    pub fn set_list_items(&mut self, target: WidgetId, items: &[String]) -> bool {
        for child in &mut self.children {
            if child.set_list_items(target, items) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    fn apply_list_mutation(
        &mut self,
        target: WidgetId,
        mutation: super::widget_node::ListMutation,
    ) -> bool {
        for child in &mut self.children {
            if child.apply_list_mutation(target, &mutation) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    pub fn insert_list_item(&mut self, target: WidgetId, index: usize, item: String) -> bool {
        self.apply_list_mutation(
            target,
            super::widget_node::ListMutation::Insert { index, item },
        )
    }

    pub fn remove_list_item(&mut self, target: WidgetId, index: usize) -> bool {
        self.apply_list_mutation(target, super::widget_node::ListMutation::Remove { index })
    }

    pub fn replace_list_item(&mut self, target: WidgetId, index: usize, item: String) -> bool {
        self.apply_list_mutation(
            target,
            super::widget_node::ListMutation::Replace { index, item },
        )
    }

    pub fn move_list_item(&mut self, target: WidgetId, from: usize, to: usize) -> bool {
        self.apply_list_mutation(target, super::widget_node::ListMutation::Move { from, to })
    }

    /// Reads the rows of a retained list control by widget id.
    #[must_use]
    pub fn list_items_value(&self, target: WidgetId) -> Option<Vec<String>> {
        self.children
            .iter()
            .find_map(|child| child.list_items_owned(target))
    }

    /// Replaces the hierarchy of a retained tree control by widget id.
    pub fn set_tree_root(&mut self, target: WidgetId, tree: &super::TreeViewNode) -> bool {
        for child in &mut self.children {
            if child.set_tree_root(target, tree) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    fn apply_tree_mutation(
        &mut self,
        target: WidgetId,
        mutation: super::widget_node::TreeMutation,
    ) -> bool {
        for child in &mut self.children {
            if child.apply_tree_mutation(target, &mutation) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    pub fn insert_tree_node(
        &mut self,
        target: WidgetId,
        parent: Vec<usize>,
        index: usize,
        node: super::TreeViewNode,
    ) -> bool {
        self.apply_tree_mutation(
            target,
            super::widget_node::TreeMutation::Insert {
                parent,
                index,
                node,
            },
        )
    }

    pub fn remove_tree_node(&mut self, target: WidgetId, parent: Vec<usize>, index: usize) -> bool {
        self.apply_tree_mutation(
            target,
            super::widget_node::TreeMutation::Remove { parent, index },
        )
    }

    pub fn replace_tree_node(
        &mut self,
        target: WidgetId,
        path: Vec<usize>,
        node: super::TreeViewNode,
    ) -> bool {
        self.apply_tree_mutation(
            target,
            super::widget_node::TreeMutation::Replace { path, node },
        )
    }

    pub fn move_tree_node(
        &mut self,
        target: WidgetId,
        parent: Vec<usize>,
        from: usize,
        to: usize,
    ) -> bool {
        self.apply_tree_mutation(
            target,
            super::widget_node::TreeMutation::Move { parent, from, to },
        )
    }

    #[must_use]
    pub fn tree_selected_key_value(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.tree_selected_key_owned(target))
    }

    #[must_use]
    pub fn tree_key_expanded_value(&self, target: WidgetId, key: &str) -> Option<bool> {
        self.children
            .iter()
            .find_map(|child| child.tree_key_expanded(target, key))
    }

    pub fn set_tree_selected_key(&mut self, target: WidgetId, key: &str) -> bool {
        for child in &mut self.children {
            if child.set_tree_selected_key(target, key) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    pub fn set_tree_key_expanded(&mut self, target: WidgetId, key: &str, expanded: bool) -> bool {
        for child in &mut self.children {
            if child.set_tree_key_expanded(target, key, expanded) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Reads the current bit mask from a checkbox-style cluster by id.
    #[must_use]
    pub fn check_boxes_checked_mask_value(&self, target: WidgetId) -> Option<u32> {
        self.check_boxes_checked_mask(target)
    }

    /// Reads the selected directory from a change-directory dialog by widget
    /// id, including the trailing separator FVision returns from `SelectDir`.
    #[must_use]
    pub fn change_directory_dialog_selected_directory_value(
        &self,
        target: WidgetId,
    ) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.change_directory_dialog_selected_directory_owned(target))
    }

    /// Reads the current edited item set from a list dialog by widget id.
    #[must_use]
    pub fn list_dialog_items_value(&self, target: WidgetId) -> Option<Vec<String>> {
        self.children
            .iter()
            .find_map(|child| child.list_dialog_items_owned(target))
    }

    /// Reads the currently selected row index from a list dialog by widget id.
    #[must_use]
    pub fn list_dialog_selected_value(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .find_map(|child| child.list_dialog_selected_owned(target))
    }

    /// Reads the currently edited theme from a color dialog by widget id.
    #[must_use]
    pub fn color_dialog_theme_value(&self, target: WidgetId) -> Option<Theme> {
        self.children
            .iter()
            .find_map(|child| child.color_dialog_theme_owned(target))
    }

    /// Reads the currently selected command from a command palette by widget
    /// id.
    #[must_use]
    pub fn command_palette_selected_value(&self, target: WidgetId) -> Option<CommandId> {
        self.children
            .iter()
            .find_map(|child| child.command_palette_selected_command_owned(target))
    }

    /// Returns ordinary top-level windows/edit-windows in stable traversal
    /// order for FVision Window List helpers.
    #[must_use]
    pub fn top_level_window_entries(&self) -> Vec<WindowListEntry> {
        let mut entries = Vec::new();
        for ordered_id in &self.top_level_focus_order {
            if let Some(child) = self
                .children
                .iter()
                .find(|child| child.id() == *ordered_id && child.is_tileable_window_shell())
                && let Some(title) = child.window_list_title()
            {
                entries.push(WindowListEntry {
                    id: child.id(),
                    title: title.to_string(),
                    hidden: child.is_hidden_window_shell(),
                });
            }
        }
        for child in &self.children {
            if child.is_tileable_window_shell()
                && !entries.iter().any(|entry| entry.id == child.id())
                && let Some(title) = child.window_list_title()
            {
                entries.push(WindowListEntry {
                    id: child.id(),
                    title: title.to_string(),
                    hidden: child.is_hidden_window_shell(),
                });
            }
        }
        entries
    }

    /// Focuses and raises an ordinary top-level window/edit-window by id.
    pub fn activate_top_level_window(&mut self, id: WidgetId) -> bool {
        let Some(index) = self
            .children
            .iter()
            .position(|child| child.id() == id && child.is_tileable_window_shell())
        else {
            return false;
        };

        if self.children[index].show_window_shell() {
            self.mark_render_dirty();
        }
        let Some(focus) = self.children[index].first_focusable() else {
            return false;
        };
        self.activate_focus(Some(focus));
        self.mark_render_dirty();
        true
    }

    /// Focuses and raises the visible ordinary top-level window/edit-window
    /// carrying an FVision window number.
    pub fn activate_top_level_window_number(&mut self, number: u16) -> bool {
        if !(1..10).contains(&number) {
            return false;
        }

        let Some(id) = self
            .children
            .iter()
            .rev()
            .find(|child| child.is_visible_window_shell() && child.window_number() == number)
            .map(WidgetNode::id)
        else {
            return false;
        };

        self.activate_top_level_window(id)
    }

    /// Reports whether a command is currently enabled according to the same
    /// root-level availability logic used by menus and the status line.
    #[must_use]
    pub fn is_command_enabled(&self, command: CommandId) -> bool {
        Self::is_command_enabled_for_children(
            CommandContext::new(
                &self.command_set,
                self.command_set_default_enabled,
                self.clipboard.is_some(),
            ),
            &self.children,
            self.focused,
            self.modal_child,
            command,
        )
    }

    /// Builds command-palette entries from the installed menu bar and the
    /// currently active status-line definition using default options.
    ///
    /// Entries keep the user-visible, mnemonic-stripped captions from the
    /// existing command surfaces. Static disabled menu/status items are skipped
    /// here; dynamic command availability is still checked when the palette is
    /// executed through [`crate::app::Application::command_palette_with_drivers`].
    #[must_use]
    pub fn command_palette_entries(&self) -> Vec<CommandPaletteEntry> {
        self.command_palette_entries_with_options(CommandPaletteOptions::default())
    }

    /// Builds command-palette entries from the installed command surfaces.
    #[must_use]
    pub fn command_palette_entries_with_options(
        &self,
        options: CommandPaletteOptions,
    ) -> Vec<CommandPaletteEntry> {
        self.collect_command_palette_entries(options, None)
    }

    /// Builds command-palette entries from the installed command surfaces and
    /// then supplements them with registry metadata/actions.
    ///
    /// Entries already present on menu/status surfaces keep their visible
    /// captions; registry metadata fills missing full labels, hotkeys, and
    /// keywords. Registry-only commands are appended after surface commands.
    #[must_use]
    pub fn command_palette_entries_with_actions(
        &self,
        actions: &ActionRegistry,
        options: CommandPaletteOptions,
    ) -> Vec<CommandPaletteEntry> {
        self.collect_command_palette_entries(options, Some(actions))
    }

    pub(super) fn collect_command_palette_entries(
        &self,
        options: CommandPaletteOptions,
        actions: Option<&ActionRegistry>,
    ) -> Vec<CommandPaletteEntry> {
        let mut entries = Vec::new();
        let mut seen_commands = BTreeMap::new();

        if options.include_menu
            && let Some(menu_bar) = &self.menu_bar
        {
            menu_bar.collect_command_palette_entries(options, &mut entries, &mut seen_commands);
        }
        if options.include_status_line
            && let Some(status_line) = &self.status_line
        {
            status_line.collect_command_palette_entries(
                self.current_help_ctx(),
                options,
                &mut entries,
                &mut seen_commands,
            );
        }
        if let Some(actions) = actions {
            actions.collect_command_palette_entries(options, &mut entries, &mut seen_commands);
        }

        entries
    }

    /// Reads the currently selected character from a special-character dialog
    /// by widget id.
    #[must_use]
    pub fn special_char_dialog_selected_value(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.special_char_dialog_selected_owned(target))
    }

    pub(super) fn sync_button_disabled_states(&mut self) {
        let commands = CommandContext::new(
            &self.command_set,
            self.command_set_default_enabled,
            self.clipboard.is_some(),
        );
        for child in &mut self.children {
            child.sync_button_disabled_states(commands);
        }
    }

    /// Updates an FVision status text view by id.
    pub fn set_status_text(&mut self, target: WidgetId, text: impl Into<String>) -> bool {
        let text = text.into();
        for child in &mut self.children {
            if child.set_status_text(target, &text) {
                child.refresh_retained_layout();
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Updates retained static text and reflows its nearest layout ancestors.
    pub fn set_static_text(&mut self, target: WidgetId, text: impl Into<String>) -> bool {
        let text = text.into();
        for child in &mut self.children {
            let before = child.bounds();
            if child.set_static_text(target, &text) {
                child.refresh_retained_layout();
                let after = child.bounds();
                self.mark_render_damage(before);
                self.mark_render_damage(after);
                return true;
            }
        }
        false
    }

    #[must_use]
    pub fn static_text_value(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.static_text_owned(target))
    }

    /// Replaces a retained window or dialog title by widget id.
    pub fn set_window_title(&mut self, target: WidgetId, title: impl Into<String>) -> bool {
        let title = title.into();
        for child in &mut self.children {
            if child.set_window_title(target, &title) {
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Replaces one direct layout child's retained constraints and visibility.
    pub(crate) fn set_layout_child_options(
        &mut self,
        container: WidgetId,
        child: WidgetId,
        options: LayoutChildOptions,
    ) -> bool {
        for top_level in &mut self.children {
            let Some(invalidation) = top_level.set_layout_child_options(container, child, options)
            else {
                continue;
            };
            if invalidation == LayoutInvalidation::None {
                return false;
            }
            self.ensure_focus();
            self.mark_widget_damage(container);
            return true;
        }
        false
    }

    /// Updates a button's visible label by widget id.
    pub fn set_button_label(&mut self, target: WidgetId, label: impl Into<String>) -> bool {
        let label = label.into();
        for child in &mut self.children {
            if child.set_button_label(target, &label) {
                child.refresh_retained_layout();
                self.mark_exact_widget_damage(target);
                return true;
            }
        }
        false
    }

    /// Returns the active page index of a tab control by widget id.
    #[must_use]
    pub fn tab_active_page(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .find_map(|child| child.tab_active_page(target))
    }

    /// Selects a tab page by widget id.
    ///
    pub fn set_tab_active_page(&mut self, target: WidgetId, page: usize) -> bool {
        let result = self
            .children
            .iter_mut()
            .find_map(|child| child.set_tab_active_page(target, page));
        let Some(focus) = result else {
            return false;
        };
        if let Some(focus) = focus {
            self.set_focus(focus);
        }
        self.mark_exact_widget_damage(target);
        true
    }

    /// Updates a formatted parameter text view by id.
    pub fn set_param_text_args<I, T>(&mut self, target: WidgetId, params: I) -> bool
    where
        I: IntoIterator<Item = T>,
        T: Into<ParamTextArg>,
    {
        let params = params.into_iter().map(Into::into).collect::<Vec<_>>();
        for child in &mut self.children {
            if child.set_param_text_args(target, &params) {
                child.refresh_retained_layout();
                self.mark_render_dirty();
                return true;
            }
        }
        false
    }

    /// Updates a progress bar widget by id.
    ///
    /// The value is clamped into the widget's configured `min..=max` range.
    pub fn set_progress_bar_position(&mut self, target: WidgetId, position: u32) -> bool {
        for child in &mut self.children {
            if child.set_progress_bar_position(target, position) {
                self.mark_render_dirty();
                return true;
            }
        }
        false
    }

    /// Updates one of the FVision gauge-family widgets by id.
    ///
    /// Gauges are passive status views, so applications normally drive them
    /// from external state changes rather than direct input.
    pub fn set_gauge_current(&mut self, target: WidgetId, current: u32) -> bool {
        for child in &mut self.children {
            if child.set_gauge_current(target, current) {
                self.mark_render_dirty();
                return true;
            }
        }
        false
    }

    /// Updates the tab insertion mode of an editor-family widget by id.
    ///
    /// This works for standalone `Editor`, `FileEditor`, and `EditWindow`
    /// widgets. For `EditWindow`, callers may pass either the window id or the
    /// hosted editor id.
    pub fn set_editor_tab_input(&mut self, target: WidgetId, tab_input: EditorTabInput) -> bool {
        for child in &mut self.children {
            if child.set_editor_tab_input(target, tab_input) {
                self.mark_render_dirty();
                return true;
            }
        }
        false
    }

    /// Convenience wrapper that switches an editor-family widget to insert a
    /// fixed number of spaces on `Tab`.
    pub fn set_editor_tab_width(&mut self, target: WidgetId, width: u16) -> bool {
        self.set_editor_tab_input(target, EditorTabInput::Spaces(width))
    }

    #[must_use]
    pub fn feedback(&self) -> Option<&Feedback> {
        self.feedback.as_ref()
    }

    /// Reports whether the current tree contains a passive clock gadget.
    ///
    /// The application loop uses this to decide whether it should wake up for
    /// periodic redraws even when no user input arrives.
    #[must_use]
    pub fn has_live_clock(&self) -> bool {
        self.menu_bar.as_ref().is_some_and(MenuBar::show_clock)
            || self.children.iter().any(WidgetNode::contains_clock_view)
    }

    #[must_use]
    pub fn has_periodic_updates(&self) -> bool {
        self.has_live_clock() || self.children.iter().any(WidgetNode::contains_live_timer)
    }

    pub(crate) fn dispatch_periodic(&mut self) -> EventDispatch {
        if self.has_periodic_updates() {
            self.mark_render_dirty();
        }
        if let Some(modal_id) = self.modal_child {
            if let Some(command) = self
                .children
                .iter()
                .find(|child| child.id() == modal_id)
                .and_then(WidgetNode::periodic_command)
            {
                return EventDispatch::Consumed(Some(command));
            }
            return EventDispatch::Continue;
        }

        if let Some(command) = self.children.iter().find_map(WidgetNode::periodic_command) {
            return EventDispatch::Consumed(Some(command));
        }

        EventDispatch::Continue
    }

    /// Routes an event through the retained tree.
    ///
    /// Keyboard events still default to the focused widget, but pointer events
    /// use hit-testing so pointer routing follows the retained tree instead of
    /// a focus-only shortcut.
    pub(crate) fn dispatch_event(&mut self, event: &Event) -> EventDispatch {
        self.ensure_focus();

        if self.history_popup.is_some() {
            return self.handle_history_popup_event(event);
        }

        if self.modal_child.is_some() {
            return self.handle_modal_event(event);
        }

        if let Event::Command(command) = event {
            return EventDispatch::Consumed(self.handle_command_output(*command));
        }

        if self.should_handle_menu_control_key(event)
            && let Some(dispatch) = self.handle_menu_control_key(event)
        {
            return dispatch;
        }

        if let Event::Mouse(mouse) = event {
            if self.menu_bar.as_ref().is_some_and(|_| {
                self.menu_bar_bounds()
                    .contains(Self::mouse_position(*mouse))
            }) {
                return self.handle_menu_bar_event(event);
            }
            if self.menu_popup.is_some() {
                match self.handle_menu_popup_event(event) {
                    Some(PopupDispatch::Consumed(result)) => {
                        return EventDispatch::Consumed(result);
                    }
                    Some(PopupDispatch::Continue) | None => {}
                }
            }
            if self.status_line.as_ref().is_some_and(|_| {
                self.status_line_bounds()
                    .contains(Self::mouse_position(*mouse))
            }) {
                return self
                    .handle_status_line_event(event)
                    .map_or(EventDispatch::Continue, EventDispatch::Consumed);
            }
            return self
                .handle_mouse_event(*mouse)
                .map_or(EventDispatch::Continue, |command| {
                    EventDispatch::Consumed(Some(command))
                });
        }

        if self.is_top_level_menu_mnemonic(event) {
            match self.handle_menu_bar_event(event) {
                EventDispatch::Consumed(result) => return EventDispatch::Consumed(result),
                EventDispatch::Continue => {}
            }
        }

        if let Some(result) = self.handle_status_line_event(event) {
            return EventDispatch::Consumed(result);
        }

        if self.menu_popup.is_some() {
            match self.handle_menu_popup_event(event) {
                Some(PopupDispatch::Consumed(result)) => {
                    return EventDispatch::Consumed(result);
                }
                Some(PopupDispatch::Continue) | None => {}
            }
        }

        match self.handle_menu_bar_event(event) {
            EventDispatch::Consumed(result) => return EventDispatch::Consumed(result),
            EventDispatch::Continue => {}
        }

        if let Some(number) = Self::window_number_from_key(event) {
            self.activate_top_level_window_number(number);
            return EventDispatch::Consumed(None);
        }

        if let Some(command) = Self::standard_window_key_command(event)
            && self.should_handle_standard_window_key(command)
        {
            return EventDispatch::Consumed(self.handle_command_output(command));
        }

        if let Some(focus_target) = self.handle_label_hotkey(event) {
            self.change_focus(Some(focus_target));
            return EventDispatch::Consumed(None);
        }

        if let Some(focused) = self.focused
            && self.is_target_command_enabled(focused)
        {
            let focused_result = self.route_event_to(focused, event);
            if focused_result.is_handled() {
                return EventDispatch::Consumed(self.apply_event_result(focused_result));
            }
        }

        if self.try_open_history_from_focused_input(event) {
            return EventDispatch::Consumed(None);
        }

        if self.handle_focus_navigation(event) {
            return EventDispatch::Consumed(None);
        }

        EventDispatch::Continue
    }

    pub(super) fn should_handle_menu_control_key(&self, event: &Event) -> bool {
        matches!(
            event,
            Event::Key(KeyEvent {
                code: KeyCode::Escape | KeyCode::Function(10),
                modifiers,
            }) if *modifiers == crate::core::Modifiers::default()
        ) && (self.menu_popup.is_some() || self.menu_bar.as_ref().is_some_and(MenuBar::is_active))
    }

    pub(super) fn is_top_level_menu_mnemonic(&self, event: &Event) -> bool {
        let Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers:
                Modifiers {
                    alt: true,
                    shift: false,
                    control: false,
                },
        }) = event
        else {
            return false;
        };

        self.menu_bar
            .as_ref()
            .is_some_and(|menu_bar| menu_bar.has_mnemonic(*ch))
    }

    pub(super) fn standard_window_key_command(event: &Event) -> Option<CommandId> {
        let Event::Key(key) = event else {
            return None;
        };

        match key {
            KeyEvent {
                code: KeyCode::Function(3),
                modifiers:
                    Modifiers {
                        alt: true,
                        shift: false,
                        control: false,
                    },
            } => Some(CommandId::CLOSE),
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers:
                    Modifiers {
                        shift: false,
                        control: false,
                        alt: false,
                    },
            } => Some(CommandId::ZOOM),
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers:
                    Modifiers {
                        control: true,
                        shift: false,
                        alt: false,
                    },
            } => Some(CommandId::RESIZE),
            _ => None,
        }
    }

    pub(super) fn window_number_from_key(event: &Event) -> Option<u16> {
        let Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers:
                Modifiers {
                    alt: true,
                    shift: false,
                    control: false,
                },
        }) = event
        else {
            return None;
        };

        ch.to_digit(10)
            .and_then(|digit| u16::try_from(digit).ok())
            .filter(|digit| (1..10).contains(digit))
    }

    pub(super) fn should_handle_standard_window_key(&self, command: CommandId) -> bool {
        let Some(focused) = self.focused else {
            return false;
        };
        let Some(top_level) = self
            .children
            .iter()
            .find(|child| child.id() == focused || child.contains_id(focused))
        else {
            return false;
        };

        matches!(top_level, WidgetNode::Window(_) | WidgetNode::EditWindow(_))
            || (command == CommandId::CLOSE && top_level.is_dialog_shell())
    }

    pub(super) fn handle_menu_control_key(&mut self, event: &Event) -> Option<EventDispatch> {
        let Event::Key(key) = event else {
            return None;
        };

        match key.code {
            KeyCode::Escape => {
                self.mark_render_dirty();
                if self.menu_popup.is_some() {
                    self.menu_popup.pop();
                } else if let Some(menu_bar) = self.menu_bar.as_mut() {
                    menu_bar.deactivate();
                }
                Some(EventDispatch::Consumed(None))
            }
            KeyCode::Function(10) => {
                self.reset_menu_state();
                Some(EventDispatch::Consumed(None))
            }
            _ => None,
        }
    }

    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        match self.dispatch_event_with_sync(event) {
            EventDispatch::Consumed(result) => result,
            EventDispatch::Continue => None,
        }
    }

    pub(crate) fn dispatch_event_with_sync(&mut self, event: &Event) -> EventDispatch {
        let dispatch = self.dispatch_event(event);
        if matches!(dispatch, EventDispatch::Consumed(_)) {
            self.sync_button_disabled_states();
        }
        dispatch
    }

    #[must_use]
    pub fn render(&self) -> Surface {
        let mut surface = Surface::new(self.bounds.size);
        self.render_into(&mut surface);
        surface
    }

    pub(crate) fn render_cached_with<T>(&self, callback: impl FnOnce(&Surface) -> T) -> T {
        self.render_cached_with_internal::<_, _, false>(callback, |_| {})
    }

    #[cfg(test)]
    pub(super) fn render_cached_with_observer<T>(
        &self,
        callback: impl FnOnce(&Surface) -> T,
        observer: impl FnOnce(RootRenderCacheMetrics),
    ) -> T {
        self.render_cached_with_internal::<_, _, true>(callback, observer)
    }

    pub(super) fn render_cached_with_internal<T, O, const OBSERVE: bool>(
        &self,
        callback: impl FnOnce(&Surface) -> T,
        observer: O,
    ) -> T
    where
        O: FnOnce(RootRenderCacheMetrics),
    {
        let needs_rebuild = self.render_cache_dirty.get()
            || self
                .render_cache
                .borrow()
                .as_ref()
                .is_none_or(|surface| surface.size() != self.bounds.size);
        let mut metrics = RootRenderCacheMetrics::default();

        if needs_rebuild {
            let mut surface = Surface::new(self.bounds.size);
            self.render_into(&mut surface);
            *self.render_cache.borrow_mut() = Some(surface);
            self.render_cache_dirty.set(false);
            if OBSERVE {
                metrics.rebuilt = true;
            }
        } else {
            let damage = {
                let mut damage = self.render_damage.borrow_mut();
                std::mem::take(&mut *damage)
            };
            let damage = Self::coalesced_render_damage(damage);
            if OBSERVE {
                metrics.damage_regions = damage.len();
                metrics.damage_cells = damage.iter().map(Self::rect_area).sum();
            }
            if !damage.is_empty() {
                let mut cache = self.render_cache.borrow_mut();
                if let Some(surface) = cache.as_mut() {
                    for damage in damage {
                        self.render_region_into(surface, damage);
                    }
                }
            }
        }

        if OBSERVE {
            observer(metrics);
        }
        let cache = self.render_cache.borrow();
        callback(cache.as_ref().expect("render cache populated"))
    }

    pub(super) fn rect_area(rect: &Rect) -> u32 {
        u32::from(rect.size.width) * u32::from(rect.size.height)
    }

    #[must_use]
    pub fn text_cursor_position(&self) -> Option<Point> {
        if self.history_popup.is_some() {
            return None;
        }
        let content_bounds = self.content_bounds();
        self.iter_active_children().find_map(|child| {
            child.text_cursor_position(self.bounds.origin, content_bounds, self.focused)
        })
    }

    pub fn render_into(&self, surface: &mut Surface) {
        surface.set_color_table_16(self.theme.color_table_16);
        self.render_region_into(surface, self.bounds);
    }

    pub(super) fn render_region_into(&self, surface: &mut Surface, clip: Rect) {
        let Some(clip) = clip.intersect(self.bounds) else {
            return;
        };
        for y in clip.top()..clip.bottom() {
            for x in clip.left()..clip.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    self.background.clone(),
                    self.bounds.origin,
                    clip,
                );
            }
        }

        let content_bounds = self.content_bounds();

        if let Some(menu_bar) = &self.menu_bar
            && self.menu_bar_bounds().intersect(clip).is_some()
        {
            let commands = CommandContext::new(
                &self.command_set,
                self.command_set_default_enabled,
                self.clipboard.is_some(),
            );
            let focused = self.focused;
            let modal_child = self.modal_child;
            let children = &self.children;
            menu_bar.draw(
                surface,
                self.menu_bar_bounds(),
                self.bounds.origin,
                &|command| {
                    Self::is_command_enabled_for_children(
                        commands,
                        children,
                        focused,
                        modal_child,
                        command,
                    )
                },
            );
        }

        if let Some(child_clip) = content_bounds.intersect(clip) {
            for child in self.iter_visible_children() {
                child.draw(
                    surface,
                    self.bounds.origin,
                    child_clip,
                    self.bounds.origin,
                    self.focused,
                );
            }
        }

        if let Some(history_popup) = &self.history_popup
            && let Some(popup_clip) = self.content_bounds().intersect(clip)
        {
            history_popup.draw(surface, self.bounds.origin, popup_clip, &self.theme);
        }

        if let Some(popup_clip) = self.content_bounds().intersect(clip) {
            for menu_popup in self.menu_popup.iter() {
                let commands = CommandContext::new(
                    &self.command_set,
                    self.command_set_default_enabled,
                    self.clipboard.is_some(),
                );
                let focused = self.focused;
                let modal_child = self.modal_child;
                let children = &self.children;
                menu_popup.draw(surface, self.bounds.origin, popup_clip, &|command| {
                    Self::is_command_enabled_for_children(
                        commands,
                        children,
                        focused,
                        modal_child,
                        command,
                    )
                });
            }
        }

        if let Some(status_line) = &self.status_line
            && self.status_line_bounds().intersect(clip).is_some()
        {
            let commands = CommandContext::new(
                &self.command_set,
                self.command_set_default_enabled,
                self.clipboard.is_some(),
            );
            let focused = self.focused;
            let modal_child = self.modal_child;
            let children = &self.children;
            status_line.draw(
                surface,
                self.status_line_bounds(),
                self.bounds.origin,
                self.current_help_ctx(),
                self.feedback.as_ref(),
                &|command| {
                    Self::is_command_enabled_for_children(
                        commands,
                        children,
                        focused,
                        modal_child,
                        command,
                    )
                },
            );
        }
    }

    pub(super) fn ensure_focus(&mut self) {
        let ids = self.focusable_ids();

        if ids.is_empty() {
            self.change_focus(None);
            return;
        }

        if self.focused.is_none_or(|focused| !ids.contains(&focused)) {
            let preferred = self.focused.and_then(|focused| {
                self.iter_active_children()
                    .find(|child| child.contains_id(focused))
                    .and_then(|child| {
                        let mut child_ids = Vec::new();
                        child.collect_focusable_ids(&mut child_ids);
                        child_ids.into_iter().next()
                    })
            });
            self.change_focus(preferred.or_else(|| ids.first().copied()));
        }
    }

    pub(super) fn focusable_ids(&self) -> Vec<WidgetId> {
        let mut ids = Vec::new();
        for child in self.iter_active_children() {
            child.collect_focusable_ids(&mut ids);
        }
        ids
    }

    pub(super) fn focusable_ids_for_current_top_level(&self) -> Vec<WidgetId> {
        let Some(focused) = self.focused else {
            return self.focusable_ids();
        };

        self.iter_active_children()
            .find(|child| child.contains_id(focused))
            .map(|child| {
                let mut ids = Vec::new();
                child.collect_focusable_ids(&mut ids);
                ids
            })
            .unwrap_or_else(|| self.focusable_ids())
    }

    pub(super) fn handle_label_hotkey(&self, event: &Event) -> Option<WidgetId> {
        let Event::Key(key) = event else {
            return None;
        };

        self.iter_active_children()
            .find_map(|child| child.label_hotkey_target(*key))
    }

    pub(super) fn handle_focus_navigation(&mut self, event: &Event) -> bool {
        let Event::Key(key) = event else {
            return false;
        };

        match key.code {
            KeyCode::Tab if !key.modifiers.shift => {
                self.move_focus(1);
                true
            }
            KeyCode::BackTab => {
                self.move_focus(-1);
                true
            }
            KeyCode::Tab if key.modifiers.shift => {
                self.move_focus(-1);
                true
            }
            // FVision uses F6 / Shift+F6 to switch between top-level
            // views. Arrow keys belong to the focused widget and should not
            // leak into global focus traversal.
            KeyCode::Function(6) if self.modal_child.is_some() => true,
            KeyCode::Function(6) if !key.modifiers.shift => {
                self.move_top_level_focus(1);
                true
            }
            KeyCode::Function(6) if key.modifiers.shift => {
                self.move_top_level_focus(-1);
                true
            }
            _ => false,
        }
    }

    pub(super) fn move_focus(&mut self, direction: i32) {
        let ids = self.focusable_ids_for_current_top_level();
        if ids.is_empty() {
            self.change_focus(None);
            return;
        }

        let current_index = self
            .focused
            .and_then(|focused| ids.iter().position(|id| *id == focused))
            .unwrap_or(0) as i32;

        let next_index = (current_index + direction).rem_euclid(ids.len() as i32) as usize;
        self.change_focus(Some(ids[next_index]));
    }

    pub(super) fn register_top_level_focus_order(&mut self, id: WidgetId) {
        if !self.top_level_focus_order.contains(&id) {
            self.top_level_focus_order.push(id);
        }
    }

    pub(super) fn unregister_top_level_focus_order(&mut self, id: WidgetId) {
        self.top_level_focus_order.retain(|ordered| *ordered != id);
    }

    pub(super) fn top_level_focus_candidates(&self) -> Vec<(WidgetId, WidgetId)> {
        let mut candidates = Vec::new();

        for ordered_id in &self.top_level_focus_order {
            if let Some(child) = self.children.iter().find(|child| child.id() == *ordered_id) {
                if child.is_hidden_window_shell() {
                    continue;
                }
                if let Some(focusable) = child.first_focusable() {
                    candidates.push((*ordered_id, focusable));
                }
            }
        }

        for child in &self.children {
            if !self
                .top_level_focus_order
                .iter()
                .any(|ordered_id| *ordered_id == child.id())
            {
                if child.is_hidden_window_shell() {
                    continue;
                }
                if let Some(focusable) = child.first_focusable() {
                    candidates.push((child.id(), focusable));
                }
            }
        }

        candidates
    }

    pub(super) fn move_top_level_focus(&mut self, direction: i32) {
        if self.modal_child.is_some() {
            return;
        }
        let candidates = self.top_level_focus_candidates();
        if candidates.is_empty() {
            self.change_focus(None);
            return;
        }

        let current_top_level = self.focused.and_then(|focused| {
            self.children
                .iter()
                .find(|child| child.contains_id(focused))
                .map(WidgetNode::id)
        });
        let current_index = current_top_level
            .and_then(|current| {
                candidates
                    .iter()
                    .position(|(top_level, _)| *top_level == current)
            })
            .unwrap_or(0) as i32;
        let next_index = (current_index + direction).rem_euclid(candidates.len() as i32) as usize;

        self.activate_focus(Some(candidates[next_index].1));
    }

    pub(super) fn activate_focus(&mut self, new_focus: Option<WidgetId>) {
        self.change_focus(new_focus);
        if let Some(focused) = new_focus
            && let Some(index) = self
                .children
                .iter()
                .position(|child| child.contains_id(focused))
        {
            self.bring_top_level_to_front(index);
        }
    }

    pub(super) fn bring_top_level_to_front(&mut self, index: usize) -> usize {
        if index >= self.children.len() {
            return index;
        }
        let front_index = self.children.len() - 1;
        if index == front_index {
            return index;
        }

        self.mark_render_dirty();
        let child = self.children.remove(index);
        self.children.push(child);
        front_index
    }

    pub(super) fn change_focus(&mut self, new_focus: Option<WidgetId>) {
        if self.focused == new_focus {
            return;
        }

        let previous = self.focused;
        if let Some(previous) = previous {
            self.record_history_for_input(previous);
        }
        self.focused = new_focus;
        for child in &mut self.children {
            child.apply_focus_change(previous, new_focus);
        }
        self.mark_focus_damage(previous, new_focus);
        self.mark_status_line_damage();
    }

    pub(super) fn handle_mouse_event(&mut self, mouse: MouseEvent) -> Option<CommandId> {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                if let Some(captured) = self.pointer_capture {
                    let result = self.route_mouse_event_to(captured, MouseEvent::Move { position });
                    return self.apply_event_result(result);
                }

                self.cancel_pointer_interaction();

                if let Some(focus_target) = self
                    .resolve_focus_target(position)
                    .filter(|target| self.is_target_command_enabled(*target))
                {
                    self.activate_focus(Some(focus_target));
                }

                let target = self.hit_test(position)?;
                if !self.is_target_command_enabled(target) {
                    return None;
                }
                self.pointer_capture = Some(target);
                let result = self.route_mouse_event_to(target, mouse);
                self.apply_event_result(result)
            }
            MouseEvent::Move { .. } | MouseEvent::Drag { .. } => {
                let captured = self.pointer_capture?;
                let result = self.route_mouse_event_to(captured, mouse);
                self.apply_event_result(result)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let captured = self.pointer_capture.take()?;
                let release_target = self.hit_test(position);

                if release_target == Some(captured) {
                    let result = self.route_mouse_event_to(captured, mouse);
                    return self.apply_event_result(result);
                }

                self.cancel_pointer_interaction_for(captured);
                None
            }
            MouseEvent::ScrollUp { position } | MouseEvent::ScrollDown { position } => {
                if let Some(focus_target) = self
                    .resolve_focus_target(position)
                    .filter(|target| self.is_target_command_enabled(*target))
                {
                    self.activate_focus(Some(focus_target));
                }
                let target = self.hit_test(position)?;
                if !self.is_target_command_enabled(target) {
                    return None;
                }
                let result = self.route_mouse_event_to(target, mouse);
                self.apply_event_result(result)
            }
            MouseEvent::Down { .. } | MouseEvent::Up { .. } => None,
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        let modal_child = self.modal_child;
        if let Some(index) = self.children.iter().position(|child| {
            modal_child.is_none_or(|modal| child.id() == modal)
                && !child.is_hidden_window_shell()
                && child_contains_target(child, target)
        }) {
            let before = self.children[index].bounds();
            let result = self.children[index].route_event_to(target, event);
            if result.is_handled() {
                let after = self.children[index].bounds();
                if let Some(damage_target) = result.damage() {
                    self.mark_exact_widget_damage(damage_target);
                } else {
                    self.mark_top_level_damage(before, after);
                }
            }
            return result;
        }

        EventResult::ignored()
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
    ) -> EventResult {
        let content_bounds = self.content_bounds();
        let parent_origin = self.bounds.origin;
        let modal_child = self.modal_child;
        if let Some(index) = self.children.iter().position(|child| {
            modal_child.is_none_or(|modal| child.id() == modal)
                && !child.is_hidden_window_shell()
                && child_contains_target(child, target)
        }) {
            let before = self.children[index].bounds();
            let result = self.children[index].route_mouse_event_to(
                target,
                mouse,
                parent_origin,
                content_bounds,
            );
            if result.is_handled() {
                let after = self.children[index].bounds();
                if let Some(damage_target) = result.damage() {
                    self.mark_exact_widget_damage(damage_target);
                } else {
                    self.mark_top_level_damage(before, after);
                }
            }
            return result;
        }

        EventResult::ignored()
    }

    pub(super) fn apply_event_result(&mut self, result: EventResult) -> Option<CommandId> {
        if let Some(focus_target) = result.focus() {
            self.change_focus(Some(focus_target));
        }

        if let Some(feedback) = result.feedback() {
            self.apply_feedback_update(feedback.clone());
        }

        if result.should_record_history() {
            self.record_all_history_inputs();
        }

        let command = result.command_id();
        if let Some(command) = command {
            return self.handle_command_output(command);
        }
        None
    }

    pub(super) fn apply_feedback_update(&mut self, update: FeedbackUpdate) {
        match update {
            FeedbackUpdate::Set(feedback) => self.feedback = Some(feedback),
            FeedbackUpdate::ClearFrom(source) => {
                if self
                    .feedback
                    .as_ref()
                    .is_some_and(|feedback| feedback.source() == Some(source))
                {
                    self.feedback = None;
                }
            }
        }
        self.mark_status_line_damage();
    }

    pub(super) fn handle_internal_window_command(&mut self, command: CommandId) -> bool {
        match command {
            CommandId::TILE if self.modal_child.is_none() => {
                self.tile_top_level_windows();
                return true;
            }
            CommandId::CASCADE if self.modal_child.is_none() => {
                self.cascade_top_level_windows();
                return true;
            }
            CommandId::CLOSE_ALL if self.modal_child.is_none() => {
                self.close_all_top_level_windows();
                return true;
            }
            CommandId::TILE | CommandId::CASCADE | CommandId::CLOSE_ALL => return true,
            CommandId::NEXT if self.modal_child.is_none() => {
                self.move_top_level_focus(1);
                return true;
            }
            CommandId::PREV if self.modal_child.is_none() => {
                self.move_top_level_focus(-1);
                return true;
            }
            CommandId::NEXT | CommandId::PREV => return true,
            _ => {}
        }

        let Some(focused) = self.focused else {
            return false;
        };

        let target_index = self
            .children
            .iter()
            .position(|child| child.id() == focused || child.contains_id(focused));

        let Some(target_index) = target_index else {
            return false;
        };

        match command {
            CommandId::HIDE => {
                if !self.children[target_index].is_visible_window_shell() {
                    return false;
                }
                let hidden_id = self.children[target_index].id();
                self.children[target_index].hide_window_shell();
                if self
                    .focused
                    .is_some_and(|focused| self.children[target_index].contains_id(focused))
                {
                    self.focused = None;
                }
                if self
                    .pointer_capture
                    .is_some_and(|captured| self.children[target_index].contains_id(captured))
                {
                    self.pointer_capture = None;
                }
                if self.modal_child == Some(hidden_id) {
                    self.modal_child = None;
                }
                let next_focus = self
                    .iter_active_children()
                    .rev()
                    .find_map(WidgetNode::first_focusable);
                self.change_focus(next_focus);
                self.mark_render_dirty();
                true
            }
            CommandId::CLOSE => {
                if self.children[target_index].is_dialog_shell()
                    || matches!(
                        self.children.get(target_index),
                        Some(WidgetNode::Window(_) | WidgetNode::EditWindow(_))
                    )
                {
                    let target_id = self.children[target_index].id();
                    let focused_removed = self
                        .focused
                        .is_some_and(|focused| self.children[target_index].contains_id(focused));
                    let pointer_removed = self
                        .pointer_capture
                        .is_some_and(|captured| self.children[target_index].contains_id(captured));
                    self.mark_widget_damage(target_id);
                    self.children.remove(target_index);
                    self.unregister_top_level_focus_order(target_id);
                    if focused_removed {
                        self.focused = None;
                    }
                    if pointer_removed {
                        self.pointer_capture = None;
                    }
                    if self.modal_child == Some(target_id) {
                        self.modal_child = None;
                    }
                    return true;
                }
                false
            }
            CommandId::ZOOM => match self.children.get_mut(target_index) {
                Some(WidgetNode::Window(window)) => {
                    window.toggle_zoom();
                    true
                }
                Some(WidgetNode::EditWindow(edit_window)) => {
                    edit_window.window.toggle_zoom();
                    edit_window.sync_editor_scrollbars();
                    true
                }
                _ => false,
            },
            CommandId::RESIZE => match self.children.get_mut(target_index) {
                Some(WidgetNode::Window(window)) => {
                    window.begin_keyboard_drag();
                    true
                }
                Some(WidgetNode::Dialog(dialog)) => {
                    dialog.window.begin_keyboard_drag();
                    true
                }
                Some(WidgetNode::EditWindow(edit_window)) => {
                    edit_window.window.begin_keyboard_drag();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) fn close_all_top_level_windows(&mut self) {
        let removed_ids = self
            .children
            .iter()
            .filter(|child| child.is_tileable_window_shell())
            .map(WidgetNode::id)
            .collect::<Vec<_>>();
        if removed_ids.is_empty() {
            return;
        }

        let focused_removed = self.focused.is_some_and(|focused| {
            self.children
                .iter()
                .any(|child| child.is_tileable_window_shell() && child.contains_id(focused))
        });
        let pointer_removed = self.pointer_capture.is_some_and(|captured| {
            self.children
                .iter()
                .any(|child| child.is_tileable_window_shell() && child.contains_id(captured))
        });

        self.children
            .retain(|child| !child.is_tileable_window_shell());
        for id in removed_ids {
            self.unregister_top_level_focus_order(id);
        }
        if focused_removed {
            self.focused = None;
        }
        if pointer_removed {
            self.pointer_capture = None;
        }
        self.mark_render_dirty();
        self.ensure_focus();
    }

    pub(super) fn tileable_top_level_indices(&self) -> Vec<usize> {
        self.children
            .iter()
            .enumerate()
            .filter_map(|(index, child)| child.is_visible_window_shell().then_some(index))
            .collect()
    }

    pub(super) fn integer_square_root(value: usize) -> usize {
        let mut result = 0usize;
        while (result + 1) * (result + 1) <= value {
            result += 1;
        }
        result
    }

    pub(super) fn most_equal_divisors(value: usize, favor_rows: bool) -> (usize, usize) {
        let mut divisor = Self::integer_square_root(value).max(1);
        if !value.is_multiple_of(divisor) && value.is_multiple_of(divisor + 1) {
            divisor += 1;
        }
        if divisor < value / divisor {
            divisor = value / divisor;
        }

        if favor_rows {
            (value / divisor, divisor)
        } else {
            (divisor, value / divisor)
        }
    }

    pub(super) fn divider_loc(low: i32, high: i32, count: usize, position: usize) -> i32 {
        let count = count.max(1) as i32;
        low + ((high - low) * position as i32) / count
    }

    pub(super) fn tile_rect(
        area: Rect,
        columns: usize,
        rows: usize,
        leftover: usize,
        position: usize,
    ) -> Rect {
        let plain_column_count = columns.saturating_sub(leftover);
        let plain_cell_count = plain_column_count * rows;
        let (column, row, row_count) = if position < plain_cell_count {
            (position / rows, position % rows, rows)
        } else {
            let adjusted = position - plain_cell_count;
            (
                adjusted / (rows + 1) + plain_column_count,
                adjusted % (rows + 1),
                rows + 1,
            )
        };

        let left = Self::divider_loc(area.left(), area.right(), columns, column);
        let right = Self::divider_loc(area.left(), area.right(), columns, column + 1);
        let top = Self::divider_loc(area.top(), area.bottom(), row_count, row);
        let bottom = Self::divider_loc(area.top(), area.bottom(), row_count, row + 1);

        Rect::new(
            left,
            top,
            (right - left).max(1) as u16,
            (bottom - top).max(1) as u16,
        )
    }

    pub(super) fn tile_top_level_windows(&mut self) {
        let indices = self.tileable_top_level_indices();
        let count = indices.len();
        if count == 0 {
            return;
        }

        let area = self.content_bounds();
        let (columns, rows) = Self::most_equal_divisors(count, false);
        if columns == 0
            || rows == 0
            || area.size.width / columns as u16 == 0
            || area.size.height / rows as u16 == 0
        {
            return;
        }

        let before = indices
            .iter()
            .filter_map(|index| self.children.get(*index).map(WidgetNode::bounds))
            .collect::<Vec<_>>();
        let leftover = count % columns;
        for (position, index) in indices.iter().copied().enumerate() {
            let bounds = Self::tile_rect(area, columns, rows, leftover, position);
            self.children[index].locate_tileable_window(bounds);
        }
        for (before, index) in before.into_iter().zip(indices) {
            if let Some(child) = self.children.get(index) {
                self.mark_top_level_damage(before, child.bounds());
            }
        }
    }

    pub(super) fn cascade_top_level_windows(&mut self) {
        let indices = self.tileable_top_level_indices();
        let count = indices.len();
        if count == 0 {
            return;
        }

        let area = self.content_bounds();
        let offset = count.saturating_sub(1) as u16;
        if area.size.width < MIN_WINDOW_WIDTH.saturating_add(offset)
            || area.size.height < MIN_WINDOW_HEIGHT.saturating_add(offset)
        {
            return;
        }

        let before = indices
            .iter()
            .filter_map(|index| self.children.get(*index).map(WidgetNode::bounds))
            .collect::<Vec<_>>();
        for (offset, index) in indices.iter().copied().enumerate() {
            let bounds = Rect::new(
                area.left() + offset as i32,
                area.top() + offset as i32,
                area.size.width.saturating_sub(offset as u16),
                area.size.height.saturating_sub(offset as u16),
            );
            self.children[index].locate_tileable_window(bounds);
        }
        for (before, index) in before.into_iter().zip(indices) {
            if let Some(child) = self.children.get(index) {
                self.mark_top_level_damage(before, child.bounds());
            }
        }
    }

    pub(super) fn route_command_to(&mut self, target: WidgetId, command: CommandId) -> EventResult {
        let modal_child = self.modal_child;
        if let Some(index) = self.children.iter().position(|child| {
            modal_child.is_none_or(|modal| child.id() == modal)
                && !child.is_hidden_window_shell()
                && child_contains_target(child, target)
        }) {
            let before = self.children[index].bounds();
            let result =
                self.children[index].route_command_to(target, command, &mut self.clipboard);
            if result.is_handled() {
                let after = self.children[index].bounds();
                self.mark_top_level_damage(before, after);
            }
            return result;
        }

        EventResult::ignored()
    }

    pub(super) fn command_source_for(&self, target: WidgetId) -> Option<CommandId> {
        self.iter_active_children()
            .find_map(|child| child.command_for(target))
    }

    pub(super) fn is_target_command_enabled(&self, target: WidgetId) -> bool {
        let Some(command) = self.command_source_for(target) else {
            return true;
        };

        Self::is_command_enabled_for_children(
            CommandContext::new(
                &self.command_set,
                self.command_set_default_enabled,
                self.clipboard.is_some(),
            ),
            &self.children,
            Some(target),
            self.modal_child,
            command,
        )
    }

    pub(super) fn command_enabled_for_children(
        children: &[WidgetNode],
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        let child = children.iter().find(|child| {
            !child.is_hidden_window_shell() && child_contains_target(child, target)
        })?;
        child.command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn is_command_enabled_for_children(
        commands: CommandContext<'_>,
        children: &[WidgetNode],
        focused: Option<WidgetId>,
        modal_child: Option<WidgetId>,
        command: CommandId,
    ) -> bool {
        if !commands.contains(command) {
            return false;
        }

        if Self::modal_blocks_command(modal_child, command) {
            return false;
        }

        match command {
            CommandId::TILE | CommandId::CASCADE => {
                return Self::visible_window_shell_count(children) > 0;
            }
            CommandId::CLOSE_ALL | CommandId::WINDOW_LIST => {
                return Self::window_shell_count(children) > 0;
            }
            CommandId::HIDE => return Self::focused_visible_window_shell(children, focused),
            _ => {}
        }

        let focused_enabled = focused.and_then(|target| {
            Self::command_enabled_for_children(
                children,
                target,
                command,
                commands.clipboard_available(),
            )
        });

        match command {
            CommandId::CLOSE
            | CommandId::HIDE
            | CommandId::ZOOM
            | CommandId::RESIZE
            | CommandId::NEXT
            | CommandId::PREV
            | CommandId::CUT
            | CommandId::COPY
            | CommandId::PASTE
            | CommandId::UNDO
            | CommandId::REDO
            | CommandId::SAVE
            | CommandId::SAVE_AS => focused_enabled.unwrap_or(false),
            _ => focused_enabled.unwrap_or(true),
        }
    }

    pub(super) const fn modal_blocks_command(
        modal_child: Option<WidgetId>,
        command: CommandId,
    ) -> bool {
        modal_child.is_some()
            && matches!(
                command,
                CommandId::TILE
                    | CommandId::CASCADE
                    | CommandId::CLOSE_ALL
                    | CommandId::WINDOW_LIST
                    | CommandId::CLOSE
                    | CommandId::HIDE
                    | CommandId::NEXT
                    | CommandId::PREV
                    | CommandId::ZOOM
                    | CommandId::RESIZE
            )
    }

    pub(super) fn window_shell_count(children: &[WidgetNode]) -> usize {
        children
            .iter()
            .filter(|child| child.is_tileable_window_shell())
            .count()
    }

    pub(super) fn visible_window_shell_count(children: &[WidgetNode]) -> usize {
        children
            .iter()
            .filter(|child| child.is_visible_window_shell())
            .count()
    }

    pub(super) fn focused_visible_window_shell(
        children: &[WidgetNode],
        focused: Option<WidgetId>,
    ) -> bool {
        focused.is_some_and(|focused| {
            children
                .iter()
                .any(|child| child.is_visible_window_shell() && child.contains_id(focused))
        })
    }

    pub(super) fn handle_command_output(&mut self, command: CommandId) -> Option<CommandId> {
        // FVision popups are transient command surfaces: once a command is chosen,
        // the menu chrome should disappear whether the command is consumed
        // internally or bubbles out to the application.
        self.reset_menu_state();

        if command == CommandId::CLOSE
            && let Some(modal_child) = self.modal_child
            && let Some(focused) = self.focused
            && self
                .children
                .iter()
                .find(|child| {
                    child.id() == modal_child
                        && (child.id() == focused || child.contains_id(focused))
                })
                .is_some_and(WidgetNode::is_dialog_shell)
        {
            return Some(CommandId::CANCEL);
        }

        if !Self::is_command_enabled_for_children(
            CommandContext::new(
                &self.command_set,
                self.command_set_default_enabled,
                self.clipboard.is_some(),
            ),
            &self.children,
            self.focused,
            self.modal_child,
            command,
        ) {
            return None;
        }

        if command == CommandId::RECORD_HISTORY {
            self.record_all_history_inputs();
            return None;
        }

        if command == CommandId::FILE_HISTORY
            && let Some(focused) = self.focused
            && self.open_history_for_input(focused)
        {
            return None;
        }

        if command == CommandId::OPEN_DROP_DOWN
            && let Some(focused) = self.focused
            && self.open_drop_down(focused)
        {
            return None;
        }

        if self.handle_internal_window_command(command) {
            if let Some(focused) = self.focused {
                self.mark_widget_damage(focused);
            }
            self.ensure_focus();
            return None;
        }

        if self
            .focused
            .and_then(|focused| self.command_source_for(focused))
            == Some(command)
        {
            return Some(command);
        }

        if let Some(focused) = self.focused {
            let result = self.route_command_to(focused, command);
            if result.is_handled() {
                return self.apply_event_result(result);
            }
        }

        Some(command)
    }

    pub(super) fn try_open_history_from_focused_input(&mut self, event: &Event) -> bool {
        let Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers,
        }) = event
        else {
            return false;
        };
        if *modifiers != Modifiers::default() {
            return false;
        }

        self.focused
            .is_some_and(|focused| self.open_history_for_input(focused))
    }

    pub(super) fn open_history_for_input(&mut self, input_id: WidgetId) -> bool {
        let Some(history) = self.find_history_for_input(input_id) else {
            return false;
        };

        let current_text = self.input_line_text(input_id).unwrap_or_default();
        self.history_add(history.history_id, &current_text);
        let items = self
            .history_store
            .get(&history.history_id)
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            return false;
        }
        let Some(input_bounds) = self.find_input_line_bounds(input_id) else {
            return false;
        };

        self.pointer_capture = None;
        self.history_popup_target = Some(PopupTarget::HistoryInput(history.linked_input));
        let initial_selected = usize::from(items.len() > 1);
        self.history_popup = Some(HistoryWindow::new(
            self.history_popup_bounds(input_bounds),
            history.linked_input,
            history.history_id,
            history.help_ctx,
            items,
            initial_selected,
            &self.theme,
        ));
        self.mark_render_dirty();
        true
    }

    pub(super) fn open_drop_down(&mut self, drop_down_id: WidgetId) -> bool {
        let Some(drop_down) = self.find_drop_down(drop_down_id) else {
            return false;
        };
        if drop_down.items.is_empty() {
            return false;
        }

        self.pointer_capture = None;
        self.history_popup_target = Some(PopupTarget::DropDown(drop_down.widget_id));
        self.history_popup = Some(HistoryWindow::new(
            self.history_popup_bounds(drop_down.bounds),
            drop_down.widget_id,
            0,
            drop_down.help_ctx,
            drop_down.items,
            drop_down.selected,
            &self.theme,
        ));
        self.mark_render_dirty();
        true
    }

    pub(super) fn handle_history_popup_event(&mut self, event: &Event) -> EventDispatch {
        self.mark_render_dirty();
        let Some(window) = self.history_popup.as_mut() else {
            return EventDispatch::Continue;
        };

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            })
            | Event::Command(CommandId::CANCEL) => self.cancel_history_popup(),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            })
            | Event::Command(CommandId::OK) => self.accept_history_popup_selection(),
            Event::Key(key) => {
                window.last_clicked_item = None;
                let result = window.viewer.route_event(&Event::Key(*key));
                EventDispatch::Consumed(self.apply_event_result(result))
            }
            Event::Mouse(mouse) => self.handle_history_popup_mouse(*mouse),
            _ => EventDispatch::Consumed(None),
        }
    }

    pub(super) fn handle_history_popup_mouse(&mut self, mouse: MouseEvent) -> EventDispatch {
        let Some(window) = self.history_popup.as_mut() else {
            return EventDispatch::Continue;
        };
        let absolute_bounds = window
            .bounds
            .translate(self.bounds.origin.x, self.bounds.origin.y);
        let close_bounds = window.close_button_bounds(self.bounds.origin);
        let inner_clip = Rect::new(
            absolute_bounds.left() + 1,
            absolute_bounds.top() + 1,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let close_hit = match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::Drag { position, .. }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => close_bounds.contains(position),
        };
        let list_hit = match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::Drag { position, .. }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => {
                window
                    .viewer
                    .hit_test(position, absolute_bounds.origin, inner_clip)
            }
        };
        let clicked_item = match mouse {
            MouseEvent::Down { position, .. } | MouseEvent::Up { position, .. } => {
                window.clicked_item_at(position, self.bounds.origin)
            }
            MouseEvent::Move { .. }
            | MouseEvent::Drag { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } if close_hit => {
                window.last_clicked_item = None;
                window.close_pressed = true;
                EventDispatch::Consumed(None)
            }
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } if list_hit => {
                window.pointer_capture = true;
                if clicked_item.is_none() {
                    window.last_clicked_item = None;
                }
                let _ = window
                    .viewer
                    .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                EventDispatch::Consumed(None)
            }
            MouseEvent::Move { .. } | MouseEvent::Drag { .. } if window.close_pressed => {
                window.close_pressed = close_hit;
                EventDispatch::Consumed(None)
            }
            MouseEvent::Move { .. } | MouseEvent::Drag { .. } if window.pointer_capture => {
                let _ = window
                    .viewer
                    .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                EventDispatch::Consumed(None)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } if window.close_pressed => {
                let should_close = close_hit;
                window.close_pressed = false;
                if should_close {
                    self.history_popup = None;
                    self.history_popup_target = None;
                    self.mark_render_dirty();
                }
                EventDispatch::Consumed(None)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } if window.pointer_capture => {
                window.pointer_capture = false;
                if list_hit {
                    window
                        .viewer
                        .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                    if let Some(item) = clicked_item {
                        if window.last_clicked_item == Some(item) {
                            return self.accept_history_popup_selection();
                        }
                        window.last_clicked_item = Some(item);
                    } else {
                        window.last_clicked_item = None;
                    }
                } else {
                    window.viewer.cancel_pointer_interaction();
                    window.last_clicked_item = None;
                }
                EventDispatch::Consumed(None)
            }
            MouseEvent::ScrollUp { .. } | MouseEvent::ScrollDown { .. } if list_hit => {
                window.last_clicked_item = None;
                let _ = window
                    .viewer
                    .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                EventDispatch::Consumed(None)
            }
            MouseEvent::Down { .. }
            | MouseEvent::Up { .. }
            | MouseEvent::Move { .. }
            | MouseEvent::Drag { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => EventDispatch::Consumed(None),
        }
    }

    pub(super) fn accept_history_popup_selection(&mut self) -> EventDispatch {
        let Some(window) = self.history_popup.take() else {
            return EventDispatch::Continue;
        };
        self.mark_render_dirty();
        let target = self.history_popup_target.take();
        match target {
            Some(PopupTarget::HistoryInput(linked_input)) => {
                let selection = window.selection().map(ToOwned::to_owned);
                if let Some(selection) = selection {
                    self.apply_input_line_text(linked_input, &selection);
                    self.change_focus(Some(linked_input));
                }
            }
            Some(PopupTarget::DropDown(drop_down_id)) => {
                if let Some(selected) = window.viewer().selected() {
                    self.apply_drop_down_selection(drop_down_id, selected);
                    self.change_focus(Some(drop_down_id));
                }
            }
            None => {}
        }
        EventDispatch::Consumed(None)
    }

    pub(super) fn cancel_history_popup(&mut self) -> EventDispatch {
        self.history_popup = None;
        self.history_popup_target = None;
        self.mark_render_dirty();
        EventDispatch::Consumed(None)
    }

    pub(super) fn find_history_for_input(&self, input_id: WidgetId) -> Option<HistorySpec> {
        self.children.iter().find_map(|child| {
            child.history_spec_for_linked_input(input_id, self.bounds.origin, self.content_bounds())
        })
    }

    pub(super) fn all_history_specs(&self) -> Vec<HistorySpec> {
        let mut specs = Vec::new();
        for child in &self.children {
            child.collect_history_specs(&mut specs, self.bounds.origin, self.content_bounds());
        }
        specs
    }

    pub(super) fn find_drop_down(&self, drop_down_id: WidgetId) -> Option<DropDownPopupData> {
        self.children.iter().find_map(|child| {
            child.drop_down_popup_data(drop_down_id, self.bounds.origin, self.content_bounds())
        })
    }

    pub(super) fn find_input_line_bounds(&self, input_id: WidgetId) -> Option<Rect> {
        self.children.iter().find_map(|child| {
            child.input_line_bounds_for(input_id, self.bounds.origin, self.content_bounds())
        })
    }

    pub(super) fn input_line_text(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.input_line_text_owned(target))
    }

    pub(super) fn radio_buttons_selected(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .find_map(|child| child.radio_buttons_selected_owned(target))
    }

    pub(super) fn drop_down_selected(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .find_map(|child| child.drop_down_selected_owned(target))
    }

    pub(super) fn check_boxes_checked_mask(&self, target: WidgetId) -> Option<u32> {
        self.children
            .iter()
            .find_map(|child| child.check_boxes_checked_mask_owned(target))
    }

    pub(super) fn apply_input_line_text(&mut self, target: WidgetId, text: &str) {
        for child in &mut self.children {
            if let Some(feedback) = child.set_input_line_text(target, text) {
                if let Some(feedback) = feedback {
                    self.apply_feedback_update(feedback);
                }
                return;
            }
        }
    }

    pub(super) fn apply_drop_down_selection(&mut self, target: WidgetId, selected: usize) {
        for child in &mut self.children {
            if child.set_drop_down_selected(target, selected) {
                return;
            }
        }
    }

    pub(super) fn record_history_for_input(&mut self, input_id: WidgetId) {
        let Some(history) = self.find_history_for_input(input_id) else {
            return;
        };
        if let Some(text) = self.input_line_text(input_id) {
            self.history_add(history.history_id, &text);
        }
    }

    pub(super) fn record_all_history_inputs(&mut self) {
        let specs = self.all_history_specs();
        for spec in specs {
            if let Some(text) = self.input_line_text(spec.linked_input) {
                self.history_add(spec.history_id, &text);
            }
        }
    }

    pub(super) fn history_add(&mut self, history_id: HistoryId, text: &str) {
        if text.is_empty() {
            return;
        }

        let entries = self.history_store.entry(history_id).or_default();
        entries.retain(|entry| entry != text);
        entries.insert(0, text.to_string());
    }

    pub(super) fn history_popup_bounds(&self, input_bounds: Rect) -> Rect {
        let content = self.content_bounds();
        let width = (input_bounds.size.width + 2).min(content.size.width.max(1));
        let height = 8.min(content.size.height.max(1));
        let mut x = input_bounds.left() - 1;
        let mut y = input_bounds.top() - 1;

        if x + width as i32 > content.right() {
            x = content.right() - width as i32;
        }
        if y + height as i32 > content.bottom() {
            y = content.bottom() - height as i32;
        }
        x = x.max(content.left());
        y = y.max(content.top());

        Rect::new(x, y, width, height)
    }

    pub(super) fn content_bounds(&self) -> Rect {
        let top_offset = if self.menu_bar.is_some() && self.bounds.size.height > 0 {
            1
        } else {
            0
        };
        let bottom_offset = if self.status_line.is_some() && self.bounds.size.height > 0 {
            1
        } else {
            0
        };

        Rect::new(
            self.bounds.left(),
            self.bounds.top() + top_offset,
            self.bounds.size.width,
            self.bounds
                .size
                .height
                .saturating_sub((top_offset + bottom_offset) as u16),
        )
    }

    pub(super) fn menu_bar_bounds(&self) -> Rect {
        Rect::new(
            self.bounds.left(),
            self.bounds.top(),
            self.bounds.size.width,
            1,
        )
    }

    pub(super) fn status_line_bounds(&self) -> Rect {
        Rect::new(
            self.bounds.left(),
            self.bounds.bottom() - 1,
            self.bounds.size.width,
            1,
        )
    }

    pub(super) fn current_help_ctx(&self) -> HelpContext {
        if let Some(history_popup) = &self.history_popup {
            return history_popup.help_ctx();
        }
        if let Some(help_ctx) = self.menu_popup.as_ref().and_then(MenuPopup::help_ctx) {
            return help_ctx;
        }
        if let Some(help_ctx) = self.menu_bar.as_ref().and_then(MenuBar::active_help_ctx) {
            return help_ctx;
        }

        let Some(focused) = self.focused else {
            return NO_HELP_CONTEXT;
        };

        self.children
            .iter()
            .rev()
            .filter(|child| !child.is_hidden_window_shell())
            .find_map(|child| child.help_ctx_for(focused))
            .unwrap_or(NO_HELP_CONTEXT)
    }

    pub(super) fn handle_status_line_event(&mut self, event: &Event) -> Option<Option<CommandId>> {
        self.handle_status_line_event_filtered(event, &|_| true, false)
    }

    pub(crate) fn handle_modal_interrupt_status_event(
        &mut self,
        event: &Event,
        is_modal_interrupt: &dyn Fn(CommandId) -> bool,
    ) -> Option<Option<CommandId>> {
        let Event::Mouse(mouse) = event else {
            return None;
        };
        let pointer_captured = self
            .status_line
            .as_ref()
            .is_some_and(StatusLine::has_pointer_capture);
        if !pointer_captured
            && !self
                .status_line_bounds()
                .contains(Self::mouse_position(*mouse))
        {
            return None;
        }

        self.handle_status_line_event_filtered(event, is_modal_interrupt, true)
    }

    fn handle_status_line_event_filtered(
        &mut self,
        event: &Event,
        command_allowed: &dyn Fn(CommandId) -> bool,
        filter_mouse_hit_test: bool,
    ) -> Option<Option<CommandId>> {
        let help_ctx = self.current_help_ctx();
        let bounds = self.status_line_bounds();
        let commands = CommandContext::new(
            &self.command_set,
            self.command_set_default_enabled,
            self.clipboard.is_some(),
        );
        let focused = self.focused;
        let modal_child = self.modal_child;
        let children = &self.children;
        let status_line = self.status_line.as_mut()?;

        let result = match event {
            Event::Key(key) => status_line.handle_key_event(*key, help_ctx, &|command| {
                command_allowed(command)
                    && Self::is_command_enabled_for_children(
                        commands,
                        children,
                        focused,
                        modal_child,
                        command,
                    )
            }),
            Event::Mouse(mouse) => {
                let is_command_enabled = |command| {
                    command_allowed(command)
                        && Self::is_command_enabled_for_children(
                            commands,
                            children,
                            focused,
                            modal_child,
                            command,
                        )
                };
                if filter_mouse_hit_test {
                    status_line.handle_filtered_mouse_event(
                        *mouse,
                        bounds,
                        help_ctx,
                        &is_command_enabled,
                    )
                } else {
                    status_line.handle_mouse_event(*mouse, bounds, help_ctx, &is_command_enabled)
                }
            }
            _ => EventResult::ignored(),
        };

        if result.is_handled() {
            return Some(self.apply_event_result(result));
        }

        None
    }

    pub(super) fn handle_menu_bar_event(&mut self, event: &Event) -> EventDispatch {
        if self.menu_bar.is_none() {
            return EventDispatch::Continue;
        }
        self.mark_render_dirty();
        let bounds = self.menu_bar_bounds();
        let commands = CommandContext::new(
            &self.command_set,
            self.command_set_default_enabled,
            self.clipboard.is_some(),
        );
        let focused = self.focused;
        let modal_child = self.modal_child;
        let children = &self.children;
        let Some(menu_bar) = self.menu_bar.as_mut() else {
            return EventDispatch::Continue;
        };

        let result = match event {
            Event::Key(key) => menu_bar.handle_key_event(*key, &|command| {
                Self::is_command_enabled_for_children(
                    commands,
                    children,
                    focused,
                    modal_child,
                    command,
                )
            }),
            Event::Mouse(mouse) => menu_bar.handle_mouse_event(*mouse, bounds, &|command| {
                Self::is_command_enabled_for_children(
                    commands,
                    children,
                    focused,
                    modal_child,
                    command,
                )
            }),
            _ => MenuBarAction::Ignored,
        };

        self.apply_menu_bar_action(result, bounds)
    }

    pub(super) fn handle_menu_popup_event(&mut self, event: &Event) -> Option<PopupDispatch> {
        self.mark_render_dirty();
        let popup_index = match event {
            Event::Key(_) => self.menu_popup.len().checked_sub(1)?,
            Event::Mouse(mouse) => {
                let position = Self::mouse_position(*mouse);
                if let Some(index) = self.menu_popup.rposition_contains(position) {
                    index
                } else if matches!(mouse, MouseEvent::Move { .. } | MouseEvent::Drag { .. })
                    && self.popup_bridge_contains(position)
                {
                    return Some(PopupDispatch::Consumed(None));
                } else {
                    return Some(match mouse {
                        MouseEvent::Down { .. } | MouseEvent::Up { .. } => self.apply_popup_action(
                            self.menu_popup.len().saturating_sub(1),
                            PopupAction::CloseAndContinue,
                        ),
                        MouseEvent::Move { .. }
                        | MouseEvent::Drag { .. }
                        | MouseEvent::ScrollUp { .. }
                        | MouseEvent::ScrollDown { .. } => PopupDispatch::Consumed(None),
                    });
                }
            }
            _ => return Some(PopupDispatch::Consumed(None)),
        };

        let focused = self.focused;
        let commands = CommandContext::new(
            &self.command_set,
            self.command_set_default_enabled,
            self.clipboard.is_some(),
        );
        let modal_child = self.modal_child;
        let children = &self.children;

        let action = {
            let menu_popup = self.menu_popup.get_mut(popup_index)?;
            match event {
                Event::Key(key) => menu_popup.handle_key_event(*key, &|command| {
                    Self::is_command_enabled_for_children(
                        commands,
                        children,
                        focused,
                        modal_child,
                        command,
                    )
                }),
                Event::Mouse(mouse) => menu_popup.handle_mouse_event(*mouse, &|command| {
                    Self::is_command_enabled_for_children(
                        commands,
                        children,
                        focused,
                        modal_child,
                        command,
                    )
                }),
                _ => PopupAction::Ignored,
            }
        };

        Some(self.apply_popup_action(popup_index, action))
    }

    pub(super) fn popup_bridge_contains(&self, position: Point) -> bool {
        for child_index in 1..self.menu_popup.len() {
            let Some(parent_popup) = self.menu_popup.get(child_index - 1) else {
                continue;
            };
            let Some(child_popup) = self.menu_popup.get(child_index) else {
                continue;
            };
            let Some(item_index) = parent_popup.active_submenu_index() else {
                continue;
            };
            let Some(item_bounds) = parent_popup.item_bounds(item_index) else {
                continue;
            };

            let left = item_bounds.right() - 1;
            let right = child_popup.bounds.left();
            if right <= left {
                continue;
            }

            let top = item_bounds.top().min(child_popup.bounds.top()) - 1;
            let bottom = item_bounds.bottom().max(child_popup.bounds.bottom()) + 1;
            if position.x >= left && position.x < right && position.y >= top && position.y < bottom
            {
                return true;
            }
        }

        false
    }

    pub(super) fn mouse_position(mouse: MouseEvent) -> Point {
        match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::Drag { position, .. }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => position,
        }
    }

    pub(super) fn reset_menu_state(&mut self) {
        let needs_redraw =
            self.menu_popup.is_some() || self.menu_bar.as_ref().is_some_and(MenuBar::is_active);
        if needs_redraw {
            self.mark_render_dirty();
        }
        self.menu_popup.clear();
        if let Some(menu_bar) = self.menu_bar.as_mut() {
            menu_bar.deactivate();
        }
    }

    pub(super) fn apply_menu_bar_action(
        &mut self,
        action: MenuBarAction,
        bounds: Rect,
    ) -> EventDispatch {
        match action {
            MenuBarAction::Ignored => EventDispatch::Continue,
            MenuBarAction::Handled => EventDispatch::Consumed(None),
            MenuBarAction::Close => {
                self.reset_menu_state();
                EventDispatch::Consumed(None)
            }
            MenuBarAction::Command(command) => {
                EventDispatch::Consumed(self.handle_command_output(command))
            }
            MenuBarAction::OpenPopup(index) => {
                self.open_popup_for_menu_index(index, bounds);
                EventDispatch::Consumed(None)
            }
        }
    }

    pub(super) fn apply_popup_action(
        &mut self,
        popup_index: usize,
        action: PopupAction,
    ) -> PopupDispatch {
        match action {
            PopupAction::Ignored => PopupDispatch::Consumed(None),
            PopupAction::Handled => {
                self.menu_popup.truncate(popup_index + 1);
                PopupDispatch::Consumed(None)
            }
            PopupAction::Command(command) => {
                PopupDispatch::Consumed(self.handle_command_output(command))
            }
            PopupAction::Close => {
                self.menu_popup.truncate(popup_index);
                PopupDispatch::Consumed(None)
            }
            PopupAction::CloseAndContinue => {
                self.reset_menu_state();
                PopupDispatch::Continue
            }
            PopupAction::OpenSubMenu(item_index) => {
                self.open_child_popup_for_item(popup_index, item_index);
                PopupDispatch::Consumed(None)
            }
            PopupAction::NavigateLeft => {
                if popup_index == 0 {
                    let bounds = self.menu_bar_bounds();
                    if let Some(menu_bar) = self.menu_bar.as_mut() {
                        let commands = CommandContext::new(
                            &self.command_set,
                            self.command_set_default_enabled,
                            self.clipboard.is_some(),
                        );
                        let focused = self.focused;
                        let modal_child = self.modal_child;
                        let children = &self.children;
                        menu_bar.activate_relative(-1, &|command| {
                            Self::is_command_enabled_for_children(
                                commands,
                                children,
                                focused,
                                modal_child,
                                command,
                            )
                        });
                        if let Some(index) = menu_bar.active_index {
                            self.open_popup_for_menu_index(index, bounds);
                        }
                    }
                } else {
                    self.menu_popup.truncate(popup_index);
                }
                PopupDispatch::Consumed(None)
            }
            PopupAction::NavigateRight => {
                let has_submenu = self
                    .menu_popup
                    .get(popup_index)
                    .and_then(MenuPopup::active_submenu_index);
                if let Some(item_index) = has_submenu {
                    self.open_child_popup_for_item(popup_index, item_index);
                } else if popup_index == 0 {
                    let bounds = self.menu_bar_bounds();
                    if let Some(menu_bar) = self.menu_bar.as_mut() {
                        let commands = CommandContext::new(
                            &self.command_set,
                            self.command_set_default_enabled,
                            self.clipboard.is_some(),
                        );
                        let focused = self.focused;
                        let modal_child = self.modal_child;
                        let children = &self.children;
                        menu_bar.activate_relative(1, &|command| {
                            Self::is_command_enabled_for_children(
                                commands,
                                children,
                                focused,
                                modal_child,
                                command,
                            )
                        });
                        if let Some(index) = menu_bar.active_index {
                            self.open_popup_for_menu_index(index, bounds);
                        }
                    }
                }
                PopupDispatch::Consumed(None)
            }
        }
    }

    pub(super) fn open_popup_for_menu_index(&mut self, index: usize, bounds: Rect) {
        self.mark_render_dirty();
        let Some(menu_bar) = self.menu_bar.as_ref() else {
            return;
        };
        let Some(item) = menu_bar.item(index) else {
            return;
        };
        let Some(items) = item.submenu_items() else {
            self.menu_popup.clear();
            return;
        };
        let Some(item_bounds) = menu_bar.item_bounds(index, bounds) else {
            return;
        };

        self.menu_popup.clear();
        let mut popup = MenuPopup::reposition_below(item_bounds, self.content_bounds(), items);
        popup.apply_theme(&self.theme);
        self.menu_popup.push(popup);
    }

    pub(super) fn open_child_popup_for_item(&mut self, popup_index: usize, item_index: usize) {
        self.mark_render_dirty();
        let Some(parent_popup) = self.menu_popup.get(popup_index) else {
            return;
        };
        let Some(item) = parent_popup.items.get(item_index) else {
            return;
        };
        let Some(items) = item.submenu_items() else {
            self.menu_popup.truncate(popup_index + 1);
            return;
        };
        let Some(item_bounds) = parent_popup.item_bounds(item_index) else {
            return;
        };

        let mut popup = MenuPopup::reposition_right(item_bounds, self.content_bounds(), items);
        popup.apply_theme(&self.theme);
        self.menu_popup.truncate(popup_index + 1);
        self.menu_popup.push(popup);
    }

    pub(super) fn hit_test(&self, point: Point) -> Option<WidgetId> {
        self.iter_active_children()
            .rev()
            .find_map(|child| child.hit_test(point, self.bounds.origin, self.content_bounds()))
    }

    pub(super) fn resolve_focus_target(&self, point: Point) -> Option<WidgetId> {
        self.iter_active_children().rev().find_map(|child| {
            child.focus_target_at(point, self.bounds.origin, self.content_bounds())
        })
    }

    pub(super) fn cancel_pointer_interaction(&mut self) {
        if let Some(target) = self.pointer_capture.take() {
            self.cancel_pointer_interaction_for(target);
        }
    }

    pub(super) fn cancel_pointer_interaction_for(&mut self, target: WidgetId) {
        let modal_child = self.modal_child;
        for child in &mut self.children {
            if modal_child.is_some_and(|modal| child.id() != modal) {
                continue;
            }
            if child.cancel_pointer_interaction(target) {
                return;
            }
        }
    }

    pub(super) fn handle_modal_event(&mut self, event: &Event) -> EventDispatch {
        if let Event::Command(command) = event {
            if let Some(focused) = self.focused {
                let result = self.route_command_to(focused, *command);
                if result.is_handled() {
                    return EventDispatch::Consumed(self.apply_event_result(result));
                }
            }
            return EventDispatch::Consumed(self.handle_command_output(*command));
        }

        if let Event::Mouse(mouse) = event {
            return self
                .handle_mouse_event(*mouse)
                .map_or(EventDispatch::Consumed(None), |command| {
                    EventDispatch::Consumed(Some(command))
                });
        }

        if let Some(focus_target) = self.handle_label_hotkey(event) {
            self.change_focus(Some(focus_target));
            return EventDispatch::Consumed(None);
        }

        if let Some(focused) = self.focused {
            let focused_result = self.route_event_to(focused, event);
            if focused_result.is_handled() {
                return EventDispatch::Consumed(self.apply_event_result(focused_result));
            }
        }

        if self.try_open_history_from_focused_input(event) {
            return EventDispatch::Consumed(None);
        }

        if self.handle_focus_navigation(event) {
            return EventDispatch::Consumed(None);
        }

        EventDispatch::Consumed(None)
    }

    pub(super) fn iter_active_children(&self) -> impl DoubleEndedIterator<Item = &WidgetNode> {
        self.children.iter().filter(move |child| {
            self.modal_child.is_none_or(|modal| child.id() == modal)
                && !child.is_hidden_window_shell()
        })
    }

    pub(super) fn iter_visible_children(&self) -> impl DoubleEndedIterator<Item = &WidgetNode> {
        self.children
            .iter()
            .filter(|child| !child.is_hidden_window_shell())
    }
}

use crate::core::{
    Cell, ControlThemeContext, ControlThemeSet, Event, KeyCode, KeyEvent, Modifiers, MouseButton,
    MouseEvent, Point, Rect, Style, Surface, Theme,
};

use super::{
    HelpContext, NO_HELP_CONTEXT, Themed, WidgetId,
    events::EventResult,
    scrollbar::{StandardScrollBar, StandardScrollBarOptions},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeViewNode {
    pub(super) key: Option<String>,
    pub(super) text: String,
    pub(super) expanded: bool,
    pub(super) has_children_hint: bool,
    pub(super) children: Vec<TreeViewNode>,
}

impl TreeViewNode {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            key: None,
            text: text.into(),
            expanded: true,
            has_children_hint: false,
            children: Vec::new(),
        }
    }

    /// Associates a stable model identity with this node. Tree adapters use
    /// the identity to preserve expansion and selection across mutations.
    #[must_use]
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    #[must_use]
    pub const fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn push_child(&mut self, child: TreeViewNode) {
        self.children.push(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: TreeViewNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_children(mut self, children: impl IntoIterator<Item = TreeViewNode>) -> Self {
        self.children.extend(children);
        self
    }

    #[must_use]
    pub const fn with_has_children_hint(mut self, has_children_hint: bool) -> Self {
        self.has_children_hint = has_children_hint;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OutlineVisibleEntry {
    pub(super) path: Vec<usize>,
    pub(super) key: Option<String>,
    pub(super) text: String,
    pub(super) graph: String,
    pub(super) graph_width: usize,
    pub(super) visually_expanded: bool,
}

/// A hierarchical tree viewer with expandable nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeView {
    id: WidgetId,
    pub(super) bounds: Rect,
    pub(super) help_ctx: HelpContext,
    pub(super) root: TreeViewNode,
    pub(super) focused_item: usize,
    pub(super) top_item: usize,
    pub(super) horizontal_offset: usize,
    pub(super) pressed_item: Option<usize>,
    pub(super) graph_pressed_item: Option<usize>,
    pub(super) normal_style: Themed<Style>,
    pub(super) expanded_style: Themed<Style>,
    pub(super) focused_style: Themed<Style>,
    pub(super) selected_style: Themed<Style>,
    pub(super) vertical_scrollbar: Option<StandardScrollBar>,
    pub(super) horizontal_scrollbar: Option<StandardScrollBar>,
}

impl TreeView {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, root: TreeViewNode) -> Self {
        let theme = Theme::default();
        let controls = theme.desktop_controls;
        let mut outline = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            root,
            focused_item: 0,
            top_item: 0,
            horizontal_offset: 0,
            pressed_item: None,
            graph_pressed_item: None,
            normal_style: Themed::new(controls.outline.normal_style),
            expanded_style: Themed::new(controls.outline.expanded_style),
            focused_style: Themed::new(controls.outline.focused_style),
            selected_style: Themed::new(controls.outline.selected_style),
            vertical_scrollbar: None,
            horizontal_scrollbar: None,
        };
        outline.clamp_state();
        outline
    }
    #[must_use]
    pub fn new(id: WidgetId, root: TreeViewNode) -> Self {
        Self::with_bounds(id, Rect::default(), root)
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
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    /// Replaces the hierarchical model while preserving the nearest valid
    /// visible selection and scroll position.
    pub fn set_root(&mut self, mut root: TreeViewNode) {
        let expanded = expanded_by_key(&self.root);
        apply_expanded_by_key(&mut root, &expanded);
        let selected = self.selected_key().map(str::to_owned);
        let top = self.top_key();
        self.root = root;
        self.restore_navigation(selected.as_deref(), top.as_deref());
    }

    /// Inserts one branch below `parent`, where an empty path addresses the
    /// synthetic root's direct children.
    pub fn insert_node(&mut self, parent: &[usize], index: usize, node: TreeViewNode) -> bool {
        let selected = self.selected_key().map(str::to_owned);
        let top = self.top_key();
        let Some(children) = self.children_at_path_mut(parent) else {
            return false;
        };
        if index > children.len() {
            return false;
        }
        children.insert(index, node);
        self.restore_navigation(selected.as_deref(), top.as_deref());
        true
    }

    pub fn remove_node(&mut self, parent: &[usize], index: usize) -> bool {
        let selected = self.selected_key().map(str::to_owned);
        let top = self.top_key();
        let Some(children) = self.children_at_path_mut(parent) else {
            return false;
        };
        if index >= children.len() {
            return false;
        }
        children.remove(index);
        self.restore_navigation(selected.as_deref(), top.as_deref());
        true
    }

    pub fn replace_node(&mut self, path: &[usize], mut node: TreeViewNode) -> bool {
        let Some((&index, parent)) = path.split_last() else {
            return false;
        };
        let selected = self.selected_key().map(str::to_owned);
        let top = self.top_key();
        let Some(children) = self.children_at_path_mut(parent) else {
            return false;
        };
        let Some(previous) = children.get(index) else {
            return false;
        };
        let expanded = expanded_by_key(previous);
        apply_expanded_by_key(&mut node, &expanded);
        children[index] = node;
        self.restore_navigation(selected.as_deref(), top.as_deref());
        true
    }

    pub fn move_node(&mut self, parent: &[usize], from: usize, to: usize) -> bool {
        let selected = self.selected_key().map(str::to_owned);
        let top = self.top_key();
        let Some(children) = self.children_at_path_mut(parent) else {
            return false;
        };
        if from >= children.len() || to >= children.len() {
            return false;
        }
        if from != to {
            let node = children.remove(from);
            children.insert(to, node);
        }
        self.restore_navigation(selected.as_deref(), top.as_deref());
        true
    }

    #[must_use]
    pub fn selected_key(&self) -> Option<&str> {
        self.current_path()
            .and_then(|path| self.node_at_path(&path))
            .and_then(|node| node.key.as_deref())
    }

    #[must_use]
    pub fn is_expanded_key(&self, key: &str) -> Option<bool> {
        node_by_key(&self.root, key).map(|node| node.expanded)
    }

    pub fn set_selected_key(&mut self, key: &str) -> bool {
        let Some(index) = self
            .visible_entries()
            .iter()
            .position(|entry| entry.key.as_deref() == Some(key))
        else {
            return false;
        };
        let _ = self.focus_item(index);
        true
    }

    pub fn set_expanded_key(&mut self, key: &str, expanded: bool) -> bool {
        let Some(node) = node_by_key_mut(&mut self.root, key) else {
            return false;
        };
        node.expanded = expanded;
        self.clamp_state();
        true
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

    pub(super) fn apply_theme_in_context(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.normal_style.apply_theme(controls.outline.normal_style);
        self.expanded_style
            .apply_theme(controls.outline.expanded_style);
        self.focused_style
            .apply_theme(controls.outline.focused_style);
        self.selected_style
            .apply_theme(controls.outline.selected_style);
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme_in_context(theme, context);
        }
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme_in_context(theme, context);
        }
    }

    pub(super) fn is_focusable(&self) -> bool {
        !self.bounds.size.is_empty() && !self.visible_entries().is_empty()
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

        let entries = self.visible_entries();
        let rows = self.visible_rows();
        let has_focus = focused == Some(self.id);

        for row in 0..rows {
            let row_index = self.top_item + row;
            let row_y = absolute_bounds.top() + row as i32;
            let row_style = if row_index == self.focused_item && row_index < entries.len() {
                if has_focus {
                    self.focused_style.resolve()
                } else {
                    self.selected_style.resolve()
                }
            } else if entries
                .get(row_index)
                .is_some_and(|entry| entry.visually_expanded)
            {
                self.expanded_style.resolve()
            } else {
                self.normal_style.resolve()
            };

            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, row_y),
                    Cell::new(" ", row_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            if let Some(entry) = entries.get(row_index) {
                let visible_text: String = format!("{}{}", entry.graph, entry.text)
                    .chars()
                    .skip(self.horizontal_offset)
                    .take(self.bounds.size.width as usize)
                    .collect();
                surface.write_text(
                    Point::new(absolute_bounds.left(), row_y),
                    &visible_text,
                    row_style,
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        if let Some(scrollbar) = &self.vertical_scrollbar {
            scrollbar.draw(
                surface,
                self.vertical_scrollbar_bounds(absolute_bounds),
                clip,
                surface_origin,
            );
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
                code: KeyCode::Left,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(false),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(true),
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
                code: KeyCode::PageUp,
                modifiers,
            }) if modifiers.control => self.focus_item(0),
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if modifiers.control => {
                self.focus_item(self.visible_entries().len().saturating_sub(1))
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item(self.top_item),
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item(
                (self.top_item + self.visible_rows().saturating_sub(1))
                    .min(self.visible_entries().len().saturating_sub(1)),
            ),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) if modifiers.control => self.scroll_horizontal(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if modifiers.control => self.scroll_horizontal(1),
            Event::Key(KeyEvent {
                code: KeyCode::Char('+'),
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(true),
            Event::Key(KeyEvent {
                code: KeyCode::Char('-'),
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(false),
            Event::Key(KeyEvent {
                code: KeyCode::Char('*'),
                modifiers,
            }) if *modifiers == Modifiers::default() => self.expand_all_from_current(),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            })
            | Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => true,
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
            let _ = self.focus_item(value);
            return EventResult::handled().with_focus(self.id);
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                if let Some(item) = self.item_at_position(position, absolute_bounds) {
                    let _ = self.focus_item(item);
                    self.pressed_item = Some(item);
                    self.graph_pressed_item =
                        self.local_point(position, absolute_bounds)
                            .and_then(|local| {
                                self.visible_entries()
                                    .get(item)
                                    .filter(|entry| local.x < entry.graph_width as i32)
                                    .map(|_| item)
                            });
                }
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.pressed_item.is_some() && hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        let _ = self.focus_item(item);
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
                let graph_pressed = self.graph_pressed_item.take();
                if hit_bounds.contains(position)
                    && let Some(item) = self.item_at_position(position, absolute_bounds)
                {
                    let _ = self.focus_item(item);
                    if graph_pressed == Some(item) && was_pressed == Some(item) {
                        let _ = self.toggle_item_expanded(item);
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
        self.graph_pressed_item = None;
        true
    }

    pub(super) fn visible_rows(&self) -> usize {
        self.bounds.size.height as usize
    }

    pub(super) fn visible_entries(&self) -> Vec<OutlineVisibleEntry> {
        fn recurse(
            node: &TreeViewNode,
            path: &mut Vec<usize>,
            level: usize,
            lines: u64,
            last: bool,
            entries: &mut Vec<OutlineVisibleEntry>,
        ) {
            let has_children = node.has_children_hint || !node.children.is_empty();
            entries.push(OutlineVisibleEntry {
                path: path.clone(),
                key: node.key.clone(),
                text: node.text.clone(),
                graph: TreeView::graph_string(level, lines, has_children, node.expanded, last),
                graph_width: (level * 3) + 3,
                visually_expanded: !has_children || node.expanded,
            });

            if has_children && node.expanded {
                let child_lines = if last {
                    lines
                } else {
                    lines | (1_u64 << level)
                };
                let last_index = node.children.len().saturating_sub(1);
                for (index, child) in node.children.iter().enumerate() {
                    path.push(index);
                    recurse(
                        child,
                        path,
                        level + 1,
                        child_lines,
                        index == last_index,
                        entries,
                    );
                    let _ = path.pop();
                }
            }
        }

        let mut entries = Vec::new();
        recurse(&self.root, &mut Vec::new(), 0, 0, true, &mut entries);
        entries
    }

    pub(super) fn graph_string(
        level: usize,
        lines: u64,
        has_children: bool,
        expanded: bool,
        last: bool,
    ) -> String {
        let mut graph = String::new();
        for ancestor in 0..level {
            if (lines & (1_u64 << ancestor)) != 0 {
                graph.push_str("│  ");
            } else {
                graph.push_str("   ");
            }
        }

        graph.push(if last { '└' } else { '├' });
        if has_children {
            graph.push('─');
            graph.push(if expanded { '▾' } else { '▸' });
        } else {
            graph.push('─');
            graph.push('─');
        }
        graph
    }

    pub(super) fn visible_index_path(&self, index: usize) -> Option<Vec<usize>> {
        self.visible_entries()
            .get(index)
            .map(|entry| entry.path.clone())
    }

    pub(super) fn current_path(&self) -> Option<Vec<usize>> {
        self.visible_index_path(self.focused_item)
    }

    pub(super) fn node_at_path_mut(&mut self, path: &[usize]) -> Option<&mut TreeViewNode> {
        let mut node = &mut self.root;
        for index in path {
            node = node.children.get_mut(*index)?;
        }
        Some(node)
    }

    pub(super) fn node_at_path(&self, path: &[usize]) -> Option<&TreeViewNode> {
        let mut node = &self.root;
        for index in path {
            node = node.children.get(*index)?;
        }
        Some(node)
    }

    fn children_at_path_mut(&mut self, path: &[usize]) -> Option<&mut Vec<TreeViewNode>> {
        let mut children = &mut self.root.children;
        for index in path {
            children = &mut children.get_mut(*index)?.children;
        }
        Some(children)
    }

    fn top_key(&self) -> Option<String> {
        self.visible_entries()
            .get(self.top_item)
            .and_then(|entry| entry.key.clone())
    }

    fn restore_navigation(&mut self, selected: Option<&str>, top: Option<&str>) {
        let entries = self.visible_entries();
        if let Some(selected) = selected
            && let Some(index) = entries
                .iter()
                .position(|entry| entry.key.as_deref() == Some(selected))
        {
            self.focused_item = index;
        }
        if let Some(top) = top
            && let Some(index) = entries
                .iter()
                .position(|entry| entry.key.as_deref() == Some(top))
        {
            self.top_item = index;
        }
        self.clamp_state();
    }

    pub(super) fn toggle_item_expanded(&mut self, item: usize) -> bool {
        let Some(path) = self.visible_index_path(item) else {
            return false;
        };
        let Some(node) = self.node_at_path_mut(&path) else {
            return false;
        };
        if node.children.is_empty() && !node.has_children_hint {
            return false;
        }
        node.expanded = !node.expanded;
        self.clamp_state();
        true
    }

    pub(super) fn set_current_expanded(&mut self, expanded: bool) -> bool {
        let Some(path) = self.current_path() else {
            return false;
        };
        let Some(node) = self.node_at_path_mut(&path) else {
            return false;
        };
        if node.children.is_empty() && !node.has_children_hint {
            return false;
        }
        let changed = node.expanded != expanded;
        node.expanded = expanded;
        self.clamp_state();
        changed
    }

    pub(super) fn expand_all_from_current(&mut self) -> bool {
        fn recurse(node: &mut TreeViewNode) {
            if node.children.is_empty() {
                return;
            }
            node.expanded = true;
            for child in &mut node.children {
                recurse(child);
            }
        }

        let Some(path) = self.current_path() else {
            return false;
        };
        let Some(node) = self.node_at_path_mut(&path) else {
            return false;
        };
        recurse(node);
        self.clamp_state();
        true
    }

    pub(super) fn item_at_position(&self, position: Point, absolute_bounds: Rect) -> Option<usize> {
        if !absolute_bounds.contains(position) {
            return None;
        }

        let local_y = (position.y - absolute_bounds.top()) as usize;
        let item = self.top_item + local_y;
        (item < self.visible_entries().len()).then_some(item)
    }

    pub(super) fn local_point(&self, position: Point, absolute_bounds: Rect) -> Option<Point> {
        absolute_bounds
            .contains(position)
            .then_some(position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
    }

    pub(super) fn max_horizontal_offset(&self) -> usize {
        self.visible_entries()
            .iter()
            .map(|entry| entry.graph.chars().count() + entry.text.chars().count())
            .max()
            .unwrap_or(0)
            .saturating_sub(self.bounds.size.width as usize)
    }

    pub(super) fn has_active_horizontal_scrollbar(&self) -> bool {
        self.horizontal_scrollbar.is_some() && self.max_horizontal_offset() > 0
    }

    pub(super) fn max_top_item(&self) -> usize {
        self.visible_entries()
            .len()
            .saturating_sub(self.visible_rows())
    }

    pub(super) fn clamp_state(&mut self) {
        let count = self.visible_entries().len();
        if count == 0 {
            self.focused_item = 0;
            self.top_item = 0;
            self.horizontal_offset = 0;
            return;
        }

        self.focused_item = self.focused_item.min(count - 1);
        self.top_item = self.top_item.min(self.max_top_item());
        self.horizontal_offset = self.horizontal_offset.min(self.max_horizontal_offset());
        self.sync_vertical_scrollbar();
        self.sync_horizontal_scrollbar();
    }

    pub(super) fn focus_item_relative(&mut self, delta: i32) -> bool {
        let count = self.visible_entries().len();
        if count == 0 {
            self.focused_item = 0;
            self.top_item = 0;
            return false;
        }

        let next = (self.focused_item as i32 + delta).clamp(0, count as i32 - 1);
        self.focus_item(next as usize)
    }

    pub(super) fn focus_item(&mut self, item: usize) -> bool {
        let count = self.visible_entries().len();
        if count == 0 {
            self.focused_item = 0;
            self.top_item = 0;
            return false;
        }

        let item = item.min(count - 1);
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

    pub(super) fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right(),
            absolute_bounds.top(),
            1,
            absolute_bounds.size.height,
        )
    }

    pub(super) fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom(),
            absolute_bounds.size.width,
            1,
        )
    }

    pub(super) fn sync_vertical_scrollbar(&mut self) {
        let max = self.visible_entries().len().saturating_sub(1) as i32;
        let page_step = self.visible_rows().saturating_sub(1).max(1) as i32;
        let value = self.focused_item as i32;
        let Some(scrollbar) = &mut self.vertical_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }

    pub(super) fn sync_horizontal_scrollbar(&mut self) {
        let max = self.max_horizontal_offset() as i32;
        let page_step = self.bounds.size.width.saturating_sub(1).max(1) as i32;
        let value = self.horizontal_offset as i32;
        let Some(scrollbar) = &mut self.horizontal_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }
}

fn expanded_by_key(root: &TreeViewNode) -> std::collections::BTreeMap<String, bool> {
    fn collect(node: &TreeViewNode, expanded: &mut std::collections::BTreeMap<String, bool>) {
        if let Some(key) = &node.key {
            expanded.insert(key.clone(), node.expanded);
        }
        for child in &node.children {
            collect(child, expanded);
        }
    }
    let mut expanded = std::collections::BTreeMap::new();
    collect(root, &mut expanded);
    expanded
}

fn apply_expanded_by_key(
    node: &mut TreeViewNode,
    expanded: &std::collections::BTreeMap<String, bool>,
) {
    if let Some(value) = node.key.as_ref().and_then(|key| expanded.get(key)) {
        node.expanded = *value;
    }
    for child in &mut node.children {
        apply_expanded_by_key(child, expanded);
    }
}

fn node_by_key<'a>(node: &'a TreeViewNode, key: &str) -> Option<&'a TreeViewNode> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| node_by_key(child, key))
}

fn node_by_key_mut<'a>(node: &'a mut TreeViewNode, key: &str) -> Option<&'a mut TreeViewNode> {
    if node.key.as_deref() == Some(key) {
        return Some(node);
    }
    node.children
        .iter_mut()
        .find_map(|child| node_by_key_mut(child, key))
}

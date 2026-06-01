use std::{borrow::Cow, collections::BTreeMap};

use crate::core::{
    Cell, CommandId, KeyCode, KeyEvent, MenuPopupGlyphs, MouseButton, MouseEvent, Point, Rect,
    Style, Surface, Theme,
};

use super::{
    CommandPaletteEntry, CommandPaletteOptions, HC_NO_CONTEXT, HelpContext, SHADOW_OFFSET_X,
    SHADOW_OFFSET_Y, Themed, command_palette_label, current_local_time_string, draw_menu_text,
    push_command_palette_entry, write_shadow_overlay,
};

/// A keyboard shortcut advertised and handled by a menu item.
///
/// Free Vision stores both the raw keycode and the right-aligned label shown
/// inside popup menus, so the Rust model keeps those two concerns together.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MenuShortcut {
    key: KeyEvent,
    label: String,
}

/// A top-level or popup menu item.
///
/// This deliberately mirrors the Pascal menu record more closely than the
/// earlier command-only version: items can be separators, can advertise a
/// keyboard shortcut, and can be disabled without disappearing from the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    text: String,
    help_ctx: HelpContext,
    enabled: bool,
    shortcut: Option<MenuShortcut>,
    kind: MenuItemKind,
}

impl MenuItem {
    #[must_use]
    pub fn new(text: impl Into<String>, command: CommandId, help_ctx: HelpContext) -> Self {
        Self {
            text: text.into(),
            help_ctx,
            enabled: true,
            shortcut: None,
            kind: MenuItemKind::Command(command),
        }
    }

    #[must_use]
    pub fn submenu(text: impl Into<String>, help_ctx: HelpContext, items: Vec<MenuItem>) -> Self {
        Self {
            text: text.into(),
            help_ctx,
            enabled: true,
            shortcut: None,
            kind: MenuItemKind::SubMenu(items),
        }
    }

    #[must_use]
    pub fn separator() -> Self {
        Self {
            text: String::new(),
            help_ctx: HC_NO_CONTEXT,
            enabled: false,
            shortcut: None,
            kind: MenuItemKind::Separator,
        }
    }

    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    #[must_use]
    pub fn with_hotkey(mut self, label: impl Into<String>, key: KeyEvent) -> Self {
        self.shortcut = Some(MenuShortcut {
            key,
            label: label.into(),
        });
        self
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    #[must_use]
    pub fn hotkey_label(&self) -> Option<&str> {
        self.shortcut
            .as_ref()
            .map(|shortcut| shortcut.label.as_str())
    }

    #[must_use]
    pub fn command_id(&self) -> Option<CommandId> {
        self.command()
    }

    #[must_use]
    fn display_text(&self) -> Cow<'_, str> {
        if !self.text.contains('~') {
            return Cow::Borrowed(&self.text);
        }

        Cow::Owned(self.text.chars().filter(|ch| *ch != '~').collect())
    }

    fn mnemonic(&self) -> Option<char> {
        let mut chars = self.text.chars();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                return chars.next().map(|mnemonic| mnemonic.to_ascii_uppercase());
            }
        }
        None
    }

    fn command(&self) -> Option<CommandId> {
        match self.kind {
            MenuItemKind::Command(command) => Some(command),
            MenuItemKind::Separator | MenuItemKind::SubMenu(_) => None,
        }
    }

    #[must_use]
    pub fn submenu_items(&self) -> Option<&[MenuItem]> {
        match &self.kind {
            MenuItemKind::Separator | MenuItemKind::Command(_) => None,
            MenuItemKind::SubMenu(items) => Some(items),
        }
    }

    pub(super) fn submenu_items_mut(&mut self) -> Option<&mut Vec<MenuItem>> {
        match &mut self.kind {
            MenuItemKind::Separator | MenuItemKind::Command(_) => None,
            MenuItemKind::SubMenu(items) => Some(items),
        }
    }

    fn is_separator(&self) -> bool {
        matches!(self.kind, MenuItemKind::Separator)
    }

    fn is_enabled(&self) -> bool {
        !self.is_separator() && self.enabled
    }

    fn is_effectively_enabled(&self, is_command_enabled: &dyn Fn(CommandId) -> bool) -> bool {
        self.enabled
            && !self.is_separator()
            && match self.kind {
                MenuItemKind::Separator => false,
                MenuItemKind::SubMenu(_) => true,
                MenuItemKind::Command(command) => is_command_enabled(command),
            }
    }

    fn matches_mnemonic(&self, ch: char) -> bool {
        self.is_enabled()
            && self
                .mnemonic()
                .is_some_and(|mnemonic| mnemonic == ch.to_ascii_uppercase())
    }

    fn matches_hotkey(&self, key: KeyEvent) -> bool {
        self.is_enabled()
            && self
                .shortcut
                .as_ref()
                .is_some_and(|shortcut| shortcut.key == key)
    }

    fn collect_command_palette_entries(
        &self,
        path: &mut Vec<String>,
        options: CommandPaletteOptions,
        entries: &mut Vec<CommandPaletteEntry>,
        seen_commands: &mut BTreeMap<CommandId, usize>,
    ) {
        if self.is_separator() || (!self.enabled && !options.include_static_disabled) {
            return;
        }

        let label = command_palette_label(&self.text);
        match &self.kind {
            MenuItemKind::Command(command) => {
                let command_label = if path.is_empty() {
                    label.clone()
                } else {
                    format!("{} / {}", path.join(" / "), label)
                };
                let mut keywords = path.clone();
                if let Some(shortcut) = &self.shortcut {
                    keywords.push(shortcut.label.clone());
                }
                keywords.push(label);
                push_command_palette_entry(
                    entries,
                    seen_commands,
                    CommandPaletteEntry::new(command_palette_label(&self.text), *command)
                        .with_full_label(command_label)
                        .with_hotkey_label(
                            self.shortcut
                                .as_ref()
                                .map(|shortcut| shortcut.label.clone())
                                .unwrap_or_default(),
                        )
                        .with_keywords(keywords),
                );
            }
            MenuItemKind::SubMenu(items) => {
                path.push(label);
                for item in items {
                    item.collect_command_palette_entries(path, options, entries, seen_commands);
                }
                path.pop();
            }
            MenuItemKind::Separator => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuItemKind {
    Separator,
    Command(CommandId),
    SubMenu(Vec<MenuItem>),
}

/// A top-level menu bar.
///
/// The current implementation covers the first retained menu-bar milestone:
/// a selectable top row with help contexts and command activation. Popup menu
/// boxes can later grow out of this model instead of replacing it.
#[derive(Debug, Clone)]
pub struct MenuBar {
    items: Vec<MenuItem>,
    pub(super) active_index: Option<usize>,
    pressed_index: Option<usize>,
    show_clock: bool,
    normal_style: Themed<Style>,
    selected_style: Themed<Style>,
    disabled_style: Themed<Style>,
    selected_disabled_style: Themed<Style>,
    normal_hotkey_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuBarAction {
    Ignored,
    Handled,
    OpenPopup(usize),
    Command(CommandId),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PopupAction {
    Ignored,
    Handled,
    Command(CommandId),
    OpenSubMenu(usize),
    NavigateLeft,
    NavigateRight,
    Close,
    CloseAndContinue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PopupDispatch {
    Consumed(Option<CommandId>),
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EventDispatch {
    Consumed(Option<CommandId>),
    Continue,
}

#[derive(Debug, Clone)]
pub(super) struct MenuPopup {
    pub(super) items: Vec<MenuItem>,
    pub(super) active_index: Option<usize>,
    pressed_index: Option<usize>,
    pub(super) bounds: Rect,
    normal_style: Themed<Style>,
    selected_style: Themed<Style>,
    disabled_style: Themed<Style>,
    selected_disabled_style: Themed<Style>,
    frame_style: Themed<Style>,
    shadow_style: Themed<Style>,
    glyphs: Themed<MenuPopupGlyphs>,
    normal_hotkey_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
    shadows_enabled: Themed<bool>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct PopupStack(pub(super) Vec<MenuPopup>);

impl PopupStack {
    pub(super) fn is_some(&self) -> bool {
        !self.0.is_empty()
    }

    #[cfg(test)]
    pub(super) fn is_none(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn as_ref(&self) -> Option<&MenuPopup> {
        self.0.last()
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn pop(&mut self) -> Option<MenuPopup> {
        self.0.pop()
    }

    pub(super) fn push(&mut self, popup: MenuPopup) {
        self.0.push(popup);
    }

    pub(super) fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    pub(super) fn get(&self, index: usize) -> Option<&MenuPopup> {
        self.0.get(index)
    }

    pub(super) fn get_mut(&mut self, index: usize) -> Option<&mut MenuPopup> {
        self.0.get_mut(index)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &MenuPopup> {
        self.0.iter()
    }

    pub(super) fn rposition_contains(&self, position: Point) -> Option<usize> {
        self.0.iter().rposition(|popup| popup.contains(position))
    }
}

impl MenuPopup {
    fn new(items: &[MenuItem], bounds: Rect) -> Self {
        let theme = Theme::default();
        let width = popup_width(items);
        let height = items.len() as u16 + 2;
        let popup_bounds = Rect::new(
            bounds.left(),
            bounds.top(),
            width.min(bounds.size.width.max(1)),
            height.min(bounds.size.height.max(1)),
        );

        Self {
            items: items.to_vec(),
            active_index: first_navigable_index(items, &|_| true),
            pressed_index: None,
            bounds: popup_bounds,
            normal_style: Themed::new(theme.menu_popup.normal_style),
            selected_style: Themed::new(theme.menu_popup.selected_style),
            disabled_style: Themed::new(theme.menu_popup.disabled_style),
            selected_disabled_style: Themed::new(theme.menu_popup.selected_disabled_style),
            frame_style: Themed::new(theme.menu_popup.frame_style),
            shadow_style: Themed::new(theme.menu_popup.shadow_style),
            glyphs: Themed::new(theme.menu_popup.glyphs),
            normal_hotkey_style: Themed::new(theme.menu_popup.normal_hotkey_style),
            selected_hotkey_style: Themed::new(theme.menu_popup.selected_hotkey_style),
            shadows_enabled: Themed::new(theme.menu_popup.shadows_enabled),
        }
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.normal_style.apply_theme(theme.menu_popup.normal_style);
        self.selected_style
            .apply_theme(theme.menu_popup.selected_style);
        self.disabled_style
            .apply_theme(theme.menu_popup.disabled_style);
        self.selected_disabled_style
            .apply_theme(theme.menu_popup.selected_disabled_style);
        self.frame_style.apply_theme(theme.menu_popup.frame_style);
        self.shadow_style.apply_theme(theme.menu_popup.shadow_style);
        self.glyphs.apply_theme(theme.menu_popup.glyphs);
        self.normal_hotkey_style
            .apply_theme(theme.menu_popup.normal_hotkey_style);
        self.selected_hotkey_style
            .apply_theme(theme.menu_popup.selected_hotkey_style);
        self.shadows_enabled
            .apply_theme(theme.menu_popup.shadows_enabled);
    }

    pub(super) fn reposition_below(
        item_bounds: Rect,
        root_bounds: Rect,
        items: &[MenuItem],
    ) -> Self {
        let width = i32::from(popup_width(items));
        let height = items.len() as i32 + 2;
        let mut left = item_bounds.left();
        let mut top = item_bounds.bottom();
        if left + width > root_bounds.right() {
            left = (root_bounds.right() - width).max(root_bounds.left());
        }
        if top + height > root_bounds.bottom() {
            top = (root_bounds.bottom() - height).max(root_bounds.top() + 1);
        }

        Self::new(
            items,
            Rect::new(left, top, width.max(1) as u16, height.max(1) as u16),
        )
    }

    pub(super) fn reposition_right(
        item_bounds: Rect,
        root_bounds: Rect,
        items: &[MenuItem],
    ) -> Self {
        let width = i32::from(popup_width(items));
        let height = items.len() as i32 + 2;
        // Keep cascading popups visually adjacent but non-overlapping so the
        // parent item continues to own hover tracking right up to its border.
        let mut left = item_bounds.right() + 1;
        let mut top = item_bounds.top();

        if left + width > root_bounds.right() {
            left = (item_bounds.left() - width - 1).max(root_bounds.left());
        }
        if top + height > root_bounds.bottom() {
            top = (root_bounds.bottom() - height).max(root_bounds.top());
        }

        Self::new(
            items,
            Rect::new(left, top, width.max(1) as u16, height.max(1) as u16),
        )
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        surface_origin: Point,
        clip: Rect,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        if self.shadows_enabled.resolve() {
            self.draw_shadow(surface, surface_origin, clip);
        }

        let Some(bounds) = self.bounds.intersect(clip) else {
            return;
        };
        let frame_style = self.frame_style.resolve();
        let glyphs = self.glyphs.resolve();

        let outer_left = self.bounds.left();
        let outer_right = self.bounds.right() - 1;
        let left = outer_left + 1;
        let right = outer_right - 1;
        let top = self.bounds.top();
        let bottom = self.bounds.bottom() - 1;

        for y in top..=bottom {
            let _ = surface.write_cell(
                Point::new(outer_left, y),
                Cell::new(" ", frame_style),
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(outer_right, y),
                Cell::new(" ", frame_style),
                surface_origin,
                bounds,
            );
        }

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), frame_style),
            surface_origin,
            bounds,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), frame_style),
            surface_origin,
            bounds,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), frame_style),
            surface_origin,
            bounds,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), frame_style),
            surface_origin,
            bounds,
        );

        for x in (left + 1)..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                bounds,
            );
        }
        for y in (top + 1)..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                bounds,
            );
        }

        for (index, item) in self.items.iter().enumerate() {
            let row_y = top + 1 + index as i32;
            if item.is_separator() {
                let _ = surface.write_cell(
                    Point::new(left, row_y),
                    Cell::new(glyphs.separator_left.to_string(), frame_style),
                    surface_origin,
                    bounds,
                );
                for x in (left + 1)..right {
                    let _ = surface.write_cell(
                        Point::new(x, row_y),
                        Cell::new(glyphs.separator_horizontal.to_string(), frame_style),
                        surface_origin,
                        bounds,
                    );
                }
                let _ = surface.write_cell(
                    Point::new(right, row_y),
                    Cell::new(glyphs.separator_right.to_string(), frame_style),
                    surface_origin,
                    bounds,
                );
                continue;
            }

            let item_enabled = item.is_effectively_enabled(&is_command_enabled);
            let style = self.item_style(index, item, &is_command_enabled);
            let hotkey_style = if self.active_index == Some(index) && item_enabled {
                self.selected_hotkey_style.resolve()
            } else if item_enabled {
                self.normal_hotkey_style.resolve()
            } else {
                style
            };
            for x in (left + 1)..right {
                let _ = surface.write_cell(
                    Point::new(x, row_y),
                    Cell::new(" ", style),
                    surface_origin,
                    bounds,
                );
            }

            let content_x = left + 1;
            let text = format!(" {} ", item.display_text());
            let _ = surface.write_cell(
                Point::new(content_x, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            draw_menu_text(
                surface,
                Point::new(content_x + 1, row_y),
                &item.text,
                style,
                hotkey_style,
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(content_x + text.chars().count() as i32 - 1, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );

            if let Some(shortcut) = &item.shortcut {
                let shortcut_x = outer_right - shortcut.label.chars().count() as i32 - 2;
                if shortcut_x > content_x {
                    surface.write_text(
                        Point::new(shortcut_x, row_y),
                        &shortcut.label,
                        style,
                        surface_origin,
                        bounds,
                    );
                }
            }

            if item.submenu_items().is_some() {
                let _ = surface.write_cell(
                    Point::new(outer_right - 3, row_y),
                    Cell::new(glyphs.submenu_marker.to_string(), style),
                    surface_origin,
                    bounds,
                );
            }
        }
    }

    fn draw_shadow(&self, surface: &mut Surface, surface_origin: Point, clip: Rect) {
        // Popup menus should use the same shadow geometry as dialogs/windows,
        // so their lower edge lands two cells to the right and one row below.
        let bounds = self.bounds;
        let shadow_style = self.shadow_style.resolve();

        for y in (bounds.top() + SHADOW_OFFSET_Y)..(bounds.bottom() + SHADOW_OFFSET_Y) {
            for x in bounds.right()..(bounds.right() + SHADOW_OFFSET_X) {
                write_shadow_overlay(
                    surface,
                    Point::new(x, y),
                    shadow_style,
                    surface_origin,
                    clip,
                );
            }
        }

        for x in (bounds.left() + SHADOW_OFFSET_X)..(bounds.right() + SHADOW_OFFSET_X) {
            write_shadow_overlay(
                surface,
                Point::new(x, bounds.bottom()),
                shadow_style,
                surface_origin,
                clip,
            );
        }
    }

    pub(super) fn help_ctx(&self) -> Option<HelpContext> {
        self.active_index
            .and_then(|index| self.items.get(index))
            .map(|item| item.help_ctx)
    }

    fn contains(&self, position: Point) -> bool {
        self.bounds.contains(position)
    }

    pub(super) fn handle_key_event(
        &mut self,
        key: KeyEvent,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> PopupAction {
        if let Some(command) = find_hotkey_in_items(&self.items, key, &is_command_enabled) {
            return PopupAction::Command(command);
        }

        match key.code {
            KeyCode::Up => {
                self.move_active(-1, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::Down => {
                self.move_active(1, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::Home => {
                self.active_index = first_navigable_index(&self.items, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::End => {
                self.active_index = last_navigable_index(&self.items, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::Enter => self.current_action(&is_command_enabled),
            KeyCode::Left => PopupAction::NavigateLeft,
            KeyCode::Right => PopupAction::NavigateRight,
            KeyCode::Escape => PopupAction::Close,
            KeyCode::Char(ch) => {
                if let Some(index) = self.items.iter().position(|item| item.matches_mnemonic(ch)) {
                    self.active_index = Some(index);
                    self.current_action(&is_command_enabled)
                } else {
                    PopupAction::Ignored
                }
            }
            _ => PopupAction::Ignored,
        }
    }

    pub(super) fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> PopupAction {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                if !self.contains(position) {
                    return PopupAction::CloseAndContinue;
                }
                if let Some(index) = self.mouse_hover_index(position, &is_command_enabled) {
                    self.active_index = Some(index);
                }
                self.pressed_index = self.active_index;
                PopupAction::Handled
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.contains(position) {
                    let Some(index) = self.mouse_hover_index(position, &is_command_enabled) else {
                        if let Some(active_index) = self.active_submenu_index()
                            && self.row_index_at(position) == Some(active_index)
                        {
                            return PopupAction::OpenSubMenu(active_index);
                        }
                        return PopupAction::Handled;
                    };
                    if self.active_index == Some(index) {
                        return if self.items[index].submenu_items().is_some() {
                            PopupAction::OpenSubMenu(index)
                        } else {
                            PopupAction::Handled
                        };
                    }
                    self.active_index = Some(index);
                    if self.pressed_index.is_some() {
                        self.pressed_index = self.active_index;
                    }

                    if let Some(index) = self.active_submenu_index() {
                        PopupAction::OpenSubMenu(index)
                    } else {
                        PopupAction::Handled
                    }
                } else {
                    if self.pressed_index.is_some() {
                        PopupAction::Handled
                    } else {
                        PopupAction::Ignored
                    }
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if !self.contains(position) {
                    self.pressed_index = None;
                    return PopupAction::CloseAndContinue;
                }
                let released = self.mouse_hover_index(position, &is_command_enabled);
                let pressed = self.pressed_index.take();
                self.active_index = released.or(self.active_index);
                if pressed == released {
                    return self.current_action(&is_command_enabled);
                }
                PopupAction::Handled
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => PopupAction::Ignored,
        }
    }

    fn current_action(&self, is_command_enabled: &dyn Fn(CommandId) -> bool) -> PopupAction {
        let Some(index) = self.active_index else {
            return PopupAction::Ignored;
        };
        let Some(item) = self.items.get(index) else {
            return PopupAction::Ignored;
        };
        if !item.is_effectively_enabled(&is_command_enabled) {
            return PopupAction::Handled;
        }
        if item.submenu_items().is_some() {
            PopupAction::OpenSubMenu(index)
        } else if let Some(command) = item.command() {
            PopupAction::Command(command)
        } else {
            PopupAction::Ignored
        }
    }

    fn item_index_at(&self, position: Point) -> Option<usize> {
        if !self.contains(position) {
            return None;
        }
        if position.x < self.bounds.left() + 2 || position.x >= self.bounds.right() - 2 {
            return None;
        }
        let row = position.y - self.bounds.top() - 1;
        if row < 0 {
            return None;
        }
        let index = row as usize;
        self.items.get(index).map(|_| index)
    }

    fn row_index_at(&self, position: Point) -> Option<usize> {
        if !self.contains(position) {
            return None;
        }
        let row = position.y - self.bounds.top() - 1;
        if row < 0 {
            return None;
        }
        let index = row as usize;
        self.items.get(index).map(|_| index)
    }

    fn mouse_hover_index(
        &self,
        position: Point,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Option<usize> {
        let index = self.item_index_at(position)?;
        let item = &self.items[index];
        (!item.is_separator() && item.is_effectively_enabled(&is_command_enabled)).then_some(index)
    }

    fn move_active(&mut self, delta: i32, is_command_enabled: &dyn Fn(CommandId) -> bool) {
        let selectable = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                item.is_effectively_enabled(&is_command_enabled)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        if selectable.is_empty() {
            self.active_index = None;
            return;
        }
        let current_slot = self
            .active_index
            .and_then(|current| selectable.iter().position(|index| *index == current))
            .unwrap_or(0) as i32;
        let next_slot = (current_slot + delta).rem_euclid(selectable.len() as i32) as usize;
        self.active_index = Some(selectable[next_slot]);
    }

    fn item_style(
        &self,
        index: usize,
        item: &MenuItem,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Style {
        match (
            self.active_index == Some(index),
            item.is_effectively_enabled(&is_command_enabled),
        ) {
            (true, true) => self.selected_style.resolve(),
            (false, true) => self.normal_style.resolve(),
            (true, false) => self.selected_disabled_style.resolve(),
            (false, false) => self.disabled_style.resolve(),
        }
    }

    pub(super) fn item_bounds(&self, index: usize) -> Option<Rect> {
        self.items.get(index)?;
        let row_y = self.bounds.top() + 1 + index as i32;
        Some(Rect::new(
            self.bounds.left() + 2,
            row_y,
            self.bounds.size.width.saturating_sub(4),
            1,
        ))
    }

    pub(super) fn active_submenu_index(&self) -> Option<usize> {
        let index = self.active_index?;
        self.items
            .get(index)
            .and_then(MenuItem::submenu_items)
            .map(|_| index)
    }
}

impl MenuBar {
    #[must_use]
    pub fn new(items: Vec<MenuItem>) -> Self {
        let theme = Theme::default();
        Self {
            items,
            active_index: None,
            pressed_index: None,
            show_clock: false,
            normal_style: Themed::new(theme.menu_bar.normal_style),
            selected_style: Themed::new(theme.menu_bar.selected_style),
            disabled_style: Themed::new(theme.menu_bar.disabled_style),
            selected_disabled_style: Themed::new(theme.menu_bar.selected_disabled_style),
            normal_hotkey_style: Themed::new(theme.menu_bar.normal_hotkey_style),
            selected_hotkey_style: Themed::new(theme.menu_bar.selected_hotkey_style),
        }
    }

    #[must_use]
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    #[must_use]
    pub const fn show_clock(&self) -> bool {
        self.show_clock
    }

    #[must_use]
    pub const fn with_show_clock(mut self, show_clock: bool) -> Self {
        self.show_clock = show_clock;
        self
    }

    pub(super) fn collect_command_palette_entries(
        &self,
        options: CommandPaletteOptions,
        entries: &mut Vec<CommandPaletteEntry>,
        seen_commands: &mut BTreeMap<CommandId, usize>,
    ) {
        let mut path = Vec::new();
        for item in &self.items {
            item.collect_command_palette_entries(&mut path, options, entries, seen_commands);
        }
    }

    pub(super) fn item(&self, index: usize) -> Option<&MenuItem> {
        self.items.get(index)
    }

    pub(super) fn has_mnemonic(&self, ch: char) -> bool {
        self.items.iter().any(|item| item.matches_mnemonic(ch))
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.normal_style.apply_theme(theme.menu_bar.normal_style);
        self.selected_style
            .apply_theme(theme.menu_bar.selected_style);
        self.disabled_style
            .apply_theme(theme.menu_bar.disabled_style);
        self.selected_disabled_style
            .apply_theme(theme.menu_bar.selected_disabled_style);
        self.normal_hotkey_style
            .apply_theme(theme.menu_bar.normal_hotkey_style);
        self.selected_hotkey_style
            .apply_theme(theme.menu_bar.selected_hotkey_style);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        surface_origin: Point,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        if bounds.size.height == 0 {
            return;
        }
        let normal_style = self.normal_style.resolve();
        let selected_style = self.selected_style.resolve();
        let disabled_style = self.disabled_style.resolve();
        let selected_disabled_style = self.selected_disabled_style.resolve();

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, bounds.top()),
                Cell::new(" ", normal_style),
                surface_origin,
                bounds,
            );
        }

        let mut x = bounds.left();
        for (index, item) in self.items.iter().enumerate() {
            let item_enabled = item.is_effectively_enabled(&is_command_enabled);
            let (style, hotkey_style) = match (self.active_index == Some(index), item_enabled) {
                (true, true) => (selected_style, self.selected_hotkey_style.resolve()),
                (false, true) => (normal_style, self.normal_hotkey_style.resolve()),
                (true, false) => (selected_disabled_style, selected_disabled_style),
                (false, false) => (disabled_style, disabled_style),
            };
            let text = format!(" {} ", item.display_text());
            let _ = surface.write_cell(
                Point::new(x, bounds.top()),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            draw_menu_text(
                surface,
                Point::new(x + 1, bounds.top()),
                &item.text,
                style,
                hotkey_style,
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(x + text.chars().count() as i32 - 1, bounds.top()),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            x += text.chars().count() as i32;
        }

        if self.show_clock {
            let clock = current_local_time_string();
            let clock_width = clock.chars().count() as i32;
            let clock_x = bounds.right() - clock_width - 1;
            if clock_x >= x && clock_x >= bounds.left() {
                surface.write_text(
                    Point::new(clock_x, bounds.top()),
                    &clock,
                    normal_style,
                    surface_origin,
                    bounds,
                );
            }
        }
    }

    pub(super) fn handle_key_event(
        &mut self,
        key: KeyEvent,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> MenuBarAction {
        if key.code == KeyCode::Function(10) && key.modifiers == crate::core::Modifiers::default() {
            let Some(first_enabled) = first_enabled_item_index(&self.items, &is_command_enabled)
            else {
                return MenuBarAction::Ignored;
            };
            self.active_index = Some(self.active_index.unwrap_or(first_enabled));
            self.pressed_index = None;
            return MenuBarAction::Handled;
        }

        if let Some(command) = find_hotkey_in_items(&self.items, key, &is_command_enabled) {
            return MenuBarAction::Command(command);
        }

        if key.modifiers.alt
            && !key.modifiers.shift
            && !key.modifiers.control
            && let Some(index) = self.items.iter().position(|item| match key.code {
                KeyCode::Char(ch) => item.matches_mnemonic(ch),
                _ => false,
            })
        {
            self.active_index = Some(index);
            return self.item_action(index, &is_command_enabled);
        }

        if !self.is_active() {
            return MenuBarAction::Ignored;
        }

        match key.code {
            KeyCode::Char(ch) => {
                if let Some(index) = self.items.iter().position(|item| item.matches_mnemonic(ch)) {
                    self.active_index = Some(index);
                    self.item_action(index, &is_command_enabled)
                } else {
                    MenuBarAction::Handled
                }
            }
            KeyCode::Left => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.activate_relative(-1, &is_command_enabled);
                MenuBarAction::Handled
            }
            KeyCode::Right => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.activate_relative(1, &is_command_enabled);
                MenuBarAction::Handled
            }
            KeyCode::Home => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.active_index = Some(0);
                MenuBarAction::Handled
            }
            KeyCode::End => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.active_index = Some(self.items.len() - 1);
                MenuBarAction::Handled
            }
            KeyCode::Enter | KeyCode::Down => {
                let Some(active) = self.active_index else {
                    return MenuBarAction::Ignored;
                };
                self.item_action(active, &is_command_enabled)
            }
            KeyCode::Escape => {
                if self.active_index.take().is_some() {
                    self.pressed_index = None;
                    MenuBarAction::Close
                } else {
                    MenuBarAction::Ignored
                }
            }
            _ => MenuBarAction::Handled,
        }
    }

    pub(super) fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> MenuBarAction {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.active_index = self.mouse_hover_index(position, bounds, &is_command_enabled);
                self.pressed_index = self.active_index;
                if let Some(index) = self.active_index {
                    if self.item(index).and_then(MenuItem::submenu_items).is_some() {
                        MenuBarAction::OpenPopup(index)
                    } else {
                        MenuBarAction::Handled
                    }
                } else {
                    MenuBarAction::Ignored
                }
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.pressed_index.is_none() && self.active_index.is_none() {
                    return MenuBarAction::Ignored;
                }

                let hovered = self.mouse_hover_index(position, bounds, &is_command_enabled);
                self.pressed_index = hovered;

                let Some(index) = hovered else {
                    return MenuBarAction::Handled;
                };

                if self.active_index == Some(index) {
                    return MenuBarAction::Handled;
                }

                self.active_index = Some(index);
                if self.item(index).and_then(MenuItem::submenu_items).is_some() {
                    MenuBarAction::OpenPopup(index)
                } else {
                    MenuBarAction::Handled
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let released = self.mouse_hover_index(position, bounds, &is_command_enabled);
                let pressed = self.pressed_index.take();
                self.active_index = released.or(self.active_index);
                if let Some(index) = pressed.filter(|index| Some(*index) == released) {
                    return self.item_action(index, &is_command_enabled);
                }
                MenuBarAction::Handled
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => MenuBarAction::Ignored,
        }
    }

    pub(super) fn active_help_ctx(&self) -> Option<HelpContext> {
        self.active_index
            .and_then(|index| self.items.get(index))
            .map(|item| item.help_ctx)
    }

    pub(super) fn is_active(&self) -> bool {
        self.active_index.is_some()
    }

    pub(super) fn deactivate(&mut self) {
        self.active_index = None;
        self.pressed_index = None;
    }

    fn item_index_at(&self, position: Point, bounds: Rect) -> Option<usize> {
        if !bounds.contains(position) {
            return None;
        }

        let mut x = bounds.left();
        for (index, item) in self.items.iter().enumerate() {
            let width = format!(" {} ", item.display_text()).chars().count() as i32;
            if position.x >= x && position.x < x + width {
                return Some(index);
            }
            x += width;
        }

        None
    }

    fn mouse_hover_index(
        &self,
        position: Point,
        bounds: Rect,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Option<usize> {
        let index = self.item_index_at(position, bounds)?;
        self.items[index]
            .is_effectively_enabled(&is_command_enabled)
            .then_some(index)
    }

    pub(super) fn activate_relative(
        &mut self,
        delta: i32,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        let selectable = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                item.is_effectively_enabled(&is_command_enabled)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        if selectable.is_empty() {
            self.active_index = None;
            return;
        }

        let current_slot = self
            .active_index
            .and_then(|current| selectable.iter().position(|index| *index == current))
            .unwrap_or(0) as i32;
        let next_slot = (current_slot + delta).rem_euclid(selectable.len() as i32) as usize;
        self.active_index = Some(selectable[next_slot]);
    }

    pub(super) fn item_bounds(&self, index: usize, bounds: Rect) -> Option<Rect> {
        let mut x = bounds.left();
        for (current, item) in self.items.iter().enumerate() {
            let width = format!(" {} ", item.display_text()).chars().count() as i32;
            if current == index {
                return Some(Rect::new(x, bounds.top(), width as u16, 1));
            }
            x += width;
        }
        None
    }

    fn item_action(
        &self,
        index: usize,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> MenuBarAction {
        let Some(item) = self.item(index) else {
            return MenuBarAction::Ignored;
        };
        if !item.is_effectively_enabled(&is_command_enabled) {
            return MenuBarAction::Handled;
        }
        if item.submenu_items().is_some() {
            MenuBarAction::OpenPopup(index)
        } else if let Some(command) = item.command() {
            MenuBarAction::Command(command)
        } else {
            MenuBarAction::Ignored
        }
    }
}

fn popup_width(items: &[MenuItem]) -> u16 {
    let width = items
        .iter()
        .map(|item| {
            if item.is_separator() {
                0
            } else {
                // Free Vision sizes popup menus from the textual item payload
                // first, then adds a fixed chrome margin around it. For
                // command items with a visible shortcut parameter that payload
                // is `" " + Name + " - " + Param`, not just the left label.
                let mut content_width = item.display_text().chars().count() + 2;
                if let Some(shortcut) = &item.shortcut {
                    content_width += shortcut.label.chars().count() + 3;
                }
                content_width
            }
        })
        .max()
        .unwrap_or(0)
        + 5;
    width as u16
}

fn first_navigable_index(
    items: &[MenuItem],
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<usize> {
    items
        .iter()
        .position(|item| item.is_effectively_enabled(&is_command_enabled))
}

fn last_navigable_index(
    items: &[MenuItem],
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<usize> {
    items
        .iter()
        .rposition(|item| item.is_effectively_enabled(&is_command_enabled))
}

fn find_hotkey_in_items(
    items: &[MenuItem],
    key: KeyEvent,
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<CommandId> {
    for item in items {
        if item.matches_hotkey(key) && item.is_effectively_enabled(&is_command_enabled) {
            return item.command();
        }
        if let Some(children) = item.submenu_items()
            && let Some(command) = find_hotkey_in_items(children, key, &is_command_enabled)
        {
            return Some(command);
        }
    }

    None
}

fn first_enabled_item_index(
    items: &[MenuItem],
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<usize> {
    items
        .iter()
        .position(|item| item.is_effectively_enabled(&is_command_enabled))
}

use std::{borrow::Cow, collections::BTreeMap};

use crate::core::{
    Cell, CommandId, KeyCode, KeyEvent, MouseButton, MouseEvent, Point, Rect, Style, Surface, Theme,
};

use super::{
    ActionRegistry, CommandAction, CommandPaletteEntry, CommandPaletteOptions, EventResult,
    Feedback, HelpContext, Themed, command_palette_key_label, command_palette_label,
    draw_menu_text, push_command_palette_entry, text_mnemonic,
};

/// A status-line item that advertises and triggers a command.
///
/// The display text is developer-defined so we can support a more faithful FVision
/// text/mnemonic format later without first locking in a parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusItem {
    text: String,
    key: KeyEvent,
    command: CommandId,
    enabled: bool,
}

impl StatusItem {
    #[must_use]
    pub fn new(text: impl Into<String>, key: KeyEvent, command: CommandId) -> Self {
        Self {
            text: text.into(),
            key,
            command,
            enabled: true,
        }
    }

    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn key(&self) -> KeyEvent {
        self.key
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    fn is_effectively_enabled(&self, is_command_enabled: &dyn Fn(CommandId) -> bool) -> bool {
        self.enabled && is_command_enabled(self.command)
    }

    fn matches_key(&self, key: KeyEvent) -> bool {
        self.key == key
            || alt_character_shortcut_matches(self.key, key)
            || alt_mnemonic_shortcut_matches(&self.text, key)
    }

    fn display_text(&self) -> Cow<'_, str> {
        if !self.text.contains('~') {
            return Cow::Borrowed(&self.text);
        }

        Cow::Owned(self.text.chars().filter(|ch| *ch != '~').collect())
    }
}

/// A context range plus the status items that should be visible inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDef {
    min: HelpContext,
    max: HelpContext,
    items: Vec<StatusItem>,
}

impl StatusDef {
    #[must_use]
    pub fn new<MN, MX>(min: MN, max: MX, items: Vec<StatusItem>) -> Self
    where
        MN: TryInto<HelpContext>,
        MX: TryInto<HelpContext>,
        MN::Error: core::fmt::Debug,
        MX::Error: core::fmt::Debug,
    {
        Self {
            min: min
                .try_into()
                .expect("status def min must fit in HelpContext"),
            max: max
                .try_into()
                .expect("status def max must fit in HelpContext"),
            items,
        }
    }

    #[must_use]
    pub fn from_actions<'a, MN, MX, I>(min: MN, max: MX, actions: I) -> Self
    where
        MN: TryInto<HelpContext>,
        MX: TryInto<HelpContext>,
        MN::Error: core::fmt::Debug,
        MX::Error: core::fmt::Debug,
        I: IntoIterator<Item = &'a CommandAction>,
    {
        Self::new(
            min,
            max,
            actions
                .into_iter()
                .filter_map(CommandAction::status_item)
                .collect(),
        )
    }

    #[must_use]
    pub fn items(&self) -> &[StatusItem] {
        &self.items
    }

    const fn matches(&self, help_ctx: HelpContext) -> bool {
        help_ctx >= self.min && help_ctx <= self.max
    }
}

pub type StatusHintProvider = fn(HelpContext) -> Option<Cow<'static, str>>;

/// A context-sensitive command bar shown on the bottom row.
///
/// This mirrors FVision's model more closely than the temporary feedback
/// strip did: developer-defined status items stay visible, while hints and
/// generic feedback share the remainder of the bar.
#[derive(Debug, Clone)]
pub struct StatusLine {
    defs: Vec<StatusDef>,
    hint_provider: Option<StatusHintProvider>,
    action_hints: Option<ActionRegistry>,
    normal_style: Themed<Style>,
    selected_style: Themed<Style>,
    disabled_style: Themed<Style>,
    selected_disabled_style: Themed<Style>,
    feedback_error_style: Themed<Style>,
    normal_hotkey_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
    separator_style: Themed<Style>,
    separator_text: Themed<&'static str>,
    pressed_index: Option<usize>,
}

impl StatusLine {
    #[must_use]
    pub fn new() -> Self {
        let theme = Theme::default();
        Self {
            defs: Vec::new(),
            hint_provider: None,
            action_hints: None,
            normal_style: Themed::new(theme.status_line.normal_style),
            selected_style: Themed::new(theme.status_line.selected_style),
            disabled_style: Themed::new(theme.status_line.disabled_style),
            selected_disabled_style: Themed::new(theme.status_line.selected_disabled_style),
            feedback_error_style: Themed::new(theme.status_line.feedback_error_style),
            normal_hotkey_style: Themed::new(theme.status_line.normal_hotkey_style),
            selected_hotkey_style: Themed::new(theme.status_line.selected_hotkey_style),
            separator_style: Themed::new(theme.status_line.separator_style),
            separator_text: Themed::new(theme.status_line.separator_text),
            pressed_index: None,
        }
    }

    #[must_use]
    pub fn with_def(mut self, def: StatusDef) -> Self {
        self.defs.push(def);
        self
    }

    #[must_use]
    pub fn with_hint_provider(mut self, hint_provider: StatusHintProvider) -> Self {
        self.hint_provider = Some(hint_provider);
        self
    }

    #[must_use]
    pub fn with_action_hints(mut self, actions: ActionRegistry) -> Self {
        self.action_hints = Some(actions);
        self
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.normal_style
            .apply_theme(theme.status_line.normal_style);
        self.selected_style
            .apply_theme(theme.status_line.selected_style);
        self.disabled_style
            .apply_theme(theme.status_line.disabled_style);
        self.selected_disabled_style
            .apply_theme(theme.status_line.selected_disabled_style);
        self.feedback_error_style
            .apply_theme(theme.status_line.feedback_error_style);
        self.normal_hotkey_style
            .apply_theme(theme.status_line.normal_hotkey_style);
        self.selected_hotkey_style
            .apply_theme(theme.status_line.selected_hotkey_style);
        self.separator_style
            .apply_theme(theme.status_line.separator_style);
        self.separator_text
            .apply_theme(theme.status_line.separator_text);
    }

    fn active_items(&self, help_ctx: HelpContext) -> &[StatusItem] {
        self.defs
            .iter()
            .find(|def| def.matches(help_ctx))
            .map(|def| def.items.as_slice())
            .unwrap_or(&[])
    }

    pub(super) fn collect_command_palette_entries(
        &self,
        help_ctx: HelpContext,
        options: CommandPaletteOptions,
        entries: &mut Vec<CommandPaletteEntry>,
        seen_commands: &mut BTreeMap<CommandId, usize>,
    ) {
        for item in self.active_items(help_ctx) {
            if !item.enabled && !options.include_static_disabled {
                continue;
            }
            let hotkey = command_palette_key_label(item.key);
            push_command_palette_entry(
                entries,
                seen_commands,
                CommandPaletteEntry::new(command_palette_label(&item.text), item.command)
                    .with_hotkey_label(hotkey.clone())
                    .with_keywords(["status".to_string(), hotkey]),
            );
        }
    }

    pub(super) fn hint_text(
        &self,
        help_ctx: HelpContext,
        feedback: Option<&Feedback>,
    ) -> Option<Cow<'static, str>> {
        if let Some(feedback) = feedback {
            return Some(Cow::Owned(format!("Error: {}", feedback.message())));
        }

        if let Some(actions) = &self.action_hints {
            return actions.hint_for_context_or_else(help_ctx, |help_ctx| {
                self.hint_provider.and_then(|provider| provider(help_ctx))
            });
        }

        self.hint_provider.and_then(|provider| provider(help_ctx))
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        surface_origin: Point,
        help_ctx: HelpContext,
        feedback: Option<&Feedback>,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        if bounds.size.height == 0 {
            return;
        }

        let items = self.active_items(help_ctx);
        let hint = self.hint_text(help_ctx, feedback);
        let normal_style = self.normal_style.resolve();
        let selected_style = self.selected_style.resolve();
        let disabled_style = self.disabled_style.resolve();
        let selected_disabled_style = self.selected_disabled_style.resolve();
        let feedback_error_style = self.feedback_error_style.resolve();
        let separator_style = self.separator_style.resolve();
        let row_y = bounds.top();

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, row_y),
                Cell::new(" ", normal_style),
                surface_origin,
                bounds,
            );
        }

        let mut x = bounds.left();
        for (index, item) in items.iter().enumerate() {
            let item_enabled = item.is_effectively_enabled(&is_command_enabled);
            let (style, hotkey_style) = match (self.pressed_index == Some(index), item_enabled) {
                (true, true) => (selected_style, self.selected_hotkey_style.resolve()),
                (false, true) => (normal_style, self.normal_hotkey_style.resolve()),
                (true, false) => (selected_disabled_style, selected_disabled_style),
                (false, false) => (disabled_style, disabled_style),
            };
            let text = format!(" {} ", item.display_text());
            let _ = surface.write_cell(
                Point::new(x, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            draw_menu_text(
                surface,
                Point::new(x + 1, row_y),
                &item.text,
                style,
                hotkey_style,
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(x + text.chars().count() as i32 - 1, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            x += text.chars().count() as i32;
        }

        if let Some(hint) = hint {
            if x < bounds.right() {
                if feedback.is_some() {
                    let separator = self.separator_text.resolve();
                    let separator_glyph = separator.chars().next().unwrap_or('│');
                    let _ = surface.write_cell(
                        Point::new(x, row_y),
                        Cell::new(separator_glyph.to_string(), separator_style),
                        surface_origin,
                        bounds,
                    );
                    x += 1;

                    for fill_x in x..bounds.right() {
                        let _ = surface.write_cell(
                            Point::new(fill_x, row_y),
                            Cell::new(" ", feedback_error_style),
                            surface_origin,
                            bounds,
                        );
                    }

                    if x < bounds.right() {
                        x += 1;
                    }
                } else {
                    let separator = self.separator_text.resolve();
                    surface.write_text(
                        Point::new(x, row_y),
                        separator,
                        separator_style,
                        surface_origin,
                        bounds,
                    );
                    x += separator.chars().count() as i32;
                }
            }

            if x < bounds.right() {
                let hint_style = if feedback.is_some() {
                    feedback_error_style
                } else {
                    normal_style
                };
                surface.write_text(
                    Point::new(x, row_y),
                    &hint,
                    hint_style,
                    surface_origin,
                    bounds,
                );
            }
        }
    }

    pub(super) fn handle_key_event(
        &self,
        key: KeyEvent,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> EventResult {
        self.active_items(help_ctx)
            .iter()
            .find(|item| item.is_effectively_enabled(&is_command_enabled) && item.matches_key(key))
            .map(|item| EventResult::command(item.command))
            .unwrap_or_else(EventResult::ignored)
    }

    pub(super) fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> EventResult {
        self.handle_mouse_event_impl(mouse, bounds, help_ctx, is_command_enabled, false)
    }

    pub(super) fn handle_filtered_mouse_event(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> EventResult {
        self.handle_mouse_event_impl(mouse, bounds, help_ctx, is_command_enabled, true)
    }

    fn handle_mouse_event_impl(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
        filter_hit_test: bool,
    ) -> EventResult {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.pressed_index = self.item_index_at(
                    position,
                    bounds,
                    help_ctx,
                    &is_command_enabled,
                    filter_hit_test,
                );
                if self.pressed_index.is_some() {
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { position } | MouseEvent::Drag { position, .. } => {
                if self.pressed_index.is_none() {
                    return EventResult::ignored();
                }

                self.pressed_index = self.item_index_at(
                    position,
                    bounds,
                    help_ctx,
                    &is_command_enabled,
                    filter_hit_test,
                );
                EventResult::handled()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let released = self.item_index_at(
                    position,
                    bounds,
                    help_ctx,
                    &is_command_enabled,
                    filter_hit_test,
                );
                let pressed = self.pressed_index.take();
                if let Some(index) = pressed.filter(|index| Some(*index) == released)
                    && let Some(item) = self.active_items(help_ctx).get(index)
                {
                    if item.is_effectively_enabled(&is_command_enabled) {
                        return EventResult::command(item.command);
                    }
                    return EventResult::handled();
                }
                EventResult::handled()
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => {
                self.pressed_index = None;
                EventResult::ignored()
            }
        }
    }

    pub(super) const fn has_pointer_capture(&self) -> bool {
        self.pressed_index.is_some()
    }

    fn item_index_at(
        &self,
        position: Point,
        bounds: Rect,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
        filter_hit_test: bool,
    ) -> Option<usize> {
        if !bounds.contains(position) {
            return None;
        }

        let mut x = bounds.left();
        for (index, item) in self.active_items(help_ctx).iter().enumerate() {
            let width = format!(" {} ", item.display_text()).chars().count() as i32;
            if position.x >= x
                && position.x < x + width
                && (!filter_hit_test || item.is_effectively_enabled(is_command_enabled))
            {
                return Some(index);
            }
            x += width;
        }

        None
    }
}

fn alt_character_shortcut_matches(expected: KeyEvent, actual: KeyEvent) -> bool {
    if expected.modifiers != actual.modifiers || !expected.modifiers.alt {
        return false;
    }

    let (KeyCode::Char(expected), KeyCode::Char(actual)) = (expected.code, actual.code) else {
        return false;
    };

    expected.eq_ignore_ascii_case(&actual)
}

fn alt_mnemonic_shortcut_matches(text: &str, actual: KeyEvent) -> bool {
    if !actual.modifiers.alt || actual.modifiers.shift || actual.modifiers.control {
        return false;
    }

    let KeyCode::Char(actual) = actual.code else {
        return false;
    };

    text_mnemonic(text).is_some_and(|expected| expected.eq_ignore_ascii_case(&actual))
}

impl Default for StatusLine {
    fn default() -> Self {
        Self::new()
    }
}

use std::{borrow::Cow, collections::BTreeMap};

use crate::core::{CommandId, KeyCode, KeyEvent};

use super::{
    CommandPaletteEntry, HelpContext, MenuBar, MenuItem, NO_HELP_CONTEXT, StatusDef, StatusItem,
};

pub(super) fn command_palette_label(text: &str) -> String {
    text.chars().filter(|ch| *ch != '~').collect()
}

pub(super) fn command_palette_key_label(key: KeyEvent) -> String {
    if key.code == KeyCode::BackTab {
        return "Shift+Tab".to_string();
    }

    let mut parts = Vec::new();
    if key.modifiers.control {
        parts.push("Ctrl".to_string());
    }
    if key.modifiers.alt {
        parts.push("Alt".to_string());
    }
    if key.modifiers.shift {
        parts.push("Shift".to_string());
    }
    parts.push(match key.code {
        KeyCode::Char(ch) => ch.to_ascii_uppercase().to_string(),
        KeyCode::Escape => "Esc".to_string(),
        KeyCode::Enter => "Enter".to_string(),
        KeyCode::Tab => "Tab".to_string(),
        KeyCode::BackTab => "Shift+Tab".to_string(),
        KeyCode::Backspace => "Backspace".to_string(),
        KeyCode::Up => "Up".to_string(),
        KeyCode::Down => "Down".to_string(),
        KeyCode::Left => "Left".to_string(),
        KeyCode::Right => "Right".to_string(),
        KeyCode::Home => "Home".to_string(),
        KeyCode::End => "End".to_string(),
        KeyCode::PageUp => "PgUp".to_string(),
        KeyCode::PageDown => "PgDn".to_string(),
        KeyCode::Insert => "Ins".to_string(),
        KeyCode::Delete => "Del".to_string(),
        KeyCode::Function(number) => format!("F{number}"),
    });
    parts.join("+")
}

/// One submenu level used when deriving menus from command actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuPathItem {
    text: String,
    help_ctx: HelpContext,
}

impl MenuPathItem {
    #[must_use]
    pub fn new(text: impl Into<String>, help_ctx: HelpContext) -> Self {
        Self {
            text: text.into(),
            help_ctx,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandPaletteOptions {
    pub(super) include_menu: bool,
    pub(super) include_status_line: bool,
    pub(super) include_static_disabled: bool,
    show_full_command_path: bool,
    show_hotkeys: bool,
}

impl CommandPaletteOptions {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            include_menu: true,
            include_status_line: true,
            include_static_disabled: false,
            show_full_command_path: false,
            show_hotkeys: false,
        }
    }

    #[must_use]
    pub const fn menu_only() -> Self {
        Self::new().with_status_line(false)
    }

    #[must_use]
    pub const fn status_line_only() -> Self {
        Self::new().with_menu(false)
    }

    #[must_use]
    pub const fn include_menu(self) -> bool {
        self.include_menu
    }

    #[must_use]
    pub const fn include_status_line(self) -> bool {
        self.include_status_line
    }

    #[must_use]
    pub const fn include_static_disabled(self) -> bool {
        self.include_static_disabled
    }

    #[must_use]
    pub const fn show_full_command_path(self) -> bool {
        self.show_full_command_path
    }

    #[must_use]
    pub const fn show_hotkeys(self) -> bool {
        self.show_hotkeys
    }

    #[must_use]
    pub const fn with_menu(mut self, include: bool) -> Self {
        self.include_menu = include;
        self
    }

    #[must_use]
    pub const fn with_status_line(mut self, include: bool) -> Self {
        self.include_status_line = include;
        self
    }

    #[must_use]
    pub const fn with_static_disabled(mut self, include: bool) -> Self {
        self.include_static_disabled = include;
        self
    }

    #[must_use]
    pub const fn with_full_command_path(mut self, show: bool) -> Self {
        self.show_full_command_path = show;
        self
    }

    #[must_use]
    pub const fn with_hotkeys(mut self, show: bool) -> Self {
        self.show_hotkeys = show;
        self
    }
}

impl Default for CommandPaletteOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Controls whether an application shortcut may terminate an active modal flow.
///
/// This policy affects shortcut routing only. Static action enablement and the
/// runtime command context are still honored.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ModalShortcutPolicy {
    /// Keep the shortcut confined by active modal execution.
    #[default]
    Blocked,
    /// End the modal flow and return the shortcut's command to application code.
    Interrupt,
}

/// Shared command metadata for menu/status/command-palette style surfaces.
///
/// The retained UI still owns actual command dispatch. This type is the
/// Rust-facing place to describe the user-visible command once so future
/// builders can derive several command surfaces from the same source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandAction {
    command: CommandId,
    label: String,
    full_label: Option<String>,
    status_label: Option<String>,
    menu_path: Vec<MenuPathItem>,
    hotkey: Option<KeyEvent>,
    hotkey_label: Option<String>,
    status_hint: Option<Cow<'static, str>>,
    help_ctx: HelpContext,
    keywords: Vec<String>,
    enabled: bool,
    modal_shortcut_policy: ModalShortcutPolicy,
}

impl CommandAction {
    #[must_use]
    pub fn new(label: impl Into<String>, command: CommandId) -> Self {
        Self {
            command,
            label: label.into(),
            full_label: None,
            status_label: None,
            menu_path: Vec::new(),
            hotkey: None,
            hotkey_label: None,
            status_hint: None,
            help_ctx: NO_HELP_CONTEXT,
            keywords: Vec::new(),
            enabled: true,
            modal_shortcut_policy: ModalShortcutPolicy::Blocked,
        }
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn full_label(&self) -> Option<&str> {
        self.full_label.as_deref()
    }

    #[must_use]
    pub fn status_label(&self) -> Option<&str> {
        self.status_label.as_deref()
    }

    #[must_use]
    pub fn menu_path(&self) -> &[MenuPathItem] {
        &self.menu_path
    }

    #[must_use]
    pub const fn hotkey(&self) -> Option<KeyEvent> {
        self.hotkey
    }

    #[must_use]
    pub fn hotkey_label(&self) -> Option<&str> {
        self.hotkey_label.as_deref()
    }

    #[must_use]
    pub fn status_hint(&self) -> Option<&Cow<'static, str>> {
        self.status_hint.as_ref()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub fn keywords(&self) -> &[String] {
        &self.keywords
    }

    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Reports how this action's shortcut behaves during modal execution.
    #[must_use]
    pub const fn modal_shortcut_policy(&self) -> ModalShortcutPolicy {
        self.modal_shortcut_policy
    }

    #[must_use]
    pub fn with_full_label(mut self, label: impl Into<String>) -> Self {
        self.full_label = Some(command_palette_label(&label.into()));
        self
    }

    #[must_use]
    pub fn with_full_label_path<I, S>(mut self, path: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut parts: Vec<String> = path
            .into_iter()
            .map(Into::into)
            .map(|part| command_palette_label(&part))
            .filter(|part| !part.is_empty())
            .collect();
        parts.push(command_palette_label(&self.label));
        self.full_label = Some(parts.join(" / "));
        self
    }

    #[must_use]
    pub fn with_menu_path<I, S>(mut self, path: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.menu_path = path
            .into_iter()
            .map(|part| MenuPathItem::new(part, NO_HELP_CONTEXT))
            .collect();
        self.update_full_label_from_menu_path();
        self
    }

    #[must_use]
    pub fn with_menu_path_items<I>(mut self, path: I) -> Self
    where
        I: IntoIterator<Item = MenuPathItem>,
    {
        self.menu_path = path.into_iter().collect();
        self.update_full_label_from_menu_path();
        self
    }

    #[must_use]
    pub fn with_status_label(mut self, label: impl Into<String>) -> Self {
        self.status_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_hotkey(mut self, label: impl Into<String>, key: KeyEvent) -> Self {
        self.hotkey = Some(key);
        self.hotkey_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn with_hotkey_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        if !label.is_empty() {
            self.hotkey_label = Some(label);
        }
        self
    }

    #[must_use]
    pub fn with_status_hint(mut self, hint: impl Into<Cow<'static, str>>) -> Self {
        self.status_hint = Some(hint.into());
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keywords.push(keyword.into());
        self
    }

    #[must_use]
    pub fn with_keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords.extend(keywords.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub const fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    /// Sets how this action's shortcut behaves during modal execution.
    #[must_use]
    pub const fn with_modal_shortcut_policy(mut self, policy: ModalShortcutPolicy) -> Self {
        self.modal_shortcut_policy = policy;
        self
    }

    /// Marks this action's shortcut as an interruption of active modal flows.
    #[must_use]
    pub const fn interrupts_modal(mut self) -> Self {
        self.modal_shortcut_policy = ModalShortcutPolicy::Interrupt;
        self
    }

    #[must_use]
    pub fn command_palette_entry(&self) -> CommandPaletteEntry {
        let mut keywords = self.keywords.clone();
        if let Some(full_label) = &self.full_label {
            keywords.push(full_label.clone());
        }
        if let Some(hotkey_label) = &self.hotkey_label {
            keywords.push(hotkey_label.clone());
        }
        if let Some(status_hint) = &self.status_hint {
            keywords.push(status_hint.to_string());
        }

        let mut entry = CommandPaletteEntry::new(command_palette_label(&self.label), self.command)
            .with_keywords(keywords);
        if let Some(full_label) = &self.full_label {
            entry = entry.with_full_label(full_label.clone());
        }
        if let Some(hotkey_label) = &self.hotkey_label {
            entry = entry.with_hotkey_label(hotkey_label.clone());
        }
        entry
    }

    #[must_use]
    pub fn status_item(&self) -> Option<StatusItem> {
        let key = self.hotkey?;
        let item = StatusItem::new(
            self.status_label.as_deref().unwrap_or(&self.label),
            key,
            self.command,
        );
        Some(if self.enabled { item } else { item.disabled() })
    }

    #[must_use]
    pub fn menu_item(&self) -> MenuItem {
        let mut item = MenuItem::new(&self.label, self.command, self.help_ctx);
        if let (Some(label), Some(key)) = (&self.hotkey_label, self.hotkey) {
            item = item.with_hotkey(label.clone(), key);
        }
        if self.enabled { item } else { item.disabled() }
    }

    fn update_full_label_from_menu_path(&mut self) {
        if self.menu_path.is_empty() {
            return;
        }
        let mut parts = self
            .menu_path
            .iter()
            .map(|part| command_palette_label(&part.text))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        parts.push(command_palette_label(&self.label));
        self.full_label = Some(parts.join(" / "));
    }

    fn merge_missing_metadata(&mut self, other: CommandAction) {
        if self.full_label.is_none() {
            self.full_label = other.full_label;
        }
        if self.status_label.is_none() {
            self.status_label = other.status_label;
        }
        if self.menu_path.is_empty() {
            self.menu_path = other.menu_path;
            if self.full_label.is_none() {
                self.update_full_label_from_menu_path();
            }
        }
        if self.hotkey.is_none() {
            self.hotkey = other.hotkey;
        }
        if self.hotkey_label.is_none() {
            self.hotkey_label = other.hotkey_label;
        }
        if self.status_hint.is_none() {
            self.status_hint = other.status_hint;
        }
        if self.help_ctx == NO_HELP_CONTEXT {
            self.help_ctx = other.help_ctx;
        }
        self.enabled |= other.enabled;
        if other.modal_shortcut_policy == ModalShortcutPolicy::Interrupt {
            self.modal_shortcut_policy = ModalShortcutPolicy::Interrupt;
        }
        for keyword in other.keywords {
            if !self.keywords.contains(&keyword) {
                self.keywords.push(keyword);
            }
        }
    }
}

/// A small registry of application commands and their user-visible metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionRegistry {
    actions: Vec<CommandAction>,
}

impl ActionRegistry {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            actions: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_action(mut self, action: CommandAction) -> Self {
        self.add_action(action);
        self
    }

    pub fn add_action(&mut self, action: CommandAction) {
        if let Some(existing) = self
            .actions
            .iter_mut()
            .find(|existing| existing.command == action.command)
        {
            existing.merge_missing_metadata(action);
            return;
        }
        self.actions.push(action);
    }

    #[must_use]
    pub fn actions(&self) -> &[CommandAction] {
        &self.actions
    }

    #[must_use]
    pub fn action(&self, command: CommandId) -> Option<&CommandAction> {
        self.actions.iter().find(|action| action.command == command)
    }

    pub(crate) fn command_for_hotkey(
        &self,
        key: KeyEvent,
        modal_interrupt_only: bool,
    ) -> Option<CommandId> {
        self.actions.iter().find_map(|action| {
            (action.enabled
                && action.hotkey == Some(key)
                && (!modal_interrupt_only
                    || action.modal_shortcut_policy == ModalShortcutPolicy::Interrupt))
                .then_some(action.command)
        })
    }

    pub(crate) fn is_enabled_modal_interrupt_command(&self, command: CommandId) -> bool {
        self.action(command).is_some_and(|action| {
            action.enabled && action.modal_shortcut_policy == ModalShortcutPolicy::Interrupt
        })
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    #[must_use]
    pub fn command_palette_entries(&self) -> Vec<CommandPaletteEntry> {
        self.command_palette_entries_with_options(CommandPaletteOptions::default())
    }

    #[must_use]
    pub fn command_palette_entries_with_options(
        &self,
        options: CommandPaletteOptions,
    ) -> Vec<CommandPaletteEntry> {
        let mut entries = Vec::new();
        let mut seen_commands = BTreeMap::new();
        self.collect_command_palette_entries(options, &mut entries, &mut seen_commands);
        entries
    }

    #[must_use]
    pub fn status_items<I>(&self, commands: I) -> Vec<StatusItem>
    where
        I: IntoIterator<Item = CommandId>,
    {
        commands
            .into_iter()
            .filter_map(|command| self.action(command).and_then(CommandAction::status_item))
            .collect()
    }

    #[must_use]
    pub fn status_def<MN, MX, I>(&self, min: MN, max: MX, commands: I) -> StatusDef
    where
        MN: TryInto<HelpContext>,
        MX: TryInto<HelpContext>,
        MN::Error: core::fmt::Debug,
        MX::Error: core::fmt::Debug,
        I: IntoIterator<Item = CommandId>,
    {
        StatusDef::new(min, max, self.status_items(commands))
    }

    #[must_use]
    pub fn menu_items<I>(&self, commands: I) -> Vec<MenuItem>
    where
        I: IntoIterator<Item = CommandId>,
    {
        let mut items = Vec::new();
        for command in commands {
            let Some(action) = self.action(command) else {
                continue;
            };
            insert_action_menu_item(&mut items, action.menu_path(), action.menu_item());
        }
        items
    }

    #[must_use]
    pub fn menu_leaf_items<I>(&self, commands: I) -> Vec<MenuItem>
    where
        I: IntoIterator<Item = CommandId>,
    {
        commands
            .into_iter()
            .filter_map(|command| self.action(command).map(CommandAction::menu_item))
            .collect()
    }

    #[must_use]
    pub fn menu_bar<I>(&self, commands: I) -> MenuBar
    where
        I: IntoIterator<Item = CommandId>,
    {
        MenuBar::new(self.menu_items(commands))
    }

    #[must_use]
    pub fn hint_for_context(&self, help_ctx: HelpContext) -> Option<Cow<'static, str>> {
        self.actions
            .iter()
            .find(|action| action.help_ctx == help_ctx)
            .and_then(|action| action.status_hint.clone())
    }

    #[must_use]
    pub fn hint_for_context_or_else(
        &self,
        help_ctx: HelpContext,
        fallback: impl FnOnce(HelpContext) -> Option<Cow<'static, str>>,
    ) -> Option<Cow<'static, str>> {
        self.hint_for_context(help_ctx)
            .or_else(|| fallback(help_ctx))
    }

    pub(super) fn collect_command_palette_entries(
        &self,
        options: CommandPaletteOptions,
        entries: &mut Vec<CommandPaletteEntry>,
        seen_commands: &mut BTreeMap<CommandId, usize>,
    ) {
        for action in &self.actions {
            if !action.enabled && !options.include_static_disabled {
                continue;
            }
            push_command_palette_entry(entries, seen_commands, action.command_palette_entry());
        }
    }
}

fn insert_action_menu_item(items: &mut Vec<MenuItem>, path: &[MenuPathItem], item: MenuItem) {
    let Some((first, rest)) = path.split_first() else {
        items.push(item);
        return;
    };

    let index = items
        .iter()
        .position(|item| item.text() == first.text() && item.submenu_items().is_some())
        .unwrap_or_else(|| {
            items.push(MenuItem::submenu(
                first.text().to_string(),
                first.help_ctx(),
                Vec::new(),
            ));
            items.len() - 1
        });
    if let Some(children) = items[index].submenu_items_mut() {
        insert_action_menu_item(children, rest, item);
    }
}

pub(super) fn push_command_palette_entry(
    entries: &mut Vec<CommandPaletteEntry>,
    seen_commands: &mut BTreeMap<CommandId, usize>,
    entry: CommandPaletteEntry,
) {
    if let Some(index) = seen_commands.get(&entry.command()).copied() {
        if let Some(existing) = entries.get_mut(index) {
            existing.merge_missing_metadata(entry);
        }
        return;
    }

    seen_commands.insert(entry.command(), entries.len());
    entries.push(entry);
}

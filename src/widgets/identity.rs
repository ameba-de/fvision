/// A stable widget identity inside the retained tree.
///
/// Free Vision relies heavily on stable object identity. We keep that concept
/// early even though richer ownership and lookup mechanics will come later.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(pub u64);

impl WidgetId {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn child(self, offset: u64) -> Self {
        Self(self.0.wrapping_add(offset))
    }
}

/// A button's dialog-oriented meaning.
///
/// Free Vision dialogs distinguish between ordinary controls and buttons that
/// participate in default or cancel handling. Keeping that meaning explicit
/// lets dialogs own those semantics instead of relying on ad-hoc command IDs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ButtonRole {
    #[default]
    Normal,
    Default,
    Cancel,
}

/// A help-context identifier used to select context-sensitive UI affordances.
///
/// Free Vision uses help-context ranges to switch status-line content and
/// hints. Keeping that concept early gives us a stable hook for local command
/// sets without coupling them to concrete widget ids.
pub type HelpContext = u32;

/// An FV-style history list identifier.
pub type HistoryId = u32;

/// The absence of a more specific help context.
pub const HC_NO_CONTEXT: HelpContext = 0;

//! Declarative UI-facing types.

use crate::widgets::{Button, Label, Window};

/// A first minimal declarative node enum.
///
/// This is intentionally small; it gives us a place to evolve a builder-style
/// declarative layer without committing to a larger DSL yet.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum Node {
    Label(Label),
    Button(Button),
    Window(Window),
}

impl From<Label> for Node {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<Button> for Node {
    fn from(value: Button) -> Self {
        Self::Button(value)
    }
}

impl From<Window> for Node {
    fn from(value: Window) -> Self {
        Self::Window(value)
    }
}

//! Input and command event types.

use crate::core::{Point, Size};

/// A stable application command identifier.
///
/// Free Vision is strongly command-oriented, so commands stay first-class in
/// the Rust design instead of being hidden behind widget-local callbacks only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId(pub u16);

impl CommandId {
    #[must_use]
    pub const fn new(value: u16) -> Self {
        Self(value)
    }
}

/// A normalized key identity after terminal decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Enter,
    Escape,
    Backspace,
    Tab,
    BackTab,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    Function(u8),
}

/// Modifier state paired with a key event.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

/// A keyboard event as seen by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub modifiers: Modifiers,
}

/// A normalized mouse button identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other(u8),
}

/// Mouse input after backend-specific escape sequences have been normalized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseEvent {
    Down {
        button: MouseButton,
        position: Point,
    },
    Up {
        button: MouseButton,
        position: Point,
    },
    Move {
        position: Point,
    },
    ScrollUp {
        position: Point,
    },
    ScrollDown {
        position: Point,
    },
}

/// The runtime event model used by `fvision`.
///
/// The goal is to preserve the important Free Vision event categories while
/// expressing them as idiomatic Rust enums rather than packed records.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Command(CommandId),
    Resize(Size),
    FocusGained,
    FocusLost,
    CloseRequested,
}

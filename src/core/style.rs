//! Styling primitives for text cells.

/// A display color used when resolving terminal output styles.
///
/// Supporting both indexed and RGB colors keeps the core model flexible while
/// we figure out exactly how much terminal capability we want to expose later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

impl Default for Color {
    fn default() -> Self {
        Self::Default
    }
}

/// The visual style of a rendered cell.
///
/// This is the Rust replacement for the original Free Vision palette-offset
/// model. It is more explicit and easier to reason about in application code.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub bold: bool,
    pub underline: bool,
    pub reverse: bool,
}

impl Style {
    #[must_use]
    pub const fn new(foreground: Color, background: Color) -> Self {
        Self {
            foreground,
            background,
            bold: false,
            underline: false,
            reverse: false,
        }
    }

    #[must_use]
    pub const fn with_bold(mut self, value: bool) -> Self {
        self.bold = value;
        self
    }

    #[must_use]
    pub const fn with_underline(mut self, value: bool) -> Self {
        self.underline = value;
        self
    }

    #[must_use]
    pub const fn with_reverse(mut self, value: bool) -> Self {
        self.reverse = value;
        self
    }
}

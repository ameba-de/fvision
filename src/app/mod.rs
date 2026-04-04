//! Top-level application runtime types.

use crate::core::{Event, Rect};

/// The root application object.
///
/// This will eventually own the desktop shell, event loop, and top-level UI
/// state. For now it gives the crate an explicit place for lifecycle code to
/// grow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    title: String,
    bounds: Rect,
}

impl Application {
    #[must_use]
    pub fn new(title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            title: title.into(),
            bounds,
        }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn handle_event(&mut self, _event: &Event) {
        // This is the future hand-off point from backend polling into the
        // retained UI runtime.
    }
}

impl Default for Application {
    fn default() -> Self {
        Self::new("fvision", Rect::new(0, 0, 80, 25))
    }
}

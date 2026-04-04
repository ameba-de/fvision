//! Internal terminal backend abstraction.
//!
//! This module is intentionally kept internal for now so we can refine the
//! runtime/backend seam before committing to it as public API.

#![allow(dead_code)]

use crate::core::{Event, Surface};

/// The internal contract between the runtime and terminal I/O code.
///
/// Keeping this internal for now lets us refine the backend boundary before we
/// promise it as public extension API.
pub(crate) trait Backend {
    fn poll_event(&mut self) -> std::io::Result<Option<Event>>;
    fn render(&mut self, surface: &Surface) -> std::io::Result<()>;
}

/// Placeholder backend for the first ANSI/VT implementation.
///
/// The real backend will eventually own raw mode, input decoding, resize
/// handling, cursor state, and surface flushing.
#[derive(Debug, Default)]
pub(crate) struct AnsiBackend;

impl Backend for AnsiBackend {
    fn poll_event(&mut self) -> std::io::Result<Option<Event>> {
        Ok(None)
    }

    fn render(&mut self, _surface: &Surface) -> std::io::Result<()> {
        Ok(())
    }
}

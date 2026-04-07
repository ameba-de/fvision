//! Top-level application runtime types.

use std::io;

use crate::{
    backend::{AnsiBackend, Backend, TerminalEvent},
    core::{CommandId, Event, KeyCode, KeyEvent, Modifiers, Rect, Size},
    widgets::{EventDispatch, MenuBar, Root, StatusLine},
};

/// The root application object.
///
/// This will eventually own the desktop shell, event loop, and top-level UI
/// state. For now it gives the crate an explicit place for lifecycle code to
/// grow.
#[derive(Debug, Clone)]
pub struct Application {
    title: String,
    bounds: Rect,
    root: Root,
}

impl Application {
    #[must_use]
    pub fn new(title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            title: title.into(),
            bounds,
            root: Root::new(bounds),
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

    #[must_use]
    pub const fn root(&self) -> &Root {
        &self.root
    }

    pub fn root_mut(&mut self) -> &mut Root {
        &mut self.root
    }

    pub fn set_status_line(&mut self, status_line: StatusLine) {
        self.root.set_status_line(status_line);
    }

    pub fn set_menu_bar(&mut self, menu_bar: MenuBar) {
        self.root.set_menu_bar(menu_bar);
    }

    /// Routes an event into the retained tree and returns a command when a
    /// focused widget activates one.
    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        self.root.handle_event(event)
    }

    fn set_terminal_size(&mut self, size: Size) {
        let bounds = Rect::new(
            self.bounds.left(),
            self.bounds.top(),
            size.width,
            size.height,
        );
        self.bounds = bounds;
        self.root.set_bounds(bounds);
    }

    /// Renders the current application state once using the internal ANSI
    /// backend.
    ///
    /// This is the first real terminal output path for the crate. It is meant
    /// to prove the runtime/backend seam, not to define the final
    /// cross-platform renderer strategy.
    pub fn render_once(&self) -> io::Result<()> {
        let mut backend = AnsiBackend::new();
        let surface = self.root.render();
        backend.render(&surface)
    }

    /// Runs a small synchronous event/render loop using the internal ANSI
    /// backend.
    ///
    /// This is the first interactive milestone: enough to try the retained
    /// tree by hand without committing us to a final runtime or backend model.
    pub fn run(&mut self) -> io::Result<()> {
        self.run_with_loop(|_| false).map(|_| ())
    }

    /// Runs until the user exits explicitly or a widget emits a command.
    ///
    /// This is the first small step toward Turbo Vision style modal execution:
    /// dialogs often want to stop the loop and hand the activating command
    /// back to the caller.
    pub fn run_until_command(&mut self) -> io::Result<Option<CommandId>> {
        self.run_with_loop(|_| true)
    }

    fn run_with_loop(
        &mut self,
        stop_on_command: impl Fn(CommandId) -> bool,
    ) -> io::Result<Option<CommandId>> {
        let mut backend = AnsiBackend::new();

        backend.with_raw_mode(|backend| {
            self.set_terminal_size(backend.terminal_size()?);

            loop {
                let surface = self.root.render();
                backend.render(&surface)?;

                let terminal_event = backend.read_terminal_event()?;
                match terminal_event {
                    TerminalEvent::Resize(size) => {
                        self.set_terminal_size(size);
                        continue;
                    }
                    other => {
                        let Some(event) = other.into_runtime_event() else {
                            continue;
                        };

                        match self.root.dispatch_event(&event) {
                            EventDispatch::Consumed(Some(command)) => {
                                if stop_on_command(command) {
                                    return Ok(Some(command));
                                }
                            }
                            EventDispatch::Consumed(None) => continue,
                            EventDispatch::Continue => {
                                // Let modal widgets, especially dialogs, see Escape before
                                // the application treats it as a global exit key.
                                if should_exit(&event) {
                                    return Ok(None);
                                }
                            }
                        }
                    }
                }
            }
        })
    }
}

impl Default for Application {
    fn default() -> Self {
        Self::new("fvision", Rect::new(0, 0, 80, 25))
    }
}

fn should_exit(event: &Event) -> bool {
    matches!(
        event,
        Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers,
        }) if *modifiers == Modifiers::default()
    ) || matches!(
        event,
        Event::Key(KeyEvent {
            code: KeyCode::Char('q' | 'Q'),
            modifiers,
        }) if *modifiers == Modifiers::default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_exits_loop() {
        assert!(should_exit(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        })));
    }

    #[test]
    fn q_exits_loop() {
        assert!(should_exit(&Event::Key(KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: Modifiers::default(),
        })));
    }

    #[test]
    fn tab_does_not_exit_loop() {
        assert!(!should_exit(&Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        })));
    }

    #[test]
    fn resize_updates_application_and_root_bounds() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));

        app.set_terminal_size(Size::new(100, 30));

        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert_eq!(app.root().bounds(), Rect::new(0, 0, 100, 30));
    }
}

//! Top-level application runtime types.

use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{
    core::{CommandId, Event, KeyCode, KeyEvent, Modifiers, Rect, Size, Theme},
    driver::{AnsiInputDriver, AnsiOutputDriver, InputDriver, OutputDriver},
    widgets::{EventDispatch, InputBox, MenuBar, MessageBox, Root, StatusLine, WidgetNode},
};

/// The root application object.
///
/// This owns the retained widget tree plus the small top-level lifecycle code
/// that ties rendering and event routing together.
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

    pub fn set_theme(&mut self, theme: Theme) {
        self.root.set_theme(theme);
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

    fn set_display_size(&mut self, size: Size) {
        let bounds = Rect::new(
            self.bounds.left(),
            self.bounds.top(),
            size.width,
            size.height,
        );
        self.bounds = bounds;
        self.root.set_bounds(bounds);
    }

    /// Renders the current application state once with a caller-supplied
    /// output driver.
    ///
    /// The retained widget tree only ever produces a `Surface`, so alternate
    /// hosts can reuse the same UI without pretending to be an ANSI terminal.
    pub fn render_with_output<O: OutputDriver + ?Sized>(&self, output: &mut O) -> io::Result<()> {
        let surface = self.root.render();
        output.render(&surface, self.root.text_cursor_position())
    }

    /// Renders the current application state once using the built-in ANSI
    /// output driver.
    pub fn render_once(&self) -> io::Result<()> {
        let mut output = AnsiOutputDriver::new();
        with_output_driver(&mut output, |output| self.render_with_output(output))
    }

    /// Runs the application with caller-supplied input and output drivers.
    ///
    /// This is the public driver seam for alternative hosts such as emulated
    /// FV windows or embedded character displays with custom input hardware.
    pub fn run_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<()> {
        self.run_with_loop(input, output, |_| false).map(|_| ())
    }

    /// Runs until the user exits explicitly or a widget emits a command while
    /// using caller-supplied drivers.
    pub fn run_until_command_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        self.run_with_loop(input, output, |_| true)
    }

    /// Runs the application with the built-in ANSI terminal drivers.
    pub fn run(&mut self) -> io::Result<()> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.run_with_drivers(&mut input, &mut output)
    }

    /// Runs until the user exits explicitly or a widget emits a command using
    /// the built-in ANSI terminal drivers.
    pub fn run_until_command(&mut self) -> io::Result<Option<CommandId>> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.run_until_command_with_drivers(&mut input, &mut output)
    }

    /// Executes one dialog-like child modally and returns the terminating
    /// command.
    ///
    /// This is the main Pascal-style nested dialog helper for callers that
    /// want a ready-made modal flow instead of managing retained-tree state
    /// manually.
    pub fn execute_modal_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        child: impl Into<WidgetNode>,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        let child = child.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }

        let result = self.run_with_loop(input, output, |_| true);
        let _ = self.root.end_modal(child_id);
        result
    }

    /// Executes one dialog-like child modally using the built-in ANSI
    /// drivers.
    pub fn execute_modal(&mut self, child: impl Into<WidgetNode>) -> io::Result<Option<CommandId>> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.execute_modal_with_drivers(child, &mut input, &mut output)
    }

    /// Displays a standard FV-style message box and returns its command.
    pub fn message_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        message_box: MessageBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<Option<CommandId>> {
        self.execute_modal_with_drivers(message_box, input, output)
    }

    /// Displays a standard FV-style message box with the built-in ANSI
    /// drivers.
    pub fn message_box(&mut self, message_box: MessageBox) -> io::Result<Option<CommandId>> {
        self.execute_modal(message_box)
    }

    /// Displays a standard FV-style input box and returns both the dialog
    /// command and the resulting text.
    pub fn input_box_with_drivers<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input_box: InputBox,
        input: &mut I,
        output: &mut O,
    ) -> io::Result<(Option<CommandId>, String)> {
        let input_id = input_box.input_id();
        let child: WidgetNode = input_box.into();
        let child_id = child.id();
        if !self.root.begin_modal(child) {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "a modal dialog is already active",
            ));
        }
        let result = self.run_with_loop(input, output, |_| true);
        let value = self
            .root
            .input_line_text_value(input_id)
            .unwrap_or_default();
        let _ = self.root.end_modal(child_id);
        let result = result?;
        Ok((result, value))
    }

    /// Displays a standard FV-style input box with the built-in ANSI drivers.
    pub fn input_box(&mut self, input_box: InputBox) -> io::Result<(Option<CommandId>, String)> {
        let mut input = AnsiInputDriver::new();
        let mut output = AnsiOutputDriver::new();
        self.input_box_with_drivers(input_box, &mut input, &mut output)
    }

    fn run_with_loop<I: InputDriver + ?Sized, O: OutputDriver + ?Sized>(
        &mut self,
        input: &mut I,
        output: &mut O,
        stop_on_command: impl Fn(CommandId) -> bool,
    ) -> io::Result<Option<CommandId>> {
        with_output_driver(output, |output| {
            let result = with_input_driver(input, |input| {
                self.set_display_size(output.size()?);

                loop {
                    self.render_with_output(output)?;

                    let event = if let Some(timeout) = periodic_redraw_timeout(&self.root) {
                        match input.read_event_timeout(timeout)? {
                            Some(event) => event,
                            None => continue,
                        }
                    } else {
                        input.read_event()?
                    };
                    if let Event::Resize(size) = event {
                        self.set_display_size(size);
                        continue;
                    }

                    match self.root.dispatch_event(&event) {
                        EventDispatch::Consumed(Some(command)) => {
                            if stop_on_command(command) {
                                return Ok(Some(command));
                            }
                        }
                        EventDispatch::Consumed(None) => continue,
                        EventDispatch::Continue => {
                            if should_exit(&event) {
                                return Ok(None);
                            }
                        }
                    }
                }
            });
            finish_with_cleanup(result, output.finish_session())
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
            code: KeyCode::Char('q' | 'Q'),
            modifiers,
        }) if *modifiers == Modifiers::default()
    )
}

fn periodic_redraw_timeout(root: &Root) -> Option<Duration> {
    if !root.has_live_clock() {
        return None;
    }

    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let nanos = elapsed.subsec_nanos();
    Some(if nanos == 0 {
        Duration::from_secs(1)
    } else {
        Duration::from_nanos(1_000_000_000_u64 - u64::from(nanos))
    })
}

fn with_input_driver<I: InputDriver + ?Sized, T>(
    input: &mut I,
    operation: impl FnOnce(&mut I) -> io::Result<T>,
) -> io::Result<T> {
    input.enter()?;
    let result = operation(input);
    finish_with_cleanup(result, input.exit())
}

fn with_output_driver<O: OutputDriver + ?Sized, T>(
    output: &mut O,
    operation: impl FnOnce(&mut O) -> io::Result<T>,
) -> io::Result<T> {
    output.enter()?;
    let result = operation(output);
    finish_with_cleanup(result, output.exit())
}

fn finish_with_cleanup<T>(result: io::Result<T>, cleanup: io::Result<()>) -> io::Result<T> {
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error),
        (Err(error), Ok(())) | (Err(error), Err(_)) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ClockView, MF_OK_BUTTON, MemoryInputDriver, MemoryOutputDriver, MenuBar, MessageBox,
        WidgetId,
    };

    #[test]
    fn escape_does_not_exit_loop() {
        assert!(!should_exit(&Event::Key(KeyEvent {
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

        app.set_display_size(Size::new(100, 30));

        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert_eq!(app.root().bounds(), Rect::new(0, 0, 100, 30));
    }

    #[test]
    fn render_with_output_uses_supplied_driver() {
        let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        app.render_with_output(&mut output)
            .expect("rendering through test driver succeeds");

        assert_eq!(output.render_count(), 1);
    }

    #[test]
    fn run_with_drivers_enters_and_exits_both_drivers() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Resize(Size::new(100, 30)),
            Event::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            }),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(90, 28));

        app.run_with_drivers(&mut input, &mut output)
            .expect("driver-backed run succeeds");

        assert_eq!(input.enter_count(), 1);
        assert_eq!(input.exit_count(), 1);
        assert_eq!(output.enter_count(), 1);
        assert_eq!(output.finish_count(), 1);
        assert_eq!(output.exit_count(), 1);
        assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
        assert!(output.render_count() >= 1);
    }

    #[test]
    fn clock_views_enable_periodic_redraws() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        assert_eq!(periodic_redraw_timeout(app.root()), None);

        app.root_mut()
            .push_child(ClockView::new(WidgetId::new(1), Rect::new(0, 0, 8, 1)).into());

        assert!(periodic_redraw_timeout(app.root()).is_some());
    }

    #[test]
    fn menu_bar_clock_enables_periodic_redraws() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        app.set_menu_bar(MenuBar::new(vec![]).with_show_clock(true));

        assert!(periodic_redraw_timeout(app.root()).is_some());
    }

    #[test]
    fn execute_modal_with_drivers_restores_non_modal_tree_after_completion() {
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            },
        )]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .execute_modal_with_drivers(
                MessageBox::new(
                    WidgetId::new(1),
                    WidgetId::new(2),
                    WidgetId::new(10),
                    "Hi",
                    MF_OK_BUTTON,
                ),
                &mut input,
                &mut output,
            )
            .expect("modal message box executes");

        assert_eq!(result, Some(crate::CM_OK));
        assert_eq!(app.root().modal_child(), None);
    }
}

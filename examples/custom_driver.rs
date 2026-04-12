use std::collections::VecDeque;
use std::io;

use fvision::{
    Application, Button, CommandId, Dialog, Event, InputDriver, KeyCode, KeyEvent, Modifiers,
    OutputDriver, Point, Rect, Size, StaticText, Surface, WidgetId,
};

#[derive(Debug)]
struct ScriptedInputDriver {
    events: VecDeque<Event>,
}

impl ScriptedInputDriver {
    fn new(events: impl Into<VecDeque<Event>>) -> Self {
        Self {
            events: events.into(),
        }
    }
}

impl InputDriver for ScriptedInputDriver {
    fn read_event(&mut self) -> io::Result<Event> {
        self.events
            .pop_front()
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "scripted input is empty"))
    }
}

#[derive(Debug)]
struct SnapshotOutputDriver {
    size: Size,
    frame_count: usize,
    cursor_position: Option<Point>,
    last_surface: Option<Surface>,
}

impl SnapshotOutputDriver {
    fn new(size: Size) -> Self {
        Self {
            size,
            frame_count: 0,
            cursor_position: None,
            last_surface: None,
        }
    }

    fn surface_as_text(&self) -> String {
        let Some(surface) = &self.last_surface else {
            return String::new();
        };

        let mut rendered = String::new();
        for (row_index, row) in surface.rows().enumerate() {
            if row_index > 0 {
                rendered.push('\n');
            }

            let line: String = row.iter().map(|cell| cell.symbol.as_str()).collect();
            rendered.push_str(line.trim_end());
        }

        rendered
    }
}

impl OutputDriver for SnapshotOutputDriver {
    fn size(&mut self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        self.frame_count += 1;
        self.cursor_position = cursor_position;
        self.last_surface = Some(surface.clone());
        Ok(())
    }
}

fn main() -> io::Result<()> {
    const CM_DONE: CommandId = CommandId::new(100);

    let mut app = Application::new("custom driver demo", Rect::new(0, 0, 40, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Custom Host", Rect::new(4, 1, 30, 7))
        .with_child(
            StaticText::new(
                WidgetId::new(2),
                Rect::new(3, 2, 22, 1),
                "Driven without ANSI I/O.",
            )
            .into(),
        )
        .with_child(
            Button::new(WidgetId::new(3), Rect::new(10, 4, 8, 2), "OK", CM_DONE)
                .default()
                .into(),
        );
    app.root_mut().push_child(dialog.into());

    let mut input = ScriptedInputDriver::new(VecDeque::from(vec![
        Event::Resize(Size::new(40, 10)),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = SnapshotOutputDriver::new(Size::new(40, 10));

    let command = app.run_until_command_with_drivers(&mut input, &mut output)?;
    println!("Command: {command:?}");
    println!("Frames: {}", output.frame_count);
    println!("Cursor: {:?}", output.cursor_position);
    println!();
    println!("{}", output.surface_as_text());

    Ok(())
}

use std::collections::VecDeque;
use std::io;

use fvision::prelude::*;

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
    const DONE_COMMAND: CommandId = CommandId::new(100);

    let mut app = Application::new("custom driver demo", Rect::new(0, 0, 40, 10));
    let mut content = BorderBox::column(WidgetId::new(10))
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_spacing(1);
    content.push_child(StaticText::new(
        WidgetId::new(2),
        "Driven without ANSI I/O.",
    ));
    let mut buttons = BorderBox::row(WidgetId::new(11));
    buttons.push_weighted_spacer(WidgetId::new(12), 0, 1);
    buttons.push_child(Button::new(WidgetId::new(3), "OK", DONE_COMMAND).default());
    buttons.push_weighted_spacer(WidgetId::new(13), 0, 1);
    content.push_child(buttons);
    let dialog = Dialog::responsive(WidgetId::new(1), "Custom Host")
        .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(30)).with_minimum(26))
        .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(7))
        .with_viewport_margin(LayoutInsets::all(1))
        .with_child(content);
    app.root_mut().push_child(dialog);

    let input = ScriptedInputDriver::new(VecDeque::from(vec![
        Event::Resize(Size::new(40, 10)),
        Event::Key(KeyEvent::plain(KeyCode::Enter)),
    ]));
    let output = SnapshotOutputDriver::new(Size::new(40, 10));
    let mut driver = DriverPair::new(input, output);

    let command = app.run_until_command_with_driver(&mut driver)?;
    println!("Command: {command:?}");
    println!("Frames: {}", driver.output().frame_count);
    println!("Cursor: {:?}", driver.output().cursor_position);
    println!();
    println!("{}", driver.output().surface_as_text());

    Ok(())
}

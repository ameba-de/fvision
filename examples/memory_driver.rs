use fvision::prelude::*;

fn surface_to_text(surface: &fvision::Surface) -> String {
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

fn main() -> std::io::Result<()> {
    const DONE_COMMAND: CommandId = CommandId::new(100);

    let mut app = Application::new("memory driver demo", Rect::new(0, 0, 48, 12));
    app.set_theme(Theme::default());

    let mut content = BorderBox::column(WidgetId::new(10))
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_spacing(1);
    content.push_child(StaticText::new(
        WidgetId::new(2),
        "Scripted through fake drivers.",
    ));
    let mut field_row = BorderBox::row(WidgetId::new(11)).with_spacing(1);
    field_row.push_child(InputLine::new(WidgetId::new(3), 20).with_text("memory"));
    field_row.push_child(Button::new(WidgetId::new(4), "OK", DONE_COMMAND).default());
    content.push_child(field_row);
    let dialog = Dialog::responsive(WidgetId::new(1), "Memory Driver")
        .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(36)).with_minimum(30))
        .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(8))
        .with_viewport_margin(LayoutInsets::all(1))
        .with_child(content);

    app.root_mut().push_child(dialog);

    let input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(48, 12)),
        Event::Key(KeyEvent::plain(KeyCode::End)),
        Event::Key(KeyEvent::char(' ')),
        Event::Key(KeyEvent::char('o')),
        Event::Key(KeyEvent::char('k')),
        Event::Key(KeyEvent::plain(KeyCode::Tab)),
        Event::Key(KeyEvent::plain(KeyCode::Enter)),
    ]));
    let output = MemoryOutputDriver::new(Size::new(48, 12));
    let mut driver = MemoryDriver::new(input, output);

    let command = app.run_until_command_with_driver(&mut driver)?;

    let surface = driver
        .output()
        .surface()
        .expect("memory output driver should have captured at least one frame");
    println!("Captured {} frame(s)", driver.output().render_count());
    println!("Cursor: {:?}", driver.output().cursor_position());
    println!("Command: {:?}", command);
    println!();
    println!("{}", surface_to_text(surface));

    Ok(())
}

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
    const CM_DONE: CommandId = CommandId::new(100);

    let mut app = Application::new("memory driver demo", Rect::new(0, 0, 48, 12));
    app.set_theme(Theme::default());

    let dialog = Dialog::new(WidgetId::new(1), "Memory Driver", Rect::new(6, 2, 36, 8))
        .with_child(
            StaticText::new(
                WidgetId::new(2),
                Rect::new(3, 2, 28, 1),
                "Scripted through fake drivers.",
            )
            .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(3), Rect::new(3, 4, 20, 1), 20)
                .with_text("memory")
                .into(),
        )
        .with_child(
            Button::new(WidgetId::new(4), Rect::new(24, 4, 8, 2), "OK", CM_DONE)
                .default()
                .into(),
        );

    app.root_mut().push_child(dialog.into());

    let input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(48, 12)),
        Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Char('k'),
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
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

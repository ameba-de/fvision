use fvision::{Application, Button, CommandId, Label, Rect, WidgetId, Window};

fn main() -> std::io::Result<()> {
    let mut app = Application::new("fvision demo", Rect::new(0, 0, 60, 12));

    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(2, 1, 34, 8))
        .with_child(
            Label::new(
                WidgetId::new(2),
                Rect::new(1, 1, 26, 1),
                "Tab moves focus, Enter presses",
            )
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 8, 1),
                "OK",
                CommandId::new(1),
            )
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(2),
            )
            .into(),
        );

    app.root_mut().push_child(window.into());
    let _ = app.run_until_command()?;
    Ok(())
}

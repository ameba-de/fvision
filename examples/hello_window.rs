use fvision::{
    Application, Button, CommandId, Dialog, InputLine, Label, Rect, ValidationResult, WidgetId,
};

fn require_non_empty(value: &str) -> ValidationResult {
    if value.trim().is_empty() {
        ValidationResult::Invalid("Please enter a value before pressing OK.".into())
    } else {
        ValidationResult::Valid
    }
}

fn main() -> std::io::Result<()> {
    let mut app = Application::new("fvision demo", Rect::new(0, 0, 60, 12));

    let window = Dialog::new(WidgetId::new(1), "Demo", Rect::new(2, 1, 34, 8))
        .with_child(
            Label::new(
                WidgetId::new(2),
                Rect::new(1, 1, 28, 1),
                "Type here. Empty blocks OK.",
            )
            .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(3), Rect::new(1, 2, 20, 1), 20)
                .with_text("fvision")
                .with_validator(require_non_empty)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 4, 8, 1),
                "OK",
                CommandId::new(1),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(5),
                Rect::new(10, 4, 10, 1),
                "Cancel",
                CommandId::new(2),
            )
            .cancel()
            .into(),
        );

    app.root_mut().push_child(window.into());
    let _ = app.run_until_command()?;
    Ok(())
}

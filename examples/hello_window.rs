use fvision::{
    Application, Button, CommandId, Dialog, HelpContext, InputLine, KeyCode, KeyEvent, Label,
    Modifiers, Rect, StatusDef, StatusItem, StatusLine, ValidationResult, WidgetId,
};

fn require_non_empty(value: &str) -> ValidationResult {
    if value.trim().is_empty() {
        ValidationResult::Invalid("Please enter a value before pressing OK.".into())
    } else {
        ValidationResult::Valid
    }
}

fn hint_for_context(help_ctx: HelpContext) -> Option<std::borrow::Cow<'static, str>> {
    match help_ctx {
        100 => Some("Enter text, or drag to select.".into()),
        110 => Some("Accept the dialog when the field is valid.".into()),
        120 => Some("Cancel the dialog without validation.".into()),
        _ => Some("Click a status item or use its shortcut key.".into()),
    }
}

fn main() -> std::io::Result<()> {
    let mut app = Application::new("fvision demo", Rect::new(0, 0, 60, 12));
    app.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(
                0,
                u16::MAX,
                vec![
                    StatusItem::new(
                        "Esc Cancel",
                        KeyEvent {
                            code: KeyCode::Escape,
                            modifiers: Modifiers::default(),
                        },
                        CommandId::new(2),
                    ),
                    StatusItem::new(
                        "q Quit",
                        KeyEvent {
                            code: KeyCode::Char('q'),
                            modifiers: Modifiers::default(),
                        },
                        CommandId::new(2),
                    ),
                ],
            ))
            .with_hint_provider(hint_for_context),
    );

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
                .with_help_ctx(100)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 4, 8, 1),
                "OK",
                CommandId::new(1),
            )
            .with_help_ctx(110)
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
            .with_help_ctx(120)
            .cancel()
            .into(),
        );

    app.root_mut().push_child(window.into());
    let _ = app.run_until_command()?;
    Ok(())
}

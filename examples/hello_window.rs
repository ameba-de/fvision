use fvision::{
    Application, CommandId, EditWindow, HelpContext, KeyCode, KeyEvent, MenuBar, MenuItem,
    Modifiers, Rect, StatusDef, StatusItem, StatusLine, WidgetId,
};

fn hint_for_context(help_ctx: HelpContext) -> Option<std::borrow::Cow<'static, str>> {
    match help_ctx {
        300 => {
            Some("This edit window has an editor view, indicator, and standard scrollbars.".into())
        }
        200 => Some("Open the File menu from the menu bar.".into()),
        210 => Some("Show the About command from the File menu.".into()),
        220 => Some("Quit from the File menu or with F3.".into()),
        230 => Some("Open the Recent submenu.".into()),
        231 => Some("Open the first recent-project command.".into()),
        232 => Some("This recent-project entry is intentionally disabled.".into()),
        _ => Some("Click a status item or use its shortcut key.".into()),
    }
}

fn main() -> std::io::Result<()> {
    let mut app = Application::new("fvision demo", Rect::new(0, 0, 60, 12));
    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        200,
        vec![
            MenuItem::new("~A~bout", CommandId::new(3), 210).with_hotkey(
                "Ctrl+F9",
                KeyEvent {
                    code: KeyCode::Function(9),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
            ),
            MenuItem::separator(),
            MenuItem::submenu(
                "~R~ecent",
                230,
                vec![
                    MenuItem::new("Project A", CommandId::new(9), 231),
                    MenuItem::new("Project B", CommandId::new(10), 232).disabled(),
                ],
            ),
            MenuItem::new("~Q~uit", CommandId::new(2), 220).with_hotkey(
                "F3",
                KeyEvent {
                    code: KeyCode::Function(3),
                    modifiers: Modifiers::default(),
                },
            ),
        ],
    )]));
    app.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(
                0,
                u16::MAX,
                vec![StatusItem::new(
                    "~Q~uit",
                    KeyEvent {
                        code: KeyCode::Char('q'),
                        modifiers: Modifiers::default(),
                    },
                    CommandId::new(2),
                )],
            ))
            .with_hint_provider(hint_for_context),
    );

    let window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(8, 2, 36, 9),
        concat!(
            "This is the first TEditWindow-style demo.\n",
            "It already has frame scrollbars, a bottom indicator,\n",
            "and a cursor-aware editor surface.\n",
            "\n",
            "Arrow keys move the cursor.\n",
            "Typing edits the text.\n",
            "Enter splits lines.\n",
            "Backspace and Delete edit the buffer.\n",
            "\n",
            "The indicator shows line:column plus the modified flag.\n",
        ),
    )
    .with_number(1)
    .with_help_ctx(300);

    /*
    let dialog = Dialog::new(WidgetId::new(1), "Demo", Rect::new(2, 1, 34, 8))
        .with_child(
            Label::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), "~N~ame")
                .with_link(WidgetId::new(3))
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(3), Rect::new(9, 1, 20, 1), 20)
                .with_text("fvision")
                .with_validator(require_non_empty)
                .with_help_ctx(100)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 4, 8, 2),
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
                Rect::new(10, 4, 10, 2),
                "Cancel",
                CommandId::new(2),
            )
            .with_help_ctx(120)
            .into(),
        );
    */

    app.root_mut().push_child(window.into());
    let _ = app.run_until_command()?;
    Ok(())
}

use fvision::{
    Application, Button, CommandId, Dialog, HelpContext, InputLine, InputValidator, KeyCode,
    KeyEvent, Label, MenuBar, MenuItem, Modifiers, ProgressBar, RangeValidator, Rect, StaticText,
    StatusDef, StatusItem, StatusLine, Theme, WidgetId, Window,
};

fn hint_for_context(help_ctx: HelpContext) -> Option<std::borrow::Cow<'static, str>> {
    match help_ctx {
        200 => Some("Open the File menu from the menu bar.".into()),
        210 => Some("Quit the demo from the menu or with F3.".into()),
        220 => Some("Open a fake submenu tree for visual comparison with FV.".into()),
        221 => Some("This first-level submenu opens a second popup.".into()),
        222 => Some("This second-level submenu opens a third popup.".into()),
        223 => Some("A plain submenu command for comparing row layout.".into()),
        224 => Some("This submenu item is intentionally disabled.".into()),
        225 => Some("A final leaf command on the third menu level.".into()),
        320 => Some(
            "A simple dialog is shown together with the windows for palette inspection.".into(),
        ),
        321 => Some("Enter a value from 0 to 100, then press OK to apply it to the bar.".into()),
        322 => Some("Applies the typed percentage to the progress bar.".into()),
        323 => Some("Closes the progress-bar demo dialog.".into()),
        324 => {
            Some("The radio buttons are the first cluster-family control in the Rust port.".into())
        }
        325 => Some("The check boxes reuse the same FV cluster base with a bitmask value.".into()),
        326 => {
            Some("Multi-state boxes cycle through a marker table instead of plain on/off.".into())
        }
        327 => {
            Some("The list box is the first FV-style scrolling chooser in the Rust port.".into())
        }
        328 => Some("Picture validator: classic date mask with autofilled separators.".into()),
        329 => Some("Picture validator: escaped literal '#' plus forced-uppercase letters.".into()),
        330 => Some("Picture validator: alternative branches separated by commas.".into()),
        331 => {
            Some("Picture validator: exact FV-style repetition over the following segment.".into())
        }
        332 => Some("Picture validator: optional group, so both 'A' and 'ABC' are valid.".into()),
        333 => Some("Password mode: the field renders '*' while keeping the real value.".into()),
        334 => {
            Some("Rust extension: a read-only dropdown reuses the history chooser popup.".into())
        }
        335 => Some("Rust extension: progress bar with optional centered percentage label.".into()),
        300 => {
            Some("Window 1 starts active so you can compare it against the inactive one.".into())
        }
        310 => Some("Click this window to make it active and inspect the state swap.".into()),
        _ => Some(
            "Palette inspection mode: compare windows, dialog controls, and cascading menus."
                .into(),
        ),
    }
}

fn main() -> std::io::Result<()> {
    const CM_QUIT: CommandId = CommandId::new(2);
    const CM_APPLY_PROGRESS: CommandId = CommandId::new(40);
    const CM_CANCEL_DIALOG: CommandId = CommandId::new(41);

    let mut app = Application::new("fvision demo", Rect::new(0, 0, 80, 24));
    // Keep the default color theme active here so palette work can be checked
    // across windows, dialogs, and popup menus in one screen.
    app.set_theme(Theme::default());
    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        200,
        vec![
            MenuItem::submenu(
                "~S~amples",
                220,
                vec![
                    MenuItem::submenu(
                        "~C~ascade",
                        221,
                        vec![
                            MenuItem::new("Leaf ~A~", CommandId::new(30), 223),
                            MenuItem::new("Leaf ~B~", CommandId::new(31), 224).disabled(),
                            MenuItem::submenu(
                                "~M~ore",
                                222,
                                vec![MenuItem::new("Deep ~I~tem", CommandId::new(32), 225)],
                            ),
                        ],
                    ),
                    MenuItem::new("Plain ~I~tem", CommandId::new(33), 223),
                ],
            ),
            MenuItem::separator(),
            MenuItem::new("~Q~uit", CM_QUIT, 210).with_hotkey(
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
                    CM_QUIT,
                )],
            ))
            .with_hint_provider(hint_for_context),
    );

    let first_window = Window::new(WidgetId::new(1), "Window One", Rect::new(4, 2, 28, 8))
        .with_number(1)
        .with_help_ctx(300)
        .with_child(
            StaticText::new(
                WidgetId::new(2),
                Rect::new(2, 2, 22, 3),
                "This one starts active.\nCompare its title bar,\nicons, and border glyphs.",
            )
            .with_help_ctx(300)
            .into(),
        );

    let second_window = Window::new(WidgetId::new(3), "Window Two", Rect::new(38, 4, 28, 8))
        .with_number(2)
        .with_help_ctx(310)
        .with_child(
            StaticText::new(
                WidgetId::new(4),
                Rect::new(2, 2, 22, 3),
                "This one starts inactive.\nClick it to swap the frame\nstate and inspect both looks.",
            )
            .with_help_ctx(310)
            .into(),
        );

    let dialog = Dialog::new(WidgetId::new(5), "Dialog", Rect::new(21, 4, 38, 11))
        .with_help_ctx(320)
        .with_child(
            Label::new(WidgetId::new(6), Rect::new(3, 3, 8, 1), "~V~alue")
                .with_link(WidgetId::new(7))
                .with_help_ctx(321)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(7), Rect::new(12, 3, 4, 1), 3)
                .with_input_validator(InputValidator::Range(
                    RangeValidator::new(0, 100).with_message("Use a value between 0 and 100."),
                ))
                .with_text("73")
                .with_help_ctx(321)
                .into(),
        )
        .with_child(
            StaticText::new(WidgetId::new(36), Rect::new(3, 5, 8, 1), "Progress")
                .with_help_ctx(335)
                .into(),
        )
        .with_child(
            ProgressBar::new(WidgetId::new(37), Rect::new(12, 5, 18, 1), 0, 100)
                .with_position(73)
                .with_label(true)
                .with_help_ctx(335)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(8),
                Rect::new(9, 7, 8, 2),
                "OK",
                CM_APPLY_PROGRESS,
            )
            .default()
            .with_help_ctx(322)
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(9),
                Rect::new(20, 7, 10, 2),
                "Cancel",
                CM_CANCEL_DIALOG,
            )
            .with_help_ctx(323)
            .into(),
        );

    app.root_mut().push_child(first_window.into());
    app.root_mut().push_child(second_window.into());
    app.root_mut().push_child(dialog.into());
    app.root_mut().set_focus(WidgetId::new(7));

    while let Some(command) = app.run_until_command()? {
        if command == CM_APPLY_PROGRESS {
            if let Some(text) = app.root_mut().input_line_text_value(WidgetId::new(7)) {
                if let Ok(position) = text.parse::<u32>() {
                    let _ = app
                        .root_mut()
                        .set_progress_bar_position(WidgetId::new(37), position);
                }
            }
            continue;
        }
        if command == CM_QUIT || command == CM_CANCEL_DIALOG {
            break;
        }
    }

    Ok(())
}

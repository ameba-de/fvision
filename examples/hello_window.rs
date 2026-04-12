use fvision::{
    Application, Button, CommandId, Dialog, HelpContext, InputLine, KeyCode, KeyEvent, Label,
    MenuBar, MenuItem, Modifiers, Rect, StaticText, StatusDef, StatusItem, StatusLine, Theme,
    WidgetId, Window,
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
            "A simple dialog is shown together with the windows for monochrome inspection.".into(),
        ),
        321 => Some("Check the monochrome input-line focus and cursor treatment here.".into()),
        322 => Some("The default button is useful for checking monochrome button chrome.".into()),
        323 => {
            Some("The secondary button helps compare focused and unfocused dialog controls.".into())
        }
        300 => {
            Some("Window 1 starts active so you can compare it against the inactive one.".into())
        }
        310 => Some("Click this window to make it active and inspect the state swap.".into()),
        _ => Some(
            "Monochrome inspection mode: compare windows, dialog controls, and cascading menus."
                .into(),
        ),
    }
}

fn main() -> std::io::Result<()> {
    const CM_QUIT: CommandId = CommandId::new(2);

    let mut app = Application::new("fvision demo", Rect::new(0, 0, 80, 18));
    app.set_theme(Theme::monochrome());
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

    let dialog = Dialog::new(WidgetId::new(5), "Dialog", Rect::new(24, 2, 32, 8))
        .with_help_ctx(320)
        .with_child(
            Label::new(WidgetId::new(6), Rect::new(2, 2, 8, 1), "~N~ame")
                .with_link(WidgetId::new(7))
                .with_help_ctx(321)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(7), Rect::new(10, 2, 18, 1), 18)
                .with_text("monochrome")
                .with_help_ctx(321)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(8),
                Rect::new(6, 5, 8, 2),
                "OK",
                CommandId::new(40),
            )
            .default()
            .with_help_ctx(322)
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(9),
                Rect::new(17, 5, 10, 2),
                "Cancel",
                CommandId::new(41),
            )
            .with_help_ctx(323)
            .into(),
        );

    app.root_mut().push_child(first_window.into());
    app.root_mut().push_child(second_window.into());
    app.root_mut().push_child(dialog.into());

    while let Some(command) = app.run_until_command()? {
        if command == CM_QUIT {
            break;
        }
    }

    Ok(())
}

use fvision::{
    Application, Button, CheckBoxes, CommandId, Dialog, DropDown, HelpContext, History, InputLine,
    InputValidator, KeyCode, KeyEvent, Label, ListBox, MenuBar, MenuItem, Modifiers,
    MultiCheckBoxes, PictureValidator, RadioButtons, Rect, StaticText, StatusDef, StatusItem,
    StatusLine, Theme, WidgetId, Window,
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
        321 => Some("Use this input line to inspect focused dialog colors and the cursor.".into()),
        322 => Some("The default button is useful for checking dialog button colors.".into()),
        323 => {
            Some("The secondary button helps compare focused and unfocused dialog controls.".into())
        }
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

    let dialog = Dialog::new(WidgetId::new(5), "Dialog", Rect::new(15, 0, 52, 28))
        .with_help_ctx(320)
        .with_child(
            Label::new(WidgetId::new(6), Rect::new(3, 3, 8, 1), "~N~ame")
                .with_link(WidgetId::new(7))
                .with_help_ctx(321)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(7), Rect::new(12, 3, 28, 1), 64)
                .with_text("palette-history-entry-with-a-very-long-name")
                .with_help_ctx(321)
                .into(),
        )
        .with_child(
            History::new(
                WidgetId::new(18),
                Rect::new(40, 3, 3, 1),
                WidgetId::new(7),
                1,
            )
            .with_help_ctx(321)
            .into(),
        )
        .with_child(
            Label::new(WidgetId::new(10), Rect::new(3, 6, 8, 1), "~M~ode")
                .with_link(WidgetId::new(11))
                .with_help_ctx(324)
                .into(),
        )
        .with_child(
            RadioButtons::new(
                WidgetId::new(11),
                Rect::new(12, 6, 18, 3),
                ["~C~olor", "~M~onochrome", "~D~ark"],
            )
            .with_help_ctx(324)
            .with_selected(0)
            .into(),
        )
        .with_child(
            Label::new(WidgetId::new(12), Rect::new(3, 10, 9, 1), "~F~lags")
                .with_link(WidgetId::new(13))
                .with_help_ctx(325)
                .into(),
        )
        .with_child(
            CheckBoxes::new(
                WidgetId::new(13),
                Rect::new(12, 10, 20, 3),
                ["~S~hadow", "~C~olor", "~M~ouse"],
            )
            .with_help_ctx(325)
            .with_checked_item(0)
            .with_checked_item(1)
            .into(),
        )
        .with_child(
            Label::new(WidgetId::new(14), Rect::new(3, 14, 9, 1), "~S~tates")
                .with_link(WidgetId::new(15))
                .with_help_ctx(326)
                .into(),
        )
        .with_child(
            MultiCheckBoxes::new(
                WidgetId::new(15),
                Rect::new(12, 14, 20, 2),
                ["~P~rint", "~W~atch"],
                2,
                " X?",
            )
            .with_help_ctx(326)
            .with_value(0b01)
            .into(),
        )
        .with_child(
            Label::new(WidgetId::new(16), Rect::new(33, 6, 8, 1), "~I~tems")
                .with_link(WidgetId::new(17))
                .with_help_ctx(327)
                .into(),
        )
        .with_child(
            ListBox::new(
                WidgetId::new(17),
                Rect::new(33, 7, 15, 9),
                [
                    "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel",
                    "India", "Juliet", "Kilo", "Lima",
                ],
            )
            .with_help_ctx(327)
            .with_selected(2)
            .without_divider()
            .with_vertical_scrollbar()
            .into(),
        )
        .with_child(
            Label::new(WidgetId::new(19), Rect::new(3, 17, 8, 1), "~D~ate")
                .with_link(WidgetId::new(20))
                .with_help_ctx(328)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(20), Rect::new(12, 17, 12, 1), 10)
                .with_input_validator(InputValidator::Picture(
                    PictureValidator::new("##/##/####", true)
                        .with_message("Use the date format DD/MM/YYYY."),
                ))
                .with_text("13/04/2026")
                .with_help_ctx(328)
                .into(),
        )
        .with_child(
            Label::new(WidgetId::new(21), Rect::new(27, 17, 8, 1), "~T~ag")
                .with_link(WidgetId::new(22))
                .with_help_ctx(329)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(22), Rect::new(36, 17, 12, 1), 8)
                .with_input_validator(InputValidator::Picture(
                    PictureValidator::new("##;#&&", true)
                        .with_message("Use two digits, a literal #, and two letters."),
                ))
                .with_text("12#AB")
                .with_help_ctx(329)
                .into(),
        )
        .with_child(
            Label::new(WidgetId::new(23), Rect::new(3, 19, 8, 1), "~Y~esNo")
                .with_link(WidgetId::new(24))
                .with_help_ctx(330)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(24), Rect::new(12, 19, 12, 1), 3)
                .with_input_validator(InputValidator::Picture(
                    PictureValidator::new("YES,NO", false).with_message("Use YES or NO."),
                ))
                .with_text("YES")
                .with_help_ctx(330)
                .into(),
        )
        .with_child(
            Label::new(WidgetId::new(25), Rect::new(27, 19, 8, 1), "~R~ep")
                .with_link(WidgetId::new(26))
                .with_help_ctx(331)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(26), Rect::new(36, 19, 12, 1), 3)
                .with_input_validator(InputValidator::Picture(
                    PictureValidator::new("*3#", false).with_message("Use exactly three digits."),
                ))
                .with_text("123")
                .with_help_ctx(331)
                .into(),
        )
        .with_child(
            Label::new(WidgetId::new(27), Rect::new(3, 21, 8, 1), "~O~pt")
                .with_link(WidgetId::new(28))
                .with_help_ctx(332)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(28), Rect::new(12, 21, 12, 1), 3)
                .with_input_validator(InputValidator::Picture(
                    PictureValidator::new("A[BC]", false).with_message("Use A or ABC."),
                ))
                .with_text("ABC")
                .with_help_ctx(332)
                .into(),
        )
        .with_child(
            Label::new(WidgetId::new(29), Rect::new(27, 21, 10, 1), "~P~reset")
                .with_link(WidgetId::new(30))
                .with_help_ctx(334)
                .into(),
        )
        .with_child(
            DropDown::new(
                WidgetId::new(30),
                Rect::new(38, 21, 10, 1),
                ["Alpha", "Bravo", "Cascade", "Dialog", "Palette"],
            )
            .with_selected(2)
            .with_help_ctx(334)
            .into(),
        )
        .with_child(
            Label::new(WidgetId::new(35), Rect::new(27, 23, 10, 1), "~P~asswd")
                .with_link(WidgetId::new(31))
                .with_help_ctx(333)
                .into(),
        )
        .with_child(
            InputLine::new(WidgetId::new(31), Rect::new(38, 23, 10, 1), 8)
                .with_password(true)
                .with_text("secret")
                .with_help_ctx(333)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(8),
                Rect::new(13, 24, 8, 2),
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
                Rect::new(24, 24, 10, 2),
                "Cancel",
                CommandId::new(41),
            )
            .with_help_ctx(323)
            .into(),
        );

    app.root_mut().push_child(first_window.into());
    app.root_mut().push_child(second_window.into());
    app.root_mut().push_child(dialog.into());
    app.root_mut().add_history_entry(1, "monochrome-reference");
    app.root_mut()
        .add_history_entry(1, "dark-palette-experiment");
    app.root_mut()
        .add_history_entry(1, "shadow-disabled-layout");
    app.root_mut()
        .add_history_entry(1, "palette-history-entry-with-a-very-long-name");
    app.root_mut().set_focus(WidgetId::new(7));

    while let Some(command) = app.run_until_command()? {
        if command == CM_QUIT {
            break;
        }
    }

    Ok(())
}

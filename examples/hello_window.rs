use fvision::{
    Application, CM_CANCEL, CM_STATUS_PAUSE, CM_STATUS_RESUME, CheckBoxes, CommandId,
    FD_CLEAR_BUTTON, FD_OPEN_BUTTON, FileDialog, HelpContext, InputBox, InputLine, KeyCode,
    KeyEvent, Label, MF_INFORMATION, MF_OK_BUTTON, MenuBar, MenuItem, MessageBox, Modifiers,
    TreeView, TreeViewNode, Rect, SD_ALL_BUTTONS, StaticText, StatusDef, StatusDialog, StatusItem,
    StatusLine, StatusText, Tab, TabPage, TabRenderMode, Theme, WidgetId, Window,
};

fn hint_for_context(help_ctx: HelpContext) -> Option<std::borrow::Cow<'static, str>> {
    match help_ctx {
        200 => Some("Open the File menu from the menu bar.".into()),
        210 => Some("Quit the demo from the menu or with F3.".into()),
        220 => Some("Open a fake submenu tree for visual comparison with FV.".into()),
        226 => Some("Open the standard FV-style MessageBox helper.".into()),
        227 => Some("Open the standard FV-style InputBox helper.".into()),
        228 => Some("Open the standard FV-style FileDialog helper.".into()),
        229 => Some("Open the standard FV-style Save As helper.".into()),
        230 => Some("Open the standard FV-style Change Directory helper.".into()),
        221 => Some("This first-level submenu opens a second popup.".into()),
        222 => Some("This second-level submenu opens a third popup.".into()),
        223 => Some("A plain submenu command for comparing row layout.".into()),
        224 => Some("This submenu item is intentionally disabled.".into()),
        225 => Some("A final leaf command on the third menu level.".into()),
        320 => Some(
            "This status dialog compares the Rust progress bar against the FV gauge family.".into(),
        ),
        321 => {
            Some("Enter a value from 0 to 100, then press Apply to update the status views.".into())
        }
        322 => {
            Some("Applies the typed percentage to the progress bar and the gauge family.".into())
        }
        323 => Some("Closes the status/gauge demo dialog.".into()),
        324 => Some("FV-style updateable status text driven by the application loop.".into()),
        335 => Some("Rust extension: progress bar with optional centered percentage label.".into()),
        336 => Some("FV TGauge: plain numeric current value.".into()),
        337 => Some("FV TPercentGauge: centered textual percentage.".into()),
        338 => Some("FV TBarGauge: filled bar with centered percentage text.".into()),
        339 => Some("FV TArrowGauge: directional arrow fill.".into()),
        340 => Some("FV TSpinnerGauge: one-cell spinner frame.".into()),
        341 => Some("FV tabs: switch pages with mouse, Alt+hotkey, or Ctrl+PgUp/PgDn.".into()),
        342 => Some("A simple tab page with ordinary dialog controls inside it.".into()),
        343 => Some("Another tab page for checking focus and disabled-tab behavior.".into()),
        344 => Some("FV outline first pass: tree navigation, expand/collapse, and scrollbars.".into()),
        345 => Some("Use +, -, *, arrows, or the mouse in the outline tree.".into()),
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
    const CM_DEMO_MESSAGE_BOX: CommandId = CommandId::new(42);
    const CM_DEMO_INPUT_BOX: CommandId = CommandId::new(43);
    const CM_DEMO_FILE_DIALOG: CommandId = CommandId::new(44);
    const CM_DEMO_SAVE_AS: CommandId = CommandId::new(45);
    const CM_DEMO_CHANGE_DIR: CommandId = CommandId::new(46);

    let mut app = Application::new("fvision demo", Rect::new(0, 0, 80, 24));
    // Keep the default color theme active here so palette work can be checked
    // across windows, dialogs, and popup menus in one screen.
    app.set_theme(Theme::default());
    app.set_menu_bar(
        MenuBar::new(vec![MenuItem::submenu(
            "~F~ile",
            200,
            vec![
                MenuItem::submenu(
                    "~S~amples",
                    220,
                    vec![
                        MenuItem::new("Message ~B~ox", CM_DEMO_MESSAGE_BOX, 226),
                        MenuItem::new("~I~nput Box", CM_DEMO_INPUT_BOX, 227),
                        MenuItem::new("~F~ile Dialog", CM_DEMO_FILE_DIALOG, 228),
                        MenuItem::new("Save ~A~s", CM_DEMO_SAVE_AS, 229),
                        MenuItem::new("Change ~D~ir", CM_DEMO_CHANGE_DIR, 230),
                        MenuItem::separator(),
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
        )])
        .with_show_clock(true),
    );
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
            .with_def(StatusDef::new(
                0,
                u16::MAX,
                vec![
                    StatusItem::new(
                        "~B~ox",
                        KeyEvent {
                            code: KeyCode::Char('b'),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                        CM_DEMO_MESSAGE_BOX,
                    ),
                    StatusItem::new(
                        "~I~nput",
                        KeyEvent {
                            code: KeyCode::Char('i'),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                        CM_DEMO_INPUT_BOX,
                    ),
                    StatusItem::new(
                        "~F~ile",
                        KeyEvent {
                            code: KeyCode::Char('f'),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                        CM_DEMO_FILE_DIALOG,
                    ),
                    StatusItem::new(
                        "~D~ir",
                        KeyEvent {
                            code: KeyCode::Char('d'),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                        CM_DEMO_CHANGE_DIR,
                    ),
                ],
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

    let outline_root = TreeViewNode::new("Workspace")
        .with_expanded(true)
        .with_child(
            TreeViewNode::new("src")
                .with_expanded(true)
                .with_child(TreeViewNode::new("app.rs"))
                .with_child(TreeViewNode::new("backend"))
                .with_child(
                    TreeViewNode::new("widgets")
                        .with_expanded(true)
                        .with_child(TreeViewNode::new("dialogs.rs"))
                        .with_child(TreeViewNode::new("menus.rs"))
                        .with_child(TreeViewNode::new("outline_demo_with_a_long_name.rs")),
                ),
        )
        .with_child(
            TreeViewNode::new("examples")
                .with_expanded(true)
                .with_child(TreeViewNode::new("hello_window.rs"))
                .with_child(TreeViewNode::new("memory_driver.rs")),
        )
        .with_child(TreeViewNode::new("PORT_CONTEXT.md"));

    let tabs = Tab::new(
        WidgetId::new(50),
        Rect::new(3, 4, 52, 13),
        vec![
            TabPage::new("~G~eneral")
                .with_default_focus(WidgetId::new(52))
                .with_child(
                    StaticText::new(
                        WidgetId::new(51),
                        Rect::new(2, 1, 42, 2),
                        "Try Ctrl+PgUp / Ctrl+PgDn,\nAlt+G, or click another tab.",
                    )
                    .with_help_ctx(342)
                    .into(),
                )
                .with_child(
                    Label::new(WidgetId::new(53), Rect::new(2, 4, 10, 1), "~N~ame")
                        .with_link(WidgetId::new(52))
                        .with_help_ctx(342)
                        .into(),
                )
                .with_child(
                    InputLine::new(WidgetId::new(52), Rect::new(14, 4, 22, 1), 32)
                        .with_text("Turbo Vision")
                        .with_help_ctx(342)
                        .into(),
                ),
            TabPage::new("~O~ptions")
                .with_default_focus(WidgetId::new(54))
                .with_child(
                    CheckBoxes::new(
                        WidgetId::new(54),
                        Rect::new(2, 2, 28, 3),
                        vec!["~R~ead only", "~S~how hidden", "~C~onfirm overwrite"],
                    )
                    .with_help_ctx(343)
                    .into(),
                ),
            TabPage::new("~T~ree")
                .with_default_focus(WidgetId::new(56))
                .with_child(
                    StaticText::new(
                        WidgetId::new(57),
                        Rect::new(2, 1, 42, 1),
                        "First-pass outline viewer for FV comparison.",
                    )
                    .with_help_ctx(344)
                    .into(),
                )
                .with_child(
                    TreeView::new(WidgetId::new(56), Rect::new(2, 2, 40, 7), outline_root)
                        .with_vertical_scrollbar()
                        .with_horizontal_scrollbar()
                        .with_help_ctx(345)
                        .into(),
                ),
            TabPage::new("~A~dvanced")
                .with_disabled(true)
                .with_child(
                    StaticText::new(
                        WidgetId::new(55),
                        Rect::new(2, 2, 28, 1),
                        "Disabled for state comparison.",
                    )
                    .into(),
                ),
        ],
    )
    .with_render_mode(TabRenderMode::Compact)
    .with_help_ctx(341);

    let dialog = StatusDialog::new(
        WidgetId::new(5),
        "Tabs Demo",
        Rect::new(10, 3, 60, 19),
        WidgetId::new(100),
        SD_ALL_BUTTONS,
    )
    .with_help_ctx(320)
    .with_child(
        StatusText::new(
            WidgetId::new(35),
            Rect::new(3, 2, 52, 1),
            CommandId::new(300),
            "Running at 73%",
        )
        .with_help_ctx(324)
        .into(),
    )
    .with_child(tabs.into());

    app.root_mut().push_child(first_window.into());
    app.root_mut().push_child(second_window.into());
    app.root_mut().push_child(dialog.into());
    app.root_mut().set_focus(WidgetId::new(52));

    let mut paused = false;

    while let Some(command) = app.run_until_command()? {
        if command == CM_APPLY_PROGRESS {
            if paused {
                let _ = app
                    .root_mut()
                    .set_status_text(WidgetId::new(35), "Paused - resume to update");
                continue;
            }
            if let Some(text) = app.root_mut().input_line_text_value(WidgetId::new(7)) {
                if let Ok(position) = text.parse::<u32>() {
                    let spinner_phase = ((position.min(100) * 3) / 100) + 1;
                    let _ = app
                        .root_mut()
                        .set_gauge_current(WidgetId::new(37), position);
                    let _ = app
                        .root_mut()
                        .set_gauge_current(WidgetId::new(39), position);
                    let _ = app
                        .root_mut()
                        .set_gauge_current(WidgetId::new(41), position);
                    let _ = app
                        .root_mut()
                        .set_gauge_current(WidgetId::new(43), position);
                    let _ = app
                        .root_mut()
                        .set_gauge_current(WidgetId::new(45), spinner_phase);
                    let _ = app
                        .root_mut()
                        .set_progress_bar_position(WidgetId::new(47), position);
                    let _ = app
                        .root_mut()
                        .set_status_text(WidgetId::new(35), format!("Running at {position}%"));
                }
            }
            continue;
        }
        if command == CM_STATUS_PAUSE {
            paused = true;
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Paused - resume to continue");
            continue;
        }
        if command == CM_STATUS_RESUME {
            paused = false;
            if let Some(text) = app.root_mut().input_line_text_value(WidgetId::new(7)) {
                let _ = app
                    .root_mut()
                    .set_status_text(WidgetId::new(35), format!("Running at {text}%"));
            }
            continue;
        }
        if command == CM_DEMO_MESSAGE_BOX {
            let result = app.message_box(MessageBox::new(
                WidgetId::new(500),
                WidgetId::new(501),
                WidgetId::new(510),
                "This is the standard FV-style MessageBox helper.",
                MF_INFORMATION | MF_OK_BUTTON,
            ))?;
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!("MessageBox returned {:?}", result.unwrap_or(CM_CANCEL)),
            );
            continue;
        }
        if command == CM_DEMO_INPUT_BOX {
            let (result, text) = app.input_box(
                InputBox::new(
                    WidgetId::new(520),
                    WidgetId::new(521),
                    WidgetId::new(522),
                    WidgetId::new(530),
                    "InputBox",
                    "~N~ame",
                    24,
                )
                .with_text("Turbo Vision"),
            )?;
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!(
                    "InputBox returned {:?}: {}",
                    result.unwrap_or(CM_CANCEL),
                    if text.is_empty() { "<empty>" } else { &text }
                ),
            );
            continue;
        }
        if command == CM_DEMO_FILE_DIALOG {
            let (result, path) = app.file_dialog(FileDialog::new(
                WidgetId::new(540),
                "*",
                "Open",
                "~N~ame",
                FD_OPEN_BUTTON | FD_CLEAR_BUTTON,
                9,
            ))?;
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!(
                    "FileDialog returned {:?}: {}",
                    result.unwrap_or(CM_CANCEL),
                    if path.is_empty() { "<empty>" } else { &path }
                ),
            );
            continue;
        }
        if command == CM_DEMO_SAVE_AS {
            let (saved, path) = app.save_as("demo.txt", 9)?;
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!(
                    "SaveAs returned {}: {}",
                    saved,
                    if path.is_empty() { "<empty>" } else { &path }
                ),
            );
            continue;
        }
        if command == CM_DEMO_CHANGE_DIR {
            let (changed, directory) = app.select_dir(".", 10)?;
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!(
                    "SelectDir returned {}: {}",
                    changed,
                    if directory.is_empty() {
                        "<empty>"
                    } else {
                        &directory
                    }
                ),
            );
            continue;
        }
        if command == CM_QUIT || command == CM_CANCEL || command == CM_CANCEL_DIALOG {
            break;
        }
    }

    Ok(())
}

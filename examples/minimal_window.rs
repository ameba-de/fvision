use fvision::prelude::*;

const HELLO_COMMAND: CommandId = CommandId::new(100);

fn main() -> std::io::Result<()> {
    let mut app = Application::new("minimal fvision app", Rect::new(0, 0, 80, 24));

    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        0,
        vec![
            MenuItem::new("~H~ello", HELLO_COMMAND, 0).with_hotkey("Alt+H", KeyEvent::alt('h')),
            MenuItem::separator(),
            MenuItem::new("~Q~uit", CommandId::QUIT, 0).with_hotkey("Alt+Q", KeyEvent::alt('q')),
        ],
    )]));

    app.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![
            StatusItem::new("~H~ello", KeyEvent::alt('h'), HELLO_COMMAND),
            StatusItem::new("~Q~uit", KeyEvent::alt('q'), CommandId::QUIT),
        ],
    )));

    let mut content = BorderBox::column(WidgetId::new(10))
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_spacing(1);
    content.push_child(StaticText::new(
        WidgetId::new(2),
        "This is a tiny retained fvision app.",
    ));
    content.push_weighted_spacer(WidgetId::new(11), 0, 1);
    let mut buttons = BorderBox::row(WidgetId::new(12));
    buttons.push_weighted_spacer(WidgetId::new(13), 0, 1);
    buttons.push_child(Button::new(WidgetId::new(3), "~H~ello", HELLO_COMMAND));
    buttons.push_weighted_spacer(WidgetId::new(14), 0, 1);
    content.push_child(buttons);
    app.root_mut().push_child(
        Window::responsive(WidgetId::new(1), "Welcome")
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Percent(50))
                    .with_minimum(32)
                    .with_maximum(60),
            )
            .with_height_policy(
                AxisSizePolicy::new(AxisSizeTarget::Content)
                    .with_minimum(10)
                    .with_maximum(16),
            )
            .with_viewport_margin(LayoutInsets::all(1))
            .with_child(content),
    );

    app.run_command_loop(|app, command, input, output| match command {
        HELLO_COMMAND => {
            app.message_box_with_drivers(
                MessageBox::new(
                    WidgetId::new(10),
                    "Hello from fvision.",
                    MessageBoxOptions::OK_BUTTON | MessageBoxOptions::INFORMATION,
                ),
                input,
                output,
            )?;
            Ok(true)
        }
        CommandId::QUIT | CommandId::CANCEL => Ok(false),
        _ => Ok(true),
    })
}

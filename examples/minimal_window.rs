use fvision::prelude::*;

const CM_HELLO: CommandId = CommandId::new(100);

fn main() -> std::io::Result<()> {
    let mut app = Application::new("minimal fvision app", Rect::new(0, 0, 80, 24));

    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        0,
        vec![
            MenuItem::new("~H~ello", CM_HELLO, 0).with_hotkey("Alt+H", KeyEvent::alt('h')),
            MenuItem::separator(),
            MenuItem::new("~Q~uit", CM_QUIT, 0).with_hotkey("Alt+Q", KeyEvent::alt('q')),
        ],
    )]));

    app.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![
            StatusItem::new("~H~ello", KeyEvent::alt('h'), CM_HELLO),
            StatusItem::new("~Q~uit", KeyEvent::alt('q'), CM_QUIT),
        ],
    )));

    app.root_mut().push_child(
        Window::new(WidgetId::new(1), "Welcome", Rect::new(20, 6, 40, 10))
            .with_child(StaticText::new(
                WidgetId::new(2),
                Rect::new(3, 2, 32, 2),
                "This is a tiny retained fvision app.",
            ))
            .with_child(Button::new(
                WidgetId::new(3),
                Rect::new(13, 6, 14, 1),
                "~H~ello",
                CM_HELLO,
            )),
    );

    app.run_command_loop(|app, command, input, output| match command {
        CM_HELLO => {
            app.message_box_with_drivers(
                MessageBox::new(
                    WidgetId::new(10),
                    "Hello from fvision.",
                    MF_OK_BUTTON | MF_INFORMATION,
                ),
                input,
                output,
            )?;
            Ok(true)
        }
        CM_QUIT | CM_CANCEL => Ok(false),
        _ => Ok(true),
    })
}

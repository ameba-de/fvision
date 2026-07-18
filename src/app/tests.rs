use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use crate::{
    core::{MouseButton, Point},
    declarative::{
        FormData, FormDataError, FormState, button, checkbox, choice, dialog, input, select,
    },
    driver::{MemoryDriver, MemoryInputDriver, MemoryOutputDriver},
    widgets::{
        ActionRegistry, Button, ButtonRole, ClockView, CommandAction, CommandPaletteEntry, Dialog,
        FileDialogOptions, InputLine, MenuBar, MenuItem, MessageBox, MessageBoxOptions,
        TimedDialog, WidgetId, Window,
    },
};

fn cwd_test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn lock_cwd() -> std::sync::MutexGuard<'static, ()> {
    cwd_test_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn standard_result_types_preserve_commands_and_payloads() {
    let custom = CommandId::new(0x55AA);

    assert_eq!(
        MessageBoxResult::from_command(Some(CommandId::YES)),
        MessageBoxResult::Yes
    );
    assert_eq!(
        MessageBoxResult::from_command(Some(CommandId::NO)),
        MessageBoxResult::No
    );
    assert_eq!(
        MessageBoxResult::from_command(Some(CommandId::OK)),
        MessageBoxResult::Ok
    );
    assert_eq!(
        MessageBoxResult::from_command(Some(CommandId::CANCEL)),
        MessageBoxResult::Cancel
    );
    assert_eq!(
        MessageBoxResult::from_command(Some(custom)),
        MessageBoxResult::Command(custom)
    );
    assert_eq!(
        MessageBoxResult::from_command(None),
        MessageBoxResult::Dismissed
    );
    assert_eq!(MessageBoxResult::Yes.command(), Some(CommandId::YES));
    assert_eq!(MessageBoxResult::No.command(), Some(CommandId::NO));
    assert_eq!(MessageBoxResult::Ok.command(), Some(CommandId::OK));
    assert_eq!(MessageBoxResult::Cancel.command(), Some(CommandId::CANCEL));
    assert_eq!(MessageBoxResult::Command(custom).command(), Some(custom));
    assert_eq!(MessageBoxResult::Dismissed.command(), None);
    assert!(MessageBoxResult::Yes.accepted());
    assert!(MessageBoxResult::Ok.accepted());
    assert!(!MessageBoxResult::No.accepted());
    assert!(!MessageBoxResult::Cancel.accepted());

    let input = InputBoxResult::from_command(Some(CommandId::OK), "Ada".into());
    assert_eq!(input, InputBoxResult::Ok("Ada".into()));
    assert_eq!(input.text(), "Ada");
    assert_eq!(input.command(), Some(CommandId::OK));
    assert_eq!(
        InputBoxResult::from_command(Some(CommandId::CANCEL), "Grace".into()),
        InputBoxResult::Cancel("Grace".into())
    );
    assert_eq!(
        InputBoxResult::from_command(Some(custom), "Linus".into()),
        InputBoxResult::Command {
            command: custom,
            text: "Linus".into(),
        }
    );
    let dismissed = InputBoxResult::from_command(None, "Ken".into());
    assert_eq!(dismissed.text(), "Ken");
    assert_eq!(dismissed.command(), None);

    for (command, expected) in [
        (
            Some(CommandId::FILE_OPEN),
            FileDialogResult::Open("file.txt".into()),
        ),
        (
            Some(CommandId::FILE_REPLACE),
            FileDialogResult::Replace("file.txt".into()),
        ),
        (
            Some(CommandId::FILE_CLEAR),
            FileDialogResult::Clear("file.txt".into()),
        ),
        (
            Some(CommandId::CANCEL),
            FileDialogResult::Cancel("file.txt".into()),
        ),
        (
            Some(CommandId::HELP),
            FileDialogResult::Help("file.txt".into()),
        ),
        (None, FileDialogResult::Dismissed("file.txt".into())),
    ] {
        let result = FileDialogResult::from_command(command, "file.txt".into());
        assert_eq!(result, expected);
        assert_eq!(result.path(), "file.txt");
        assert_eq!(result.command(), command);
    }
    let command_file = FileDialogResult::from_command(Some(custom), "custom.txt".into());
    assert_eq!(command_file.path(), "custom.txt");
    assert_eq!(command_file.command(), Some(custom));

    for (command, expected_command) in [
        (Some(CommandId::OK), Some(CommandId::OK)),
        (Some(CommandId::CANCEL), Some(CommandId::CANCEL)),
        (Some(CommandId::HELP), Some(CommandId::HELP)),
        (Some(custom), Some(custom)),
        (None, None),
    ] {
        let result =
            ListDialogResult::from_command(command, vec!["one".into(), "two".into()], Some(1));
        assert_eq!(result.command(), expected_command);
        assert_eq!(result.state().items, ["one", "two"]);
        assert_eq!(result.state().selected, Some(1));
    }
}

#[test]
fn application_caption_and_result_helpers_are_chainable() {
    let file_captions = FileDialogCaptions::default().with_open("~L~oad");
    let message_captions = MessageBoxCaptions::default().with_ok("~J~a");
    let save_captions = SaveAsCaptions::default()
        .with_dialog_title("Speichern")
        .with_file_name_label("Datei")
        .with_file_dialog(file_captions.clone())
        .with_replace_prompt("Ersetzen?")
        .with_replace_message_box(message_captions.clone());

    assert_eq!(save_captions.dialog_title, "Speichern");
    assert_eq!(save_captions.file_name_label, "Datei");
    assert_eq!(save_captions.file_dialog, file_captions);
    assert_eq!(save_captions.replace_prompt, "Ersetzen?");
    assert_eq!(save_captions.replace_message_box, message_captions);

    let change_directory_captions = ChangeDirectoryDialogCaptions::default().with_title("Ordner");
    let invalid_box = MessageBoxCaptions::default().with_cancel("~A~bbruch");
    let select_captions = SelectDirCaptions::default()
        .with_dialog(change_directory_captions.clone())
        .with_invalid_directory_message("Kein Ordner")
        .with_invalid_directory_message_box(invalid_box.clone());
    assert_eq!(select_captions.dialog, change_directory_captions);
    assert_eq!(select_captions.invalid_directory_message, "Kein Ordner");
    assert_eq!(select_captions.invalid_directory_message_box, invalid_box);

    let window_captions = WindowListCaptions::default()
        .with_title("Fenster")
        .with_list_label("~F~enster")
        .with_hidden_marker(" [versteckt]");
    assert_eq!(window_captions.title, "Fenster");
    assert_eq!(window_captions.list_label, "~F~enster");
    assert_eq!(window_captions.hidden_marker, " [versteckt]");

    let entry = WindowListEntry {
        id: WidgetId::new(7),
        title: "Editor".into(),
        hidden: false,
    };
    let selected = WindowListResult::Selected(entry.clone());
    assert_eq!(selected.selected(), Some(&entry));
    assert_eq!(WindowListResult::Cancel.selected(), None);
    assert_eq!(WindowListResult::Dismissed.selected(), None);
    assert_eq!(WindowListResult::NoWindows.selected(), None);

    assert_eq!(SaveAsResult::Saved("a.txt".into()).path(), "a.txt");
    assert!(SaveAsResult::Saved("a.txt".into()).saved());
    assert_eq!(SaveAsResult::Cancel("b.txt".into()).path(), "b.txt");
    assert!(!SaveAsResult::Cancel("b.txt".into()).saved());

    assert_eq!(SelectDirResult::Selected("/tmp".into()).directory(), "/tmp");
    assert!(SelectDirResult::Selected("/tmp".into()).selected());
    assert_eq!(SelectDirResult::Cancel("/".into()).directory(), "/");
    assert!(!SelectDirResult::Cancel("/".into()).selected());
}

#[test]
fn dialog_result_wrappers_expose_their_selected_values() {
    let custom = CommandId::new(0x77AA);
    let theme = Theme::dark();

    for (command, expected) in [
        (Some(CommandId::OK), ColorDialogResult::Ok(theme)),
        (Some(CommandId::CANCEL), ColorDialogResult::Cancel(theme)),
        (None, ColorDialogResult::Dismissed(theme)),
        (
            Some(custom),
            ColorDialogResult::Command {
                command: custom,
                theme,
            },
        ),
    ] {
        let result = ColorDialogResult::from_command(command, theme);
        assert_eq!(result, expected);
        assert_eq!(result.theme(), &theme);
    }

    for (command, expected_command) in [
        (Some(CommandId::OK), Some(CommandId::OK)),
        (Some(CommandId::CANCEL), Some(CommandId::CANCEL)),
        (Some(custom), Some(custom)),
        (None, None),
    ] {
        let result = SpecialCharDialogResult::from_command(command, Some("◆".into()));
        assert_eq!(result.command(), expected_command);
        assert_eq!(result.selected(), Some("◆"));
    }
    assert_eq!(
        SpecialCharDialogResult::from_command(Some(CommandId::OK), None).selected(),
        None
    );

    let change_directory =
        ChangeDirectoryDialogResult::from_command(Some(CommandId::OK), "/tmp".into());
    assert_eq!(
        change_directory,
        ChangeDirectoryDialogResult::Ok("/tmp".into())
    );
    assert_eq!(change_directory.directory(), "/tmp");
    assert_eq!(
        ChangeDirectoryDialogResult::from_command(Some(CommandId::CANCEL), "/".into()),
        ChangeDirectoryDialogResult::Cancel("/".into())
    );
    assert_eq!(
        ChangeDirectoryDialogResult::from_command(Some(custom), "/var".into()),
        ChangeDirectoryDialogResult::Command {
            command: custom,
            directory: "/var".into(),
        }
    );
    assert_eq!(
        ChangeDirectoryDialogResult::from_command(None, ".".into()),
        ChangeDirectoryDialogResult::Dismissed(".".into())
    );

    assert_eq!(EditColorsResult::Accepted(theme).theme(), &theme);
    assert!(EditColorsResult::Accepted(theme).accepted());
    assert_eq!(EditColorsResult::Cancel(theme).theme(), &theme);
    assert!(!EditColorsResult::Cancel(theme).accepted());
}

fn output_contains(output: &MemoryOutputDriver, needle: &str) -> bool {
    output.surface().is_some_and(|surface| {
        surface.rows().any(|row| {
            row.iter()
                .map(|cell| cell.symbol.as_str())
                .collect::<String>()
                .contains(needle)
        })
    })
}

fn rendered_dialog_origin(app: &Application, origin: Point) -> bool {
    app.root()
        .render()
        .get(origin.x as u16, origin.y as u16)
        .is_some_and(|cell| cell.symbol == "╔")
}

fn output_has_frame_origin(output: &MemoryOutputDriver, origin: Point) -> bool {
    output
        .surface()
        .and_then(|surface| surface.get(origin.x as u16, origin.y as u16))
        .is_some_and(|cell| cell.symbol == "╔")
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent {
        code,
        modifiers: Modifiers::default(),
    })
}

fn char_key(ch: char) -> Event {
    key(KeyCode::Char(ch))
}

fn normalized_expected_path(path: &Path) -> String {
    if path.exists() {
        return path
            .canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .display()
            .to_string();
    }

    let file_name = path.file_name().map(|name| name.to_os_string());
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let normalized_parent = if parent.as_os_str().is_empty() {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    } else if parent.exists() {
        parent
            .canonicalize()
            .unwrap_or_else(|_| parent.to_path_buf())
    } else if parent.is_absolute() {
        parent.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(parent)
    };

    match file_name {
        Some(file_name) => normalized_parent.join(file_name).display().to_string(),
        None => normalized_parent.display().to_string(),
    }
}

#[test]
fn escape_does_not_exit_loop() {
    assert!(!should_exit(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    })));
}

#[test]
fn q_exits_loop() {
    assert!(should_exit(&Event::Key(KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: Modifiers::default(),
    })));
}

#[test]
fn tab_does_not_exit_loop() {
    assert!(!should_exit(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    })));
}

#[test]
fn application_builtin_host_session_options_are_configurable() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    assert_eq!(
        app.terminal_session_options(),
        TerminalSessionOptions::default()
    );

    let options = TerminalSessionOptions {
        mouse_reporting: false,
        focus_reporting: false,
        hide_cursor: false,
        alternate_screen: true,
        ..TerminalSessionOptions::default()
    };
    app.set_terminal_session_options(options);
    assert_eq!(app.terminal_session_options(), options);

    let app =
        Application::new("fvision", Rect::new(0, 0, 80, 25)).with_terminal_session_options(options);
    assert_eq!(app.terminal_session_options(), options);
}

#[test]
fn resize_updates_application_and_root_bounds() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));

    app.set_display_size(Size::new(100, 30));

    assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
    assert_eq!(app.root().bounds(), Rect::new(0, 0, 100, 30));
}

#[test]
fn installed_action_shortcuts_run_without_a_menu_or_status_surface() {
    let command = CommandId::new(0x7100);
    let actions = ActionRegistry::new().with_action(
        CommandAction::new("Action", command).with_hotkey("Alt+A", KeyEvent::alt('a')),
    );
    let mut app =
        Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(actions.clone());

    assert_eq!(app.action_registry(), &actions);
    assert_eq!(
        app.handle_event(&Event::Key(KeyEvent::alt('a'))),
        Some(command)
    );
}

#[test]
fn menu_mnemonics_keep_precedence_over_installed_action_shortcuts() {
    let command = CommandId::new(0x7101);
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(
        ActionRegistry::new().with_action(
            CommandAction::new("Action", command).with_hotkey("Alt+F", KeyEvent::alt('f')),
        ),
    );
    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        0,
        vec![MenuItem::new("Item", CommandId::new(0x7102), 0)],
    )]));

    assert_eq!(app.handle_event(&Event::Key(KeyEvent::alt('f'))), None);
}

fn modal_with_hotkey_button(
    dialog_id: WidgetId,
    button_id: WidgetId,
    command: CommandId,
) -> Dialog {
    Dialog::new(dialog_id, "Modal", Rect::new(10, 5, 30, 8)).with_child(Button::new(
        button_id,
        "~Q~ Local",
        command,
    ))
}

#[test]
fn modal_local_shortcuts_win_when_an_application_action_is_blocked() {
    let app_command = CommandId::new(0x7110);
    let local_command = CommandId::new(0x7111);
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(
        ActionRegistry::new().with_action(
            CommandAction::new("Quit", app_command).with_hotkey("Alt+Q", KeyEvent::alt('q')),
        ),
    );
    assert!(app.root_mut().begin_modal(
        modal_with_hotkey_button(WidgetId::new(110), WidgetId::new(111), local_command).into()
    ));

    assert_eq!(
        app.handle_event(&Event::Key(KeyEvent::alt('q'))),
        Some(local_command)
    );
}

#[test]
fn modal_interrupt_shortcuts_precede_modal_local_shortcuts() {
    let interrupt = CommandId::new(0x7120);
    let local_command = CommandId::new(0x7121);
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(
        ActionRegistry::new().with_action(
            CommandAction::new("Quit", interrupt)
                .with_hotkey("Alt+Q", KeyEvent::alt('q'))
                .interrupts_modal(),
        ),
    );
    assert!(app.root_mut().begin_modal(
        modal_with_hotkey_button(WidgetId::new(120), WidgetId::new(121), local_command).into()
    ));

    assert_eq!(
        app.handle_event(&Event::Key(KeyEvent::alt('q'))),
        Some(interrupt)
    );
}

#[test]
fn disabled_modal_interrupt_shortcuts_fall_back_to_modal_local_routing() {
    let static_interrupt = CommandId::new(0x7130);
    let dynamic_interrupt = CommandId::new(0x7131);
    let local_q = CommandId::new(0x7132);
    let local_x = CommandId::new(0x7133);
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(
        ActionRegistry::new()
            .with_action(
                CommandAction::new("Static", static_interrupt)
                    .with_hotkey("Alt+Q", KeyEvent::alt('q'))
                    .interrupts_modal()
                    .disabled(),
            )
            .with_action(
                CommandAction::new("Dynamic", dynamic_interrupt)
                    .with_hotkey("Alt+X", KeyEvent::alt('x'))
                    .interrupts_modal(),
            ),
    );
    app.root_mut().disable_commands([dynamic_interrupt]);
    assert!(
        app.root_mut().begin_modal(
            Dialog::new(WidgetId::new(130), "Modal", Rect::new(10, 5, 30, 8))
                .with_child(Button::new(WidgetId::new(131), "~Q~ Local", local_q))
                .with_child(Button::new(WidgetId::new(132), "~X~ Local", local_x))
                .into()
        )
    );

    assert_eq!(
        app.handle_event(&Event::Key(KeyEvent::alt('q'))),
        Some(local_q)
    );
    assert_eq!(
        app.handle_event(&Event::Key(KeyEvent::alt('x'))),
        Some(local_x)
    );
}

#[test]
fn menu_mnemonics_remain_blocked_while_a_modal_is_active() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.set_menu_bar(MenuBar::new(vec![
        MenuItem::submenu("~F~ile", 0, vec![]),
        MenuItem::submenu("Displa~y~", 0, vec![]),
        MenuItem::submenu("~W~indow", 0, vec![]),
    ]));
    let modal_id = WidgetId::new(140);
    assert!(
        app.root_mut()
            .begin_modal(MessageBox::new(modal_id, "Busy", MessageBoxOptions::OK_BUTTON).into())
    );

    for mnemonic in ['f', 'y', 'w'] {
        assert_eq!(app.handle_event(&Event::Key(KeyEvent::alt(mnemonic))), None);
        assert_eq!(app.root().modal_child(), Some(modal_id));
    }
}

#[test]
fn modal_interrupt_helpers_return_exact_command_and_restore_focus() {
    let interrupt = CommandId::new(0x7140);
    let background_button = WidgetId::new(141);
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(
        ActionRegistry::new().with_action(
            CommandAction::new("Quit", interrupt)
                .with_hotkey("Alt+Q", KeyEvent::alt('q'))
                .interrupts_modal(),
        ),
    );
    app.root_mut().push_child(
        Dialog::new(WidgetId::new(142), "Background", Rect::new(2, 2, 30, 8)).with_child(
            Button::new(background_button, "Button", CommandId::new(0x7141)),
        ),
    );
    app.root_mut().set_focus(background_button);
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent::alt('q'),
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .execute_modal_with_drivers(
            MessageBox::new(WidgetId::new(143), "Busy", MessageBoxOptions::OK_BUTTON),
            &mut input,
            &mut output,
        )
        .expect("interrupt terminates modal execution");

    assert_eq!(result, Some(interrupt));
    assert_eq!(app.root().modal_child(), None);
    assert_eq!(app.root().focused(), Some(background_button));
}

fn app_with_interrupt(command: CommandId) -> Application {
    Application::new("fvision", Rect::new(0, 0, 80, 25)).with_action_registry(
        ActionRegistry::new().with_action(
            CommandAction::new("Quit", command)
                .with_hotkey("Alt+Q", KeyEvent::alt('q'))
                .interrupts_modal(),
        ),
    )
}

fn modal_interrupt_input() -> MemoryInputDriver {
    MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent::alt('q'),
    )]))
}

#[test]
fn character_picker_layers_preserve_modal_interrupt_commands() {
    let interrupt = CommandId::new(0x7150);
    let mut app = app_with_interrupt(interrupt);
    let mut input = modal_interrupt_input();
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .special_char_dialog_with_drivers(
            SpecialCharDialog::new(WidgetId::new(150)),
            &mut input,
            &mut output,
        )
        .expect("character dialog is interrupted");
    assert!(matches!(
        result,
        SpecialCharDialogResult::Command { command, .. } if command == interrupt
    ));
    assert_eq!(app.root().modal_child(), None);

    let mut input = modal_interrupt_input();
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));
    let result = app
        .insert_special_character_with_drivers(
            SpecialCharDialog::new(WidgetId::new(151)),
            &mut input,
            &mut output,
        )
        .expect("character insertion helper is interrupted");
    assert!(matches!(
        result,
        InsertSpecialCharacterResult::Command { command, .. } if command == interrupt
    ));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn character_picker_can_be_interrupted_by_clicking_its_status_item() {
    let interrupt = CommandId::new(0x7151);
    let mut app = app_with_interrupt(interrupt);
    let status_def = app.action_registry().status_def(0, u16::MAX, [interrupt]);
    app.set_status_line(StatusLine::new().with_def(status_def));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 24),
        }),
        Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 24),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .insert_special_character_with_drivers(
            SpecialCharDialog::new(WidgetId::new(152)),
            &mut input,
            &mut output,
        )
        .expect("status item interrupts character picker");

    assert_eq!(result.command(), Some(interrupt));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn blocked_or_disabled_status_items_do_not_interrupt_character_picker() {
    for (command, interrupt, dynamically_disabled) in [
        (CommandId::new(0x7152), false, false),
        (CommandId::new(0x7153), true, true),
    ] {
        let mut action =
            CommandAction::new("Quit", command).with_hotkey("Alt+Q", KeyEvent::alt('q'));
        if interrupt {
            action = action.interrupts_modal();
        }
        let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25))
            .with_action_registry(ActionRegistry::new().with_action(action));
        let status_def = app.action_registry().status_def(0, u16::MAX, [command]);
        app.set_status_line(StatusLine::new().with_def(status_def));
        if dynamically_disabled {
            app.root_mut().disable_commands([command]);
        }
        let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(1, 24),
            }),
            Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(1, 24),
            }),
            key(KeyCode::Escape),
        ]));
        let mut output = MemoryOutputDriver::new(Size::new(80, 25));

        let result = app
            .insert_special_character_with_drivers(
                SpecialCharDialog::new(WidgetId::new(153)),
                &mut input,
                &mut output,
            )
            .expect("non-interrupting status click remains confined");

        assert_ne!(result.command(), Some(command));
        assert_eq!(app.root().modal_child(), None);
    }
}

#[test]
fn layered_modal_helpers_preserve_modal_interrupt_commands() {
    let _cwd_guard = lock_cwd();
    let interrupt = CommandId::new(0x7160);
    let mut app = app_with_interrupt(interrupt);

    let mut input = modal_interrupt_input();
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));
    let save_result = app
        .save_as_with_drivers("modal-interrupt.txt", 9, &mut input, &mut output)
        .expect("save-as helper is interrupted");
    assert_eq!(save_result.command(), Some(interrupt));
    assert_eq!(app.root().modal_child(), None);

    let original_directory = std::env::current_dir().expect("current directory");
    let mut input = modal_interrupt_input();
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));
    let select_result = app
        .select_dir_with_drivers(".", 10, &mut input, &mut output)
        .expect("select-directory helper is interrupted");
    assert_eq!(select_result.command(), Some(interrupt));
    assert_eq!(
        std::env::current_dir().expect("restored current directory"),
        original_directory
    );
    assert_eq!(app.root().modal_child(), None);

    app.root_mut().push_child(Window::new(
        WidgetId::new(160),
        "Window",
        Rect::new(2, 2, 20, 6),
    ));
    let mut input = modal_interrupt_input();
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));
    let window_result = app
        .window_list_with_drivers(&mut input, &mut output)
        .expect("window-list helper is interrupted");
    assert_eq!(window_result.command(), Some(interrupt));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn transactional_color_helper_restores_theme_before_returning_interrupt() {
    let interrupt = CommandId::new(0x7170);
    let mut app = app_with_interrupt(interrupt);
    let original_theme = Theme::dark();
    app.set_theme(original_theme);
    let mut input = modal_interrupt_input();
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .edit_colors_with_drivers(&mut input, &mut output)
        .expect("color helper is interrupted");

    assert_eq!(result.command(), Some(interrupt));
    assert_eq!(result.theme(), &original_theme);
    assert_eq!(app.root().theme(), &original_theme);
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn same_size_display_probe_does_not_recenter_existing_dialog() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut().push_child(Dialog::new(
        WidgetId::new(1),
        "Main",
        Rect::new(3, 2, 20, 6),
    ));

    app.set_display_size(Size::new(80, 25));

    assert!(rendered_dialog_origin(&app, Point::new(3, 2)));
}

#[test]
fn execute_modal_with_same_output_size_preserves_existing_dialog_position() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut().push_child(Dialog::new(
        WidgetId::new(10),
        "Main",
        Rect::new(3, 2, 20, 6),
    ));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .execute_modal_with_drivers(
            MessageBox::new(WidgetId::new(20), "Hi", MessageBoxOptions::OK_BUTTON),
            &mut input,
            &mut output,
        )
        .expect("modal message box executes");

    assert_eq!(result, Some(CommandId::OK));
    assert!(rendered_dialog_origin(&app, Point::new(3, 2)));
    assert!(output_has_frame_origin(&output, Point::new(20, 8)));
}

#[test]
fn form_dialog_with_drivers_returns_keyed_values() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let form = dialog("User")
        .id(WidgetId::new(100))
        .form()
        .keyed_field("name", "~N~ame", input())
        .keyed_field("city", "~C~ity", input().text("Berlin"))
        .buttons([button("~O~K").default(), button("~C~ancel").cancel()])
        .build();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key('A'),
        char_key('d'),
        char_key('a'),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic form executes");

    assert!(result.accepted());
    assert_eq!(result.command(), Some(CommandId::OK));
    assert_eq!(result.value("name"), Some("Ada"));
    assert_eq!(result.value("city"), Some("Berlin"));
    assert_eq!(result.values().fields().len(), 2);
}

#[test]
fn form_dialog_cancel_returns_current_values() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let form = dialog("User")
        .id(WidgetId::new(110))
        .form()
        .keyed_field("name", "~N~ame", input().text("Ada"))
        .build();
    let mut input =
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Escape)]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic form cancels");

    assert!(result.cancelled());
    assert_eq!(result.command(), Some(CommandId::CANCEL));
    assert_eq!(result.value("name"), Some("Ada"));
}

#[test]
fn form_dialog_result_reports_semantic_action_key() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let form = dialog("Actions")
        .id(WidgetId::new(115))
        .form()
        .button(button("~A~pply").default().action("apply"))
        .button(button("~C~ancel").cancel().action("cancel"))
        .build();
    let mut input =
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Enter)]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic action form executes");

    assert!(result.accepted());
    assert_eq!(result.command(), Some(CommandId::OK));
    assert_eq!(result.action_key(), Some("apply"));
    assert!(result.is_action("apply"));
    let action = result.action().expect("semantic action result");
    assert_eq!(action.key(), "apply");
    assert_eq!(action.label_value(), Some("~A~pply"));
    assert_eq!(action.command_value(), Some(CommandId::OK));
    assert_eq!(action.role_value(), Some(ButtonRole::Default));
}

#[test]
fn form_dialog_result_updates_bound_state_when_accepted() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut state = FormState::from_pairs([("name", "Ada")]);
    let form = dialog("User")
        .id(WidgetId::new(120))
        .form()
        .bound_field("name", "~N~ame", input(), &state)
        .build();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key('G'),
        char_key('r'),
        char_key('a'),
        char_key('c'),
        char_key('e'),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic form executes");

    assert!(result.apply_accepted_to_state(&mut state));
    assert_eq!(state.get("name"), Some("Grace"));
}

#[test]
fn form_dialog_checkbox_field_returns_boolean_value() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let form = dialog("Settings")
        .id(WidgetId::new(130))
        .form()
        .checkbox_field("logs", "~L~ogs", checkbox(false))
        .build();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key(' '),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic checkbox form executes");

    assert!(result.accepted());
    assert_eq!(result.value_bool("logs"), Some(true));
}

#[test]
fn form_dialog_choice_field_returns_selected_index() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let form = dialog("Settings")
        .id(WidgetId::new(140))
        .form()
        .choice_field(
            "theme",
            "~T~heme",
            choice(["~L~ight", "~D~ark"]).selected(0),
        )
        .build();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        key(KeyCode::Down),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic choice form executes");

    assert!(result.accepted());
    assert_eq!(result.value_usize("theme").expect("theme parses"), Some(1));
}

#[test]
fn form_dialog_select_field_returns_selected_index() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let form = dialog("Settings")
        .id(WidgetId::new(150))
        .form()
        .select_field("theme", "~T~heme", select(["Light", "Dark"]).selected(0))
        .build();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        key(KeyCode::Down),
        key(KeyCode::Down),
        key(KeyCode::Enter),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_dialog_with_drivers(form, &mut input, &mut output)
        .expect("semantic select form executes");

    assert!(result.accepted());
    assert_eq!(result.value_usize("theme").expect("theme parses"), Some(1));
}

#[test]
fn form_spec_with_drivers_validates_builds_and_executes_spec() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let spec = crate::form_spec! {
        title: "Settings",
        id: WidgetId::new(160),
        fields: {
            text name: "~N~ame" = "";
            checkbox logs: "~L~ogs" = false;
        },
        actions: {
            default apply: "~A~pply";
            cancel cancel: "~C~ancel";
        },
    };
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key('A'),
        char_key('d'),
        char_key('a'),
        key(KeyCode::Tab),
        char_key(' '),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_spec_with_drivers(spec, &mut input, &mut output)
        .expect("semantic form spec executes");

    assert!(result.accepted());
    assert_eq!(result.action_key(), Some("apply"));
    assert_eq!(result.value("name"), Some("Ada"));
    assert_eq!(result.value_bool("logs"), Some(true));
}

#[test]
fn form_spec_with_drivers_rejects_invalid_spec_before_modal_execution() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let spec = crate::form_spec! {
        title: "Bad",
        id: WidgetId::new(165),
        fields: {
            select theme: "~T~heme" = ["Light"], selected(2);
        },
    };
    let mut input =
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Enter)]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let error = app
        .form_spec_with_drivers(spec, &mut input, &mut output)
        .expect_err("invalid spec is rejected");

    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(output.render_count(), 0);
}

#[test]
fn render_with_output_leaves_mouse_position_out_of_normal_outputs() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 12, 5));
    app.last_mouse_position = Some(Point::new(2, 2));
    let mut output = MemoryOutputDriver::new(Size::new(12, 5));

    app.render_with_output(&mut output)
        .expect("application renders");

    assert_ne!(
        output.surface().unwrap().get(2, 2).unwrap().style,
        software_mouse_cursor_style()
    );
}

#[test]
fn render_with_output_overlays_software_mouse_cursor_for_console_outputs() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 12, 5));
    app.last_mouse_position = Some(Point::new(2, 2));
    let mut output = MemoryOutputDriver::new(Size::new(12, 5));
    output.set_software_mouse_cursor(true);

    app.render_with_output(&mut output)
        .expect("application renders");

    assert_eq!(
        output.surface().unwrap().get(2, 2).unwrap().style,
        software_mouse_cursor_style()
    );
}

#[test]
fn push_ui_spec_builds_widgets_into_application_root() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let spec = crate::declarative::ui().form(crate::form_spec! {
        title: "User",
        id: WidgetId::new(190),
        fields: {
            text name: "~N~ame" = "Ada";
        },
        actions: {
            default ok: "~O~K";
        },
    });
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.push_ui_spec(spec).expect("UI spec pushes into root");
    app.render_with_output(&mut output)
        .expect("pushed UI renders");

    assert!(output_contains(&output, "User"));
    assert!(output_contains(&output, "Ada"));
}

#[test]
fn push_ui_text_mounts_only_canonical_fvui_source() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));
    let source = r#"
        fvui 1;
        ui {
            Window shell {
                title: "Portable";
                Column body { Text message { text: "Canonical FVUI"; } }
            }
        }
    "#;
    let empty = app.root().render();

    app.push_ui_text(source).expect("canonical source mounts");
    app.render_with_output(&mut output)
        .expect("canonical source renders");

    assert_ne!(app.root().render(), empty);

    let before = app.root().render();
    let error = app
        .push_ui_text("ui { Text old { text: \"headerless\"; } }")
        .expect_err("headerless compatibility grammar is rejected");
    assert_eq!(error.kind(), io::ErrorKind::Other);
    assert_eq!(app.root().render(), before);
}

#[test]
fn push_ui_file_loads_canonical_fvui_source() {
    let path = unique_test_path("canonical-fvui");
    fs::write(
        &path,
        r#"fvui 1; ui { Window shell { Column body { Text value { text: "From file"; } } } }"#,
    )
    .expect("write canonical source");
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));
    let empty = app.root().render();

    app.push_ui_file(&path).expect("canonical file mounts");
    app.render_with_output(&mut output)
        .expect("canonical file renders");

    assert_ne!(app.root().render(), empty);
    let _ = fs::remove_file(path);
}

#[test]
fn push_ui_spec_with_state_binds_initial_values_into_application_root() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let state = FormState::from_pairs([("name", "Grace")]);
    let spec = crate::declarative::ui().form(crate::form_spec! {
        title: "User",
        id: WidgetId::new(191),
        fields: {
            text name: "~N~ame" = "Ada";
        },
        actions: {
            default ok: "~O~K";
        },
    });
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.push_ui_spec_with_state(spec, &state)
        .expect("state-bound UI spec pushes into root");
    app.render_with_output(&mut output)
        .expect("pushed UI renders");

    assert!(output_contains(&output, "User"));
    assert!(output_contains(&output, "Grace"));
    assert!(!output_contains(&output, "Ada"));
}

#[test]
fn push_ui_spec_checked_with_state_rejects_invalid_state_before_mutating_root() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let invalid_state = FormState::from_pairs([("name", "Grace Hopper")]);
    let spec = crate::declarative::ui().form(crate::form_spec! {
        title: "User",
        id: WidgetId::new(192),
        fields: {
            text name: "~N~ame" = "Ada", required, max_len(5);
        },
        actions: {
            default ok: "~O~K";
        },
    });
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let error = app
        .push_ui_spec_checked_with_state(spec, &invalid_state)
        .expect_err("invalid state is rejected");
    app.render_with_output(&mut output)
        .expect("empty root renders");

    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(!output_contains(&output, "User"));
    assert!(!output_contains(&output, "Grace"));
}

#[test]
fn push_ui_request_checked_state_rejects_invalid_values_before_mutating_root() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let invalid_state = FormState::from_pairs([("name", "Grace Hopper")]);
    let spec = crate::declarative::ui().form(crate::form_spec! {
        title: "User",
        id: WidgetId::new(193),
        fields: {
            text name: "~N~ame" = "Ada", required, max_len(5);
        },
        actions: {
            default ok: "~O~K";
        },
    });
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let error = app
        .push_ui(UiSource::spec(spec).with_checked_state(&invalid_state))
        .expect_err("invalid state is rejected");
    app.render_with_output(&mut output)
        .expect("empty root renders");

    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(!output_contains(&output, "User"));
    assert!(!output_contains(&output, "Grace"));
}

#[test]
fn form_spec_with_state_commits_accepted_values_to_state() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut state = FormState::from_pairs([("name", "Ada"), ("city", "Berlin")]);
    let spec = crate::form_spec! {
        title: "User",
        id: WidgetId::new(170),
        fields: {
            text name: "~N~ame" = "";
            text city: "~C~ity" = "";
        },
        actions: {
            default ok: "~O~K";
            cancel cancel: "~C~ancel";
        },
    };
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key('G'),
        char_key('r'),
        char_key('a'),
        char_key('c'),
        char_key('e'),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_spec_with_state_and_drivers(spec, &mut state, &mut input, &mut output)
        .expect("stateful spec executes");

    assert!(result.accepted());
    assert_eq!(result.action_key(), Some("ok"));
    assert_eq!(state.get("name"), Some("Grace"));
    assert_eq!(state.get("city"), Some("Berlin"));
}

#[test]
fn form_spec_with_state_leaves_state_unchanged_when_cancelled() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut state = FormState::from_pairs([("name", "Ada")]);
    let spec = crate::form_spec! {
        title: "User",
        id: WidgetId::new(175),
        fields: {
            text name: "~N~ame" = "";
        },
    };
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key('G'),
        key(KeyCode::Escape),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_spec_with_state_and_drivers(spec, &mut state, &mut input, &mut output)
        .expect("stateful spec cancels");

    assert!(result.cancelled());
    assert_eq!(result.value("name"), Some("G"));
    assert_eq!(state.get("name"), Some("Ada"));
}

#[test]
fn form_spec_with_data_commits_accepted_values_to_app_data() {
    #[derive(Debug, PartialEq, Eq)]
    struct UserProfile {
        name: String,
    }

    impl FormData for UserProfile {
        type Error = FormDataError;

        fn to_form_state(&self) -> FormState {
            FormState::from_pairs([("name", self.name.as_str())])
        }

        fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
            self.name = state
                .get("name")
                .ok_or_else(|| FormDataError::missing_key("name"))?
                .to_string();
            Ok(())
        }
    }

    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut profile = UserProfile {
        name: "Ada".to_string(),
    };
    let spec = crate::form_spec! {
        title: "User",
        id: WidgetId::new(180),
        fields: {
            text name: "~N~ame" = "";
        },
        actions: {
            default ok: "~O~K";
            cancel cancel: "~C~ancel";
        },
    };
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        char_key('G'),
        char_key('r'),
        char_key('a'),
        char_key('c'),
        char_key('e'),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .form_spec_with_data_and_drivers(spec, &mut profile, &mut input, &mut output)
        .expect("data-backed spec executes");

    assert!(result.accepted());
    assert_eq!(result.action_key(), Some("ok"));
    assert_eq!(
        profile,
        UserProfile {
            name: "Grace".to_string()
        }
    );
}

#[test]
fn render_with_output_uses_supplied_driver() {
    let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.render_with_output(&mut output)
        .expect("rendering through test driver succeeds");

    assert_eq!(output.render_count(), 1);
}

#[test]
fn render_with_driver_uses_combined_host_output() {
    let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut driver = MemoryDriver::new(
        MemoryInputDriver::default(),
        MemoryOutputDriver::new(Size::new(80, 25)),
    );

    app.render_with_driver(&mut driver)
        .expect("rendering through combined test host succeeds");

    assert_eq!(driver.output().render_count(), 1);
}

#[derive(Debug)]
struct BlockingOnlyInputDriver {
    events: std::collections::VecDeque<Event>,
}

impl BlockingOnlyInputDriver {
    fn new(events: impl Into<std::collections::VecDeque<Event>>) -> Self {
        Self {
            events: events.into(),
        }
    }
}

impl InputDriver for BlockingOnlyInputDriver {
    fn read_event(&mut self) -> io::Result<Event> {
        self.events.pop_front().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "blocking input queue is empty",
            )
        })
    }
}

#[derive(Debug)]
struct QuietResizeInputDriver {
    blocking_events: std::collections::VecDeque<Event>,
    timeout_count: usize,
    last_timeout: Option<Duration>,
}

impl QuietResizeInputDriver {
    fn new(events: impl Into<std::collections::VecDeque<Event>>) -> Self {
        Self {
            blocking_events: events.into(),
            timeout_count: 0,
            last_timeout: None,
        }
    }
}

impl InputDriver for QuietResizeInputDriver {
    fn read_event(&mut self) -> io::Result<Event> {
        self.blocking_events.pop_front().ok_or_else(|| {
            io::Error::new(io::ErrorKind::UnexpectedEof, "quiet input queue is empty")
        })
    }

    fn supports_event_timeout(&self) -> bool {
        true
    }

    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        self.timeout_count += 1;
        self.last_timeout = Some(timeout);
        Ok(None)
    }
}

#[derive(Debug)]
struct TrackingTimedInputDriver {
    events: std::collections::VecDeque<Event>,
    timeouts: Vec<Duration>,
}

impl TrackingTimedInputDriver {
    fn new(events: impl Into<std::collections::VecDeque<Event>>) -> Self {
        Self {
            events: events.into(),
            timeouts: Vec::new(),
        }
    }
}

impl InputDriver for TrackingTimedInputDriver {
    fn read_event(&mut self) -> io::Result<Event> {
        self.events.pop_front().ok_or_else(|| {
            io::Error::new(io::ErrorKind::UnexpectedEof, "timed input queue is empty")
        })
    }

    fn supports_event_timeout(&self) -> bool {
        true
    }

    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        self.timeouts.push(timeout);
        Ok(self.events.pop_front())
    }
}

#[derive(Debug)]
struct NonBlankingOutputDriver {
    size: Size,
    render_count: usize,
}

impl NonBlankingOutputDriver {
    const fn new(size: Size) -> Self {
        Self {
            size,
            render_count: 0,
        }
    }
}

impl OutputDriver for NonBlankingOutputDriver {
    fn size(&mut self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn render(
        &mut self,
        _surface: &crate::core::Surface,
        _cursor_position: Option<Point>,
    ) -> io::Result<()> {
        self.render_count += 1;
        Ok(())
    }
}

#[derive(Debug, Default)]
struct RowOrientedOutputDriver {
    row_widths: Vec<usize>,
}

impl OutputDriver for RowOrientedOutputDriver {
    fn size(&mut self) -> io::Result<Size> {
        Ok(Size::default())
    }

    fn render(
        &mut self,
        surface: &crate::core::Surface,
        _cursor_position: Option<Point>,
    ) -> io::Result<()> {
        self.row_widths = surface.rows().map(<[crate::core::Cell]>::len).collect();
        Ok(())
    }
}

#[test]
fn row_oriented_custom_output_accepts_every_empty_axis_surface() {
    for (size, expected) in [
        (Size::new(0, 4), vec![0, 0, 0, 0]),
        (Size::new(4, 0), Vec::new()),
        (Size::new(0, 0), Vec::new()),
    ] {
        let mut output = RowOrientedOutputDriver::default();
        output
            .render(&crate::core::Surface::new(size), None)
            .expect("custom row output accepts empty axes");
        assert_eq!(output.row_widths, expected);
    }
}

#[test]
fn empty_initial_output_size_keeps_authored_application_bounds() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent::plain(KeyCode::Char('q')),
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(0, 5));

    app.run_with_drivers(&mut input, &mut output)
        .expect("empty startup probe remains usable");

    assert_eq!(app.bounds().size, Size::new(80, 25));
    assert_eq!(
        output.surface().map(crate::core::Surface::size),
        Some(Size::new(80, 25))
    );
}

#[test]
fn standalone_empty_resize_preserves_bounds_mouse_and_output_state() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.last_mouse_position = Some(Point::new(12, 7));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(0, 30)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.run_with_drivers(&mut input, &mut output)
        .expect("empty resize is ignored");

    assert_eq!(app.bounds().size, Size::new(80, 25));
    assert_eq!(app.last_mouse_position, Some(Point::new(12, 7)));
    assert_eq!(output.resize_blank_count(), 0);
    assert_eq!(
        output.surface().map(crate::core::Surface::size),
        Some(Size::new(80, 25))
    );
}

#[test]
fn immediate_resize_path_skips_empty_size_and_applies_next_valid_size() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = BlockingOnlyInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(90, 0)),
        Event::Resize(Size::new(90, 30)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.run_with_drivers(&mut input, &mut output)
        .expect("immediate resize path skips empty geometry");

    assert_eq!(app.bounds().size, Size::new(90, 30));
    assert_eq!(output.resize_blank_count(), 0);
    assert_eq!(
        output.surface().map(crate::core::Surface::size),
        Some(Size::new(90, 30))
    );
}

#[test]
fn empty_resize_inside_timed_burst_keeps_latest_valid_size() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = TrackingTimedInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(92, 28)),
        Event::Resize(Size::new(0, 28)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.run_with_drivers(&mut input, &mut output)
        .expect("timed resize ignores empty intermediate size");

    assert_eq!(app.bounds().size, Size::new(92, 28));
    assert_eq!(input.timeouts.len(), 2);
    assert!(input.timeouts.iter().all(
        |timeout| *timeout <= RESIZE_QUIET_PERIOD && *timeout >= Duration::from_millis(99)
    ));
    assert_eq!(output.resize_blank_count(), 1);
    assert_eq!(
        output.surface().map(crate::core::Surface::size),
        Some(Size::new(92, 28))
    );
}

#[test]
fn timed_driver_coalesces_mixed_resize_burst_before_non_resize_event() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(90, 25)),
        Event::Resize(Size::new(90, 30)),
        Event::Resize(Size::new(100, 32)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.run_with_drivers(&mut input, &mut output)
        .expect("coalesced resize run succeeds");

    assert_eq!(app.bounds().size, Size::new(100, 32));
    assert_eq!(output.render_count(), 2);
    assert_eq!(output.resize_blank_count(), 3);
    assert_eq!(
        output.surface().map(crate::core::Surface::size),
        Some(Size::new(100, 32))
    );
}

#[test]
fn empty_pending_queue_presents_horizontal_resize_before_next_blocking_event() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = QuietResizeInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(100, 25)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    app.run_with_drivers(&mut input, &mut output)
        .expect("quiet resize run succeeds");

    assert_eq!(input.timeout_count, 1);
    assert!(input.last_timeout.is_some_and(
        |timeout| timeout <= RESIZE_QUIET_PERIOD && timeout >= Duration::from_millis(99)
    ));
    assert_eq!(app.bounds().size, Size::new(100, 25));
    assert_eq!(output.render_count(), 2);
    assert_eq!(output.resize_blank_count(), 1);
}

#[test]
fn timed_driver_preserves_command_that_interrupts_resize_burst() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(96, 25)),
        Event::Resize(Size::new(96, 31)),
        Event::Command(CommandId::OK),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let command = app
        .run_until_command_with_drivers(&mut input, &mut output)
        .expect("modal-style command loop succeeds");

    assert_eq!(command, Some(CommandId::OK));
    assert_eq!(app.bounds().size, Size::new(96, 31));
    assert_eq!(output.render_count(), 2);
}

#[test]
fn driver_without_timed_polling_keeps_immediate_resize_frames() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = BlockingOnlyInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(90, 25)),
        Event::Resize(Size::new(90, 30)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    assert!(!input.supports_event_timeout());
    app.run_with_drivers(&mut input, &mut output)
        .expect("immediate fallback run succeeds");

    assert_eq!(app.bounds().size, Size::new(90, 30));
    assert_eq!(output.render_count(), 3);
}

#[test]
fn output_without_resize_blanking_keeps_immediate_resize_frames() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(90, 25)),
        Event::Resize(Size::new(90, 30)),
        Event::Key(KeyEvent::plain(KeyCode::Char('q'))),
    ]));
    let mut output = NonBlankingOutputDriver::new(Size::new(80, 25));

    app.run_with_drivers(&mut input, &mut output)
        .expect("non-blanking output fallback succeeds");

    assert_eq!(app.bounds().size, Size::new(90, 30));
    assert_eq!(output.render_count, 3);
}

#[test]
fn run_with_drivers_enters_and_exits_both_drivers() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Resize(Size::new(100, 30)),
        Event::Key(KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(90, 28));

    app.run_with_drivers(&mut input, &mut output)
        .expect("driver-backed run succeeds");

    assert_eq!(input.enter_count(), 1);
    assert_eq!(input.exit_count(), 1);
    assert_eq!(output.enter_count(), 1);
    assert_eq!(output.finish_count(), 1);
    assert_eq!(output.exit_count(), 1);
    assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
    assert!(output.render_count() >= 1);
}

#[test]
fn run_with_driver_enters_and_exits_combined_host() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut driver = MemoryDriver::new(
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![
            Event::Resize(Size::new(100, 30)),
            Event::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            }),
        ])),
        MemoryOutputDriver::new(Size::new(90, 28)),
    );

    app.run_with_driver(&mut driver)
        .expect("combined driver-backed run succeeds");

    assert_eq!(driver.input().enter_count(), 1);
    assert_eq!(driver.input().exit_count(), 1);
    assert_eq!(driver.output().enter_count(), 1);
    assert_eq!(driver.output().finish_count(), 1);
    assert_eq!(driver.output().exit_count(), 1);
    assert_eq!(app.bounds(), Rect::new(0, 0, 100, 30));
    assert!(driver.output().render_count() >= 1);
}

#[test]
fn run_until_command_with_drivers_returns_bubbled_command_and_cleans_up() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(0x6001);
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Command(
        command,
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(82, 26));

    let result = app
        .run_until_command_with_drivers(&mut input, &mut output)
        .expect("command loop returns bubbled command");

    assert_eq!(result, Some(command));
    assert_eq!(app.bounds(), Rect::new(0, 0, 82, 26));
    assert_eq!(input.enter_count(), 1);
    assert_eq!(input.exit_count(), 1);
    assert_eq!(output.enter_count(), 1);
    assert_eq!(output.finish_count(), 1);
    assert_eq!(output.exit_count(), 1);
    assert!(output.render_count() >= 1);
}

#[test]
fn run_command_loop_reuses_session_across_commands_until_callback_stops() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let first = CommandId::new(0x6002);
    let second = CommandId::new(0x6003);
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Command(first),
        Event::Command(second),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(84, 27));
    let mut seen = Vec::new();

    app.run_command_loop_with_drivers(&mut input, &mut output, |app, command, input, output| {
        seen.push(command);
        assert_eq!(app.bounds(), Rect::new(0, 0, 84, 27));
        assert_eq!(input.enter_count(), 1);
        assert_eq!(output.enter_count(), 1);
        Ok(command != second)
    })
    .expect("persistent command loop exits when callback stops it");

    assert_eq!(seen, vec![first, second]);
    assert_eq!(input.enter_count(), 1);
    assert_eq!(input.exit_count(), 1);
    assert_eq!(output.enter_count(), 1);
    assert_eq!(output.finish_count(), 1);
    assert_eq!(output.exit_count(), 1);
    assert!(output.render_count() >= 2);
}

#[test]
fn run_command_loop_with_driver_uses_combined_host_and_callback_result() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(0x6004);
    let mut driver = MemoryDriver::new(
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Command(
            command,
        )])),
        MemoryOutputDriver::new(Size::new(86, 28)),
    );
    let mut seen = None;

    app.run_command_loop_with_driver(&mut driver, |_app, command, input, output| {
        seen = Some(command);
        assert!(input.read_event_timeout(Duration::ZERO)?.is_none());
        assert_eq!(output.size()?, Size::new(86, 28));
        Ok(false)
    })
    .expect("combined host command loop exits when callback stops it");

    assert_eq!(seen, Some(command));
    assert_eq!(driver.input().enter_count(), 1);
    assert_eq!(driver.input().exit_count(), 1);
    assert_eq!(driver.output().enter_count(), 1);
    assert_eq!(driver.output().finish_count(), 1);
    assert_eq!(driver.output().exit_count(), 1);
}

#[test]
fn clock_views_enable_periodic_redraws() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    assert_eq!(periodic_redraw_timeout(app.root()), None);

    app.root_mut().push_child(ClockView::with_bounds(
        WidgetId::new(1),
        Rect::new(0, 0, 8, 1),
    ));

    assert!(periodic_redraw_timeout(app.root()).is_some());
}

#[test]
fn menu_bar_clock_enables_periodic_redraws() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.set_menu_bar(MenuBar::new(vec![]).with_show_clock(true));

    assert!(periodic_redraw_timeout(app.root()).is_some());
}

#[test]
fn expired_timed_dialog_cancels_immediately() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .execute_modal_with_drivers(
            TimedDialog::with_deadline(WidgetId::new(99), "Timed", UNIX_EPOCH),
            &mut input,
            &mut output,
        )
        .expect("expired timed dialog executes");

    assert_eq!(result, Some(CommandId::CANCEL));
}

#[test]
fn execute_modal_with_drivers_restores_non_modal_tree_after_completion() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .execute_modal_with_drivers(
            MessageBox::new(WidgetId::new(1), "Hi", MessageBoxOptions::OK_BUTTON),
            &mut input,
            &mut output,
        )
        .expect("modal message box executes");

    assert_eq!(result, Some(CommandId::OK));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn execute_modal_rejects_nested_modal_without_entering_drivers() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    assert!(app.root_mut().begin_modal(
        MessageBox::new(WidgetId::new(1), "Busy", MessageBoxOptions::OK_BUTTON).into()
    ));
    let mut input =
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Enter)]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let error = app
        .execute_modal_with_drivers(
            MessageBox::new(WidgetId::new(2), "Nested", MessageBoxOptions::OK_BUTTON),
            &mut input,
            &mut output,
        )
        .expect_err("second modal should be rejected before driver entry");

    assert_eq!(error.kind(), io::ErrorKind::Other);
    assert_eq!(app.root().modal_child(), Some(WidgetId::new(1)));
    assert_eq!(input.enter_count(), 0);
    assert_eq!(output.enter_count(), 0);
    assert_eq!(output.finish_count(), 0);
}

#[test]
fn input_box_cancel_returns_current_text_and_cleans_up_modal() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input =
        MemoryInputDriver::new(std::collections::VecDeque::from(vec![key(KeyCode::Escape)]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .input_box_with_drivers(
            InputBox::new(WidgetId::new(20), "Name", "~N~ame", 32).with_text("Ada"),
            &mut input,
            &mut output,
        )
        .expect("input box cancel returns typed result");

    assert_eq!(result, InputBoxResult::Cancel("Ada".to_string()));
    assert_eq!(app.root().modal_child(), None);
    assert_eq!(input.enter_count(), 1);
    assert_eq!(input.exit_count(), 1);
    assert_eq!(output.finish_count(), 1);
}

#[test]
fn save_as_returns_true_for_new_path() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let path = unique_test_path("save-as-new");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .save_as_with_drivers(
            path.to_string_lossy().to_string(),
            9,
            &mut input,
            &mut output,
        )
        .expect("save_as succeeds");

    assert_eq!(result, SaveAsResult::Saved(normalized_expected_path(&path)));
}

#[test]
fn save_as_returns_full_resolved_path_for_relative_name() {
    let _cwd_guard = lock_cwd();
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let directory = unique_test_directory("save-as-relative");
    let old_directory = std::env::current_dir().expect("current dir");
    std::env::set_current_dir(&directory).expect("switch into dialog directory");

    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .save_as_with_drivers("demo.txt", 9, &mut input, &mut output)
        .expect("save_as succeeds");

    let expected_result_path = directory
        .canonicalize()
        .unwrap_or_else(|_| directory.clone())
        .join("demo.txt")
        .display()
        .to_string();

    let _ = std::env::set_current_dir(&old_directory);
    let _ = fs::remove_dir_all(&directory);

    assert_eq!(result, SaveAsResult::Saved(expected_result_path));
}

#[test]
fn save_as_helper_accepts_translated_dialog_captions() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let path = unique_test_path("save-as-translated");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .save_as_with_drivers_and_captions(
            path.to_string_lossy().to_string(),
            9,
            SaveAsCaptions::default()
                .with_dialog_title("Speichern unter")
                .with_file_name_label("Datei~n~ame")
                .with_file_dialog(
                    FileDialogCaptions::default()
                        .with_ok("~S~peichern")
                        .with_help("~H~ilfe"),
                ),
            &mut input,
            &mut output,
        )
        .expect("save_as succeeds");

    assert_eq!(result, SaveAsResult::Saved(normalized_expected_path(&path)));
    assert!(output_contains(&output, "Speichern unter"));
    assert!(output_contains(&output, "Dateiname"));
    assert!(output_contains(&output, "Speichern"));
}

#[test]
fn file_dialog_ok_button_returns_selected_path() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let path = unique_test_path("file-dialog-ok");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .file_dialog_with_drivers(
            FileDialog::new(
                WidgetId::new(700),
                "*",
                "Open",
                "~N~ame",
                FileDialogOptions::OK_BUTTON,
                9,
            )
            .with_file_name_text(path.to_string_lossy().to_string()),
            &mut input,
            &mut output,
        )
        .expect("file_dialog succeeds");

    assert_eq!(
        result,
        FileDialogResult::Open(normalized_expected_path(&path))
    );
}

#[test]
fn edit_colors_cancel_restores_original_theme_and_clears_modal() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let original = *app.root().theme();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .edit_colors_with_drivers(&mut input, &mut output)
        .expect("edit_colors succeeds");

    assert_eq!(result, EditColorsResult::Cancel(original));
    assert_eq!(app.root().theme(), &original);
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn edit_colors_ok_keeps_modal_result_theme_and_clears_modal() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let original = *app.root().theme();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .edit_colors_with_drivers(&mut input, &mut output)
        .expect("edit_colors succeeds");

    assert_eq!(result, EditColorsResult::Accepted(original));
    assert_eq!(app.root().theme(), &original);
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn edit_colors_allows_dark_theme_mode() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let original = Theme::dark();
    app.set_theme(original);
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .edit_colors_with_drivers(&mut input, &mut output)
        .expect("edit_colors should allow dark mode");

    assert_eq!(result, EditColorsResult::Cancel(original));
    assert_eq!(app.root().theme(), &original);
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn edit_colors_rejects_non_color_theme_modes() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.set_theme(Theme::monochrome());
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let error = app
        .edit_colors_with_drivers(&mut input, &mut output)
        .expect_err("edit_colors should reject monochrome mode");

    assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    assert_eq!(app.root().modal_child(), None);
    assert_eq!(app.root().theme().mode, ThemeMode::Monochrome);
}

#[test]
fn color_dialog_allows_dark_theme_mode() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let theme = Theme::dark();
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .color_dialog_with_drivers(
            ColorDialog::new(WidgetId::new(999), theme),
            &mut input,
            &mut output,
        )
        .expect("color_dialog should allow dark mode");

    assert_eq!(result, ColorDialogResult::Cancel(theme));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn color_dialog_rejects_non_color_theme_modes() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let error = app
        .color_dialog_with_drivers(
            ColorDialog::new(WidgetId::new(999), Theme::monochrome()),
            &mut input,
            &mut output,
        )
        .expect_err("color_dialog should reject monochrome mode");

    assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn list_dialog_returns_items_and_selection() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .list_dialog_with_drivers(
            ListDialog::new(
                WidgetId::new(705),
                "List",
                "~I~tems",
                ["Alpha", "Beta"],
                ListDialogOptions::NEW_EDIT_DELETE,
            ),
            &mut input,
            &mut output,
        )
        .expect("list_dialog succeeds");

    assert_eq!(
        result,
        ListDialogResult::Ok(ListDialogState {
            items: vec!["Alpha".to_string(), "Beta".to_string()],
            selected: Some(0),
        })
    );
}

#[test]
fn window_list_selects_and_activates_window() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut()
        .push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 20, 6)));
    app.root_mut().push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(25, 1, 20, 6),
    ));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .window_list_with_drivers(&mut input, &mut output)
        .expect("window list succeeds");

    assert_eq!(
        result,
        WindowListResult::Selected(WindowListEntry {
            id: WidgetId::new(2),
            title: "Two".to_string(),
            hidden: false,
        })
    );
    assert_eq!(app.root().focused(), Some(WidgetId::new(2)));
}

#[test]
fn window_list_marks_and_restores_hidden_windows() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut()
        .push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 20, 6)));
    app.root_mut().push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(25, 1, 20, 6),
    ));
    app.root_mut().set_focus(WidgetId::new(1));
    let _ = app
        .root_mut()
        .handle_event(&Event::Command(CommandId::HIDE));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .window_list_with_drivers_and_captions(
            &mut input,
            &mut output,
            WindowListCaptions::default().with_hidden_marker(" <hidden>"),
        )
        .expect("window list succeeds");

    let frame_text = output
        .surface()
        .expect("window list should render")
        .rows()
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(frame_text.contains("One <hidden>"));
    assert_eq!(
        result,
        WindowListResult::Selected(WindowListEntry {
            id: WidgetId::new(1),
            title: "One".to_string(),
            hidden: true,
        })
    );
    assert_eq!(app.root().focused(), Some(WidgetId::new(1)));
}

#[test]
fn window_list_returns_no_windows_without_modal() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::new());
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .window_list_with_drivers(&mut input, &mut output)
        .expect("window list succeeds");

    assert_eq!(result, WindowListResult::NoWindows);
    assert_eq!(app.root().modal_child(), None);
    assert_eq!(output.render_count(), 0);
}

#[test]
fn command_palette_returns_selected_command_on_enter() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .command_palette_with_drivers(
            CommandPalette::new(
                WidgetId::new(708),
                "Commands",
                [
                    CommandPaletteEntry::new("Open", CommandId::new(900)),
                    CommandPaletteEntry::new("Save", CommandId::new(901)),
                ],
            ),
            &mut input,
            &mut output,
        )
        .expect("command_palette succeeds");

    assert_eq!(result, CommandPaletteResult::Selected(CommandId::new(900)));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn command_palette_filters_out_disabled_commands_automatically() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut().disable_commands([CommandId::new(900)]);
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .command_palette_with_drivers(
            CommandPalette::new(
                WidgetId::new(709),
                "Commands",
                [
                    CommandPaletteEntry::new("Open", CommandId::new(900)),
                    CommandPaletteEntry::new("Save", CommandId::new(901)),
                ],
            ),
            &mut input,
            &mut output,
        )
        .expect("command_palette succeeds");

    assert_eq!(result, CommandPaletteResult::Selected(CommandId::new(901)));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn command_palette_filters_window_commands_from_current_root_state() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut().push_child(Window::new(
        WidgetId::new(1),
        "Hidden",
        Rect::new(1, 1, 20, 6),
    ));
    app.root_mut().set_focus(WidgetId::new(1));
    let _ = app
        .root_mut()
        .handle_event(&Event::Command(CommandId::HIDE));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .command_palette_with_drivers(
            CommandPalette::new(
                WidgetId::new(710),
                "Commands",
                [
                    CommandPaletteEntry::new("Tile Windows", CommandId::TILE),
                    CommandPaletteEntry::new("Window List", CommandId::WINDOW_LIST),
                ],
            ),
            &mut input,
            &mut output,
        )
        .expect("command_palette succeeds");

    assert_eq!(
        result,
        CommandPaletteResult::Selected(CommandId::WINDOW_LIST)
    );
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn command_palette_from_surfaces_uses_installed_menu_commands() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(950);
    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        1,
        vec![MenuItem::new("~O~pen", command, 2)],
    )]));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .command_palette_with_drivers(
            app.command_palette_from_surfaces(WidgetId::new(711), "Commands"),
            &mut input,
            &mut output,
        )
        .expect("command_palette succeeds");

    assert_eq!(result, CommandPaletteResult::Selected(command));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn dispatch_command_palette_dispatches_root_consumed_commands() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    app.root_mut()
        .push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 20, 6)));
    app.root_mut().set_focus(WidgetId::new(1));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .dispatch_command_palette_with_drivers(
            CommandPalette::new(
                WidgetId::new(712),
                "Commands",
                [CommandPaletteEntry::new("Hide", CommandId::HIDE)],
            ),
            &mut input,
            &mut output,
        )
        .expect("command_palette dispatch succeeds");

    assert_eq!(
        result,
        CommandPaletteDispatchResult::Dispatched(CommandId::HIDE)
    );
    assert!(!app.root().is_command_enabled(CommandId::HIDE));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn dispatch_command_palette_reports_bubbled_commands() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(951);
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .dispatch_command_palette_with_drivers(
            CommandPalette::new(
                WidgetId::new(713),
                "Commands",
                [CommandPaletteEntry::new("App Command", command)],
            ),
            &mut input,
            &mut output,
        )
        .expect("command_palette dispatch succeeds");

    assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn dispatch_command_palette_from_surfaces_reports_bubbled_menu_commands() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(952);
    app.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        1,
        vec![MenuItem::new("~O~pen", command, 2)],
    )]));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .dispatch_command_palette_from_surfaces_with_drivers(
            WidgetId::new(714),
            "Commands",
            &mut input,
            &mut output,
        )
        .expect("command_palette dispatch succeeds");

    assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn command_palette_from_actions_uses_registry_metadata() {
    let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(953);
    let actions = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", command)
            .with_full_label_path(["File", "Samples"])
            .with_hotkey_label("Alt+B")
            .with_keyword("dialog"),
    );

    let palette = app.command_palette_from_actions_with_options(
        WidgetId::new(715),
        "Commands",
        &actions,
        CommandPaletteOptions::default().with_full_command_path(true),
    );

    assert_eq!(palette.selected_command(), Some(command));
    let entries = app.command_palette_entries_from_actions(&actions);
    assert_eq!(
        entries[0].full_label(),
        Some("File / Samples / Message Box")
    );
    assert_eq!(entries[0].hotkey_label(), Some("Alt+B"));
}

#[test]
fn command_palette_request_from_actions_uses_registry_metadata_and_options() {
    let app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(955);
    let actions = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", command)
            .with_full_label_path(["File", "Samples"])
            .with_hotkey_label("Alt+B"),
    );

    let request = CommandPaletteRequest::from_actions(WidgetId::new(717), "Commands", &actions)
        .with_options(CommandPaletteOptions::default().with_full_command_path(true));
    assert!(request.options().show_full_command_path());

    let palette = app.command_palette_from_request(request);

    assert_eq!(palette.selected_command(), Some(command));
}

#[test]
fn dispatch_command_palette_from_actions_reports_bubbled_commands() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(954);
    let actions = ActionRegistry::new().with_action(CommandAction::new("App Command", command));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .dispatch_command_palette_from_actions_with_drivers(
            WidgetId::new(716),
            "Commands",
            &actions,
            &mut input,
            &mut output,
        )
        .expect("action command palette dispatch succeeds");

    assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn dispatch_command_palette_request_from_actions_reports_bubbled_commands() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let command = CommandId::new(956);
    let actions = ActionRegistry::new().with_action(CommandAction::new("App Command", command));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .dispatch_command_palette_request_with_drivers(
            CommandPaletteRequest::from_actions(WidgetId::new(718), "Commands", &actions),
            &mut input,
            &mut output,
        )
        .expect("request command palette dispatch succeeds");

    assert_eq!(result, CommandPaletteDispatchResult::Bubbled(command));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn special_char_dialog_returns_first_character_on_enter() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .special_char_dialog_with_drivers(
            SpecialCharDialog::new(WidgetId::new(706)),
            &mut input,
            &mut output,
        )
        .expect("special_char_dialog succeeds");

    assert!(matches!(result, SpecialCharDialogResult::Ok(Some(ref text)) if !text.is_empty()));
}

#[test]
fn special_char_dialog_cancels_with_escape() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .special_char_dialog_with_drivers(
            SpecialCharDialog::new(WidgetId::new(707)),
            &mut input,
            &mut output,
        )
        .expect("special_char_dialog succeeds");

    assert!(matches!(result, SpecialCharDialogResult::Cancel(Some(ref text)) if !text.is_empty()));
    assert_eq!(app.root().modal_child(), None);
}

#[test]
fn insert_special_character_injects_into_focused_input_line() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let input_id = WidgetId::new(900);
    app.root_mut()
        .push_child(InputLine::with_bounds(input_id, Rect::new(2, 2, 12, 1), 10));
    app.root_mut().set_focus(input_id);

    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![Event::Key(
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        },
    )]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .insert_special_character_with_drivers(
            SpecialCharDialog::new(WidgetId::new(708)),
            &mut input,
            &mut output,
        )
        .expect("insert_special_character succeeds");

    let InsertSpecialCharacterResult::Inserted(inserted) = result else {
        panic!("expected inserted special character");
    };
    assert!(!inserted.is_empty());
    assert_eq!(
        app.root().input_line_text_value(input_id).as_deref(),
        Some(inserted.as_str())
    );
}

#[test]
fn file_dialog_list_navigation_then_ok_returns_full_resolved_path() {
    let _cwd_guard = lock_cwd();
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let directory = unique_test_directory("file-dialog-list-ok");
    let file_path = directory.join("report.txt");
    fs::write(&file_path, b"demo").expect("create file");

    let old_directory = std::env::current_dir().expect("current dir");
    std::env::set_current_dir(&directory).expect("switch into dialog directory");

    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .file_dialog_with_drivers(
            FileDialog::new(
                WidgetId::new(710),
                "*",
                "Open",
                "~N~ame",
                FileDialogOptions::OK_BUTTON,
                9,
            ),
            &mut input,
            &mut output,
        )
        .expect("file_dialog succeeds");

    let expected_path = normalized_expected_path(&file_path);

    let _ = std::env::set_current_dir(&old_directory);
    let _ = fs::remove_dir_all(&directory);

    assert_eq!(result, FileDialogResult::Open(expected_path));
}

#[test]
fn save_as_requires_replace_confirmation_for_existing_file() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let path = unique_test_path("save-as-existing");
    fs::write(&path, b"existing").expect("create test file");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .save_as_with_drivers(
            path.to_string_lossy().to_string(),
            9,
            &mut input,
            &mut output,
        )
        .expect("save_as succeeds");

    assert_eq!(
        result,
        SaveAsResult::Cancel(normalized_expected_path(&path))
    );
    let _ = fs::remove_file(&path);
}

#[test]
fn save_as_helper_accepts_translated_replace_confirmation() {
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let path = unique_test_path("save-as-confirm-translated");
    fs::write(&path, b"existing").expect("create test file");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .save_as_with_drivers_and_captions(
            path.to_string_lossy().to_string(),
            9,
            SaveAsCaptions::default()
                .with_replace_prompt("Datei ersetzen?")
                .with_replace_message_box(
                    MessageBoxCaptions::default()
                        .with_confirmation_title("Bestaetigen")
                        .with_ok("~J~a")
                        .with_cancel("~N~ein"),
                ),
            &mut input,
            &mut output,
        )
        .expect("save_as succeeds");

    assert_eq!(
        result,
        SaveAsResult::Cancel(normalized_expected_path(&path))
    );
    assert!(output_contains(&output, "Bestaetigen"));
    assert!(output_contains(&output, "Datei ersetzen?"));
    assert!(output_contains(&output, "Nein"));
    let _ = fs::remove_file(&path);
}

#[test]
fn select_dir_returns_directory_and_restores_previous_working_directory() {
    let _cwd_guard = lock_cwd();
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let old_directory = std::env::current_dir().expect("current dir");
    let directory = unique_test_directory("select-dir");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .select_dir_with_drivers(
            directory.to_string_lossy().to_string(),
            9,
            &mut input,
            &mut output,
        )
        .expect("select_dir succeeds");
    let resolved_directory = directory.canonicalize().expect("canonical test directory");

    assert_eq!(
        result,
        SelectDirResult::Selected(format!(
            "{}{}",
            resolved_directory.display(),
            std::path::MAIN_SEPARATOR
        ))
    );
    assert_eq!(
        std::env::current_dir().expect("cwd restored"),
        old_directory
    );
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn select_dir_helper_accepts_translated_dialog_captions() {
    let _cwd_guard = lock_cwd();
    let mut app = Application::new("fvision", Rect::new(0, 0, 80, 25));
    let old_directory = std::env::current_dir().expect("current dir");
    let directory = unique_test_directory("select-dir-translated");
    let mut input = MemoryInputDriver::new(std::collections::VecDeque::from(vec![
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(80, 25));

    let result = app
        .select_dir_with_drivers_and_captions(
            directory.to_string_lossy().to_string(),
            9,
            SelectDirCaptions::default().with_dialog(
                ChangeDirectoryDialogCaptions::default()
                    .with_title("Ordnerwahl")
                    .with_directory_name("Ordner~n~ame")
                    .with_directory_tree("Ordner~b~aum")
                    .with_change_directory("~W~echseln")
                    .with_revert("~R~uecksetzen"),
            ),
            &mut input,
            &mut output,
        )
        .expect("select_dir succeeds");

    assert!(result.selected());
    assert!(output_contains(&output, "Ordnerwahl"));
    assert!(output_contains(&output, "Ordnername"));
    assert!(output_contains(&output, "Ordnerbaum"));
    assert_eq!(
        std::env::current_dir().expect("cwd restored"),
        old_directory
    );
    let _ = fs::remove_dir_all(&directory);
}

fn unique_test_path(prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_nanos();
    std::env::temp_dir().join(format!("fvision-{prefix}-{stamp}.tmp"))
}

fn unique_test_directory(prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fvision-{prefix}-{stamp}"));
    fs::create_dir_all(&path).expect("create test directory");
    path
}

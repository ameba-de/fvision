use std::fs;
use std::path::Path;

use fvision::prelude::*;

const CANCEL_DIALOG_COMMAND: CommandId = CommandId::new(41);
const DEMO_MESSAGE_BOX_COMMAND: CommandId = CommandId::new(42);
const DEMO_INPUT_BOX_COMMAND: CommandId = CommandId::new(43);
const DEMO_FILE_DIALOG_COMMAND: CommandId = CommandId::new(44);
const DEMO_SAVE_AS_COMMAND: CommandId = CommandId::new(45);
const DEMO_CHANGE_DIR_COMMAND: CommandId = CommandId::new(46);
const DEMO_INSPECT_FILE_COMMAND: CommandId = CommandId::new(47);
const DEMO_BROWSE_COMMAND: CommandId = CommandId::new(48);
const DEMO_RADIO_ANSI_COMMAND: CommandId = CommandId::new(49);
const DEMO_RADIO_VGA_COMMAND: CommandId = CommandId::new(50);
const DEMO_RADIO_DARK_COMMAND: CommandId = CommandId::new(51);
const DEMO_CHECK_LOG_COMMAND: CommandId = CommandId::new(52);
const DEMO_CHECK_SYNC_COMMAND: CommandId = CommandId::new(53);
const DEMO_ICON_COMMAND: CommandId = CommandId::new(54);
const DEMO_CHECK_TRACE_COMMAND: CommandId = CommandId::new(55);
const DEMO_TIMED_BOX_COMMAND: CommandId = CommandId::new(56);
const DEMO_LIST_DIALOG_COMMAND: CommandId = CommandId::new(57);
const DEMO_COLORS_COMMAND: CommandId = CommandId::new(58);
const DEMO_SPECIAL_CHARS_COMMAND: CommandId = CommandId::new(59);
const DEMO_CONTROL_GALLERY_COMMAND: CommandId = CommandId::new(69);
const DEMO_COMMAND_PALETTE_COMMAND: CommandId = CommandId::new(63);
const THEME_CLASSIC_COMMAND: CommandId = CommandId::new(64);
const THEME_MONOCHROME_COMMAND: CommandId = CommandId::new(65);
const THEME_DARK_MODE_COMMAND: CommandId = CommandId::new(66);
const DEMO_GALLERY_BUTTON_COMMAND: CommandId = CommandId::new(70);
const DEMO_GALLERY_DISABLED_BUTTON_COMMAND: CommandId = CommandId::new(71);
const DEMO_BORDER_BOX_COMMAND: CommandId = CommandId::new(72);
const DEMO_WIZARD_COMMAND: CommandId = CommandId::new(73);
const DEMO_WIZARD_PREV_COMMAND: CommandId = CommandId::new(74);
const DEMO_WIZARD_NEXT_COMMAND: CommandId = CommandId::new(75);
const DEMO_FVUI_COMMAND: CommandId = CommandId::new(76);

const WIZARD_TAB_ID: WidgetId = WidgetId::new(740);
const WIZARD_PREV_ID: WidgetId = WidgetId::new(744);
const WIZARD_NEXT_ID: WidgetId = WidgetId::new(745);

fn hint_for_context(help_ctx: HelpContext) -> Option<std::borrow::Cow<'static, str>> {
    match help_ctx {
        200 => Some("Open the File menu from the menu bar.".into()),
        210 => Some("Quit the demo from the menu or with F3.".into()),
        220 => Some("Open a fake submenu tree for visual comparison with FVision.".into()),
        238 => Some("Select the next top-level window or dialog, matching FVision's F6 behavior.".into()),
        239 => Some("Select the previous top-level window or dialog, matching FVision's Shift-F6 behavior.".into()),
        240 => Some("Open FVision top-level window management commands.".into()),
        241 => Some("Close the active top-level window, matching FVision's Alt+F3 behavior.".into()),
        242 => Some("Zoom or restore the active top-level window, matching FVision's F5 behavior.".into()),
        243 => Some("Start keyboard size/move mode for the active top-level window.".into()),
        244 => Some("Tile all ordinary top-level windows across the desktop area.".into()),
        245 => Some("Cascade all ordinary top-level windows across the desktop area.".into()),
        246 => Some("Close all ordinary top-level windows while leaving dialogs open.".into()),
        247 => Some(
            "Open a modal list of ordinary top-level windows and activate the selected one.".into(),
        ),
        248 => Some("Hide the active top-level window; use Window List to bring it back.".into()),
        221 => Some("This first-level submenu opens a second popup.".into()),
        222 => Some("This second-level submenu opens a third popup.".into()),
        223 => Some("A plain submenu command for comparing row layout.".into()),
        224 => Some("This submenu item is intentionally disabled.".into()),
        225 => Some("A final leaf command on the third menu level.".into()),
        320 => Some(
            "This status dialog compares the Rust progress bar against the FVision gauge family.".into(),
        ),
        321 => {
            Some("Enter a value from 0 to 100, then press Apply to update the status views.".into())
        }
        322 => {
            Some("Applies the typed percentage to the progress bar and the gauge family.".into())
        }
        323 => Some("Closes the status/gauge demo dialog.".into()),
        324 => Some("FVision updateable status text driven by the application loop.".into()),
        335 => Some("Rust extension: progress bar with optional centered percentage label.".into()),
        336 => Some("Gauge: plain numeric current value.".into()),
        337 => Some("PercentGauge: centered textual percentage.".into()),
        338 => Some("BarGauge: filled bar with centered percentage text.".into()),
        339 => Some("ArrowGauge: directional arrow fill.".into()),
        340 => Some("SpinnerGauge: one-cell spinner frame.".into()),
        341 => Some("FVision tabs: switch pages with mouse, Alt+hotkey, or Ctrl+PgUp/PgDn.".into()),
        342 => Some("Standalone Editor test bed inside an ordinary dialog tab page.".into()),
        343 => Some("Editable list-box playground: press Alt+E to edit the focused row.".into()),
        344 => Some("A file-backed editor window lives in the separate right-hand window.".into()),
        345 => Some("Use F2 on the file-backed editor, then inspect the saved text.".into()),
        346 => Some("This top-level EditWindow shows the integrated bottom indicator strip.".into()),
        347 => Some("This file-backed EditWindow should mirror the same shell chrome as the scratch editor.".into()),
        348 => Some("FVision EditableListBox: Alt+E edits the current row inline.".into()),
        349 => Some("BrowseInputLine test field: type text here before triggering the browse button.".into()),
        350 => Some("BrowseButton test: triggers a browse command and records the linked browse input history.".into()),
        351 => Some("CommandRadioButtons: changing the selected item emits that row's command.".into()),
        352 => Some("CommandCheckBoxes: toggling an item emits that row's command and keeps the bit mask available to the app.".into()),
        353 => Some("CommandIcon: a clickable static-text helper that emits a command on mouse-down.".into()),
        354 => Some("IntegerInput decimal field: blank is treated as zero and Tab is blocked while the value is outside its configured range.".into()),
        355 => Some("IntegerInput hex field: accepts $-style hex input and keeps the FVision numeric filtering rules.".into()),
        356 => Some("ColoredText demo: the top rows use explicit DOS attributes, while the bottom row uses explicit RGB colors.".into()),
        357 => Some("Search/FilterInput prototype: every text change emits a live filter command, and Esc clears the field while it is non-empty.".into()),
        358 => Some("Command palette: type to filter demo commands, then press Enter to execute the selected one.".into()),
        360 => Some("Switch back to the high-contrast Classic palette.".into()),
        361 => Some("Switch to the monochrome palette with its reduced chrome and ASCII scrollbar arrows.".into()),
        362 => Some("Switch to the modern RGB dark palette.".into()),
        363 => Some("Open the palette editor for custom color experiments.".into()),
        364 => Some("Open a dense gallery of common controls for palette inspection.".into()),
        365 => Some("Open a focused demo of single and double BorderBox rendering.".into()),
        366 => Some("Open a three-step headless notebook wizard.".into()),
        367 => Some("Mount a canonical portable .fvui 1.0 document.".into()),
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

fn demo_command_palette(app: &Application) -> CommandPalette {
    let options = CommandPaletteOptions::default();
    let entries = app
        .command_palette_entries_with_actions_and_options(&demo_actions(), options)
        .into_iter()
        .filter(|entry| entry.command() != DEMO_COMMAND_PALETTE_COMMAND);
    CommandPalette::new(WidgetId::new(595), "Command Palette", entries).with_help_ctx(358)
}

fn sample_action(label: &str, command: CommandId, help_ctx: HelpContext) -> CommandAction {
    CommandAction::new(label, command)
        .with_help_ctx(help_ctx)
        .with_menu_path_items([MenuPathItem::new("~S~amples", 220)])
        .with_full_label_path(["File", "Samples"])
}

fn demo_actions() -> ActionRegistry {
    ActionRegistry::new()
        .with_action(
            CommandAction::new("~Q~uit", CommandId::QUIT)
                .with_status_label("~Q~uit")
                .with_hotkey("Alt+Q", KeyEvent::alt('q'))
                .with_help_ctx(210)
                .with_status_hint("Quit the demo")
                .interrupts_modal(),
        )
        .with_action(
            sample_action("Message ~B~ox", DEMO_MESSAGE_BOX_COMMAND, 226)
                .with_status_label("~B~ox")
                .with_hotkey(
                    "Alt+B",
                    KeyEvent {
                        code: KeyCode::Char('b'),
                        modifiers: Modifiers {
                            alt: true,
                            ..Modifiers::default()
                        },
                    },
                )
                .with_status_hint("Open the standard FVision MessageBox helper")
                .with_keyword("dialog"),
        )
        .with_action(
            sample_action("~I~nput Box", DEMO_INPUT_BOX_COMMAND, 227)
                .with_status_hint("Open the standard FVision InputBox helper"),
        )
        .with_action(
            sample_action("~F~ile Dialog", DEMO_FILE_DIALOG_COMMAND, 228)
                .with_status_hint("Open the standard FVision FileDialog helper"),
        )
        .with_action(
            sample_action("Save ~A~s", DEMO_SAVE_AS_COMMAND, 229)
                .with_status_hint("Open the standard FVision Save As helper"),
        )
        .with_action(
            sample_action("Change ~D~ir", DEMO_CHANGE_DIR_COMMAND, 230)
                .with_status_hint("Open the standard FVision Change Directory helper"),
        )
        .with_action(
            sample_action("Timed ~M~sg Box", DEMO_TIMED_BOX_COMMAND, 233).with_status_hint(
                "Open the FVision timed message box helper and watch the countdown cancel it automatically.",
            ),
        )
        .with_action(
            sample_action("~L~ist Dialog", DEMO_LIST_DIALOG_COMMAND, 234)
                .with_status_hint("Open the FVision editable list dialog helper"),
        )
        .with_action(
            sample_action("Control ~G~allery", DEMO_CONTROL_GALLERY_COMMAND, 364)
                .with_status_hint("Open a dense dialog of common controls for palette inspection")
                .with_keyword("controls")
                .with_keyword("palette"),
        )
        .with_action(
            sample_action("Bo~r~der Demo", DEMO_BORDER_BOX_COMMAND, 365)
                .with_status_hint("Open a focused demo of single and double bordered boxes")
                .with_keyword("border")
                .with_keyword("box"),
        )
        .with_action(
            sample_action("Wi~z~ard Demo", DEMO_WIZARD_COMMAND, 366)
                .with_status_hint("Open a headless notebook wizard")
                .with_keyword("wizard")
                .with_keyword("notebook"),
        )
        .with_action(
            sample_action(".f~v~ui 1.0", DEMO_FVUI_COMMAND, 367)
                .with_status_hint("Mount the canonical portable .fvui language demo")
                .with_keyword("declarative")
                .with_keyword("portable"),
        )
        .with_action(
            sample_action("C~o~lors", DEMO_COLORS_COMMAND, 235)
                .with_status_hint("Open the FVision color dialog and apply a custom palette/theme"),
        )
        .with_action(
            sample_action("Special ~C~hars", DEMO_SPECIAL_CHARS_COMMAND, 236)
                .with_status_label("Ch~a~rs")
                .with_hotkey(
                    "Alt+A",
                    KeyEvent {
                        code: KeyCode::Char('a'),
                        modifiers: Modifiers {
                            alt: true,
                            ..Modifiers::default()
                        },
                    },
                )
                .with_status_hint("Insert a curated Unicode character")
                .with_keyword("unicode"),
        )
        .with_action(
            sample_action("Command ~P~alette", DEMO_COMMAND_PALETTE_COMMAND, 237)
                .with_status_hint("Open the live-filtered command palette and execute one of the demo commands"),
        )
        .with_action(
            sample_action("~S~ave File Editor", CommandId::SAVE, 231)
                .with_hotkey(
                    "F2",
                    KeyEvent {
                        code: KeyCode::Function(2),
                        modifiers: Modifiers::default(),
                    },
                )
                .with_status_hint("Save the focused file-backed editor with the standard editor command"),
        )
        .with_action(
            sample_action("Inspect Saved ~T~ext", DEMO_INSPECT_FILE_COMMAND, 232)
                .with_status_hint("Read back the demo file from disk")
                .with_keyword("file-backed editor"),
        )
}

fn sample_menu_items(actions: &ActionRegistry) -> Vec<MenuItem> {
    let mut items = actions.menu_leaf_items([
        DEMO_MESSAGE_BOX_COMMAND,
        DEMO_INPUT_BOX_COMMAND,
        DEMO_FILE_DIALOG_COMMAND,
        DEMO_SAVE_AS_COMMAND,
        DEMO_CHANGE_DIR_COMMAND,
        DEMO_TIMED_BOX_COMMAND,
        DEMO_LIST_DIALOG_COMMAND,
        DEMO_CONTROL_GALLERY_COMMAND,
        DEMO_BORDER_BOX_COMMAND,
        DEMO_WIZARD_COMMAND,
        DEMO_FVUI_COMMAND,
        DEMO_COLORS_COMMAND,
        DEMO_SPECIAL_CHARS_COMMAND,
        DEMO_COMMAND_PALETTE_COMMAND,
        CommandId::SAVE,
        DEMO_INSPECT_FILE_COMMAND,
    ]);
    items.push(MenuItem::separator());
    items.push(MenuItem::submenu(
        "Cascad~e~",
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
    ));
    items.push(MenuItem::new("Plai~n~ Item", CommandId::new(33), 223));
    items
}

fn palette_menu_items() -> Vec<MenuItem> {
    vec![
        MenuItem::new("C~l~assic", THEME_CLASSIC_COMMAND, 360),
        MenuItem::new("~M~onochrome", THEME_MONOCHROME_COMMAND, 361),
        MenuItem::new("~D~ark Mode", THEME_DARK_MODE_COMMAND, 362),
        MenuItem::separator(),
        MenuItem::new("Edit ~C~olors...", DEMO_COLORS_COMMAND, 363),
    ]
}

fn demo_status_items(action_registry: &ActionRegistry) -> Vec<StatusItem> {
    let mut items = action_registry.status_items([CommandId::QUIT]);
    items.extend(action_registry.status_items([DEMO_MESSAGE_BOX_COMMAND]));
    items.extend([
        StatusItem::new(
            "~I~nput",
            KeyEvent {
                code: KeyCode::Char('i'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            DEMO_INPUT_BOX_COMMAND,
        ),
        StatusItem::new(
            "F2 Save",
            KeyEvent {
                code: KeyCode::Function(2),
                modifiers: Modifiers::default(),
            },
            CommandId::SAVE,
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
            DEMO_CHANGE_DIR_COMMAND,
        ),
        StatusItem::new(
            "~L~ist",
            KeyEvent {
                code: KeyCode::Char('l'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            DEMO_LIST_DIALOG_COMMAND,
        ),
        StatusItem::new(
            "Pale~t~te",
            KeyEvent {
                code: KeyCode::Char('t'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            DEMO_COMMAND_PALETTE_COMMAND,
        ),
    ]);
    items.extend(action_registry.status_items([DEMO_SPECIAL_CHARS_COMMAND]));
    items.extend([
        StatusItem::new(
            "Ti~m~ed",
            KeyEvent {
                code: KeyCode::Char('m'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            DEMO_TIMED_BOX_COMMAND,
        ),
        StatusItem::new(
            "~N~ext",
            KeyEvent {
                code: KeyCode::Function(6),
                modifiers: Modifiers::default(),
            },
            CommandId::NEXT,
        ),
        StatusItem::new(
            "~P~rev",
            KeyEvent {
                code: KeyCode::Function(6),
                modifiers: Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
            },
            CommandId::PREV,
        ),
        StatusItem::new(
            "~C~lose",
            KeyEvent {
                code: KeyCode::Function(3),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            CommandId::CLOSE,
        ),
        StatusItem::new(
            "~Z~oom",
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers::default(),
            },
            CommandId::ZOOM,
        ),
        StatusItem::new(
            "~S~ize",
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            },
            CommandId::RESIZE,
        ),
    ]);
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mnemonic(text: &str) -> Option<char> {
        let mut chars = text.chars();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                return chars.next().map(|mnemonic| mnemonic.to_ascii_uppercase());
            }
        }
        None
    }

    fn assert_unique_mnemonics<'a>(scope: &str, labels: impl IntoIterator<Item = &'a str>) {
        let mut seen = std::collections::BTreeMap::<char, &str>::new();
        for label in labels {
            let Some(key) = mnemonic(label) else {
                continue;
            };
            if let Some(previous) = seen.insert(key, label) {
                panic!("duplicate {key} mnemonic in {scope}: {previous:?} and {label:?}");
            }
        }
    }

    fn assert_unique_menu_scope(scope: &str, items: &[MenuItem]) {
        assert_unique_mnemonics(scope, items.iter().map(MenuItem::text));
        for item in items {
            if let Some(children) = item.submenu_items() {
                assert_unique_menu_scope(item.text(), children);
            }
        }
    }

    fn assert_disjoint_mnemonics<'a>(
        first_scope: &str,
        first_labels: impl IntoIterator<Item = &'a str>,
        second_scope: &str,
        second_labels: impl IntoIterator<Item = &'a str>,
    ) {
        let first = first_labels
            .into_iter()
            .filter_map(|label| mnemonic(label).map(|key| (key, label)))
            .collect::<std::collections::BTreeMap<_, _>>();
        for label in second_labels {
            let Some(key) = mnemonic(label) else {
                continue;
            };
            if let Some(previous) = first.get(&key) {
                panic!(
                    "duplicate global {key} mnemonic between {first_scope} and {second_scope}: {previous:?} and {label:?}"
                );
            }
        }
    }

    #[test]
    fn sample_menu_items_are_leaf_commands_until_manual_visual_section() {
        let actions = demo_actions();
        let items = sample_menu_items(&actions);
        let commands = items
            .iter()
            .take(16)
            .map(MenuItem::command_id)
            .collect::<Vec<_>>();

        assert_eq!(
            commands,
            vec![
                Some(DEMO_MESSAGE_BOX_COMMAND),
                Some(DEMO_INPUT_BOX_COMMAND),
                Some(DEMO_FILE_DIALOG_COMMAND),
                Some(DEMO_SAVE_AS_COMMAND),
                Some(DEMO_CHANGE_DIR_COMMAND),
                Some(DEMO_TIMED_BOX_COMMAND),
                Some(DEMO_LIST_DIALOG_COMMAND),
                Some(DEMO_CONTROL_GALLERY_COMMAND),
                Some(DEMO_BORDER_BOX_COMMAND),
                Some(DEMO_WIZARD_COMMAND),
                Some(DEMO_FVUI_COMMAND),
                Some(DEMO_COLORS_COMMAND),
                Some(DEMO_SPECIAL_CHARS_COMMAND),
                Some(DEMO_COMMAND_PALETTE_COMMAND),
                Some(CommandId::SAVE),
                Some(DEMO_INSPECT_FILE_COMMAND),
            ]
        );
        assert!(
            items
                .iter()
                .take(16)
                .all(|item| item.submenu_items().is_none())
        );
        assert_eq!(items[16].command_id(), None);
        assert_eq!(items[17].text(), "Cascad~e~");
        assert!(items[16].submenu_items().is_none());
        assert!(items[17].submenu_items().is_some());
    }

    #[test]
    fn sample_menu_mnemonics_are_unique_within_each_popup() {
        let actions = demo_actions();
        let items = sample_menu_items(&actions);

        assert_unique_mnemonics("menu bar", ["~F~ile", "Displa~y~", "~W~indow"]);
        assert_unique_mnemonics("File", ["~S~amples", "~Q~uit"]);
        assert_unique_menu_scope("Palette", &palette_menu_items());
        assert_unique_mnemonics(
            "Window",
            [
                "~T~ile",
                "C~a~scade",
                "Cl~o~se all",
                "Window ~L~ist",
                "~H~ide",
                "~C~lose",
                "~N~ext",
                "~P~revious",
                "~Z~oom",
                "~S~ize/Move",
            ],
        );
        assert_unique_menu_scope("Samples", &items);
    }

    #[test]
    fn demo_status_mnemonics_are_unique() {
        let actions = demo_actions();
        let items = demo_status_items(&actions);

        assert_unique_mnemonics("status line", items.iter().map(StatusItem::text));
    }

    #[test]
    fn menu_bar_and_status_mnemonics_do_not_collide() {
        let actions = demo_actions();
        let status_items = demo_status_items(&actions);

        assert_disjoint_mnemonics(
            "menu bar",
            ["~F~ile", "Displa~y~", "~W~indow"],
            "status line",
            status_items.iter().map(StatusItem::text),
        );
    }

    #[test]
    fn editor_tab_mnemonics_do_not_collide_with_global_hotkeys() {
        let actions = demo_actions();
        let status_items = demo_status_items(&actions);
        let global_labels = ["~F~ile", "Displa~y~", "~W~indow"]
            .into_iter()
            .chain(status_items.iter().map(StatusItem::text))
            .collect::<Vec<_>>();
        let tab_labels = ["~E~ditor", "N~o~tes", "Colo~r~", "Ad~v~anced", "Q~u~ery"];

        assert_unique_mnemonics("editor tabs", tab_labels);
        assert_disjoint_mnemonics("global shortcuts", global_labels, "editor tabs", tab_labels);
    }

    #[test]
    fn sample_actions_carry_palette_paths_without_nested_sample_menu_items() {
        let actions = demo_actions();
        let items = sample_menu_items(&actions);

        assert_eq!(
            actions
                .action(DEMO_MESSAGE_BOX_COMMAND)
                .and_then(CommandAction::full_label),
            Some("File / Samples / Message Box")
        );
        assert_eq!(items[0].text(), "Message ~B~ox");
        assert_eq!(items[0].command_id(), Some(DEMO_MESSAGE_BOX_COMMAND));
        assert!(items[0].submenu_items().is_none());
    }

    #[test]
    fn sample_action_hints_cover_migrated_contexts() {
        let actions = demo_actions();

        assert_eq!(
            actions.hint_for_context(227).as_deref(),
            Some("Open the standard FVision InputBox helper")
        );
        assert_eq!(
            actions.hint_for_context(237).as_deref(),
            Some("Open the live-filtered command palette and execute one of the demo commands")
        );
        assert_eq!(
            actions.hint_for_context(364).as_deref(),
            Some("Open a dense dialog of common controls for palette inspection")
        );
        assert_eq!(
            hint_for_context(227).as_deref(),
            Some("Palette inspection mode: compare windows, dialog controls, and cascading menus.")
        );
    }

    #[test]
    fn palette_switch_commands_update_application_theme() {
        let sample_file_path = Path::new("/tmp/fvision-demo-test.txt");
        let mut app = Application::new("test", Rect::new(0, 0, 40, 12));
        let mut input = MemoryInputDriver::default();
        let mut output = MemoryOutputDriver::new(Size::new(40, 12));
        let mut fvui_inspection = None;

        handle_demo_command(
            &mut app,
            THEME_MONOCHROME_COMMAND,
            &mut input,
            &mut output,
            sample_file_path,
            &mut fvui_inspection,
        )
        .expect("monochrome switch succeeds");
        assert_eq!(app.root().theme().mode, ThemeMode::Monochrome);

        handle_demo_command(
            &mut app,
            THEME_DARK_MODE_COMMAND,
            &mut input,
            &mut output,
            sample_file_path,
            &mut fvui_inspection,
        )
        .expect("dark switch succeeds");
        assert_eq!(app.root().theme().mode, ThemeMode::Dark);

        handle_demo_command(
            &mut app,
            THEME_CLASSIC_COMMAND,
            &mut input,
            &mut output,
            sample_file_path,
            &mut fvui_inspection,
        )
        .expect("classic switch succeeds");
        assert_eq!(app.root().theme().mode, ThemeMode::Classic);
    }

    #[test]
    fn fvui_inspector_exercises_retained_properties_models_and_actions() {
        let mut app = Application::new("test", Rect::new(0, 0, 80, 24));
        let mut inspection = open_fvui_inspection(&mut app).expect("inspector mounts");

        assert_eq!(
            inspection
                .mounted
                .read_property(inspection.instance, "details")
                .expect("details is host-visible"),
            &UiValue::Bool(true)
        );
        let details = inspection
            .mounted
            .widget("inspector.details")
            .and_then(|widget| {
                inspection
                    .mounted
                    .command_for_control_event(widget, "activated")
            })
            .expect("details assignment command exists");
        inspection
            .dispatch(&mut app, details)
            .expect("details action dispatches");
        assert_eq!(
            inspection
                .mounted
                .read_property(inspection.instance, "details")
                .expect("details updates"),
            &UiValue::Bool(false)
        );

        inspection
            .dispatch(&mut app, inspection.add_row)
            .expect("model action dispatches");
        assert_eq!(
            inspection
                .mounted
                .model(inspection.model)
                .and_then(ObservableModel::rows)
                .map(<[_]>::len),
            Some(4)
        );

        let accept = inspection
            .mounted
            .command_for_action(inspection.instance, "accepted")
            .expect("accepted action command exists");
        inspection
            .dispatch(&mut app, accept)
            .expect("typed action dispatches");
        assert_eq!(
            inspection
                .mounted
                .read_property(inspection.instance, "caption")
                .expect("caption updates"),
            &UiValue::String("Action received: Portable .fvui".into())
        );
    }

    #[test]
    fn control_gallery_command_bubbles_through_root() {
        let mut app = Application::new("test", Rect::new(0, 0, 40, 12));

        assert_eq!(
            app.root_mut()
                .handle_event(&Event::Command(DEMO_CONTROL_GALLERY_COMMAND)),
            Some(DEMO_CONTROL_GALLERY_COMMAND)
        );
    }
}

fn is_root_window_command(command: CommandId) -> bool {
    matches!(
        command,
        CommandId::TILE
            | CommandId::CASCADE
            | CommandId::CLOSE_ALL
            | CommandId::HIDE
            | CommandId::CLOSE
            | CommandId::ZOOM
            | CommandId::RESIZE
    )
}

fn demo_theme_for_command(command: CommandId) -> Option<(&'static str, Theme)> {
    match command {
        THEME_CLASSIC_COMMAND => Some(("Classic", Theme::classic())),
        THEME_MONOCHROME_COMMAND => Some(("Monochrome", Theme::monochrome())),
        THEME_DARK_MODE_COMMAND => Some(("Dark Mode", Theme::dark())),
        _ => None,
    }
}

struct FvuiInspection {
    mounted: MountedFvui,
    instance: ComponentInstanceId,
    model: ModelId,
    record_type: fvision::declarative::fvui::TypeId,
    add_row: CommandId,
    next_row: usize,
}

impl FvuiInspection {
    fn dispatch(&mut self, app: &mut Application, command: CommandId) -> std::io::Result<bool> {
        let event = self
            .mounted
            .dispatch_command(app.root_mut(), command)
            .map_err(std::io::Error::other)?;
        if event == FvuiDispatchOutcome::Unhandled {
            return Ok(false);
        }

        if let FvuiDispatchOutcome::LocalMutation { .. } = event {
            let details_visible = self
                .mounted
                .read_property(self.instance, "details")
                .is_ok_and(|value| value == &UiValue::Bool(true));
            let state = if details_visible {
                "visible"
            } else {
                "collapsed"
            };
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!(".fvui conditional branch: {state}"),
            );
        } else if command == self.add_row {
            let row_number = self.next_row + 1;
            self.mounted
                .insert_model_row(
                    app.root_mut(),
                    self.model,
                    self.next_row,
                    ModelRow::new(UiValue::Record {
                        ty: self.record_type,
                        fields: vec![UiValue::String(format!("live row {row_number}"))],
                    }),
                )
                .map_err(std::io::Error::other)?;
            self.next_row += 1;
            let _ = app.root_mut().set_status_text(
                WidgetId::new(35),
                format!(".fvui observable model now has {} rows", self.next_row),
            );
        } else {
            let caption = match event {
                FvuiDispatchOutcome::Action(event) => event.arguments.into_iter().next(),
                FvuiDispatchOutcome::Unhandled | FvuiDispatchOutcome::LocalMutation { .. } => None,
            }
            .and_then(|value| match value {
                UiValue::String(value) => Some(value),
                _ => None,
            })
            .unwrap_or_else(|| "Portable .fvui".into());
            self.mounted
                .set_property(
                    app.root_mut(),
                    self.instance,
                    "caption",
                    UiValue::String(format!("Action received: {caption}")),
                )
                .map_err(std::io::Error::other)?;
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), ".fvui typed action reached the host");
        }
        Ok(true)
    }
}

fn open_fvui_inspection(app: &mut Application) -> std::io::Result<FvuiInspection> {
    use fvision::declarative::fvui::{
        ChildRule, ControlFactoryRegistry, ControlRegistry, FvuiDocumentRequest,
        MemorySourceResolver, ModelId, ModelRow, ObservableModel, PortableType, SchemaType, TypeId,
        UiValue, UpdateImpact, schema_property,
    };

    const SOURCE: &str = r#"
        fvui 1;
        record Row { string text; }
        component Inspector {
            in property<string> caption = "Portable .fvui";
            in property<model<Row>> rows;
            out property<bool> details = true;
            action add_row();
            action accepted(string caption);

            Dialog shell {
                title: ".fvui 1.0 Inspector";
                width_target: SizeTarget.percent;
                width: 55;
                min_width: 58;
                max_width: 88;
                height_target: SizeTarget.content;
                min_height: 15;
                max_height: 22;
                viewport_margin: 1;
                resizable: true;
                Column body {
                    gap: 1;
                    padding: 1;
                    align: Alignment.stretch;
                    Text caption { text: self.caption; }
                    when self.details {
                        demo.Badge badge { text: "Retained conditional branch"; }
                    }
                    List rows {
                        model: self.rows;
                        text_field: "text";
                        min_height: 5;
                        height_stretch: 1;
                        width_stretch: 1;
                    }
                    Row actions {
                        gap: 1;
                        width_stretch: 1;
                        Spacer left { minimum: 1; weight: 1; }
                        Button details {
                            text: "~D~etails";
                            on activated: self.details = !self.details;
                        }
                        Button add {
                            text: "~A~dd row";
                            on activated: self.add_row();
                        }
                        Button accept {
                            text: "~O~K";
                            on activated: self.accepted(self.caption);
                        }
                        Spacer right { minimum: 1; weight: 1; }
                    }
                }
            }
        }
        ui { Inspector inspector {} }
    "#;

    let mut controls = ControlRegistry::standard();
    controls
        .register(
            fvision::declarative::fvui::ControlSchema::custom("demo.Badge", ChildRule::None)
                .property(
                    "text",
                    schema_property(
                        SchemaType::String,
                        Some(UiValue::String(String::new())),
                        UpdateImpact::MeasureArrange,
                    ),
                ),
        )
        .map_err(std::io::Error::other)?;
    let mut factories = ControlFactoryRegistry::new();
    factories
        .register(
            "demo.Badge",
            |id, properties: &std::collections::BTreeMap<String, UiValue>, _| {
                let text = match properties.get("text") {
                    Some(UiValue::String(text)) => text.clone(),
                    _ => String::new(),
                };
                Ok(WidgetNode::from(StaticText::new(id, text)))
            },
        )
        .map_err(std::io::Error::other)?;
    let model = ModelId(1);
    let resolver = MemorySourceResolver::new();
    let request = FvuiDocumentRequest::new(
        "hello-window-inspection.fvui",
        SOURCE,
        &resolver,
        &controls,
        &factories,
    )
    .initial_property("rows", UiValue::Model(model))
    .model(
        model,
        ObservableModel::list(
            PortableType::Record(TypeId(0)),
            ["typed bindings", "observable model", "custom control"]
                .into_iter()
                .map(|text| {
                    ModelRow::new(UiValue::Record {
                        ty: TypeId(0),
                        fields: vec![UiValue::String(text.into())],
                    })
                }),
        ),
    );
    let mounted = app.push_fvui(request).map_err(std::io::Error::other)?;
    let instance = mounted
        .component("inspector")
        .ok_or_else(|| std::io::Error::other("missing mounted inspector component"))?;
    let action_command = |name| {
        mounted.command_for_action(instance, name).ok_or_else(|| {
            std::io::Error::other(format!("missing mounted inspector action `{name}`"))
        })
    };
    let add_row = action_command("add_row")?;

    Ok(FvuiInspection {
        mounted,
        instance,
        model,
        record_type: TypeId(0),
        add_row,
        next_row: 3,
    })
}

fn control_gallery_dialog() -> Dialog {
    let tree = TreeViewNode::new("Project")
        .with_child(
            TreeViewNode::new("src")
                .with_child(TreeViewNode::new("app"))
                .with_child(TreeViewNode::new("widgets"))
                .with_child(TreeViewNode::new("backend")),
        )
        .with_child(
            TreeViewNode::new("examples")
                .with_child(TreeViewNode::new("hello_window"))
                .with_child(TreeViewNode::new("palette_probe")),
        )
        .with_child(TreeViewNode::new("target").with_expanded(false));

    let mut content = BorderBox::column(WidgetId::new(760))
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_spacing(1);
    content.push_child(
        StaticText::new(
            WidgetId::new(701),
            "Palette inspection gallery.\nSwitch palettes while this window remains open.",
        )
        .with_help_ctx(364),
    );
    let mut fields = BorderBox::grid(WidgetId::new(761), 2).with_spacing(1);
    for (column, label, control) in [
        (
            0,
            Label::new(WidgetId::new(702), "~N~ame").with_link(WidgetId::new(703)),
            WidgetNode::from(InputLine::new(WidgetId::new(703), 32).with_text("sample")),
        ),
        (
            1,
            Label::new(WidgetId::new(704), "~M~ode").with_link(WidgetId::new(705)),
            WidgetNode::from(
                DropDown::new(WidgetId::new(705), ["Classic", "Monochrome", "Dark Mode"])
                    .with_selected(2),
            ),
        ),
    ] {
        fields.push_layout_child(label, LayoutChildOptions::default().in_grid(0, column));
        fields.push_layout_child(control, LayoutChildOptions::default().in_grid(1, column));
    }
    content.push_child(fields);
    let mut progress = BorderBox::row(WidgetId::new(762)).with_spacing(1);
    progress.push_child(StaticText::new(WidgetId::new(706), "Progress"));
    progress.push_child(
        ProgressBar::new(WidgetId::new(707), 0, 100)
            .with_position(63)
            .with_label(true)
            .with_help_ctx(335),
    );
    content.push_child(progress);
    let mut gauges = BorderBox::row(WidgetId::new(763)).with_spacing(1);
    gauges.push_child(StaticText::new(WidgetId::new(708), "Gauges"));
    gauges.push_child(Gauge::new(WidgetId::new(709), 0, 100).with_current(63));
    gauges.push_child(PercentGauge::new(WidgetId::new(710), 0, 100).with_current(63));
    gauges.push_child(BarGauge::new(WidgetId::new(711), 0, 100).with_current(63));
    gauges.push_child(ArrowGauge::new(WidgetId::new(712), 0, 100, true).with_current(63));
    gauges.push_child(SpinnerGauge::new(WidgetId::new(713)).with_current(3));
    content.push_child(gauges);
    let mut controls = BorderBox::grid(WidgetId::new(764), 3).with_spacing(1);
    let list = ListBox::new(
        WidgetId::new(715),
        [
            "Alpha row",
            "Beta row",
            "Gamma row",
            "Delta row",
            "Epsilon row",
            "Zeta row",
        ],
    )
    .with_selected(2)
    .with_vertical_scrollbar()
    .with_horizontal_scrollbar();
    let mut choices = BorderBox::column(WidgetId::new(765)).with_spacing(1);
    choices.push_child(
        RadioButtons::new(WidgetId::new(719), ["~A~lpha", "~B~eta", "~G~amma"])
            .with_selected(1)
            .with_disabled_item(2),
    );
    choices.push_child(
        CheckBoxes::new(WidgetId::new(721), ["~L~og", "~S~ync", "~T~race"])
            .with_checked_item(0)
            .with_checked_item(2)
            .with_disabled_item(1),
    );
    choices.push_child(
        MultiCheckBoxes::new(WidgetId::new(723), ["Off", "Warn", "Full"], 2, " -+")
            .with_value(0b10_01_00)
            .with_selected(1),
    );
    controls.push_layout_child(list, LayoutChildOptions::default().in_grid(0, 0));
    controls.push_layout_child(
        TreeView::new(WidgetId::new(717), tree)
            .with_vertical_scrollbar()
            .with_horizontal_scrollbar(),
        LayoutChildOptions::default().in_grid(0, 1),
    );
    controls.push_layout_child(choices, LayoutChildOptions::default().in_grid(0, 2));
    content.push_layout_child(
        controls,
        LayoutChildOptions::default().with_height_constraints(AxisConstraints::flexible(5, 8, 1)),
    );
    let mut buttons = BorderBox::row(WidgetId::new(766)).with_spacing(2);
    buttons.push_weighted_spacer(WidgetId::new(767), 0, 1);
    for (id, label, command, is_default) in [
        (724, "~D~efault", DEMO_GALLERY_BUTTON_COMMAND, true),
        (725, "~N~ormal", DEMO_GALLERY_BUTTON_COMMAND, false),
        (
            726,
            "~D~isabled",
            DEMO_GALLERY_DISABLED_BUTTON_COMMAND,
            false,
        ),
    ] {
        let button = Button::new(WidgetId::new(id), label, command);
        buttons.push_child(if is_default { button.default() } else { button });
    }
    buttons.push_weighted_spacer(WidgetId::new(768), 0, 1);
    content.push_child(buttons);
    Dialog::responsive(WidgetId::new(700), "Control Gallery")
        .with_palette_family(fvision::PaletteFamily::Primary)
        .with_help_ctx(364)
        .with_width_policy(
            AxisSizePolicy::new(AxisSizeTarget::Percent(90))
                .with_minimum(68)
                .with_maximum(120),
        )
        .with_height_policy(
            AxisSizePolicy::new(AxisSizeTarget::Percent(85))
                .with_minimum(22)
                .with_maximum(38),
        )
        .with_viewport_margin(LayoutInsets::all(1))
        .with_child(content)
}

fn border_box_demo_dialog() -> Dialog {
    let mut grid = BorderBox::grid(WidgetId::new(750), 3)
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_spacing(2);
    for (index, border, row, column, constraints) in [
        (
            731,
            BorderBoxBorder::DoubleBorder,
            0,
            0,
            SizeConstraints::fixed(Size::new(18, 6)),
        ),
        (
            732,
            BorderBoxBorder::SingleBorder,
            0,
            1,
            SizeConstraints::fixed(Size::new(18, 6)),
        ),
        (
            735,
            BorderBoxBorder::DoubleBorder,
            0,
            2,
            SizeConstraints::fixed(Size::new(1, 6)),
        ),
        (
            733,
            BorderBoxBorder::DoubleBorder,
            1,
            0,
            SizeConstraints::fixed(Size::new(18, 1)),
        ),
        (
            734,
            BorderBoxBorder::SingleBorder,
            1,
            1,
            SizeConstraints::fixed(Size::new(18, 1)),
        ),
        (
            736,
            BorderBoxBorder::SingleBorder,
            1,
            2,
            SizeConstraints::fixed(Size::new(1, 6)),
        ),
    ] {
        grid.push_layout_child(
            BorderBox::bordered(WidgetId::new(index), border).with_help_ctx(365),
            LayoutChildOptions::default()
                .in_grid(row, column)
                .with_constraints(constraints),
        );
    }
    Dialog::responsive(WidgetId::new(730), "Border Demo")
        .with_palette_family(fvision::PaletteFamily::Primary)
        .with_help_ctx(365)
        .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(58))
        .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(17))
        .with_viewport_margin(LayoutInsets::all(1))
        .with_child(grid)
}

fn wizard_demo_dialog() -> Dialog {
    let pages = [
        (
            741,
            "Page 1",
            "Page 1\nCollect the first pieces of information here.",
        ),
        (
            742,
            "Page 2",
            "Page 2\nThis page is switched in programmatically.",
        ),
        (
            743,
            "Page 3",
            "Page 3\nThe Next button becomes Finish on this step.",
        ),
    ]
    .into_iter()
    .map(|(id, title, text)| {
        TabPage::new(title).with_child(
            BorderBox::column(WidgetId::new(id + 100))
                .with_child(StaticText::new(WidgetId::new(id), text).with_help_ctx(366)),
        )
    })
    .collect();
    let tab = Tab::with_pages(WIZARD_TAB_ID, pages)
        .with_render_mode(TabRenderMode::Headless)
        .with_help_ctx(366);
    let mut buttons = BorderBox::row(WidgetId::new(746)).with_spacing(2);
    buttons.push_weighted_spacer(WidgetId::new(747), 0, 1);
    buttons.push_child(
        Button::new(WIZARD_PREV_ID, "< ~P~rev", DEMO_WIZARD_PREV_COMMAND).with_help_ctx(366),
    );
    buttons.push_child(
        Button::new(WIZARD_NEXT_ID, "~N~ext >", DEMO_WIZARD_NEXT_COMMAND)
            .default()
            .with_help_ctx(366),
    );
    let mut content = BorderBox::column(WidgetId::new(748))
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_spacing(1);
    content.push_layout_child(
        tab,
        LayoutChildOptions::default().with_height_constraints(AxisConstraints::flexible(5, 8, 1)),
    );
    content.push_child(buttons);
    Dialog::responsive(WidgetId::new(739), "Wizard Demo")
        .with_palette_family(fvision::PaletteFamily::Primary)
        .with_help_ctx(366)
        .with_width_policy(
            AxisSizePolicy::new(AxisSizeTarget::Percent(60))
                .with_minimum(46)
                .with_maximum(72),
        )
        .with_height_policy(
            AxisSizePolicy::new(AxisSizeTarget::Content)
                .with_minimum(15)
                .with_maximum(24),
        )
        .with_viewport_margin(LayoutInsets::all(1))
        .with_child(content)
}

fn update_wizard_state(app: &mut Application, page: usize) {
    let page = page.min(2);
    let _ = app.root_mut().set_tab_active_page(WIZARD_TAB_ID, page);
    app.root_mut()
        .set_cmd_state([DEMO_WIZARD_PREV_COMMAND], page > 0);
    let next_label = if page == 2 { "~F~inish" } else { "~N~ext >" };
    let _ = app.root_mut().set_button_label(WIZARD_NEXT_ID, next_label);
    let _ = app
        .root_mut()
        .set_status_text(WidgetId::new(35), format!("Wizard page {}", page + 1));
}

fn handle_demo_command<I: fvision::InputDriver + ?Sized, O: fvision::OutputDriver + ?Sized>(
    app: &mut Application,
    command: CommandId,
    input: &mut I,
    output: &mut O,
    sample_file_path: &Path,
    fvui_inspection: &mut Option<FvuiInspection>,
) -> std::io::Result<bool> {
    if let Some(inspection) = fvui_inspection.as_mut()
        && inspection.dispatch(app, command)?
    {
        return Ok(true);
    }
    if command == CommandId::STATUS_PAUSE {
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            "Status dialog paused - editor windows still work",
        );
        return Ok(true);
    }
    if command == CommandId::STATUS_RESUME {
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("File editor path: {}", sample_file_path.display()),
        );
        return Ok(true);
    }
    if let Some((label, theme)) = demo_theme_for_command(command) {
        app.set_theme(theme);
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), format!("Palette switched to {label}"));
        return Ok(true);
    }
    if command == DEMO_COMMAND_PALETTE_COMMAND {
        let result =
            app.dispatch_command_palette_with_drivers(demo_command_palette(app), input, output)?;
        if let CommandPaletteDispatchResult::Bubbled(command)
        | CommandPaletteDispatchResult::Command(command) = result
        {
            return handle_demo_command(
                app,
                command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        if !matches!(result, CommandPaletteDispatchResult::Dispatched(_)) {
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Command palette canceled");
        }
        return Ok(true);
    }
    if command == DEMO_CONTROL_GALLERY_COMMAND {
        app.root_mut().push_child(control_gallery_dialog());
        app.root_mut()
            .disable_commands([DEMO_GALLERY_DISABLED_BUTTON_COMMAND]);
        app.root_mut().set_focus(WidgetId::new(703));
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            "Control gallery opened for palette inspection",
        );
        return Ok(true);
    }
    if command == DEMO_BORDER_BOX_COMMAND {
        app.root_mut().push_child(border_box_demo_dialog());
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), "BorderBox demo opened");
        return Ok(true);
    }
    if command == DEMO_WIZARD_COMMAND {
        app.root_mut().push_child(wizard_demo_dialog());
        update_wizard_state(app, 0);
        app.root_mut().set_focus(WIZARD_NEXT_ID);
        return Ok(true);
    }
    if command == DEMO_FVUI_COMMAND {
        *fvui_inspection = Some(open_fvui_inspection(app)?);
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), "Canonical .fvui 1.0 inspector mounted");
        return Ok(true);
    }
    if command == DEMO_WIZARD_PREV_COMMAND {
        let page = app.root().tab_active_page(WIZARD_TAB_ID).unwrap_or(0);
        update_wizard_state(app, page.saturating_sub(1));
        return Ok(true);
    }
    if command == DEMO_WIZARD_NEXT_COMMAND {
        let page = app.root().tab_active_page(WIZARD_TAB_ID).unwrap_or(0);
        if page >= 2 {
            let _ = app
                .root_mut()
                .handle_event(&Event::Command(CommandId::CLOSE));
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Wizard finished");
        } else {
            update_wizard_state(app, page + 1);
        }
        return Ok(true);
    }
    if command == CommandId::WINDOW_LIST {
        let result = app.window_list_with_drivers(input, output)?;
        if let WindowListResult::Command(command) = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let message = match &result {
            WindowListResult::Selected(entry) => format!("WindowList selected: {}", entry.title),
            WindowListResult::Cancel => "WindowList canceled".to_string(),
            WindowListResult::Dismissed => "WindowList dismissed".to_string(),
            WindowListResult::NoWindows => "WindowList found no windows".to_string(),
            WindowListResult::Command(_) => unreachable!("handled above"),
        };
        let _ = app.root_mut().set_status_text(WidgetId::new(35), message);
        return Ok(true);
    }
    if is_root_window_command(command) {
        if let Some(bubbled) = app.root_mut().handle_event(&Event::Command(command)) {
            return handle_demo_command(
                app,
                bubbled,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        return Ok(true);
    }
    if command == DEMO_MESSAGE_BOX_COMMAND {
        let result = app.message_box_with_drivers(
            MessageBox::new(
                WidgetId::new(500),
                "This is the standard FVision MessageBox helper.",
                MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
            )
            .with_palette_family(fvision::PaletteFamily::Secondary),
            input,
            output,
        )?;
        if let MessageBoxResult::Command(command) = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("MessageBox returned {:?}", result),
        );
        return Ok(true);
    }
    if command == DEMO_INPUT_BOX_COMMAND {
        let result = app.input_box_with_drivers(
            InputBox::new(WidgetId::new(520), "InputBox", "~N~ame", 24).with_text("FVision"),
            input,
            output,
        )?;
        if let InputBoxResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), format!("InputBox returned {:?}", result));
        return Ok(true);
    }
    if command == DEMO_FILE_DIALOG_COMMAND {
        let result = app.file_dialog_with_drivers(
            FileDialog::new(
                WidgetId::new(540),
                "*",
                "Öffnen",
                "Datei~n~ame",
                FileDialogOptions::OPEN_BUTTON | FileDialogOptions::CLEAR_BUTTON,
                9,
            )
            .with_captions(
                FileDialogCaptions::default()
                    .with_files("~D~ateien")
                    .with_open("Ö~f~fnen")
                    .with_replace("~E~rsetzen")
                    .with_clear("~L~eeren")
                    .with_cancel("~A~bbrechen")
                    .with_help("~H~ilfe"),
            ),
            input,
            output,
        )?;
        if let FileDialogResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let path = result.path();
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "FileDialog returned {:?}: {}",
                result,
                if path.is_empty() { "<empty>" } else { &path }
            ),
        );
        return Ok(true);
    }
    if command == DEMO_SAVE_AS_COMMAND {
        let result = app.save_as_with_drivers("demo.txt", 9, input, output)?;
        if let SaveAsResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let path = result.path();
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "SaveAs returned {}: {}",
                result.saved(),
                if path.is_empty() { "<empty>" } else { &path }
            ),
        );
        return Ok(true);
    }
    if command == DEMO_CHANGE_DIR_COMMAND {
        let result = app.select_dir_with_drivers(".", 10, input, output)?;
        if let SelectDirResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let directory = result.directory();
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "SelectDir returned {}: {}",
                result.selected(),
                if directory.is_empty() {
                    "<empty>"
                } else {
                    &directory
                }
            ),
        );
        return Ok(true);
    }
    if command == DEMO_LIST_DIALOG_COMMAND {
        let result = app.list_dialog_with_drivers(
            ListDialog::new(
                WidgetId::new(580),
                "List Dialog",
                "~I~tems",
                ["Alpha", "Beta", "Gamma", "Delta"],
                ListDialogOptions::NEW_EDIT_DELETE,
            ),
            input,
            output,
        )?;
        if let ListDialogResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let state = result.state();
        let selected_text = state
            .selected
            .and_then(|index| state.items.get(index))
            .map(String::as_str)
            .unwrap_or("<none>");
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "ListDialog returned {:?}: {} items, selected {}",
                result,
                state.items.len(),
                selected_text
            ),
        );
        return Ok(true);
    }
    if command == DEMO_COLORS_COMMAND {
        let result = app.edit_colors_with_drivers(input, output)?;
        if let EditColorsResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        if result.accepted() {
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Color dialog applied the edited theme");
        } else {
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Color dialog canceled");
        }
        return Ok(true);
    }
    if command == DEMO_SPECIAL_CHARS_COMMAND {
        let result = app.insert_special_character_with_drivers(
            SpecialCharDialog::new(WidgetId::new(590)).with_help_ctx(236),
            input,
            output,
        )?;
        if let InsertSpecialCharacterResult::Command { command, .. } = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            match result {
                InsertSpecialCharacterResult::Inserted(text) => {
                    let codepoints = text
                        .chars()
                        .map(|ch| format!("U+{:04X}", ch as u32))
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!("Inserted special char: {} ({})", text, codepoints)
                }
                InsertSpecialCharacterResult::AcceptedNotInserted(text) => {
                    let codepoints = text
                        .chars()
                        .map(|ch| format!("U+{:04X}", ch as u32))
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!(
                        "Picked special char but nothing accepted it: {} ({})",
                        text, codepoints
                    )
                }
                _ => "SpecialCharDialog canceled".to_string(),
            },
        );
        return Ok(true);
    }
    if command == DEMO_TIMED_BOX_COMMAND {
        let result = app.timed_message_box_with_drivers(
            TimedMessageBox::new(
                WidgetId::new(560),
                "This message box should cancel itself after the countdown reaches zero.",
                MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
                15,
            )
            .with_palette_family(fvision::PaletteFamily::Secondary),
            input,
            output,
        )?;
        if let MessageBoxResult::Command(command) = &result {
            return handle_demo_command(
                app,
                *command,
                input,
                output,
                sample_file_path,
                fvui_inspection,
            );
        }
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("TimedMessageBox returned {:?}", result),
        );
        return Ok(true);
    }
    if command == CommandId::FILTER_CHANGED {
        let query = app
            .root()
            .input_line_text_value(WidgetId::new(74))
            .unwrap_or_default();
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "FilterInput changed: {}",
                if query.is_empty() { "<empty>" } else { &query }
            ),
        );
        return Ok(true);
    }
    if command == DEMO_INSPECT_FILE_COMMAND {
        let preview = fs::read_to_string(sample_file_path)
            .ok()
            .and_then(|text| text.lines().next().map(str::to_string))
            .unwrap_or_else(|| "<unreadable>".to_string());
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("Saved file starts with: {}", preview),
        );
        return Ok(true);
    }
    if command == DEMO_BROWSE_COMMAND {
        let browse_text = app
            .root()
            .input_line_text_value(WidgetId::new(56))
            .unwrap_or_default();
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "BrowseButton fired with text: {}",
                if browse_text.is_empty() {
                    "<empty>"
                } else {
                    &browse_text
                }
            ),
        );
        return Ok(true);
    }
    if matches!(
        command,
        DEMO_RADIO_ANSI_COMMAND | DEMO_RADIO_VGA_COMMAND | DEMO_RADIO_DARK_COMMAND
    ) {
        let selected = app
            .root()
            .radio_buttons_selected_value(WidgetId::new(60))
            .unwrap_or(usize::MAX);
        let label = match selected {
            0 => "ANSI",
            1 => "VGA",
            2 => "Dark",
            _ => "<unknown>",
        };
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("CommandRadioButtons changed to: {}", label),
        );
        return Ok(true);
    }
    if matches!(
        command,
        DEMO_CHECK_LOG_COMMAND | DEMO_CHECK_SYNC_COMMAND | DEMO_CHECK_TRACE_COMMAND
    ) {
        let mask = app
            .root()
            .check_boxes_checked_mask_value(WidgetId::new(61))
            .unwrap_or(0);
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("CommandCheckBoxes mask is now: 0b{:03b}", mask),
        );
        return Ok(true);
    }
    if command == DEMO_ICON_COMMAND {
        let decimal = app
            .root()
            .input_line_text_value(WidgetId::new(63))
            .unwrap_or_default();
        let hex = app
            .root()
            .input_line_text_value(WidgetId::new(64))
            .unwrap_or_default();
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("CommandIcon fired. InputLongs: dec={decimal}, hex={hex}"),
        );
        return Ok(true);
    }
    if command == DEMO_GALLERY_BUTTON_COMMAND {
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), "Control gallery button command fired");
        return Ok(true);
    }
    if command == CommandId::QUIT
        || command == CommandId::CANCEL
        || command == CANCEL_DIALOG_COMMAND
    {
        return Ok(false);
    }
    Ok(true)
}

fn main() -> std::io::Result<()> {
    let sample_file_path = std::env::temp_dir().join("fvision_editor_demo_file.txt");
    fs::write(
        &sample_file_path,
        "File-backed editor demo\nPress F2 while this editor has focus.\nThen use File -> Inspect Saved Text.\n",
    )?;

    let mut app = Application::new("fvision demo", Rect::new(0, 0, 80, 24));
    // Keep the default color theme active here so palette work can be checked
    // across windows, dialogs, and popup menus in one screen.
    app.set_theme(Theme::default());
    let action_registry = demo_actions();
    app.set_action_registry(action_registry.clone());
    app.set_menu_bar(
        MenuBar::new(vec![
            MenuItem::submenu(
                "~F~ile",
                200,
                vec![
                    MenuItem::submenu("~S~amples", 220, sample_menu_items(&action_registry)),
                    MenuItem::separator(),
                    MenuItem::new("~Q~uit", CommandId::QUIT, 210).with_hotkey(
                        "F3",
                        KeyEvent {
                            code: KeyCode::Function(3),
                            modifiers: Modifiers::default(),
                        },
                    ),
                ],
            ),
            MenuItem::submenu("Displa~y~", 360, palette_menu_items()),
            MenuItem::submenu(
                "~W~indow",
                240,
                vec![
                    MenuItem::new("~T~ile", CommandId::TILE, 244),
                    MenuItem::new("C~a~scade", CommandId::CASCADE, 245),
                    MenuItem::new("Cl~o~se all", CommandId::CLOSE_ALL, 246),
                    MenuItem::new("Window ~L~ist", CommandId::WINDOW_LIST, 247),
                    MenuItem::separator(),
                    MenuItem::new("~H~ide", CommandId::HIDE, 248),
                    MenuItem::new("~C~lose", CommandId::CLOSE, 241).with_hotkey(
                        "Alt+F3",
                        KeyEvent {
                            code: KeyCode::Function(3),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                    ),
                    MenuItem::new("~N~ext", CommandId::NEXT, 238).with_hotkey(
                        "F6",
                        KeyEvent {
                            code: KeyCode::Function(6),
                            modifiers: Modifiers::default(),
                        },
                    ),
                    MenuItem::new("~P~revious", CommandId::PREV, 239).with_hotkey(
                        "Shift+F6",
                        KeyEvent {
                            code: KeyCode::Function(6),
                            modifiers: Modifiers {
                                shift: true,
                                ..Modifiers::default()
                            },
                        },
                    ),
                    MenuItem::new("~Z~oom", CommandId::ZOOM, 242).with_hotkey(
                        "F5",
                        KeyEvent {
                            code: KeyCode::Function(5),
                            modifiers: Modifiers::default(),
                        },
                    ),
                    MenuItem::new("~S~ize/Move", CommandId::RESIZE, 243).with_hotkey(
                        "Ctrl+F5",
                        KeyEvent {
                            code: KeyCode::Function(5),
                            modifiers: Modifiers {
                                control: true,
                                ..Modifiers::default()
                            },
                        },
                    ),
                ],
            ),
        ])
        .with_show_clock(true),
    );
    app.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(
                0,
                u16::MAX,
                demo_status_items(&action_registry),
            ))
            .with_action_hints(action_registry.clone())
            .with_hint_provider(hint_for_context),
    );

    let first_content = BorderBox::column(WidgetId::new(80))
        .with_padding(LayoutInsets::symmetric(1, 2))
        .with_child(StaticText::new(
            WidgetId::new(2),
            "FVision secondary window probe.\nPalette-driven passive text.",
        ));
    let first_window = Window::responsive(WidgetId::new(1), "Secondary Window")
        .with_width_policy(
            AxisSizePolicy::new(AxisSizeTarget::Percent(40))
                .with_minimum(30)
                .with_maximum(52),
        )
        .with_height_policy(
            AxisSizePolicy::new(AxisSizeTarget::Content)
                .with_minimum(10)
                .with_maximum(16),
        )
        .with_viewport_margin(LayoutInsets::all(1))
        .with_palette_family(fvision::PaletteFamily::Secondary)
        .with_child(first_content)
        .with_number(1)
        .with_help_ctx(346);

    let second_window =
        EditWindow::from_path_responsive(WidgetId::new(3), "Hosted FileEditor", &sample_file_path)?
            .with_width_policy(
                AxisSizePolicy::new(AxisSizeTarget::Percent(45))
                    .with_minimum(34)
                    .with_maximum(64),
            )
            .with_height_policy(
                AxisSizePolicy::new(AxisSizeTarget::Percent(50))
                    .with_minimum(12)
                    .with_maximum(28),
            )
            .with_viewport_margin(LayoutInsets::all(1))
            .with_number(2)
            .with_help_ctx(347);

    let mut editor_page = BorderBox::column(WidgetId::new(81)).with_spacing(1);
    editor_page.push_child(
        StaticText::new(
            WidgetId::new(51),
            "Standalone Editor widget.\nThis one is not wrapped in EditWindow.",
        )
        .with_help_ctx(342),
    );
    editor_page.push_layout_child(
        Editor::new(
            WidgetId::new(52),             "fn main() {\n    // struct inside comment stays comment\n    let type_name = \"struct in a string\";\n    let answer = 42;\n    /* block comment\n       struct still comment */\n    struct Demo;\n}",
        ).with_horizontal_scrollbar().with_vertical_scrollbar()
            .with_syntax_highlighter(fvision::RustLikeSyntaxHighlighter).with_help_ctx(342),
        LayoutChildOptions::default().with_height_constraints(AxisConstraints::flexible(5, 8, 1)),
    );
    let notes_page = BorderBox::column(WidgetId::new(82)).with_child(
        EditableListBox::new(
            WidgetId::new(58),
            [
                "Alpha item",
                "Beta item",
                "Gamma item",
                "Delta item",
                "Epsilon item",
                "Zeta item",
            ],
        )
        .with_vertical_scrollbar()
        .with_input_validator(InputValidator::filter(
            "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 -_",
        ))
        .with_help_ctx(348),
    );
    let mut color_page = BorderBox::grid(WidgetId::new(83), 2).with_spacing(1);
    color_page.push_layout_child(
        StaticText::new(WidgetId::new(56), "ColoredText and ParamText playground."),
        LayoutChildOptions::default().in_grid(0, 0).with_span(1, 2),
    );
    let color_rows: [(u16, WidgetNode, WidgetNode); 4] = [
        (
            1,
            StaticText::new(WidgetId::new(57), "$1E:").into(),
            ColoredText::new(WidgetId::new(66), "\u{3}Status / highlight sample", 0x1E).into(),
        ),
        (
            2,
            StaticText::new(WidgetId::new(60), "$4F:").into(),
            ColoredText::new(WidgetId::new(68), "\u{3}Warning / alert sample", 0x4F).into(),
        ),
        (
            3,
            StaticText::new(WidgetId::new(70), "RGB:").into(),
            ColoredText::new_with_colors(
                WidgetId::new(71),
                "\u{3}Custom RGB sample",
                fvision::Color::Rgb(0xFF, 0xF0, 0x80),
                fvision::Color::Rgb(0x20, 0x40, 0x90),
            )
            .into(),
        ),
        (
            4,
            StaticText::new(WidgetId::new(62), "Param:").into(),
            ParamText::new(WidgetId::new(72), "\u{3}%d samples, %s")
                .with_params(vec![
                    ParamTextArg::from(3),
                    ParamTextArg::from("formatted live"),
                ])
                .into(),
        ),
    ];
    for (row, label, value) in color_rows {
        color_page.push_layout_child(label, LayoutChildOptions::default().in_grid(row, 0));
        color_page.push_layout_child(value, LayoutChildOptions::default().in_grid(row, 1));
    }
    let advanced_page = BorderBox::column(WidgetId::new(84)).with_child(StaticText::new(
        WidgetId::new(55),
        "Disabled for state comparison.",
    ));
    let query_page = BorderBox::column(WidgetId::new(85))
        .with_spacing(1)
        .with_child(
            StaticText::new(
                WidgetId::new(75),
                "Prototype live filter field.\nType to emit CommandId::FILTER_CHANGED. Esc clears it.",
            )
            .with_help_ctx(357),
        )
        .with_child(FilterInput::new(WidgetId::new(74), 32).with_help_ctx(357));
    let tabs = Tab::with_pages(
        WidgetId::new(50),
        vec![
            TabPage::new("~E~ditor")
                .with_default_focus(WidgetId::new(52))
                .with_child(editor_page),
            TabPage::new("N~o~tes")
                .with_default_focus(WidgetId::new(58))
                .with_child(notes_page),
            TabPage::new("Colo~r~").with_child(color_page),
            TabPage::new("Ad~v~anced")
                .with_disabled(true)
                .with_child(advanced_page),
            TabPage::new("Q~u~ery")
                .with_default_focus(WidgetId::new(74))
                .with_child(query_page),
        ],
    )
    .with_render_mode(TabRenderMode::Compact)
    .with_help_ctx(341);

    let dialog = StatusDialog::new(
        WidgetId::new(5),
        "Editor Family Demo",
        StatusDialogFlags::ALL_BUTTONS,
    )
    .with_palette_family(fvision::PaletteFamily::Primary)
    .with_help_ctx(320)
    .with_child(
        StatusText::new(
            WidgetId::new(35),
            CommandId::new(300),
            format!("File editor path: {}", sample_file_path.display()),
        )
        .with_help_ctx(324),
    )
    .with_child(tabs);

    app.root_mut().push_child(first_window);
    app.root_mut().push_child(second_window);
    app.root_mut().push_child(dialog);
    app.root_mut().disable_commands([CommandId::STATUS_RESUME]);
    app.root_mut().set_focus(WidgetId::new(52));

    let mut driver = AutoHostDriver::autodetect();
    let (input, output) = driver.try_split()?;
    let mut fvui_inspection = None;
    app.run_command_loop_with_drivers(input, output, |app, command, input, output| {
        handle_demo_command(
            app,
            command,
            input,
            output,
            &sample_file_path,
            &mut fvui_inspection,
        )
    })?;

    Ok(())
}

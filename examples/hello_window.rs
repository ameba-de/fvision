use std::fs;
use std::path::Path;

use fvision::prelude::*;

const CM_QUIT: CommandId = CommandId::new(2);
const CM_CANCEL_DIALOG: CommandId = CommandId::new(41);
const CM_DEMO_MESSAGE_BOX: CommandId = CommandId::new(42);
const CM_DEMO_INPUT_BOX: CommandId = CommandId::new(43);
const CM_DEMO_FILE_DIALOG: CommandId = CommandId::new(44);
const CM_DEMO_SAVE_AS: CommandId = CommandId::new(45);
const CM_DEMO_CHANGE_DIR: CommandId = CommandId::new(46);
const CM_DEMO_INSPECT_FILE: CommandId = CommandId::new(47);
const CM_DEMO_BROWSE: CommandId = CommandId::new(48);
const CM_DEMO_RADIO_ANSI: CommandId = CommandId::new(49);
const CM_DEMO_RADIO_VGA: CommandId = CommandId::new(50);
const CM_DEMO_RADIO_DARK: CommandId = CommandId::new(51);
const CM_DEMO_CHECK_LOG: CommandId = CommandId::new(52);
const CM_DEMO_CHECK_SYNC: CommandId = CommandId::new(53);
const CM_DEMO_ICON: CommandId = CommandId::new(54);
const CM_DEMO_CHECK_TRACE: CommandId = CommandId::new(55);
const CM_DEMO_TIMED_BOX: CommandId = CommandId::new(56);
const CM_DEMO_LIST_DLG: CommandId = CommandId::new(57);
const CM_DEMO_COLORS: CommandId = CommandId::new(58);
const CM_DEMO_SPECIAL_CHARS: CommandId = CommandId::new(59);
const CM_DEMO_CONTROL_GALLERY: CommandId = CommandId::new(69);
const CM_DEMO_COMMAND_PALETTE: CommandId = CommandId::new(63);
const CM_THEME_TURBO_VISION: CommandId = CommandId::new(64);
const CM_THEME_MONOCHROME: CommandId = CommandId::new(65);
const CM_THEME_DARK_MODE: CommandId = CommandId::new(66);
const CM_DEMO_GALLERY_BUTTON: CommandId = CommandId::new(70);
const CM_DEMO_GALLERY_DISABLED_BUTTON: CommandId = CommandId::new(71);
const CM_DEMO_BORDER_BOX: CommandId = CommandId::new(72);
const CM_DEMO_WIZARD: CommandId = CommandId::new(73);
const CM_DEMO_WIZARD_PREV: CommandId = CommandId::new(74);
const CM_DEMO_WIZARD_NEXT: CommandId = CommandId::new(75);

const WIZARD_TAB_ID: WidgetId = WidgetId::new(740);
const WIZARD_PREV_ID: WidgetId = WidgetId::new(744);
const WIZARD_NEXT_ID: WidgetId = WidgetId::new(745);

fn hint_for_context(help_ctx: HelpContext) -> Option<std::borrow::Cow<'static, str>> {
    match help_ctx {
        200 => Some("Open the File menu from the menu bar.".into()),
        210 => Some("Quit the demo from the menu or with F3.".into()),
        220 => Some("Open a fake submenu tree for visual comparison with FV.".into()),
        238 => Some("Select the next top-level window or dialog, matching FV's F6 behavior.".into()),
        239 => Some("Select the previous top-level window or dialog, matching FV's Shift-F6 behavior.".into()),
        240 => Some("Open FV-style top-level window management commands.".into()),
        241 => Some("Close the active top-level window, matching FV's Alt+F3 behavior.".into()),
        242 => Some("Zoom or restore the active top-level window, matching FV's F5 behavior.".into()),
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
        342 => Some("Standalone Editor test bed inside an ordinary dialog tab page.".into()),
        343 => Some("Editable list-box playground: press Alt+E to edit the focused row.".into()),
        344 => Some("A file-backed editor window lives in the separate right-hand window.".into()),
        345 => Some("Use F2 on the file-backed editor, then inspect the saved text.".into()),
        346 => Some("This top-level EditWindow shows the integrated bottom indicator strip.".into()),
        347 => Some("This file-backed EditWindow should mirror the same shell chrome as the scratch editor.".into()),
        348 => Some("FV-style EditListBox: Alt+E edits the current row inline.".into()),
        349 => Some("BrowseInputLine test field: type text here before triggering the browse button.".into()),
        350 => Some("BrowseButton test: triggers a browse command and records the linked browse input history.".into()),
        351 => Some("CommandRadioButtons: changing the selected item emits that row's command.".into()),
        352 => Some("CommandCheckBoxes: toggling an item emits that row's command and keeps the bit mask available to the app.".into()),
        353 => Some("CommandIcon: a clickable static-text helper that emits a command on mouse-down.".into()),
        354 => Some("InputLong decimal field: blank is treated as zero and Tab is blocked while the value is outside its configured range.".into()),
        355 => Some("InputLong hex field: accepts $-style hex input and keeps the FV-style numeric filtering rules.".into()),
        356 => Some("ColoredText demo: the top rows use explicit DOS attributes, while the bottom row uses explicit RGB colors.".into()),
        357 => Some("Search/FilterInput prototype: every text change emits a live filter command, and Esc clears the field while it is non-empty.".into()),
        358 => Some("Command palette: type to filter demo commands, then press Enter to execute the selected one.".into()),
        360 => Some("Switch back to the classic Turbo Vision color palette.".into()),
        361 => Some("Switch to the monochrome palette with its reduced chrome and ASCII scrollbar arrows.".into()),
        362 => Some("Switch to the modern RGB dark palette.".into()),
        363 => Some("Open the palette editor for custom color experiments.".into()),
        364 => Some("Open a dense gallery of common controls for palette inspection.".into()),
        365 => Some("Open a focused demo of single and double BorderBox rendering.".into()),
        366 => Some("Open a three-step headless notebook wizard.".into()),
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
        .filter(|entry| entry.command() != CM_DEMO_COMMAND_PALETTE);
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
            sample_action("Message ~B~ox", CM_DEMO_MESSAGE_BOX, 226)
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
                .with_status_hint("Open the standard FV-style MessageBox helper")
                .with_keyword("dialog"),
        )
        .with_action(
            sample_action("~I~nput Box", CM_DEMO_INPUT_BOX, 227)
                .with_status_hint("Open the standard FV-style InputBox helper"),
        )
        .with_action(
            sample_action("~F~ile Dialog", CM_DEMO_FILE_DIALOG, 228)
                .with_status_hint("Open the standard FV-style FileDialog helper"),
        )
        .with_action(
            sample_action("Save ~A~s", CM_DEMO_SAVE_AS, 229)
                .with_status_hint("Open the standard FV-style Save As helper"),
        )
        .with_action(
            sample_action("Change ~D~ir", CM_DEMO_CHANGE_DIR, 230)
                .with_status_hint("Open the standard FV-style Change Directory helper"),
        )
        .with_action(
            sample_action("Timed ~M~sg Box", CM_DEMO_TIMED_BOX, 233).with_status_hint(
                "Open the FV-style timed message box helper and watch the countdown cancel it automatically.",
            ),
        )
        .with_action(
            sample_action("~L~ist Dialog", CM_DEMO_LIST_DLG, 234)
                .with_status_hint("Open the FV-style editable list dialog helper"),
        )
        .with_action(
            sample_action("Control ~G~allery", CM_DEMO_CONTROL_GALLERY, 364)
                .with_status_hint("Open a dense dialog of common controls for palette inspection")
                .with_keyword("controls")
                .with_keyword("palette"),
        )
        .with_action(
            sample_action("Bo~r~der Demo", CM_DEMO_BORDER_BOX, 365)
                .with_status_hint("Open a focused demo of single and double bordered boxes")
                .with_keyword("border")
                .with_keyword("box"),
        )
        .with_action(
            sample_action("Wi~z~ard Demo", CM_DEMO_WIZARD, 366)
                .with_status_hint("Open a headless notebook wizard")
                .with_keyword("wizard")
                .with_keyword("notebook"),
        )
        .with_action(
            sample_action("C~o~lors", CM_DEMO_COLORS, 235)
                .with_status_hint("Open the FV-style color dialog and apply a custom palette/theme"),
        )
        .with_action(
            sample_action("Special ~C~hars", CM_DEMO_SPECIAL_CHARS, 236)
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
            sample_action("Command ~P~alette", CM_DEMO_COMMAND_PALETTE, 237)
                .with_status_hint("Open the live-filtered command palette and execute one of the demo commands"),
        )
        .with_action(
            sample_action("~S~ave File Editor", CM_SAVE, 231)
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
            sample_action("Inspect Saved ~T~ext", CM_DEMO_INSPECT_FILE, 232)
                .with_status_hint("Read back the demo file from disk")
                .with_keyword("file-backed editor"),
        )
}

fn sample_menu_items(actions: &ActionRegistry) -> Vec<MenuItem> {
    let mut items = actions.menu_leaf_items([
        CM_DEMO_MESSAGE_BOX,
        CM_DEMO_INPUT_BOX,
        CM_DEMO_FILE_DIALOG,
        CM_DEMO_SAVE_AS,
        CM_DEMO_CHANGE_DIR,
        CM_DEMO_TIMED_BOX,
        CM_DEMO_LIST_DLG,
        CM_DEMO_CONTROL_GALLERY,
        CM_DEMO_BORDER_BOX,
        CM_DEMO_WIZARD,
        CM_DEMO_COLORS,
        CM_DEMO_SPECIAL_CHARS,
        CM_DEMO_COMMAND_PALETTE,
        CM_SAVE,
        CM_DEMO_INSPECT_FILE,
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
        MenuItem::new("~T~urbo Vision", CM_THEME_TURBO_VISION, 360),
        MenuItem::new("~M~onochrome", CM_THEME_MONOCHROME, 361),
        MenuItem::new("~D~ark Mode", CM_THEME_DARK_MODE, 362),
        MenuItem::separator(),
        MenuItem::new("Edit ~C~olors...", CM_DEMO_COLORS, 363),
    ]
}

fn demo_status_items(action_registry: &ActionRegistry) -> Vec<StatusItem> {
    let mut items = vec![StatusItem::new(
        "~Q~uit",
        KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        },
        CM_QUIT,
    )];
    items.extend(action_registry.status_items([CM_DEMO_MESSAGE_BOX]));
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
            CM_DEMO_INPUT_BOX,
        ),
        StatusItem::new(
            "F2 Save",
            KeyEvent {
                code: KeyCode::Function(2),
                modifiers: Modifiers::default(),
            },
            CM_SAVE,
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
        StatusItem::new(
            "~L~ist",
            KeyEvent {
                code: KeyCode::Char('l'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            CM_DEMO_LIST_DLG,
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
            CM_DEMO_COMMAND_PALETTE,
        ),
    ]);
    items.extend(action_registry.status_items([CM_DEMO_SPECIAL_CHARS]));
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
            CM_DEMO_TIMED_BOX,
        ),
        StatusItem::new(
            "~N~ext",
            KeyEvent {
                code: KeyCode::Function(6),
                modifiers: Modifiers::default(),
            },
            CM_NEXT,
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
            CM_PREV,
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
            CM_CLOSE,
        ),
        StatusItem::new(
            "~Z~oom",
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers::default(),
            },
            CM_ZOOM,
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
            CM_RESIZE,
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
            .take(13)
            .map(MenuItem::command_id)
            .collect::<Vec<_>>();

        assert_eq!(
            commands,
            vec![
                Some(CM_DEMO_MESSAGE_BOX),
                Some(CM_DEMO_INPUT_BOX),
                Some(CM_DEMO_FILE_DIALOG),
                Some(CM_DEMO_SAVE_AS),
                Some(CM_DEMO_CHANGE_DIR),
                Some(CM_DEMO_TIMED_BOX),
                Some(CM_DEMO_LIST_DLG),
                Some(CM_DEMO_CONTROL_GALLERY),
                Some(CM_DEMO_COLORS),
                Some(CM_DEMO_SPECIAL_CHARS),
                Some(CM_DEMO_COMMAND_PALETTE),
                Some(CM_SAVE),
                Some(CM_DEMO_INSPECT_FILE),
            ]
        );
        assert!(
            items
                .iter()
                .take(13)
                .all(|item| item.submenu_items().is_none())
        );
        assert_eq!(items[13].command_id(), None);
        assert_eq!(items[14].text(), "Cascad~e~");
        assert!(items[14].submenu_items().is_some());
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
                .action(CM_DEMO_MESSAGE_BOX)
                .and_then(CommandAction::full_label),
            Some("File / Samples / Message Box")
        );
        assert_eq!(items[0].text(), "Message ~B~ox");
        assert_eq!(items[0].command_id(), Some(CM_DEMO_MESSAGE_BOX));
        assert!(items[0].submenu_items().is_none());
    }

    #[test]
    fn sample_action_hints_cover_migrated_contexts() {
        let actions = demo_actions();

        assert_eq!(
            actions.hint_for_context(227).as_deref(),
            Some("Open the standard FV-style InputBox helper")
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

        handle_demo_command(
            &mut app,
            CM_THEME_MONOCHROME,
            &mut input,
            &mut output,
            sample_file_path,
        )
        .expect("monochrome switch succeeds");
        assert_eq!(app.root().theme().mode, ThemeMode::Monochrome);

        handle_demo_command(
            &mut app,
            CM_THEME_DARK_MODE,
            &mut input,
            &mut output,
            sample_file_path,
        )
        .expect("dark switch succeeds");
        assert_eq!(app.root().theme().mode, ThemeMode::Dark);

        handle_demo_command(
            &mut app,
            CM_THEME_TURBO_VISION,
            &mut input,
            &mut output,
            sample_file_path,
        )
        .expect("classic switch succeeds");
        assert_eq!(app.root().theme().mode, ThemeMode::Color);
    }

    #[test]
    fn control_gallery_command_bubbles_through_root() {
        let mut app = Application::new("test", Rect::new(0, 0, 40, 12));

        assert_eq!(
            app.root_mut()
                .handle_event(&Event::Command(CM_DEMO_CONTROL_GALLERY)),
            Some(CM_DEMO_CONTROL_GALLERY)
        );
    }
}

fn is_root_window_command(command: CommandId) -> bool {
    matches!(
        command,
        CM_TILE | CM_CASCADE | CM_CLOSE_ALL | CM_HIDE | CM_CLOSE | CM_ZOOM | CM_RESIZE
    )
}

fn demo_theme_for_command(command: CommandId) -> Option<(&'static str, Theme)> {
    match command {
        CM_THEME_TURBO_VISION => Some(("Turbo Vision", Theme::color())),
        CM_THEME_MONOCHROME => Some(("Monochrome", Theme::monochrome())),
        CM_THEME_DARK_MODE => Some(("Dark Mode", Theme::dark())),
        _ => None,
    }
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

    Dialog::new(
        WidgetId::new(700),
        "Control Gallery",
        Rect::new(3, 1, 74, 22),
    )
    .with_palette_family(fvision::PaletteFamily::Primary)
    .with_help_ctx(364)
    .with_child(
        StaticText::new(
            WidgetId::new(701),
            Rect::new(3, 1, 58, 2),
            "Palette inspection gallery.\nSwitch palettes while this window remains open.",
        )
        .with_help_ctx(364)
        .into(),
    )
    .with_child(
        Label::new(WidgetId::new(702), Rect::new(3, 3, 12, 1), "~N~ame")
            .with_link(WidgetId::new(703))
            .with_help_ctx(364)
            .into(),
    )
    .with_child(
        InputLine::new(WidgetId::new(703), Rect::new(3, 4, 17, 1), 32)
            .with_text("sample")
            .with_help_ctx(364)
            .into(),
    )
    .with_child(
        Label::new(WidgetId::new(704), Rect::new(24, 3, 12, 1), "~M~ode")
            .with_link(WidgetId::new(705))
            .with_help_ctx(364)
            .into(),
    )
    .with_child(
        DropDown::new(
            WidgetId::new(705),
            Rect::new(24, 4, 18, 1),
            ["Classic", "Monochrome", "Dark Mode"],
        )
        .with_selected(2)
        .with_help_ctx(364)
        .into(),
    )
    .with_child(StaticText::new(WidgetId::new(706), Rect::new(3, 6, 10, 1), "Progress").into())
    .with_child(
        ProgressBar::new(WidgetId::new(707), Rect::new(14, 6, 28, 1), 0, 100)
            .with_position(63)
            .with_label(true)
            .with_help_ctx(335)
            .into(),
    )
    .with_child(StaticText::new(WidgetId::new(708), Rect::new(3, 8, 8, 1), "Gauges").into())
    .with_child(
        Gauge::new(WidgetId::new(709), Rect::new(11, 8, 5, 1), 0, 100)
            .with_current(63)
            .with_help_ctx(336)
            .into(),
    )
    .with_child(
        PercentGauge::new(WidgetId::new(710), Rect::new(18, 8, 7, 1), 0, 100)
            .with_current(63)
            .with_help_ctx(337)
            .into(),
    )
    .with_child(
        BarGauge::new(WidgetId::new(711), Rect::new(27, 8, 15, 1), 0, 100)
            .with_current(63)
            .with_help_ctx(338)
            .into(),
    )
    .with_child(
        ArrowGauge::new(WidgetId::new(712), Rect::new(44, 8, 4, 1), 0, 100, true)
            .with_current(63)
            .with_help_ctx(339)
            .into(),
    )
    .with_child(
        SpinnerGauge::new(WidgetId::new(713), Rect::new(54, 8, 1, 1))
            .with_current(3)
            .with_help_ctx(340)
            .into(),
    )
    .with_child(StaticText::new(WidgetId::new(714), Rect::new(3, 10, 8, 1), "List").into())
    .with_child(
        ListBox::new(
            WidgetId::new(715),
            Rect::new(3, 11, 18, 5),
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
        .with_horizontal_scrollbar()
        .with_help_ctx(343)
        .into(),
    )
    .with_child(StaticText::new(WidgetId::new(716), Rect::new(24, 10, 8, 1), "Tree").into())
    .with_child(
        TreeView::new(WidgetId::new(717), Rect::new(24, 11, 20, 5), tree)
            .with_vertical_scrollbar()
            .with_horizontal_scrollbar()
            .with_help_ctx(364)
            .into(),
    )
    .with_child(StaticText::new(WidgetId::new(718), Rect::new(49, 3, 10, 1), "Radio").into())
    .with_child(
        RadioButtons::new(
            WidgetId::new(719),
            Rect::new(49, 4, 18, 3),
            ["~A~lpha", "~B~eta", "~G~amma"],
        )
        .with_selected(1)
        .with_disabled_item(2)
        .with_help_ctx(364)
        .into(),
    )
    .with_child(StaticText::new(WidgetId::new(720), Rect::new(49, 8, 10, 1), "Checks").into())
    .with_child(
        CheckBoxes::new(
            WidgetId::new(721),
            Rect::new(49, 9, 18, 3),
            ["~L~og", "~S~ync", "~T~race"],
        )
        .with_checked_item(0)
        .with_checked_item(2)
        .with_disabled_item(1)
        .with_help_ctx(364)
        .into(),
    )
    .with_child(StaticText::new(WidgetId::new(722), Rect::new(49, 13, 10, 1), "Multi").into())
    .with_child(
        MultiCheckBoxes::new(
            WidgetId::new(723),
            Rect::new(49, 14, 18, 3),
            ["Off", "Warn", "Full"],
            2,
            " -+",
        )
        .with_value(0b10_01_00)
        .with_selected(1)
        .with_help_ctx(364)
        .into(),
    )
    .with_child(
        Button::new(
            WidgetId::new(724),
            Rect::new(13, 18, 11, 2),
            "~D~efault",
            CM_DEMO_GALLERY_BUTTON,
        )
        .default()
        .with_help_ctx(364)
        .into(),
    )
    .with_child(
        Button::new(
            WidgetId::new(725),
            Rect::new(30, 18, 11, 2),
            "~N~ormal",
            CM_DEMO_GALLERY_BUTTON,
        )
        .with_help_ctx(364)
        .into(),
    )
    .with_child(
        Button::new(
            WidgetId::new(726),
            Rect::new(47, 18, 12, 2),
            "~D~isabled",
            CM_DEMO_GALLERY_DISABLED_BUTTON,
        )
        .with_help_ctx(364)
        .into(),
    )
}

fn border_box_demo_dialog() -> Dialog {
    Dialog::new(WidgetId::new(730), "Border Demo", Rect::new(8, 3, 58, 17))
        .with_palette_family(fvision::PaletteFamily::Primary)
        .with_help_ctx(365)
        .with_child(
            BorderBox::new(
                WidgetId::new(731),
                Rect::new(4, 2, 18, 6),
                BorderBoxBorder::DoubleBorder,
            )
            .with_help_ctx(365)
            .into(),
        )
        .with_child(
            BorderBox::new(
                WidgetId::new(732),
                Rect::new(28, 2, 18, 6),
                BorderBoxBorder::SingleBorder,
            )
            .with_help_ctx(365)
            .into(),
        )
        .with_child(
            BorderBox::new(
                WidgetId::new(733),
                Rect::new(4, 10, 18, 1),
                BorderBoxBorder::DoubleBorder,
            )
            .with_help_ctx(365)
            .into(),
        )
        .with_child(
            BorderBox::new(
                WidgetId::new(734),
                Rect::new(28, 10, 18, 1),
                BorderBoxBorder::SingleBorder,
            )
            .with_help_ctx(365)
            .into(),
        )
        .with_child(
            BorderBox::new(
                WidgetId::new(735),
                Rect::new(49, 2, 1, 6),
                BorderBoxBorder::DoubleBorder,
            )
            .with_help_ctx(365)
            .into(),
        )
        .with_child(
            BorderBox::new(
                WidgetId::new(736),
                Rect::new(52, 2, 1, 6),
                BorderBoxBorder::SingleBorder,
            )
            .with_help_ctx(365)
            .into(),
        )
}

fn wizard_demo_dialog() -> Dialog {
    Dialog::new(WidgetId::new(739), "Wizard Demo", Rect::new(14, 4, 52, 15))
        .with_palette_family(fvision::PaletteFamily::Primary)
        .with_help_ctx(366)
        .with_child(
            Tab::new(
                WIZARD_TAB_ID,
                Rect::new(4, 3, 44, 5),
                vec![
                    TabPage::new("Page 1").with_child(
                        StaticText::new(
                            WidgetId::new(741),
                            Rect::new(0, 0, 42, 3),
                            "Page 1\nCollect the first pieces of information here.",
                        )
                        .with_help_ctx(366)
                        .into(),
                    ),
                    TabPage::new("Page 2").with_child(
                        StaticText::new(
                            WidgetId::new(742),
                            Rect::new(0, 0, 42, 3),
                            "Page 2\nThis page is switched in programmatically.",
                        )
                        .with_help_ctx(366)
                        .into(),
                    ),
                    TabPage::new("Page 3").with_child(
                        StaticText::new(
                            WidgetId::new(743),
                            Rect::new(0, 0, 42, 3),
                            "Page 3\nThe Next button becomes Finish on this step.",
                        )
                        .with_help_ctx(366)
                        .into(),
                    ),
                ],
            )
            .with_render_mode(TabRenderMode::Headless)
            .with_help_ctx(366)
            .into(),
        )
        .with_child(
            Button::new(
                WIZARD_PREV_ID,
                Rect::new(17, 10, 11, 2),
                "< ~P~rev",
                CM_DEMO_WIZARD_PREV,
            )
            .with_help_ctx(366)
            .into(),
        )
        .with_child(
            Button::new(
                WIZARD_NEXT_ID,
                Rect::new(31, 10, 12, 2),
                "~N~ext >",
                CM_DEMO_WIZARD_NEXT,
            )
            .default()
            .with_help_ctx(366)
            .into(),
        )
}

fn update_wizard_state(app: &mut Application, page: usize) {
    let page = page.min(2);
    let _ = app.root_mut().set_tab_active_page(WIZARD_TAB_ID, page);
    app.root_mut()
        .set_cmd_state([CM_DEMO_WIZARD_PREV], page > 0);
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
) -> std::io::Result<bool> {
    if command == CM_STATUS_PAUSE {
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            "Status dialog paused - editor windows still work",
        );
        return Ok(true);
    }
    if command == CM_STATUS_RESUME {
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
    if command == CM_DEMO_COMMAND_PALETTE {
        let result =
            app.dispatch_command_palette_with_drivers(demo_command_palette(app), input, output)?;
        if let CommandPaletteDispatchResult::Bubbled(command)
        | CommandPaletteDispatchResult::Command(command) = result
        {
            return handle_demo_command(app, command, input, output, sample_file_path);
        }
        if !matches!(result, CommandPaletteDispatchResult::Dispatched(_)) {
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Command palette canceled");
        }
        return Ok(true);
    }
    if command == CM_DEMO_CONTROL_GALLERY {
        app.root_mut().push_child(control_gallery_dialog().into());
        app.root_mut()
            .disable_commands([CM_DEMO_GALLERY_DISABLED_BUTTON]);
        app.root_mut().set_focus(WidgetId::new(703));
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            "Control gallery opened for palette inspection",
        );
        return Ok(true);
    }
    if command == CM_DEMO_BORDER_BOX {
        app.root_mut().push_child(border_box_demo_dialog().into());
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), "BorderBox demo opened");
        return Ok(true);
    }
    if command == CM_DEMO_WIZARD {
        app.root_mut().push_child(wizard_demo_dialog().into());
        update_wizard_state(app, 0);
        app.root_mut().set_focus(WIZARD_NEXT_ID);
        return Ok(true);
    }
    if command == CM_DEMO_WIZARD_PREV {
        let page = app.root().tab_active_page(WIZARD_TAB_ID).unwrap_or(0);
        update_wizard_state(app, page.saturating_sub(1));
        return Ok(true);
    }
    if command == CM_DEMO_WIZARD_NEXT {
        let page = app.root().tab_active_page(WIZARD_TAB_ID).unwrap_or(0);
        if page >= 2 {
            let _ = app.root_mut().handle_event(&Event::Command(CM_CLOSE));
            let _ = app
                .root_mut()
                .set_status_text(WidgetId::new(35), "Wizard finished");
        } else {
            update_wizard_state(app, page + 1);
        }
        return Ok(true);
    }
    if command == CM_WINDOW_LIST {
        let result = app.window_list_with_drivers(input, output)?;
        let message = match &result {
            WindowListResult::Selected(entry) => format!("WindowList selected: {}", entry.title),
            WindowListResult::Cancel => "WindowList canceled".to_string(),
            WindowListResult::Dismissed => "WindowList dismissed".to_string(),
            WindowListResult::NoWindows => "WindowList found no windows".to_string(),
        };
        let _ = app.root_mut().set_status_text(WidgetId::new(35), message);
        return Ok(true);
    }
    if is_root_window_command(command) {
        if let Some(bubbled) = app.root_mut().handle_event(&Event::Command(command)) {
            return handle_demo_command(app, bubbled, input, output, sample_file_path);
        }
        return Ok(true);
    }
    if command == CM_DEMO_MESSAGE_BOX {
        let result = app.message_box_with_drivers(
            MessageBox::new(
                WidgetId::new(500),
                "This is the standard FV-style MessageBox helper.",
                MF_INFORMATION | MF_OK_BUTTON,
            )
            .with_palette_family(fvision::PaletteFamily::Secondary),
            input,
            output,
        )?;
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("MessageBox returned {:?}", result),
        );
        return Ok(true);
    }
    if command == CM_DEMO_INPUT_BOX {
        let result = app.input_box_with_drivers(
            InputBox::new(WidgetId::new(520), "InputBox", "~N~ame", 24).with_text("Turbo Vision"),
            input,
            output,
        )?;
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), format!("InputBox returned {:?}", result));
        return Ok(true);
    }
    if command == CM_DEMO_FILE_DIALOG {
        let result = app.file_dialog_with_drivers(
            FileDialog::new(
                WidgetId::new(540),
                "*",
                "Öffnen",
                "Datei~n~ame",
                FD_OPEN_BUTTON | FD_CLEAR_BUTTON,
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
    if command == CM_DEMO_SAVE_AS {
        let result = app.save_as_with_drivers("demo.txt", 9, input, output)?;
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
    if command == CM_DEMO_CHANGE_DIR {
        let result = app.select_dir_with_drivers(".", 10, input, output)?;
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
    if command == CM_DEMO_LIST_DLG {
        let result = app.list_dialog_with_drivers(
            ListDlg::new(
                WidgetId::new(580),
                "List Dialog",
                "~I~tems",
                ["Alpha", "Beta", "Gamma", "Delta"],
                LD_NEW_EDIT_DELETE,
            ),
            input,
            output,
        )?;
        let state = result.state();
        let selected_text = state
            .selected
            .and_then(|index| state.items.get(index))
            .map(String::as_str)
            .unwrap_or("<none>");
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!(
                "ListDlg returned {:?}: {} items, selected {}",
                result,
                state.items.len(),
                selected_text
            ),
        );
        return Ok(true);
    }
    if command == CM_DEMO_COLORS {
        let result = app.edit_colors_with_drivers(input, output)?;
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
    if command == CM_DEMO_SPECIAL_CHARS {
        let result = app.insert_special_character_with_drivers(
            SpecialCharDialog::new(WidgetId::new(590)).with_help_ctx(236),
            input,
            output,
        )?;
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
    if command == CM_DEMO_TIMED_BOX {
        let result = app.timed_message_box_with_drivers(
            TimedMessageBox::new(
                WidgetId::new(560),
                "This message box should cancel itself after the countdown reaches zero.",
                MF_INFORMATION | MF_OK_BUTTON,
                15,
            )
            .with_palette_family(fvision::PaletteFamily::Secondary),
            input,
            output,
        )?;
        let _ = app.root_mut().set_status_text(
            WidgetId::new(35),
            format!("TimedMessageBox returned {:?}", result),
        );
        return Ok(true);
    }
    if command == CM_FILTER_CHANGED {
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
    if command == CM_DEMO_INSPECT_FILE {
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
    if command == CM_DEMO_BROWSE {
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
        CM_DEMO_RADIO_ANSI | CM_DEMO_RADIO_VGA | CM_DEMO_RADIO_DARK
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
        CM_DEMO_CHECK_LOG | CM_DEMO_CHECK_SYNC | CM_DEMO_CHECK_TRACE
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
    if command == CM_DEMO_ICON {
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
    if command == CM_DEMO_GALLERY_BUTTON {
        let _ = app
            .root_mut()
            .set_status_text(WidgetId::new(35), "Control gallery button command fired");
        return Ok(true);
    }
    if command == CM_QUIT || command == CM_CANCEL || command == CM_CANCEL_DIALOG {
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
    app.set_menu_bar(
        MenuBar::new(vec![
            MenuItem::submenu(
                "~F~ile",
                200,
                vec![
                    MenuItem::submenu("~S~amples", 220, sample_menu_items(&action_registry)),
                    MenuItem::separator(),
                    MenuItem::new("~Q~uit", CM_QUIT, 210).with_hotkey(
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
                    MenuItem::new("~T~ile", CM_TILE, 244),
                    MenuItem::new("C~a~scade", CM_CASCADE, 245),
                    MenuItem::new("Cl~o~se all", CM_CLOSE_ALL, 246),
                    MenuItem::new("Window ~L~ist", CM_WINDOW_LIST, 247),
                    MenuItem::separator(),
                    MenuItem::new("~H~ide", CM_HIDE, 248),
                    MenuItem::new("~C~lose", CM_CLOSE, 241).with_hotkey(
                        "Alt+F3",
                        KeyEvent {
                            code: KeyCode::Function(3),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                    ),
                    MenuItem::new("~N~ext", CM_NEXT, 238).with_hotkey(
                        "F6",
                        KeyEvent {
                            code: KeyCode::Function(6),
                            modifiers: Modifiers::default(),
                        },
                    ),
                    MenuItem::new("~P~revious", CM_PREV, 239).with_hotkey(
                        "Shift+F6",
                        KeyEvent {
                            code: KeyCode::Function(6),
                            modifiers: Modifiers {
                                shift: true,
                                ..Modifiers::default()
                            },
                        },
                    ),
                    MenuItem::new("~Z~oom", CM_ZOOM, 242).with_hotkey(
                        "F5",
                        KeyEvent {
                            code: KeyCode::Function(5),
                            modifiers: Modifiers::default(),
                        },
                    ),
                    MenuItem::new("~S~ize/Move", CM_RESIZE, 243).with_hotkey(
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

    let first_window = Window::new(
        WidgetId::new(1),
        "Secondary Window",
        Rect::new(4, 2, 32, 10),
    )
    .with_palette_family(fvision::PaletteFamily::Secondary)
    .with_child(
        StaticText::new(
            WidgetId::new(2),
            Rect::new(2, 2, 24, 2),
            "FV-style secondary window probe.\nPalette-driven passive text.",
        )
        .into(),
    )
    .with_number(1)
    .with_help_ctx(346);

    let second_window = EditWindow::from_path(
        WidgetId::new(3),
        "Hosted FileEditor",
        Rect::new(40, 2, 36, 12),
        &sample_file_path,
    )?
    .with_number(2)
    .with_help_ctx(347);

    let tabs = Tab::new(
        WidgetId::new(50),
        Rect::new(3, 4, 52, 13),
        vec![
            TabPage::new("~E~ditor")
                .with_default_focus(WidgetId::new(52))
                .with_child(
                    StaticText::new(
                        WidgetId::new(51),
                        Rect::new(2, 1, 42, 2),
                        "Standalone Editor widget.\nThis one is not wrapped in EditWindow.",
                    )
                    .with_help_ctx(342)
                    .into(),
                )
                .with_child(
                    Editor::new(
                        WidgetId::new(52),
                        Rect::new(2, 4, 42, 5),
                        "Standalone Editor page\n\nUse arrows, selection, and typing here.\nA fourth line helps test vertical scrolling.\nA fifth line helps too.\nThis final line should still be reachable.",
                    )
                        .with_horizontal_scrollbar()
                        .with_vertical_scrollbar()
                        .with_help_ctx(342)
                        .into(),
                ),
            TabPage::new("N~o~tes")
                .with_default_focus(WidgetId::new(58))
                .with_child(
                    EditListBox::new(
                        WidgetId::new(58),
                        Rect::new(2, 1, 42, 7),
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
                    .with_help_ctx(348)
                    .into(),
                ),
            TabPage::new("Colo~r~")
                .with_child(
                    ScrollArea::new(WidgetId::new(73), Rect::new(2, 1, 42, 8))
                        .with_help_ctx(356)
                        .with_child(
                            StaticText::new(
                                WidgetId::new(56),
                                Rect::new(0, 0, 38, 2),
                                "ColoredText and ParamText playground.\nScroll this area if the lower rows are clipped.",
                            )
                            .with_help_ctx(356)
                            .into(),
                        )
                        .with_child(
                            StaticText::new(WidgetId::new(57), Rect::new(0, 3, 10, 1), "$1E:")
                                .into(),
                        )
                        .with_child(
                            ColoredText::new(
                                WidgetId::new(66),
                                Rect::new(11, 3, 29, 1),
                                "\u{3}Status / highlight sample",
                                0x1E,
                            )
                            .with_help_ctx(356)
                            .into(),
                        )
                        .with_child(
                            StaticText::new(WidgetId::new(60), Rect::new(0, 5, 10, 1), "$4F:")
                                .into(),
                        )
                        .with_child(
                            ColoredText::new(
                                WidgetId::new(68),
                                Rect::new(11, 5, 29, 1),
                                "\u{3}Warning / alert sample",
                                0x4F,
                            )
                            .with_help_ctx(356)
                            .into(),
                        )
                        .with_child(
                            StaticText::new(WidgetId::new(70), Rect::new(0, 7, 10, 1), "RGB:")
                                .into(),
                        )
                        .with_child(
                            ColoredText::new_with_colors(
                                WidgetId::new(71),
                                Rect::new(11, 7, 29, 1),
                                "\u{3}Custom RGB sample",
                                fvision::Color::Rgb(0xFF, 0xF0, 0x80),
                                fvision::Color::Rgb(0x20, 0x40, 0x90),
                            )
                            .with_help_ctx(356)
                            .into(),
                        )
                        .with_child(
                            StaticText::new(WidgetId::new(62), Rect::new(0, 9, 10, 1), "Param:")
                                .with_help_ctx(356)
                                .into(),
                        )
                        .with_child(
                            ParamText::new(
                                WidgetId::new(72),
                                Rect::new(11, 9, 29, 1),
                                "\u{3}%d samples, %s",
                            )
                            .with_params(vec![
                                ParamTextArg::from(3),
                                ParamTextArg::from("formatted live"),
                            ])
                            .with_help_ctx(356)
                            .into(),
                        )
                        .into(),
                ),
            TabPage::new("Ad~v~anced")
                .with_disabled(true)
                .with_child(
                    StaticText::new(
                        WidgetId::new(55),
                        Rect::new(2, 2, 28, 1),
                        "Disabled for state comparison.",
                    )
                    .into(),
                ),
            TabPage::new("Q~u~ery")
                .with_default_focus(WidgetId::new(74))
                .with_child(
                    StaticText::new(
                        WidgetId::new(75),
                        Rect::new(2, 1, 40, 2),
                        "Prototype live filter field.\nType to emit CM_FILTER_CHANGED. Esc clears it.",
                    )
                    .with_help_ctx(357)
                    .into(),
                )
                .with_child(
                    FilterInput::new(WidgetId::new(74), Rect::new(2, 4, 42, 1), 32)
                        .with_help_ctx(357)
                        .into(),
                ),
        ],
    )
    .with_render_mode(TabRenderMode::Compact)
    .with_help_ctx(341);

    let dialog = StatusDialog::new(
        WidgetId::new(5),
        "Editor Family Demo",
        Rect::new(0, 0, 60, 23),
        SD_ALL_BUTTONS,
    )
    .with_palette_family(fvision::PaletteFamily::Primary)
    .with_help_ctx(320)
    .with_child(
        StatusText::new(
            WidgetId::new(35),
            Rect::new(3, 2, 52, 1),
            CommandId::new(300),
            format!("File editor path: {}", sample_file_path.display()),
        )
        .with_help_ctx(324)
        .into(),
    )
    .with_child(tabs.into());

    app.root_mut().push_child(first_window.into());
    app.root_mut().push_child(second_window.into());
    app.root_mut().push_child(dialog.into());
    app.root_mut().disable_commands([CM_STATUS_RESUME]);
    app.root_mut().set_focus(WidgetId::new(52));

    let mut driver = AutoHostDriver::autodetect();
    let (input, output) = driver.try_split()?;
    app.run_command_loop_with_drivers(input, output, |app, command, input, output| {
        handle_demo_command(app, command, input, output, &sample_file_path)
    })?;

    Ok(())
}

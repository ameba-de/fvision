use super::*;
use crate::Size;
use crate::core::{
    CM_CANCEL, CM_CASCADE, CM_CHANGE_DIR, CM_CLOSE, CM_CLOSE_ALL, CM_CUT, CM_DELETE, CM_EDIT,
    CM_FILE_OPEN, CM_FILTER_CHANGED, CM_HELP, CM_HIDE, CM_NEW, CM_NEXT, CM_OK, CM_PASTE, CM_PREV,
    CM_RECORD_HISTORY, CM_RESIZE, CM_SAVE, CM_STATUS_RESUME, CM_TILE, CM_WINDOW_LIST, CM_ZOOM,
    Color, CommandId, ControlThemeContext, Event, KeyCode, KeyEvent, Modifiers, MouseButton,
    MouseEvent, PaletteFamily, Point, Rect, Style, Surface, Theme, ThemeMode,
};
use std::borrow::Cow;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::chdir_dialogs::directory_string_without_trailing_separator;
use super::color_dialogs::CM_COLOR_APPLY;
use super::file_dialog_support::FileDialogEntry;
use super::file_dialogs::normalize_file_dialog_path;
use super::history::PopupTarget;
use super::root::RootRenderCacheMetrics;
use super::special_chars::{official_emoji_topics, official_special_char_groups};

const fn test_palette_color(index: u8) -> Color {
    match index & 0x0F {
        0x0 => Color::Rgb(0x00, 0x00, 0x00),
        0x1 => Color::Rgb(0xAA, 0x00, 0x00),
        0x2 => Color::Rgb(0x00, 0xAA, 0x00),
        0x3 => Color::Rgb(0xAA, 0x55, 0x00),
        0x4 => Color::Rgb(0x00, 0x00, 0xAA),
        0x5 => Color::Rgb(0xAA, 0x00, 0xAA),
        0x6 => Color::Rgb(0x00, 0xAA, 0xAA),
        0x7 => Color::Rgb(0xAA, 0xAA, 0xAA),
        0x8 => Color::Rgb(0x55, 0x55, 0x55),
        0x9 => Color::Rgb(0xFF, 0x55, 0x55),
        0xA => Color::Rgb(0x55, 0xFF, 0x55),
        0xB => Color::Rgb(0xFF, 0xFF, 0x55),
        0xC => Color::Rgb(0x55, 0x55, 0xFF),
        0xD => Color::Rgb(0xFF, 0x55, 0xFF),
        0xE => Color::Rgb(0x55, 0xFF, 0xFF),
        _ => Color::Rgb(0xFF, 0xFF, 0xFF),
    }
}

fn require_non_empty(value: &str) -> ValidationResult {
    if value.trim().is_empty() {
        ValidationResult::Invalid("required".into())
    } else {
        ValidationResult::Valid
    }
}

fn normalized_expected_path(path: &Path) -> String {
    if path.exists() {
        return path
            .canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .display()
            .to_string();
    }
    path.display().to_string()
}

fn test_hint(help_ctx: HelpContext) -> Option<Cow<'static, str>> {
    match help_ctx {
        10 => Some("Input hint".into()),
        20 => Some("Button hint".into()),
        200 => Some("File hint".into()),
        210 => Some("Help hint".into()),
        _ => Some("Default hint".into()),
    }
}

#[test]
fn renders_window_frame_and_child_label() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 12, 5))
        .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Hello").into());

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(1, 1).unwrap().symbol, "╔");
    assert_eq!(surface.get(12, 1).unwrap().symbol, "╗");
    assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
    assert_eq!(surface.get(4, 1).unwrap().symbol, "■");
    assert_eq!(surface.get(3, 3).unwrap().symbol, "H");
    assert_eq!(surface.get(7, 3).unwrap().symbol, "o");
}

#[test]
fn cached_root_surface_updates_after_theme_change() {
    let mut root = Root::new(Rect::new(0, 0, 3, 1));
    root.render_cached_with(|surface| {
        assert_eq!(surface.get(0, 0).unwrap().symbol, "░");
    });

    let theme = Theme {
        background_pattern: '.',
        ..Theme::default()
    };
    root.set_theme(theme);

    root.render_cached_with(|surface| {
        assert_eq!(surface.get(0, 0).unwrap().symbol, ".");
    });
}

#[test]
fn cached_root_surface_is_dropped_after_resize() {
    let mut root = Root::new(Rect::new(0, 0, 3, 1));
    root.render_cached_with(|surface| {
        assert_eq!(surface.size(), Size::new(3, 1));
    });

    root.set_bounds(Rect::new(0, 0, 5, 2));

    root.render_cached_with(|surface| {
        assert_eq!(surface.size(), Size::new(5, 2));
    });
}

#[test]
fn cached_root_surface_damage_matches_full_render_after_window_move() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    root.push_child(Window::new(WidgetId::new(1), "Move", Rect::new(1, 1, 10, 4)).into());
    root.render_cached_with(|_| {});

    root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));

    assert!(!root.render_cache_dirty.get());
    assert!(!root.render_damage.borrow().is_empty());

    let full = root.render();
    root.render_cached_with(|cached| {
        assert_eq!(cached, &full);
    });
}

#[test]
fn cached_root_surface_reports_rebuild_reuse_and_damage_metrics() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    root.push_child(Window::new(WidgetId::new(1), "Move", Rect::new(1, 1, 10, 4)).into());

    let mut metrics = RootRenderCacheMetrics::default();
    root.render_cached_with_observer(|_| {}, |observed| metrics = observed);
    assert_eq!(
        metrics,
        RootRenderCacheMetrics {
            rebuilt: true,
            damage_regions: 0,
            damage_cells: 0,
        }
    );

    root.render_cached_with_observer(|_| {}, |observed| metrics = observed);
    assert_eq!(metrics, RootRenderCacheMetrics::default());

    root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));

    root.render_cached_with_observer(|_| {}, |observed| metrics = observed);
    assert!(!metrics.rebuilt);
    assert_eq!(metrics.damage_regions, 1);
    assert_eq!(metrics.damage_cells, 65);
}

#[test]
fn render_damage_coalesces_overlapping_and_touching_rects() {
    let damage = Root::coalesced_render_damage(vec![
        Rect::new(1, 1, 4, 2),
        Rect::new(3, 1, 4, 2),
        Rect::new(7, 1, 2, 2),
        Rect::new(20, 1, 2, 2),
    ]);

    assert_eq!(damage, vec![Rect::new(1, 1, 8, 2), Rect::new(20, 1, 2, 2)]);
}

#[test]
fn clips_child_text_to_window_and_root_bounds() {
    let mut root = Root::new(Rect::new(0, 0, 8, 4));
    let window = Window::new(WidgetId::new(1), "T", Rect::new(0, 0, 8, 4))
        .with_child(Label::new(WidgetId::new(2), Rect::new(4, 1, 6, 1), "abcdef").into());

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(5, 2).unwrap().symbol, "a");
    assert_eq!(surface.get(6, 2).unwrap().symbol, "b");
    assert_eq!(surface.get(7, 2).unwrap().symbol, "║");
}

#[test]
fn window_fills_client_area_before_drawing_children() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 12, 5));

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(2, 2).unwrap().symbol, " ");
    assert_eq!(
        surface.get(2, 2).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn scroll_area_scrolls_vertical_content_into_view() {
    let mut root = Root::new(Rect::new(0, 0, 20, 10));
    root.push_child(
        ScrollArea::new(WidgetId::new(1), Rect::new(1, 1, 8, 3))
            .with_child(StaticText::new(WidgetId::new(2), Rect::new(0, 4, 5, 1), "Below").into())
            .into(),
    );
    root.set_focus(WidgetId::new(1));

    let before = root.render();
    assert_eq!(before.get(1, 3).unwrap().symbol, " ");

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );

    let after = root.render();
    assert_eq!(after.get(1, 3).unwrap().symbol, "B");
}

#[test]
fn scroll_area_scrolls_horizontal_content_into_view() {
    let mut root = Root::new(Rect::new(0, 0, 20, 10));
    root.push_child(
        ScrollArea::new(WidgetId::new(1), Rect::new(1, 1, 6, 3))
            .with_child(StaticText::new(WidgetId::new(2), Rect::new(7, 0, 5, 1), "Right").into())
            .into(),
    );
    root.set_focus(WidgetId::new(1));

    let before = root.render();
    assert_eq!(before.get(1, 1).unwrap().symbol, " ");

    for _ in 0..4 {
        assert_eq!(
            root.handle_event(&Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers: Modifiers::default(),
            })),
            None
        );
    }

    let after = root.render();
    assert_eq!(after.get(4, 1).unwrap().symbol, "R");
}

#[test]
fn mouse_dragging_window_stops_at_all_desktop_edges() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(10, 3, 16, 5));

    root.push_child(window.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(16, 3),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(-20, -20),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 16, 5));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(200, 200),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(24, 7, 16, 5));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(200, 200),
    }));
}

#[test]
fn window_close_gadget_removes_window() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let first = Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6));
    let second = Window::new(WidgetId::new(2), "Two", Rect::new(20, 1, 16, 6));

    root.push_child(first.into());
    root.push_child(second.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 1),
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(3, 1),
    }));

    assert_eq!(result, None);
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.children[0].id(), WidgetId::new(2));
}

#[test]
fn window_zoom_gadget_toggles_zoom_and_restore() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(5, 3, 16, 5));
    root.push_child(window.into());

    let original_bounds = root.children[0].bounds();

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(16, 3),
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(16, 3),
    }));
    assert_eq!(result, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 40, 12));

    let zoomed_surface = root.render();
    assert_eq!(zoomed_surface.get(35, 0).unwrap().symbol, "[");
    assert_eq!(zoomed_surface.get(36, 0).unwrap().symbol, "↕");
    assert_eq!(zoomed_surface.get(37, 0).unwrap().symbol, "]");

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(35, 0),
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(35, 0),
    }));
    assert_eq!(result, None);
    assert_eq!(root.children[0].bounds(), original_bounds);
}

#[test]
fn tabs_focus_between_buttons_in_tree_order() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
        .with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "One",
                CommandId::new(10),
            )
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 2, 6, 1),
                "Two",
                CommandId::new(120),
            )
            .into(),
        );

    root.push_child(window.into());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(3)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::BackTab,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn embedded_editor_uses_tab_for_focus_traversal() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Editor", Rect::new(2, 1, 24, 8))
        .with_child(
            Editor::new(WidgetId::new(2), Rect::new(2, 2, 12, 3), "")
                .with_help_ctx(10)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(2, 5, 8, 2),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        );

    root.push_child(dialog.into());
    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::Dialog(dialog) => match &dialog.window.children[0] {
            WidgetNode::Editor(editor) => editor.text(),
            _ => panic!("expected embedded editor as first dialog child"),
        },
        _ => panic!("expected dialog as first child"),
    };
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(editor_text(&root), "");
}

#[test]
fn tab_navigation_stays_within_current_top_level_view() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    let dialog = Dialog::new(WidgetId::new(1), "Editor", Rect::new(2, 1, 24, 8))
        .with_child(
            Editor::new(WidgetId::new(2), Rect::new(2, 2, 12, 3), "")
                .with_help_ctx(10)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(2, 5, 8, 2),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        );
    let secondary = Window::new(WidgetId::new(10), "Secondary", Rect::new(30, 2, 18, 6))
        .with_child(
            Button::new(
                WidgetId::new(11),
                Rect::new(1, 1, 8, 2),
                "Other",
                CommandId::new(11),
            )
            .into(),
        );

    root.push_child(dialog.into());
    root.push_child(secondary.into());
    root.set_focus(WidgetId::new(2));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
}

#[test]
fn edit_window_can_insert_configured_spaces_on_tab() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    )
    .with_tab_input(EditorTabInput::Spaces(4));
    root.push_child(edit_window.into());

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window as first child"),
    };

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Home,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(editor_text(&root), "    alpha");
}

#[test]
fn root_can_change_edit_window_tab_width_after_insertion() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window.into());

    assert!(root.set_editor_tab_width(WidgetId::new(1), 2));

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window as first child"),
    };

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Home,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(editor_text(&root), "  alpha");
}

#[test]
fn root_command_palette_entries_follow_menu_and_active_status_surfaces() {
    let open = CommandId::new(700);
    let disabled = CommandId::new(701);
    let message = CommandId::new(702);
    let status_only = CommandId::new(703);
    let inactive_status = CommandId::new(704);
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        10,
        vec![
            MenuItem::new("~O~pen", open, 11).with_hotkey(
                "Ctrl+O",
                KeyEvent {
                    code: KeyCode::Char('o'),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
            ),
            MenuItem::new("Disabled", disabled, 12).disabled(),
            MenuItem::submenu(
                "~S~amples",
                13,
                vec![MenuItem::new("Message ~B~ox", message, 14)],
            ),
        ],
    )]));
    root.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(
                0,
                10,
                vec![
                    StatusItem::new(
                        "~O~pen",
                        KeyEvent {
                            code: KeyCode::Char('o'),
                            modifiers: Modifiers::default(),
                        },
                        open,
                    ),
                    StatusItem::new(
                        "Message ~B~ox",
                        KeyEvent {
                            code: KeyCode::Char('b'),
                            modifiers: Modifiers {
                                alt: true,
                                ..Modifiers::default()
                            },
                        },
                        message,
                    ),
                    StatusItem::new(
                        "Status ~O~nly",
                        KeyEvent {
                            code: KeyCode::Char('s'),
                            modifiers: Modifiers::default(),
                        },
                        status_only,
                    ),
                ],
            ))
            .with_def(StatusDef::new(
                20,
                30,
                vec![StatusItem::new(
                    "~I~nactive",
                    KeyEvent {
                        code: KeyCode::Char('i'),
                        modifiers: Modifiers::default(),
                    },
                    inactive_status,
                )],
            )),
    );

    let entries = root.command_palette_entries();
    let labels = entries
        .iter()
        .map(|entry| (entry.label().to_string(), entry.command()))
        .collect::<Vec<_>>();

    assert_eq!(
        labels,
        vec![
            ("Open".to_string(), open),
            ("Message Box".to_string(), message),
            ("Status Only".to_string(), status_only),
        ]
    );
    assert_eq!(entries[0].full_label(), Some("File / Open"));
    assert_eq!(entries[0].hotkey_label(), Some("Ctrl+O"));
    assert_eq!(
        entries[1].full_label(),
        Some("File / Samples / Message Box")
    );
    assert_eq!(entries[1].hotkey_label(), Some("Alt+B"));
    assert_eq!(entries[2].hotkey_label(), Some("S"));
    let palette =
        CommandPalette::new(WidgetId::new(900), "Commands", entries).with_filter_text("samples");
    assert_eq!(palette.selected_command(), Some(message));
}

#[test]
fn command_palette_options_select_surfaces_and_static_disabled_entries() {
    let open = CommandId::new(710);
    let disabled = CommandId::new(711);
    let status = CommandId::new(712);
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        10,
        vec![
            MenuItem::new("~O~pen", open, 11),
            MenuItem::new("Disabled", disabled, 12).disabled(),
        ],
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "~S~tatus",
            KeyEvent {
                code: KeyCode::Char('s'),
                modifiers: Modifiers::default(),
            },
            status,
        )],
    )));

    let menu_only = root.command_palette_entries_with_options(
        CommandPaletteOptions::menu_only().with_static_disabled(true),
    );
    assert_eq!(
        menu_only
            .iter()
            .map(CommandPaletteEntry::command)
            .collect::<Vec<_>>(),
        vec![open, disabled]
    );

    let status_only =
        root.command_palette_entries_with_options(CommandPaletteOptions::status_line_only());
    assert_eq!(
        status_only
            .iter()
            .map(CommandPaletteEntry::command)
            .collect::<Vec<_>>(),
        vec![status]
    );
}

#[test]
fn action_registry_builds_command_palette_entries() {
    let command = CommandId::new(720);
    let registry = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", command)
            .with_full_label_path(["File", "Samples"])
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
            .with_status_hint("Open the message box helper")
            .with_help_ctx(226)
            .with_keyword("dialog"),
    );

    let entries = registry.command_palette_entries();

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].label(), "Message Box");
    assert_eq!(
        entries[0].full_label(),
        Some("File / Samples / Message Box")
    );
    assert_eq!(entries[0].hotkey_label(), Some("Alt+B"));
    assert_eq!(entries[0].command(), command);
    let palette =
        CommandPalette::new(WidgetId::new(900), "Commands", entries).with_filter_text("helper");
    assert_eq!(palette.selected_command(), Some(command));
}

#[test]
fn action_registry_respects_static_disabled_option() {
    let enabled = CommandId::new(730);
    let disabled = CommandId::new(731);
    let registry = ActionRegistry::new()
        .with_action(CommandAction::new("Enabled", enabled))
        .with_action(CommandAction::new("Disabled", disabled).disabled());

    assert_eq!(
        registry
            .command_palette_entries()
            .iter()
            .map(CommandPaletteEntry::command)
            .collect::<Vec<_>>(),
        vec![enabled]
    );
    assert_eq!(
        registry
            .command_palette_entries_with_options(
                CommandPaletteOptions::default().with_static_disabled(true),
            )
            .iter()
            .map(CommandPaletteEntry::command)
            .collect::<Vec<_>>(),
        vec![enabled, disabled]
    );
}

#[test]
fn command_action_builds_status_item_from_hotkey() {
    let command = CommandId::new(735);
    let key = KeyEvent {
        code: KeyCode::Char('b'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    };
    let action = CommandAction::new("Message ~B~ox", command)
        .with_status_label("~B~ox")
        .with_hotkey("Alt+B", key);

    let item = action.status_item().expect("hotkey should produce item");

    assert_eq!(item.text(), "~B~ox");
    assert_eq!(item.key(), key);
    assert_eq!(item.command(), command);
    assert!(item.enabled());
}

#[test]
fn command_action_without_hotkey_has_no_status_item() {
    let action = CommandAction::new("No Hotkey", CommandId::new(736));

    assert_eq!(action.status_item(), None);
}

#[test]
fn action_registry_builds_status_def_for_selected_commands() {
    let first = CommandId::new(737);
    let second = CommandId::new(738);
    let third = CommandId::new(739);
    let registry = ActionRegistry::new()
        .with_action(CommandAction::new("First", first).with_hotkey(
            "F1",
            KeyEvent {
                code: KeyCode::Function(1),
                modifiers: Modifiers::default(),
            },
        ))
        .with_action(CommandAction::new("Second", second).with_hotkey(
            "F2",
            KeyEvent {
                code: KeyCode::Function(2),
                modifiers: Modifiers::default(),
            },
        ))
        .with_action(CommandAction::new("Third", third).with_hotkey(
            "F3",
            KeyEvent {
                code: KeyCode::Function(3),
                modifiers: Modifiers::default(),
            },
        ));

    let def = registry.status_def(0, 10, [second, first]);

    assert_eq!(
        def.items()
            .iter()
            .map(StatusItem::command)
            .collect::<Vec<_>>(),
        vec![second, first]
    );
}

#[test]
fn action_built_status_items_dispatch_and_respect_disabled_state() {
    let enabled = CommandId::new(745);
    let disabled = CommandId::new(746);
    let enabled_key = KeyEvent {
        code: KeyCode::Char('e'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    };
    let disabled_key = KeyEvent {
        code: KeyCode::Char('d'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    };
    let registry = ActionRegistry::new()
        .with_action(CommandAction::new("~E~nabled", enabled).with_hotkey("Alt+E", enabled_key))
        .with_action(
            CommandAction::new("~D~isabled", disabled)
                .with_hotkey("Alt+D", disabled_key)
                .disabled(),
        );
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_status_line(StatusLine::new().with_def(registry.status_def(
        0,
        u16::MAX,
        [enabled, disabled],
    )));

    assert_eq!(root.handle_event(&Event::Key(enabled_key)), Some(enabled));
    assert_eq!(root.handle_event(&Event::Key(disabled_key)), None);
}

#[test]
fn command_action_builds_menu_item_with_metadata() {
    let command = CommandId::new(747);
    let key = KeyEvent {
        code: KeyCode::Function(2),
        modifiers: Modifiers::default(),
    };
    let action = CommandAction::new("~S~ave", command)
        .with_help_ctx(231)
        .with_hotkey("F2", key)
        .disabled();

    let item = action.menu_item();

    assert_eq!(item.text(), "~S~ave");
    assert_eq!(item.command_id(), Some(command));
    assert_eq!(item.help_ctx(), 231);
    assert_eq!(item.hotkey_label(), Some("F2"));
    assert!(!item.enabled());
}

#[test]
fn action_registry_builds_nested_menu_items() {
    let open = CommandId::new(748);
    let save = CommandId::new(749);
    let registry = ActionRegistry::new()
        .with_action(
            CommandAction::new("~O~pen", open)
                .with_menu_path_items([MenuPathItem::new("~F~ile", 200)]),
        )
        .with_action(CommandAction::new("~S~ave", save).with_menu_path_items([
            MenuPathItem::new("~F~ile", 200),
            MenuPathItem::new("~R~ecent", 201),
        ]));

    let menu = registry.menu_bar([open, save]);
    let file = &menu.items()[0];
    let file_items = file.submenu_items().expect("file submenu");
    let recent = &file_items[1];
    let recent_items = recent.submenu_items().expect("recent submenu");

    assert_eq!(menu.items().len(), 1);
    assert_eq!(file.text(), "~F~ile");
    assert_eq!(file.help_ctx(), 200);
    assert_eq!(file_items[0].command_id(), Some(open));
    assert_eq!(recent.text(), "~R~ecent");
    assert_eq!(recent.help_ctx(), 201);
    assert_eq!(recent_items[0].command_id(), Some(save));
}

#[test]
fn action_registry_builds_leaf_menu_items_for_existing_submenus() {
    let open = CommandId::new(755);
    let save = CommandId::new(756);
    let registry = ActionRegistry::new()
        .with_action(
            CommandAction::new("~O~pen", open)
                .with_menu_path_items([MenuPathItem::new("~F~ile", 200)]),
        )
        .with_action(
            CommandAction::new("~S~ave", save)
                .with_menu_path_items([MenuPathItem::new("~F~ile", 200)]),
        );

    let items = registry.menu_leaf_items([open, save]);

    assert_eq!(items.len(), 2);
    assert_eq!(items[0].command_id(), Some(open));
    assert_eq!(items[1].command_id(), Some(save));
    assert!(items.iter().all(|item| item.submenu_items().is_none()));
}

#[test]
fn action_menu_path_can_seed_command_palette_full_label() {
    let command = CommandId::new(750);
    let registry = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", command).with_menu_path_items([
            MenuPathItem::new("~F~ile", 200),
            MenuPathItem::new("~S~amples", 220),
        ]),
    );

    let entries = registry.command_palette_entries();

    assert_eq!(
        entries[0].full_label(),
        Some("File / Samples / Message Box")
    );
}

#[test]
fn action_registry_returns_hints_by_help_context() {
    let registry = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", CommandId::new(751))
            .with_help_ctx(226)
            .with_status_hint("Open the message box"),
    );

    assert_eq!(
        registry.hint_for_context(226).as_deref(),
        Some("Open the message box")
    );
    assert_eq!(registry.hint_for_context(999), None);
}

#[test]
fn action_registry_hint_helper_falls_back() {
    let registry = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", CommandId::new(752))
            .with_help_ctx(226)
            .with_status_hint("Action hint"),
    );

    assert_eq!(
        registry
            .hint_for_context_or_else(226, |_| Some("Fallback hint".into()))
            .as_deref(),
        Some("Action hint")
    );
    assert_eq!(
        registry
            .hint_for_context_or_else(227, |_| Some("Fallback hint".into()))
            .as_deref(),
        Some("Fallback hint")
    );
}

#[test]
fn status_line_action_hints_win_before_fallback_provider() {
    let registry = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", CommandId::new(753))
            .with_help_ctx(200)
            .with_status_hint("Action file hint"),
    );
    let status_line = StatusLine::new()
        .with_action_hints(registry)
        .with_hint_provider(test_hint);

    assert_eq!(
        status_line.hint_text(200, None).as_deref(),
        Some("Action file hint")
    );
    assert_eq!(
        status_line.hint_text(210, None).as_deref(),
        Some("Help hint")
    );
}

#[test]
fn status_line_feedback_still_wins_over_action_hints() {
    let registry = ActionRegistry::new().with_action(
        CommandAction::new("Message ~B~ox", CommandId::new(754))
            .with_help_ctx(200)
            .with_status_hint("Action file hint"),
    );
    let status_line = StatusLine::new().with_action_hints(registry);

    assert_eq!(
        status_line
            .hint_text(200, Some(&Feedback::error("Invalid value")))
            .as_deref(),
        Some("Error: Invalid value")
    );
}

#[test]
fn root_command_palette_entries_with_actions_supplements_surfaces() {
    let open = CommandId::new(740);
    let custom = CommandId::new(741);
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        10,
        vec![MenuItem::new("~O~pen", open, 11)],
    )]));
    let registry = ActionRegistry::new()
        .with_action(
            CommandAction::new("Open", open)
                .with_hotkey_label("Ctrl+O")
                .with_status_hint("Open a document"),
        )
        .with_action(CommandAction::new("Custom", custom).with_keyword("extra"));

    let entries =
        root.command_palette_entries_with_actions(&registry, CommandPaletteOptions::default());

    assert_eq!(
        entries
            .iter()
            .map(CommandPaletteEntry::command)
            .collect::<Vec<_>>(),
        vec![open, custom]
    );
    assert_eq!(entries[0].label(), "Open");
    assert_eq!(entries[0].full_label(), Some("File / Open"));
    assert_eq!(entries[0].hotkey_label(), Some("Ctrl+O"));
    let palette =
        CommandPalette::new(WidgetId::new(900), "Commands", entries).with_filter_text("extra");
    assert_eq!(palette.selected_command(), Some(custom));
}

#[test]
fn focused_button_emits_command_on_enter() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 5, 1),
            "Run",
            CommandId::new(42),
        )
        .into(),
    );

    root.push_child(window.into());
    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(42)));
}

#[test]
fn input_line_accepts_text_and_editing_keys() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 6, 1), 6);

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('h'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('i'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Backspace,
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "h!");
}

#[test]
fn filter_input_emits_change_command_when_text_changes() {
    let mut input = FilterInput::new(WidgetId::new(1), Rect::new(0, 0, 10, 1), 10);

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "a");
    assert_eq!(result.command_id(), Some(CM_FILTER_CHANGED));
    assert_eq!(result.focus(), Some(WidgetId::new(1)));
}

#[test]
fn filter_input_clears_on_escape_and_emits_change_command() {
    let mut input =
        FilterInput::new(WidgetId::new(1), Rect::new(0, 0, 10, 1), 10).with_text("query");

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "");
    assert_eq!(result.command_id(), Some(CM_FILTER_CHANGED));
    assert_eq!(result.focus(), Some(WidgetId::new(1)));
}

#[test]
fn command_palette_absorbs_filter_change_commands() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("File Dialog", CommandId::new(70)),
            CommandPaletteEntry::new("Message Box", CommandId::new(71)),
        ],
    );

    let result = palette.route_event_to(
        palette.filter.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('f'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(palette.filter.text(), "f");
    assert_eq!(result.command_id(), None);
    assert_eq!(result.focus(), Some(palette.filter.id()));
    assert_eq!(palette.selected_command(), Some(CommandId::new(70)));
}

#[test]
fn command_palette_full_path_checkbox_switches_visible_labels() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("Tile", CommandId::new(70)).with_full_label("Window / Tile"),
            CommandPaletteEntry::new("Message Box", CommandId::new(71))
                .with_full_label("File / Samples / Message Box"),
        ],
    );

    assert_eq!(
        palette.list.items,
        vec!["Tile".to_string(), "Message Box".to_string()]
    );

    let result = palette.route_event_to(
        palette.display_options.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result.command_id(), None);
    assert_eq!(
        palette.list.items,
        vec![
            "Window / Tile".to_string(),
            "File / Samples / Message Box".to_string()
        ]
    );
    assert_eq!(palette.selected_command(), Some(CommandId::new(70)));
}

#[test]
fn command_palette_can_show_hotkey_labels_in_visible_rows() {
    let palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("Tile", CommandId::new(70))
                .with_full_label("Window / Tile")
                .with_hotkey_label("Alt+T"),
            CommandPaletteEntry::new("Message Box", CommandId::new(71))
                .with_full_label("File / Samples / Message Box")
                .with_hotkey_label("Alt+B"),
        ],
    )
    .with_hotkeys(true);

    assert_eq!(
        palette.list.items,
        vec![
            "Tile    Alt+T".to_string(),
            "Message Box    Alt+B".to_string()
        ]
    );

    let palette = palette.with_full_command_path(true);
    assert_eq!(
        palette.list.items,
        vec![
            "Window / Tile    Alt+T".to_string(),
            "File / Samples / Message Box    Alt+B".to_string()
        ]
    );
}

#[test]
fn command_palette_show_hotkeys_checkbox_switches_visible_rows() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("Tile", CommandId::new(70)).with_hotkey_label("Alt+T"),
            CommandPaletteEntry::new("Message Box", CommandId::new(71)).with_hotkey_label("Alt+B"),
        ],
    );

    assert_eq!(
        palette.list.items,
        vec!["Tile".to_string(), "Message Box".to_string()]
    );

    let _ = palette.route_event_to(
        palette.display_options.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );
    let result = palette.route_event_to(
        palette.display_options.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result.command_id(), None);
    assert_eq!(
        palette.list.items,
        vec![
            "Tile    Alt+T".to_string(),
            "Message Box    Alt+B".to_string()
        ]
    );
}

#[test]
fn command_palette_filters_against_full_path_when_showing_short_labels() {
    let palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("Tile", CommandId::new(70)).with_full_label("Window / Tile"),
            CommandPaletteEntry::new("Cascade", CommandId::new(71))
                .with_full_label("Window / Cascade"),
            CommandPaletteEntry::new("Window List", CommandId::new(72))
                .with_full_label("Window / Window List"),
        ],
    )
    .with_filter_text("window");

    assert_eq!(
        palette.list.items,
        vec![
            "Tile".to_string(),
            "Cascade".to_string(),
            "Window List".to_string()
        ]
    );
}

#[test]
fn command_palette_surface_options_can_preselect_full_path_display() {
    let command = CommandId::new(80);
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~F~ile",
        1,
        vec![MenuItem::new("~O~pen", command, 2).with_hotkey(
            "Ctrl+O",
            KeyEvent {
                code: KeyCode::Char('o'),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            },
        )],
    )]));
    let options = CommandPaletteOptions::default()
        .with_full_command_path(true)
        .with_hotkeys(true);

    let palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        root.command_palette_entries_with_options(options),
    )
    .with_full_command_path(options.show_full_command_path())
    .with_hotkeys(options.show_hotkeys());

    assert_eq!(
        palette.list.items,
        vec!["File / Open    Ctrl+O".to_string()]
    );
    assert_eq!(palette.selected_command(), Some(command));
}

#[test]
fn command_palette_prefers_label_matches_before_keywords() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("Colors", CommandId::new(70))
                .with_keywords(["palette", "theme", "rgb"]),
            CommandPaletteEntry::new("Timed Message Box", CommandId::new(71)).with_keywords([
                "timer",
                "countdown",
                "message",
            ]),
            CommandPaletteEntry::new("Message Box", CommandId::new(72))
                .with_keywords(["dialog", "message", "info"]),
        ],
    );

    let _ = palette.route_event_to(
        palette.filter.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('m'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(
        palette.list.items,
        vec!["Timed Message Box".to_string(), "Message Box".to_string()]
    );
}

#[test]
fn root_command_state_uses_focused_list_dialog_state() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        ListDlg::new(
            WidgetId::new(1),
            "Items",
            "Items",
            Vec::<String>::new(),
            LD_NEW_EDIT_DELETE,
        )
        .into(),
    );

    let _ = root.handle_event(&Event::Command(CM_RECORD_HISTORY));

    assert!(root.is_command_enabled(CM_NEW));
    assert!(!root.is_command_enabled(CM_EDIT));
    assert!(!root.is_command_enabled(CM_DELETE));
    assert!(!root.is_command_enabled(CM_OK));
}

#[test]
fn root_command_state_uses_focused_command_palette_state() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(CommandPalette::new(WidgetId::new(1), "Palette", Vec::new()).into());

    let _ = root.handle_event(&Event::Command(CM_RECORD_HISTORY));

    assert!(!root.is_command_enabled(CM_OK));
    assert!(root.is_command_enabled(CM_CANCEL));
}

#[test]
fn focused_editor_does_not_disable_unrelated_global_commands() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(Editor::new(WidgetId::new(1), Rect::new(1, 1, 20, 4), "text").into());

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(root.is_command_enabled(CommandId::new(900)));
    assert!(!root.is_command_enabled(CM_CUT));
}

#[test]
fn save_command_is_only_enabled_for_focused_file_editor() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(Editor::new(WidgetId::new(1), Rect::new(1, 1, 20, 4), "text").into());

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(!root.is_command_enabled(CM_SAVE));

    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let source_path = std::env::temp_dir().join(format!("fvision_root_save_source_{unique}.txt"));
    fs::write(&source_path, b"alpha").expect("write source");

    let file_editor = FileEditor::from_path(WidgetId::new(2), Rect::new(1, 6, 20, 4), &source_path)
        .expect("load source file");
    root.push_child(file_editor.into());
    root.set_focus(WidgetId::new(2));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert!(root.is_command_enabled(CM_SAVE));

    let _ = fs::remove_file(source_path);
}

#[test]
fn focused_file_edit_window_keeps_unrelated_global_commands_enabled() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let source_path =
        std::env::temp_dir().join(format!("fvision_root_edit_window_source_{unique}.txt"));
    fs::write(&source_path, b"alpha").expect("write source");

    let edit_window = EditWindow::from_path(
        WidgetId::new(1),
        "Hosted",
        Rect::new(1, 1, 24, 8),
        &source_path,
    )
    .expect("load source file");
    let body_id = edit_window.editor_id();
    root.push_child(edit_window.into());
    root.set_focus(body_id);

    assert_eq!(root.focused(), Some(body_id));
    assert!(root.is_command_enabled(CM_SAVE));
    assert!(root.is_command_enabled(CommandId::new(900)));

    let _ = fs::remove_file(source_path);
}

#[test]
fn focused_standard_dialogs_keep_unrelated_global_commands_enabled() {
    let mut cases: Vec<(&str, WidgetNode)> = vec![
        (
            "list dialog",
            ListDlg::new(
                WidgetId::new(10),
                "List",
                "Items",
                ["One", "Two"],
                LD_NEW_EDIT_DELETE,
            )
            .into(),
        ),
        (
            "color dialog",
            ColorDialog::new(WidgetId::new(100), Theme::default()).into(),
        ),
        (
            "special character dialog",
            SpecialCharDialog::new(WidgetId::new(200)).into(),
        ),
        (
            "file dialog",
            FileDialog::new(WidgetId::new(300), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 9).into(),
        ),
        (
            "change directory dialog",
            ChDirDialog::new(WidgetId::new(400), 1).into(),
        ),
        (
            "command palette",
            CommandPalette::new(
                WidgetId::new(500),
                "Commands",
                [CommandPaletteEntry::new("Action", CommandId::new(501))],
            )
            .into(),
        ),
    ];

    for (name, dialog) in cases.drain(..) {
        let mut root = Root::new(Rect::new(0, 0, 90, 28));
        root.push_child(dialog);
        let focused = root.focused();

        assert!(focused.is_some(), "{name} should have focus");
        assert!(
            root.is_command_enabled(CommandId::new(1)),
            "{name} should not disable the global quit command"
        );
        assert!(
            root.is_command_enabled(CommandId::new(900)),
            "{name} should not disable unrelated global commands"
        );
    }
}

#[test]
fn colored_text_uses_explicit_attribute_in_color_mode() {
    let mut text = ColoredText::new(WidgetId::new(1), Rect::new(0, 0, 12, 1), "Color", 0x1E);
    text.apply_theme(
        &Theme::default(),
        &Theme::default().control_themes(ControlThemeContext::Desktop),
    );

    let mut surface = Surface::new(Size::new(12, 1));
    text.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 1),
        Point::new(0, 0),
    );

    let cell = surface.get(0, 0).unwrap();
    assert_eq!(cell.style.foreground, test_palette_color(11));
    assert_eq!(cell.style.background, test_palette_color(4));
}

#[test]
fn colored_text_falls_back_to_static_text_style_in_monochrome() {
    let theme = Theme::monochrome();
    let mut text = ColoredText::new(WidgetId::new(1), Rect::new(0, 0, 12, 1), "Mono", 0x1E);
    text.apply_theme(&theme, &theme.control_themes(ControlThemeContext::Desktop));

    let mut surface = Surface::new(Size::new(12, 1));
    text.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 1),
        Point::new(0, 0),
    );

    let cell = surface.get(0, 0).unwrap();
    assert_eq!(cell.style, theme.desktop_controls.static_text_style);
}

#[test]
fn colored_text_supports_center_marker() {
    let mut text = ColoredText::new(WidgetId::new(1), Rect::new(0, 0, 12, 1), "\u{3}Hi", 0x1E);
    text.apply_theme(
        &Theme::default(),
        &Theme::default().control_themes(ControlThemeContext::Desktop),
    );

    let mut surface = Surface::new(Size::new(12, 1));
    text.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 1),
        Point::new(0, 0),
    );

    assert_eq!(surface.get(5, 0).unwrap().symbol, "H");
    assert_eq!(surface.get(6, 0).unwrap().symbol, "i");
}

#[test]
fn colored_text_supports_explicit_rgb_style() {
    let mut text = ColoredText::new_with_colors(
        WidgetId::new(1),
        Rect::new(0, 0, 12, 1),
        "RGB",
        Color::Rgb(0x12, 0x34, 0x56),
        Color::Rgb(0x65, 0x43, 0x21),
    );
    let theme = Theme::monochrome();
    text.apply_theme(&theme, &theme.control_themes(ControlThemeContext::Desktop));

    let mut surface = Surface::new(Size::new(12, 1));
    text.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 1),
        Point::new(0, 0),
    );

    let cell = surface.get(0, 0).unwrap();
    assert_eq!(cell.style.foreground, Color::Rgb(0x12, 0x34, 0x56));
    assert_eq!(cell.style.background, Color::Rgb(0x65, 0x43, 0x21));
}

#[test]
fn input_line_handles_cursor_keys_without_changing_focus() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_text("abc")
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .into(),
        );

    root.push_child(window.into());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    let surface = root.render();
    assert_eq!(surface.get(6, 3).unwrap().symbol, "c");
    assert_eq!(root.text_cursor_position(), Some(Point::new(6, 3)));
}

#[test]
fn input_line_supports_shift_selection_and_rendering() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6)).with_child(
        InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
            .with_text("abcd")
            .into(),
    );

    root.push_child(window.into());
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers {
            shift: true,
            control: false,
            alt: false,
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers {
            shift: true,
            control: false,
            alt: false,
        },
    }));

    let surface = root.render();
    assert_eq!(surface.get(6, 3).unwrap().symbol, "c");
    assert_eq!(surface.get(7, 3).unwrap().symbol, "d");
    assert_eq!(
        surface.get(6, 3).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(7, 3).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(root.text_cursor_position(), Some(Point::new(6, 3)));
}

#[test]
fn input_line_replaces_selection_when_typing() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8).with_text("abcd");

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Left,
            modifiers: Modifiers {
                shift: true,
                control: false,
                alt: false,
            },
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Left,
            modifiers: Modifiers {
                shift: true,
                control: false,
                alt: false,
            },
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('X'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "abX");
}

#[test]
fn modal_input_line_enter_returns_ok_when_valid() {
    let mut input = ModalInputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
        .with_text("abc")
        .with_validator(require_non_empty);

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(
        result,
        EventResult::command(CM_OK).with_focus(WidgetId::new(1))
    );
}

#[test]
fn modal_input_line_enter_stays_open_when_invalid() {
    let mut input = ModalInputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
        .with_validator(require_non_empty);

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(result.command_id(), None);
    assert_eq!(result.focus(), Some(WidgetId::new(1)));
    assert!(result.feedback().is_some());
}

#[test]
fn modal_input_line_up_and_down_cancel() {
    let mut input = ModalInputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8);

    let up = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Up,
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(
        up,
        EventResult::command(CM_CANCEL).with_focus(WidgetId::new(1))
    );

    let down = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(
        down,
        EventResult::command(CM_CANCEL).with_focus(WidgetId::new(1))
    );
}

#[test]
fn modal_input_line_clicking_outside_cancels() {
    let mut input = ModalInputLine::new(WidgetId::new(1), Rect::new(5, 5, 8, 1), 8);

    let result = input.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 1),
        },
        Point::new(0, 0),
        Rect::new(0, 0, 40, 20),
    );

    assert_eq!(
        result,
        EventResult::command(CM_CANCEL).with_focus(WidgetId::new(1))
    );
}

#[test]
fn modal_input_line_focus_keeps_cursor_without_select_all() {
    let mut input =
        ModalInputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8).with_text("abcd");
    input.input_line.cursor = 3;
    input.input_line.selection_anchor = Some(0);

    input.set_focus_state(true);

    assert_eq!(input.input_line.cursor, 3);
    assert_eq!(input.input_line.selection_anchor, None);
}

#[test]
fn timed_dialog_text_initially_shows_full_requested_seconds() {
    let text = TimedDialogText::new(WidgetId::new(1), Rect::new(0, 0, 4, 1), 3);

    assert_eq!(text.remaining_secs(), 3);
}

#[test]
fn timed_dialog_draws_countdown_in_close_gadget_slot() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        TimedMessageBox::new(WidgetId::new(10), "Hello", MF_INFORMATION | MF_OK_BUTTON, 3).into(),
    );

    let surface = root.render();
    let left = surface.get(2, 0).unwrap();
    let digit = surface.get(3, 0).unwrap();
    let right = surface.get(4, 0).unwrap();
    assert_eq!(left.symbol, "[");
    assert_eq!(digit.symbol, "3");
    assert_eq!(right.symbol, "]");
    assert_eq!(digit.style.foreground, test_palette_color(1));
    assert_eq!(digit.style.background, test_palette_color(7));
}

#[test]
fn timed_dialog_expands_close_gadget_for_two_digits() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        TimedMessageBox::new(
            WidgetId::new(10),
            "Hello",
            MF_INFORMATION | MF_OK_BUTTON,
            12,
        )
        .into(),
    );

    let surface = root.render();
    assert_eq!(surface.get(2, 0).unwrap().symbol, "[");
    assert_eq!(surface.get(3, 0).unwrap().symbol, "1");
    assert_eq!(surface.get(4, 0).unwrap().symbol, "2");
    assert_eq!(surface.get(5, 0).unwrap().symbol, "]");
}

#[test]
fn timed_dialog_close_gadget_still_closes() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        TimedMessageBox::new(WidgetId::new(10), "Hello", MF_INFORMATION | MF_OK_BUTTON, 3).into(),
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 0),
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(3, 0),
    }));

    assert_eq!(result, Some(CM_CANCEL));
}

#[test]
fn timed_dialog_wide_close_gadget_click_still_cancels() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        TimedMessageBox::new(
            WidgetId::new(10),
            "Hello",
            MF_INFORMATION | MF_OK_BUTTON,
            12,
        )
        .into(),
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(5, 0),
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(5, 0),
    }));

    assert_eq!(result, Some(CM_CANCEL));
}

#[test]
fn param_text_formats_basic_placeholders() {
    let text = ParamText::new(WidgetId::new(1), Rect::new(0, 0, 20, 1), "%d %X %s %c %%")
        .with_params(vec![
            ParamTextArg::from(12),
            ParamTextArg::from(255u32),
            ParamTextArg::from("items"),
            ParamTextArg::from('!'),
        ]);

    assert_eq!(text.formatted_text(), "12 FF items ! %");
}

#[test]
fn root_updates_param_text_args_by_id() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        ParamText::new(WidgetId::new(1), Rect::new(1, 1, 20, 1), "%d %s")
            .with_params(vec![ParamTextArg::from(1), ParamTextArg::from("file")])
            .into(),
    );

    assert!(root.set_param_text_args(
        WidgetId::new(1),
        vec![ParamTextArg::from(3), ParamTextArg::from("files")]
    ));

    let surface = root.render();
    assert_eq!(surface.get(1, 1).unwrap().symbol, "3");
    assert_eq!(surface.get(3, 1).unwrap().symbol, "f");
}

#[test]
fn edit_list_box_alt_e_opens_and_enter_commits() {
    let mut list = EditListBox::new(WidgetId::new(1), Rect::new(0, 0, 12, 3), ["Alpha", "Beta"])
        .with_selected(0);

    let open = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('e'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );
    assert_eq!(open, EventResult::handled().with_focus(WidgetId::new(1)));
    assert!(list.editor.is_some());

    let _ = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }),
    );

    let commit = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(commit.is_handled());
    assert_eq!(commit.command_id(), None);
    assert_eq!(commit.focus(), Some(WidgetId::new(1)));
    assert_eq!(list.selected_text(), Some("Alpha!"));
    assert!(list.editor.is_none());
}

#[test]
fn edit_list_box_invalid_enter_keeps_editor_open() {
    let mut list = EditListBox::new(WidgetId::new(1), Rect::new(0, 0, 12, 3), [""])
        .with_validator(require_non_empty);

    let _ = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('e'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );

    let commit = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(commit.is_handled());
    assert_eq!(commit.command_id(), None);
    assert_eq!(commit.focus(), Some(WidgetId::new(1)));
    assert!(commit.feedback().is_some());
    assert!(list.editor.is_some());
    assert_eq!(list.selected_text(), Some(""));
}

#[test]
fn edit_list_box_down_cancels_modal_edit_without_applying() {
    let mut list = EditListBox::new(WidgetId::new(1), Rect::new(0, 0, 12, 3), ["Alpha", "Beta"])
        .with_selected(0);

    let _ = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('e'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );
    let _ = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }),
    );

    let cancel = list.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(cancel.is_handled());
    assert_eq!(cancel.command_id(), None);
    assert_eq!(cancel.focus(), Some(WidgetId::new(1)));
    assert_eq!(list.selected_text(), Some("Alpha"));
    assert!(list.editor.is_none());
}

#[test]
fn edit_list_box_editor_uses_list_box_origin() {
    let mut list = EditListBox::new(
        WidgetId::new(1),
        Rect::new(4, 7, 12, 3),
        ["Alpha", "Beta", "Gamma"],
    )
    .with_selected(1);

    assert!(list.start_editing());
    let editor = list.editor.as_ref().expect("modal editor");
    assert_eq!(editor.bounds(), Rect::new(4, 8, 12, 1));
}

#[test]
fn list_dlg_new_command_adds_item_and_opens_editor() {
    let mut dialog = ListDlg::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        LD_NEW_EDIT_DELETE,
    );

    let result = dialog.handle_button_command(CM_NEW);

    assert!(result.is_handled());
    assert_eq!(dialog.items().len(), 3);
    assert_eq!(dialog.selected(), Some(2));
    assert!(dialog.list_box.editor.is_some());
}

#[test]
fn list_dlg_enter_on_list_returns_ok() {
    let mut dialog = ListDlg::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        LD_NEW_EDIT_DELETE,
    );

    let result = dialog.route_event_to(
        dialog.list_box.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result.command_id(), Some(CM_OK));
}

#[test]
fn list_dlg_delete_command_removes_selected_item() {
    let mut dialog = ListDlg::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta", "Gamma"],
        LD_NEW_EDIT_DELETE,
    );
    let _ = dialog.list_box.list_box.focus_item(1);

    let result = dialog.handle_button_command(CM_DELETE);

    assert!(result.is_handled());
    assert_eq!(dialog.items(), ["Alpha", "Gamma"]);
    assert_eq!(dialog.selected(), Some(1));
}

#[test]
fn list_dlg_inline_editor_consumes_enter_before_default_button() {
    let mut dialog = ListDlg::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        LD_NEW_EDIT_DELETE,
    );

    let _ = dialog.handle_button_command(CM_EDIT);
    let _ = dialog.route_event_to(
        dialog.list_box.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }),
    );

    let result = dialog.route_event_to(
        dialog.list_box.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(result.command_id(), None);
    assert_eq!(dialog.selected_text(), Some("Alpha!"));
    assert!(dialog.list_box.editor.is_none());
}

#[test]
fn list_dlg_alt_new_hotkey_reaches_button_while_list_has_focus() {
    let mut dialog = ListDlg::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        LD_NEW_EDIT_DELETE,
    );

    let result = dialog.route_event_to(
        dialog.list_box.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );

    assert_eq!(
        result,
        EventResult::handled().with_focus(dialog.list_box.id())
    );
    assert_eq!(dialog.items().len(), 3);
    assert!(dialog.list_box.editor.is_some());
}

#[test]
fn dialog_button_mnemonic_reaches_button_while_edit_list_box_has_focus() {
    let list_id = WidgetId::new(2);
    let ok_command = CommandId::new(77);
    let mut dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(0, 0, 24, 8))
        .with_child(EditListBox::new(list_id, Rect::new(1, 1, 12, 4), ["Alpha", "Beta"]).into())
        .with_child(
            Button::new(WidgetId::new(3), Rect::new(14, 1, 8, 2), "~O~K", ok_command)
                .default()
                .into(),
        );

    let result = dialog.route_event_to(
        list_id,
        &Event::Key(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );

    assert_eq!(result.command_id(), Some(ok_command));
}

#[test]
fn input_line_tracks_validation_state() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
        .with_validator(require_non_empty);

    assert!(!input.is_valid());
    assert_eq!(input.validation_message(), Some("required"));

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('x'),
            modifiers: Modifiers::default(),
        }),
    );

    assert!(input.is_valid());
    assert_eq!(input.validation_message(), None);
}

#[test]
fn filter_validator_rejects_invalid_typed_characters() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
        .with_input_validator(InputValidator::Filter(
            FilterValidator::new("0123456789").with_message("digits only"),
        ));

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('1'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "1");
    assert!(input.is_valid());
}

#[test]
fn range_validator_allows_intermediate_typing_and_rejects_out_of_range_value() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
        .with_input_validator(InputValidator::Range(
            RangeValidator::new(-10, 20).with_message("out of range"),
        ));

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('-'),
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(input.text(), "-");
    assert!(!input.is_valid());
    assert_eq!(input.validation_message(), Some("out of range"));

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('2'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('1'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "-21");
    assert!(!input.is_valid());
    assert_eq!(input.validation_message(), Some("out of range"));
}

#[test]
fn range_validator_blocks_non_numeric_input() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
        .with_input_validator(InputValidator::range(0, 99));

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('4'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "4");
    assert!(input.is_valid());
}

#[test]
fn input_long_with_value_clamps_and_formats_hex() {
    let input = InputLong::new(WidgetId::new(1), Rect::new(0, 0, 12, 1), 12, -255, 255)
        .with_display_hex(true)
        .with_value(-31);

    assert_eq!(input.text(), "$-1F");
    assert_eq!(input.value(), Some(-31));
}

#[test]
fn input_long_accepts_hex_only_after_dollar_prefix() {
    let mut input = InputLong::new(WidgetId::new(1), Rect::new(0, 0, 12, 1), 12, -255, 255)
        .with_hex_input(true);

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('$'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('f'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "$AF");
    assert_eq!(input.value(), Some(0xAF));
}

#[test]
fn input_long_blocks_tab_when_value_is_out_of_range() {
    let mut input =
        InputLong::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8, 0, 99).with_text("123");

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
    );

    match result {
        EventResult::Handled { focus, feedback } => {
            assert_eq!(focus, Some(WidgetId::new(1)));
            assert!(matches!(feedback, Some(FeedbackUpdate::Set(_))));
        }
        other => panic!("expected handled tab veto, got {other:?}"),
    }
    assert_eq!(input.input_line.selection_range(), Some((0, 3)));
    assert_eq!(
        input.input_line.validation_message.as_deref(),
        Some("Value not within range 0 to 99")
    );
}

#[test]
fn input_long_blank_eq_zero_normalizes_empty_field_on_tab() {
    let mut input =
        InputLong::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8, 0, 99).with_blank_eq_zero(true);

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result, EventResult::ignored());
    assert_eq!(input.text(), "0");
    assert_eq!(input.value(), Some(0));
}

#[test]
fn string_lookup_validator_requires_final_match() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
        .with_input_validator(InputValidator::StringLookup(
            StringLookupValidator::new(["Color", "Monochrome", "Dark"])
                .case_insensitive()
                .with_message("unknown mode"),
        ))
        .with_text("sepia");

    assert!(!input.is_valid());
    assert_eq!(input.validation_message(), Some("unknown mode"));

    let _ = input.set_text_content("dark");

    assert!(input.is_valid());
    assert_eq!(input.validation_message(), None);
}

#[test]
fn input_line_renders_composed_emoji_as_single_cell_symbol() {
    let emoji = "😶‍🌫️";
    let mut root = Root::new(Rect::new(0, 0, 20, 4));
    root.push_child(InputLine::new(WidgetId::new(1), Rect::new(1, 1, 8, 1), 16).into());
    root.set_focus(WidgetId::new(1));
    for ch in emoji.chars() {
        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers: Modifiers::default(),
        }));
    }

    let surface = root.render();
    assert_eq!(surface.get(2, 1).unwrap().symbol, emoji);
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 1)));
}

#[test]
fn picture_validator_autofills_literals_and_upcases_masked_input() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
        .with_input_validator(InputValidator::Picture(PictureValidator::new(
            "##/&&", true,
        )));

    for ch in ['1', '2', 'a', 'b'] {
        let _ = input.route_event_to(
            WidgetId::new(1),
            &Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers: Modifiers::default(),
            }),
        );
    }

    assert_eq!(input.text(), "12/AB");
    assert!(input.is_valid());
}

#[test]
fn picture_validator_rejects_invalid_input_for_mask() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
        .with_input_validator(InputValidator::picture("##/##", true));

    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('1'),
            modifiers: Modifiers::default(),
        }),
    );
    let _ = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('x'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "1");
    assert!(!input.is_valid());
}

#[test]
fn picture_validator_marks_incomplete_value_invalid_on_commit() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
        .with_input_validator(InputValidator::Picture(
            PictureValidator::new("##/##/####", true).with_message("Use the full date format."),
        ));

    let _ = input.set_text_content("12/3");

    assert!(!input.is_valid());
    assert_eq!(
        input.validation_message(),
        Some("Use the full date format.")
    );
}

#[test]
fn picture_validator_supports_optional_groups() {
    let validator = PictureValidator::new("A[BC]", false);

    assert!(matches!(validator.validate("A"), ValidationResult::Valid));
    assert!(matches!(validator.validate("ABC"), ValidationResult::Valid));
    assert!(matches!(
        validator.validate("AB"),
        ValidationResult::Invalid(_)
    ));
}

#[test]
fn picture_validator_supports_required_groups() {
    let validator = PictureValidator::new("A{BC}", false);

    assert!(matches!(validator.validate("ABC"), ValidationResult::Valid));
    assert!(matches!(
        validator.validate("A"),
        ValidationResult::Invalid(_)
    ));
}

#[test]
fn picture_validator_supports_alternatives() {
    let validator = PictureValidator::new("YES,NO", false);

    assert_eq!(validator.apply_input("yes"), Some("YES".to_string()));
    assert_eq!(validator.apply_input("no"), Some("NO".to_string()));
    assert!(matches!(
        validator.validate("maybe"),
        ValidationResult::Invalid(_)
    ));
}

#[test]
fn picture_validator_supports_exact_repetition() {
    let validator = PictureValidator::new("*3#", false);

    assert!(matches!(validator.validate("123"), ValidationResult::Valid));
    assert!(matches!(
        validator.validate("12"),
        ValidationResult::Invalid(_)
    ));
    assert!(matches!(
        validator.validate("1234"),
        ValidationResult::Invalid(_)
    ));
}

#[test]
fn picture_validator_supports_unbounded_repetition() {
    let validator = PictureValidator::new("*#", false);

    assert!(matches!(validator.validate("7"), ValidationResult::Valid));
    assert!(matches!(
        validator.validate("12345"),
        ValidationResult::Valid
    ));
    assert!(matches!(
        validator.validate("12A"),
        ValidationResult::Invalid(_)
    ));
}

#[test]
fn picture_validator_supports_escaped_special_literals() {
    let mut input = InputLine::new(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
        .with_input_validator(InputValidator::Picture(PictureValidator::new(
            "##;#&&", true,
        )));

    for ch in ['1', '2', '#', 'a', 'b'] {
        let _ = input.route_event_to(
            WidgetId::new(1),
            &Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers: Modifiers::default(),
            }),
        );
    }

    assert_eq!(input.text(), "12#AB");
    assert!(input.is_valid());
}

#[test]
fn password_input_line_masks_rendered_text_but_keeps_real_value() {
    let input = InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
        .with_password(true)
        .with_text("secret");
    assert_eq!(input.text(), "secret");

    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window =
        Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(input.into());

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(4, 3).unwrap().symbol, "*");
    assert_eq!(surface.get(5, 3).unwrap().symbol, "*");
}

#[test]
fn invalid_input_line_uses_invalid_style() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        InputLine::new(WidgetId::new(2), Rect::new(1, 1, 6, 1), 6)
            .with_validator(require_non_empty)
            .into(),
    );

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(
        surface.get(4, 3).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn mouse_click_places_input_line_cursor() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6)).with_child(
        InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
            .with_text("abcd")
            .into(),
    );

    root.push_child(window.into());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(5, 3),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(5, 3),
    }));

    let surface = root.render();
    assert_eq!(surface.get(5, 3).unwrap().symbol, "b");
    assert_eq!(root.text_cursor_position(), Some(Point::new(5, 3)));
}

#[test]
fn mouse_drag_selects_input_line_text() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6)).with_child(
        InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
            .with_text("abcd")
            .into(),
    );

    root.push_child(window.into());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(4, 3),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(6, 3),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(6, 3),
    }));

    let surface = root.render();
    assert_eq!(surface.get(4, 3).unwrap().symbol, "a");
    assert_eq!(surface.get(5, 3).unwrap().symbol, "b");
    assert_eq!(
        surface.get(4, 3).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(5, 3).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(surface.get(6, 3).unwrap().symbol, "c");
    assert_eq!(root.text_cursor_position(), Some(Point::new(6, 3)));
}

#[test]
fn focused_input_line_renders_cursor() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        InputLine::new(WidgetId::new(2), Rect::new(1, 1, 6, 1), 6)
            .with_text("abc")
            .into(),
    );

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(4, 3).unwrap().symbol, "a");
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 3)));
}

#[test]
fn focused_input_line_selects_all_text_like_fv() {
    let mut root = Root::new(Rect::new(0, 0, 28, 8));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 18, 5))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                    .with_text("abcd")
                    .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));

    let surface = root.render();

    assert_eq!(
        surface.get(4, 3).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(
        surface.get(5, 3).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(
        surface.get(6, 3).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 3)));
}

#[test]
fn unfocused_input_line_does_not_paint_selection() {
    let mut root = Root::new(Rect::new(0, 0, 28, 8));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 18, 5))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                    .with_text("abcd")
                    .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(3),
                    Rect::new(1, 2, 4, 1),
                    "OK",
                    CommandId::new(1),
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));
    root.set_focus(WidgetId::new(3));

    let surface = root.render();

    assert_eq!(
        surface.get(4, 3).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(5, 3).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn linked_label_click_focuses_target_and_uses_light_style() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    let dialog = Dialog::new(WidgetId::new(1), "Main", Rect::new(1, 1, 18, 5))
        .with_child(
            Label::new(WidgetId::new(2), Rect::new(1, 1, 10, 1), "~N~ame")
                .with_link(WidgetId::new(3))
                .with_markers(true)
                .into(),
        )
        .with_child(InputLine::new(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8).into());

    root.push_child(dialog.into());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 3),
    }));

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    let surface = root.render();
    assert_eq!(surface.get(3, 3).unwrap().symbol, "»");
    assert_eq!(
        surface.get(4, 3).unwrap().style.foreground,
        test_palette_color(11)
    );
    assert_eq!(
        surface.get(4, 3).unwrap().style.background,
        test_palette_color(7)
    );
    assert!(!surface.get(4, 3).unwrap().style.bold);
}

#[test]
fn linked_label_alt_hotkey_focuses_target() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 18, 5))
        .with_child(
            Label::new(WidgetId::new(2), Rect::new(1, 1, 10, 1), "~N~ame")
                .with_link(WidgetId::new(3))
                .into(),
        )
        .with_child(InputLine::new(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8).into())
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .into(),
        );

    root.push_child(window.into());
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(4)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('n'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(3)));
}

#[test]
fn focused_button_uses_focused_style_when_rendered() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 5, 1),
            "Run",
            CommandId::new(42),
        )
        .into(),
    );

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(4, 3).unwrap().symbol, "R");
    assert_eq!(
        surface.get(4, 3).unwrap().style.foreground,
        test_palette_color(15)
    );
    assert_eq!(
        surface.get(4, 3).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn color_dialog_button_uses_raised_body_and_shadow() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 6)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(2, 2, 8, 2),
            "OK",
            CommandId::new(1),
        )
        .default()
        .into(),
    );
    root.push_child(dialog.into());

    let surface = root.render();

    assert_eq!(surface.get(7, 5).unwrap().symbol, " ");
    assert_eq!(
        surface.get(7, 5).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(surface.get(14, 5).unwrap().symbol, "▄");
    assert_eq!(
        surface.get(14, 5).unwrap().style.foreground,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(14, 5).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(surface.get(8, 6).unwrap().symbol, "▀");
    assert_eq!(
        surface.get(10, 6).unwrap().style.foreground,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(10, 6).unwrap().style.background,
        test_palette_color(7)
    );
}

#[test]
fn mouse_clicking_color_dialog_cancel_does_not_recurse_into_focused_button() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(ColorDialog::new(WidgetId::new(900), Theme::default()).into());

    let (button_id, click_position) = match &root.children[0] {
        WidgetNode::ColorDialog(dialog) => {
            let button = dialog
                .buttons
                .iter()
                .find(|button| button.role() == ButtonRole::Cancel)
                .expect("cancel button");
            let content_origin = dialog.window.bounds.origin.offset(1, 1);
            (
                button.id(),
                Point::new(
                    content_origin.x + button.bounds().left() + 1,
                    content_origin.y + button.bounds().top(),
                ),
            )
        }
        other => panic!("expected color dialog, got {other:?}"),
    };

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: click_position,
    }));
    assert_eq!(root.focused(), Some(button_id));

    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: click_position,
    }));

    assert_eq!(command, Some(CM_CANCEL));
}

#[test]
fn pressed_color_button_shifts_and_hides_raised_shadow() {
    let mut button = Button::new(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 2),
        "OK",
        CommandId::new(1),
    )
    .default();
    let mut surface = Surface::new(crate::core::Size::new(20, 10));
    let clip = Rect::new(0, 0, 20, 10);

    let _ = button.route_event_to(
        WidgetId::new(2),
        &Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(2, 2),
        }),
    );
    button.draw(&mut surface, Point::new(0, 0), clip, Point::new(0, 0), None);

    assert_eq!(surface.get(2, 2).unwrap().symbol, " ");
    assert_eq!(surface.get(2, 2).unwrap().style.background, Color::Default);
    assert_eq!(surface.get(9, 2).unwrap().symbol, " ");
    assert_eq!(surface.get(3, 3).unwrap().symbol, " ");
    assert_eq!(surface.get(6, 3).unwrap().symbol, "O");
    assert_eq!(
        surface.get(6, 3).unwrap().style.background,
        button.default_background()
    );
    assert_eq!(surface.get(2, 3).unwrap().style.foreground, Color::Default);
    assert_eq!(surface.get(2, 3).unwrap().style.background, Color::Default);
}

#[test]
fn mouse_hold_tracks_pressed_visual_inside_and_outside_button() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 7)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(2, 2, 8, 2),
            "OK",
            CommandId::new(1),
        )
        .default()
        .into(),
    );
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(7, 5),
    }));
    let pressed_surface = root.render();
    assert_eq!(
        pressed_surface.get(6, 5).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(pressed_surface.get(11, 6).unwrap().symbol, "O");

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 5),
    }));
    let released_surface = root.render();
    assert_eq!(released_surface.get(6, 5).unwrap().symbol, " ");
    assert_eq!(released_surface.get(14, 5).unwrap().symbol, "▄");
    assert_eq!(released_surface.get(15, 5).unwrap().symbol, " ");
    assert_eq!(
        released_surface.get(15, 5).unwrap().style.background,
        test_palette_color(7)
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(7, 5),
    }));
    let repressed_surface = root.render();
    assert_eq!(
        repressed_surface.get(6, 5).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(repressed_surface.get(11, 6).unwrap().symbol, "O");
}

#[test]
fn disabled_button_does_not_take_focus_or_press_on_mouse_click() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    let command = CommandId::new(120);
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 7)).with_child(
        Button::new(WidgetId::new(2), Rect::new(2, 2, 8, 2), "OK", command)
            .default()
            .into(),
    );
    root.push_child(dialog.into());
    root.disable_commands([command]);

    let before = root.render();
    let before_focus = root.focused();

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(7, 5),
        })),
        None
    );
    assert_eq!(root.focused(), before_focus);

    let after_down = root.render();
    assert_eq!(
        after_down.get(6, 5).unwrap().symbol,
        before.get(6, 5).unwrap().symbol
    );
    assert_eq!(
        after_down.get(6, 5).unwrap().style,
        before.get(6, 5).unwrap().style
    );
    assert_eq!(
        after_down.get(11, 6).unwrap().symbol,
        before.get(11, 6).unwrap().symbol
    );

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(7, 5),
        })),
        None
    );
}

#[test]
fn disabled_button_renders_with_disabled_button_style() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    let command = CommandId::new(121);
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 7)).with_child(
        Button::new(WidgetId::new(2), Rect::new(2, 2, 8, 2), "~O~K", command)
            .default()
            .into(),
    );
    root.push_child(dialog.into());
    root.disable_commands([command]);

    let surface = root.render();
    let text = surface.get(11, 5).unwrap();
    let hotkey = surface.get(10, 5).unwrap();

    assert_eq!(text.style.foreground, test_palette_color(0));
    assert_eq!(text.style.background, test_palette_color(8));
    assert_eq!(hotkey.style.foreground, test_palette_color(0));
    assert_eq!(hotkey.style.background, test_palette_color(8));
}

#[test]
fn status_line_draws_items_and_default_hint() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(
                0,
                u16::MAX,
                vec![StatusItem::new(
                    "F1 Help",
                    KeyEvent {
                        code: KeyCode::Function(1),
                        modifiers: Modifiers::default(),
                    },
                    CommandId::new(99),
                )],
            ))
            .with_hint_provider(test_hint),
    );

    let surface = root.render();
    assert_eq!(surface.get(0, 5).unwrap().symbol, " ");
    assert_eq!(surface.get(1, 5).unwrap().symbol, "F");
    assert_eq!(surface.get(9, 5).unwrap().symbol, "│");
}

#[test]
fn status_line_renders_disabled_items_with_disabled_style() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
                "~F1~ Help",
                KeyEvent {
                    code: KeyCode::Function(1),
                    modifiers: Modifiers::default(),
                },
                CommandId::new(99),
            )
            .disabled()],
    )));

    let surface = root.render();
    assert_eq!(surface.get(1, 5).unwrap().symbol, "F");
    assert_eq!(
        surface.get(1, 5).unwrap().style.foreground,
        test_palette_color(8)
    );
    assert_eq!(
        surface.get(1, 5).unwrap().style.background,
        test_palette_color(7)
    );
    assert!(!surface.get(1, 5).unwrap().style.underline);
}

#[test]
fn disabled_status_line_item_uses_selected_disabled_style_while_pressed() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
                "~Q~uit",
                KeyEvent {
                    code: KeyCode::Char('q'),
                    modifiers: Modifiers::default(),
                },
                CommandId::new(77),
            )
            .disabled()],
    )));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 5),
    }));

    let surface = root.render();
    assert_eq!(surface.get(1, 5).unwrap().symbol, "Q");
    assert_eq!(
        surface.get(1, 5).unwrap().style.foreground,
        test_palette_color(8)
    );
    assert_eq!(
        surface.get(1, 5).unwrap().style.background,
        test_palette_color(2)
    );
}

#[test]
fn status_line_switches_items_by_help_context() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(
                10,
                10,
                vec![StatusItem::new(
                    "Input",
                    KeyEvent {
                        code: KeyCode::Function(1),
                        modifiers: Modifiers::default(),
                    },
                    CommandId::new(1),
                )],
            ))
            .with_def(StatusDef::new(
                20,
                20,
                vec![StatusItem::new(
                    "Button",
                    KeyEvent {
                        code: KeyCode::Function(2),
                        modifiers: Modifiers::default(),
                    },
                    CommandId::new(2),
                )],
            ))
            .with_hint_provider(test_hint),
    );

    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 5))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_help_ctx(10)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .with_help_ctx(20)
            .into(),
        );

    root.push_child(window.into());
    let surface = root.render();
    assert_eq!(surface.get(1, 7).unwrap().symbol, "I");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));
    let surface = root.render();
    assert_eq!(surface.get(1, 7).unwrap().symbol, "B");
}

#[test]
fn status_line_click_emits_command() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Quit",
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            },
            CommandId::new(77),
        )],
    )));

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 5),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 5),
        })),
        Some(CommandId::new(77))
    );
}

#[test]
fn disabled_status_line_item_does_not_emit_command_on_key() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
                "~Q~uit",
                KeyEvent {
                    code: KeyCode::Char('q'),
                    modifiers: Modifiers::default(),
                },
                CommandId::new(77),
            )
            .disabled()],
    )));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: Modifiers::default(),
        })),
        None
    );
}

#[test]
fn disabled_status_line_item_does_not_emit_command_on_mouse_click() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
                "~Q~uit",
                KeyEvent {
                    code: KeyCode::Char('q'),
                    modifiers: Modifiers::default(),
                },
                CommandId::new(77),
            )
            .disabled()],
    )));

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 5),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 5),
        })),
        None
    );
}

#[test]
fn root_command_set_disables_status_line_command() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    let command = CommandId::new(77);
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "~Q~uit",
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            },
            command,
        )],
    )));
    root.disable_commands([command]);

    assert!(!root.is_command_enabled(command));
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: Modifiers::default(),
        })),
        None
    );
}

#[test]
fn menu_bar_draws_on_top_row_and_reserves_content_space() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::new(
        "File",
        CommandId::new(1),
        200,
    )]));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(0, 1, 12, 5))
        .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Hello").into());
    root.push_child(window.into());

    let surface = root.render();
    assert_eq!(surface.get(1, 0).unwrap().symbol, "F");
    assert_eq!(surface.get(2, 3).unwrap().symbol, "H");
}

#[test]
fn menu_bar_click_emits_command() {
    let mut root = Root::new(Rect::new(0, 0, 30, 6));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::new(
        "Quit",
        CommandId::new(77),
        200,
    )]));

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 0),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 0),
        })),
        Some(CommandId::new(77))
    );
}

#[test]
fn active_menu_bar_item_drives_status_line_hint() {
    let mut root = Root::new(Rect::new(0, 0, 40, 8));
    root.set_menu_bar(MenuBar::new(vec![
        MenuItem::new("File", CommandId::new(1), 200),
        MenuItem::new("Help", CommandId::new(2), 210),
    ]));
    root.set_status_line(
        StatusLine::new()
            .with_def(StatusDef::new(0, u16::MAX, vec![]))
            .with_hint_provider(test_hint),
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let surface = root.render();
    assert_eq!(surface.get(2, 7).unwrap().symbol, "F");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    let surface = root.render();
    assert_eq!(surface.get(2, 7).unwrap().symbol, "H");
}

#[test]
fn menu_hotkey_emits_command_without_opening_the_menu() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::new("~Quit~", CommandId::new(77), 210).with_hotkey(
                "F3",
                KeyEvent {
                    code: KeyCode::Function(3),
                    modifiers: Modifiers::default(),
                },
            ),
        ],
    )]));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(3),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(77)));
    assert!(root.menu_popup.is_none());
}

#[test]
fn f10_activates_menu_bar_and_down_opens_popup() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Function(10),
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.menu_bar
            .as_ref()
            .and_then(|menu_bar| menu_bar.active_index),
        Some(0)
    );
    assert!(root.menu_popup.is_none());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_popup.is_some());
}

#[test]
fn popup_right_opens_cascading_submenu() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);
}

#[test]
fn popup_mouse_hover_opens_cascading_submenu() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 2),
    }));

    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);
}

#[test]
fn popup_mouse_hover_closes_deeper_branch_on_plain_item() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::submenu(
                "~Recent~",
                210,
                vec![MenuItem::new("Project", CommandId::new(91), 220)],
            ),
            MenuItem::new("About", CommandId::new(92), 230),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 2),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 3),
    }));

    assert_eq!(root.menu_popup.len(), 1);
    assert_eq!(root.current_help_ctx(), 230);
}

#[test]
fn popup_mouse_hover_on_same_submenu_keeps_branch_open() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 2),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(6, 2),
    }));

    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);
}

#[test]
fn popup_mouse_entering_child_popup_keeps_branch_open() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 2),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let child_popup = root.menu_popup.get(1).expect("expected child popup");
    let enter_position = Point::new(child_popup.bounds.left() + 2, child_popup.bounds.top() + 1);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: enter_position,
    }));

    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);
}

#[test]
fn popup_mouse_entering_child_popup_after_menu_click_keeps_branch_open() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    assert_eq!(root.menu_popup.len(), 1);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 2),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let child_popup = root.menu_popup.get(1).expect("expected child popup");
    let enter_position = Point::new(child_popup.bounds.left(), child_popup.bounds.top() + 1);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: enter_position,
    }));

    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);
}

#[test]
fn popup_mouse_on_submenu_row_gutter_keeps_branch_open() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 2),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let parent_popup = root.menu_popup.get(0).expect("expected parent popup");
    let gutter_position = Point::new(
        parent_popup.bounds.right() - 2,
        parent_popup.bounds.top() + 1,
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: gutter_position,
    }));

    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);
}

#[test]
fn popup_mouse_hover_parent_row_stays_selectable_with_open_submenu() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::new("About", CommandId::new(92), 230),
            MenuItem::submenu(
                "~Recent~",
                210,
                vec![MenuItem::new("Project", CommandId::new(91), 220)],
            ),
            MenuItem::new("Quit", CommandId::new(93), 240),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 3),
    }));
    assert_eq!(root.menu_popup.len(), 2);
    assert_eq!(root.current_help_ctx(), 220);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(8, 4),
    }));

    assert_eq!(root.menu_popup.len(), 1);
    assert_eq!(root.current_help_ctx(), 240);
}

#[test]
fn popup_mouse_hover_dead_space_keeps_last_real_item_active() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::new("About", CommandId::new(92), 230),
            MenuItem::new("Quit", CommandId::new(93), 240),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 3),
    }));
    assert_eq!(root.current_help_ctx(), 240);

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(3, 0),
    }));

    assert_eq!(root.menu_popup.len(), 1);
    assert_eq!(root.current_help_ctx(), 240);
}

#[test]
fn nested_popup_escape_closes_only_one_level() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert_eq!(root.menu_popup.len(), 1);
    assert!(root.menu_bar.as_ref().is_some_and(MenuBar::is_active));
}

#[test]
fn nested_popup_left_closes_only_one_level() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::submenu(
            "~Recent~",
            210,
            vec![MenuItem::new("Project", CommandId::new(91), 220)],
        )],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.menu_popup.len(), 2);

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert_eq!(root.menu_popup.len(), 1);
    assert!(root.menu_bar.as_ref().is_some_and(MenuBar::is_active));
}

#[test]
fn root_resize_clears_transient_menu_state() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("Quit", CommandId::new(93), 240)],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    assert_eq!(root.menu_popup.len(), 1);

    root.set_bounds(Rect::new(0, 0, 60, 20));

    assert_eq!(root.bounds(), Rect::new(0, 0, 60, 20));
    assert!(root.menu_popup.is_none());
}

#[test]
fn root_resize_recenters_dialog_within_desktop_area() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::new(
        "~File~",
        CommandId::new(1),
        100,
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        0xffff,
        vec![StatusItem::new(
            "Exit",
            KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            },
            CommandId::new(2),
        )],
    )));
    root.push_child(Dialog::new(WidgetId::new(1), "Dialog", Rect::new(2, 2, 20, 6)).into());

    root.set_bounds(Rect::new(0, 0, 100, 30));

    let dialog_bounds = root.children[0].bounds();
    assert_eq!(dialog_bounds, Rect::new(40, 12, 20, 6));
}

#[test]
fn root_resize_keeps_window_frame_reachable() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(Window::new(WidgetId::new(1), "Main", Rect::new(70, 20, 20, 6)).into());

    root.set_bounds(Rect::new(0, 0, 40, 10));

    let window_bounds = root.children[0].bounds();
    assert_eq!(window_bounds, Rect::new(39, 9, 20, 6));
}

#[test]
fn active_menu_bar_enter_opens_popup_without_hitting_dialog_default() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 1, 6, 1),
                    "OK",
                    CommandId::new(10),
                )
                .default()
                .into(),
            )
            .into(),
    );

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, None);
    assert!(root.menu_popup.is_some());
}

#[test]
fn alt_mnemonic_opens_top_level_menu() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('f'),
        modifiers: Modifiers {
            shift: false,
            control: false,
            alt: true,
        },
    }));

    assert_eq!(command, None);
    assert_eq!(
        root.menu_bar
            .as_ref()
            .and_then(|menu_bar| menu_bar.active_index),
        Some(0)
    );
    assert!(root.menu_popup.is_some());
}

#[test]
fn menu_bar_renders_mnemonic_with_hotkey_style() {
    let mut root = Root::new(Rect::new(0, 0, 20, 4));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let surface = root.render();
    let cell = surface.get(1, 0).unwrap();
    assert_eq!(cell.symbol, "F");
    assert_eq!(cell.style.foreground, test_palette_color(1));
    assert_eq!(cell.style.background, test_palette_color(7));
    assert!(!cell.style.bold);
}

#[test]
fn active_menu_uses_fv_selected_palette_colors() {
    let mut root = Root::new(Rect::new(0, 0, 20, 6));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));

    let surface = root.render();
    let normal_cell = surface.get(0, 0).unwrap();
    let hotkey_cell = surface.get(1, 0).unwrap();

    assert_eq!(normal_cell.style.foreground, test_palette_color(0));
    assert_eq!(normal_cell.style.background, test_palette_color(2));
    assert_eq!(hotkey_cell.style.foreground, test_palette_color(1));
    assert_eq!(hotkey_cell.style.background, test_palette_color(2));
}

#[test]
fn disabled_top_level_menu_is_not_activated_by_f10() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![
        MenuItem::submenu(
            "~File~",
            200,
            vec![MenuItem::new("About", CommandId::new(90), 210)],
        )
        .disabled(),
        MenuItem::submenu(
            "~Help~",
            300,
            vec![MenuItem::new("Index", CommandId::new(91), 310)],
        ),
    ]));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(
        root.menu_bar
            .as_ref()
            .and_then(|menu_bar| menu_bar.active_index),
        Some(1)
    );
}

#[test]
fn menu_bar_mouse_down_opens_popup_immediately() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 0),
        })),
        None
    );
    assert!(root.menu_popup.is_some());
}

#[test]
fn menu_bar_full_click_keeps_popup_open() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    assert!(root.menu_popup.is_some());
    assert_eq!(
        root.menu_bar
            .as_ref()
            .and_then(|menu_bar| menu_bar.active_index),
        Some(0)
    );
}

#[test]
fn popup_escape_is_consumed_and_closes_menu() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_popup.is_some());

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert!(root.menu_popup.is_none());
}

#[test]
fn active_menu_bar_escape_is_consumed_and_deactivates_menu_bar() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let _ = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_bar.as_ref().is_some_and(MenuBar::is_active));

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert!(
        root.menu_bar
            .as_ref()
            .is_some_and(|menu_bar| !menu_bar.is_active())
    );
    assert!(root.menu_popup.is_none());
}

#[test]
fn popup_command_closes_menu_even_when_consumed_by_focused_widget() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~Edit~",
        200,
        vec![MenuItem::new("Cu~t~", CM_CUT, 210)],
    )]));
    root.push_child(
        EditWindow::new(
            WidgetId::new(1),
            "demo.txt",
            Rect::new(1, 1, 24, 8),
            "alpha",
        )
        .into(),
    );

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_popup.is_some());

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert!(root.menu_popup.is_none());

    let editor_text = match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window"),
    };
    assert_eq!(editor_text, "pha");
}

#[test]
fn unavailable_popup_command_stays_open_and_does_not_mutate_editor() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~Edit~",
        200,
        vec![MenuItem::new("Cu~t~", CM_CUT, 210)],
    )]));
    root.push_child(
        EditWindow::new(
            WidgetId::new(1),
            "demo.txt",
            Rect::new(1, 1, 24, 8),
            "alpha",
        )
        .into(),
    );

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_popup.is_some());

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert!(root.menu_popup.is_some());

    let editor_text = match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window"),
    };
    assert_eq!(editor_text, "alpha");
}

#[test]
fn f10_toggles_active_menu_bar_off() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let _ = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_bar.as_ref().is_some_and(MenuBar::is_active));

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert!(
        root.menu_bar
            .as_ref()
            .is_some_and(|menu_bar| !menu_bar.is_active())
    );
    assert!(root.menu_popup.is_none());
}

#[test]
fn menu_control_keys_beat_status_line_esc_shortcut() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Esc Cancel",
            KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            },
            CommandId::new(77),
        )],
    )));

    let _ = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(10),
        modifiers: Modifiers::default(),
    }));
    let _ = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));
    assert!(root.menu_popup.is_some());

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert!(root.menu_popup.is_none());
}

#[test]
fn top_level_menu_mnemonics_beat_conflicting_status_line_shortcuts() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "~F~ile",
            KeyEvent {
                code: KeyCode::Function(12),
                modifiers: Modifiers::default(),
            },
            CommandId::new(77),
        )],
    )));

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('f'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(result, EventDispatch::Consumed(None));
    assert!(root.menu_popup.is_some());
}

#[test]
fn status_line_alt_mnemonic_triggers_non_alt_key_item() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "~Z~oom",
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers::default(),
            },
            CommandId::new(77),
        )],
    )));

    let shifted_result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('Z'),
        modifiers: Modifiers {
            alt: true,
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(shifted_result, EventDispatch::Continue);

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('Z'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(result, EventDispatch::Consumed(Some(CommandId::new(77))));
}

#[test]
fn status_line_alt_mnemonic_ignores_unmarked_items_with_same_letter() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![
            StatusItem::new(
                "F2 Save",
                KeyEvent {
                    code: KeyCode::Function(2),
                    modifiers: Modifiers::default(),
                },
                CommandId::new(7776),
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
                CommandId::new(7777),
            ),
        ],
    )));

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('s'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(result, EventDispatch::Consumed(Some(CommandId::new(7777))));
}

#[test]
fn status_line_alt_shortcuts_still_work_without_menu_mnemonic_conflict() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Alt+B Box",
            KeyEvent {
                code: KeyCode::Char('b'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            CommandId::new(77),
        )],
    )));

    let shifted_result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('B'),
        modifiers: Modifiers {
            alt: true,
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(shifted_result, EventDispatch::Continue);

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('B'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(result, EventDispatch::Consumed(Some(CommandId::new(77))));
    assert!(root.menu_popup.is_none());
}

#[test]
fn popup_outside_click_closes_and_continues_to_underlying_widget() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Confirm", Rect::new(2, 2, 24, 7))
            .with_child(
                Button::new(
                    WidgetId::new(2),
                    Rect::new(1, 2, 8, 1),
                    "OK",
                    CommandId::new(10),
                )
                .into(),
            )
            .into(),
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    assert!(root.menu_popup.is_some());

    let button_pos = Point::new(4, 5);
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: button_pos,
        })),
        None
    );
    assert!(root.menu_popup.is_none());

    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: button_pos,
    }));
    assert_eq!(command, Some(CommandId::new(10)));
}

#[test]
fn status_line_shortcut_stays_active_while_popup_is_open() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "q Quit",
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            },
            CommandId::new(77),
        )],
    )));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    assert!(root.menu_popup.is_some());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(77)));
    assert!(root.menu_popup.is_none());
}

#[test]
fn status_line_mouse_click_stays_active_while_popup_is_open() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Quit",
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            },
            CommandId::new(77),
        )],
    )));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    assert!(root.menu_popup.is_some());

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 9),
        })),
        None
    );
    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(1, 9),
    }));

    assert_eq!(command, Some(CommandId::new(77)));
    assert!(root.menu_popup.is_none());
}

#[test]
fn popup_separator_is_not_selectable_by_keyboard_navigation() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::new("Open", CommandId::new(1), 210),
            MenuItem::separator(),
            MenuItem::new("Save", CommandId::new(2), 220),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(
        root.menu_popup
            .as_ref()
            .and_then(|popup| popup.active_index),
        Some(2)
    );
}

#[test]
fn popup_keyboard_navigation_skips_disabled_items() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::new("Open", CommandId::new(1), 210),
            MenuItem::new("Save", CommandId::new(2), 220).disabled(),
            MenuItem::new("Close", CommandId::new(3), 230),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(
        root.menu_popup
            .as_ref()
            .and_then(|popup| popup.active_index),
        Some(2)
    );
}

#[test]
fn popup_shortcuts_share_one_right_aligned_column() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![
            MenuItem::new("A", CommandId::new(1), 210).with_hotkey(
                "F2",
                KeyEvent {
                    code: KeyCode::Function(2),
                    modifiers: Modifiers::default(),
                },
            ),
            MenuItem::new("Longer item", CommandId::new(2), 220).with_hotkey(
                "Ctrl+X",
                KeyEvent {
                    code: KeyCode::Char('x'),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
            ),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let popup = root.menu_popup.as_ref().unwrap();
    let bounds = popup.bounds;
    let surface = root.render();

    let first_f2_end_x = (bounds.left() + 1..bounds.right())
        .find(|&x| {
            surface
                .get(x as u16, (bounds.top() + 1) as u16)
                .unwrap()
                .symbol
                == "2"
        })
        .unwrap();
    let second_ctrl_end_x = (bounds.left() + 1..bounds.right())
        .find(|&x| {
            surface
                .get(x as u16, (bounds.top() + 2) as u16)
                .unwrap()
                .symbol
                == "X"
        })
        .unwrap();

    assert_eq!(first_f2_end_x, second_ctrl_end_x);
}

#[test]
fn disabled_popup_item_does_not_emit_command() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("Quit", CommandId::new(77), 210).disabled()],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, None);
    assert!(root.menu_popup.is_some());
}

#[test]
fn window_shadow_affects_cells_outside_window_bounds() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 10, 4));

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(11, 2).unwrap().symbol, "░");
    assert_eq!(
        surface.get(11, 2).unwrap().style.foreground,
        test_palette_color(8)
    );
    assert_eq!(
        surface.get(11, 2).unwrap().style.background,
        test_palette_color(0)
    );
    assert_eq!(surface.get(3, 5).unwrap().symbol, "░");
    assert_eq!(
        surface.get(3, 5).unwrap().style.foreground,
        test_palette_color(8)
    );
    assert_eq!(
        surface.get(3, 5).unwrap().style.background,
        test_palette_color(0)
    );
}

#[test]
fn popup_shadow_uses_same_two_by_one_offset_as_dialogs() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(90), 210)],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let surface = root.render();
    let popup = root.menu_popup.as_ref().unwrap();
    let bounds = popup.bounds;
    let right = u16::try_from(bounds.right()).unwrap();
    let top_plus_one = u16::try_from(bounds.top() + 1).unwrap();
    let bottom = u16::try_from(bounds.bottom()).unwrap();
    let bottom_shadow_start = u16::try_from(bounds.left() + SHADOW_OFFSET_X).unwrap();
    let before_bottom_shadow = u16::try_from(bounds.left() + SHADOW_OFFSET_X - 1).unwrap();

    assert_eq!(surface.get(right, top_plus_one).unwrap().symbol, "░");
    assert_eq!(
        surface.get(right, top_plus_one).unwrap().style.foreground,
        test_palette_color(8)
    );
    assert_eq!(
        surface.get(right, top_plus_one).unwrap().style.background,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(bottom_shadow_start, bottom).unwrap().symbol,
        "░"
    );
    assert_eq!(
        surface
            .get(bottom_shadow_start, bottom)
            .unwrap()
            .style
            .foreground,
        test_palette_color(8)
    );
    assert_eq!(
        surface
            .get(bottom_shadow_start, bottom)
            .unwrap()
            .style
            .background,
        test_palette_color(0)
    );
    assert_ne!(
        surface
            .get(before_bottom_shadow, bottom)
            .unwrap()
            .style
            .background,
        test_palette_color(0)
    );
}

#[test]
fn f6_cycles_between_top_level_views() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 1, 16, 6)).into());
    root.push_child(
        Dialog::new(WidgetId::new(3), "Dialog", Rect::new(12, 8, 20, 7))
            .with_child(InputLine::new(WidgetId::new(4), Rect::new(2, 2, 10, 1), 10).into())
            .into(),
    );

    assert_eq!(root.focused(), Some(WidgetId::new(1)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(6),
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(6),
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(4)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(6),
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(6),
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn next_and_prev_commands_cycle_between_top_level_views() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 1, 16, 6)).into());
    root.push_child(
        Dialog::new(WidgetId::new(3), "Dialog", Rect::new(12, 8, 20, 7))
            .with_child(InputLine::new(WidgetId::new(4), Rect::new(2, 2, 10, 1), 10).into())
            .into(),
    );

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(root.is_command_enabled(CM_NEXT));
    assert!(root.is_command_enabled(CM_PREV));

    assert_eq!(root.handle_event(&Event::Command(CM_NEXT)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    assert_eq!(root.handle_event(&Event::Command(CM_NEXT)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(4)));

    assert_eq!(root.handle_event(&Event::Command(CM_PREV)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    assert_eq!(root.handle_event(&Event::Command(CM_PREV)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn next_and_prev_commands_require_window_like_focus() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Editor::new(WidgetId::new(1), Rect::new(1, 1, 20, 4), "text").into());

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(!root.is_command_enabled(CM_NEXT));
    assert!(!root.is_command_enabled(CM_PREV));

    root.push_child(Window::new(WidgetId::new(2), "Window", Rect::new(25, 1, 18, 6)).into());
    root.set_focus(WidgetId::new(2));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert!(root.is_command_enabled(CM_NEXT));
    assert!(root.is_command_enabled(CM_PREV));
}

#[test]
fn next_and_prev_commands_do_not_escape_modal_view() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    assert!(
        root.begin_modal(
            Dialog::new(WidgetId::new(2), "Modal", Rect::new(12, 8, 20, 7))
                .with_child(InputLine::new(WidgetId::new(3), Rect::new(2, 2, 10, 1), 10).into())
                .into(),
        )
    );

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(root.handle_event(&Event::Command(CM_NEXT)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(root.handle_event(&Event::Command(CM_PREV)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(3)));
}

#[test]
fn top_level_activation_brings_view_to_front() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 22, 8)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(8, 3, 22, 8)).into());

    assert_eq!(root.children[0].id(), WidgetId::new(1));
    assert_eq!(root.children[1].id(), WidgetId::new(2));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 2),
    }));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert_eq!(root.children[0].id(), WidgetId::new(2));
    assert_eq!(root.children[1].id(), WidgetId::new(1));
}

#[test]
fn set_focus_brings_top_level_view_to_front() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 22, 8)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(8, 3, 22, 8)).into());

    root.set_focus(WidgetId::new(1));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert_eq!(root.children[0].id(), WidgetId::new(2));
    assert_eq!(root.children[1].id(), WidgetId::new(1));
}

#[test]
fn arrow_keys_do_not_move_focus_between_top_level_views() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 1, 16, 6)).into());

    assert_eq!(root.focused(), Some(WidgetId::new(1)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Default::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(1)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Default::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn input_line_down_arrow_does_not_change_focus() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 24, 8))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(2, 1, 10, 1), 10)
                .with_text("abc")
                .into(),
        )
        .with_child(
            RadioButtons::new(WidgetId::new(3), Rect::new(2, 3, 14, 2), ["~O~ne", "~T~wo"]).into(),
        );

    root.push_child(dialog.into());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn mouse_click_focuses_and_activates_button() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
        .with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "One",
                CommandId::new(10),
            )
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 2, 6, 1),
                "Two",
                CommandId::new(120),
            )
            .into(),
        );

    root.push_child(window.into());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let press = Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 4),
    });
    assert_eq!(root.handle_event(&press), None);
    assert_eq!(root.focused(), Some(WidgetId::new(3)));

    let release = Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(3, 4),
    });
    assert_eq!(root.handle_event(&release), Some(CommandId::new(120)));
}

#[test]
fn mouse_release_outside_button_cancels_press() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "Run",
            CommandId::new(42),
        )
        .into(),
    );

    root.push_child(window.into());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 3),
    }));

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(15, 7),
        })),
        None
    );

    let surface = root.render();
    assert!(!surface.get(3, 3).unwrap().style.bold);
}

#[test]
fn clicking_window_frame_focuses_first_control_in_window() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6))
        .with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "One",
                CommandId::new(10),
            )
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 2, 6, 1),
                "Two",
                CommandId::new(120),
            )
            .into(),
        );

    root.push_child(window.into());
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Default::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(3)));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(2, 1),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn dialog_enter_activates_focused_button_before_default_button() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(10, 1, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    root.push_child(dialog.into());
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.focused(), Some(WidgetId::new(3)));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(command, Some(CommandId::new(120)));
}

#[test]
fn dialog_enter_falls_back_to_default_button_for_non_button_target() {
    let mut dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), "Prompt").into())
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    let command = dialog.route_event_to(
        WidgetId::new(2),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(command.command_id(), Some(CommandId::new(10)));
}

#[test]
fn dialog_enter_falls_back_to_default_button_for_input_line() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .with_text("ok")
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    root.push_child(dialog.into());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(10)));
}

#[test]
fn dialog_blocks_default_command_when_input_is_invalid() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    root.push_child(dialog.into());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert_eq!(root.feedback().map(Feedback::message), Some("required"));
}

#[test]
fn dialog_clicking_ok_refocuses_invalid_input() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    root.push_child(dialog.into());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(3, 5),
    }));
    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(3, 5),
    }));

    assert_eq!(command, None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert_eq!(root.feedback().map(Feedback::message), Some("required"));
}

#[test]
fn invalid_dialog_feedback_renders_on_root_status_line() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    root.set_status_line(StatusLine::new());
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        );

    root.push_child(dialog.into());
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    let surface = root.render();
    assert_eq!(surface.get(0, 9).unwrap().symbol, "│");
    assert_eq!(surface.get(2, 9).unwrap().symbol, "E");
    assert_eq!(
        surface.get(2, 9).unwrap().style.background,
        test_palette_color(1)
    );
    assert!(surface.get(2, 9).unwrap().style.bold);
    assert_eq!(
        surface.get(0, 9).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(surface.get(1, 9).unwrap().symbol, " ");
    assert_eq!(
        surface.get(1, 9).unwrap().style.background,
        test_palette_color(1)
    );
    assert_eq!(
        surface.get(29, 9).unwrap().style.background,
        test_palette_color(1)
    );
}

#[test]
fn valid_input_clears_its_own_feedback() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        );

    root.push_child(dialog.into());
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    assert!(root.feedback().is_some());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('x'),
        modifiers: Modifiers::default(),
    }));

    assert!(root.feedback().is_none());
}

#[test]
fn dialog_cancel_bypasses_validation() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    root.push_child(dialog.into());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(120)));
}

#[test]
fn dialog_escape_returns_cancel_command() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6))
        .with_child(
            Button::new(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default()
            .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(3),
                Rect::new(10, 1, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel()
            .into(),
        );

    root.push_child(dialog.into());
    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(120)));
}

#[test]
fn dialog_frame_omits_zoom_and_grow_controls() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default()
        .into(),
    );

    root.push_child(dialog.into());
    root.set_focus(WidgetId::new(4));
    let surface = root.render();

    assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
    assert_eq!(surface.get(4, 1).unwrap().symbol, "■");
    assert_eq!(
        surface.get(4, 1).unwrap().style.foreground,
        test_palette_color(2)
    );
    assert_eq!(
        surface.get(4, 1).unwrap().style.background,
        test_palette_color(7)
    );
    assert_ne!(surface.get(12, 1).unwrap().symbol, "□");
    assert_ne!(surface.get(15, 5).unwrap().symbol, "◢");
}

#[test]
fn dialog_frame_close_click_emits_modal_cancel_result() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default()
        .into(),
    );

    root.push_child(dialog.into());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(4, 1),
    }));
    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(4, 1),
    }));

    assert_eq!(command, Some(CM_CANCEL));
}

#[test]
fn status_line_close_command_emits_cancel_for_dialog_shell() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Close",
            KeyEvent {
                code: KeyCode::Function(3),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            },
            CM_CLOSE,
        )],
    )));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default()
        .into(),
    );
    root.push_child(dialog.into());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(3),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, Some(CM_CANCEL));
}

#[test]
fn mouse_dragging_dialog_by_top_row_moves_it_and_uses_drag_frame() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default()
        .into(),
    );
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(8, 1),
    }));
    let dragged_surface = root.render();
    assert_eq!(dragged_surface.get(1, 1).unwrap().symbol, "┌");
    assert_eq!(
        dragged_surface.get(1, 1).unwrap().style.foreground,
        test_palette_color(10)
    );
    assert_eq!(
        dragged_surface.get(1, 1).unwrap().style.background,
        test_palette_color(7)
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(12, 4),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(5, 4, 16, 5));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(12, 4),
    }));
    let released_surface = root.render();
    assert_eq!(released_surface.get(5, 4).unwrap().symbol, "╔");
}

#[test]
fn ctrl_f5_enters_dialog_keyboard_move_mode_and_enter_commits() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5))
        .with_child(InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).into());
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            shift: false,
            control: true,
            alt: false,
        },
    }));
    let drag_surface = root.render();
    assert_eq!(drag_surface.get(1, 1).unwrap().symbol, "┌");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(2, 1, 16, 5));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    let committed_surface = root.render();
    assert_eq!(committed_surface.get(2, 1).unwrap().symbol, "╔");
}

#[test]
fn ctrl_f5_escape_restores_original_dialog_position() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5))
        .with_child(InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).into());
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            shift: false,
            control: true,
            alt: false,
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(2, 1, 16, 5));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(1, 1, 16, 5));
}

#[test]
fn dialog_keyboard_move_does_not_resize_with_shift_arrows() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5))
        .with_child(InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).into());
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            shift: false,
            control: true,
            alt: false,
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(root.children[0].bounds(), Rect::new(2, 1, 16, 5));
}

#[test]
fn keyboard_drag_ctrl_arrows_move_window_in_both_axes() {
    let mut root = Root::new(Rect::new(0, 0, 60, 24));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(20, 10, 20, 6)).into());

    let _ = root.handle_event(&Event::Command(CM_RESIZE));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Up,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(root.children[0].bounds(), Rect::new(12, 2, 20, 6));
}

#[test]
fn keyboard_resize_ctrl_shift_arrows_resize_window_in_both_axes() {
    let mut root = Root::new(Rect::new(0, 0, 60, 24));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(20, 10, 20, 6)).into());

    let _ = root.handle_event(&Event::Command(CM_RESIZE));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            control: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers {
            shift: true,
            control: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(root.children[0].bounds(), Rect::new(20, 10, 28, 14));
}

#[test]
fn keyboard_resize_escape_restores_zoom_state() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).into());

    let _ = root.handle_event(&Event::Command(CM_ZOOM));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 50, 16));

    let _ = root.handle_event(&Event::Command(CM_RESIZE));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 50, 16));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 50, 16));

    let _ = root.handle_event(&Event::Command(CM_ZOOM));
    assert_eq!(root.children[0].bounds(), Rect::new(4, 2, 20, 6));
}

#[test]
fn dragging_recentered_dialog_uses_updated_desktop_bounds() {
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(2, 1, 34, 8))
        .with_child(InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).into());
    root.push_child(dialog.into());
    root.set_bounds(Rect::new(0, 0, 100, 40));

    let original_bounds = root.children[0].bounds();
    let title_point = Point::new(original_bounds.left() + 5, original_bounds.top());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: title_point,
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(title_point.x, title_point.y + 1),
    }));

    let moved_bounds = root.children[0].bounds();
    assert_eq!(moved_bounds.left(), original_bounds.left());
    assert_eq!(moved_bounds.top(), original_bounds.top() + 1);
}

#[test]
fn mouse_dragging_dialog_stops_at_all_desktop_edges() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(10, 3, 16, 5))
        .with_child(InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).into());
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(16, 3),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(-20, -20),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 16, 5));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(200, 200),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(24, 7, 16, 5));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(200, 200),
    }));
}

#[test]
fn keyboard_dragging_dialog_stops_at_all_desktop_edges() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(10, 3, 16, 5))
        .with_child(InputLine::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).into());
    root.push_child(dialog.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            shift: false,
            control: true,
            alt: false,
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Home,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::PageUp,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 16, 5));

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::PageDown,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(24, 7, 16, 5));
}

#[test]
fn active_dialog_uses_double_line_frame_glyphs_in_color_theme() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default()
        .into(),
    );

    root.push_child(dialog.into());
    root.set_focus(WidgetId::new(4));
    let surface = root.render();

    assert_eq!(surface.get(1, 1).unwrap().symbol, "╔");
    assert_eq!(surface.get(16, 1).unwrap().symbol, "╗");
    assert_eq!(surface.get(1, 5).unwrap().symbol, "╚");
    assert_eq!(surface.get(16, 5).unwrap().symbol, "╝");
}

#[test]
fn plain_window_uses_active_blue_window_palette_and_static_text_colors() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_child(StaticText::new(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window").into());

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert_eq!(surface.get(1, 1).unwrap().symbol, "╔");
    assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
    assert_eq!(
        surface.get(3, 1).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(4, 1).unwrap().style.foreground,
        test_palette_color(10)
    );
    assert_eq!(
        surface.get(17, 1).unwrap().style.foreground,
        test_palette_color(10)
    );
    assert_eq!(
        surface.get(2, 2).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(4, 4).unwrap().style.foreground,
        test_palette_color(11)
    );
    assert_eq!(
        surface.get(4, 4).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn active_window_renders_builtin_frame_number() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_number(3)
        .with_child(StaticText::new(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window").into());

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(14, 1).unwrap().symbol, "3");
    assert_eq!(
        surface.get(14, 1).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn active_window_uses_fv_two_cell_green_grow_marker() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_child(StaticText::new(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window").into());

    root.push_child(window.into());
    let surface = root.render();

    assert_eq!(surface.get(19, 6).unwrap().symbol, "─");
    assert_eq!(surface.get(20, 6).unwrap().symbol, "┘");
    assert_eq!(
        surface.get(19, 6).unwrap().style.foreground,
        test_palette_color(10)
    );
    assert_eq!(
        surface.get(20, 6).unwrap().style.foreground,
        test_palette_color(10)
    );
}

#[test]
fn standard_scrollbars_draw_in_fv_window_frame_positions() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let mut window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_standard_scrollbar(StandardScrollBarOptions::horizontal())
        .with_standard_scrollbar(StandardScrollBarOptions::vertical());
    window.set_scrollbar_params(ScrollBarOrientation::Horizontal, 5, 0, 10, 3, 1);
    window.set_scrollbar_params(ScrollBarOrientation::Vertical, 8, 0, 20, 5, 1);
    root.push_child(window.into());

    let surface = root.render();

    assert_eq!(surface.get(3, 6).unwrap().symbol, "◄");
    assert_eq!(surface.get(18, 6).unwrap().symbol, "►");
    assert_eq!(surface.get(11, 6).unwrap().symbol, "■");
    assert_eq!(surface.get(20, 2).unwrap().symbol, "▲");
    assert_eq!(surface.get(20, 5).unwrap().symbol, "▼");
}

#[test]
fn keyboard_handled_standard_scrollbar_moves_when_window_is_focused() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let mut window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_standard_scrollbar(StandardScrollBarOptions::vertical().with_keyboard());
    window.set_scrollbar_params(ScrollBarOrientation::Vertical, 1, 0, 3, 1, 1);
    root.push_child(window.into());

    let before = root.render();
    let before_thumb = (2..6)
        .find(|y| before.get(20, *y).unwrap().symbol == "■")
        .unwrap();

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));

    let after = root.render();
    let after_thumb = (2..6)
        .find(|y| after.get(20, *y).unwrap().symbol == "■")
        .unwrap();
    assert!(after_thumb >= before_thumb);
}

#[test]
fn mouse_clicking_standard_scrollbar_arrow_changes_value() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let mut window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_standard_scrollbar(StandardScrollBarOptions::horizontal());
    window.set_scrollbar_params(ScrollBarOrientation::Horizontal, 5, 0, 10, 3, 1);
    root.push_child(window.into());

    let before = root.render();
    let before_thumb = (3..19)
        .find(|x| before.get(*x, 6).unwrap().symbol == "■")
        .unwrap();

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(18, 6),
    }));

    let after = root.render();
    let after_thumb = (3..19)
        .find(|x| after.get(*x, 6).unwrap().symbol == "■")
        .unwrap();
    assert!(after_thumb >= before_thumb);
}

#[test]
fn bound_scroller_syncs_standard_scrollbars_and_scrolls_vertically() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_standard_scrollbar(StandardScrollBarOptions::vertical().with_keyboard())
        .with_child(
            Scroller::new(
                WidgetId::new(2),
                Rect::new(0, 0, 16, 4),
                "row0\nrow1\nrow2\nrow3\nrow4\nrow5",
            )
            .with_vertical_standard_scrollbar()
            .into(),
        );
    root.push_child(window.into());

    let before = root.render();
    assert_eq!(before.get(5, 2).unwrap().symbol, "0");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));

    let after = root.render();
    assert_eq!(after.get(5, 2).unwrap().symbol, "1");
}

#[test]
fn bound_scroller_scrolls_horizontally_from_standard_scrollbar_mouse_click() {
    let mut root = Root::new(Rect::new(0, 0, 50, 14));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 16, 8))
        .with_standard_scrollbar(StandardScrollBarOptions::horizontal())
        .with_child(
            Scroller::new(
                WidgetId::new(2),
                Rect::new(0, 0, 18, 4),
                "0123456789ABCDEFGHIJKLMN",
            )
            .with_horizontal_standard_scrollbar()
            .into(),
        );
    root.push_child(window.into());

    let before = root.render();
    assert_eq!(before.get(2, 2).unwrap().symbol, "0");

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(14, 8),
    }));

    let after = root.render();
    assert_eq!(after.get(2, 2).unwrap().symbol, "1");
}

#[test]
fn scroller_handles_mouse_wheel_inside_viewport() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 8)).with_child(
        Scroller::new(
            WidgetId::new(2),
            Rect::new(0, 0, 16, 4),
            "row0\nrow1\nrow2\nrow3\nrow4",
        )
        .into(),
    );
    root.push_child(window.into());

    let before = root.render();
    assert_eq!(before.get(5, 2).unwrap().symbol, "0");

    let _ = root.handle_event(&Event::Mouse(MouseEvent::ScrollDown {
        position: Point::new(4, 3),
    }));

    let after = root.render();
    assert_eq!(after.get(5, 2).unwrap().symbol, "1");
}

#[test]
fn bound_scroller_resizes_with_window_and_updates_scrollbar_range() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 12, 8))
        .with_standard_scrollbar(StandardScrollBarOptions::horizontal())
        .with_child(
            Scroller::new(
                WidgetId::new(2),
                Rect::new(0, 0, 4, 2),
                "0123456789ABCDEFGHIJ",
            )
            .with_horizontal_standard_scrollbar()
            .into(),
        );
    root.push_child(window.into());

    let before = root.render();
    assert_eq!(before.get(2, 2).unwrap().symbol, "0");
    assert_eq!(before.get(11, 2).unwrap().symbol, "9");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    let after = root.render();
    assert_eq!(after.get(2, 2).unwrap().symbol, "0");
    assert_eq!(after.get(13, 2).unwrap().symbol, "B");
}

#[test]
fn edit_window_indicator_tracks_cursor_location() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha\nbeta\ngamma",
    );
    root.push_child(edit_window.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));

    let surface = root.render();
    let indicator_text: String = (3..17)
        .map(|x| surface.get(x, 8).unwrap().symbol.as_str())
        .collect();
    assert!(indicator_text.contains(" 2:3 "));
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 3)));
}

#[test]
fn edit_window_indicator_shows_modified_flag_after_edit() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('!'),
        modifiers: Modifiers::default(),
    }));

    let surface = root.render();
    assert_eq!(surface.get(4, 8).unwrap().symbol, "M");
}

#[test]
fn file_editor_loads_and_saves_file_contents() {
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let source_path = std::env::temp_dir().join(format!("fvision_file_editor_source_{unique}.txt"));
    let save_path = std::env::temp_dir().join(format!("fvision_file_editor_save_{unique}.txt"));
    fs::write(&source_path, b"alpha\nbeta").expect("write source");

    let mut file_editor =
        FileEditor::from_path(WidgetId::new(1), Rect::new(0, 0, 20, 4), &source_path)
            .expect("load source file");
    let normalized_source = normalize_file_dialog_path(&source_path);
    let normalized_save = normalize_file_dialog_path(&save_path);

    assert_eq!(file_editor.text(), "alpha\nbeta");
    assert_eq!(file_editor.file_name(), Some(normalized_source.as_path()));

    file_editor.set_text_content("gamma");
    file_editor.save_as(&save_path).expect("save as");

    let saved = fs::read_to_string(&save_path).expect("read saved file");
    assert_eq!(saved, "gamma");
    assert_eq!(file_editor.file_name(), Some(normalized_save.as_path()));
    assert!(!file_editor.modified());

    let _ = fs::remove_file(source_path);
    let _ = fs::remove_file(save_path);
}

#[test]
fn edit_window_shift_selection_highlights_and_replaces_text() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    let selected = root.render();
    assert_eq!(
        selected.get(2, 2).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(
        selected.get(2, 2).unwrap().style.foreground,
        test_palette_color(4)
    );
    assert_eq!(
        selected.get(3, 2).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(
        selected.get(3, 2).unwrap().style.foreground,
        test_palette_color(4)
    );

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('X'),
        modifiers: Modifiers::default(),
    }));

    let replaced = root.render();
    assert_eq!(replaced.get(2, 2).unwrap().symbol, "X");
    assert_eq!(replaced.get(3, 2).unwrap().symbol, "p");
}

#[test]
fn edit_window_mouse_drag_selection_highlights_range() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(2, 2),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(4, 2),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(4, 2),
    }));

    let surface = root.render();
    assert_eq!(
        surface.get(2, 2).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(
        surface.get(2, 2).unwrap().style.foreground,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(3, 2).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(
        surface.get(3, 2).unwrap().style.foreground,
        test_palette_color(4)
    );
}

#[test]
fn edit_window_editor_shortcuts_are_applied() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window.into());

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window as first child"),
    };
    let editor_clipboard = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_clipboard(),
        _ => panic!("expected edit window as first child"),
    };

    let shift_right = Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    });
    let ctrl = |ch| {
        Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        })
    };

    // Select first two chars and cut.
    assert_eq!(root.handle_event(&shift_right), None);
    assert_eq!(root.handle_event(&shift_right), None);
    assert_eq!(root.handle_event(&ctrl('x')), None);
    assert_eq!(editor_text(&root), "pha");

    // Undo / redo cut.
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "alpha");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "pha");
    assert_eq!(editor_clipboard(&root), Some("al".to_owned()));

    // Paste command is consumed and mutates the buffer.
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Home,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(root.handle_event(&ctrl('v')), None);
    assert_eq!(editor_text(&root), "alpha");

    // Copy key path is also consumed.
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('c'),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Modifiers::default(),
        })),
        None
    );

    // Undo and redo paste.
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "pha");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "alpha");
}

#[test]
fn edit_window_undo_redo_tracks_normal_editing_keys() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window.into());

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window as first child"),
    };
    let ctrl = |ch| {
        Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        })
    };

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('!'),
        modifiers: Modifiers::default(),
    }));
    assert_eq!(editor_text(&root), "alpha!");
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "alpha");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "alpha!");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Backspace,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(editor_text(&root), "alpha");
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "alpha!");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "alpha");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Home,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Tab,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(editor_text(&root), "\talpha");
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "alpha");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "\talpha");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(editor_text(&root), "\talpha\n");
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "\talpha");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "\talpha\n");
}

#[test]
fn edit_window_delete_join_is_undoable() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha\nbeta",
    );
    root.push_child(edit_window.into());

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window as first child"),
    };
    let ctrl = |ch| {
        Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        })
    };

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Delete,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(editor_text(&root), "alphabeta");
    assert_eq!(root.handle_event(&ctrl('z')), None);
    assert_eq!(editor_text(&root), "alpha\nbeta");
    assert_eq!(root.handle_event(&ctrl('y')), None);
    assert_eq!(editor_text(&root), "alphabeta");
}

#[test]
fn editor_renders_composed_emoji_as_single_cell_symbol() {
    let emoji = "😶‍🌫️";
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.push_child(Editor::new(WidgetId::new(1), Rect::new(1, 1, 12, 3), "").into());
    root.set_focus(WidgetId::new(1));
    for ch in emoji.chars() {
        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char(ch),
            modifiers: Modifiers::default(),
        }));
    }

    let surface = root.render();
    assert_eq!(surface.get(1, 1).unwrap().symbol, emoji);
    assert_eq!(root.text_cursor_position(), Some(Point::new(3, 1)));
}

#[test]
fn official_special_char_groups_include_expected_unicode_blocks() {
    let groups = official_special_char_groups();
    assert!(groups.iter().any(|group| group.name == "Arrows"));
    assert!(groups.iter().any(|group| group.name == "Box Drawing"));
    assert!(groups.iter().any(|group| group.name == "Latin Extended-A"));

    let arrows = groups
        .iter()
        .find(|group| group.name == "Arrows")
        .expect("arrows group present");
    assert!(arrows.entries.iter().any(|entry| entry.text == "←"));

    let box_drawing = groups
        .iter()
        .find(|group| group.name == "Box Drawing")
        .expect("box drawing group present");
    assert!(box_drawing.entries.iter().any(|entry| entry.text == "│"));
}

#[test]
fn official_emoji_topics_keep_keycaps_and_flags() {
    let topics = official_emoji_topics();
    let symbols = topics
        .iter()
        .flat_map(|topic| topic.entries.iter().map(|entry| entry.text.as_str()))
        .collect::<Vec<_>>();
    let names = topics
        .iter()
        .flat_map(|topic| topic.entries.iter().map(|entry| entry.name.as_str()))
        .collect::<Vec<_>>();

    assert!(symbols.contains(&"#️⃣"));
    assert!(names.iter().any(|name| name.starts_with("keycap: ")));
    assert!(symbols.contains(&"🇺🇸"));
    assert!(names.contains(&"flag: England"));
    assert!(symbols.contains(&"🏳️‍🌈"));
    assert!(symbols.contains(&"🏳️‍⚧️"));
    assert!(symbols.contains(&"🏴‍☠️"));
    assert!(symbols.contains(&"🏴"));
    assert!(symbols.contains(&"🏳️"));
    assert!(symbols.contains(&"😀"));
    assert!(symbols.contains(&"☠️"));
}

#[test]
fn command_event_shares_clipboard_across_edit_windows() {
    let mut root = Root::new(Rect::new(0, 0, 80, 20));
    root.push_child(
        EditWindow::new(WidgetId::new(1), "one.txt", Rect::new(1, 1, 24, 8), "alpha").into(),
    );
    root.push_child(
        EditWindow::new(
            WidgetId::new(10),
            "two.txt",
            Rect::new(28, 1, 24, 8),
            "beta",
        )
        .into(),
    );

    let editor_text = |root: &Root, index: usize| match &root.children[index] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window"),
    };

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(root.handle_event(&Event::Command(CM_CUT)), None);
    assert_eq!(editor_text(&root, 0), "pha");
    assert_eq!(root.clipboard, Some("al".to_owned()));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(29, 2),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(29, 2),
    }));

    assert_eq!(root.handle_event(&Event::Command(CM_PASTE)), None);
    assert_eq!(editor_text(&root, 1), "albeta");
}

#[test]
fn status_line_commands_route_to_focused_editor() {
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Cu~t~",
            KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            },
            CM_CUT,
        )],
    )));
    root.push_child(
        EditWindow::new(
            WidgetId::new(1),
            "demo.txt",
            Rect::new(1, 1, 24, 8),
            "alpha",
        )
        .into(),
    );

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window"),
    };

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('x'),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        })),
        None
    );
    assert_eq!(editor_text(&root), "pha");
    assert_eq!(root.clipboard, Some("al".to_owned()));
}

#[test]
fn status_line_command_availability_tracks_editor_state() {
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Cut",
            KeyEvent {
                code: KeyCode::Function(2),
                modifiers: Modifiers::default(),
            },
            CM_CUT,
        )],
    )));
    root.push_child(
        EditWindow::new(
            WidgetId::new(1),
            "demo.txt",
            Rect::new(1, 1, 24, 8),
            "alpha",
        )
        .into(),
    );

    let editor_text = |root: &Root| match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => edit_window.debug_text(),
        _ => panic!("expected edit window"),
    };

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Function(2),
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(editor_text(&root), "alpha");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Function(2),
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(editor_text(&root), "pha");
}

#[test]
fn runtime_disabled_status_line_item_uses_fv_disabled_palette() {
    let mut root = Root::new(Rect::new(0, 0, 40, 10));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "~C~ut",
            KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            },
            CM_CUT,
        )],
    )));
    root.push_child(
        EditWindow::new(
            WidgetId::new(1),
            "demo.txt",
            Rect::new(1, 1, 24, 8),
            "alpha",
        )
        .into(),
    );

    let surface = root.render();
    let hotkey = surface.get(1, 9).unwrap();
    let text = surface.get(2, 9).unwrap();

    assert_eq!(hotkey.symbol, "C");
    assert_eq!(hotkey.style.foreground, test_palette_color(8));
    assert_eq!(hotkey.style.background, test_palette_color(7));
    assert!(!hotkey.style.bold);
    assert!(!hotkey.style.underline);
    assert_eq!(text.symbol, "u");
    assert_eq!(text.style.foreground, test_palette_color(8));
    assert_eq!(text.style.background, test_palette_color(7));
}

#[test]
fn runtime_disabled_popup_item_uses_fv_disabled_palette() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~Edit~",
        200,
        vec![
            MenuItem::new("~O~pen", CommandId::new(1), 210),
            MenuItem::new("Cu~t~", CM_CUT, 220).with_hotkey(
                "Ctrl+X",
                KeyEvent {
                    code: KeyCode::Char('x'),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                },
            ),
        ],
    )]));
    root.push_child(
        EditWindow::new(
            WidgetId::new(1),
            "demo.txt",
            Rect::new(1, 1, 24, 8),
            "alpha",
        )
        .into(),
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let popup = root.menu_popup.as_ref().expect("expected popup");
    let bounds = popup.bounds;
    let surface = root.render();
    let item_row = u16::try_from(bounds.top() + 2).unwrap();
    let hotkey = surface.get((bounds.left() + 5) as u16, item_row).unwrap();
    let text = surface.get((bounds.left() + 3) as u16, item_row).unwrap();
    let shortcut = surface.get((bounds.right() - 4) as u16, item_row).unwrap();

    assert_eq!(text.symbol, "C");
    assert_eq!(text.style.foreground, test_palette_color(8));
    assert_eq!(text.style.background, test_palette_color(7));
    assert_eq!(hotkey.symbol, "t");
    assert_eq!(hotkey.style.foreground, test_palette_color(8));
    assert_eq!(hotkey.style.background, test_palette_color(7));
    assert!(!hotkey.style.bold);
    assert!(!hotkey.style.underline);
    assert_eq!(shortcut.symbol, "X");
    assert_eq!(shortcut.style.foreground, test_palette_color(8));
    assert_eq!(shortcut.style.background, test_palette_color(7));
}

#[test]
fn mouse_growing_window_from_frame_corner_resizes_it() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6))
        .with_child(StaticText::new(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window").into());
    root.push_child(window.into());

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(22, 7),
    }));
    let dragging_surface = root.render();
    assert_eq!(dragging_surface.get(4, 2).unwrap().symbol, "┌");

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(30, 11),
    }));
    assert_eq!(root.children[0].bounds(), Rect::new(4, 2, 28, 10));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(30, 11),
    }));
    let committed_surface = root.render();
    assert_eq!(committed_surface.get(30, 11).unwrap().symbol, "─");
    assert_eq!(committed_surface.get(31, 11).unwrap().symbol, "┘");
}

#[test]
fn ctrl_f5_shift_arrows_resize_window() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6))
        .with_child(StaticText::new(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window").into());
    root.push_child(window.into());

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Down,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(root.children[0].bounds(), Rect::new(4, 2, 21, 7));
}

#[test]
fn f5_zooms_focused_window_without_status_or_menu_hotkey() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).into());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 50, 16));
}

#[test]
fn ctrl_f5_enters_focused_window_keyboard_resize_without_status_or_menu_hotkey() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).into());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(4, 2, 21, 6));
}

#[test]
fn status_line_f5_zooms_focused_window() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Zoom",
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers::default(),
            },
            CM_ZOOM,
        )],
    )));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).into());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 50, 15));
}

#[test]
fn status_line_ctrl_f5_enters_focused_window_keyboard_resize() {
    let mut root = Root::new(Rect::new(0, 0, 50, 16));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![StatusItem::new(
            "Size",
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            },
            CM_RESIZE,
        )],
    )));
    root.push_child(Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).into());

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(5),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(4, 2, 21, 6));
}

#[test]
fn desktop_window_commands_require_applicable_windows() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));

    assert!(!root.is_command_enabled(CM_TILE));
    assert!(!root.is_command_enabled(CM_CASCADE));
    assert!(!root.is_command_enabled(CM_CLOSE_ALL));
    assert!(!root.is_command_enabled(CM_WINDOW_LIST));

    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());

    assert!(root.is_command_enabled(CM_TILE));
    assert!(root.is_command_enabled(CM_CASCADE));
    assert!(root.is_command_enabled(CM_CLOSE_ALL));
    assert!(root.is_command_enabled(CM_WINDOW_LIST));
}

#[test]
fn hidden_windows_count_for_window_list_and_close_all_only() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());

    let _ = root.handle_event(&Event::Command(CM_HIDE));

    assert!(!root.is_command_enabled(CM_TILE));
    assert!(!root.is_command_enabled(CM_CASCADE));
    assert!(!root.is_command_enabled(CM_HIDE));
    assert!(root.is_command_enabled(CM_CLOSE_ALL));
    assert!(root.is_command_enabled(CM_WINDOW_LIST));
}

#[test]
fn focused_dialog_disables_window_specific_commands_but_not_desktop_layout() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 5, 18, 5))
            .with_child(
                Button::new(
                    WidgetId::new(11),
                    Rect::new(2, 2, 6, 1),
                    "OK",
                    CommandId::new(90),
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(11));

    assert!(!root.is_command_enabled(CM_HIDE));
    assert!(!root.is_command_enabled(CM_ZOOM));
    assert!(!root.is_command_enabled(CM_RESIZE));
    assert!(root.is_command_enabled(CM_CLOSE));
    assert!(root.is_command_enabled(CM_TILE));
    assert!(root.is_command_enabled(CM_CASCADE));
    assert!(root.is_command_enabled(CM_WINDOW_LIST));
}

#[test]
fn modal_dialog_disables_desktop_window_commands() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    let dialog = Dialog::new(WidgetId::new(10), "Modal", Rect::new(20, 5, 18, 5)).with_child(
        Button::new(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        )
        .into(),
    );
    assert!(root.begin_modal(dialog.into()));

    for command in [
        CM_TILE,
        CM_CASCADE,
        CM_CLOSE_ALL,
        CM_WINDOW_LIST,
        CM_HIDE,
        CM_CLOSE,
        CM_ZOOM,
        CM_RESIZE,
        CM_NEXT,
        CM_PREV,
    ] {
        assert!(!root.is_command_enabled(command), "{command:?}");
    }
}

#[test]
fn window_menu_draws_desktop_commands_disabled_without_windows() {
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~W~indow",
        240,
        vec![
            MenuItem::new("~T~ile", CM_TILE, 244),
            MenuItem::new("C~a~scade", CM_CASCADE, 245),
            MenuItem::new("Cl~o~se all", CM_CLOSE_ALL, 246),
            MenuItem::new("Window ~L~ist", CM_WINDOW_LIST, 247),
        ],
    )]));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let popup = root.menu_popup.as_ref().expect("expected popup");
    let bounds = popup.bounds;
    let surface = root.render();
    let cascade_hotkey = surface
        .get((bounds.left() + 4) as u16, (bounds.top() + 2) as u16)
        .unwrap();
    let list_hotkey = surface
        .get((bounds.left() + 10) as u16, (bounds.top() + 4) as u16)
        .unwrap();

    assert_eq!(cascade_hotkey.symbol, "a");
    assert_eq!(cascade_hotkey.style.foreground, test_palette_color(8));
    assert_eq!(cascade_hotkey.style.background, test_palette_color(7));
    assert_eq!(list_hotkey.symbol, "L");
    assert_eq!(list_hotkey.style.foreground, test_palette_color(8));
    assert_eq!(list_hotkey.style.background, test_palette_color(7));
}

#[test]
fn window_menu_draws_hide_disabled_but_tile_enabled_for_dialog_focus() {
    let mut root = Root::new(Rect::new(0, 0, 60, 14));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~W~indow",
        240,
        vec![
            MenuItem::new("~T~ile", CM_TILE, 244),
            MenuItem::new("C~a~scade", CM_CASCADE, 245),
            MenuItem::separator(),
            MenuItem::new("~H~ide", CM_HIDE, 248),
        ],
    )]));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 5, 18, 5))
            .with_child(
                Button::new(
                    WidgetId::new(11),
                    Rect::new(2, 2, 6, 1),
                    "OK",
                    CommandId::new(90),
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(11));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let popup = root.menu_popup.as_ref().expect("expected popup");
    let bounds = popup.bounds;
    let surface = root.render();
    let cascade_hotkey = surface
        .get((bounds.left() + 4) as u16, (bounds.top() + 2) as u16)
        .unwrap();
    let hide_hotkey = surface
        .get((bounds.left() + 3) as u16, (bounds.top() + 4) as u16)
        .unwrap();

    assert_eq!(cascade_hotkey.symbol, "a");
    assert_eq!(cascade_hotkey.style.foreground, test_palette_color(1));
    assert_eq!(cascade_hotkey.style.background, test_palette_color(7));
    assert_eq!(hide_hotkey.symbol, "H");
    assert_eq!(hide_hotkey.style.foreground, test_palette_color(8));
    assert_eq!(hide_hotkey.style.background, test_palette_color(7));
}

#[test]
fn status_line_window_commands_use_runtime_enabled_styles() {
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        0,
        u16::MAX,
        vec![
            StatusItem::new(
                "~H~ide",
                KeyEvent {
                    code: KeyCode::Char('h'),
                    modifiers: Modifiers {
                        alt: true,
                        ..Modifiers::default()
                    },
                },
                CM_HIDE,
            ),
            StatusItem::new(
                "~T~ile",
                KeyEvent {
                    code: KeyCode::Char('t'),
                    modifiers: Modifiers {
                        alt: true,
                        ..Modifiers::default()
                    },
                },
                CM_TILE,
            ),
        ],
    )));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 4, 18, 5))
            .with_child(
                Button::new(
                    WidgetId::new(11),
                    Rect::new(2, 2, 6, 1),
                    "OK",
                    CommandId::new(90),
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(11));

    let surface = root.render();
    let hide_hotkey = surface.get(1, 11).unwrap();
    let tile_hotkey = surface.get(7, 11).unwrap();

    assert_eq!(hide_hotkey.symbol, "H");
    assert_eq!(hide_hotkey.style.foreground, test_palette_color(8));
    assert_eq!(hide_hotkey.style.background, test_palette_color(7));
    assert_eq!(tile_hotkey.symbol, "T");
    assert_eq!(tile_hotkey.style.foreground, test_palette_color(1));
    assert_eq!(tile_hotkey.style.background, test_palette_color(7));
}

#[test]
fn tile_command_tiles_top_level_windows_only() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.push_child(Dialog::new(WidgetId::new(3), "Dialog", Rect::new(5, 5, 18, 5)).into());

    let command = root.handle_event(&Event::Command(CM_TILE));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 30, 20));
    assert_eq!(root.children[1].bounds(), Rect::new(30, 0, 30, 20));
    assert_eq!(root.children[2].bounds(), Rect::new(5, 5, 18, 5));
}

#[test]
fn cascade_command_cascades_top_level_windows_only() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.push_child(Dialog::new(WidgetId::new(3), "Dialog", Rect::new(5, 5, 18, 5)).into());

    let command = root.handle_event(&Event::Command(CM_CASCADE));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 60, 20));
    assert_eq!(root.children[1].bounds(), Rect::new(1, 1, 59, 19));
    assert_eq!(root.children[2].bounds(), Rect::new(5, 5, 18, 5));
}

#[test]
fn tile_command_resizes_edit_window_body() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    let edit_window = EditWindow::new(
        WidgetId::new(1),
        "Edit",
        Rect::new(1, 1, 20, 8),
        "alpha\nbeta",
    );
    root.push_child(edit_window.into());

    let command = root.handle_event(&Event::Command(CM_TILE));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 60, 20));
    match &root.children[0] {
        WidgetNode::EditWindow(edit_window) => {
            assert_eq!(edit_window.body.bounds(), Rect::new(0, 0, 57, 17));
        }
        other => panic!("expected edit window, got {other:?}"),
    }
}

#[test]
fn close_all_command_closes_top_level_windows_only() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(
        EditWindow::new(WidgetId::new(2), "Edit", Rect::new(20, 2, 18, 8), "alpha").into(),
    );
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(5, 5, 18, 5))
            .with_child(
                Button::new(
                    WidgetId::new(11),
                    Rect::new(2, 2, 6, 1),
                    "OK",
                    CommandId::new(90),
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));

    let command = root.handle_event(&Event::Command(CM_CLOSE_ALL));

    assert_eq!(command, None);
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.children[0].id(), WidgetId::new(10));
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
}

#[test]
fn close_all_command_is_modal_noop() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    let dialog = Dialog::new(WidgetId::new(10), "Dialog", Rect::new(5, 5, 18, 5)).with_child(
        Button::new(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        )
        .into(),
    );
    assert!(root.begin_modal(dialog.into()));

    let command = root.handle_event(&Event::Command(CM_CLOSE_ALL));

    assert_eq!(command, None);
    assert_eq!(root.children.len(), 2);
    assert_eq!(root.children[0].id(), WidgetId::new(1));
    assert_eq!(root.children[1].id(), WidgetId::new(10));
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
}

#[test]
fn modal_child_does_not_hide_background_windows_when_rendering() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    let dialog = Dialog::new(WidgetId::new(10), "Dialog", Rect::new(25, 5, 18, 5)).with_child(
        Button::new(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        )
        .into(),
    );
    assert!(root.begin_modal(dialog.into()));

    let surface = root.render();

    assert_eq!(surface.get(1, 1).unwrap().symbol, "┌");
}

#[test]
fn hide_command_hides_active_window_and_moves_focus() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.set_focus(WidgetId::new(1));

    let command = root.handle_event(&Event::Command(CM_HIDE));

    assert_eq!(command, None);
    assert!(
        root.children
            .iter()
            .find(|child| child.id() == WidgetId::new(1))
            .is_some_and(WidgetNode::is_hidden_window_shell)
    );
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn tile_command_skips_hidden_windows() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.set_focus(WidgetId::new(1));
    let _ = root.handle_event(&Event::Command(CM_HIDE));

    let command = root.handle_event(&Event::Command(CM_TILE));

    assert_eq!(command, None);
    assert_eq!(
        root.children
            .iter()
            .find(|child| child.id() == WidgetId::new(1))
            .map(WidgetNode::bounds),
        Some(Rect::new(1, 1, 16, 6))
    );
    assert_eq!(
        root.children
            .iter()
            .find(|child| child.id() == WidgetId::new(2))
            .map(WidgetNode::bounds),
        Some(Rect::new(0, 0, 60, 20))
    );
}

#[test]
fn top_level_focus_skips_hidden_windows() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(3), "Three", Rect::new(30, 3, 16, 6)).into());
    root.set_focus(WidgetId::new(2));
    let _ = root.handle_event(&Event::Command(CM_HIDE));
    assert_eq!(root.focused(), Some(WidgetId::new(3)));

    let _ = root.handle_event(&Event::Command(CM_PREV));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn window_list_entries_include_only_top_level_windows_in_stable_order() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.push_child(Dialog::new(WidgetId::new(3), "Dialog", Rect::new(5, 5, 18, 5)).into());
    root.set_focus(WidgetId::new(2));
    root.set_focus(WidgetId::new(1));

    let entries = root.top_level_window_entries();

    assert_eq!(
        entries,
        vec![
            WindowListEntry {
                id: WidgetId::new(1),
                title: "One".to_string(),
                hidden: false,
            },
            WindowListEntry {
                id: WidgetId::new(2),
                title: "Two".to_string(),
                hidden: false,
            },
        ]
    );
}

#[test]
fn window_list_activation_restores_hidden_window() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.set_focus(WidgetId::new(1));
    let _ = root.handle_event(&Event::Command(CM_HIDE));

    let entries = root.top_level_window_entries();
    assert_eq!(entries[0].id, WidgetId::new(1));
    assert!(entries[0].hidden);
    assert!(root.activate_top_level_window(WidgetId::new(1)));

    assert!(!root.children[1].is_hidden_window_shell());
    assert_eq!(root.children[1].id(), WidgetId::new(1));
    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn activate_top_level_window_number_focuses_and_raises_visible_window() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(
        Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6))
            .with_number(1)
            .into(),
    );
    root.push_child(
        Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6))
            .with_number(2)
            .into(),
    );

    assert!(root.activate_top_level_window_number(2));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert_eq!(
        root.children.last().map(WidgetNode::id),
        Some(WidgetId::new(2))
    );
}

#[test]
fn alt_digit_activates_numbered_top_level_window() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(
        Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6))
            .with_number(1)
            .into(),
    );
    root.push_child(
        Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6))
            .with_number(2)
            .into(),
    );
    root.set_focus(WidgetId::new(1));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('2'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert_eq!(
        root.children.last().map(WidgetNode::id),
        Some(WidgetId::new(2))
    );
}

#[test]
fn alt_digit_does_not_restore_hidden_numbered_window() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(
        Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6))
            .with_number(1)
            .into(),
    );
    root.push_child(
        Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6))
            .with_number(2)
            .into(),
    );
    root.set_focus(WidgetId::new(1));
    let _ = root.handle_event(&Event::Command(CM_HIDE));
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('1'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert!(
        root.children
            .iter()
            .find(|child| child.id() == WidgetId::new(1))
            .is_some_and(WidgetNode::is_hidden_window_shell)
    );
}

#[test]
fn alt_digit_is_ignored_while_modal_dialog_is_active() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(
        Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6))
            .with_number(1)
            .into(),
    );
    root.push_child(
        Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6))
            .with_number(2)
            .into(),
    );
    let dialog = Dialog::new(WidgetId::new(10), "Dialog", Rect::new(5, 5, 18, 5)).with_child(
        Button::new(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        )
        .into(),
    );
    assert!(root.begin_modal(dialog.into()));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('2'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
    assert_eq!(
        root.children.last().map(WidgetNode::id),
        Some(WidgetId::new(10))
    );
}

#[test]
fn activate_top_level_window_focuses_and_raises_it() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).into());
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).into());
    root.set_focus(WidgetId::new(1));

    assert!(root.activate_top_level_window(WidgetId::new(2)));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert_eq!(root.children[1].id(), WidgetId::new(2));
}

#[test]
fn inactive_window_hides_close_zoom_and_grow_controls() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let first = Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6));
    let second = Window::new(WidgetId::new(2), "Two", Rect::new(20, 1, 16, 6));

    root.push_child(first.into());
    root.push_child(second.into());
    let surface = root.render();

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert_eq!(surface.get(22, 1).unwrap().symbol, "─");
    assert_eq!(surface.get(31, 1).unwrap().symbol, "─");
    assert_eq!(surface.get(34, 6).unwrap().symbol, "─");
}

#[test]
fn dialog_uses_dialog_style_for_client_area() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5));

    root.push_child(dialog.into());
    let surface = root.render();

    assert_eq!(surface.get(2, 2).unwrap().symbol, " ");
    assert_eq!(
        surface.get(2, 2).unwrap().style.background,
        test_palette_color(7)
    );
}

#[test]
fn monochrome_theme_changes_default_button_chrome_and_disables_shadows() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 5)).with_child(
        Button::new(
            WidgetId::new(2),
            Rect::new(2, 2, 4, 1),
            "OK",
            CommandId::new(1),
        )
        .default()
        .into(),
    );
    root.push_child(dialog.into());

    root.set_theme(Theme::monochrome());
    let surface = root.render();

    assert_eq!(root.theme().mode, ThemeMode::Monochrome);
    assert_eq!(surface.get(7, 5).unwrap().symbol, "<");
    assert_eq!(surface.get(10, 5).unwrap().symbol, ">");
    assert_eq!(surface.get(22, 3).unwrap().symbol, "░");
    assert_eq!(
        surface.get(22, 3).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(surface.get(4, 2).unwrap().symbol, "╔");
    assert_eq!(surface.get(21, 2).unwrap().symbol, "╗");
}

#[test]
fn monochrome_theme_keeps_popup_box_glyphs() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~File~",
        200,
        vec![MenuItem::new("About", CommandId::new(1), 210)],
    )]));

    root.set_theme(Theme::monochrome());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 0),
    }));

    let popup = root.menu_popup.as_ref().expect("expected popup");
    let bounds = popup.bounds;
    let surface = root.render();

    assert_eq!(
        surface
            .get((bounds.left() + 1) as u16, bounds.top() as u16)
            .unwrap()
            .symbol,
        "┌"
    );
    assert_eq!(
        surface
            .get((bounds.right() - 2) as u16, (bounds.bottom() - 1) as u16)
            .unwrap()
            .symbol,
        "┘"
    );
}

#[test]
fn desktop_background_uses_fv_pattern_and_theme_style() {
    let root = Root::new(Rect::new(0, 0, 8, 4));

    let surface = root.render();

    assert_eq!(surface.get(0, 0).unwrap().symbol, "░");
    assert_eq!(
        surface.get(0, 0).unwrap().style.foreground,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(0, 0).unwrap().style.background,
        test_palette_color(7)
    );
}

#[test]
fn dark_theme_updates_existing_status_line_and_menu_bar_styles() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::new(
        "~File",
        CommandId::new(1),
        100,
    )]));
    root.set_status_line(StatusLine::new().with_def(StatusDef::new(
        HC_NO_CONTEXT,
        HC_NO_CONTEXT,
        vec![StatusItem::new(
            "F3 Quit",
            KeyEvent {
                code: KeyCode::Function(3),
                modifiers: Modifiers::default(),
            },
            CommandId::new(3),
        )],
    )));

    root.set_theme(Theme::dark());
    let surface = root.render();

    assert_eq!(root.theme().mode, ThemeMode::Dark);
    assert_eq!(
        surface.get(0, 0).unwrap().style.background,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(0, 7).unwrap().style.foreground,
        test_palette_color(15)
    );
}

#[test]
fn dialog_children_use_dialog_control_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Palette", Rect::new(1, 1, 20, 6))
        .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), "Label").into())
        .with_child(
            InputLine::new(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8)
                .with_text("text")
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .default()
            .into(),
        );

    root.push_child(dialog.into());
    let surface = root.render();

    assert_eq!(
        surface.get(3, 3).unwrap().style.foreground,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(3, 4).unwrap().style.background,
        test_palette_color(4)
    );
    assert_eq!(
        surface.get(3, 5).unwrap().style.background,
        test_palette_color(2)
    );
}

#[test]
fn dialog_children_use_selected_dialog_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let theme = Theme::default();
    let dialog = Dialog::new(WidgetId::new(1), "Palette", Rect::new(1, 1, 20, 6))
        .with_palette_family(PaletteFamily::Secondary)
        .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), "Label").into())
        .with_child(
            InputLine::new(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8)
                .with_text("text")
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .default()
            .into(),
        );

    root.push_child(dialog.into());
    let surface = root.render();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    assert_eq!(
        surface.get(3, 3).unwrap().style,
        controls.label.normal_style
    );
    assert_eq!(
        surface.get(3, 4).unwrap().style,
        controls.input_line.normal_style
    );
    assert_eq!(
        surface.get(3, 5).unwrap().style,
        Style {
            foreground: controls.button.default_style.foreground,
            background: controls.button.default_style.background,
            ..surface.get(3, 5).unwrap().style
        }
    );
}

#[test]
fn message_box_uses_selected_dialog_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let theme = Theme::default();
    let message_box = MessageBox::with_widget_ids(
        WidgetId::new(1),
        Rect::new(0, 0, 20, 7),
        WidgetId::new(2),
        WidgetId::new(10),
        "Alert",
        MF_OK_BUTTON,
    )
    .with_palette_family(PaletteFamily::Secondary);

    root.push_child(message_box.into());
    let surface = root.render();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    assert_eq!(
        surface.get(14, 5).unwrap().style,
        controls.static_text_style
    );
}

#[test]
fn timed_message_box_uses_selected_dialog_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let theme = Theme::default();
    let message_box = TimedMessageBox::with_widget_ids(
        WidgetId::new(1),
        Rect::new(0, 0, 20, 7),
        WidgetId::new(2),
        WidgetId::new(3),
        WidgetId::new(10),
        "Alert",
        MF_OK_BUTTON,
        15,
    )
    .with_palette_family(PaletteFamily::Secondary);

    root.push_child(message_box.into());
    let surface = root.render();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    assert_eq!(
        surface.get(14, 5).unwrap().style,
        controls.static_text_style
    );
}

#[test]
fn hard_coded_standard_dialogs_allow_title_override() {
    let message_box =
        MessageBox::new(WidgetId::new(1), "Alert", MF_OK_BUTTON).with_title("Translated Alert");
    assert_eq!(message_box.title(), "Translated Alert");

    let timed_message_box = TimedMessageBox::new(WidgetId::new(20), "Alert", MF_OK_BUTTON, 15)
        .with_title("Translated Timed Alert");
    assert_eq!(timed_message_box.title(), "Translated Timed Alert");

    let color_dialog =
        ColorDialog::new(WidgetId::new(40), Theme::default()).with_title("Palette Editor");
    assert_eq!(color_dialog.title(), "Palette Editor");

    let special_char_dialog = SpecialCharDialog::new(WidgetId::new(50)).with_title("Characters");
    assert_eq!(special_char_dialog.title(), "Characters");

    let chdir_dialog = ChDirDialog::new(WidgetId::new(60), 1).with_title("Select Directory");
    assert_eq!(chdir_dialog.title(), "Select Directory");
}

#[test]
fn existing_title_dialogs_allow_title_override_with_same_builder() {
    let input_box = InputBox::new(WidgetId::new(1), "Original", "Name", 20).with_title("Renamed");
    assert_eq!(input_box.title(), "Renamed");

    let file_dialog = FileDialog::new(
        WidgetId::new(20),
        "*.*",
        "Open",
        "File name",
        FD_OPEN_BUTTON,
        1,
    )
    .with_title("Translated Open");
    assert_eq!(file_dialog.title(), "Translated Open");
}

#[test]
fn standard_dialog_captions_translate_built_in_text() {
    fn button_label(children: &[WidgetNode], command: CommandId) -> &str {
        children
            .iter()
            .find_map(|child| match child {
                WidgetNode::Button(button) if button.command() == command => Some(button.label()),
                _ => None,
            })
            .expect("button")
    }

    let message_captions = MessageBoxCaptions {
        information_title: "Hinweis".into(),
        ok: "~J~a".into(),
        cancel: "~A~bbruch".into(),
        ..MessageBoxCaptions::default()
    };
    let WidgetNode::Dialog(message_box) = WidgetNode::from(
        MessageBox::new(WidgetId::new(1), "Info", MF_INFORMATION | MF_OK_CANCEL)
            .with_captions(message_captions),
    ) else {
        panic!("expected message box dialog");
    };
    assert_eq!(message_box.title(), "Hinweis");
    assert_eq!(button_label(&message_box.window.children, CM_OK), "~J~a");
    assert_eq!(
        button_label(&message_box.window.children, CM_CANCEL),
        "~A~bbruch"
    );

    let WidgetNode::TimedDialog(timed_message_box) = WidgetNode::from(
        TimedMessageBox::new(WidgetId::new(20), "Info", MF_INFORMATION | MF_OK_CANCEL, 15)
            .with_captions(MessageBoxCaptions {
                information_title: "Zeitmeldung".into(),
                ok: "~W~eiter".into(),
                cancel: "~S~topp".into(),
                ..MessageBoxCaptions::default()
            }),
    ) else {
        panic!("expected timed message box dialog");
    };
    assert_eq!(timed_message_box.title(), "Zeitmeldung");
    assert_eq!(
        button_label(&timed_message_box.dialog.window.children, CM_OK),
        "~W~eiter"
    );
    assert_eq!(
        button_label(&timed_message_box.dialog.window.children, CM_CANCEL),
        "~S~topp"
    );

    let WidgetNode::Dialog(input_box) = WidgetNode::from(
        InputBox::new(WidgetId::new(40), "Prompt", "~N~ame", 16).with_captions(InputBoxCaptions {
            ok: "~O~KAY".into(),
            cancel: "~Z~urueck".into(),
        }),
    ) else {
        panic!("expected input box dialog");
    };
    assert_eq!(button_label(&input_box.window.children, CM_OK), "~O~KAY");
    assert_eq!(
        button_label(&input_box.window.children, CM_CANCEL),
        "~Z~urueck"
    );

    let list_dialog = ListDlg::new(
        WidgetId::new(55),
        "Items",
        "Eintraege",
        ["A", "B"],
        LD_ALL_BUTTONS,
    )
    .with_captions(ListDialogCaptions {
        new: "~N~eu".into(),
        edit: "~B~earbeiten".into(),
        delete: "~L~oeschen".into(),
        ok: "~J~a".into(),
        cancel: "~A~bbruch".into(),
        help: "~H~ilfe".into(),
    });
    assert_eq!(
        list_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CM_DELETE)
            .map(Button::label),
        Some("~L~oeschen")
    );

    let file_dialog = FileDialog::new(
        WidgetId::new(60),
        "*",
        "Open",
        "~N~ame",
        FD_OPEN_BUTTON | FD_HELP_BUTTON,
        1,
    )
    .with_captions(FileDialogCaptions {
        files: "~D~ateien".into(),
        open: "~O~effnen".into(),
        cancel: "~A~bbruch".into(),
        help: "~H~ilfe".into(),
        ..FileDialogCaptions::default()
    });
    assert_eq!(file_dialog.files_label.text(), "~D~ateien");
    assert_eq!(
        file_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CM_FILE_OPEN)
            .map(Button::label),
        Some("~O~effnen")
    );
    assert_eq!(
        file_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CM_HELP)
            .map(Button::label),
        Some("~H~ilfe")
    );

    let chdir_dialog = ChDirDialog::new(WidgetId::new(80), 1).with_captions(ChDirDialogCaptions {
        title: "Ordner wechseln".into(),
        directory_name: "Ordner~n~ame".into(),
        directory_tree: "Ordner~b~aum".into(),
        ok: "~J~a".into(),
        chdir: "~W~echseln".into(),
        revert: "~R~uecksetzen".into(),
    });
    assert_eq!(chdir_dialog.title(), "Ordner wechseln");
    assert_eq!(chdir_dialog.input_label.text(), "Ordner~n~ame");
    assert_eq!(chdir_dialog.dir_list_label.text(), "Ordner~b~aum");
    assert_eq!(
        chdir_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CM_CHANGE_DIR)
            .map(Button::label),
        Some("~W~echseln")
    );

    let color_dialog =
        ColorDialog::new(WidgetId::new(90), Theme::default()).with_captions(ColorDialogCaptions {
            title: "Farben".into(),
            groups: "Gruppen".into(),
            items: "Elemente".into(),
            preview: "Vorschau".into(),
            foreground: "VG".into(),
            background: "HG".into(),
            red: "Rot:".into(),
            green: "Gruen:".into(),
            blue: "Blau:".into(),
            apply: "~A~nwenden".into(),
            ok: "~J~a".into(),
            cancel: "~A~bbruch".into(),
        });
    assert_eq!(color_dialog.title(), "Farben");
    assert_eq!(color_dialog.captions.preview, "Vorschau");
    assert_eq!(
        color_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CM_COLOR_APPLY)
            .map(Button::label),
        Some("~A~nwenden")
    );

    let special_char_dialog =
        SpecialCharDialog::new(WidgetId::new(95)).with_captions(SpecialCharDialogCaptions {
            title: "Zeichen".into(),
            special_tab: " Sonderzeichen ".into(),
            emoji_tab: " Emoji ".into(),
            preview: "Vorschau".into(),
            groups: "Gruppen".into(),
            characters: "Zeichen".into(),
            topics: "Themen".into(),
            emoji: "Emoji".into(),
            insert: "~E~infuegen".into(),
            cancel: "~A~bbruch".into(),
        });
    assert_eq!(special_char_dialog.title(), "Zeichen");
    assert_eq!(special_char_dialog.tab.pages[0].title, " Sonderzeichen ");
    assert_eq!(
        special_char_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CM_OK)
            .map(Button::label),
        Some("~E~infuegen")
    );

    let command_palette = CommandPalette::new(
        WidgetId::new(100),
        "Commands",
        [CommandPaletteEntry::new("Open", CommandId::new(901))],
    )
    .with_captions(CommandPaletteCaptions {
        filter: "Suche".into(),
        commands: "Befehle".into(),
        display_options: "Anzeigeoptionen".into(),
        full_command_path: "Voller Befehlspfad".into(),
        show_hotkeys: "Tastenkuerzel anzeigen".into(),
        open: "~O~effnen".into(),
        cancel: "~A~bbruch".into(),
    });
    assert_eq!(command_palette.captions.filter, "Suche");
    assert_eq!(command_palette.captions.commands, "Befehle");
    assert_eq!(command_palette.captions.display_options, "Anzeigeoptionen");
    assert_eq!(
        command_palette.display_options.item_text(0),
        Some("Voller Befehlspfad")
    );
    assert_eq!(
        command_palette.display_options.item_text(1),
        Some("Tastenkuerzel anzeigen")
    );
    assert_eq!(
        command_palette
            .buttons
            .iter()
            .find(|button| button.command() == CM_OK)
            .map(Button::label),
        Some("~O~effnen")
    );

    let status_dialog = StatusDialog::new(
        WidgetId::new(120),
        "Status",
        Rect::new(0, 0, 36, 8),
        SD_ALL_BUTTONS,
    )
    .with_captions(StatusDialogCaptions {
        cancel: "~A~bbruch".into(),
        pause: "~P~ause".into(),
        resume: "~F~ortsetzen".into(),
    });
    assert_eq!(
        button_label(&status_dialog.dialog.window.children, CM_STATUS_RESUME),
        "~F~ortsetzen"
    );
}

#[test]
fn custom_standard_dialogs_use_selected_dialog_palette_family() {
    let theme = Theme::default();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    let mut list_dlg = ListDlg::new(
        WidgetId::new(1),
        "List",
        "Items",
        ["One", "Two"],
        LD_NEW_EDIT_DELETE,
    )
    .with_palette_family(PaletteFamily::Secondary);
    list_dlg.apply_theme(&theme);
    assert_eq!(
        list_dlg.list_box.list_box.normal_style.resolve(),
        controls.list_viewer.normal_style
    );

    let mut color_dialog = ColorDialog::new(WidgetId::new(10), Theme::default())
        .with_palette_family(PaletteFamily::Secondary);
    color_dialog.apply_theme(&theme);
    assert_eq!(
        color_dialog.label_style.resolve(),
        controls.label.normal_style
    );
    assert_eq!(
        color_dialog.fg_r.input_line.style.resolve(),
        controls.input_line.normal_style
    );

    let mut file_dialog = FileDialog::new(
        WidgetId::new(20),
        "*.*",
        "Open",
        "File name",
        FD_OPEN_BUTTON,
        1,
    )
    .with_palette_family(PaletteFamily::Secondary);
    file_dialog.apply_theme(&theme);
    assert_eq!(
        file_dialog.file_name.style.resolve(),
        controls.input_line.normal_style
    );

    let mut chdir_dialog =
        ChDirDialog::new(WidgetId::new(30), 1).with_palette_family(PaletteFamily::Secondary);
    chdir_dialog.apply_theme(&theme);
    assert_eq!(
        chdir_dialog.dir_input.style.resolve(),
        controls.input_line.normal_style
    );

    let mut command_palette = CommandPalette::new(
        WidgetId::new(40),
        "Commands",
        [CommandPaletteEntry::new("Open", CommandId::new(901))],
    )
    .with_palette_family(PaletteFamily::Secondary);
    command_palette.apply_theme(&theme);
    assert_eq!(
        command_palette.filter.input_line.style.resolve(),
        controls.input_line.normal_style
    );

    let mut special_char_dialog =
        SpecialCharDialog::new(WidgetId::new(50)).with_palette_family(PaletteFamily::Secondary);
    special_char_dialog.apply_theme(&theme);
    assert_eq!(
        special_char_dialog.groups.normal_style.resolve(),
        controls.list_viewer.normal_style
    );
    assert_eq!(
        special_char_dialog.emoji_grid.scrollbar.context,
        ControlThemeContext::Dialog(PaletteFamily::Secondary)
    );

    let status_message = StatusMessageDialog::new(
        WidgetId::new(60),
        "Status",
        Rect::new(0, 0, 30, 8),
        SD_CANCEL_BUTTON,
        "Working",
    )
    .with_help_ctx(1234)
    .with_palette_family(PaletteFamily::Secondary);
    assert_eq!(status_message.dialog.dialog.help_ctx(), 1234);
}

#[test]
fn standard_dialog_preload_builders_set_initial_state() {
    let file_dialog = FileDialog::new(
        WidgetId::new(1),
        "*.*",
        "Open",
        "File name",
        FD_OPEN_BUTTON,
        1,
    )
    .with_text("notes.txt");
    assert_eq!(file_dialog.file_name.text(), "notes.txt");

    let command_palette = CommandPalette::new(
        WidgetId::new(20),
        "Commands",
        [
            CommandPaletteEntry::new("Open File", CommandId::new(901)),
            CommandPaletteEntry::new("Message Box", CommandId::new(900)),
        ],
    )
    .with_filter_text("box");
    assert_eq!(command_palette.filter.text(), "box");
    assert_eq!(command_palette.visible_entries.len(), 1);
    assert_eq!(command_palette.list.items, vec!["Message Box".to_string()]);
}

#[test]
fn window_children_use_selected_window_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let theme = Theme::default();
    let window = Window::new(WidgetId::new(1), "Palette", Rect::new(1, 1, 20, 6))
        .with_palette_family(PaletteFamily::Secondary)
        .with_child(Label::new(WidgetId::new(2), Rect::new(1, 1, 8, 1), "Label").into())
        .with_child(
            InputLine::new(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8)
                .with_text("text")
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .default()
            .into(),
        );

    root.push_child(window.into());
    let surface = root.render();
    let controls = theme.window_control_themes(PaletteFamily::Secondary);

    assert_eq!(
        surface.get(3, 3).unwrap().style,
        controls.label.normal_style
    );
    assert_eq!(
        surface.get(3, 4).unwrap().style,
        controls.input_line.normal_style
    );
    assert_eq!(
        surface.get(3, 5).unwrap().style,
        Style {
            foreground: controls.button.default_style.foreground,
            background: controls.button.default_style.background,
            ..surface.get(3, 5).unwrap().style
        }
    );
}

#[test]
fn root_set_focus_can_target_dialog_input_line() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    root.push_child(Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 10, 4)).into());
    root.push_child(
        Dialog::new(WidgetId::new(2), "Dialog", Rect::new(12, 1, 16, 6))
            .with_child(
                InputLine::new(WidgetId::new(3), Rect::new(1, 1, 8, 1), 8)
                    .with_text("abc")
                    .into(),
            )
            .into(),
    );

    root.set_focus(WidgetId::new(3));

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(root.text_cursor_position(), Some(Point::new(15, 3)));
}

#[test]
fn radio_buttons_arrow_navigation_skips_disabled_items() {
    let mut radio = RadioButtons::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 4),
        ["~O~ne", "~T~wo", "T~h~ree", "~F~our"],
    )
    .with_disabled_item(1)
    .with_selected(0);

    let result = radio.route_event_to(
        radio.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(radio.selected(), Some(2));
}

#[test]
fn radio_buttons_hotkey_selects_matching_item() {
    let mut radio = RadioButtons::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        ["~C~olor", "~M~onochrome", "~D~ark"],
    );

    let result = radio.route_event_to(
        radio.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('d'),
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(radio.selected(), Some(2));
}

#[test]
fn check_boxes_space_toggles_selected_item() {
    let mut checks = CheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        ["~S~hadow", "~C~olor", "~M~ouse"],
    )
    .with_selected(1)
    .with_checked_item(0);

    let result = checks.route_event_to(
        checks.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(checks.checked_mask(), 0b011);
    assert!(checks.is_checked(0));
    assert!(checks.is_checked(1));
    assert!(!checks.is_checked(2));
}

#[test]
fn check_boxes_hotkey_toggles_matching_item() {
    let mut checks = CheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        ["~S~hadow", "~C~olor", "~M~ouse"],
    )
    .with_checked_item(0);

    let result = checks.route_event_to(
        checks.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('m'),
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(checks.selected(), Some(2));
    assert_eq!(checks.checked_mask(), 0b101);
}

#[test]
fn check_boxes_arrow_navigation_skips_disabled_items() {
    let mut checks = CheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 4),
        ["~O~ne", "~T~wo", "T~h~ree", "~F~our"],
    )
    .with_disabled_item(1)
    .with_selected(0);

    let result = checks.route_event_to(
        checks.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(checks.selected(), Some(2));
    assert_eq!(checks.checked_mask(), 0);
}

#[test]
fn check_boxes_mouse_click_toggles_pressed_item() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Checks", Rect::new(1, 1, 22, 8)).with_child(
        CheckBoxes::new(
            WidgetId::new(2),
            Rect::new(2, 2, 14, 2),
            ["~S~hadow", "~C~olor"],
        )
        .into(),
    );
    root.push_child(dialog.into());

    let press = Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(5, 4),
    });
    assert_eq!(root.handle_event(&press), None);

    let release = Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(5, 4),
    });
    assert_eq!(root.handle_event(&release), None);

    let WidgetNode::Dialog(dialog) = &root.children[0] else {
        panic!("expected dialog child");
    };
    let WidgetNode::CheckBoxes(checks) = &dialog.window.children[0] else {
        panic!("expected checkbox child");
    };
    assert_eq!(checks.checked_mask(), 0b001);
}

#[test]
fn command_radio_buttons_emit_selected_item_command_when_selection_changes() {
    let mut radio = CommandRadioButtons::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        [
            ("~A~NSI", CommandId::new(10)),
            ("~V~GA", CommandId::new(11)),
            ("~D~ark", CommandId::new(12)),
        ],
    )
    .with_selected(0);

    let result = radio.route_event_to(
        radio.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(radio.selected(), Some(1));
    assert_eq!(result.command_id(), Some(CommandId::new(11)));
}

#[test]
fn command_check_boxes_emit_toggled_item_command_when_mask_changes() {
    let mut checks = CommandCheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        [
            ("~L~og", CommandId::new(20)),
            ("~S~ync", CommandId::new(21)),
            ("~T~race", CommandId::new(22)),
        ],
    )
    .with_selected(1);

    let result = checks.route_event_to(
        checks.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(checks.checked_mask(), 0b010);
    assert_eq!(result.command_id(), Some(CommandId::new(21)));
}

#[test]
fn command_icon_mouse_down_emits_command() {
    let mut icon = CommandIcon::new(
        WidgetId::new(1),
        Rect::new(2, 1, 12, 1),
        "[ click ]",
        CommandId::new(30),
    );

    let result = icon.route_mouse_event_to(
        icon.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(4, 1),
        },
        Point::new(0, 0),
        Rect::new(0, 0, 20, 5),
    );

    assert_eq!(result.command_id(), Some(CommandId::new(30)));
}

#[test]
fn command_radio_buttons_mouse_release_emits_changed_item_command() {
    let mut radio = CommandRadioButtons::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        [
            ("~A~NSI", CommandId::new(10)),
            ("~V~GA", CommandId::new(11)),
            ("~D~ark", CommandId::new(12)),
        ],
    )
    .with_help_ctx(44)
    .with_selected(0);
    let clip = Rect::new(0, 0, 20, 5);

    assert_eq!(radio.id(), WidgetId::new(1));
    assert_eq!(radio.bounds(), Rect::new(0, 0, 18, 3));
    assert_eq!(radio.help_ctx(), 44);
    assert!(radio.is_focusable());
    assert_eq!(
        radio.hit_test(Point::new(1, 1), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        radio.focus_target_at(Point::new(1, 1), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );

    let down = radio.route_mouse_event_to(
        radio.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(down.is_handled());
    assert_eq!(down.command_id(), None);
    assert_eq!(radio.selected(), Some(1));

    let up = radio.route_mouse_event_to(
        radio.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(up.command_id(), Some(CommandId::new(11)));
    assert_eq!(up.focus(), Some(WidgetId::new(1)));
}

#[test]
fn command_radio_buttons_ignore_disabled_wrong_target_and_cancelled_mouse_paths() {
    let mut radio = CommandRadioButtons::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        [
            ("~A~NSI", CommandId::new(10)),
            ("~V~GA", CommandId::new(11)),
            ("~D~ark", CommandId::new(12)),
        ],
    )
    .with_selected(0)
    .with_disabled_item(1);
    let clip = Rect::new(0, 0, 20, 5);

    let wrong_target = radio.route_mouse_event_to(
        WidgetId::new(99),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!wrong_target.is_handled());
    assert_eq!(radio.selected(), Some(0));

    let disabled = radio.route_mouse_event_to(
        radio.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!disabled.is_handled());
    assert_eq!(radio.selected(), Some(0));

    let down = radio.route_mouse_event_to(
        radio.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(down.is_handled());
    assert!(radio.cancel_pointer_interaction(radio.id()));
    assert!(!radio.cancel_pointer_interaction(WidgetId::new(99)));
    let up = radio.route_mouse_event_to(
        radio.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(up.command_id(), None);
}

#[test]
fn command_check_boxes_mouse_release_emits_toggled_item_command() {
    let mut checks = CommandCheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        [
            ("~L~og", CommandId::new(20)),
            ("~S~ync", CommandId::new(21)),
            ("~T~race", CommandId::new(22)),
        ],
    )
    .with_help_ctx(45)
    .with_selected(0)
    .with_checked_item(0);
    let clip = Rect::new(0, 0, 20, 5);

    assert_eq!(checks.id(), WidgetId::new(1));
    assert_eq!(checks.bounds(), Rect::new(0, 0, 18, 3));
    assert_eq!(checks.help_ctx(), 45);
    assert!(checks.is_focusable());
    assert_eq!(checks.checked_mask(), 0b001);
    assert_eq!(
        checks.hit_test(Point::new(1, 2), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        checks.focus_target_at(Point::new(1, 2), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );

    let down = checks.route_mouse_event_to(
        checks.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(down.is_handled());
    assert_eq!(down.command_id(), None);
    assert_eq!(checks.selected(), Some(2));

    let up = checks.route_mouse_event_to(
        checks.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(checks.checked_mask(), 0b101);
    assert_eq!(up.command_id(), Some(CommandId::new(22)));
    assert_eq!(up.focus(), Some(WidgetId::new(1)));
}

#[test]
fn command_check_boxes_ignore_disabled_wrong_target_and_cancelled_mouse_paths() {
    let mut checks = CommandCheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 3),
        [
            ("~L~og", CommandId::new(20)),
            ("~S~ync", CommandId::new(21)),
            ("~T~race", CommandId::new(22)),
        ],
    )
    .with_selected(0)
    .with_checked_mask(0b001)
    .with_disabled_item(1);
    let clip = Rect::new(0, 0, 20, 5);

    let wrong_target = checks.route_mouse_event_to(
        WidgetId::new(99),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!wrong_target.is_handled());
    assert_eq!(checks.checked_mask(), 0b001);

    let disabled = checks.route_mouse_event_to(
        checks.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!disabled.is_handled());
    assert_eq!(checks.checked_mask(), 0b001);

    let down = checks.route_mouse_event_to(
        checks.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(down.is_handled());
    assert!(checks.cancel_pointer_interaction(checks.id()));
    assert!(!checks.cancel_pointer_interaction(WidgetId::new(99)));
    let up = checks.route_mouse_event_to(
        checks.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(1, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(checks.checked_mask(), 0b001);
    assert_eq!(up.command_id(), None);
}

#[test]
fn command_icon_ignores_non_hit_paths_and_reports_command_metadata() {
    let mut icon = CommandIcon::new(
        WidgetId::new(1),
        Rect::new(2, 1, 12, 1),
        "[ click ]",
        CommandId::new(30),
    )
    .with_help_ctx(46);
    let clip = Rect::new(0, 0, 20, 5);

    assert_eq!(icon.id(), WidgetId::new(1));
    assert_eq!(icon.bounds(), Rect::new(2, 1, 12, 1));
    assert_eq!(icon.help_ctx(), 46);
    assert_eq!(icon.command(), CommandId::new(30));
    assert_eq!(
        icon.hit_test(Point::new(4, 1), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        icon.hit_test(Point::new(4, 1), Point::new(0, 0), Rect::new(0, 0, 3, 3)),
        None
    );
    assert_eq!(
        icon.focus_target_at(Point::new(4, 1), Point::new(0, 0), clip),
        None
    );

    let key_result = icon.route_event_to(
        icon.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(!key_result.is_handled());

    let wrong_target = icon.route_mouse_event_to(
        WidgetId::new(99),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(4, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!wrong_target.is_handled());

    let right_button = icon.route_mouse_event_to(
        icon.id(),
        MouseEvent::Down {
            button: MouseButton::Right,
            position: Point::new(4, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!right_button.is_handled());

    let outside = icon.route_mouse_event_to(
        icon.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(15, 1),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(!outside.is_handled());
    assert!(icon.cancel_pointer_interaction(icon.id()));
    assert!(!icon.cancel_pointer_interaction(WidgetId::new(99)));
}

#[test]
fn multi_check_boxes_space_cycles_selected_item_state() {
    let mut multi = MultiCheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 2),
        ["~P~rint", "~W~atch"],
        2,
        " X?",
    )
    .with_selected(0);

    let first = multi.route_event_to(
        multi.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );
    assert!(first.is_handled());
    assert_eq!(multi.state_for(0), 2);

    let second = multi.route_event_to(
        multi.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );
    assert!(second.is_handled());
    assert_eq!(multi.state_for(0), 1);

    let third = multi.route_event_to(
        multi.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
    );
    assert!(third.is_handled());
    assert_eq!(multi.state_for(0), 0);
}

#[test]
fn multi_check_boxes_hotkey_moves_selection_and_cycles_state() {
    let mut multi = MultiCheckBoxes::new(
        WidgetId::new(1),
        Rect::new(0, 0, 18, 2),
        ["~P~rint", "~W~atch"],
        2,
        " X?",
    )
    .with_value(0b01);

    let result = multi.route_event_to(
        multi.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('w'),
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(multi.selected(), Some(1));
    assert_eq!(multi.state_for(0), 1);
    assert_eq!(multi.state_for(1), 2);
}

#[test]
fn multi_check_boxes_mouse_click_cycles_pressed_item() {
    let mut root = Root::new(Rect::new(0, 0, 34, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Multi", Rect::new(1, 1, 24, 8)).with_child(
        MultiCheckBoxes::new(
            WidgetId::new(2),
            Rect::new(2, 2, 16, 2),
            ["~P~rint", "~W~atch"],
            2,
            " X?",
        )
        .into(),
    );
    root.push_child(dialog.into());

    let press = Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(5, 4),
    });
    assert_eq!(root.handle_event(&press), None);

    let release = Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(5, 4),
    });
    assert_eq!(root.handle_event(&release), None);

    let WidgetNode::Dialog(dialog) = &root.children[0] else {
        panic!("expected dialog child");
    };
    let WidgetNode::MultiCheckBoxes(multi) = &dialog.window.children[0] else {
        panic!("expected multi checkbox child");
    };
    assert_eq!(multi.state_for(0), 2);
}

#[test]
fn list_box_page_down_updates_focus_and_top_item() {
    let mut list_box = ListBox::new(
        WidgetId::new(1),
        Rect::new(0, 0, 12, 4),
        [
            "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight",
        ],
    );

    let result = list_box.route_event_to(
        list_box.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(list_box.selected(), Some(4));
    assert_eq!(list_box.top_item(), 1);
}

#[test]
fn list_box_draws_selected_style_when_unfocused_and_focused_style_when_active() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "List", Rect::new(1, 1, 16, 8))
            .with_child(InputLine::new(WidgetId::new(3), Rect::new(2, 1, 8, 1), 8).into())
            .with_child(
                ListBox::new(WidgetId::new(2), Rect::new(2, 2, 10, 4), ["Alpha", "Beta"])
                    .with_selected(0)
                    .into(),
            )
            .into(),
    );

    root.set_focus(WidgetId::new(3));
    let unfocused = root.render();
    assert_eq!(
        unfocused.get(5, 4).unwrap().style,
        Theme::default().dialog_controls.list_viewer.selected_style
    );

    root.set_focus(WidgetId::new(2));
    let focused = root.render();
    assert_eq!(
        focused.get(5, 4).unwrap().style,
        Theme::default().dialog_controls.list_viewer.focused_style
    );
}

#[test]
fn list_box_can_hide_divider_column() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "List", Rect::new(1, 1, 16, 8))
            .with_child(
                ListBox::new(WidgetId::new(2), Rect::new(2, 2, 10, 4), ["Alpha", "Beta"])
                    .without_divider()
                    .into(),
            )
            .into(),
    );

    let surface = root.render();
    assert_eq!(surface.get(13, 4).unwrap().symbol, " ");
    assert_eq!(
        surface.get(13, 4).unwrap().style,
        Theme::default().dialog_controls.list_viewer.focused_style
    );
}

#[test]
fn list_box_mouse_click_focuses_clicked_row() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "List", Rect::new(1, 1, 16, 8))
            .with_child(
                ListBox::new(
                    WidgetId::new(2),
                    Rect::new(2, 2, 10, 4),
                    ["Alpha", "Beta", "Gamma"],
                )
                .into(),
            )
            .into(),
    );

    let result = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(5, 5),
    }));
    assert_eq!(result, None);

    let WidgetNode::Dialog(dialog) = &root.children[0] else {
        panic!("expected dialog child");
    };
    let WidgetNode::ListBox(list_box) = &dialog.window.children[0] else {
        panic!("expected list box child");
    };
    assert_eq!(list_box.selected(), Some(1));
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn progress_bar_renders_fill_and_centered_label() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Progress", Rect::new(1, 1, 20, 6))
            .with_child(
                ProgressBar::new(WidgetId::new(2), Rect::new(2, 2, 10, 1), 0, 100)
                    .with_position(50)
                    .with_label(true)
                    .into(),
            )
            .into(),
    );

    let surface = root.render();
    assert_eq!(
        surface.get(4, 4).unwrap().style.background,
        root.theme
            .dialog_controls
            .progress_bar
            .filled_style
            .background
    );
    assert_eq!(
        surface.get(13, 4).unwrap().style.background,
        root.theme
            .dialog_controls
            .progress_bar
            .empty_style
            .background
    );
    assert_eq!(surface.get(7, 4).unwrap().symbol, "5");
    assert_eq!(surface.get(8, 4).unwrap().symbol, "0");
    assert_eq!(surface.get(9, 4).unwrap().symbol, "%");
    assert_eq!(
        surface.get(7, 4).unwrap().style.background,
        root.theme
            .dialog_controls
            .progress_bar
            .filled_style
            .background
    );
    assert_eq!(
        surface.get(9, 4).unwrap().style.background,
        root.theme
            .dialog_controls
            .progress_bar
            .empty_style
            .background
    );
}

#[test]
fn gauge_family_renders_and_updates_through_root() {
    let mut root = Root::new(Rect::new(0, 0, 36, 14));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Gauges", Rect::new(1, 1, 28, 9))
            .with_child(
                Gauge::new(WidgetId::new(2), Rect::new(2, 1, 8, 1), 0, 100)
                    .with_current(42)
                    .into(),
            )
            .with_child(
                PercentGauge::new(WidgetId::new(3), Rect::new(2, 2, 8, 1), 0, 100)
                    .with_current(25)
                    .into(),
            )
            .with_child(
                BarGauge::new(WidgetId::new(4), Rect::new(2, 3, 10, 1), 0, 100)
                    .with_current(60)
                    .into(),
            )
            .with_child(
                ArrowGauge::new(WidgetId::new(5), Rect::new(2, 4, 8, 1), 0, 100, true)
                    .with_current(50)
                    .into(),
            )
            .with_child(
                ArrowGauge::new(WidgetId::new(6), Rect::new(12, 4, 8, 1), 0, 100, false)
                    .with_current(50)
                    .into(),
            )
            .with_child(
                SpinnerGauge::new(WidgetId::new(7), Rect::new(2, 5, 5, 1))
                    .with_current(3)
                    .into(),
            )
            .into(),
    );

    let surface = root.render();
    assert_eq!(surface.get(4, 3).unwrap().symbol, "4");
    assert_eq!(surface.get(5, 3).unwrap().symbol, "2");
    assert_eq!(surface.get(6, 4).unwrap().symbol, "2");
    assert_eq!(surface.get(8, 4).unwrap().symbol, "%");
    assert_eq!(surface.get(7, 5).unwrap().symbol, "6");
    assert_eq!(surface.get(9, 5).unwrap().symbol, "%");
    assert_eq!(
        surface.get(4, 5).unwrap().style.background,
        root.theme.dialog_controls.gauge.filled_style.background
    );
    assert_eq!(
        surface.get(13, 5).unwrap().style.background,
        root.theme.dialog_controls.gauge.empty_style.background
    );
    assert_eq!(surface.get(4, 6).unwrap().symbol, ">");
    assert_eq!(surface.get(7, 6).unwrap().symbol, ">");
    assert_eq!(surface.get(8, 6).unwrap().symbol, " ");
    assert_eq!(surface.get(14, 6).unwrap().symbol, " ");
    assert_eq!(surface.get(18, 6).unwrap().symbol, "<");
    assert_eq!(surface.get(21, 6).unwrap().symbol, "<");
    assert_eq!(surface.get(6, 7).unwrap().symbol, "─");

    assert!(root.set_gauge_current(WidgetId::new(2), 250));
    assert!(!root.set_gauge_current(WidgetId::new(2), 250));
    assert!(root.set_gauge_current(WidgetId::new(3), 100));
    assert!(root.set_gauge_current(WidgetId::new(4), 0));
    assert!(root.set_gauge_current(WidgetId::new(5), 0));
    assert!(root.set_gauge_current(WidgetId::new(6), 100));
    assert!(root.set_gauge_current(WidgetId::new(7), 4));
    assert!(!root.set_gauge_current(WidgetId::new(99), 1));

    let surface = root.render();
    assert_eq!(surface.get(4, 3).unwrap().symbol, "1");
    assert_eq!(surface.get(6, 3).unwrap().symbol, "0");
    assert_eq!(surface.get(6, 4).unwrap().symbol, "1");
    assert_eq!(surface.get(9, 4).unwrap().symbol, "%");
    assert_eq!(surface.get(8, 5).unwrap().symbol, "0");
    assert_eq!(surface.get(4, 6).unwrap().symbol, " ");
    assert_eq!(surface.get(14, 6).unwrap().symbol, "<");
    assert_eq!(surface.get(21, 6).unwrap().symbol, "<");
    assert_eq!(surface.get(6, 7).unwrap().symbol, "\\");
}

#[test]
fn gauges_clamp_reversed_and_zero_width_ranges() {
    let mut root = Root::new(Rect::new(0, 0, 26, 8));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Clamp", Rect::new(1, 1, 20, 5))
            .with_child(
                Gauge::new(WidgetId::new(2), Rect::new(2, 1, 8, 1), 100, 0)
                    .with_current(250)
                    .into(),
            )
            .with_child(
                PercentGauge::new(WidgetId::new(3), Rect::new(2, 2, 8, 1), 5, 5)
                    .with_current(99)
                    .into(),
            )
            .with_child(
                BarGauge::new(WidgetId::new(4), Rect::new(2, 3, 8, 1), 5, 5)
                    .with_current(0)
                    .into(),
            )
            .into(),
    );

    let surface = root.render();
    assert_eq!(surface.get(4, 3).unwrap().symbol, "1");
    assert_eq!(surface.get(6, 3).unwrap().symbol, "0");
    assert_eq!(surface.get(6, 4).unwrap().symbol, "1");
    assert_eq!(surface.get(9, 4).unwrap().symbol, "%");
    assert_eq!(
        surface.get(11, 5).unwrap().style,
        surface.get(6, 5).unwrap().style
    );
}

#[test]
fn status_views_draw_update_and_clock_text() {
    let mut root = Root::new(Rect::new(0, 0, 28, 8));
    root.push_child(
        StatusText::new(
            WidgetId::new(1),
            Rect::new(1, 1, 10, 2),
            CommandId::new(77),
            "one\ntwo\nthree",
        )
        .with_help_ctx(33)
        .into(),
    );
    root.push_child(
        AppStatusText::new(
            WidgetId::new(2),
            Rect::new(1, 4, 10, 1),
            CommandId::new(78),
            "app",
        )
        .with_text("app2")
        .into(),
    );
    root.push_child(ClockView::new(WidgetId::new(3), Rect::new(14, 1, 8, 1)).into());

    let surface = root.render();
    assert_eq!(surface.get(1, 1).unwrap().symbol, "o");
    assert_eq!(surface.get(1, 2).unwrap().symbol, "t");
    assert_eq!(surface.get(1, 4).unwrap().symbol, "a");
    assert_eq!(surface.get(4, 4).unwrap().symbol, "2");
    assert_eq!(surface.get(16, 1).unwrap().symbol, ":");
    assert_eq!(surface.get(19, 1).unwrap().symbol, ":");

    assert!(root.set_status_text(WidgetId::new(1), "red\nblue"));
    assert!(!root.set_status_text(WidgetId::new(1), "red\nblue"));
    assert!(!root.set_status_text(WidgetId::new(99), "missing"));
    let surface = root.render();
    assert_eq!(surface.get(1, 1).unwrap().symbol, "r");
    assert_eq!(surface.get(1, 2).unwrap().symbol, "b");

    let time = super::status_views::current_local_time_string();
    assert_eq!(time.len(), 8);
    assert_eq!(&time[2..3], ":");
    assert_eq!(&time[5..6], ":");
}

#[test]
fn color_field_helpers_preserve_flags_and_round_trip_theme_slots() {
    assert_eq!(
        super::color_fields::rgb_components(Color::Rgb(1, 2, 3)),
        (1, 2, 3)
    );
    assert_eq!(
        super::color_fields::rgb_components(Color::Indexed(0x00)),
        (0x00, 0x00, 0x00)
    );
    assert_eq!(
        super::color_fields::rgb_components(Color::Indexed(0x0F)),
        (0xFF, 0xFF, 0xFF)
    );
    assert_eq!(
        super::color_fields::rgb_components(Color::Indexed(0x1F)),
        (0xFF, 0xFF, 0xFF)
    );
    assert_eq!(
        super::color_fields::rgb_components(Color::Default),
        (0x00, 0x00, 0x00)
    );

    let base = Style {
        foreground: Color::Indexed(1),
        background: Color::Indexed(2),
        bold: true,
        underline: true,
        reverse: true,
    };
    let updated =
        super::color_fields::style_with_colors(base, Color::Rgb(9, 8, 7), Color::Rgb(6, 5, 4));
    assert_eq!(updated.foreground, Color::Rgb(9, 8, 7));
    assert_eq!(updated.background, Color::Rgb(6, 5, 4));
    assert!(updated.bold);
    assert!(updated.underline);
    assert!(updated.reverse);

    let mut theme = Theme::default();
    for (group_index, group) in super::color_fields::COLOR_GROUPS.iter().enumerate() {
        assert!(!group.name.is_empty());
        assert!(!group.fields.is_empty());
        for (field_index, field) in group.fields.iter().enumerate() {
            assert!(!field.name().is_empty());
            let seed = (group_index * 8 + field_index) as u8;
            let style = Style {
                foreground: Color::Indexed(seed),
                background: Color::Indexed(seed.wrapping_add(1)),
                bold: seed & 1 != 0,
                underline: seed & 2 != 0,
                reverse: seed & 4 != 0,
            };
            field.set_style(&mut theme, style);
            assert_eq!(field.style(&theme), style);
        }
    }
}

#[test]
fn option_flag_types_support_common_bit_operations() {
    let mut status = StatusDialogFlags::empty();
    assert_eq!(status.bits(), 0);
    assert!(!status.contains(SD_CANCEL_BUTTON));
    status |= SD_CANCEL_BUTTON;
    status |= SD_PAUSE_BUTTON;
    assert!(status.contains(SD_CANCEL_BUTTON));
    assert!(status.contains(SD_PAUSE_BUTTON));
    assert!(status.intersects(SD_ALL_BUTTONS));
    assert_eq!(status & SD_ALL_BUTTONS, SD_CANCEL_BUTTON.bits() | SD_PAUSE_BUTTON.bits());
    assert_eq!(status & SD_RESUME_BUTTON.bits(), 0);

    let message = MF_ERROR | MF_OK_CANCEL;
    assert!(message.contains(MF_ERROR));
    assert!(message.contains(MF_OK_BUTTON));
    assert!(message.contains(MF_CANCEL_BUTTON));
    assert!(MF_WARNING.contains(MessageBoxOptions::empty()));
    assert!(MF_CONFIRMATION.intersects(MF_ERROR | MF_INFORMATION));

    let list = LD_NEW_EDIT_DELETE | LD_HELP;
    assert!(list.contains(LD_ALL_BUTTONS));
    assert!(!list.intersects(LD_NO_SCROLLBAR));

    let file = FD_OPEN_BUTTON | FD_HELP_BUTTON | FD_NO_LOAD_DIR;
    assert!(file.contains(FD_OPEN_BUTTON));
    assert!(file.intersects(FD_OK_BUTTON | FD_OPEN_BUTTON));
    assert_eq!(file & FD_REPLACE_BUTTON, 0);
    assert_eq!(
        FileDialogOptions::from_bits_retain(0xFFFF).bits(),
        0xFFFF
    );
}

#[test]
fn indicator_tracks_state_and_draws_flags_location_and_clip() {
    let mut indicator = Indicator::default();
    assert_eq!(indicator.width(), 14);
    assert_eq!(indicator.location(), Point::new(0, 0));
    assert!(!indicator.modified());
    assert!(!indicator.auto_indent());
    assert!(!indicator.word_wrap());
    assert_eq!(
        indicator.bounds_in(Rect::new(2, 3, 30, 10)),
        Rect::new(4, 12, 14, 1)
    );

    indicator.set_value(Point::new(23, 4), true, true, true);
    assert_eq!(indicator.location(), Point::new(23, 4));
    assert!(indicator.modified());
    assert!(indicator.auto_indent());
    assert!(indicator.word_wrap());

    let style = Style {
        foreground: Color::Rgb(1, 2, 3),
        background: Color::Rgb(4, 5, 6),
        bold: true,
        underline: false,
        reverse: false,
    };
    let mut surface = Surface::new(Size::new(24, 4));
    indicator.draw(
        &mut surface,
        Rect::new(2, 1, indicator.width(), 1),
        Rect::new(0, 0, 24, 4),
        Point::new(0, 0),
        style,
        '═',
    );

    assert_eq!(surface.get(2, 1).unwrap().symbol, "I");
    assert_eq!(surface.get(3, 1).unwrap().symbol, "M");
    assert_eq!(surface.get(4, 1).unwrap().symbol, "W");
    assert_eq!(surface.get(9, 1).unwrap().symbol, "5");
    assert_eq!(surface.get(10, 1).unwrap().symbol, ":");
    assert_eq!(surface.get(11, 1).unwrap().symbol, "2");
    assert_eq!(surface.get(13, 1).unwrap().symbol, " ");
    assert_eq!(surface.get(2, 1).unwrap().style, style);

    let mut clipped = Surface::new(Size::new(8, 2));
    indicator.draw(
        &mut clipped,
        Rect::new(0, 0, indicator.width(), 1),
        Rect::new(4, 0, 4, 1),
        Point::new(0, 0),
        style,
        '-',
    );
    assert_eq!(clipped.get(0, 0).unwrap().symbol, " ");
    assert_eq!(clipped.get(4, 0).unwrap().symbol, "-");
    assert_eq!(clipped.get(7, 0).unwrap().symbol, "5");

    indicator.draw(
        &mut clipped,
        Rect::new(0, 1, indicator.width(), 1),
        Rect::new(30, 30, 2, 1),
        Point::new(0, 0),
        style,
        '-',
    );
    assert_eq!(clipped.get(4, 0).unwrap().symbol, "-");
}

#[test]
fn progress_bar_clamps_ranges_hit_tests_and_handles_unlabelled_edges() {
    let mut progress =
        ProgressBar::new(WidgetId::new(1), Rect::new(2, 1, 4, 1), 100, 0).with_help_ctx(55);
    assert_eq!(progress.id(), WidgetId::new(1));
    assert_eq!(progress.bounds(), Rect::new(2, 1, 4, 1));
    assert_eq!(progress.help_ctx(), 55);
    assert_eq!(
        progress.hit_test(Point::new(3, 1), Point::new(0, 0), Rect::new(0, 0, 10, 4)),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        progress.hit_test(Point::new(3, 1), Point::new(0, 0), Rect::new(0, 0, 2, 4)),
        None
    );

    assert!(!progress.set_position(1000));
    assert!(progress.set_position(0));
    assert!(!progress.set_position(0));

    let mut surface = Surface::new(Size::new(10, 4));
    progress.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
    assert_eq!(
        surface.get(2, 1).unwrap().style.background,
        Theme::default()
            .desktop_controls
            .progress_bar
            .empty_style
            .background
    );
    assert_eq!(surface.get(2, 1).unwrap().symbol, " ");

    let full =
        ProgressBar::new(WidgetId::new(2), Rect::new(1, 2, 5, 1), 7, 7).with_label(true);
    full.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(1, 2).unwrap().symbol, "1");
    assert_eq!(surface.get(4, 2).unwrap().symbol, "%");

    let tiny = ProgressBar::new(WidgetId::new(3), Rect::new(7, 2, 1, 1), 0, 100)
        .with_position(100)
        .with_label(true);
    tiny.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(7, 2).unwrap().symbol, " ");

    let zero = ProgressBar::new(WidgetId::new(4), Rect::new(8, 2, 0, 1), 0, 100);
    zero.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
}

#[test]
fn list_box_attached_scrollbar_arrow_updates_selection() {
    let mut list_box = ListBox::new(
        WidgetId::new(2),
        Rect::new(2, 2, 10, 4),
        ["Alpha", "Beta", "Gamma", "Delta", "Echo"],
    )
    .with_vertical_scrollbar();
    let clip = Rect::new(0, 0, 30, 12);
    let scrollbar_bounds = list_box.vertical_scrollbar_bounds(list_box.bounds());
    let arrow_point = Point::new(scrollbar_bounds.left(), scrollbar_bounds.bottom() - 1);

    assert_eq!(
        list_box.hit_test(arrow_point, Point::new(0, 0), clip),
        Some(list_box.id())
    );

    let result = list_box.route_mouse_event_to(
        list_box.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: arrow_point,
        },
        Point::new(0, 0),
        clip,
    );

    assert!(result.is_handled());
    assert_eq!(list_box.selected(), Some(1));
}

#[test]
fn history_button_click_opens_popup_for_linked_input() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 24, 6))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("alpha")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(12, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .into(),
    );

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(14, 4),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(14, 4),
        })),
        None
    );

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert!(root.history_popup.is_some());
    assert_eq!(root.history_store.get(&1), Some(&vec!["alpha".to_string()]));
}

#[test]
fn down_on_input_line_opens_linked_history_popup() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 24, 6))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("alpha")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(12, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );

    assert!(root.history_popup.is_some());
    assert_eq!(root.history_store.get(&1), Some(&vec!["alpha".to_string()]));
}

#[test]
fn down_on_drop_down_opens_popup_with_current_selection() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "DropDown", Rect::new(1, 1, 24, 6))
            .with_child(
                DropDown::new(
                    WidgetId::new(2),
                    Rect::new(2, 2, 12, 1),
                    ["Alpha", "Beta", "Gamma"],
                )
                .with_selected(1)
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );

    assert!(root.history_popup.is_some());
    assert_eq!(
        root.history_popup_target,
        Some(PopupTarget::DropDown(WidgetId::new(2)))
    );
    assert_eq!(
        root.history_popup
            .as_ref()
            .expect("dropdown popup")
            .viewer()
            .selected(),
        Some(1)
    );
}

#[test]
fn drop_down_mouse_click_opens_popup() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "DropDown", Rect::new(1, 1, 24, 6))
            .with_child(
                DropDown::new(
                    WidgetId::new(2),
                    Rect::new(2, 2, 12, 1),
                    ["Alpha", "Beta", "Gamma"],
                )
                .into(),
            )
            .into(),
    );

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(5, 4),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(5, 4),
        })),
        None
    );

    assert!(root.history_popup.is_some());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn enter_in_drop_down_popup_applies_selection_to_drop_down() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "DropDown", Rect::new(1, 1, 24, 6))
            .with_child(
                DropDown::new(
                    WidgetId::new(2),
                    Rect::new(2, 2, 12, 1),
                    ["Alpha", "Beta", "Gamma"],
                )
                .with_selected(0)
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        None
    );

    assert!(root.history_popup.is_none());
    assert_eq!(root.history_popup_target, None);
    assert_eq!(
        root.input_line_text(WidgetId::new(2)).as_deref(),
        Some("Beta")
    );
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn enter_in_history_popup_applies_selected_value_to_input_line() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 24, 6))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("third")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(12, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .into(),
    );
    root.history_add(1, "second");
    root.history_add(1, "first");
    root.set_focus(WidgetId::new(2));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        None
    );

    assert!(root.history_popup.is_none());
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert_eq!(
        root.input_line_text(WidgetId::new(2)).as_deref(),
        Some("first")
    );
}

#[test]
fn history_popup_uses_input_geometry_and_history_viewer_palette() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(5, 2, 28, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 20)
                    .with_text("value")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    7,
                )
                .into(),
            )
            .into(),
    );
    root.history_add(7, "older");

    assert!(root.open_history_for_input(WidgetId::new(2)));

    let popup = root.history_popup.as_ref().expect("history popup");
    assert_eq!(popup.bounds.origin, Point::new(6, 3));
    assert_eq!(popup.bounds.size.width, 14);
    assert_eq!(popup.bounds.size.height, 8);
    assert_eq!(
        popup.viewer().list_box.normal_style.resolve(),
        root.theme.dialog_controls.input_line.normal_style
    );
    assert_eq!(
        popup.viewer().list_box.focused_style.resolve(),
        root.theme.dialog_controls.input_line.selection_style
    );
    assert_eq!(
        popup.viewer().list_box.selected_style.resolve(),
        root.theme.dialog_controls.input_line.selection_style
    );
    assert_eq!(
        popup.viewer().list_box.divider_style.resolve(),
        root.theme.dialog_controls.input_line.normal_style
    );
}

#[test]
fn history_popup_close_button_closes_popup() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 24, 6))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 24)
                    .with_text("history")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .into(),
    );
    root.history_add(1, "older");

    assert!(root.open_history_for_input(WidgetId::new(2)));
    let close_position = {
        let popup = root.history_popup.as_ref().expect("history popup");
        Point::new(popup.bounds.left() + 3, popup.bounds.top())
    };

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: close_position,
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: close_position,
        })),
        None
    );

    assert!(root.history_popup.is_none());
}

#[test]
fn history_popup_shows_horizontal_scrollbar_for_long_entries() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(5, 2, 28, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    7,
                )
                .into(),
            )
            .into(),
    );

    assert!(root.open_history_for_input(WidgetId::new(2)));

    let popup = root.history_popup.as_ref().expect("history popup");
    assert!(popup.viewer().list_box.has_active_horizontal_scrollbar());
    assert_eq!(popup.viewer().list_box.bounds.size.height, 5);
    assert!(!popup.viewer().list_box.show_divider);
}

#[test]
fn history_popup_left_right_keys_scroll_horizontally() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(5, 2, 28, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    7,
                )
                .into(),
            )
            .into(),
    );

    assert!(root.open_history_for_input(WidgetId::new(2)));
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.history_popup
            .as_ref()
            .expect("history popup")
            .viewer()
            .list_box
            .horizontal_offset,
        1
    );
}

#[test]
fn history_popup_scrollbar_mouse_does_not_steal_root_focus() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(5, 2, 28, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    7,
                )
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));
    assert!(root.open_history_for_input(WidgetId::new(2)));

    let scrollbar_position = {
        let popup = root.history_popup.as_ref().expect("history popup");
        let absolute_bounds = popup
            .bounds
            .translate(root.bounds.origin.x, root.bounds.origin.y);
        let horizontal = popup.viewer().list_box.horizontal_scrollbar_bounds(
            popup
                .viewer()
                .list_box
                .bounds
                .translate(absolute_bounds.origin.x, absolute_bounds.origin.y),
        );
        Point::new(horizontal.left() + 1, horizontal.top())
    };

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: scrollbar_position,
        })),
        None
    );

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn history_popup_command_ok_applies_selection_and_command_cancel_closes() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 24, 6))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 24)
                    .with_text("current")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .into(),
    );
    root.history_add(1, "older");

    assert!(root.open_history_for_input(WidgetId::new(2)));
    assert_eq!(root.handle_event(&Event::Command(CM_CANCEL)), None);
    assert!(root.history_popup.is_none());

    assert!(root.open_history_for_input(WidgetId::new(2)));
    assert_eq!(root.handle_event(&Event::Command(CM_OK)), None);
    assert!(root.history_popup.is_none());
    assert_eq!(
        root.input_line_text(WidgetId::new(2)).as_deref(),
        Some("older")
    );
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
}

#[test]
fn record_history_command_records_all_linked_inputs() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 32, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("alpha")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(12, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .with_child(
                InputLine::new(WidgetId::new(4), Rect::new(2, 4, 10, 1), 10)
                    .with_text("beta")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(5),
                    Rect::new(12, 4, 3, 1),
                    WidgetId::new(4),
                    2,
                )
                .into(),
            )
            .into(),
    );

    assert_eq!(root.handle_event(&Event::Command(CM_RECORD_HISTORY)), None);
    assert_eq!(root.history_store.get(&1), Some(&vec!["alpha".to_string()]));
    assert_eq!(root.history_store.get(&2), Some(&vec!["beta".to_string()]));
}

#[test]
fn button_command_records_history_before_dispatch() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 28, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 12)
                    .with_text("typed-value")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    1,
                )
                .into(),
            )
            .with_child(
                Button::new(
                    WidgetId::new(4),
                    Rect::new(2, 4, 8, 2),
                    "OK",
                    CommandId::new(42),
                )
                .default()
                .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(2));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        Some(CommandId::new(42))
    );
    assert_eq!(
        root.history_store.get(&1),
        Some(&vec!["typed-value".to_string()])
    );
}

#[test]
fn browse_button_records_linked_browse_input_before_dispatch() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Browse", Rect::new(1, 1, 30, 8))
            .with_child(
                BrowseInputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 12, 9)
                    .with_text("linked-value")
                    .into(),
            )
            .with_child(
                BrowseButton::new(
                    WidgetId::new(3),
                    Rect::new(15, 2, 8, 2),
                    "Browse",
                    CommandId::new(77),
                    WidgetId::new(2),
                )
                .into(),
            )
            .with_child(
                InputLine::new(WidgetId::new(4), Rect::new(2, 5, 12, 1), 12)
                    .with_text("other")
                    .into(),
            )
            .into(),
    );
    root.set_focus(WidgetId::new(3));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        Some(CommandId::new(77))
    );
    assert_eq!(
        root.history_store.get(&9),
        Some(&vec!["linked-value".to_string()])
    );
}

#[test]
fn history_popup_second_click_on_same_row_accepts_selection() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(5, 2, 28, 8))
            .with_child(
                InputLine::new(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name")
                    .into(),
            )
            .with_child(
                History::new(
                    WidgetId::new(3),
                    Rect::new(14, 2, 3, 1),
                    WidgetId::new(2),
                    7,
                )
                .into(),
            )
            .into(),
    );

    assert!(root.open_history_for_input(WidgetId::new(2)));

    let row_position = {
        let popup = root.history_popup.as_ref().expect("history popup");
        let viewer_bounds = popup
            .viewer()
            .bounds()
            .translate(popup.bounds.left(), popup.bounds.top());
        Point::new(viewer_bounds.left() + 1, viewer_bounds.top())
    };

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: row_position,
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: row_position,
        })),
        None
    );
    assert!(root.history_popup.is_some());

    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: row_position,
        })),
        None
    );
    assert_eq!(
        root.handle_event(&Event::Mouse(MouseEvent::Up {
            button: MouseButton::Left,
            position: row_position,
        })),
        None
    );

    assert!(root.history_popup.is_none());
    assert_eq!(
        root.input_line_text(WidgetId::new(2)).as_deref(),
        Some("palette-history-entry-with-a-very-long-name")
    );
}

#[test]
fn message_box_uses_standard_title_and_emits_ok_command() {
    let message_box = MessageBox::new(WidgetId::new(10), "Hello", MF_INFORMATION | MF_OK_BUTTON);
    assert_eq!(message_box.title(), "Information");
    assert_eq!(message_box.bounds(), Rect::new(0, 0, 40, 9));

    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(message_box.into());

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        Some(CM_OK)
    );
}

#[test]
fn input_box_keeps_typed_text_and_activates_default_ok_button() {
    let input_box = InputBox::new(WidgetId::new(30), "Prompt", "~N~ame", 16).with_text("ab");
    assert_eq!(input_box.bounds(), Rect::new(0, 0, 60, 8));
    assert_eq!(input_box.input_id(), WidgetId::new(32));

    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(input_box.into());

    assert_eq!(root.focused(), Some(WidgetId::new(32)));
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Char('c'),
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(
        root.input_line_text_value(WidgetId::new(32)).as_deref(),
        Some("c")
    );
    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        Some(CM_OK)
    );
}

#[test]
fn dialog_escape_clears_focused_filter_input_before_canceling() {
    let dialog = Dialog::new(WidgetId::new(60), "Filter", Rect::new(0, 0, 40, 10))
        .with_child(
            FilterInput::new(WidgetId::new(61), Rect::new(2, 2, 20, 1), 16)
                .with_text("abc")
                .into(),
        )
        .with_child(
            Button::new(
                WidgetId::new(62),
                Rect::new(24, 6, 10, 2),
                "Cancel",
                CM_CANCEL,
            )
            .cancel()
            .into(),
        );

    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(dialog.into());

    assert_eq!(root.focused(), Some(WidgetId::new(61)));
    assert_eq!(
        root.input_line_text_value(WidgetId::new(61)).as_deref(),
        Some("abc")
    );

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        })),
        Some(CM_FILTER_CHANGED)
    );
    assert_eq!(
        root.input_line_text_value(WidgetId::new(61)).as_deref(),
        Some("")
    );
    assert_eq!(root.focused(), Some(WidgetId::new(61)));

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        })),
        Some(CM_CANCEL)
    );
}

#[test]
fn message_box_uses_normal_button_style_and_pascal_row_position() {
    let message_box = MessageBox::new(WidgetId::new(10), "Hello", MF_OK_CANCEL);

    let WidgetNode::Dialog(dialog) = WidgetNode::from(message_box) else {
        panic!("expected dialog");
    };

    let mut buttons = dialog
        .window
        .children
        .iter()
        .filter_map(|child| match child {
            WidgetNode::Button(button) => Some(button),
            _ => None,
        });

    let ok = buttons.next().expect("ok button");
    let cancel = buttons.next().expect("cancel button");
    assert_eq!(ok.bounds(), Rect::new(9, 5, 10, 2));
    assert_eq!(ok.role(), ButtonRole::Normal);
    assert_eq!(cancel.bounds(), Rect::new(21, 5, 10, 2));
    assert_eq!(cancel.role(), ButtonRole::Cancel);
}

#[test]
fn input_box_matches_pascal_label_and_button_layout() {
    let input_box = InputBox::new(WidgetId::new(30), "Prompt", "~N~ame", 16);

    let WidgetNode::Dialog(dialog) = WidgetNode::from(input_box) else {
        panic!("expected dialog");
    };

    let mut label_found = false;
    let mut ok_found = false;
    let mut cancel_found = false;
    for child in &dialog.window.children {
        match child {
            WidgetNode::Label(label) => {
                label_found = true;
                assert!(!label.show_markers());
                assert_eq!(label.bounds(), Rect::new(2, 2, 5, 1));
            }
            WidgetNode::Button(button) if button.command() == CM_OK => {
                ok_found = true;
                assert_eq!(button.bounds(), Rect::new(36, 4, 10, 2));
                assert_eq!(button.role(), ButtonRole::Default);
            }
            WidgetNode::Button(button) if button.command() == CM_CANCEL => {
                cancel_found = true;
                assert_eq!(button.bounds(), Rect::new(48, 4, 10, 2));
                assert_eq!(button.role(), ButtonRole::Cancel);
            }
            _ => {}
        }
    }

    assert!(label_found);
    assert!(ok_found);
    assert!(cancel_found);
}

#[test]
fn dialog_default_button_hotkey_stays_yellow() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 18, 6))
            .with_child(
                Button::new(WidgetId::new(2), Rect::new(2, 2, 8, 2), "~O~K", CM_OK)
                    .default()
                    .into(),
            )
            .into(),
    );

    let surface = root.render();
    let hotkey = surface.get(7, 4).unwrap();

    assert_eq!(hotkey.symbol, "O");
    assert_eq!(hotkey.style.foreground, Color::Rgb(255, 255, 85));
    assert_eq!(hotkey.style.background, test_palette_color(2));
}

#[test]
fn file_dialog_matches_current_fv_geometry_and_enter_from_input_hands_focus_to_list() {
    let file_dialog = FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 1);

    assert_eq!(file_dialog.file_name.bounds(), Rect::new(1, 2, 29, 1));
    assert_eq!(file_dialog.file_history.bounds(), Rect::new(30, 2, 3, 1));
    assert_eq!(file_dialog.file_list.bounds(), Rect::new(1, 5, 31, 8));
    assert_eq!(file_dialog.buttons[0].bounds(), Rect::new(34, 2, 11, 2));

    let mut root = Root::new(Rect::new(0, 0, 80, 24));
    let input_id = file_dialog.file_name.id();
    let list_id = file_dialog.file_list.id();
    root.push_child(file_dialog.into());
    root.set_focus(input_id);

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        None
    );
    assert_eq!(root.focused(), Some(list_id));
}

#[test]
fn file_info_pane_uses_fv_cyan_on_blue_palette_and_inset_path() {
    let mut root = Root::new(Rect::new(0, 0, 80, 24));
    root.push_child(
        FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 1).into(),
    );

    let surface = root.render();
    let path_cell = surface.get(2, 16).unwrap();

    assert_ne!(path_cell.symbol, " ");
    assert_eq!(path_cell.style.background, Color::Rgb(0, 0, 170));
    assert_eq!(path_cell.style.foreground, Color::Rgb(0, 170, 170));
}

#[test]
fn file_dialog_exposes_helper_widget_ids() {
    let file_dialog = FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 7);

    assert_eq!(file_dialog.file_name_id(), WidgetId::new(101));
    assert_eq!(file_dialog.file_history_id(), WidgetId::new(103));
    assert_eq!(file_dialog.file_list_id(), WidgetId::new(104));
    assert_eq!(file_dialog.info_pane_id(), WidgetId::new(106));
}

#[test]
fn file_dialog_keeps_list_focus_after_opening_directory_from_list() {
    let mut file_dialog =
        FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 1);
    file_dialog.directory = PathBuf::from("/tmp");
    file_dialog.file_entries = vec![
        FileDialogEntry {
            name: "..".to_string(),
            is_dir: true,
            size: 0,
            modified: None,
        },
        FileDialogEntry {
            name: "subdir".to_string(),
            is_dir: true,
            size: 0,
            modified: None,
        },
    ];
    file_dialog.file_list.items = file_dialog
        .file_entries
        .iter()
        .map(FileDialogEntry::display_name)
        .collect();
    file_dialog.file_list.focused_item = 1;

    let result = file_dialog.activate_focused_entry(CM_FILE_OPEN);

    assert_eq!(
        result,
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
}

#[test]
fn file_dialog_double_click_on_directory_activates_it_like_enter() {
    let mut file_dialog =
        FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 1);
    file_dialog.directory = PathBuf::from("/tmp");
    file_dialog.file_entries = vec![
        FileDialogEntry {
            name: "..".to_string(),
            is_dir: true,
            size: 0,
            modified: None,
        },
        FileDialogEntry {
            name: "subdir".to_string(),
            is_dir: true,
            size: 0,
            modified: None,
        },
    ];
    file_dialog.file_list.items = file_dialog
        .file_entries
        .iter()
        .map(FileDialogEntry::display_name)
        .collect();
    let click = Point::new(4, 7);

    let first_down = file_dialog.route_mouse_event_to(
        file_dialog.file_list.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        Rect::new(0, 0, 80, 24),
    );
    assert_eq!(
        first_down,
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
    let first_up = file_dialog.route_mouse_event_to(
        file_dialog.file_list.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        Rect::new(0, 0, 80, 24),
    );
    assert_eq!(
        first_up,
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
    let _ = file_dialog.route_mouse_event_to(
        file_dialog.file_list.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        Rect::new(0, 0, 80, 24),
    );
    let second_up = file_dialog.route_mouse_event_to(
        file_dialog.file_list.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        Rect::new(0, 0, 80, 24),
    );

    assert_eq!(
        second_up,
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
    assert_eq!(file_dialog.file_name.text(), "*");
}

#[test]
fn file_dialog_list_selection_updates_filename_but_selected_path_stays_absolute() {
    let root = test_temp_directory("file-dialog-selection");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");
    let file_path = current.join("report.txt");
    fs::write(&file_path, b"demo").expect("create file");

    let mut file_dialog = FileDialog::new(WidgetId::new(1), "*", "Open", "~N~ame", FD_OK_BUTTON, 9);
    file_dialog.directory = current.clone();
    file_dialog.read_directory();

    let file_index = file_dialog
        .file_entries
        .iter()
        .position(|entry| !entry.is_dir && entry.name == "report.txt")
        .expect("file entry present");
    let previous_text = file_dialog.file_name.text().to_string();

    let result = file_dialog.route_event_to(
        file_dialog.file_list.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(file_dialog.file_list.selected(), Some(file_index));
    assert_ne!(file_dialog.file_name.text(), previous_text);
    assert_eq!(file_dialog.file_name.text(), "report.txt");
    assert_eq!(
        file_dialog.selected_path(),
        normalized_expected_path(&file_path)
    );
}

#[test]
fn file_dialog_cancel_button_returns_cancel_command() {
    let mut file_dialog =
        FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 1);
    let cancel_button = file_dialog
        .buttons
        .iter()
        .find(|button| button.command() == CM_CANCEL)
        .expect("cancel button")
        .id();

    let result = file_dialog.route_event_to(
        cancel_button,
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result.command_id(), Some(CM_CANCEL));
}

fn test_temp_directory(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "fvision-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temp directory");
    path
}

#[test]
fn dir_list_box_loads_current_directory_and_visible_children() {
    let root = test_temp_directory("dir-list");
    let current = root.join("current");
    fs::create_dir_all(current.join("alpha")).expect("create alpha");
    fs::create_dir_all(current.join("beta")).expect("create beta");

    let mut dir_list = DirListBox::new(WidgetId::new(1), Rect::new(0, 0, 29, 10));
    dir_list.set_directory(&current);

    assert_eq!(dir_list.selected_directory(), Some(current.clone()));
    let visible: Vec<String> = dir_list
        .outline
        .visible_entries()
        .into_iter()
        .map(|entry| entry.text)
        .collect();
    assert!(visible.iter().any(|item| item.contains("alpha")));
    assert!(visible.iter().any(|item| item.contains("beta")));
}

#[test]
fn ch_dir_dialog_enter_on_tree_moves_into_selected_directory_and_keeps_list_focus() {
    let root = test_temp_directory("chdir-dialog");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChDirDialog::new(WidgetId::new(1), 9).with_directory(&current);
    assert!(dialog.dir_list.focus_directory(&child));

    let result = dialog.route_event_to(
        dialog.dir_list.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(
        result,
        EventResult::handled().with_focus(dialog.dir_list.id())
    );
    assert_eq!(dialog.dir_list.current_directory, child);
    assert_eq!(
        dialog.dir_input.text(),
        directory_string_without_trailing_separator(&dialog.dir_list.current_directory)
    );
}

#[test]
fn ch_dir_dialog_tree_right_enters_child_and_left_returns_to_parent() {
    let root = test_temp_directory("chdir-dialog-arrows");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChDirDialog::new(WidgetId::new(1), 9).with_directory(&current);
    assert!(dialog.dir_list.focus_directory(&child));

    let enter_child = dialog.route_event_to(
        dialog.dir_list.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(
        enter_child,
        EventResult::handled().with_focus(dialog.dir_list.id())
    );
    assert_eq!(dialog.dir_list.current_directory, child);

    let go_parent = dialog.route_event_to(
        dialog.dir_list.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Left,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(
        go_parent,
        EventResult::handled().with_focus(dialog.dir_list.id())
    );
    assert_eq!(dialog.dir_list.current_directory, current);
}

#[test]
fn ch_dir_dialog_enter_on_input_moves_focus_to_tree_and_updates_directory() {
    let root = test_temp_directory("chdir-dialog-input");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChDirDialog::new(WidgetId::new(1), 9).with_directory(&current);
    let _ = dialog
        .dir_input
        .set_text_content(child.to_string_lossy().to_string());

    let result = dialog.route_event_to(
        dialog.dir_input.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(
        result,
        EventResult::handled().with_focus(dialog.dir_list.id())
    );
    assert_eq!(dialog.dir_list.current_directory, child);
}

#[test]
fn ch_dir_dialog_tree_selection_updates_input_text() {
    let root = test_temp_directory("chdir-dialog-selection");
    let current = root.join("current");
    let alpha = current.join("alpha");
    let beta = current.join("beta");
    fs::create_dir_all(&alpha).expect("create alpha");
    fs::create_dir_all(&beta).expect("create beta");

    let mut dialog = ChDirDialog::new(WidgetId::new(1), 9).with_directory(&current);
    let beta_index = dialog
        .dir_list
        .entries
        .iter()
        .position(|entry| entry.directory == beta)
        .expect("beta entry present");
    dialog
        .dir_list
        .outline
        .focus_item(beta_index.saturating_sub(1));

    let result = dialog.route_event_to(
        dialog.dir_list.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    assert_eq!(
        dialog.dir_input.text(),
        directory_string_without_trailing_separator(&beta)
    );
}

#[test]
fn tab_ctrl_page_down_switches_to_next_page_and_focus() {
    let mut tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 30, 8),
        vec![
            TabPage::new("~G~eneral")
                .with_default_focus(WidgetId::new(11))
                .with_child(InputLine::new(WidgetId::new(11), Rect::new(1, 1, 10, 1), 16).into()),
            TabPage::new("~O~ptions")
                .with_default_focus(WidgetId::new(21))
                .with_child(
                    CheckBoxes::new(
                        WidgetId::new(21),
                        Rect::new(1, 1, 12, 1),
                        vec!["~R~ead only"],
                    )
                    .into(),
                ),
        ],
    );

    let result = tab.route_event_to(
        WidgetId::new(11),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );

    assert_eq!(tab.active_page(), 1);
    assert_eq!(result, EventResult::handled().with_focus(WidgetId::new(21)));
}

#[test]
fn tab_alt_shortcut_switches_pages_but_skips_disabled_tab() {
    let mut tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 30, 8),
        vec![
            TabPage::new("~G~eneral")
                .with_default_focus(WidgetId::new(11))
                .with_child(InputLine::new(WidgetId::new(11), Rect::new(1, 1, 10, 1), 16).into()),
            TabPage::new("~O~ptions")
                .with_default_focus(WidgetId::new(21))
                .with_child(
                    CheckBoxes::new(
                        WidgetId::new(21),
                        Rect::new(1, 1, 12, 1),
                        vec!["~R~ead only"],
                    )
                    .into(),
                ),
            TabPage::new("~A~dvanced").with_disabled(true),
        ],
    );

    let result = tab.route_event_to(
        WidgetId::new(11),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );

    assert_eq!(tab.active_page(), 1);
    assert_eq!(result, EventResult::handled().with_focus(WidgetId::new(21)));

    let ignored = tab.route_event_to(
        WidgetId::new(21),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
    );

    assert_eq!(tab.active_page(), 1);
    assert_eq!(ignored, EventResult::ignored());
}

#[test]
fn active_tab_label_uses_active_style_even_when_focus_is_outside_tab_group() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9))
            .with_child(InputLine::new(WidgetId::new(2), Rect::new(2, 1, 8, 1), 8).into())
            .with_child(
                Tab::new(
                    WidgetId::new(10),
                    Rect::new(2, 3, 24, 5),
                    vec![
                        TabPage::new("~G~eneral")
                            .with_default_focus(WidgetId::new(11))
                            .with_child(
                                InputLine::new(WidgetId::new(11), Rect::new(1, 1, 8, 1), 8).into(),
                            ),
                        TabPage::new("~O~ptions"),
                    ],
                )
                .into(),
            )
            .into(),
    );

    root.set_focus(WidgetId::new(2));
    let unfocused = root.render();
    assert_eq!(
        unfocused.get(7, 6).unwrap().style,
        Theme::default().dialog.active_frame_style
    );
    assert_eq!(
        unfocused.get(6, 6).unwrap().style,
        Theme::default().dialog.active_frame_style
    );

    root.set_focus(WidgetId::new(11));
    let focused = root.render();
    assert_eq!(
        focused.get(7, 6).unwrap().style,
        Theme::default().dialog.active_frame_style
    );
    assert_eq!(
        focused.get(6, 6).unwrap().style,
        Theme::default().dialog.active_frame_style
    );
}

#[test]
fn tab_container_is_not_itself_focusable() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9))
            .with_child(
                Tab::new(
                    WidgetId::new(10),
                    Rect::new(2, 3, 24, 5),
                    vec![TabPage::new("~G~eneral").with_child(
                        InputLine::new(WidgetId::new(11), Rect::new(1, 1, 8, 1), 8).into(),
                    )],
                )
                .into(),
            )
            .into(),
    );

    root.set_focus(WidgetId::new(10));
    assert_ne!(root.focused(), Some(WidgetId::new(10)));
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
}

#[test]
fn tab_default_focus_ignores_non_focusable_targets() {
    let page = TabPage::new("~N~otes")
        .with_default_focus(WidgetId::new(54))
        .with_child(
            StaticText::new(WidgetId::new(54), Rect::new(1, 1, 12, 1), "Passive content").into(),
        );

    assert_eq!(page.first_focusable(), None);
}

#[test]
fn switching_to_passive_tab_keeps_focus_in_same_dialog() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(
        Window::new(WidgetId::new(1), "Scratch", Rect::new(1, 1, 20, 8))
            .with_child(InputLine::new(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10).into())
            .into(),
    );
    root.push_child(
        Dialog::new(WidgetId::new(10), "Tabs", Rect::new(25, 2, 40, 14))
            .with_child(
                Tab::new(
                    WidgetId::new(20),
                    Rect::new(2, 2, 30, 8),
                    vec![
                        TabPage::new("~E~ditor")
                            .with_default_focus(WidgetId::new(21))
                            .with_child(
                                InputLine::new(WidgetId::new(21), Rect::new(1, 1, 10, 1), 10)
                                    .into(),
                            ),
                        TabPage::new("~N~otes")
                            .with_default_focus(WidgetId::new(22))
                            .with_child(
                                StaticText::new(
                                    WidgetId::new(22),
                                    Rect::new(1, 1, 16, 2),
                                    "Passive tab page",
                                )
                                .into(),
                            ),
                    ],
                )
                .into(),
            )
            .with_child(
                Button::new(WidgetId::new(11), Rect::new(27, 10, 10, 2), "~O~K", CM_OK)
                    .with_role(ButtonRole::Default)
                    .into(),
            )
            .into(),
    );

    root.set_focus(WidgetId::new(21));
    assert_eq!(root.focused(), Some(WidgetId::new(21)));

    let result = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::PageDown,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    assert_eq!(result, EventDispatch::Consumed(None));
    assert_eq!(root.focused(), Some(WidgetId::new(20)));

    let next = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(next, EventDispatch::Continue);
    assert_eq!(root.focused(), Some(WidgetId::new(20)));

    let back = root.dispatch_event(&Event::Key(KeyEvent {
        code: KeyCode::PageUp,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));
    assert_eq!(back, EventDispatch::Consumed(None));
    assert_eq!(root.focused(), Some(WidgetId::new(21)));
}

#[test]
fn disabled_tab_uses_disabled_foreground_on_dialog_background() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9))
            .with_child(
                Tab::new(
                    WidgetId::new(10),
                    Rect::new(2, 3, 24, 5),
                    vec![
                        TabPage::new("~G~eneral"),
                        TabPage::new("~A~dvanced").with_disabled(true),
                    ],
                )
                .into(),
            )
            .into(),
    );

    let surface = root.render();
    let expected = Tab::disabled_label_style(Theme::default().dialog_controls);
    let header_row = surface.rows().nth(6).unwrap();
    let disabled_hotkey = header_row
        .iter()
        .find(|cell| cell.symbol == "A")
        .expect("disabled tab hotkey present");
    let disabled_text = header_row
        .iter()
        .find(|cell| cell.symbol == "d")
        .expect("disabled tab text present");
    assert_eq!(disabled_hotkey.style, expected);
    assert_eq!(disabled_text.style, expected);
}

#[test]
fn first_tab_header_starts_flush_with_tab_bounds_left_edge() {
    let tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 24, 5),
        vec![TabPage::new("~G~eneral"), TabPage::new("~O~ptions")],
    );

    assert_eq!(
        tab.tab_index_at(Point::new(0, 0), Point::new(0, 0), Rect::new(0, 0, 24, 5)),
        Some(0)
    );
}

#[test]
fn active_first_tab_uses_vertical_join_at_left_frame_edge() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9))
            .with_child(
                Tab::new(
                    WidgetId::new(10),
                    Rect::new(2, 3, 24, 5),
                    vec![TabPage::new("~G~eneral"), TabPage::new("~O~ptions")],
                )
                .into(),
            )
            .into(),
    );

    let surface = root.render();
    assert_eq!(surface.get(4, 6).unwrap().symbol, "│");
}

#[test]
fn compact_tab_mode_removes_inter_tab_gap_and_uses_shared_boundaries() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9))
            .with_child(
                Tab::new(
                    WidgetId::new(10),
                    Rect::new(2, 3, 24, 5),
                    vec![
                        TabPage::new("~G~en"),
                        TabPage::new("~O~pt"),
                        TabPage::new("~T~ree"),
                    ],
                )
                .with_render_mode(TabRenderMode::Compact)
                .into(),
            )
            .into(),
    );

    let surface = root.render();
    let header_row = surface.rows().nth(6).unwrap();
    let header: String = header_row
        .iter()
        .skip(4)
        .take(14)
        .map(|cell| cell.symbol.as_str())
        .collect();
    assert!(header.contains("│Gen│Opt│"));
    assert!(!header.contains("│ │"));
}

#[test]
fn outline_plus_key_expands_current_node_and_reveals_children() {
    let mut outline = TreeView::new(
        WidgetId::new(1),
        Rect::new(0, 0, 20, 5),
        TreeViewNode::new("Root").with_child(
            TreeViewNode::new("Branch")
                .with_expanded(false)
                .with_child(TreeViewNode::new("Leaf A"))
                .with_child(TreeViewNode::new("Leaf B")),
        ),
    );

    assert_eq!(outline.visible_entries().len(), 2);
    assert!(outline.focus_item(1));

    let result = outline.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('+'),
            modifiers: Modifiers::default(),
        }),
    );

    assert!(result.is_handled());
    let entries = outline.visible_entries();
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[2].text, "Leaf A");
    assert_eq!(entries[3].text, "Leaf B");
}

#[test]
fn outline_right_expands_and_left_collapses_current_node() {
    let mut outline = TreeView::new(
        WidgetId::new(1),
        Rect::new(0, 0, 20, 5),
        TreeViewNode::new("Root").with_child(
            TreeViewNode::new("Branch")
                .with_expanded(false)
                .with_child(TreeViewNode::new("Leaf A")),
        ),
    );

    assert!(outline.focus_item(1));

    let expand = outline.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(expand.is_handled());
    assert_eq!(outline.visible_entries().len(), 3);

    let collapse = outline.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Left,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(collapse.is_handled());
    assert_eq!(outline.visible_entries().len(), 2);
}

#[test]
fn outline_ctrl_page_down_moves_to_last_visible_item() {
    let mut outline = TreeView::new(
        WidgetId::new(1),
        Rect::new(0, 0, 20, 5),
        TreeViewNode::new("Root")
            .with_expanded(true)
            .with_child(
                TreeViewNode::new("src")
                    .with_expanded(true)
                    .with_child(TreeViewNode::new("main.rs")),
            )
            .with_child(TreeViewNode::new("tests")),
    );

    let result = outline.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );

    assert!(result.is_handled());
    let entries = outline.visible_entries();
    assert_eq!(outline.focused_item, entries.len().saturating_sub(1));
    assert_eq!(entries[outline.focused_item].text, "tests");
}

#[test]
fn static_text_wraps_words_within_bounds() {
    let mut surface = Surface::new(crate::core::Size::new(12, 4));
    StaticText::new(
        WidgetId::new(1),
        Rect::new(1, 0, 10, 4),
        "one two three four",
    )
    .draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 4),
        Point::new(0, 0),
    );

    assert_eq!(surface.get(1, 0).unwrap().symbol, "o");
    assert_eq!(surface.get(7, 0).unwrap().symbol, "o");
    assert_eq!(surface.get(1, 1).unwrap().symbol, "t");
    assert_eq!(surface.get(7, 1).unwrap().symbol, "f");
}

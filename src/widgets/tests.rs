use super::*;
use crate::Size;
use crate::core::{
    AxisSizePolicy, AxisSizeTarget, Color, CommandId, ControlThemeContext, Event, KeyCode,
    KeyEvent, LayoutInsets, MeasureContext, Modifiers, MouseButton, MouseEvent, PaletteFamily,
    Point, Rect, Style, Surface, SyntaxAccent, SyntaxColorHint, SyntaxHighlighter,
    SyntaxLineTokens, SyntaxRole, SyntaxScopeStyle, SyntaxScopeStyleRule, SyntaxState,
    SyntaxTokenSpan, Theme, ThemeMode,
};
use std::borrow::Cow;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use super::change_directory_dialogs::{
    directory_string_with_trailing_separator, directory_string_without_trailing_separator,
    normalize_directory_path,
};
use super::color_dialogs::COLOR_APPLY_COMMAND;
use super::file_dialog_support::FileDialogEntry;
use super::file_dialogs::{all_files_pattern, normalize_file_dialog_path};
use super::history::{DropDownPopupData, HistorySpec, PopupTarget};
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

fn descendant(children: &[WidgetNode], target: WidgetId) -> Option<&WidgetNode> {
    for child in children {
        if child.id() == target {
            return Some(child);
        }
        let nested = match child {
            WidgetNode::Window(window) => descendant(&window.children, target),
            WidgetNode::Dialog(dialog) => descendant(&dialog.window.children, target),
            WidgetNode::TimedDialog(dialog) => descendant(&dialog.dialog.window.children, target),
            WidgetNode::BorderBox(layout) => descendant(&layout.children, target),
            WidgetNode::ScrollArea(area) => descendant(&area.children, target),
            WidgetNode::Tab(tab) => tab
                .pages
                .iter()
                .find_map(|page| descendant(&page.children, target)),
            _ => None,
        };
        if nested.is_some() {
            return nested;
        }
    }
    None
}

fn find_button_label(children: &[WidgetNode], command: CommandId) -> Option<&str> {
    for child in children {
        if let WidgetNode::Button(button) = child
            && button.command() == command
        {
            return Some(button.label());
        }
        let nested = match child {
            WidgetNode::Window(window) => find_button_label(&window.children, command),
            WidgetNode::Dialog(dialog) => find_button_label(&dialog.window.children, command),
            WidgetNode::TimedDialog(dialog) => {
                find_button_label(&dialog.dialog.window.children, command)
            }
            WidgetNode::BorderBox(layout) => find_button_label(&layout.children, command),
            WidgetNode::ScrollArea(area) => find_button_label(&area.children, command),
            WidgetNode::Tab(tab) => tab
                .pages
                .iter()
                .find_map(|page| find_button_label(&page.children, command)),
            _ => None,
        };
        if nested.is_some() {
            return nested;
        }
    }
    None
}

fn button_label(children: &[WidgetNode], command: CommandId) -> &str {
    find_button_label(children, command).expect("button")
}

#[derive(Debug, Clone)]
struct WholeLineHighlighter {
    scope: Option<&'static str>,
    role: SyntaxRole,
    accent: SyntaxAccent,
}

impl SyntaxHighlighter for WholeLineHighlighter {
    fn tokenize_line(
        &self,
        line: &str,
        _line_index: usize,
        _start_state: &SyntaxState,
    ) -> SyntaxLineTokens {
        let mut span = SyntaxTokenSpan::new(0, line.chars().count())
            .role(self.role)
            .accent(self.accent);
        if let Some(scope) = self.scope {
            span = span.scope(scope);
        }
        SyntaxLineTokens::normal(vec![span])
    }
}

#[derive(Debug, Clone)]
struct CommaHighlighter;

impl SyntaxHighlighter for CommaHighlighter {
    fn tokenize_line(
        &self,
        line: &str,
        _line_index: usize,
        _start_state: &SyntaxState,
    ) -> SyntaxLineTokens {
        let spans = line
            .chars()
            .enumerate()
            .filter(|(_, ch)| *ch == ',')
            .map(|(index, _)| {
                SyntaxTokenSpan::new(index, index + 1)
                    .scope("csv.delimiter.comma")
                    .role(SyntaxRole::Delimiter)
                    .accent(SyntaxAccent::Gray)
            })
            .collect();
        SyntaxLineTokens::normal(spans)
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
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 12, 5)).with_child(
        Label::with_bounds(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Hello"),
    );

    root.push_child(window);
    let surface = root.render();

    assert_eq!(surface.get(1, 1).unwrap().symbol, "╔");
    assert_eq!(surface.get(12, 1).unwrap().symbol, "╗");
    assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
    assert_eq!(surface.get(4, 1).unwrap().symbol, "▪");
    assert_eq!(surface.get(3, 3).unwrap().symbol, "H");
    assert_eq!(surface.get(7, 3).unwrap().symbol, "o");
}

#[test]
fn help_context_builder_alias_matches_retained_help_ctx_builder() {
    let button = Button::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), "OK", CommandId::OK)
        .with_help_context(42);
    let action = CommandAction::new("Open", CommandId::new(70)).with_help_context(43);

    assert_eq!(button.help_ctx(), 42);
    assert_eq!(action.help_ctx(), 43);
}

#[test]
fn border_box_draws_double_and_single_frames() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    root.push_child(BorderBox::new(
        WidgetId::new(1),
        Rect::new(1, 1, 8, 4),
        BorderBoxBorder::DoubleBorder,
    ));
    root.push_child(BorderBox::new(
        WidgetId::new(2),
        Rect::new(12, 1, 8, 4),
        BorderBoxBorder::SingleBorder,
    ));

    let surface = root.render();

    assert_eq!(surface.get(1, 1).unwrap().symbol, "╔");
    assert_eq!(surface.get(8, 1).unwrap().symbol, "╗");
    assert_eq!(surface.get(1, 4).unwrap().symbol, "╚");
    assert_eq!(surface.get(8, 4).unwrap().symbol, "╝");
    assert_eq!(surface.get(12, 1).unwrap().symbol, "┌");
    assert_eq!(surface.get(19, 1).unwrap().symbol, "┐");
    assert_eq!(surface.get(12, 4).unwrap().symbol, "└");
    assert_eq!(surface.get(19, 4).unwrap().symbol, "┘");
}

#[test]
fn border_box_collapses_to_lines() {
    let mut root = Root::new(Rect::new(0, 0, 12, 8));
    root.push_child(BorderBox::new(
        WidgetId::new(1),
        Rect::new(1, 1, 5, 1),
        BorderBoxBorder::DoubleBorder,
    ));
    root.push_child(BorderBox::new(
        WidgetId::new(2),
        Rect::new(8, 1, 1, 4),
        BorderBoxBorder::SingleBorder,
    ));
    root.push_child(BorderBox::new(
        WidgetId::new(3),
        Rect::new(1, 5, 1, 1),
        BorderBoxBorder::DoubleBorder,
    ));

    let surface = root.render();

    for x in 1..6 {
        assert_eq!(surface.get(x, 1).unwrap().symbol, "═");
    }
    for y in 1..5 {
        assert_eq!(surface.get(8, y).unwrap().symbol, "│");
    }
    assert_eq!(surface.get(1, 5).unwrap().symbol, "═");
}

#[test]
fn border_box_children_use_client_coordinates() {
    let mut root = Root::new(Rect::new(0, 0, 16, 8));
    root.push_child(
        BorderBox::new(
            WidgetId::new(1),
            Rect::new(2, 1, 10, 5),
            BorderBoxBorder::SingleBorder,
        )
        .with_child(StaticText::with_bounds(
            WidgetId::new(2),
            Rect::new(0, 0, 4, 1),
            "Body",
        )),
    );

    let surface = root.render();

    assert_eq!(surface.get(2, 1).unwrap().symbol, "┌");
    assert_eq!(surface.get(3, 2).unwrap().symbol, "B");
    assert_eq!(surface.get(6, 2).unwrap().symbol, "y");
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
fn root_surfaces_carry_the_active_theme_console_color_table() {
    let mut root = Root::new(Rect::new(0, 0, 3, 1));
    assert_eq!(root.render().color_table_16(), None);

    let dark = Theme::dark();
    root.set_theme(dark);
    root.render_cached_with(|surface| {
        assert_eq!(surface.color_table_16(), dark.color_table_16);
    });

    root.set_theme(Theme::classic());
    root.render_cached_with(|surface| {
        assert_eq!(surface.color_table_16(), None);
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
    root.push_child(Window::new(
        WidgetId::new(1),
        "Move",
        Rect::new(1, 1, 10, 4),
    ));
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
fn cached_root_surface_damage_matches_full_render_after_window_close() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    root.push_child(Window::new(
        WidgetId::new(1),
        "Close",
        Rect::new(1, 1, 10, 4),
    ));
    root.render_cached_with(|_| {});

    let command = root.handle_event(&Event::Command(CommandId::CLOSE));

    assert_eq!(command, None);
    assert!(root.children.is_empty());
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
    root.push_child(Window::new(
        WidgetId::new(1),
        "Move",
        Rect::new(1, 1, 10, 4),
    ));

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
fn cached_root_surface_damages_only_focused_controls_within_same_top_level() {
    let mut root = Root::new(Rect::new(0, 0, 32, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Fields", Rect::new(1, 1, 24, 8))
            .with_child(InputLine::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 2, 8, 1),
                8,
            ))
            .with_child(InputLine::with_bounds(
                WidgetId::new(3),
                Rect::new(2, 4, 8, 1),
                8,
            )),
    );
    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    root.render_cached_with(|_| {});

    root.set_focus(WidgetId::new(3));

    let mut metrics = RootRenderCacheMetrics::default();
    root.render_cached_with_observer(|_| {}, |observed| metrics = observed);
    assert_eq!(
        metrics,
        RootRenderCacheMetrics {
            rebuilt: false,
            damage_regions: 2,
            damage_cells: 16,
        }
    );
    let full = root.render();
    root.render_cached_with(|cached| assert_eq!(cached, &full));
}

#[test]
fn cached_focus_damage_repaints_in_band_monochrome_button_markers() {
    let first = WidgetId::new(10);
    let second = WidgetId::new(11);
    let first_command = CommandId::new(10);
    let second_command = CommandId::new(11);
    let mut root = Root::new(Rect::new(0, 0, 28, 12));
    root.set_theme(Theme::monochrome());
    root.set_commands([first_command, second_command]);
    root.push_child(
        Window::new(WidgetId::new(1), "Buttons", Rect::new(1, 1, 22, 9))
            .with_child(Button::with_bounds(
                first,
                Rect::new(3, 2, 10, 1),
                "~F~irst",
                first_command,
            ))
            .with_child(Button::with_bounds(
                second,
                Rect::new(3, 4, 10, 1),
                "~S~econd",
                second_command,
            )),
    );
    root.set_focus(first);
    root.render_cached_with(|surface| {
        assert_eq!(surface.get(4, 4).unwrap().symbol, " ");
        assert_eq!(surface.get(5, 4).unwrap().symbol, "»");
        assert_eq!(surface.get(14, 4).unwrap().symbol, "«");
        assert_eq!(surface.get(15, 4).unwrap().symbol, " ");
    });

    root.set_focus(second);

    let mut metrics = RootRenderCacheMetrics::default();
    root.render_cached_with_observer(
        |surface| {
            assert_eq!(surface.get(4, 4).unwrap().symbol, " ");
            assert_eq!(surface.get(5, 4).unwrap().symbol, "[");
            assert_eq!(surface.get(14, 4).unwrap().symbol, "]");
            assert_eq!(surface.get(15, 4).unwrap().symbol, " ");
            assert_eq!(surface.get(4, 6).unwrap().symbol, " ");
            assert_eq!(surface.get(5, 6).unwrap().symbol, "»");
            assert_eq!(surface.get(14, 6).unwrap().symbol, "«");
            assert_eq!(surface.get(15, 6).unwrap().symbol, " ");
        },
        |observed| metrics = observed,
    );
    assert_eq!(
        metrics,
        RootRenderCacheMetrics {
            rebuilt: false,
            damage_regions: 2,
            damage_cells: 22,
        }
    );
    let full = root.render();
    root.render_cached_with(|cached| assert_eq!(cached, &full));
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
fn render_damage_merges_many_isolated_regions() {
    let damage = Root::coalesced_render_damage(
        (0..=Root::MAX_RENDER_DAMAGE_REGIONS)
            .map(|index| Rect::new((index * 2) as i32, 0, 1, 1))
            .collect(),
    );

    assert_eq!(damage, vec![Rect::new(0, 0, 33, 1)]);
}

#[test]
fn clips_child_text_to_window_and_root_bounds() {
    let mut root = Root::new(Rect::new(0, 0, 8, 4));
    let window = Window::new(WidgetId::new(1), "T", Rect::new(0, 0, 8, 4)).with_child(
        Label::with_bounds(WidgetId::new(2), Rect::new(4, 1, 6, 1), "abcdef"),
    );

    root.push_child(window);
    let surface = root.render();

    assert_eq!(surface.get(5, 2).unwrap().symbol, "a");
    assert_eq!(surface.get(6, 2).unwrap().symbol, "b");
    assert_eq!(surface.get(7, 2).unwrap().symbol, "║");
}

#[test]
fn window_fills_client_area_before_drawing_children() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 12, 5));

    root.push_child(window);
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
        ScrollArea::with_bounds(WidgetId::new(1), Rect::new(1, 1, 8, 3)).with_child(
            StaticText::with_bounds(WidgetId::new(2), Rect::new(0, 4, 5, 1), "Below"),
        ),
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
        ScrollArea::with_bounds(WidgetId::new(1), Rect::new(1, 1, 6, 3)).with_child(
            StaticText::with_bounds(WidgetId::new(2), Rect::new(7, 0, 5, 1), "Right"),
        ),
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
fn scroll_area_self_focus_and_keyboard_scrolling_clamp_to_child_extent() {
    let mut scroll_area = ScrollArea::with_bounds(WidgetId::new(1), Rect::new(2, 3, 4, 3))
        .with_help_ctx(77)
        .with_child(StaticText::with_bounds(
            WidgetId::new(2),
            Rect::new(7, 5, 5, 1),
            "Far away",
        ));
    let clip = Rect::new(0, 0, 30, 20);

    assert_eq!(scroll_area.help_ctx(), 77);
    assert_eq!(scroll_area.first_focusable(), Some(WidgetId::new(1)));
    assert_eq!(scroll_area.scrollbar_visibility(), (true, true));

    assert!(scroll_area.scroll_to(99, 99));
    assert_eq!(
        scroll_area.child_origin_and_clip(Point::new(0, 0), clip),
        Some((Point::new(-7, -1), Rect::new(2, 3, 3, 2)))
    );

    let home = scroll_area.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Home,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(home.is_handled());
    assert_eq!(
        scroll_area.child_origin_and_clip(Point::new(0, 0), clip),
        Some((Point::new(2, 3), Rect::new(2, 3, 3, 2)))
    );

    let end = scroll_area.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(end.is_handled());
    assert_eq!(
        scroll_area.child_origin_and_clip(Point::new(0, 0), clip),
        Some((Point::new(-7, -1), Rect::new(2, 3, 3, 2)))
    );
}

#[test]
fn scroll_area_routes_mouse_wheel_and_child_hit_testing_through_viewport() {
    let mut scroll_area = ScrollArea::with_bounds(WidgetId::new(1), Rect::new(1, 1, 5, 4))
        .with_child(Button::with_bounds(
            WidgetId::new(2),
            Rect::new(0, 4, 4, 1),
            "~O~k",
            CommandId::new(42),
        ));
    let clip = Rect::new(0, 0, 20, 10);

    assert_eq!(
        scroll_area.focus_target_at(Point::new(1, 1), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );

    let result = scroll_area.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::ScrollDown {
            position: Point::new(2, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(result.is_handled());

    assert_eq!(
        scroll_area.hit_test(Point::new(1, 4), Point::new(0, 0), clip),
        Some(WidgetId::new(2))
    );
    assert_eq!(
        scroll_area.focus_target_at(Point::new(1, 4), Point::new(0, 0), clip),
        Some(WidgetId::new(2))
    );
    assert_eq!(
        scroll_area.command_for(WidgetId::new(2)),
        Some(CommandId::new(42))
    );
}

#[test]
fn scroll_area_empty_and_clipped_paths_ignore_outside_targets() {
    let mut scroll_area = ScrollArea::with_bounds(WidgetId::new(1), Rect::new(5, 5, 4, 3));
    let clip = Rect::new(0, 0, 4, 3);

    assert_eq!(
        scroll_area.child_origin_and_clip(Point::new(0, 0), clip),
        None
    );
    assert_eq!(
        scroll_area.hit_test(Point::new(5, 5), Point::new(0, 0), clip),
        None
    );
    assert_eq!(
        scroll_area.focus_target_at(Point::new(5, 5), Point::new(0, 0), clip),
        None
    );
    assert_eq!(
        scroll_area.route_mouse_event_to(
            WidgetId::new(1),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(5, 5),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );
    assert_eq!(
        scroll_area.route_event_to(
            WidgetId::new(99),
            &Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );

    let mut focusable = Vec::new();
    scroll_area.collect_focusable_ids(&mut focusable);
    assert_eq!(focusable, vec![WidgetId::new(1)]);
    assert_eq!(
        scroll_area.help_ctx_for(WidgetId::new(1)),
        Some(NO_HELP_CONTEXT)
    );
    assert_eq!(scroll_area.help_ctx_for(WidgetId::new(99)), None);
}

#[test]
fn scroll_area_delegates_button_metadata_and_keeps_self_commands_ignored() {
    let ok_id = WidgetId::new(2);
    let cancel_id = WidgetId::new(3);
    let mut scroll_area = ScrollArea::with_bounds(WidgetId::new(1), Rect::new(0, 0, 16, 4))
        .with_child(
            Button::with_bounds(ok_id, Rect::new(0, 0, 6, 1), "~O~k", CommandId::OK)
                .default()
                .with_help_ctx(22),
        )
        .with_child(
            Button::with_bounds(
                cancel_id,
                Rect::new(0, 1, 8, 1),
                "~C~ancel",
                CommandId::CANCEL,
            )
            .cancel(),
        );

    assert!(scroll_area.contains_id(ok_id));
    assert!(!scroll_area.contains_id(WidgetId::new(99)));
    assert_eq!(
        scroll_area.find_button_by_role(ButtonRole::Default),
        Some(ok_id)
    );
    assert_eq!(scroll_area.role_for(cancel_id), Some(ButtonRole::Cancel));
    assert_eq!(scroll_area.command_for(ok_id), Some(CommandId::OK));
    assert_eq!(scroll_area.help_ctx_for(ok_id), Some(22));
    let node: WidgetNode = scroll_area.clone().into();
    assert_eq!(
        node.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(ok_id)
    );
    assert_eq!(
        node.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                shift: true,
                ..Modifiers::default()
            },
        }),
        None
    );

    let mut ids = Vec::new();
    scroll_area.collect_focusable_ids(&mut ids);
    assert_eq!(ids, vec![ok_id, cancel_id]);

    let mut clipboard = Some("clip".to_string());
    assert_eq!(
        scroll_area.route_command_to(WidgetId::new(1), CommandId::OK, &mut clipboard),
        EventResult::ignored()
    );
    assert_eq!(
        scroll_area.route_command_to(WidgetId::new(99), CommandId::OK, &mut clipboard),
        EventResult::ignored()
    );
    assert_eq!(
        scroll_area.command_enabled_for(ok_id, CommandId::OK, true),
        None
    );
    assert_eq!(clipboard.as_deref(), Some("clip"));
}

#[test]
fn scroll_area_delegates_invalid_feedback_and_cursor_through_scrolled_viewport() {
    let input_id = WidgetId::new(2);
    let mut scroll_area = ScrollArea::with_bounds(WidgetId::new(1), Rect::new(2, 2, 8, 3))
        .with_child(
            InputLine::with_bounds(input_id, Rect::new(0, 3, 6, 1), 8)
                .with_text("")
                .with_validator(require_non_empty),
        );
    let clip = Rect::new(0, 0, 20, 10);

    assert_eq!(scroll_area.first_focusable(), Some(input_id));
    assert_eq!(scroll_area.first_invalid(), Some(input_id));
    let feedback = scroll_area
        .feedback_for(input_id)
        .expect("invalid child should surface feedback through scroll area");
    assert_eq!(feedback.source(), Some(input_id));
    assert_eq!(scroll_area.feedback_for(WidgetId::new(99)), None);
    assert_eq!(
        scroll_area.text_cursor_position(Point::new(0, 0), clip, Some(WidgetId::new(1))),
        None
    );

    assert!(scroll_area.scroll_to(0, 2));
    assert_eq!(
        scroll_area.text_cursor_position(Point::new(0, 0), clip, Some(input_id)),
        Some(Point::new(3, 4))
    );
    assert_eq!(
        scroll_area.hit_test(Point::new(3, 4), Point::new(0, 0), clip),
        Some(input_id)
    );
    assert_eq!(
        scroll_area.focus_target_at(Point::new(3, 4), Point::new(0, 0), clip),
        Some(input_id)
    );

    scroll_area.apply_focus_change(None, Some(input_id));
    let mut surface = Surface::new(Size::new(20, 10));
    scroll_area.draw(
        &mut surface,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        Some(input_id),
    );
    assert_eq!(surface.get(3, 4).unwrap().symbol, " ");
}

#[test]
fn mouse_dragging_window_stops_at_all_desktop_edges() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(10, 3, 16, 5));

    root.push_child(window);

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

    root.push_child(first);
    root.push_child(second);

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
    root.push_child(window);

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
        .with_child(Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "One",
            CommandId::new(10),
        ))
        .with_child(Button::with_bounds(
            WidgetId::new(3),
            Rect::new(1, 2, 6, 1),
            "Two",
            CommandId::new(120),
        ));

    root.push_child(window);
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
            Editor::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 3), "").with_help_ctx(10),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(2, 5, 8, 2),
                "OK",
                CommandId::new(10),
            )
            .default(),
        );

    root.push_child(dialog);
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
            Editor::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 3), "").with_help_ctx(10),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(2, 5, 8, 2),
                "OK",
                CommandId::new(10),
            )
            .default(),
        );
    let secondary = Window::new(WidgetId::new(10), "Secondary", Rect::new(30, 2, 18, 6))
        .with_child(Button::with_bounds(
            WidgetId::new(11),
            Rect::new(1, 1, 8, 2),
            "Other",
            CommandId::new(11),
        ));

    root.push_child(dialog);
    root.push_child(secondary);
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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    )
    .with_tab_input(EditorTabInput::Spaces(4));
    root.push_child(edit_window);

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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window);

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
fn root_text_helpers_read_and_update_edit_window_buffers() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let window_id = WidgetId::new(1);
    let editor_id = WidgetId::new(2);
    root.push_child(EditWindow::with_bounds(
        window_id,
        "demo.fvui",
        Rect::new(1, 1, 24, 8),
        "initial",
    ));

    assert_eq!(
        root.input_line_text_value(window_id).as_deref(),
        Some("initial")
    );
    assert_eq!(
        root.input_line_text_value(editor_id).as_deref(),
        Some("initial")
    );
    assert!(root.set_input_line_text_value(window_id, "through window"));
    assert_eq!(
        root.input_line_text_value(editor_id).as_deref(),
        Some("through window")
    );
    assert!(root.set_input_line_text_value(editor_id, "through editor"));
    assert_eq!(
        root.input_line_text_value(window_id).as_deref(),
        Some("through editor")
    );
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
fn command_palette_options_and_key_labels_cover_public_modes() {
    let defaults = CommandPaletteOptions::new();
    assert!(defaults.include_menu());
    assert!(defaults.include_status_line());
    assert!(!defaults.include_static_disabled());
    assert!(!defaults.show_full_command_path());
    assert!(!defaults.show_hotkeys());

    let menu_only = CommandPaletteOptions::menu_only()
        .with_full_command_path(true)
        .with_hotkeys(true);
    assert!(menu_only.include_menu());
    assert!(!menu_only.include_status_line());
    assert!(menu_only.show_full_command_path());
    assert!(menu_only.show_hotkeys());

    let status_only = CommandPaletteOptions::status_line_only()
        .with_static_disabled(true)
        .with_menu(true)
        .with_status_line(false);
    assert!(status_only.include_menu());
    assert!(!status_only.include_status_line());
    assert!(status_only.include_static_disabled());

    let shifted_char = KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: Modifiers {
            control: true,
            alt: true,
            shift: true,
        },
    };
    assert_eq!(
        super::actions::command_palette_key_label(shifted_char),
        "Ctrl+Alt+Shift+Q"
    );
    assert_eq!(
        super::actions::command_palette_key_label(KeyEvent {
            code: KeyCode::BackTab,
            modifiers: Modifiers {
                control: true,
                alt: true,
                shift: true,
            },
        }),
        "Shift+Tab"
    );

    let labels = [
        (KeyCode::Escape, "Esc"),
        (KeyCode::Enter, "Enter"),
        (KeyCode::Tab, "Tab"),
        (KeyCode::Backspace, "Backspace"),
        (KeyCode::Up, "Up"),
        (KeyCode::Down, "Down"),
        (KeyCode::Left, "Left"),
        (KeyCode::Right, "Right"),
        (KeyCode::Home, "Home"),
        (KeyCode::End, "End"),
        (KeyCode::PageUp, "PgUp"),
        (KeyCode::PageDown, "PgDn"),
        (KeyCode::Insert, "Ins"),
        (KeyCode::Delete, "Del"),
        (KeyCode::Function(12), "F12"),
    ];
    for (code, label) in labels {
        assert_eq!(
            super::actions::command_palette_key_label(KeyEvent {
                code,
                modifiers: Modifiers::default(),
            }),
            label
        );
    }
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
fn action_registry_merges_duplicate_action_metadata() {
    let command = CommandId::new(734);
    let key = KeyEvent {
        code: KeyCode::Function(4),
        modifiers: Modifiers::default(),
    };
    let mut registry = ActionRegistry::new();
    assert!(registry.is_empty());

    registry.add_action(
        CommandAction::new("~O~pen", command)
            .with_full_label("Primary ~O~pen")
            .with_keyword("existing")
            .disabled(),
    );
    registry.add_action(
        CommandAction::new("Ignored", command)
            .with_menu_path(["~F~ile", "~R~ecent"])
            .with_status_label("~O~pen")
            .with_hotkey("F4", key)
            .with_hotkey_label("")
            .with_status_hint("Open recent file")
            .with_help_ctx(240)
            .with_keywords(["existing", "recent"])
            .with_enabled(true)
            .interrupts_modal(),
    );

    assert_eq!(registry.actions().len(), 1);
    assert!(!registry.is_empty());
    let action = registry.action(command).expect("action should merge");
    assert_eq!(action.command(), command);
    assert_eq!(action.label(), "~O~pen");
    assert_eq!(action.full_label(), Some("Primary Open"));
    assert_eq!(action.status_label(), Some("~O~pen"));
    assert_eq!(action.menu_path().len(), 2);
    assert_eq!(action.menu_path()[0].text(), "~F~ile");
    assert_eq!(action.menu_path()[0].help_ctx(), NO_HELP_CONTEXT);
    assert_eq!(action.hotkey(), Some(key));
    assert_eq!(action.hotkey_label(), Some("F4"));
    assert_eq!(
        action.status_hint().map(|hint| hint.as_ref()),
        Some("Open recent file")
    );
    assert_eq!(action.help_ctx(), 240);
    assert_eq!(
        action.keywords(),
        &["existing".to_string(), "recent".to_string()]
    );
    assert!(action.enabled());
    assert_eq!(
        action.modal_shortcut_policy(),
        ModalShortcutPolicy::Interrupt
    );

    let entry = action.command_palette_entry();
    assert_eq!(entry.label(), "Open");
    assert_eq!(entry.full_label(), Some("Primary Open"));
    assert_eq!(entry.hotkey_label(), Some("F4"));
}

#[test]
fn action_registry_filters_runtime_hotkeys_by_modal_policy_and_enablement() {
    let blocked = CommandId::new(735);
    let interrupt = CommandId::new(736);
    let disabled = CommandId::new(737);
    let blocked_key = KeyEvent::alt('b');
    let interrupt_key = KeyEvent::alt('i');
    let disabled_key = KeyEvent::alt('d');
    let registry = ActionRegistry::new()
        .with_action(CommandAction::new("Blocked", blocked).with_hotkey("Alt+B", blocked_key))
        .with_action(
            CommandAction::new("Interrupt", interrupt)
                .with_hotkey("Alt+I", interrupt_key)
                .with_modal_shortcut_policy(ModalShortcutPolicy::Interrupt),
        )
        .with_action(
            CommandAction::new("Disabled", disabled)
                .with_hotkey("Alt+D", disabled_key)
                .interrupts_modal()
                .disabled(),
        );

    assert_eq!(
        registry
            .action(blocked)
            .expect("blocked action exists")
            .modal_shortcut_policy(),
        ModalShortcutPolicy::Blocked
    );
    assert_eq!(
        registry.command_for_hotkey(blocked_key, false),
        Some(blocked)
    );
    assert_eq!(registry.command_for_hotkey(blocked_key, true), None);
    assert_eq!(
        registry.command_for_hotkey(interrupt_key, true),
        Some(interrupt)
    );
    assert_eq!(registry.command_for_hotkey(disabled_key, false), None);
    assert!(registry.is_enabled_modal_interrupt_command(interrupt));
    assert!(!registry.is_enabled_modal_interrupt_command(blocked));
    assert!(!registry.is_enabled_modal_interrupt_command(disabled));
}

#[test]
fn command_palette_entry_push_merges_duplicate_command_metadata() {
    let command = CommandId::new(739);
    let mut entries = Vec::new();
    let mut seen = std::collections::BTreeMap::new();

    super::actions::push_command_palette_entry(
        &mut entries,
        &mut seen,
        CommandPaletteEntry::new("Open", command).with_keywords(["file"]),
    );
    super::actions::push_command_palette_entry(
        &mut entries,
        &mut seen,
        CommandPaletteEntry::new("Open duplicate", command)
            .with_full_label("File / Open")
            .with_hotkey_label("F3")
            .with_keywords(["file", "load"]),
    );

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].label(), "Open");
    assert_eq!(entries[0].full_label(), Some("File / Open"));
    assert_eq!(entries[0].hotkey_label(), Some("F3"));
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
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 5, 1),
            "Run",
            CommandId::new(42),
        ),
    );

    root.push_child(window);
    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CommandId::new(42)));
}

#[test]
fn input_line_accepts_text_and_editing_keys() {
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 6, 1), 6);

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
    let mut input = FilterInput::with_bounds(WidgetId::new(1), Rect::new(0, 0, 10, 1), 10);

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "a");
    assert_eq!(result.command_id(), Some(CommandId::FILTER_CHANGED));
    assert_eq!(result.focus(), Some(WidgetId::new(1)));
}

#[test]
fn filter_input_clears_on_escape_and_emits_change_command() {
    let mut input =
        FilterInput::with_bounds(WidgetId::new(1), Rect::new(0, 0, 10, 1), 10).with_text("query");

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(input.text(), "");
    assert_eq!(result.command_id(), Some(CommandId::FILTER_CHANGED));
    assert_eq!(result.focus(), Some(WidgetId::new(1)));
}

#[test]
fn filter_input_custom_change_command_and_escape_mode_are_configurable() {
    let command = CommandId::new(716);
    let mut input = FilterInput::with_bounds(WidgetId::new(1), Rect::new(2, 3, 10, 1), 10)
        .with_help_ctx(88)
        .with_change_command(command)
        .with_clear_on_escape(false)
        .with_text("query");

    assert_eq!(input.id(), WidgetId::new(1));
    assert_eq!(input.bounds(), Rect::new(2, 3, 10, 1));
    assert_eq!(input.help_ctx(), 88);
    assert_eq!(input.change_command(), command);

    let escape = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(escape, EventResult::ignored());
    assert_eq!(input.text(), "query");

    let typed = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(typed.command_id(), Some(command));
    assert_eq!(typed.focus(), Some(WidgetId::new(1)));
    assert_eq!(input.text(), "!");

    assert_eq!(
        input.route_event_to(
            WidgetId::new(999),
            &Event::Key(KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );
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
fn command_palette_hit_testing_and_focus_targets_cover_dialog_controls() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [
            CommandPaletteEntry::new("Open", CommandId::new(70)),
            CommandPaletteEntry::new("Close", CommandId::new(71)),
        ],
    );
    palette.window.locate(Rect::new(2, 2, 60, 20));
    let clip = Rect::new(0, 0, 80, 30);

    assert_eq!(
        palette.hit_test(Point::new(4, 5), Point::new(0, 0), clip),
        Some(palette.filter.id())
    );
    assert_eq!(
        palette.focus_target_at(Point::new(4, 8), Point::new(0, 0), clip),
        Some(palette.list.id())
    );
    assert_eq!(
        palette.hit_test(Point::new(4, 18), Point::new(0, 0), clip),
        Some(palette.display_options.id())
    );
    assert_eq!(
        palette.focus_target_at(Point::new(50, 5), Point::new(0, 0), clip),
        Some(palette.buttons[0].id())
    );
    assert_eq!(
        palette.focus_target_at(Point::new(30, 21), Point::new(0, 0), clip),
        Some(palette.id())
    );
}

#[test]
fn command_palette_shell_helpers_cover_focus_help_and_pointer_lifecycle() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [CommandPaletteEntry::new("Open", CommandId::new(70))],
    )
    .with_title("Commands")
    .with_help_ctx(321)
    .with_palette_family(PaletteFamily::Secondary);
    palette.window.locate(Rect::new(2, 2, 60, 20));
    let clip = Rect::new(0, 0, 80, 30);

    assert_eq!(palette.id(), WidgetId::new(1));
    assert_eq!(palette.title(), "Commands");
    assert_eq!(palette.bounds(), Rect::new(2, 2, 60, 20));
    assert_eq!(palette.help_ctx(), 321);
    assert_eq!(palette.first_focusable(), Some(palette.filter.id()));
    assert_eq!(palette.help_ctx_for(palette.filter.id()), Some(321));
    assert_eq!(palette.help_ctx_for(WidgetId::new(999)), None);
    assert_eq!(palette.feedback_for(palette.filter.id()), None);
    assert_eq!(
        palette.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        palette.find_button_by_role(ButtonRole::Default)
    );

    let mut focusable = Vec::new();
    palette.collect_focusable_ids(&mut focusable);
    assert_eq!(
        focusable,
        vec![
            palette.filter.id(),
            palette.list.id(),
            palette.display_options.id(),
            palette.buttons[0].id(),
            palette.buttons[1].id(),
        ]
    );

    palette.apply_focus_change(None, Some(palette.filter.id()));
    assert!(
        palette
            .text_cursor_position(Point::new(0, 0), clip, Some(palette.filter.id()))
            .is_some()
    );
    palette.apply_focus_change(Some(palette.filter.id()), None);
    assert_eq!(
        palette.text_cursor_position(Point::new(0, 0), clip, None),
        None
    );

    assert!(!palette.cancel_pointer_interaction(palette.id()));
    assert!(!palette.cancel_pointer_interaction(palette.filter.id()));
    assert!(!palette.cancel_pointer_interaction(WidgetId::new(999)));
    assert_eq!(
        palette.route_event_to(
            WidgetId::new(999),
            &Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(
        palette.route_mouse_event_to(
            palette.id(),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(2, 2),
            },
            Point::new(0, 0),
            Rect::new(70, 20, 5, 5),
        ),
        EventResult::ignored()
    );

    palette.recenter_within(Rect::new(0, 0, 100, 40));
    assert_eq!(palette.bounds().origin, Point::new(20, 10));
}

#[test]
fn command_palette_mouse_toggles_display_options_and_close_frame_cancels() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [CommandPaletteEntry::new("Tile", CommandId::new(70)).with_full_label("Window / Tile")],
    );
    palette.window.locate(Rect::new(2, 2, 60, 20));
    let clip = Rect::new(0, 0, 80, 30);
    let full_path_checkbox = Point::new(4, 18);

    assert_eq!(
        palette.route_mouse_event_to(
            palette.display_options.id(),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: full_path_checkbox,
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::handled()
    );
    let result = palette.route_mouse_event_to(
        palette.display_options.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: full_path_checkbox,
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(result.command_id(), None);
    assert_eq!(result.focus(), Some(palette.display_options.id()));
    assert!(palette.display_options.is_checked(0));
    assert_eq!(palette.list.items, vec!["Window / Tile".to_string()]);
    assert!(palette.cancel_pointer_interaction(palette.display_options.id()));

    let close_button = Point::new(4, 2);
    assert!(
        palette
            .route_mouse_event_to(
                palette.id(),
                MouseEvent::Down {
                    button: MouseButton::Left,
                    position: close_button,
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert_eq!(
        palette.route_mouse_event_to(
            palette.id(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position: close_button,
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::command(CommandId::CANCEL)
    );
}

#[test]
fn command_palette_escape_enter_hotkeys_and_button_commands_are_modal() {
    let mut palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [CommandPaletteEntry::new("Open", CommandId::new(70))],
    );

    assert_eq!(
        palette.route_event_to(
            palette.filter.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::command(CommandId::CANCEL)
    );
    assert_eq!(
        palette.route_event_to(
            palette.filter.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::command(CommandId::OK)
    );
    assert_eq!(
        palette.route_event_to(
            palette.filter.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Char('o'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            }),
        ),
        EventResult::command(CommandId::OK)
    );

    let ok_button = palette.find_button_by_role(ButtonRole::Default).unwrap();
    assert_eq!(
        palette.route_command_to(ok_button, CommandId::OK, &mut None),
        EventResult::command(CommandId::OK)
    );
    assert_eq!(
        palette.command_enabled_for(ok_button, CommandId::OK, false),
        Some(true)
    );

    let empty_palette = CommandPalette::new(WidgetId::new(20), "Empty", Vec::new());
    let empty_ok = empty_palette
        .find_button_by_role(ButtonRole::Default)
        .unwrap();
    assert_eq!(
        empty_palette.command_enabled_for(empty_ok, CommandId::OK, false),
        Some(false)
    );
}

#[test]
fn command_palette_entry_merges_only_missing_metadata_and_unique_keywords() {
    let mut entry = CommandPaletteEntry::new("Open", CommandId::new(70))
        .with_full_label("File / Open")
        .with_keywords(["file", "open"]);

    entry.merge_missing_metadata(
        CommandPaletteEntry::new("Open", CommandId::new(70))
            .with_full_label("Ignored / Open")
            .with_hotkey_label("Ctrl+O")
            .with_keywords(["open", "load"]),
    );

    assert_eq!(entry.full_label(), Some("File / Open"));
    assert_eq!(entry.hotkey_label(), Some("Ctrl+O"));
    let palette =
        CommandPalette::new(WidgetId::new(1), "Palette", [entry]).with_filter_text("load");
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
fn synced_dispatch_refreshes_dialog_button_state_after_consumed_event() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [CommandPaletteEntry::new("Open", CommandId::new(70))],
    ));
    let ok_id = root.children[0]
        .find_button_by_role(ButtonRole::Default)
        .expect("command palette has an OK button");

    let ok_disabled = |root: &Root| match &root.children[0] {
        WidgetNode::CommandPalette(palette) => palette
            .buttons
            .iter()
            .find(|button| button.id() == ok_id)
            .expect("OK button remains present")
            .is_disabled(),
        other => panic!("expected command palette, got {other:?}"),
    };

    assert!(!ok_disabled(&root));
    assert_eq!(
        root.dispatch_event_with_sync(&Event::Key(KeyEvent::char('z'))),
        EventDispatch::Consumed(None)
    );
    assert!(ok_disabled(&root));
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
fn command_palette_captions_preserve_display_option_state() {
    let palette = CommandPalette::new(
        WidgetId::new(1),
        "Palette",
        [CommandPaletteEntry::new("Tile", CommandId::new(70))
            .with_full_label("Window / Tile")
            .with_hotkey_label("Alt+T")],
    )
    .with_full_command_path(true)
    .with_hotkeys(true)
    .with_captions(
        CommandPaletteCaptions::default()
            .with_filter("Search")
            .with_commands("Matches")
            .with_display_options("View")
            .with_full_command_path("Full path")
            .with_show_hotkeys("Keys")
            .with_open("Run")
            .with_cancel("Dismiss"),
    );

    assert_eq!(palette.captions.filter, "Search");
    assert_eq!(palette.captions.commands, "Matches");
    assert_eq!(palette.captions.display_options, "View");
    assert_eq!(palette.display_options.item_text(0), Some("Full path"));
    assert_eq!(palette.display_options.item_text(1), Some("Keys"));
    assert!(palette.display_options.is_checked(0));
    assert!(palette.display_options.is_checked(1));
    assert_eq!(
        palette.list.items,
        vec!["Window / Tile    Alt+T".to_string()]
    );
    assert_eq!(
        palette
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::OK)
            .map(Button::label),
        Some("Run")
    );
    assert_eq!(
        palette
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::CANCEL)
            .map(Button::label),
        Some("Dismiss")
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
    root.push_child(ListDialog::new(
        WidgetId::new(1),
        "Items",
        "Items",
        Vec::<String>::new(),
        ListDialogOptions::NEW_EDIT_DELETE,
    ));

    let _ = root.handle_event(&Event::Command(CommandId::RECORD_HISTORY));

    assert!(root.is_command_enabled(CommandId::NEW));
    assert!(!root.is_command_enabled(CommandId::EDIT));
    assert!(!root.is_command_enabled(CommandId::DELETE));
    assert!(!root.is_command_enabled(CommandId::OK));
}

#[test]
fn root_command_state_uses_focused_command_palette_state() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(CommandPalette::new(WidgetId::new(1), "Palette", Vec::new()));

    let _ = root.handle_event(&Event::Command(CommandId::RECORD_HISTORY));

    assert!(!root.is_command_enabled(CommandId::OK));
    assert!(root.is_command_enabled(CommandId::CANCEL));
}

#[test]
fn focused_editor_does_not_disable_unrelated_global_commands() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(Editor::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 20, 4),
        "text",
    ));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(root.is_command_enabled(CommandId::new(900)));
    assert!(!root.is_command_enabled(CommandId::CUT));
}

#[test]
fn save_command_is_only_enabled_for_focused_file_editor() {
    let mut root = Root::new(Rect::new(0, 0, 60, 16));
    root.push_child(Editor::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 20, 4),
        "text",
    ));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(!root.is_command_enabled(CommandId::SAVE));

    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let source_path = std::env::temp_dir().join(format!("fvision_root_save_source_{unique}.txt"));
    fs::write(&source_path, b"alpha").expect("write source");

    let file_editor =
        FileEditor::from_path_with_bounds(WidgetId::new(2), Rect::new(1, 6, 20, 4), &source_path)
            .expect("load source file");
    root.push_child(file_editor);
    root.set_focus(WidgetId::new(2));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert!(root.is_command_enabled(CommandId::SAVE));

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
    root.push_child(edit_window);
    root.set_focus(body_id);

    assert_eq!(root.focused(), Some(body_id));
    assert!(root.is_command_enabled(CommandId::SAVE));
    assert!(root.is_command_enabled(CommandId::new(900)));

    let _ = fs::remove_file(source_path);
}

#[test]
fn focused_standard_dialogs_keep_unrelated_global_commands_enabled() {
    let mut cases: Vec<(&str, WidgetNode)> = vec![
        (
            "list dialog",
            ListDialog::new(
                WidgetId::new(10),
                "List",
                "Items",
                ["One", "Two"],
                ListDialogOptions::NEW_EDIT_DELETE,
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
            FileDialog::new(
                WidgetId::new(300),
                "*",
                "Open",
                "~N~ame",
                FileDialogOptions::OPEN_BUTTON,
                9,
            )
            .into(),
        ),
        (
            "change directory dialog",
            ChangeDirectoryDialog::new(WidgetId::new(400), 1).into(),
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
fn widget_node_window_shell_helpers_delegate_without_affecting_non_shells() {
    let mut window: WidgetNode = Window::new(WidgetId::new(10), "Main", Rect::new(1, 2, 20, 8))
        .with_number(7)
        .into();

    assert!(window.is_tileable_window_shell());
    assert!(window.is_visible_window_shell());
    assert_eq!(window.window_list_title(), Some("Main"));
    assert_eq!(window.window_number(), 7);

    assert!(window.hide_window_shell());
    assert!(window.is_hidden_window_shell());
    assert!(!window.is_visible_window_shell());
    assert!(!window.hide_window_shell());

    assert!(window.show_window_shell());
    window.locate_tileable_window(Rect::new(3, 4, 18, 6));
    assert_eq!(window.bounds(), Rect::new(3, 4, 18, 6));

    let mut edit_window: WidgetNode =
        EditWindow::with_bounds(WidgetId::new(11), "Edit", Rect::new(4, 5, 30, 10), "alpha")
            .with_number(8)
            .into();
    assert!(edit_window.is_tileable_window_shell());
    assert!(edit_window.is_visible_window_shell());
    assert_eq!(edit_window.window_list_title(), Some("Edit"));
    assert_eq!(edit_window.window_number(), 8);
    assert!(edit_window.hide_window_shell());
    assert!(edit_window.is_hidden_window_shell());
    assert!(edit_window.show_window_shell());
    edit_window.locate_tileable_window(Rect::new(6, 7, 24, 8));
    assert_eq!(edit_window.bounds(), Rect::new(6, 7, 24, 8));

    let mut text: WidgetNode =
        StaticText::with_bounds(WidgetId::new(20), Rect::new(0, 0, 4, 1), "Info").into();
    assert!(!text.is_dialog_shell());
    assert!(!text.is_tileable_window_shell());
    assert!(!text.is_hidden_window_shell());
    assert!(!text.hide_window_shell());
    assert!(!text.show_window_shell());
    assert_eq!(text.window_list_title(), None);
    assert_eq!(text.window_number(), 0);

    let original_bounds = text.bounds();
    text.locate_tileable_window(Rect::new(9, 9, 9, 9));
    assert_eq!(text.bounds(), original_bounds);

    let mut tab: WidgetNode = Tab::new(
        WidgetId::new(21),
        Rect::new(2, 3, 16, 6),
        vec![TabPage::new("One")],
    )
    .into();
    assert_eq!(tab.bounds(), Rect::new(2, 3, 16, 6));
    tab.apply_root_resize(Rect::new(0, 0, 80, 25));
    tab.update_desktop_bounds(Rect::new(0, 0, 80, 25));
    assert_eq!(tab.bounds(), Rect::new(2, 3, 16, 6));

    let mut scroller: WidgetNode =
        Scroller::with_bounds(WidgetId::new(22), Rect::new(3, 4, 12, 3), "scroll").into();
    assert_eq!(scroller.bounds(), Rect::new(3, 4, 12, 3));
    scroller.apply_root_resize(Rect::new(0, 0, 80, 25));
    scroller.update_desktop_bounds(Rect::new(0, 0, 80, 25));
    assert_eq!(scroller.bounds(), Rect::new(3, 4, 12, 3));
}

#[test]
fn widget_node_direct_command_controls_expose_metadata_and_pointer_lifecycle() {
    let command = CommandId::new(707);
    let mut button: WidgetNode =
        Button::with_bounds(WidgetId::new(30), Rect::new(2, 2, 8, 1), "~R~un", command)
            .with_role(ButtonRole::Default)
            .with_help_ctx(88)
            .into();

    assert_eq!(button.id(), WidgetId::new(30));
    assert_eq!(button.first_focusable(), Some(WidgetId::new(30)));
    assert_eq!(
        button.find_button_by_role(ButtonRole::Default),
        Some(WidgetId::new(30))
    );
    assert_eq!(
        button.role_for(WidgetId::new(30)),
        Some(ButtonRole::Default)
    );
    assert_eq!(button.command_for(WidgetId::new(30)), Some(command));
    assert_eq!(button.help_ctx_for(WidgetId::new(30)), Some(88));
    assert_eq!(
        button.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('r'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(WidgetId::new(30))
    );
    let key_command = button.route_event_to(
        WidgetId::new(30),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(key_command.command_id(), Some(command));

    let clip = Rect::new(0, 0, 20, 10);
    assert!(
        button
            .route_mouse_event_to(
                WidgetId::new(30),
                MouseEvent::Down {
                    button: MouseButton::Left,
                    position: Point::new(3, 2),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert!(button.cancel_pointer_interaction(WidgetId::new(30)));
    let canceled_up = button.route_mouse_event_to(
        WidgetId::new(30),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(3, 2),
        },
        Point::new(0, 0),
        clip,
    );
    assert!(canceled_up.is_handled());
    assert_eq!(canceled_up.command_id(), None);

    let icon: WidgetNode = CommandIcon::with_bounds(
        WidgetId::new(40),
        Rect::new(1, 1, 3, 1),
        "[*]",
        CommandId::new(808),
    )
    .with_help_ctx(99)
    .into();
    assert_eq!(
        icon.command_for(WidgetId::new(40)),
        Some(CommandId::new(808))
    );
    assert_eq!(icon.help_ctx_for(WidgetId::new(40)), Some(99));
    assert_eq!(
        icon.hit_test(Point::new(2, 1), Point::new(0, 0), clip),
        Some(WidgetId::new(40))
    );
    assert_eq!(
        icon.focus_target_at(Point::new(2, 1), Point::new(0, 0), clip),
        None
    );
}

#[test]
fn widget_node_scroll_area_delegates_nested_focus_hotkeys_and_text_lookup() {
    let command = CommandId::new(909);
    let mut node: WidgetNode = ScrollArea::with_bounds(WidgetId::new(1), Rect::new(2, 2, 18, 5))
        .with_child(
            Label::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), "~N~ame")
                .with_link(WidgetId::new(3))
                .with_markers(true),
        )
        .with_child(
            InputLine::with_bounds(WidgetId::new(3), Rect::new(10, 1, 6, 1), 12)
                .with_text("Ada")
                .with_help_ctx(33),
        )
        .with_child(Button::with_bounds(
            WidgetId::new(4),
            Rect::new(1, 3, 6, 1),
            "~O~k",
            command,
        ))
        .into();
    let clip = Rect::new(0, 0, 40, 15);

    let mut focusable = Vec::new();
    node.collect_focusable_ids(&mut focusable);
    assert_eq!(node.first_focusable(), Some(WidgetId::new(3)));
    assert_eq!(focusable, vec![WidgetId::new(3), WidgetId::new(4)]);
    assert_eq!(
        node.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(WidgetId::new(3))
    );
    assert_eq!(
        node.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(WidgetId::new(4))
    );
    assert_eq!(node.command_for(WidgetId::new(4)), Some(command));
    assert_eq!(
        node.input_line_text_owned(WidgetId::new(3)),
        Some("Ada".to_string())
    );
    assert_eq!(node.help_ctx_for(WidgetId::new(3)), Some(33));
    assert_eq!(
        node.focus_target_at(Point::new(13, 3), Point::new(0, 0), clip),
        Some(WidgetId::new(3))
    );

    let typed = node.route_event_to(
        WidgetId::new(3),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('!'),
            modifiers: Modifiers::default(),
        }),
    );
    assert!(typed.is_handled());
    assert_eq!(
        node.input_line_text_owned(WidgetId::new(3)),
        Some("!".to_string())
    );
}

#[test]
fn widget_node_recursive_lookup_helpers_cross_container_boundaries() {
    let clip = Rect::new(0, 0, 90, 40);
    let history_spec = HistorySpec {
        widget_id: WidgetId::new(12),
        linked_input: WidgetId::new(13),
        history_id: 77,
        help_ctx: 177,
    };
    let window_node: WidgetNode = Window::new(WidgetId::new(10), "Host", Rect::new(2, 1, 50, 10))
        .with_child(
            History::with_bounds(
                history_spec.widget_id,
                Rect::new(2, 2, 3, 1),
                history_spec.linked_input,
                history_spec.history_id,
            )
            .with_help_ctx(history_spec.help_ctx),
        )
        .with_child(
            InputLine::with_bounds(history_spec.linked_input, Rect::new(6, 2, 12, 1), 20)
                .with_text("Ada"),
        )
        .into();
    assert_eq!(
        window_node.history_spec_for_linked_input(
            history_spec.linked_input,
            Point::new(0, 0),
            clip
        ),
        Some(history_spec)
    );
    assert_eq!(
        window_node.input_line_bounds_for(history_spec.linked_input, Point::new(0, 0), clip),
        Some(Rect::new(8, 3, 12, 1))
    );
    assert_eq!(
        window_node.input_line_text_owned(history_spec.linked_input),
        Some("Ada".to_string())
    );

    let mut history_specs = Vec::new();
    window_node.collect_history_specs(&mut history_specs, Point::new(0, 0), clip);
    assert_eq!(history_specs, vec![history_spec]);

    let timed_node: WidgetNode = TimedDialog::new(WidgetId::new(20), "Timed", 5)
        .with_child(
            DropDown::with_bounds(WidgetId::new(21), Rect::new(2, 2, 12, 1), ["red", "blue"])
                .with_selected(1)
                .with_help_ctx(211),
        )
        .into();
    let popup = timed_node
        .drop_down_popup_data(WidgetId::new(21), Point::new(0, 0), clip)
        .expect("drop-down popup data");
    assert_eq!(popup.widget_id, WidgetId::new(21));
    assert_eq!(popup.help_ctx, 211);
    assert_eq!(popup.items, vec!["red".to_string(), "blue".to_string()]);
    assert_eq!(popup.selected, 1);
    assert!(timed_node.bounds().contains(popup.bounds.origin));

    let tab_node: WidgetNode = Tab::new(
        WidgetId::new(30),
        Rect::new(4, 3, 40, 10),
        vec![
            TabPage::new("~O~ne")
                .with_child(
                    BrowseInputLine::with_bounds(WidgetId::new(31), Rect::new(2, 2, 12, 1), 20, 88)
                        .with_text("docs")
                        .with_help_ctx(311),
                )
                .with_child(DropDown::with_bounds(
                    WidgetId::new(32),
                    Rect::new(2, 4, 10, 1),
                    ["small", "large"],
                )),
        ],
    )
    .into();
    assert_eq!(
        tab_node.input_line_bounds_for(WidgetId::new(31), Point::new(0, 0), clip),
        Some(Rect::new(7, 8, 12, 1))
    );
    assert_eq!(
        tab_node.input_line_text_owned(WidgetId::new(31)),
        Some("docs".to_string())
    );
    assert_eq!(
        tab_node.drop_down_popup_data(WidgetId::new(32), Point::new(0, 0), clip),
        Some(DropDownPopupData {
            widget_id: WidgetId::new(32),
            bounds: Rect::new(7, 10, 10, 1),
            help_ctx: NO_HELP_CONTEXT,
            items: vec!["small".to_string(), "large".to_string()],
            selected: 0,
        })
    );
    history_specs.clear();
    tab_node.collect_history_specs(&mut history_specs, Point::new(0, 0), clip);
    assert_eq!(
        history_specs,
        vec![HistorySpec {
            widget_id: WidgetId::new(31),
            linked_input: WidgetId::new(31),
            history_id: 88,
            help_ctx: 311,
        }]
    );

    let root = test_temp_directory("widget-node-recursive-lookups");
    let selected_file = root.join("notes.txt");
    fs::write(&selected_file, "hello").expect("write selected file");
    let file_node: WidgetNode = FileDialog::new(
        WidgetId::new(40),
        root.join("*").display().to_string(),
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        9,
    )
    .with_file_name_text("notes.txt")
    .into();
    assert_eq!(
        file_node.input_line_text_owned(WidgetId::new(41)),
        Some("notes.txt".to_string())
    );
    assert_eq!(
        file_node.history_spec_for_linked_input(WidgetId::new(41), Point::new(0, 0), clip),
        Some(HistorySpec {
            widget_id: WidgetId::new(43),
            linked_input: WidgetId::new(41),
            history_id: 9,
            help_ctx: NO_HELP_CONTEXT,
        })
    );
    assert_eq!(
        file_node.file_dialog_selected_path_owned(WidgetId::new(40)),
        Some(normalized_expected_path(&selected_file))
    );

    let current = root.join("current");
    fs::create_dir_all(&current).expect("create selected directory");
    let canonical_current = current.canonicalize().unwrap_or_else(|_| current.clone());
    let change_directory_node: WidgetNode = ChangeDirectoryDialog::new(WidgetId::new(50), 19)
        .with_directory(&current)
        .into();
    assert_eq!(
        change_directory_node.input_line_text_owned(WidgetId::new(51)),
        Some(directory_string_without_trailing_separator(&current))
    );
    assert_eq!(
        change_directory_node.history_spec_for_linked_input(
            WidgetId::new(51),
            Point::new(0, 0),
            clip
        ),
        Some(HistorySpec {
            widget_id: WidgetId::new(53),
            linked_input: WidgetId::new(51),
            history_id: 19,
            help_ctx: NO_HELP_CONTEXT,
        })
    );
    assert_eq!(
        change_directory_node.file_dialog_selected_path_owned(WidgetId::new(50)),
        Some(directory_string_with_trailing_separator(&canonical_current))
    );
    assert_eq!(
        change_directory_node.change_directory_dialog_selected_directory_owned(WidgetId::new(50)),
        Some(directory_string_with_trailing_separator(&canonical_current))
    );
}

#[test]
fn colored_text_uses_explicit_attribute_in_color_mode() {
    let mut text =
        ColoredText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), "Color", 0x1E);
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
    let mut text = ColoredText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), "Mono", 0x1E);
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
    let mut text =
        ColoredText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), "\u{3}Hi", 0x1E);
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
fn static_and_param_text_support_center_marker_without_rendering_it() {
    let mut surface = Surface::new(Size::new(12, 2));

    StaticText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), "\u{3}Hi").draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 2),
        Point::new(0, 0),
    );
    ParamText::with_bounds(WidgetId::new(2), Rect::new(0, 1, 12, 1), "\u{3}%s")
        .with_params(vec![ParamTextArg::from("Yo")])
        .draw(
            &mut surface,
            Point::new(0, 0),
            Rect::new(0, 0, 12, 2),
            Point::new(0, 0),
        );

    assert_eq!(surface.get(5, 0).unwrap().symbol, "H");
    assert_eq!(surface.get(6, 0).unwrap().symbol, "i");
    assert_eq!(surface.get(5, 1).unwrap().symbol, "Y");
    assert_eq!(surface.get(6, 1).unwrap().symbol, "o");
    for row in surface.rows() {
        assert!(row.iter().all(|cell| cell.symbol != "\u{3}"));
    }
}

#[test]
fn colored_text_clears_bounds_wraps_lines_and_strips_dos_line_endings() {
    let style = Style::new(Color::Rgb(1, 2, 3), Color::Rgb(4, 5, 6));
    let text = ColoredText::with_bounds_and_style(
        WidgetId::new(1),
        Rect::new(0, 0, 4, 4),
        "ab cd\r\n\u{3}xy",
        style,
    );
    let mut surface = Surface::new(Size::new(4, 4));

    text.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 4, 4),
        Point::new(0, 0),
    );

    assert_eq!(surface.get(0, 0).unwrap().symbol, "a");
    assert_eq!(surface.get(1, 0).unwrap().symbol, "b");
    assert_eq!(surface.get(0, 1).unwrap().symbol, "c");
    assert_eq!(surface.get(1, 1).unwrap().symbol, "d");
    assert_eq!(surface.get(1, 2).unwrap().symbol, "x");
    assert_eq!(surface.get(2, 2).unwrap().symbol, "y");
    assert_eq!(surface.get(0, 3).unwrap().symbol, " ");
    assert_eq!(surface.get(0, 3).unwrap().style, style);
}

#[test]
fn colored_text_supports_explicit_rgb_style() {
    let mut text = ColoredText::with_bounds_and_colors(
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_text("abc"),
        )
        .with_child(Button::with_bounds(
            WidgetId::new(3),
            Rect::new(1, 3, 6, 1),
            "OK",
            CommandId::new(10),
        ));

    root.push_child(window);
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
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_text("abcd"),
    );

    root.push_child(window);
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
    let mut input =
        InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8).with_text("abcd");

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
fn input_line_clamps_content_selection_and_ignores_unowned_input() {
    let mut input =
        InputLine::with_bounds(WidgetId::new(1), Rect::new(1, 2, 5, 1), 3).with_help_ctx(42);

    let feedback = input.set_text_content("abcdef");
    assert!(feedback.is_none());
    assert_eq!(input.id(), WidgetId::new(1));
    assert_eq!(input.bounds(), Rect::new(1, 2, 5, 1));
    assert_eq!(input.help_ctx(), 42);
    assert_eq!(input.text(), "abc");
    assert_eq!(input.char_len(), 3);
    assert_eq!(input.selection_range(), Some((0, 3)));

    input.cursor = 99;
    input.selection_anchor = Some(99);
    input.clamp_state();
    assert_eq!(input.cursor, 3);
    assert_eq!(input.selection_anchor, Some(3));
    assert_eq!(input.selection_range(), None);

    assert_eq!(
        input.route_event_to(
            WidgetId::new(999),
            &Event::Key(KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(
        input.route_event_to(
            WidgetId::new(1),
            &Event::Key(KeyEvent {
                code: KeyCode::Char('\n'),
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::handled()
    );
    assert_eq!(input.text(), "abc");
    assert_eq!(
        input.hit_test(Point::new(2, 2), Point::new(0, 0), Rect::new(0, 0, 10, 5)),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        input.hit_test(Point::new(2, 2), Point::new(0, 0), Rect::new(8, 8, 1, 1)),
        None
    );
}

#[test]
fn modal_input_line_enter_returns_ok_when_valid() {
    let mut input = ModalInputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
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
        EventResult::command(CommandId::OK).with_focus(WidgetId::new(1))
    );
}

#[test]
fn modal_input_line_enter_stays_open_when_invalid() {
    let mut input = ModalInputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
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
    let mut input = ModalInputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8);

    let up = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Up,
            modifiers: Modifiers::default(),
        }),
    );
    assert_eq!(
        up,
        EventResult::command(CommandId::CANCEL).with_focus(WidgetId::new(1))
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
        EventResult::command(CommandId::CANCEL).with_focus(WidgetId::new(1))
    );
}

#[test]
fn modal_input_line_clicking_outside_cancels() {
    let mut input = ModalInputLine::with_bounds(WidgetId::new(1), Rect::new(5, 5, 8, 1), 8);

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
        EventResult::command(CommandId::CANCEL).with_focus(WidgetId::new(1))
    );
}

#[test]
fn modal_input_line_focus_keeps_cursor_without_select_all() {
    let mut input =
        ModalInputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8).with_text("abcd");
    input.input_line.cursor = 3;
    input.input_line.selection_anchor = Some(0);

    input.set_focus_state(true);

    assert_eq!(input.input_line.cursor, 3);
    assert_eq!(input.input_line.selection_anchor, None);
}

#[test]
fn timed_dialog_text_initially_shows_full_requested_seconds() {
    let text = TimedDialogText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 4, 1), 3);

    assert_eq!(text.remaining_secs(), 3);
}

#[test]
fn expired_timed_dialog_reports_cancel_without_live_timer() {
    let dialog = TimedDialog::with_deadline(WidgetId::new(1), "Expired", SystemTime::UNIX_EPOCH)
        .with_help_ctx(77)
        .with_palette_family(PaletteFamily::Secondary);

    assert_eq!(dialog.title(), "Expired");
    assert_eq!(dialog.help_ctx(), 77);
    assert_eq!(dialog.deadline(), SystemTime::UNIX_EPOCH);
    assert_eq!(dialog.remaining_secs(), 0);
    assert!(dialog.is_expired());
    assert!(!dialog.has_live_timer());
    assert_eq!(dialog.periodic_command(), Some(CommandId::CANCEL));
}

#[test]
fn live_timed_dialog_forwards_dialog_queries_to_children() {
    let dialog = TimedDialog::with_deadline(
        WidgetId::new(1),
        "Live",
        SystemTime::now() + Duration::from_secs(30),
    )
    .with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 8, 2),
            "~O~K",
            CommandId::OK,
        )
        .default(),
    );
    let mut focusable = Vec::new();

    dialog.collect_focusable_ids(&mut focusable);

    assert!(dialog.has_live_timer());
    assert_eq!(dialog.periodic_command(), None);
    assert_eq!(focusable, vec![WidgetId::new(2)]);
    assert_eq!(dialog.first_focusable(), Some(WidgetId::new(2)));
    assert_eq!(
        dialog.find_button_by_role(ButtonRole::Default),
        Some(WidgetId::new(2))
    );
    assert_eq!(dialog.command_for(WidgetId::new(2)), Some(CommandId::OK));
    assert_eq!(dialog.role_for(WidgetId::new(2)), Some(ButtonRole::Default));
    assert!(dialog.contains_id(WidgetId::new(2)));
    assert!(!dialog.contains_id(WidgetId::new(99)));
}

#[test]
fn timed_dialog_draws_countdown_in_close_gadget_slot() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(TimedMessageBox::new(
        WidgetId::new(10),
        "Hello",
        MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
        3,
    ));

    let bounds = root.children[0].bounds();
    let surface = root.render();
    let x = bounds.left() as u16;
    let y = bounds.top() as u16;
    let left = surface.get(x + 2, y).unwrap();
    let digit = surface.get(x + 3, y).unwrap();
    let right = surface.get(x + 4, y).unwrap();
    assert_eq!(left.symbol, "[");
    assert_eq!(digit.symbol, "3");
    assert_eq!(right.symbol, "]");
    assert_eq!(digit.style.foreground, test_palette_color(1));
    assert_eq!(digit.style.background, test_palette_color(7));
}

#[test]
// LLVM coverage instrumentation can consume a full second between construction
// and rendering, which changes this deliberately live countdown assertion.
#[cfg_attr(coverage, ignore)]
fn timed_dialog_expands_close_gadget_for_two_digits() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(TimedMessageBox::new(
        WidgetId::new(10),
        "Hello",
        MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
        12,
    ));

    let bounds = root.children[0].bounds();
    let surface = root.render();
    let x = bounds.left() as u16;
    let y = bounds.top() as u16;
    assert_eq!(surface.get(x + 2, y).unwrap().symbol, "[");
    assert_eq!(surface.get(x + 3, y).unwrap().symbol, "1");
    assert_eq!(surface.get(x + 4, y).unwrap().symbol, "2");
    assert_eq!(surface.get(x + 5, y).unwrap().symbol, "]");
}

#[test]
fn timed_dialog_close_gadget_still_closes() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(TimedMessageBox::new(
        WidgetId::new(10),
        "Hello",
        MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
        3,
    ));

    let bounds = root.children[0].bounds();
    let close = Point::new(bounds.left() + 3, bounds.top());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: close,
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: close,
    }));

    assert_eq!(result, None);
    assert!(root.children.is_empty());
}

#[test]
fn timed_dialog_wide_close_gadget_click_still_closes() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(TimedMessageBox::new(
        WidgetId::new(10),
        "Hello",
        MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
        12,
    ));

    let bounds = root.children[0].bounds();
    let close = Point::new(bounds.left() + 5, bounds.top());
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: close,
    }));
    let result = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: close,
    }));

    assert_eq!(result, None);
    assert!(root.children.is_empty());
}

#[test]
fn param_text_formats_basic_placeholders() {
    let text = ParamText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 20, 1), "%d %X %s %c %%")
        .with_params(vec![
            ParamTextArg::from(12),
            ParamTextArg::from(255u32),
            ParamTextArg::from("items"),
            ParamTextArg::from('!'),
        ]);

    assert_eq!(text.formatted_text(), "12 FF items ! %");
}

#[test]
fn param_text_formats_lossy_placeholders_and_reports_real_param_changes() {
    let mut text =
        ParamText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 30, 1), "%u %c %c %z %d %");

    assert!(text.set_params(vec![
        ParamTextArg::from(-5),
        ParamTextArg::from(65u32),
        ParamTextArg::from(""),
        ParamTextArg::from(42),
    ]));
    assert_eq!(text.formatted_text(), "0 A ? %z 42 %");
    assert!(!text.set_params(vec![
        ParamTextArg::from(-5),
        ParamTextArg::from(65u32),
        ParamTextArg::from(""),
        ParamTextArg::from(42),
    ]));
    assert!(text.set_params(vec![
        ParamTextArg::from(7),
        ParamTextArg::from('B'),
        ParamTextArg::from("cat"),
        ParamTextArg::from(9),
    ]));
    assert_eq!(text.formatted_text(), "7 B c %z 9 %");
}

#[test]
fn static_and_param_text_metadata_wrapping_and_clipping_are_stable() {
    let mut static_text =
        StaticText::with_bounds(WidgetId::new(1), Rect::new(1, 1, 4, 3), "ab cd\n\nlongword")
            .with_help_ctx(12);
    let theme = Theme::default();
    static_text.apply_control_theme(&theme.control_themes(ControlThemeContext::Desktop));

    assert_eq!(static_text.id(), WidgetId::new(1));
    assert_eq!(static_text.bounds(), Rect::new(1, 1, 4, 3));
    assert_eq!(static_text.help_ctx(), 12);

    let mut surface = Surface::new(Size::new(8, 5));
    static_text.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 8, 5),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(1, 1).unwrap().symbol, "a");
    assert_eq!(surface.get(1, 2).unwrap().symbol, "c");
    assert_eq!(surface.get(1, 3).unwrap().symbol, " ");
    assert_eq!(surface.get(4, 1).unwrap().symbol, " ");
    assert_eq!(
        surface.get(4, 1).unwrap().style,
        theme.desktop_controls.static_text_style
    );

    let before = surface.clone();
    StaticText::with_bounds(WidgetId::new(2), Rect::new(0, 0, 0, 2), "hidden").draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 8, 5),
        Point::new(0, 0),
    );
    assert_eq!(surface, before);

    let param = ParamText::with_bounds(WidgetId::new(3), Rect::new(0, 0, 4, 2), "%s %d")
        .with_help_ctx(34)
        .with_params(vec![ParamTextArg::from("word"), ParamTextArg::from(9)]);
    assert_eq!(param.id(), WidgetId::new(3));
    assert_eq!(param.bounds(), Rect::new(0, 0, 4, 2));
    assert_eq!(param.help_ctx(), 34);

    let mut surface = Surface::new(Size::new(6, 3));
    param.draw(
        &mut surface,
        Point::new(1, 1),
        Rect::new(0, 0, 6, 3),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(1, 1).unwrap().symbol, "w");
    assert_eq!(surface.get(1, 2).unwrap().symbol, "9");
    assert_eq!(surface.get(2, 2).unwrap().symbol, " ");
    assert_eq!(
        surface.get(2, 2).unwrap().style,
        Theme::default().desktop_controls.label.normal_style
    );
}

#[test]
fn static_and_param_text_erase_stale_glyphs_on_partial_redraws() {
    let theme = Theme::default();
    let style = theme.desktop_controls.static_text_style;
    let clip = Rect::new(0, 0, 20, 2);
    let mut surface = Surface::new(Size::new(20, 2));

    let long_static = StaticText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), "samples");
    long_static.draw(&mut surface, Point::new(0, 0), clip, Point::new(0, 0));
    let short_static = StaticText::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), "s");
    short_static.draw(&mut surface, Point::new(0, 0), clip, Point::new(0, 0));
    assert_eq!(surface.get(0, 0).unwrap().symbol, "s");
    assert_eq!(surface.get(1, 0).unwrap().symbol, " ");
    assert_eq!(surface.get(1, 0).unwrap().style, style);

    let long_param = ParamText::with_bounds(WidgetId::new(2), Rect::new(0, 1, 18, 1), "%s")
        .with_params(vec![ParamTextArg::from("formatted live")]);
    long_param.draw(&mut surface, Point::new(0, 0), clip, Point::new(0, 0));
    let short_param = ParamText::with_bounds(WidgetId::new(2), Rect::new(0, 1, 18, 1), "%s")
        .with_params(vec![ParamTextArg::from("f")]);
    short_param.draw(&mut surface, Point::new(0, 0), clip, Point::new(0, 0));
    assert_eq!(surface.get(0, 1).unwrap().symbol, "f");
    assert_eq!(surface.get(1, 1).unwrap().symbol, " ");
    assert_eq!(
        surface.get(1, 1).unwrap().style,
        Theme::default().desktop_controls.label.normal_style
    );
}

#[test]
fn widget_node_leaf_controls_delegate_shared_contracts_consistently() {
    struct Case {
        name: &'static str,
        node: WidgetNode,
        id: WidgetId,
        bounds: Rect,
        focusable: bool,
        command: Option<CommandId>,
    }

    let rect = Rect::new(1, 1, 12, 2);
    let cases = vec![
        Case {
            name: "static text",
            node: StaticText::with_bounds(WidgetId::new(1), rect, "plain")
                .with_help_ctx(101)
                .into(),
            id: WidgetId::new(1),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "param text",
            node: ParamText::with_bounds(WidgetId::new(2), rect, "%s")
                .with_help_ctx(102)
                .with_params(vec![ParamTextArg::from("value")])
                .into(),
            id: WidgetId::new(2),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "timed dialog text",
            node: TimedDialogText::with_bounds(WidgetId::new(3), rect, 5)
                .with_help_ctx(103)
                .into(),
            id: WidgetId::new(3),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "colored text",
            node: ColoredText::with_bounds(WidgetId::new(4), rect, "colored", 0x1e)
                .with_help_ctx(104)
                .into(),
            id: WidgetId::new(4),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "file info pane",
            node: FileInfoPane::with_bounds(WidgetId::new(5), rect)
                .with_help_ctx(105)
                .with_contents("/tmp/file", "1K")
                .into(),
            id: WidgetId::new(5),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "status text",
            node: StatusText::with_bounds(WidgetId::new(6), rect, CommandId::new(600), "ready")
                .with_help_ctx(106)
                .into(),
            id: WidgetId::new(6),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "clock view",
            node: ClockView::with_bounds(WidgetId::new(7), rect)
                .with_help_ctx(107)
                .into(),
            id: WidgetId::new(7),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "label",
            node: Label::with_bounds(WidgetId::new(8), rect, "~N~ame")
                .with_help_ctx(108)
                .into(),
            id: WidgetId::new(8),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "history trigger",
            node: History::with_bounds(WidgetId::new(9), rect, WidgetId::new(90), 9)
                .with_help_ctx(109)
                .into(),
            id: WidgetId::new(9),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "browse input",
            node: BrowseInputLine::with_bounds(WidgetId::new(10), rect, 20, 10)
                .with_help_ctx(110)
                .into(),
            id: WidgetId::new(10),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "filter input",
            node: FilterInput::with_bounds(WidgetId::new(11), rect, 20)
                .with_help_ctx(111)
                .into(),
            id: WidgetId::new(11),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "browse button",
            node: BrowseButton::with_bounds(
                WidgetId::new(12),
                rect,
                "~B~rowse",
                CommandId::new(1200),
                WidgetId::new(10),
            )
            .with_help_ctx(112)
            .into(),
            id: WidgetId::new(12),
            bounds: rect,
            focusable: true,
            command: Some(CommandId::new(1200)),
        },
        Case {
            name: "drop down",
            node: DropDown::with_bounds(WidgetId::new(13), rect, ["one", "two"])
                .with_help_ctx(113)
                .into(),
            id: WidgetId::new(13),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "progress bar",
            node: ProgressBar::with_bounds(WidgetId::new(14), rect, 0, 10)
                .with_help_ctx(114)
                .into(),
            id: WidgetId::new(14),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "gauge",
            node: Gauge::with_bounds(WidgetId::new(15), rect, 0, 10)
                .with_help_ctx(115)
                .into(),
            id: WidgetId::new(15),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "percent gauge",
            node: PercentGauge::with_bounds(WidgetId::new(16), rect, 0, 10)
                .with_help_ctx(116)
                .into(),
            id: WidgetId::new(16),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "bar gauge",
            node: BarGauge::with_bounds(WidgetId::new(17), rect, 0, 10)
                .with_help_ctx(117)
                .into(),
            id: WidgetId::new(17),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "arrow gauge",
            node: ArrowGauge::with_bounds(WidgetId::new(18), rect, 0, 10, true)
                .with_help_ctx(118)
                .into(),
            id: WidgetId::new(18),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "spinner gauge",
            node: SpinnerGauge::with_bounds(WidgetId::new(19), rect)
                .with_help_ctx(119)
                .into(),
            id: WidgetId::new(19),
            bounds: rect,
            focusable: false,
            command: None,
        },
        Case {
            name: "input long",
            node: IntegerInput::with_bounds(WidgetId::new(20), rect, 8, -10, 10)
                .with_help_ctx(120)
                .into(),
            id: WidgetId::new(20),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "input line",
            node: InputLine::with_bounds(WidgetId::new(21), rect, 20)
                .with_help_ctx(121)
                .into(),
            id: WidgetId::new(21),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "modal input line",
            node: ModalInputLine::with_bounds(WidgetId::new(22), rect, 20)
                .with_help_ctx(122)
                .into(),
            id: WidgetId::new(22),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "list box",
            node: ListBox::with_bounds(WidgetId::new(23), rect, ["one", "two"])
                .with_help_ctx(123)
                .into(),
            id: WidgetId::new(23),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "edit list box",
            node: EditableListBox::with_bounds(WidgetId::new(24), rect, ["one", "two"])
                .with_help_ctx(124)
                .into(),
            id: WidgetId::new(24),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "tree view",
            node: TreeView::with_bounds(WidgetId::new(25), rect, TreeViewNode::new("root"))
                .with_help_ctx(125)
                .into(),
            id: WidgetId::new(25),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "command radio buttons",
            node: CommandRadioButtons::with_bounds(
                WidgetId::new(26),
                rect,
                [("~O~ne", CommandId::new(2600))],
            )
            .with_help_ctx(126)
            .into(),
            id: WidgetId::new(26),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "command check boxes",
            node: CommandCheckBoxes::with_bounds(
                WidgetId::new(27),
                rect,
                [("~O~ne", CommandId::new(2700))],
            )
            .with_help_ctx(127)
            .into(),
            id: WidgetId::new(27),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "command icon",
            node: CommandIcon::with_bounds(WidgetId::new(28), rect, "*", CommandId::new(2800))
                .with_help_ctx(128)
                .into(),
            id: WidgetId::new(28),
            bounds: rect,
            focusable: false,
            command: Some(CommandId::new(2800)),
        },
        Case {
            name: "radio buttons",
            node: RadioButtons::with_bounds(WidgetId::new(29), rect, ["~O~ne"])
                .with_help_ctx(129)
                .into(),
            id: WidgetId::new(29),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "check boxes",
            node: CheckBoxes::with_bounds(WidgetId::new(30), rect, ["~O~ne"])
                .with_help_ctx(130)
                .into(),
            id: WidgetId::new(30),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "multi check boxes",
            node: MultiCheckBoxes::with_bounds(WidgetId::new(31), rect, ["~O~ne"], 2, " ?")
                .with_help_ctx(131)
                .into(),
            id: WidgetId::new(31),
            bounds: rect,
            focusable: true,
            command: None,
        },
        Case {
            name: "button",
            node: Button::with_bounds(WidgetId::new(32), rect, "~O~K", CommandId::new(3200))
                .with_help_ctx(132)
                .into(),
            id: WidgetId::new(32),
            bounds: rect,
            focusable: true,
            command: Some(CommandId::new(3200)),
        },
    ];

    let theme = Theme::default();
    let clip = Rect::new(0, 0, 40, 10);
    let mouse = MouseEvent::Down {
        position: Point::new(99, 99),
        button: MouseButton::Left,
    };
    let key = Event::Key(KeyEvent {
        code: KeyCode::Char('x'),
        modifiers: Modifiers::default(),
    });

    for mut case in cases {
        assert_eq!(case.node.id(), case.id, "{}", case.name);
        assert_eq!(case.node.bounds(), case.bounds, "{}", case.name);
        assert!(case.node.contains_id(case.id), "{}", case.name);
        assert!(!case.node.contains_id(WidgetId::new(9999)), "{}", case.name);
        assert_eq!(
            case.node.help_ctx_for(case.id),
            Some(100 + case.id.0 as HelpContext),
            "{}",
            case.name
        );
        assert_eq!(
            case.node.command_for(case.id),
            case.command,
            "{}",
            case.name
        );
        assert_eq!(
            case.node.first_focusable(),
            case.focusable.then_some(case.id),
            "{}",
            case.name
        );

        let mut focusable = Vec::new();
        case.node.collect_focusable_ids(&mut focusable);
        assert_eq!(
            focusable.contains(&case.id),
            case.focusable,
            "{}",
            case.name
        );

        case.node.apply_theme(&theme);
        case.node
            .apply_theme_in_context(&theme, ControlThemeContext::Dialog(PaletteFamily::Primary));
        let dialog_controls =
            theme.control_themes(ControlThemeContext::Dialog(PaletteFamily::Secondary));
        case.node.apply_theme_with_controls(
            &theme,
            ControlThemeContext::Dialog(PaletteFamily::Secondary),
            &dialog_controls,
        );
        assert_eq!(
            case.node.route_event_to(WidgetId::new(9999), &key),
            EventResult::ignored(),
            "{}",
            case.name
        );
        assert_eq!(
            case.node
                .route_mouse_event_to(WidgetId::new(9999), mouse, Point::new(0, 0), clip),
            EventResult::ignored(),
            "{}",
            case.name
        );
        assert_eq!(
            case.node
                .hit_test(Point::new(99, 99), Point::new(0, 0), clip),
            None,
            "{}",
            case.name
        );
        assert_eq!(
            case.node
                .focus_target_at(Point::new(99, 99), Point::new(0, 0), clip),
            None,
            "{}",
            case.name
        );
        assert!(
            !case.node.cancel_pointer_interaction(WidgetId::new(9999)),
            "{}",
            case.name
        );
    }
}

#[test]
fn text_helpers_cover_mnemonics_graphemes_columns_and_menu_highlights() {
    assert_eq!(super::text::marked_text_width("~O~pen ~~"), 5);
    assert_eq!(super::text::text_mnemonic("E~x~it"), Some('X'));
    assert_eq!(super::text::text_mnemonic("Plain"), None);
    assert_eq!(super::text::text_mnemonic("Save~"), None);
    assert_eq!(super::text::byte_index_at_char("aé文", 2), 3);
    assert_eq!(super::text::byte_index_at_char("aé文", 99), "aé文".len());
    assert_eq!(
        super::text::colored_text_dos_style(0x1E),
        Style::new(Color::Rgb(0xFF, 0xFF, 0x55), Color::Rgb(0x00, 0x00, 0xAA))
    );
    assert_eq!(
        super::text::colored_text_dos_style(0xF0),
        Style::new(Color::Rgb(0x00, 0x00, 0x00), Color::Rgb(0xFF, 0xFF, 0xFF))
    );

    let cells = super::text::grapheme_cells("a🙂b");
    assert_eq!(cells.len(), 3);
    assert_eq!(cells[0].text, "a");
    assert_eq!(cells[0].start_char, 0);
    assert_eq!(cells[0].end_char, 1);
    assert_eq!(cells[1].text, "🙂");
    assert_eq!(cells[1].start_char, 1);
    assert_eq!(cells[1].end_char, 2);
    assert_eq!(cells[1].width, 2);
    assert_eq!(super::text::display_width_up_to_char("a🙂b", 2), 3);
    assert_eq!(super::text::char_index_for_display_column("a🙂b", 0), 0);
    assert_eq!(super::text::char_index_for_display_column("a🙂b", 1), 1);
    assert_eq!(super::text::char_index_for_display_column("a🙂b", 2), 2);
    assert_eq!(super::text::char_index_for_display_column("a🙂b", 99), 3);
    assert_eq!(super::text::display_width_up_to_char("e\u{301}x", 2), 1);
    assert_eq!(
        super::text::char_index_for_display_column("e\u{301}x", 1),
        2
    );

    let normal = Style::new(Color::Rgb(1, 2, 3), Color::Rgb(4, 5, 6));
    let hotkey = Style::new(Color::Rgb(7, 8, 9), Color::Rgb(10, 11, 12));
    let mut surface = Surface::new(Size::new(8, 1));
    super::text::draw_menu_text(
        &mut surface,
        Point::new(0, 0),
        "~F~ile",
        normal,
        hotkey,
        Point::new(0, 0),
        Rect::new(0, 0, 8, 1),
    );

    assert_eq!(surface.get(0, 0).unwrap().symbol, "F");
    assert_eq!(surface.get(0, 0).unwrap().style, hotkey);
    assert_eq!(surface.get(1, 0).unwrap().symbol, "i");
    assert_eq!(surface.get(1, 0).unwrap().style, normal);
}

#[test]
fn root_updates_param_text_args_by_id() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        ParamText::with_bounds(WidgetId::new(1), Rect::new(1, 1, 20, 1), "%d %s")
            .with_params(vec![ParamTextArg::from(1), ParamTextArg::from("file")]),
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
    let mut list =
        EditableListBox::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 3), ["Alpha", "Beta"])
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
    let mut list = EditableListBox::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 3), [""])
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
    let mut list =
        EditableListBox::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 3), ["Alpha", "Beta"])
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
    let mut list = EditableListBox::with_bounds(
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
fn list_dialog_new_command_adds_item_and_opens_editor() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );

    let result = dialog.handle_button_command(CommandId::NEW);

    assert!(result.is_handled());
    assert_eq!(dialog.items().len(), 3);
    assert_eq!(dialog.selected(), Some(2));
    assert!(dialog.list_box.editor.is_some());
}

#[test]
fn list_dialog_enter_on_list_returns_ok() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );

    let result = dialog.route_event_to(
        dialog.list_box.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result.command_id(), Some(CommandId::OK));
}

#[test]
fn list_dialog_delete_command_removes_selected_item() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta", "Gamma"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );
    let _ = dialog.list_box.list_box.focus_item(1);

    let result = dialog.handle_button_command(CommandId::DELETE);

    assert!(result.is_handled());
    assert_eq!(dialog.items(), ["Alpha", "Gamma"]);
    assert_eq!(dialog.selected(), Some(1));
}

#[test]
fn list_dialog_inline_editor_consumes_enter_before_default_button() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );

    let _ = dialog.handle_button_command(CommandId::EDIT);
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
fn list_dialog_alt_new_hotkey_reaches_button_while_list_has_focus() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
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
fn list_dialog_label_hit_testing_and_mnemonic_focus_the_list() {
    let dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );
    let clip = Rect::new(0, 0, 80, 30);

    assert_eq!(
        dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('i'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(dialog.list_box.id())
    );
    assert_eq!(
        dialog.hit_test(Point::new(2, 2), Point::new(0, 0), clip),
        Some(WidgetId::new(2))
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(2, 2), Point::new(0, 0), clip),
        Some(dialog.list_box.id())
    );
    assert_eq!(
        dialog.help_ctx_for(WidgetId::new(2)),
        Some(dialog.list_box.help_ctx())
    );
}

#[test]
fn list_dialog_double_clicking_item_accepts_selection() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );
    let clip = Rect::new(0, 0, 80, 30);
    let item_point = Point::new(2, 3);

    for _ in 0..2 {
        let _ = dialog.route_mouse_event_to(
            dialog.list_box.id(),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: item_point,
            },
            Point::new(0, 0),
            clip,
        );
        let result = dialog.route_mouse_event_to(
            dialog.list_box.id(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position: item_point,
            },
            Point::new(0, 0),
            clip,
        );
        if result.command_id() == Some(CommandId::OK) {
            assert_eq!(dialog.selected_text(), Some("Alpha"));
            return;
        }
    }

    panic!("second click should accept the selected item");
}

#[test]
fn empty_list_dialog_disables_item_commands_and_focuses_first_button() {
    let dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        Vec::<String>::new(),
        ListDialogOptions::ALL_BUTTONS,
    );
    let ok_button = dialog.find_button_by_role(ButtonRole::Default).unwrap();
    let edit_button = dialog
        .buttons
        .iter()
        .find(|button| button.command() == CommandId::EDIT)
        .map(Button::id)
        .unwrap();
    let delete_button = dialog
        .buttons
        .iter()
        .find(|button| button.command() == CommandId::DELETE)
        .map(Button::id)
        .unwrap();

    assert_eq!(
        dialog.first_focusable(),
        dialog.buttons.first().map(Button::id)
    );
    assert_eq!(
        dialog.command_enabled_for(ok_button, CommandId::OK, false),
        Some(false)
    );
    assert_eq!(
        dialog.command_enabled_for(edit_button, CommandId::EDIT, false),
        Some(false)
    );
    assert_eq!(
        dialog.command_enabled_for(delete_button, CommandId::DELETE, false),
        Some(false)
    );
}

#[test]
fn list_dialog_options_captions_and_command_routing_stay_consistent() {
    let list_box =
        EditableListBox::with_bounds(WidgetId::new(80), Rect::new(0, 0, 16, 3), ["Alpha", "Beta"]);
    let mut dialog = ListDialog::with_list_box(
        WidgetId::new(10),
        "Choose",
        "",
        ListDialogOptions::ALL_BUTTONS | ListDialogOptions::NO_SCROLLBAR,
        list_box,
    )
    .with_title("Pick")
    .with_help_ctx(444)
    .with_palette_family(PaletteFamily::Secondary)
    .with_captions(
        ListDialogCaptions::default()
            .with_new("~A~dd")
            .with_edit("~C~hange")
            .with_delete("~R~emove")
            .with_ok("~U~se")
            .with_cancel("~B~ack")
            .with_help("~?~"),
    );

    assert_eq!(dialog.title(), "Pick");
    assert_eq!(dialog.help_ctx(), 444);
    assert_eq!(
        dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('i'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        None
    );
    assert!(dialog.list_box.list_box.vertical_scrollbar.is_none());
    assert_eq!(dialog.list_box.id(), WidgetId::new(80));
    assert_eq!(dialog.selected_text(), Some("Alpha"));

    let add = dialog
        .buttons
        .iter()
        .find(|button| button.command() == CommandId::NEW)
        .unwrap();
    let edit = dialog
        .buttons
        .iter()
        .find(|button| button.command() == CommandId::EDIT)
        .unwrap();
    let delete = dialog
        .buttons
        .iter()
        .find(|button| button.command() == CommandId::DELETE)
        .unwrap();
    let ok = dialog.find_button_by_role(ButtonRole::Default).unwrap();
    let cancel = dialog.find_button_by_role(ButtonRole::Cancel).unwrap();

    assert_eq!(add.label(), "~A~dd");
    assert_eq!(edit.label(), "~C~hange");
    assert_eq!(delete.label(), "~R~emove");
    assert_eq!(dialog.command_for(ok), Some(CommandId::OK));
    assert_eq!(dialog.role_for(cancel), Some(ButtonRole::Cancel));
    assert_eq!(dialog.help_ctx_for(dialog.id()), Some(444));
    assert_eq!(
        dialog.help_ctx_for(dialog.list_box.id()),
        Some(dialog.list_box.help_ctx())
    );
    assert!(dialog.contains_id(ok));
    assert!(!dialog.contains_id(WidgetId::new(999)));

    let mut focusable = Vec::new();
    dialog.collect_focusable_ids(&mut focusable);
    assert_eq!(focusable.first(), Some(&dialog.list_box.id()));
    assert!(focusable.contains(&ok));
    assert_eq!(
        dialog.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('u'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(ok)
    );
    assert_eq!(
        dialog.command_enabled_for(ok, CommandId::OK, true),
        Some(true)
    );
    assert_eq!(
        dialog.command_enabled_for(dialog.list_box.id(), CommandId::OK, true),
        Some(true)
    );
    assert_eq!(
        dialog.command_enabled_for(WidgetId::new(999), CommandId::OK, true),
        None
    );

    let mut clipboard = Some("clip".to_string());
    assert_eq!(
        dialog.route_command_to(ok, CommandId::CANCEL, &mut clipboard),
        EventResult::command(CommandId::CANCEL)
    );
    assert_eq!(
        dialog.route_command_to(WidgetId::new(999), CommandId::CANCEL, &mut clipboard),
        EventResult::ignored()
    );
    assert_eq!(clipboard.as_deref(), Some("clip"));
}

#[test]
fn list_dialog_frame_mouse_close_and_pointer_cancellation_are_stable() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );
    let clip = Rect::new(0, 0, 80, 30);
    let close_point = Point::new(3, 0);

    let down = dialog.route_mouse_event_to(
        dialog.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: close_point,
        },
        Point::new(0, 0),
        clip,
    );
    assert!(down.is_handled());

    let up = dialog.route_mouse_event_to(
        dialog.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: close_point,
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(up.command_id(), Some(CommandId::CANCEL));

    let item_point = Point::new(2, 3);
    let _ = dialog.route_mouse_event_to(
        dialog.list_box.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: item_point,
        },
        Point::new(0, 0),
        clip,
    );
    let _ = dialog.route_mouse_event_to(
        dialog.list_box.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: item_point,
        },
        Point::new(0, 0),
        clip,
    );
    assert!(dialog.cancel_pointer_interaction(dialog.list_box.id()));
    let canceled_second_up = dialog.route_mouse_event_to(
        dialog.list_box.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: item_point,
        },
        Point::new(0, 0),
        clip,
    );
    assert_ne!(canceled_second_up.command_id(), Some(CommandId::OK));

    dialog.window.close_pressed = true;
    dialog.window.zoom_pressed = true;
    assert!(dialog.cancel_pointer_interaction(dialog.id()));
    assert!(!dialog.window.close_pressed);
    assert!(!dialog.window.zoom_pressed);
    assert!(!dialog.cancel_pointer_interaction(WidgetId::new(999)));
}

#[test]
fn list_dialog_draw_cursor_hit_and_focus_use_window_content_coordinates() {
    let mut dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "~I~tems",
        ["Alpha", "Beta"],
        ListDialogOptions::NEW_EDIT_DELETE,
    );
    let clip = Rect::new(0, 0, 80, 30);
    let mut surface = Surface::new(Size::new(80, 30));

    dialog.apply_theme(&Theme::default());
    dialog.draw(
        &mut surface,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        Some(dialog.list_box.id()),
    );

    assert_eq!(surface.get(2, 2).unwrap().symbol, "I");
    assert_eq!(
        dialog.hit_test(Point::new(0, 0), Point::new(0, 0), clip),
        Some(dialog.id())
    );
    assert_eq!(
        dialog.hit_test(Point::new(2, 3), Point::new(0, 0), clip),
        Some(dialog.list_box.id())
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(2, 3), Point::new(0, 0), clip),
        Some(dialog.list_box.id())
    );

    let _ = dialog.handle_button_command(CommandId::EDIT);
    assert_eq!(
        dialog.text_cursor_position(Point::new(0, 0), clip, Some(dialog.list_box.id())),
        Some(Point::new(8, 3))
    );
    dialog.apply_focus_change(Some(dialog.list_box.id()), None);
}

#[test]
fn dialog_button_mnemonic_reaches_button_while_edit_list_box_has_focus() {
    let list_id = WidgetId::new(2);
    let ok_command = CommandId::new(77);
    let mut dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(0, 0, 24, 8))
        .with_child(EditableListBox::with_bounds(
            list_id,
            Rect::new(1, 1, 12, 4),
            ["Alpha", "Beta"],
        ))
        .with_child(
            Button::with_bounds(WidgetId::new(3), Rect::new(14, 1, 8, 2), "~O~K", ok_command)
                .default(),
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8)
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
fn integer_input_with_value_clamps_and_formats_hex() {
    let input = IntegerInput::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), 12, -255, 255)
        .with_display_hex(true)
        .with_value(-31);

    assert_eq!(input.text(), "$-1F");
    assert_eq!(input.value(), Some(-31));
}

#[test]
fn integer_input_accepts_hex_only_after_dollar_prefix() {
    let mut input =
        IntegerInput::with_bounds(WidgetId::new(1), Rect::new(0, 0, 12, 1), 12, -255, 255)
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
fn integer_input_hex_values_and_range_feedback_cover_negative_forms() {
    let mut input =
        IntegerInput::with_bounds(WidgetId::new(1), Rect::new(1, 2, 12, 1), 12, -255, 255)
            .with_help_ctx(77)
            .with_hex_input(true)
            .with_text("-$1F");

    assert_eq!(input.id(), WidgetId::new(1));
    assert_eq!(input.bounds(), Rect::new(1, 2, 12, 1));
    assert_eq!(input.help_ctx(), 77);
    assert_eq!(input.text(), "-$1F");
    assert_eq!(input.value(), Some(-31));
    assert!(input.range_check());
    assert_eq!(input.feedback_for(WidgetId::new(999)), None);

    let feedback = input.set_text_content("$1FF");
    assert!(feedback.is_none());
    assert_eq!(input.value(), Some(0x1FF));
    assert!(!input.range_check());
    assert_eq!(input.first_invalid(), Some(WidgetId::new(1)));
    let feedback = input
        .feedback_for(WidgetId::new(1))
        .expect("invalid range should provide feedback");
    assert_eq!(feedback.source(), Some(WidgetId::new(1)));
    assert_eq!(
        input.input_line.validation_message.as_deref(),
        Some("Value not within range -255($-FF) to 255($FF)")
    );

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Backspace,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(result.is_handled());
    assert_eq!(
        result.feedback(),
        Some(&FeedbackUpdate::ClearFrom(WidgetId::new(1)))
    );
}

#[test]
fn integer_input_blocks_tab_when_value_is_out_of_range() {
    let mut input = IntegerInput::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8, 0, 99)
        .with_text("123");

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
    );

    match result {
        EventResult::Handled {
            focus, feedback, ..
        } => {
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
fn integer_input_blank_eq_zero_normalizes_empty_field_on_tab() {
    let mut input = IntegerInput::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8, 0, 99)
        .with_blank_eq_zero(true);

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
fn browse_input_line_preserves_history_metadata_and_delegates_input_contracts() {
    let mut input = BrowseInputLine::with_bounds(WidgetId::new(1), Rect::new(2, 3, 8, 1), 8, 99)
        .with_help_ctx(123)
        .with_text("secret")
        .with_password(true)
        .with_validator(require_non_empty);
    let clip = Rect::new(0, 0, 20, 10);

    assert_eq!(input.id(), WidgetId::new(1));
    assert_eq!(input.bounds(), Rect::new(2, 3, 8, 1));
    assert_eq!(input.help_ctx(), 123);
    assert_eq!(input.history_id(), 99);
    assert_eq!(input.text(), "secret");
    assert_eq!(
        input.hit_test(Point::new(3, 3), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        input.focus_target_at(Point::new(3, 3), Point::new(0, 0), clip),
        Some(WidgetId::new(1))
    );
    assert_eq!(
        input.text_cursor_position(Point::new(0, 0), clip, Some(WidgetId::new(1))),
        Some(Point::new(3, 3))
    );

    let feedback = input.set_text_content("");
    assert!(matches!(feedback, Some(FeedbackUpdate::Set(_))));
    assert_eq!(input.first_invalid(), Some(WidgetId::new(1)));
    assert_eq!(input.feedback_for(WidgetId::new(999)), None);
    let feedback = input
        .feedback_for(WidgetId::new(1))
        .expect("invalid browse input should provide feedback");
    assert_eq!(feedback.source(), Some(WidgetId::new(1)));

    let result = input.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Char('x'),
            modifiers: Modifiers::default(),
        }),
    );
    assert!(result.is_handled());
    assert_eq!(input.text(), "x");
    assert_eq!(
        result.feedback(),
        Some(&FeedbackUpdate::ClearFrom(WidgetId::new(1)))
    );

    assert_eq!(
        input.route_mouse_event_to(
            WidgetId::new(999),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(3, 3),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );
    input.set_focus_state(true);
    assert_eq!(input.input_line.selection_range(), Some((0, 1)));
}

#[test]
fn string_lookup_validator_requires_final_match() {
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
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
    root.push_child(InputLine::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 8, 1),
        16,
    ));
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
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
    let mut input = InputLine::with_bounds(WidgetId::new(1), Rect::new(0, 0, 16, 1), 16)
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
    let input = InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
        .with_password(true)
        .with_text("secret");
    assert_eq!(input.text(), "secret");

    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(input);

    root.push_child(window);
    let surface = root.render();

    assert_eq!(surface.get(4, 3).unwrap().symbol, "*");
    assert_eq!(surface.get(5, 3).unwrap().symbol, "*");
}

#[test]
fn invalid_input_line_uses_invalid_style() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 6, 1), 6)
            .with_validator(require_non_empty),
    );

    root.push_child(window);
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
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_text("abcd"),
    );

    root.push_child(window);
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
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_text("abcd"),
    );

    root.push_child(window);
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(4, 3),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Drag {
        button: MouseButton::Left,
        position: Point::new(6, 3),
        modifiers: Modifiers::default(),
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
fn plain_mouse_move_does_not_move_input_line_cursor() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 20, 6)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_text("abcd"),
    );

    root.push_child(window);
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(4, 3),
    }));
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 3)));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(7, 3),
    }));

    let _surface = root.render();
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 3)));
}

#[test]
fn focused_input_line_renders_cursor() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 6, 1), 6).with_text("abc"),
    );

    root.push_child(window);
    let surface = root.render();

    assert_eq!(surface.get(4, 3).unwrap().symbol, "a");
    assert_eq!(root.text_cursor_position(), Some(Point::new(4, 3)));
}

#[test]
fn focused_input_line_selects_all_text_focus_behavior() {
    let mut root = Root::new(Rect::new(0, 0, 28, 8));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 18, 5)).with_child(
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_text("abcd"),
        ),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                    .with_text("abcd"),
            )
            .with_child(Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 2, 4, 1),
                "OK",
                CommandId::new(1),
            )),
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
            Label::with_bounds(WidgetId::new(2), Rect::new(1, 1, 10, 1), "~N~ame")
                .with_link(WidgetId::new(3))
                .with_markers(true),
        )
        .with_child(InputLine::with_bounds(
            WidgetId::new(3),
            Rect::new(1, 2, 8, 1),
            8,
        ));

    root.push_child(dialog);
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
            Label::with_bounds(WidgetId::new(2), Rect::new(1, 1, 10, 1), "~N~ame")
                .with_link(WidgetId::new(3)),
        )
        .with_child(InputLine::with_bounds(
            WidgetId::new(3),
            Rect::new(1, 2, 8, 1),
            8,
        ))
        .with_child(Button::with_bounds(
            WidgetId::new(4),
            Rect::new(1, 3, 4, 1),
            "OK",
            CommandId::new(1),
        ));

    root.push_child(window);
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
fn classic_window_button_uses_dialog_face_hotkey_and_window_shadow() {
    let mut root = Root::new(Rect::new(0, 0, 20, 8));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 8, 2),
            "~R~un",
            CommandId::new(42),
        ),
    );

    root.push_child(window);
    let surface = root.render();

    assert_eq!(surface.get(5, 3).unwrap().symbol, "R");
    assert_eq!(
        surface.get(5, 3).unwrap().style,
        Style::new(test_palette_color(11), test_palette_color(2))
            .with_bold(true)
            .with_underline(true)
    );
    assert_eq!(
        surface.get(6, 3).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(
        surface.get(10, 3).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(surface.get(11, 3).unwrap().symbol, "▄");
    assert_eq!(
        surface.get(11, 3).unwrap().style,
        Style::new(test_palette_color(0), test_palette_color(4))
    );
    assert_eq!(surface.get(4, 4).unwrap().symbol, "▀");
    assert_eq!(
        surface.get(4, 4).unwrap().style,
        Style::new(test_palette_color(0), test_palette_color(4))
    );
}

#[test]
fn classic_primary_window_button_roles_match_dialog_button_roles() {
    let theme = Theme::classic();
    let window = theme.window_controls.button;
    let dialog = theme.dialog_controls.button;

    assert_eq!(window.normal_style, dialog.normal_style);
    assert_eq!(window.default_style, dialog.default_style);
    assert_eq!(window.focused_style, dialog.focused_style);
    assert_eq!(window.disabled_style, dialog.disabled_style);
    assert_eq!(window.pressed_style, dialog.pressed_style);
    assert_eq!(window.hotkey_style, dialog.hotkey_style);
    assert_eq!(window.chrome, dialog.chrome);
    assert_eq!(window.default_emphasis, dialog.default_emphasis);
    assert_eq!(window.hotkey_emphasis, dialog.hotkey_emphasis);
    assert_eq!(window.shadows_enabled, dialog.shadows_enabled);
    assert_eq!(
        window.shadow_style,
        Style::new(test_palette_color(0), test_palette_color(4))
    );
    assert_eq!(dialog.shadow_style.background, test_palette_color(7));
}

#[test]
fn color_dialog_button_uses_raised_body_and_shadow() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 6)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 8, 2),
            "OK",
            CommandId::new(1),
        )
        .default(),
    );
    root.push_child(dialog);

    let surface = root.render();

    assert_eq!(surface.get(7, 5).unwrap().symbol, " ");
    assert_eq!(
        surface.get(7, 5).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(
        surface.get(14, 5).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(surface.get(15, 5).unwrap().symbol, "▄");
    assert_eq!(
        surface.get(15, 5).unwrap().style.foreground,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(15, 5).unwrap().style.background,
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
fn color_button_bounds_describe_the_face_and_shadow_overflows_right() {
    let mut button = Button::with_bounds(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 2),
        "Test",
        CommandId::new(1),
    );
    button.apply_control_theme(&Theme::classic().dialog_controls);
    let mut surface = Surface::new(crate::core::Size::new(20, 8));
    let clip = Rect::new(0, 0, 20, 8);

    button.draw(&mut surface, Point::new(0, 0), clip, Point::new(0, 0), None);

    let face_background = test_palette_color(2);
    assert_eq!(surface.get(2, 2).unwrap().style.background, face_background);
    assert_eq!(surface.get(3, 2).unwrap().style.background, face_background);
    assert_eq!(surface.get(4, 2).unwrap().symbol, "T");
    assert_eq!(surface.get(7, 2).unwrap().symbol, "t");
    assert_eq!(surface.get(8, 2).unwrap().style.background, face_background);
    assert_eq!(surface.get(9, 2).unwrap().style.background, face_background);
    assert_eq!(surface.get(10, 2).unwrap().symbol, "▄");
    assert_eq!(
        button.visual_damage_bounds(Rect::new(2, 2, 8, 2)),
        Rect::new(2, 2, 9, 2)
    );
}

#[test]
fn mouse_clicking_color_dialog_cancel_does_not_recurse_into_focused_button() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(ColorDialog::new(WidgetId::new(900), Theme::default()));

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

    assert_eq!(command, Some(CommandId::CANCEL));
}

#[test]
fn pressed_color_button_shifts_and_hides_raised_shadow() {
    let mut button = Button::with_bounds(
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
fn pressed_monochrome_button_shifts_entire_chrome_right() {
    let mut button = Button::with_bounds(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 1),
        "~O~K",
        CommandId::new(1),
    )
    .default();
    button.apply_control_theme(&Theme::monochrome().dialog_controls);
    let clip = Rect::new(0, 0, 20, 8);

    let mut unpressed = Surface::new(crate::core::Size::new(20, 8));
    button.draw(
        &mut unpressed,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        None,
    );
    assert_eq!(unpressed.get(1, 2).unwrap().symbol, " ");
    assert_eq!(unpressed.get(2, 2).unwrap().symbol, "→");
    assert_eq!(unpressed.get(5, 2).unwrap().symbol, "O");
    assert_eq!(unpressed.get(9, 2).unwrap().symbol, "←");
    assert_eq!(unpressed.get(10, 2).unwrap().symbol, " ");
    assert_eq!(
        unpressed.get(5, 2).unwrap().style.foreground,
        test_palette_color(15)
    );
    assert_eq!(
        unpressed.get(6, 2).unwrap().style.foreground,
        test_palette_color(7)
    );
    assert_eq!(
        unpressed.get(2, 2).unwrap().style,
        Style::new(test_palette_color(7), test_palette_color(0))
    );

    let mut focused = Surface::new(crate::core::Size::new(20, 8));
    button.draw(
        &mut focused,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        Some(WidgetId::new(2)),
    );
    assert_eq!(focused.get(1, 2).unwrap().symbol, " ");
    assert_eq!(focused.get(2, 2).unwrap().symbol, "»");
    assert_eq!(focused.get(5, 2).unwrap().symbol, "O");
    assert_eq!(focused.get(6, 2).unwrap().symbol, "K");
    assert_eq!(focused.get(9, 2).unwrap().symbol, "«");
    assert_eq!(focused.get(10, 2).unwrap().symbol, " ");
    assert_eq!(
        focused.get(5, 2).unwrap().style.foreground,
        test_palette_color(15)
    );
    assert_eq!(
        focused.get(6, 2).unwrap().style.foreground,
        test_palette_color(15)
    );
    assert_eq!(
        focused.get(2, 2).unwrap().style,
        Style::new(test_palette_color(15), test_palette_color(0))
    );

    let _ = button.route_event_to(
        WidgetId::new(2),
        &Event::Mouse(MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(2, 2),
        }),
    );
    let mut pressed = Surface::new(crate::core::Size::new(20, 8));
    button.draw(
        &mut pressed,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        Some(WidgetId::new(2)),
    );

    assert_eq!(pressed.get(2, 2).unwrap().symbol, " ");
    assert_eq!(pressed.get(3, 2).unwrap().symbol, "[");
    assert_eq!(pressed.get(6, 2).unwrap().symbol, "O");
    assert_eq!(pressed.get(10, 2).unwrap().symbol, "]");
    assert_eq!(pressed.get(11, 2).unwrap().symbol, " ");
}

#[test]
fn focused_button_suppresses_default_button_visual_marker() {
    let theme = Theme::monochrome();
    let mut default_button = Button::with_bounds(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 1),
        "~O~K",
        CommandId::new(1),
    )
    .default();
    default_button.apply_control_theme(&theme.dialog_controls);
    let mut cancel_button = Button::with_bounds(
        WidgetId::new(3),
        Rect::new(12, 2, 8, 1),
        "~C~ancel",
        CommandId::new(2),
    )
    .cancel();
    cancel_button.apply_control_theme(&theme.dialog_controls);
    let buttons = vec![default_button, cancel_button];
    let mut surface = Surface::new(crate::core::Size::new(24, 8));

    super::buttons::draw_button_group(
        &buttons,
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 24, 8),
        Point::new(0, 0),
        Some(WidgetId::new(3)),
    );

    assert_eq!(surface.get(1, 2).unwrap().symbol, " ");
    assert_eq!(surface.get(2, 2).unwrap().symbol, "[");
    assert_eq!(surface.get(9, 2).unwrap().symbol, "]");
    assert_eq!(surface.get(11, 2).unwrap().symbol, " ");
    assert_eq!(surface.get(12, 2).unwrap().symbol, "»");
    assert_eq!(
        surface.get(12, 2).unwrap().style,
        theme.dialog_controls.button.focused_style
    );
    assert_eq!(surface.get(19, 2).unwrap().symbol, "«");
    assert_eq!(
        surface.get(19, 2).unwrap().style,
        theme.dialog_controls.button.focused_style
    );
    assert_eq!(surface.get(20, 2).unwrap().symbol, " ");
}

#[test]
fn monochrome_default_button_markers_match_default_body_style() {
    let theme = Theme::monochrome();
    let mut button = Button::with_bounds(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 1),
        "~O~K",
        CommandId::new(1),
    )
    .default();
    button.apply_control_theme(&theme.dialog_controls);
    let mut surface = Surface::new(crate::core::Size::new(20, 8));

    button.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 20, 8),
        Point::new(0, 0),
        None,
    );

    let expected = theme
        .dialog_controls
        .button
        .default_emphasis
        .apply(theme.dialog_controls.button.default_style);
    assert_eq!(surface.get(2, 2).unwrap().symbol, "→");
    assert_eq!(surface.get(2, 2).unwrap().style, expected);
    assert_eq!(surface.get(9, 2).unwrap().symbol, "←");
    assert_eq!(surface.get(9, 2).unwrap().style, expected);
    assert_eq!(surface.get(6, 2).unwrap().style, expected);
}

#[test]
fn disabled_monochrome_button_uses_gray_body_with_black_text() {
    let mut button = Button::with_bounds(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 1),
        "~O~K",
        CommandId::new(1),
    )
    .default();
    button.apply_control_theme(&Theme::monochrome().dialog_controls);
    button.set_disabled(true);

    let mut surface = Surface::new(crate::core::Size::new(20, 8));
    button.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 20, 8),
        Point::new(0, 0),
        None,
    );

    let disabled_style = Style::new(test_palette_color(0), test_palette_color(7));
    assert_eq!(surface.get(2, 2).unwrap().symbol, "[");
    assert_eq!(surface.get(2, 2).unwrap().style, disabled_style);
    assert_eq!(surface.get(5, 2).unwrap().symbol, "O");
    assert_eq!(surface.get(5, 2).unwrap().style, disabled_style);
    assert_eq!(surface.get(6, 2).unwrap().symbol, "K");
    assert_eq!(surface.get(6, 2).unwrap().style, disabled_style);
    assert_eq!(surface.get(9, 2).unwrap().symbol, "]");
    assert_eq!(surface.get(9, 2).unwrap().style, disabled_style);
}

#[test]
fn monochrome_window_button_mnemonic_remains_visible_normally_and_when_focused() {
    let mut button = Button::with_bounds(
        WidgetId::new(2),
        Rect::new(2, 2, 8, 1),
        "~R~un",
        CommandId::new(1),
    );
    button.apply_control_theme(&Theme::monochrome().window_controls);
    let clip = Rect::new(0, 0, 20, 8);

    let mut normal = Surface::new(crate::core::Size::new(20, 8));
    button.draw(&mut normal, Point::new(0, 0), clip, Point::new(0, 0), None);
    let normal_mnemonic = normal.get(4, 2).unwrap();
    assert_eq!(normal_mnemonic.symbol, "R");
    assert_eq!(
        normal_mnemonic.style,
        Style::new(test_palette_color(15), test_palette_color(0))
    );

    let mut focused = Surface::new(crate::core::Size::new(20, 8));
    button.draw(
        &mut focused,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        Some(WidgetId::new(2)),
    );
    let focused_mnemonic = focused.get(4, 2).unwrap();
    assert_eq!(focused_mnemonic.symbol, "R");
    assert_eq!(
        focused_mnemonic.style,
        Style::new(test_palette_color(15), test_palette_color(0))
    );
    assert_ne!(focused_mnemonic.style, focused.get(5, 2).unwrap().style);
}

#[test]
fn mouse_hold_tracks_pressed_visual_inside_and_outside_button() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Theme", Rect::new(4, 2, 18, 7)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 8, 2),
            "OK",
            CommandId::new(1),
        )
        .default(),
    );
    root.push_child(dialog);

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
    assert_eq!(
        released_surface.get(14, 5).unwrap().style.background,
        test_palette_color(2)
    );
    assert_eq!(released_surface.get(15, 5).unwrap().symbol, "▄");
    assert_eq!(released_surface.get(16, 5).unwrap().symbol, " ");
    assert_eq!(
        released_surface.get(16, 5).unwrap().style.background,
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
        Button::with_bounds(WidgetId::new(2), Rect::new(2, 2, 8, 2), "OK", command).default(),
    );
    root.push_child(dialog);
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
        Button::with_bounds(WidgetId::new(2), Rect::new(2, 2, 8, 2), "~O~K", command).default(),
    );
    root.push_child(dialog);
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8).with_help_ctx(10),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .with_help_ctx(20),
        );

    root.push_child(window);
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
fn command_set_helpers_cover_default_enabled_and_sparse_commands() {
    let mut disabled_by_default = super::commands::default_command_set();
    let sparse = CommandId::new(129);

    assert!(!super::commands::command_set_contains(
        &disabled_by_default,
        false,
        sparse
    ));
    assert!(super::commands::command_set_insert(
        &mut disabled_by_default,
        false,
        sparse
    ));
    assert!(!super::commands::command_set_insert(
        &mut disabled_by_default,
        false,
        sparse
    ));
    assert!(super::commands::command_set_contains(
        &disabled_by_default,
        false,
        sparse
    ));
    assert!(super::commands::command_set_remove(
        &mut disabled_by_default,
        false,
        sparse
    ));
    assert!(!super::commands::command_set_remove(
        &mut disabled_by_default,
        false,
        sparse
    ));

    let mut enabled_by_default = Vec::new();
    assert!(super::commands::command_set_contains(
        &enabled_by_default,
        true,
        sparse
    ));
    assert!(super::commands::command_set_remove(
        &mut enabled_by_default,
        true,
        sparse
    ));
    assert!(!super::commands::command_set_contains(
        &enabled_by_default,
        true,
        sparse
    ));
}

#[test]
fn menu_bar_draws_on_top_row_and_reserves_content_space() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::new(
        "File",
        CommandId::new(1),
        200,
    )]));
    let window = Window::new(WidgetId::new(1), "Main", Rect::new(0, 1, 12, 5)).with_child(
        Label::with_bounds(WidgetId::new(2), Rect::new(1, 1, 5, 1), "Hello"),
    );
    root.push_child(window);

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
    root.push_child(Dialog::new(
        WidgetId::new(1),
        "Dialog",
        Rect::new(2, 2, 20, 6),
    ));

    root.set_bounds(Rect::new(0, 0, 100, 30));

    let dialog_bounds = root.children[0].bounds();
    assert_eq!(dialog_bounds, Rect::new(40, 12, 20, 6));
}

#[test]
fn root_resize_keeps_window_frame_reachable() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(Window::new(
        WidgetId::new(1),
        "Main",
        Rect::new(70, 20, 20, 6),
    ));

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
        Dialog::new(WidgetId::new(1), "Confirm", Rect::new(1, 1, 20, 6)).with_child(
            Button::with_bounds(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        ),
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
fn active_menu_uses_classic_selected_palette_colors() {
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
        vec![MenuItem::new("Cu~t~", CommandId::CUT, 210)],
    )]));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));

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
        vec![MenuItem::new("Cu~t~", CommandId::CUT, 210)],
    )]));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));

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
        Dialog::new(WidgetId::new(1), "Confirm", Rect::new(2, 2, 24, 7)).with_child(
            Button::with_bounds(
                WidgetId::new(2),
                Rect::new(1, 2, 8, 1),
                "OK",
                CommandId::new(10),
            ),
        ),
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

    root.push_child(window);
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 1, 16, 6),
    ));
    root.push_child(
        Dialog::new(WidgetId::new(3), "Dialog", Rect::new(12, 8, 20, 7)).with_child(
            InputLine::with_bounds(WidgetId::new(4), Rect::new(2, 2, 10, 1), 10),
        ),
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 1, 16, 6),
    ));
    root.push_child(
        Dialog::new(WidgetId::new(3), "Dialog", Rect::new(12, 8, 20, 7)).with_child(
            InputLine::with_bounds(WidgetId::new(4), Rect::new(2, 2, 10, 1), 10),
        ),
    );

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(root.is_command_enabled(CommandId::NEXT));
    assert!(root.is_command_enabled(CommandId::PREV));

    assert_eq!(root.handle_event(&Event::Command(CommandId::NEXT)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    assert_eq!(root.handle_event(&Event::Command(CommandId::NEXT)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(4)));

    assert_eq!(root.handle_event(&Event::Command(CommandId::PREV)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(2)));

    assert_eq!(root.handle_event(&Event::Command(CommandId::PREV)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn next_and_prev_commands_require_window_like_focus() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Editor::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 20, 4),
        "text",
    ));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert!(!root.is_command_enabled(CommandId::NEXT));
    assert!(!root.is_command_enabled(CommandId::PREV));

    root.push_child(Window::new(
        WidgetId::new(2),
        "Window",
        Rect::new(25, 1, 18, 6),
    ));
    root.set_focus(WidgetId::new(2));

    assert_eq!(root.focused(), Some(WidgetId::new(2)));
    assert!(root.is_command_enabled(CommandId::NEXT));
    assert!(root.is_command_enabled(CommandId::PREV));
}

#[test]
fn next_and_prev_commands_do_not_escape_modal_view() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    assert!(
        root.begin_modal(
            Dialog::new(WidgetId::new(2), "Modal", Rect::new(12, 8, 20, 7))
                .with_child(InputLine::with_bounds(
                    WidgetId::new(3),
                    Rect::new(2, 2, 10, 1),
                    10
                ))
                .into(),
        )
    );

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(root.handle_event(&Event::Command(CommandId::NEXT)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(root.handle_event(&Event::Command(CommandId::PREV)), None);
    assert_eq!(root.focused(), Some(WidgetId::new(3)));
}

#[test]
fn top_level_activation_brings_view_to_front() {
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 22, 8)));
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(8, 3, 22, 8)));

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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 22, 8)));
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(8, 3, 22, 8)));

    root.set_focus(WidgetId::new(1));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
    assert_eq!(root.children[0].id(), WidgetId::new(2));
    assert_eq!(root.children[1].id(), WidgetId::new(1));
}

#[test]
fn arrow_keys_do_not_move_focus_between_top_level_views() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 1, 16, 6),
    ));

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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 1, 10, 1), 10).with_text("abc"),
        )
        .with_child(RadioButtons::with_bounds(
            WidgetId::new(3),
            Rect::new(2, 3, 14, 2),
            ["~O~ne", "~T~wo"],
        ));

    root.push_child(dialog);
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
        .with_child(Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "One",
            CommandId::new(10),
        ))
        .with_child(Button::with_bounds(
            WidgetId::new(3),
            Rect::new(1, 2, 6, 1),
            "Two",
            CommandId::new(120),
        ));

    root.push_child(window);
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
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "Run",
            CommandId::new(42),
        ),
    );

    root.push_child(window);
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
        .with_child(Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "One",
            CommandId::new(10),
        ))
        .with_child(Button::with_bounds(
            WidgetId::new(3),
            Rect::new(1, 2, 6, 1),
            "Two",
            CommandId::new(120),
        ));

    root.push_child(window);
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
            Button::with_bounds(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(10, 1, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
        );

    root.push_child(dialog);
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
        .with_child(Label::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 8, 1),
            "Prompt",
        ))
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty)
                .with_text("ok"),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
        );

    root.push_child(dialog);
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
        );

    root.push_child(dialog);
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
        );

    root.push_child(dialog);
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        );

    root.push_child(dialog);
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        );

    root.push_child(dialog);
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
            InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8)
                .with_validator(require_non_empty),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(1, 3, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(10, 3, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
        );

    root.push_child(dialog);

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
            Button::with_bounds(
                WidgetId::new(2),
                Rect::new(1, 1, 6, 1),
                "OK",
                CommandId::new(10),
            )
            .default(),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(3),
                Rect::new(10, 1, 10, 1),
                "Cancel",
                CommandId::new(120),
            )
            .cancel(),
        );

    root.push_child(dialog);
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
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default(),
    );

    root.push_child(dialog);
    root.set_focus(WidgetId::new(4));
    let surface = root.render();

    assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
    assert_eq!(surface.get(4, 1).unwrap().symbol, "▪");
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
fn modeless_dialog_frame_close_click_removes_dialog() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default(),
    );

    root.push_child(dialog);
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(4, 1),
    }));
    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(4, 1),
    }));

    assert_eq!(command, None);
    assert!(root.children.is_empty());
}

#[test]
fn modal_dialog_frame_close_click_emits_cancel_result() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default(),
    );

    assert!(root.begin_modal(dialog.into()));
    let close_point = Point::new(
        root.children[0].bounds().left() + 3,
        root.children[0].bounds().top(),
    );
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: close_point,
    }));
    let command = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: close_point,
    }));

    assert_eq!(command, Some(CommandId::CANCEL));
    assert_eq!(root.modal_child(), Some(WidgetId::new(1)));
}

#[test]
fn status_line_close_command_removes_modeless_dialog_shell() {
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
            CommandId::CLOSE,
        )],
    )));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default(),
    );
    root.push_child(dialog);

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Function(3),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert!(root.children.is_empty());
}

#[test]
fn mouse_dragging_dialog_by_top_row_moves_it_and_uses_drag_frame() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default(),
    );
    root.push_child(dialog);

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
fn dark_dialog_dragging_keeps_dialog_background() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.set_theme(Theme::dark());
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);

    let active_surface = root.render();
    let active_frame = active_surface.get(1, 1).unwrap();
    assert_eq!(active_frame.symbol, "╔");
    assert_eq!(active_frame.style.foreground, Color::Rgb(0xFF, 0xFF, 0xFF));
    assert_eq!(active_frame.style.background, Color::Rgb(0x2D, 0x2D, 0x30));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(8, 1),
    }));
    let dragged_surface = root.render();
    let dragged_frame = dragged_surface.get(1, 1).unwrap();

    assert_eq!(dragged_frame.symbol, "┌");
    assert_eq!(dragged_frame.style.foreground, Color::Rgb(0x89, 0xD1, 0x85));
    assert_eq!(
        dragged_frame.style.background,
        active_frame.style.background
    );
    assert_ne!(dragged_frame.style.background, Color::Rgb(0x26, 0x4F, 0x78));
    assert_eq!(dragged_surface.get(1, 2).unwrap().symbol, "│");
    assert_eq!(
        dragged_surface.get(1, 2).unwrap().style.foreground,
        Color::Rgb(0x89, 0xD1, 0x85)
    );
    assert_eq!(dragged_surface.get(2, 5).unwrap().symbol, "─");
    assert_eq!(
        dragged_surface.get(2, 5).unwrap().style.foreground,
        Color::Rgb(0x89, 0xD1, 0x85)
    );

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Up {
        button: MouseButton::Left,
        position: Point::new(8, 1),
    }));
    let released_frame = root.render().get(1, 1).unwrap().clone();
    assert_eq!(released_frame.symbol, "╔");
    assert_eq!(released_frame.style, active_frame.style);
}

#[test]
fn ctrl_f5_enters_dialog_keyboard_move_mode_and_enter_commits() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);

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
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);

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
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);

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
    root.set_theme(Theme::dark());
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(20, 10, 20, 6),
    ));

    let active_frame = root.render().get(20, 10).unwrap().clone();
    assert_eq!(active_frame.symbol, "╔");

    let _ = root.handle_event(&Event::Command(CommandId::RESIZE));
    let dragging_frame = root.render().get(20, 10).unwrap().clone();
    assert_eq!(dragging_frame.symbol, "┌");
    assert_eq!(
        dragging_frame.style.foreground,
        Color::Rgb(0x89, 0xD1, 0x85)
    );
    assert_eq!(
        dragging_frame.style.background,
        active_frame.style.background
    );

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

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    let committed_frame = root.render().get(12, 2).unwrap().clone();
    assert_eq!(committed_frame.symbol, "╔");
    assert_eq!(committed_frame.style, active_frame.style);
}

#[test]
fn keyboard_resize_ctrl_shift_arrows_resize_window_in_both_axes() {
    let mut root = Root::new(Rect::new(0, 0, 60, 24));
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(20, 10, 20, 6),
    ));

    let _ = root.handle_event(&Event::Command(CommandId::RESIZE));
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
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(4, 2, 20, 6),
    ));

    let _ = root.handle_event(&Event::Command(CommandId::ZOOM));
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 50, 16));

    let _ = root.handle_event(&Event::Command(CommandId::RESIZE));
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

    let _ = root.handle_event(&Event::Command(CommandId::ZOOM));
    assert_eq!(root.children[0].bounds(), Rect::new(4, 2, 20, 6));
}

#[test]
fn recentering_dialog_keeps_it_fully_inside_desktop() {
    let mut dialog = Dialog::new(WidgetId::new(1), "Centered", Rect::new(0, 0, 16, 6));

    dialog.recenter_within(Rect::new(0, 0, 40, 20));
    assert_eq!(dialog.bounds(), Rect::new(12, 7, 16, 6));

    dialog.recenter_within(Rect::new(3, 2, 8, 4));
    assert_eq!(dialog.bounds(), Rect::new(3, 2, 8, 4));
}

#[test]
fn dragging_recentered_dialog_uses_updated_desktop_bounds() {
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(2, 1, 34, 8)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);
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
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(10, 3, 16, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);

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
    let dialog = Dialog::new(WidgetId::new(1), "Dialog", Rect::new(10, 3, 16, 5)).with_child(
        InputLine::with_bounds(WidgetId::new(2), Rect::new(1, 1, 8, 1), 8),
    );
    root.push_child(dialog);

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
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 6, 1),
            "OK",
            CommandId::new(10),
        )
        .default(),
    );

    root.push_child(dialog);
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
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6)).with_child(
        StaticText::with_bounds(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window"),
    );

    root.push_child(window);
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
        .with_child(StaticText::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 8, 1),
            "Window",
        ));

    root.push_child(window);
    let surface = root.render();

    assert_eq!(surface.get(14, 1).unwrap().symbol, "3");
    assert_eq!(
        surface.get(14, 1).unwrap().style.background,
        test_palette_color(4)
    );
}

#[test]
fn active_window_uses_classic_two_cell_green_grow_marker() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6)).with_child(
        StaticText::with_bounds(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window"),
    );

    root.push_child(window);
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
fn standard_scrollbars_draw_in_classic_window_frame_positions() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let mut window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_standard_scrollbar(StandardScrollBarOptions::horizontal())
        .with_standard_scrollbar(StandardScrollBarOptions::vertical());
    window.set_scrollbar_params(ScrollBarOrientation::Horizontal, 5, 0, 10, 3, 1);
    window.set_scrollbar_params(ScrollBarOrientation::Vertical, 8, 0, 20, 5, 1);
    root.push_child(window);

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
    root.push_child(window);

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
    root.push_child(window);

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
fn standard_scrollbar_direct_keyboard_drag_and_disabled_track_paths() {
    let theme = Theme::default();
    let mut passive = super::scrollbar::StandardScrollBar::new(
        StandardScrollBarOptions::horizontal(),
        &theme,
        ControlThemeContext::Desktop,
    );
    passive.set_params(5, 0, 10, 3, 1);
    assert!(!passive.handle_key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(passive.value, 5);

    let mut vertical = super::scrollbar::StandardScrollBar::new(
        StandardScrollBarOptions::vertical().with_keyboard(),
        &theme,
        ControlThemeContext::Desktop,
    );
    vertical.set_params(5, 0, 10, 4, 2);
    assert!(vertical.handle_key(KeyEvent {
        code: KeyCode::PageDown,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(vertical.value, 9);
    assert!(vertical.handle_key(KeyEvent {
        code: KeyCode::End,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(vertical.value, 10);
    assert!(vertical.handle_key(KeyEvent {
        code: KeyCode::PageUp,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(vertical.value, 6);
    assert!(vertical.handle_key(KeyEvent {
        code: KeyCode::Home,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(vertical.value, 0);
    assert!(!vertical.handle_key(KeyEvent {
        code: KeyCode::Left,
        modifiers: Modifiers::default(),
    }));

    let mut surface = Surface::new(Size::new(1, 5));
    vertical.set_params(0, 0, 0, 1, 1);
    vertical.draw(
        &mut surface,
        Rect::new(0, 0, 1, 5),
        Rect::new(0, 0, 1, 5),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(0, 1).unwrap().symbol, "▓");

    vertical.set_params(2, 0, 10, 4, 1);
    assert!(!vertical.handle_mouse(
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(4, 4),
        },
        Rect::new(0, 0, 1, 8),
    ));
    assert!(vertical.handle_mouse(
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(0, 2),
        },
        Rect::new(0, 0, 1, 8),
    ));
    assert_eq!(
        vertical.drag,
        Some(super::scrollbar::ScrollBarDrag::Indicator)
    );
    assert!(vertical.handle_mouse(
        MouseEvent::Drag {
            button: MouseButton::Left,
            position: Point::new(0, 7),
            modifiers: Modifiers::default(),
        },
        Rect::new(0, 0, 1, 8),
    ));
    assert_eq!(vertical.value, 10);
    assert!(vertical.handle_mouse(
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(0, 0),
        },
        Rect::new(0, 0, 1, 8),
    ));
    assert_eq!(vertical.drag, None);
    assert_eq!(vertical.value, 0);
}

#[test]
fn bound_scroller_syncs_standard_scrollbars_and_scrolls_vertically() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(1, 1, 20, 6))
        .with_standard_scrollbar(StandardScrollBarOptions::vertical().with_keyboard())
        .with_child(
            Scroller::with_bounds(
                WidgetId::new(2),
                Rect::new(0, 0, 16, 4),
                "row0\nrow1\nrow2\nrow3\nrow4\nrow5",
            )
            .with_vertical_standard_scrollbar(),
        );
    root.push_child(window);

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
            Scroller::with_bounds(
                WidgetId::new(2),
                Rect::new(0, 0, 18, 4),
                "0123456789ABCDEFGHIJKLMN",
            )
            .with_horizontal_standard_scrollbar(),
        );
    root.push_child(window);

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
        Scroller::with_bounds(
            WidgetId::new(2),
            Rect::new(0, 0, 16, 4),
            "row0\nrow1\nrow2\nrow3\nrow4",
        ),
    );
    root.push_child(window);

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
            Scroller::with_bounds(
                WidgetId::new(2),
                Rect::new(0, 0, 4, 2),
                "0123456789ABCDEFGHIJ",
            )
            .with_horizontal_standard_scrollbar(),
        );
    root.push_child(window);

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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha\nbeta\ngamma",
    );
    root.push_child(edit_window);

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
fn dark_edit_window_dragging_indicator_matches_green_frame() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    root.set_theme(Theme::dark());
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha\nbeta\ngamma",
    ));

    let active = root.render();
    assert_eq!(active.get(3, 8).unwrap().symbol, "═");
    assert_eq!(
        active.get(3, 8).unwrap().style.foreground,
        Color::Rgb(0xFF, 0xFF, 0xFF)
    );

    let _ = root.handle_event(&Event::Command(CommandId::RESIZE));
    let dragging = root.render();
    for x in 3..17 {
        let cell = dragging.get(x, 8).unwrap();
        assert_eq!(cell.style.foreground, Color::Rgb(0x89, 0xD1, 0x85));
        assert_eq!(cell.style.background, Color::Rgb(0x22, 0x22, 0x24));
    }
    assert_eq!(dragging.get(3, 8).unwrap().symbol, "─");

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));
    let restored = root.render();
    assert_eq!(restored.get(3, 8).unwrap().symbol, "═");
    assert_eq!(
        restored.get(3, 8).unwrap().style.foreground,
        Color::Rgb(0xFF, 0xFF, 0xFF)
    );
}

#[test]
fn monochrome_edit_window_dragging_indicator_uses_bright_foreground() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    root.set_theme(Theme::monochrome());
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha\nbeta\ngamma",
    ));

    let _ = root.handle_event(&Event::Command(CommandId::RESIZE));
    let dragging = root.render();
    for x in 3..17 {
        let cell = dragging.get(x, 8).unwrap();
        assert_eq!(cell.style.foreground, test_palette_color(15));
        assert_eq!(cell.style.background, test_palette_color(0));
    }
    assert_eq!(dragging.get(3, 8).unwrap().symbol, "─");
}

#[test]
fn edit_window_indicator_shows_modified_flag_after_edit() {
    let mut root = Root::new(Rect::new(0, 0, 50, 20));
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window);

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
        FileEditor::from_path_with_bounds(WidgetId::new(1), Rect::new(0, 0, 20, 4), &source_path)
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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window);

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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window);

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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window);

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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    );
    root.push_child(edit_window);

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
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha\nbeta",
    );
    root.push_child(edit_window);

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
    root.push_child(Editor::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 12, 3),
        "",
    ));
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
fn editor_syntax_highlighting_respects_comment_and_string_context() {
    let mut root = Root::new(Rect::new(0, 0, 40, 8));
    root.push_child(
        Editor::with_bounds(
            WidgetId::new(1),
            Rect::new(1, 1, 30, 5),
            "/* struct\nstruct */\n\"struct\"\nstruct Real",
        )
        .with_syntax_highlighter(RustLikeSyntaxHighlighter),
    );
    root.set_focus(WidgetId::new(1));

    let surface = root.render();

    assert_eq!(
        surface.get(4, 1).unwrap().style.foreground,
        test_palette_color(7),
        "keyword inside opening block comment uses comment color"
    );
    assert_eq!(
        surface.get(1, 2).unwrap().style.foreground,
        test_palette_color(7),
        "keyword inside continuing block comment uses comment color"
    );
    assert_eq!(
        surface.get(2, 3).unwrap().style.foreground,
        test_palette_color(10),
        "keyword inside string uses string color"
    );
    assert_eq!(
        surface.get(1, 4).unwrap().style.foreground,
        test_palette_color(11),
        "keyword in normal code uses keyword color"
    );
}

#[test]
fn editor_syntax_cache_retokenizes_following_lines_when_block_state_changes() {
    let mut root = Root::new(Rect::new(0, 0, 40, 8));
    root.push_child(
        Editor::with_bounds(
            WidgetId::new(1),
            Rect::new(1, 1, 30, 4),
            "/* struct\nstruct */",
        )
        .with_syntax_highlighter(RustLikeSyntaxHighlighter),
    );
    root.set_focus(WidgetId::new(1));

    let before = root.render();
    assert_eq!(
        before.get(1, 2).unwrap().style.foreground,
        test_palette_color(7)
    );

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Delete,
        modifiers: Modifiers::default(),
    }));

    let after = root.render();
    assert_eq!(
        after.get(1, 2).unwrap().style.foreground,
        test_palette_color(11)
    );
}

#[test]
fn editor_syntax_highlighting_uses_custom_parent_scope_before_role_fallback() {
    let mut root = Root::new(Rect::new(0, 0, 20, 5));
    root.push_child(
        Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 10, 1), "a,b")
            .with_syntax_highlighter(CommaHighlighter)
            .with_syntax_scope_style(SyntaxScopeStyleRule::new(
                "csv.delimiter",
                SyntaxScopeStyle::new(SyntaxColorHint::Accent(SyntaxAccent::Cyan)),
            )),
    );

    let surface = root.render();

    assert_eq!(surface.get(2, 1).unwrap().symbol, ",");
    assert_eq!(
        surface.get(2, 1).unwrap().style.foreground,
        test_palette_color(14)
    );
}

#[test]
fn editor_syntax_highlighting_uses_dark_accent_mapping() {
    let mut root = Root::new(Rect::new(0, 0, 20, 5));
    root.set_theme(Theme::dark());
    root.push_child(
        Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 10, 1), "a,b")
            .with_syntax_highlighter(CommaHighlighter)
            .with_syntax_scope_style(SyntaxScopeStyleRule::new(
                "csv.delimiter",
                SyntaxScopeStyle::new(SyntaxColorHint::Accent(SyntaxAccent::Cyan)),
            )),
    );

    let surface = root.render();

    assert_eq!(
        surface.get(2, 1).unwrap().style.foreground,
        Color::Rgb(0x4E, 0xC9, 0xB0)
    );
}

#[test]
fn editor_syntax_highlighting_degrades_custom_colors_in_monochrome() {
    let mut root = Root::new(Rect::new(0, 0, 20, 5));
    root.set_theme(Theme::monochrome());
    root.push_child(
        Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 10, 1), "a,b")
            .with_syntax_highlighter(CommaHighlighter)
            .with_syntax_scope_style(SyntaxScopeStyleRule::new(
                "csv.delimiter",
                SyntaxScopeStyle::new(SyntaxColorHint::Color(Color::Rgb(0xFF, 0x00, 0x00))),
            )),
    );

    let surface = root.render();

    assert_eq!(surface.get(2, 1).unwrap().symbol, ",");
    assert_eq!(
        surface.get(2, 1).unwrap().style.foreground,
        test_palette_color(8)
    );

    let mut root = Root::new(Rect::new(0, 0, 20, 5));
    root.set_theme(Theme::monochrome());
    root.push_child(
        Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 10, 1), "a,b")
            .with_syntax_highlighter(CommaHighlighter)
            .with_syntax_scope_style(SyntaxScopeStyleRule::new(
                "csv.delimiter",
                SyntaxScopeStyle::new(SyntaxColorHint::Color(Color::Rgb(0x00, 0x00, 0x00))),
            )),
    );

    let surface = root.render();

    assert_eq!(surface.get(2, 1).unwrap().symbol, ",");
    assert_eq!(
        surface.get(2, 1).unwrap().style.foreground,
        test_palette_color(8)
    );
}

#[test]
fn monochrome_syntax_theme_never_resolves_black_foreground() {
    let syntax = Theme::monochrome().desktop_controls.editor.syntax;
    let styles = [
        syntax.role(SyntaxRole::Text),
        syntax.role(SyntaxRole::Keyword),
        syntax.role(SyntaxRole::TypeName),
        syntax.role(SyntaxRole::Function),
        syntax.role(SyntaxRole::Variable),
        syntax.role(SyntaxRole::String),
        syntax.role(SyntaxRole::Number),
        syntax.role(SyntaxRole::Comment),
        syntax.role(SyntaxRole::Operator),
        syntax.role(SyntaxRole::Punctuation),
        syntax.role(SyntaxRole::Delimiter),
        syntax.accent(SyntaxAccent::Red),
        syntax.accent(SyntaxAccent::Orange),
        syntax.accent(SyntaxAccent::Yellow),
        syntax.accent(SyntaxAccent::Green),
        syntax.accent(SyntaxAccent::Cyan),
        syntax.accent(SyntaxAccent::Blue),
        syntax.accent(SyntaxAccent::Purple),
        syntax.accent(SyntaxAccent::Gray),
    ];

    for style in styles {
        assert_ne!(style.foreground, test_palette_color(0));
        assert!(
            style.foreground == test_palette_color(8) || style.foreground == test_palette_color(15)
        );
    }
}

#[test]
fn selected_editor_syntax_keeps_selection_background_and_style() {
    let mut root = Root::new(Rect::new(0, 0, 30, 5));
    root.push_child(
        Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 12, 2), "fn main")
            .with_syntax_highlighter(RustLikeSyntaxHighlighter),
    );
    root.set_focus(WidgetId::new(1));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(1, 1),
    }));
    let _ = root.handle_event(&Event::Mouse(MouseEvent::Drag {
        button: MouseButton::Left,
        position: Point::new(3, 1),
        modifiers: Modifiers::default(),
    }));

    let surface = root.render();
    let selected = surface.get(1, 1).unwrap();
    assert_eq!(selected.symbol, "f");
    assert_eq!(
        selected.style,
        Theme::default().desktop_controls.editor.selection_style
    );
}

#[test]
fn editor_syntax_highlighting_respects_wide_grapheme_cells() {
    let mut root = Root::new(Rect::new(0, 0, 30, 5));
    root.push_child(
        Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 12, 2), "😶‍🌫️")
            .with_syntax_highlighter(WholeLineHighlighter {
                scope: None,
                role: SyntaxRole::String,
                accent: SyntaxAccent::Green,
            }),
    );

    let surface = root.render();
    let cell = surface.get(1, 1).unwrap();
    assert_eq!(cell.symbol, "😶‍🌫️");
    assert_eq!(cell.style.foreground, test_palette_color(10));
}

#[test]
fn editor_syntax_highlighter_can_be_replaced_and_cleared() {
    let mut editor = Editor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 10, 1), "token")
        .with_syntax_highlighter(WholeLineHighlighter {
            scope: None,
            role: SyntaxRole::Keyword,
            accent: SyntaxAccent::Yellow,
        });
    let mut surface = Surface::new(Size::new(12, 3));
    editor.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 3),
        Point::new(0, 0),
        Some(WidgetId::new(1)),
    );
    assert_eq!(
        surface.get(1, 1).unwrap().style.foreground,
        test_palette_color(11)
    );

    editor.set_syntax_highlighter(WholeLineHighlighter {
        scope: None,
        role: SyntaxRole::String,
        accent: SyntaxAccent::Green,
    });
    let mut surface = Surface::new(Size::new(12, 3));
    editor.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 3),
        Point::new(0, 0),
        Some(WidgetId::new(1)),
    );
    assert_eq!(
        surface.get(1, 1).unwrap().style.foreground,
        test_palette_color(10)
    );

    editor.clear_syntax_highlighter();
    let mut surface = Surface::new(Size::new(12, 3));
    editor.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 3),
        Point::new(0, 0),
        Some(WidgetId::new(1)),
    );
    assert_eq!(
        surface.get(1, 1).unwrap().style,
        Theme::default().window_controls.editor.focused_style
    );
}

#[test]
fn file_editor_and_edit_window_delegate_syntax_highlighting() {
    let file_editor = FileEditor::with_bounds(WidgetId::new(1), Rect::new(1, 1, 10, 1), "fn")
        .with_syntax_highlighter(RustLikeSyntaxHighlighter);
    let mut surface = Surface::new(Size::new(12, 3));
    file_editor.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 12, 3),
        Point::new(0, 0),
        Some(WidgetId::new(1)),
    );
    assert_eq!(
        surface.get(1, 1).unwrap().style.foreground,
        test_palette_color(11)
    );

    let mut edit_window =
        EditWindow::with_bounds(WidgetId::new(10), "Edit", Rect::new(1, 1, 18, 6), "fn")
            .with_syntax_highlighter(RustLikeSyntaxHighlighter);
    edit_window.apply_theme(&Theme::default());
    let mut surface = Surface::new(Size::new(24, 10));
    edit_window.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 24, 10),
        Point::new(0, 0),
        Some(edit_window.editor_id()),
    );
    assert_eq!(
        surface.get(2, 2).unwrap().style.foreground,
        test_palette_color(11)
    );
}

#[test]
fn plain_mouse_move_does_not_move_editor_cursor() {
    let mut root = Root::new(Rect::new(0, 0, 30, 8));
    root.push_child(Editor::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 12, 3),
        "abcd",
    ));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Down {
        button: MouseButton::Left,
        position: Point::new(2, 1),
    }));
    assert_eq!(root.text_cursor_position(), Some(Point::new(2, 1)));

    let _ = root.handle_event(&Event::Mouse(MouseEvent::Move {
        position: Point::new(5, 1),
    }));

    assert_eq!(root.text_cursor_position(), Some(Point::new(2, 1)));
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
fn special_char_dialog_switches_pages_and_navigates_emoji_grid() {
    let mut dialog = SpecialCharDialog::new(WidgetId::new(100)).with_help_ctx(5150);

    assert_eq!(dialog.help_ctx(), 5150);
    assert_eq!(dialog.first_focusable(), Some(WidgetId::new(101)));
    assert!(dialog.selected_text().is_some());

    let switch = dialog.route_event_to(
        WidgetId::new(101),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );
    assert_eq!(switch.focus(), Some(WidgetId::new(103)));

    let mut focusable = Vec::new();
    dialog.collect_focusable_ids(&mut focusable);
    assert_eq!(focusable[0], WidgetId::new(103));
    assert_eq!(focusable[1], WidgetId::new(104));
    let first_emoji = dialog.selected_text();

    let move_right = dialog.route_event_to(
        WidgetId::new(104),
        &Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(move_right.is_handled());
    assert_ne!(dialog.selected_text(), first_emoji);

    let move_end = dialog.route_event_to(
        WidgetId::new(104),
        &Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(move_end.is_handled());
    assert!(dialog.selected_text().is_some());
}

#[test]
fn special_char_dialog_emoji_grid_mouse_edges_and_cancellation_are_stable() {
    let mut dialog = SpecialCharDialog::new(WidgetId::new(150));
    let clip = Rect::new(0, 0, 90, 30);
    let grid_id = WidgetId::new(154);
    let switch = dialog.route_event_to(
        WidgetId::new(151),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );
    assert_eq!(switch.focus(), Some(WidgetId::new(153)));
    assert_eq!(
        dialog.hit_test(Point::new(24, 6), Point::new(0, 0), clip),
        Some(grid_id)
    );

    let first_emoji = dialog.selected_text();
    assert_eq!(
        dialog.emoji_grid.route_event_to(
            WidgetId::new(999),
            &Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );
    assert!(
        dialog
            .route_event_to(
                grid_id,
                &Event::Key(KeyEvent {
                    code: KeyCode::Right,
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert_ne!(dialog.selected_text(), first_emoji);

    assert!(
        dialog
            .route_mouse_event_to(
                grid_id,
                MouseEvent::Down {
                    button: MouseButton::Left,
                    position: Point::new(24, 6),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert_eq!(dialog.selected_text(), first_emoji);
    assert!(
        dialog
            .route_mouse_event_to(
                grid_id,
                MouseEvent::ScrollDown {
                    position: Point::new(24, 6),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert_eq!(
        dialog.route_mouse_event_to(
            grid_id,
            MouseEvent::Down {
                button: MouseButton::Right,
                position: Point::new(24, 6),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );
    assert!(dialog.cancel_pointer_interaction(grid_id));
    assert!(!dialog.cancel_pointer_interaction(WidgetId::new(999)));
}

#[test]
fn special_char_dialog_syncs_lists_hit_testing_and_commands() {
    let mut dialog = SpecialCharDialog::new(WidgetId::new(200));
    dialog.window.locate(Rect::new(2, 2, 76, 22));
    let original = dialog.selected_text();

    let group_down = dialog.route_event_to(
        WidgetId::new(201),
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(group_down.is_handled());
    assert!(dialog.selected_text().is_some());
    assert_ne!(dialog.selected_text(), original);

    let clip = Rect::new(0, 0, 90, 30);
    assert_eq!(
        dialog.hit_test(Point::new(5, 8), Point::new(0, 0), clip),
        Some(WidgetId::new(201))
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(27, 8), Point::new(0, 0), clip),
        Some(WidgetId::new(202))
    );

    let ok_button = dialog.find_button_by_role(ButtonRole::Default).unwrap();
    assert_eq!(dialog.command_for(ok_button), Some(CommandId::OK));
    assert_eq!(
        dialog.command_enabled_for(ok_button, CommandId::OK, false),
        Some(true)
    );
    assert_eq!(
        dialog.route_command_to(ok_button, CommandId::OK, &mut None),
        EventResult::command(CommandId::OK)
    );
}

#[test]
fn special_char_dialog_wide_emoji_rendering_draws_focused_brackets() {
    let mut dialog = SpecialCharDialog::new(WidgetId::new(300)).with_wide_emoji_rendering(true);
    let _ = dialog.route_event_to(
        WidgetId::new(301),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );

    let mut surface = Surface::new(Size::new(90, 30));
    dialog.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 90, 30),
        Point::new(0, 0),
        Some(WidgetId::new(304)),
    );

    assert_eq!(surface.get(24, 6).unwrap().symbol, "[");
    assert_eq!(surface.get(27, 6).unwrap().symbol, "]");
}

#[test]
fn command_event_shares_clipboard_across_edit_windows() {
    let mut root = Root::new(Rect::new(0, 0, 80, 20));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "one.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(10),
        "two.txt",
        Rect::new(28, 1, 24, 8),
        "beta",
    ));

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

    assert_eq!(root.handle_event(&Event::Command(CommandId::CUT)), None);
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

    assert_eq!(root.handle_event(&Event::Command(CommandId::PASTE)), None);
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
            CommandId::CUT,
        )],
    )));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));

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
            CommandId::CUT,
        )],
    )));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));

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
fn runtime_disabled_status_line_item_uses_classic_disabled_palette() {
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
            CommandId::CUT,
        )],
    )));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));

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
fn runtime_disabled_popup_item_uses_classic_disabled_palette() {
    let mut root = Root::new(Rect::new(0, 0, 50, 12));
    root.set_menu_bar(MenuBar::new(vec![MenuItem::submenu(
        "~Edit~",
        200,
        vec![
            MenuItem::new("~O~pen", CommandId::new(1), 210),
            MenuItem::new("Cu~t~", CommandId::CUT, 220).with_hotkey(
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
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(1),
        "demo.txt",
        Rect::new(1, 1, 24, 8),
        "alpha",
    ));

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
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).with_child(
        StaticText::with_bounds(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window"),
    );
    root.push_child(window);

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
    let window = Window::new(WidgetId::new(1), "Demo", Rect::new(4, 2, 20, 6)).with_child(
        StaticText::with_bounds(WidgetId::new(2), Rect::new(2, 2, 8, 1), "Window"),
    );
    root.push_child(window);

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
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(4, 2, 20, 6),
    ));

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
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(4, 2, 20, 6),
    ));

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
            CommandId::ZOOM,
        )],
    )));
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(4, 2, 20, 6),
    ));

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
            CommandId::RESIZE,
        )],
    )));
    root.push_child(Window::new(
        WidgetId::new(1),
        "Demo",
        Rect::new(4, 2, 20, 6),
    ));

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

    assert!(!root.is_command_enabled(CommandId::TILE));
    assert!(!root.is_command_enabled(CommandId::CASCADE));
    assert!(!root.is_command_enabled(CommandId::CLOSE_ALL));
    assert!(!root.is_command_enabled(CommandId::WINDOW_LIST));

    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));

    assert!(root.is_command_enabled(CommandId::TILE));
    assert!(root.is_command_enabled(CommandId::CASCADE));
    assert!(root.is_command_enabled(CommandId::CLOSE_ALL));
    assert!(root.is_command_enabled(CommandId::WINDOW_LIST));
}

#[test]
fn hidden_windows_count_for_window_list_and_close_all_only() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));

    let _ = root.handle_event(&Event::Command(CommandId::HIDE));

    assert!(!root.is_command_enabled(CommandId::TILE));
    assert!(!root.is_command_enabled(CommandId::CASCADE));
    assert!(!root.is_command_enabled(CommandId::HIDE));
    assert!(root.is_command_enabled(CommandId::CLOSE_ALL));
    assert!(root.is_command_enabled(CommandId::WINDOW_LIST));
}

#[test]
fn focused_dialog_disables_window_specific_commands_but_keeps_move() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 5, 18, 5)).with_child(
            Button::with_bounds(
                WidgetId::new(11),
                Rect::new(2, 2, 6, 1),
                "OK",
                CommandId::new(90),
            ),
        ),
    );
    root.set_focus(WidgetId::new(11));

    assert!(!root.is_command_enabled(CommandId::HIDE));
    assert!(!root.is_command_enabled(CommandId::ZOOM));
    assert!(root.is_command_enabled(CommandId::RESIZE));
    assert!(root.is_command_enabled(CommandId::CLOSE));
    assert!(root.is_command_enabled(CommandId::TILE));
    assert!(root.is_command_enabled(CommandId::CASCADE));
    assert!(root.is_command_enabled(CommandId::WINDOW_LIST));
}

#[test]
fn size_move_command_moves_focused_dialog_without_resizing() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 5, 18, 5)).with_child(
            Button::with_bounds(
                WidgetId::new(11),
                Rect::new(2, 2, 6, 1),
                "OK",
                CommandId::new(90),
            ),
        ),
    );
    root.set_focus(WidgetId::new(11));

    let command = root.handle_event(&Event::Command(CommandId::RESIZE));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Right,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(21, 5, 18, 5));
}

#[test]
fn modal_dialog_disables_desktop_window_commands() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    let dialog = Dialog::new(WidgetId::new(10), "Modal", Rect::new(20, 5, 18, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        ),
    );
    assert!(root.begin_modal(dialog.into()));

    for command in [
        CommandId::TILE,
        CommandId::CASCADE,
        CommandId::CLOSE_ALL,
        CommandId::WINDOW_LIST,
        CommandId::HIDE,
        CommandId::CLOSE,
        CommandId::ZOOM,
        CommandId::RESIZE,
        CommandId::NEXT,
        CommandId::PREV,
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
            MenuItem::new("~T~ile", CommandId::TILE, 244),
            MenuItem::new("C~a~scade", CommandId::CASCADE, 245),
            MenuItem::new("Cl~o~se all", CommandId::CLOSE_ALL, 246),
            MenuItem::new("Window ~L~ist", CommandId::WINDOW_LIST, 247),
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
            MenuItem::new("~T~ile", CommandId::TILE, 244),
            MenuItem::new("C~a~scade", CommandId::CASCADE, 245),
            MenuItem::separator(),
            MenuItem::new("~H~ide", CommandId::HIDE, 248),
        ],
    )]));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 5, 18, 5)).with_child(
            Button::with_bounds(
                WidgetId::new(11),
                Rect::new(2, 2, 6, 1),
                "OK",
                CommandId::new(90),
            ),
        ),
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
                CommandId::HIDE,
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
                CommandId::TILE,
            ),
        ],
    )));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(20, 4, 18, 5)).with_child(
            Button::with_bounds(
                WidgetId::new(11),
                Rect::new(2, 2, 6, 1),
                "OK",
                CommandId::new(90),
            ),
        ),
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.push_child(Dialog::new(
        WidgetId::new(3),
        "Dialog",
        Rect::new(5, 5, 18, 5),
    ));

    let command = root.handle_event(&Event::Command(CommandId::TILE));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 30, 20));
    assert_eq!(root.children[1].bounds(), Rect::new(30, 0, 30, 20));
    assert_eq!(root.children[2].bounds(), Rect::new(5, 5, 18, 5));
}

#[test]
fn cascade_command_cascades_top_level_windows_only() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.push_child(Dialog::new(
        WidgetId::new(3),
        "Dialog",
        Rect::new(5, 5, 18, 5),
    ));

    let command = root.handle_event(&Event::Command(CommandId::CASCADE));

    assert_eq!(command, None);
    assert_eq!(root.children[0].bounds(), Rect::new(0, 0, 60, 20));
    assert_eq!(root.children[1].bounds(), Rect::new(1, 1, 59, 19));
    assert_eq!(root.children[2].bounds(), Rect::new(5, 5, 18, 5));
}

#[test]
fn tile_command_resizes_edit_window_body() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    let edit_window = EditWindow::with_bounds(
        WidgetId::new(1),
        "Edit",
        Rect::new(1, 1, 20, 8),
        "alpha\nbeta",
    );
    root.push_child(edit_window);

    let command = root.handle_event(&Event::Command(CommandId::TILE));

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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(EditWindow::with_bounds(
        WidgetId::new(2),
        "Edit",
        Rect::new(20, 2, 18, 8),
        "alpha",
    ));
    root.push_child(
        Dialog::new(WidgetId::new(10), "Dialog", Rect::new(5, 5, 18, 5)).with_child(
            Button::with_bounds(
                WidgetId::new(11),
                Rect::new(2, 2, 6, 1),
                "OK",
                CommandId::new(90),
            ),
        ),
    );
    root.set_focus(WidgetId::new(2));

    let command = root.handle_event(&Event::Command(CommandId::CLOSE_ALL));

    assert_eq!(command, None);
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.children[0].id(), WidgetId::new(10));
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
}

#[test]
fn close_all_command_is_modal_noop() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    let dialog = Dialog::new(WidgetId::new(10), "Dialog", Rect::new(5, 5, 18, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        ),
    );
    assert!(root.begin_modal(dialog.into()));

    let command = root.handle_event(&Event::Command(CommandId::CLOSE_ALL));

    assert_eq!(command, None);
    assert_eq!(root.children.len(), 2);
    assert_eq!(root.children[0].id(), WidgetId::new(1));
    assert_eq!(root.children[1].id(), WidgetId::new(10));
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
}

#[test]
fn modal_child_does_not_hide_background_windows_when_rendering() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    let dialog = Dialog::new(WidgetId::new(10), "Dialog", Rect::new(25, 5, 18, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        ),
    );
    assert!(root.begin_modal(dialog.into()));

    let surface = root.render();

    assert_eq!(surface.get(1, 1).unwrap().symbol, "┌");
}

#[test]
fn hide_command_hides_active_window_and_moves_focus() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.set_focus(WidgetId::new(1));

    let command = root.handle_event(&Event::Command(CommandId::HIDE));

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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.set_focus(WidgetId::new(1));
    let _ = root.handle_event(&Event::Command(CommandId::HIDE));

    let command = root.handle_event(&Event::Command(CommandId::TILE));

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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.push_child(Window::new(
        WidgetId::new(3),
        "Three",
        Rect::new(30, 3, 16, 6),
    ));
    root.set_focus(WidgetId::new(2));
    let _ = root.handle_event(&Event::Command(CommandId::HIDE));
    assert_eq!(root.focused(), Some(WidgetId::new(3)));

    let _ = root.handle_event(&Event::Command(CommandId::PREV));

    assert_eq!(root.focused(), Some(WidgetId::new(1)));
}

#[test]
fn window_list_entries_include_only_top_level_windows_in_stable_order() {
    let mut root = Root::new(Rect::new(0, 0, 60, 20));
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.push_child(Dialog::new(
        WidgetId::new(3),
        "Dialog",
        Rect::new(5, 5, 18, 5),
    ));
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
    root.set_focus(WidgetId::new(1));
    let _ = root.handle_event(&Event::Command(CommandId::HIDE));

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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).with_number(1));
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).with_number(2));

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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).with_number(1));
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).with_number(2));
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).with_number(1));
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).with_number(2));
    root.set_focus(WidgetId::new(1));
    let _ = root.handle_event(&Event::Command(CommandId::HIDE));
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)).with_number(1));
    root.push_child(Window::new(WidgetId::new(2), "Two", Rect::new(20, 2, 16, 6)).with_number(2));
    let dialog = Dialog::new(WidgetId::new(10), "Dialog", Rect::new(5, 5, 18, 5)).with_child(
        Button::with_bounds(
            WidgetId::new(11),
            Rect::new(2, 2, 6, 1),
            "OK",
            CommandId::new(90),
        ),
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
    root.push_child(Window::new(WidgetId::new(1), "One", Rect::new(1, 1, 16, 6)));
    root.push_child(Window::new(
        WidgetId::new(2),
        "Two",
        Rect::new(20, 2, 16, 6),
    ));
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

    root.push_child(first);
    root.push_child(second);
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

    root.push_child(dialog);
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
        Button::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 4, 1),
            "OK",
            CommandId::new(1),
        )
        .default(),
    );
    root.push_child(dialog);

    root.set_theme(Theme::monochrome());
    let surface = root.render();

    assert_eq!(root.theme().mode, ThemeMode::Monochrome);
    assert_eq!(surface.get(6, 5).unwrap().symbol, " ");
    assert_eq!(surface.get(7, 5).unwrap().symbol, "»");
    assert_eq!(surface.get(10, 5).unwrap().symbol, "«");
    assert_eq!(surface.get(11, 5).unwrap().symbol, " ");
    assert_eq!(surface.get(22, 3).unwrap().symbol, "░");
    assert_eq!(
        surface.get(22, 3).unwrap().style.foreground,
        test_palette_color(0)
    );
    assert_eq!(
        surface.get(22, 3).unwrap().style.background,
        test_palette_color(7)
    );
    assert_eq!(surface.get(4, 2).unwrap().symbol, "╔");
    assert_eq!(surface.get(21, 2).unwrap().symbol, "╗");
}

#[test]
fn monochrome_change_directory_dialog_uses_black_directory_tree_well() {
    let theme = Theme::monochrome();
    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9);

    dialog.apply_theme(&theme);

    let black = test_palette_color(0);
    assert_eq!(
        dialog.dir_list.outline.normal_style.resolve(),
        Style::new(test_palette_color(7), black)
    );
    assert_eq!(
        dialog.dir_list.outline.expanded_style.resolve(),
        Style::new(test_palette_color(7), black)
    );
    assert_eq!(
        dialog.dir_list.outline.focused_style.resolve(),
        Style::new(test_palette_color(15), black)
    );
    assert_eq!(
        dialog.dir_list.outline.selected_style.resolve(),
        Style::new(test_palette_color(15), black)
    );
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
fn desktop_background_uses_classic_pattern_and_theme_style() {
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
        NO_HELP_CONTEXT,
        NO_HELP_CONTEXT,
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
        Color::Rgb(0x29, 0x29, 0x2A)
    );
    assert_eq!(
        surface.get(0, 7).unwrap().style.foreground,
        Color::Rgb(0xD4, 0xD4, 0xD4)
    );
}

#[test]
fn dialog_children_use_dialog_control_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    let dialog = Dialog::new(WidgetId::new(1), "Palette", Rect::new(1, 1, 20, 6))
        .with_child(Label::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 8, 1),
            "Label",
        ))
        .with_child(
            InputLine::with_bounds(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8).with_text("text"),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .default(),
        );

    root.push_child(dialog);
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
        .with_child(Label::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 8, 1),
            "Label",
        ))
        .with_child(
            InputLine::with_bounds(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8).with_text("text"),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .default(),
        );

    root.push_child(dialog);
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
        WidgetId::new(2),
        WidgetId::new(10),
        "Alert",
        MessageBoxOptions::OK_BUTTON,
    )
    .with_palette_family(PaletteFamily::Secondary);

    root.push_child(message_box);
    let surface = root.render();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    assert!(
        surface
            .rows()
            .flatten()
            .any(|cell| { cell.symbol == "A" && cell.style == controls.static_text_style })
    );
}

#[test]
fn timed_message_box_uses_selected_dialog_palette_family() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    let theme = Theme::default();
    let message_box = TimedMessageBox::with_widget_ids(
        WidgetId::new(1),
        WidgetId::new(2),
        WidgetId::new(3),
        WidgetId::new(10),
        "Alert",
        MessageBoxOptions::OK_BUTTON,
        15,
    )
    .with_palette_family(PaletteFamily::Secondary);

    root.push_child(message_box);
    let surface = root.render();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    assert!(
        surface
            .rows()
            .flatten()
            .any(|cell| { cell.symbol == "A" && cell.style == controls.static_text_style })
    );
}

#[test]
fn hard_coded_standard_dialogs_allow_title_override() {
    let message_box = MessageBox::new(WidgetId::new(1), "Alert", MessageBoxOptions::OK_BUTTON)
        .with_title("Translated Alert");
    assert_eq!(message_box.title(), "Translated Alert");

    let timed_message_box =
        TimedMessageBox::new(WidgetId::new(20), "Alert", MessageBoxOptions::OK_BUTTON, 15)
            .with_title("Translated Timed Alert");
    assert_eq!(timed_message_box.title(), "Translated Timed Alert");

    let color_dialog =
        ColorDialog::new(WidgetId::new(40), Theme::default()).with_title("Palette Editor");
    assert_eq!(color_dialog.title(), "Palette Editor");

    let special_char_dialog = SpecialCharDialog::new(WidgetId::new(50)).with_title("Characters");
    assert_eq!(special_char_dialog.title(), "Characters");

    let change_directory_dialog =
        ChangeDirectoryDialog::new(WidgetId::new(60), 1).with_title("Select Directory");
    assert_eq!(change_directory_dialog.title(), "Select Directory");
}

#[test]
fn special_char_caption_builder_updates_all_visible_labels() {
    let captions = SpecialCharDialogCaptions::default()
        .with_title("Zeichen")
        .with_special_tab(" ~S~onderzeichen ")
        .with_emoji_tab(" ~B~ilder ")
        .with_preview("Vorschau")
        .with_groups("Gruppen")
        .with_characters("Zeichen")
        .with_topics("Themen")
        .with_emoji("Symbole")
        .with_insert("~E~infuegen")
        .with_cancel("~A~bbruch");
    let dialog = SpecialCharDialog::new(WidgetId::new(52)).with_captions(captions);

    assert_eq!(dialog.title(), "Zeichen");
    assert_eq!(dialog.tab.pages[0].title, " ~S~onderzeichen ");
    assert_eq!(dialog.tab.pages[1].title, " ~B~ilder ");
    assert_eq!(dialog.captions.preview, "Vorschau");
    assert_eq!(dialog.captions.groups, "Gruppen");
    assert_eq!(dialog.captions.characters, "Zeichen");
    assert_eq!(dialog.captions.topics, "Themen");
    assert_eq!(dialog.captions.emoji, "Symbole");
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::OK)
            .map(Button::label),
        Some("~E~infuegen")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::CANCEL)
            .map(Button::label),
        Some("~A~bbruch")
    );
}

#[test]
fn change_directory_caption_builder_updates_all_visible_labels() {
    let captions = ChangeDirectoryDialogCaptions::default()
        .with_title("Ordner wechseln")
        .with_directory_name("Ordner~n~ame")
        .with_directory_tree("Ordner~b~aum")
        .with_ok("~J~a")
        .with_change_directory("~W~echseln")
        .with_revert("~R~uecksetzen");
    let dialog = ChangeDirectoryDialog::new(WidgetId::new(62), 1).with_captions(captions);

    assert_eq!(dialog.title(), "Ordner wechseln");
    assert_eq!(dialog.input_label.text(), "Ordner~n~ame");
    assert_eq!(dialog.dir_list_label.text(), "Ordner~b~aum");
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::OK)
            .map(Button::label),
        Some("~J~a")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::CHANGE_DIR)
            .map(Button::label),
        Some("~W~echseln")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::REVERT)
            .map(Button::label),
        Some("~R~uecksetzen")
    );
}

#[test]
fn file_dialog_caption_builder_updates_all_visible_labels() {
    let captions = FileDialogCaptions::default()
        .with_files("~D~ateien")
        .with_open("~O~effnen")
        .with_ok("~J~a")
        .with_replace("~E~rsetzen")
        .with_clear("~L~oeschen")
        .with_cancel("~A~bbruch")
        .with_help("~H~ilfe");
    let dialog = FileDialog::new(
        WidgetId::new(64),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON
            | FileDialogOptions::REPLACE_BUTTON
            | FileDialogOptions::CLEAR_BUTTON
            | FileDialogOptions::HELP_BUTTON,
        1,
    )
    .with_captions(captions.clone());
    let ok_dialog = FileDialog::new(
        WidgetId::new(65),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OK_BUTTON | FileDialogOptions::NO_LOAD_DIR,
        1,
    )
    .with_captions(captions);

    assert_eq!(dialog.files_label.text(), "~D~ateien");
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::FILE_OPEN)
            .map(Button::label),
        Some("~O~effnen")
    );
    assert_eq!(
        ok_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::FILE_OPEN)
            .map(Button::label),
        Some("~J~a")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::FILE_REPLACE)
            .map(Button::label),
        Some("~E~rsetzen")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::FILE_CLEAR)
            .map(Button::label),
        Some("~L~oeschen")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::CANCEL)
            .map(Button::label),
        Some("~A~bbruch")
    );
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::HELP)
            .map(Button::label),
        Some("~H~ilfe")
    );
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
        FileDialogOptions::OPEN_BUTTON,
        1,
    )
    .with_title("Translated Open");
    assert_eq!(file_dialog.title(), "Translated Open");
}

#[test]
fn standard_dialog_captions_translate_built_in_text() {
    let message_captions = MessageBoxCaptions {
        information_title: "Hinweis".into(),
        ok: "~J~a".into(),
        cancel: "~A~bbruch".into(),
        ..MessageBoxCaptions::default()
    };
    let WidgetNode::Dialog(message_box) = WidgetNode::from(
        MessageBox::new(
            WidgetId::new(1),
            "Info",
            MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_CANCEL,
        )
        .with_captions(message_captions),
    ) else {
        panic!("expected message box dialog");
    };
    assert_eq!(message_box.title(), "Hinweis");
    let WidgetNode::Button(ok_button) =
        descendant(&message_box.window.children, WidgetId::new(1).child(10)).expect("OK button")
    else {
        panic!("expected OK button");
    };
    let WidgetNode::Button(cancel_button) =
        descendant(&message_box.window.children, WidgetId::new(1).child(11))
            .expect("cancel button")
    else {
        panic!("expected cancel button");
    };
    assert_eq!(ok_button.label(), "~J~a");
    assert_eq!(cancel_button.label(), "~A~bbruch");

    let WidgetNode::TimedDialog(timed_message_box) = WidgetNode::from(
        TimedMessageBox::new(
            WidgetId::new(20),
            "Info",
            MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_CANCEL,
            15,
        )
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
        button_label(&timed_message_box.dialog.window.children, CommandId::OK),
        "~W~eiter"
    );
    assert_eq!(
        button_label(&timed_message_box.dialog.window.children, CommandId::CANCEL),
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
    assert_eq!(
        button_label(&input_box.window.children, CommandId::OK),
        "~O~KAY"
    );
    assert_eq!(
        button_label(&input_box.window.children, CommandId::CANCEL),
        "~Z~urueck"
    );

    let list_dialog = ListDialog::new(
        WidgetId::new(55),
        "Items",
        "Eintraege",
        ["A", "B"],
        ListDialogOptions::ALL_BUTTONS,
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
            .find(|button| button.command() == CommandId::DELETE)
            .map(Button::label),
        Some("~L~oeschen")
    );

    let file_dialog = FileDialog::new(
        WidgetId::new(60),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON | FileDialogOptions::HELP_BUTTON,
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
            .find(|button| button.command() == CommandId::FILE_OPEN)
            .map(Button::label),
        Some("~O~effnen")
    );
    assert_eq!(
        file_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::HELP)
            .map(Button::label),
        Some("~H~ilfe")
    );

    let change_directory_dialog = ChangeDirectoryDialog::new(WidgetId::new(80), 1).with_captions(
        ChangeDirectoryDialogCaptions {
            title: "Ordner wechseln".into(),
            directory_name: "Ordner~n~ame".into(),
            directory_tree: "Ordner~b~aum".into(),
            ok: "~J~a".into(),
            change_directory: "~W~echseln".into(),
            revert: "~R~uecksetzen".into(),
        },
    );
    assert_eq!(change_directory_dialog.title(), "Ordner wechseln");
    assert_eq!(change_directory_dialog.input_label.text(), "Ordner~n~ame");
    assert_eq!(
        change_directory_dialog.dir_list_label.text(),
        "Ordner~b~aum"
    );
    assert_eq!(
        change_directory_dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::CHANGE_DIR)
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
            .find(|button| button.command() == COLOR_APPLY_COMMAND)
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
            .find(|button| button.command() == CommandId::OK)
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
            .find(|button| button.command() == CommandId::OK)
            .map(Button::label),
        Some("~O~effnen")
    );

    let status_dialog =
        StatusDialog::new(WidgetId::new(120), "Status", StatusDialogFlags::ALL_BUTTONS)
            .with_captions(StatusDialogCaptions {
                cancel: "~A~bbruch".into(),
                pause: "~P~ause".into(),
                resume: "~F~ortsetzen".into(),
            });
    assert_eq!(
        button_label(
            &status_dialog.dialog.window.children,
            CommandId::STATUS_RESUME
        ),
        "~F~ortsetzen"
    );
}

#[test]
fn color_dialog_applies_rgb_inputs_to_selected_theme_field() {
    let mut dialog = ColorDialog::new(WidgetId::new(200), Theme::default()).with_help_ctx(77);
    let groups_id = WidgetId::new(201);
    let items_id = WidgetId::new(202);
    let apply_button = dialog
        .buttons
        .iter()
        .find(|button| button.command() == COLOR_APPLY_COMMAND)
        .map(Button::id)
        .expect("apply button");
    let ok_button = dialog
        .find_button_by_role(ButtonRole::Default)
        .expect("default button");

    assert_eq!(dialog.help_ctx(), 77);
    assert_eq!(dialog.first_focusable(), Some(groups_id));
    assert_eq!(dialog.command_for(apply_button), Some(COLOR_APPLY_COMMAND));
    assert_eq!(dialog.role_for(ok_button), Some(ButtonRole::Default));
    assert_eq!(dialog.help_ctx_for(dialog.fg_r.id()), Some(77));
    assert_eq!(dialog.feedback_for(dialog.fg_r.id()), None);
    assert_eq!(
        dialog.command_enabled_for(apply_button, COLOR_APPLY_COMMAND, false),
        Some(true)
    );
    assert_eq!(
        dialog.command_enabled_for(WidgetId::new(999), COLOR_APPLY_COMMAND, false),
        None
    );

    dialog.fg_r.set_numeric_value(12);
    dialog.fg_g.set_numeric_value(34);
    dialog.fg_b.set_numeric_value(56);
    dialog.bg_r.set_numeric_value(78);
    dialog.bg_g.set_numeric_value(90);
    dialog.bg_b.set_numeric_value(123);

    let mut clipboard = Some("kept".to_string());
    let result = dialog.route_command_to(apply_button, COLOR_APPLY_COMMAND, &mut clipboard);
    assert_eq!(result.command_id(), Some(COLOR_APPLY_COMMAND));
    assert_eq!(result.focus(), Some(items_id));
    assert_eq!(clipboard.as_deref(), Some("kept"));

    let edited = dialog.theme();
    assert_eq!(edited.background_style.foreground, Color::Rgb(12, 34, 56));
    assert_eq!(edited.background_style.background, Color::Rgb(78, 90, 123));

    let ignored = dialog.route_command_to(items_id, CommandId::OK, &mut clipboard);
    assert_eq!(ignored, EventResult::ignored());

    let _ = dialog.fg_r.set_text_content("abc");
    assert_eq!(dialog.fg_r.value(), None);
    let invalid = dialog.route_command_to(ok_button, CommandId::OK, &mut clipboard);
    assert!(invalid.is_handled());
    assert_eq!(invalid.command_id(), None);
    assert!(matches!(invalid.feedback(), Some(FeedbackUpdate::Set(_))));
}

#[test]
fn color_dialog_navigation_hit_cursor_and_cancel_paths_are_stable() {
    let mut dialog = ColorDialog::new(WidgetId::new(300), Theme::default());
    dialog.window.locate(Rect::new(3, 2, 62, 20));
    let groups_id = WidgetId::new(301);
    let items_id = WidgetId::new(302);
    let clip = Rect::new(0, 0, 90, 40);

    let mut ids = Vec::new();
    dialog.collect_focusable_ids(&mut ids);
    assert_eq!(ids.first(), Some(&groups_id));
    assert_eq!(ids.get(1), Some(&items_id));
    assert!(ids.contains(&dialog.fg_r.id()));
    assert!(ids.contains(&dialog.bg_b.id()));

    assert_eq!(
        dialog.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == COLOR_APPLY_COMMAND)
            .map(Button::id)
    );
    assert_eq!(
        dialog.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('a'),
            modifiers: Modifiers {
                alt: true,
                control: true,
                ..Modifiers::default()
            },
        }),
        None
    );

    assert_eq!(
        dialog.hit_test(Point::new(3, 2), Point::new(0, 0), clip),
        Some(dialog.id())
    );
    assert_eq!(
        dialog.hit_test(Point::new(5, 5), Point::new(0, 0), clip),
        Some(groups_id)
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(5, 5), Point::new(0, 0), clip),
        Some(groups_id)
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(64, 39), Point::new(0, 0), clip),
        Some(groups_id)
    );

    let moved = dialog.route_event_to(
        groups_id,
        &Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers: Modifiers::default(),
        }),
    );
    assert!(moved.is_handled());
    let style = Theme::default().window.active_frame_style;
    let (fr, fg, fb) = super::color_fields::rgb_components(style.foreground);
    let (br, bg, bb) = super::color_fields::rgb_components(style.background);
    assert_eq!(dialog.fg_r.value(), Some(fr as i32));
    assert_eq!(dialog.fg_g.value(), Some(fg as i32));
    assert_eq!(dialog.fg_b.value(), Some(fb as i32));
    assert_eq!(dialog.bg_r.value(), Some(br as i32));
    assert_eq!(dialog.bg_g.value(), Some(bg as i32));
    assert_eq!(dialog.bg_b.value(), Some(bb as i32));

    dialog.apply_focus_change(None, Some(dialog.fg_r.id()));
    assert_eq!(
        dialog.text_cursor_position(Point::new(0, 0), clip, Some(dialog.fg_r.id())),
        Some(Point::new(12, 18))
    );

    let mut surface = Surface::new(Size::new(90, 40));
    dialog.draw(
        &mut surface,
        Point::new(0, 0),
        clip,
        Point::new(0, 0),
        Some(dialog.fg_r.id()),
    );
    assert_eq!(surface.get(7, 15).unwrap().symbol, "S");
    assert_eq!(surface.get(6, 16).unwrap().symbol, "F");

    let absolute_bounds = dialog.bounds();
    let close_point = dialog
        .window
        .close_button_bounds(absolute_bounds)
        .expect("close button")
        .origin;
    let down = dialog.route_mouse_event_to(
        dialog.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: close_point,
        },
        Point::new(0, 0),
        clip,
    );
    assert!(down.is_handled());
    let up = dialog.route_mouse_event_to(
        dialog.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: close_point,
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(up.command_id(), Some(CommandId::CANCEL));

    dialog.window.close_pressed = true;
    dialog.window.zoom_pressed = true;
    assert!(dialog.cancel_pointer_interaction(dialog.id()));
    assert!(!dialog.window.close_pressed);
    assert!(!dialog.window.zoom_pressed);
    assert!(dialog.cancel_pointer_interaction(dialog.fg_r.id()));
    assert!(!dialog.cancel_pointer_interaction(WidgetId::new(999)));
}

#[test]
fn status_dialog_builders_keep_ids_roles_and_empty_flag_contracts() {
    fn button_by_command(children: &[WidgetNode], command: CommandId) -> &Button {
        fn find(children: &[WidgetNode], command: CommandId) -> Option<&Button> {
            children.iter().find_map(|child| {
                if let WidgetNode::Button(button) = child
                    && button.command() == command
                {
                    return Some(button);
                }
                match child {
                    WidgetNode::BorderBox(layout) => find(&layout.children, command),
                    _ => None,
                }
            })
        }
        find(children, command).expect("button")
    }

    let captions = StatusDialogCaptions::default()
        .with_cancel("Stop")
        .with_pause("Wait")
        .with_resume("Go");
    assert_eq!(captions.cancel, "Stop");
    assert_eq!(captions.pause, "Wait");
    assert_eq!(captions.resume, "Go");

    let empty = StatusDialog::with_widget_ids(
        WidgetId::new(1),
        "Empty",
        WidgetId::new(100),
        StatusDialogFlags::empty(),
    );
    assert_eq!(empty.dialog.window.children.len(), 1);

    let dialog = StatusDialog::with_widget_ids(
        WidgetId::new(10),
        "Status",
        WidgetId::new(200),
        StatusDialogFlags::CANCEL_BUTTON | StatusDialogFlags::PAUSE_BUTTON,
    )
    .with_title("Renamed")
    .with_help_ctx(123)
    .with_captions(captions);

    assert_eq!(dialog.title(), "Renamed");
    assert_eq!(dialog.dialog.help_ctx(), 123);
    let cancel = button_by_command(&dialog.dialog.window.children, CommandId::CANCEL);
    let pause = button_by_command(&dialog.dialog.window.children, CommandId::STATUS_PAUSE);
    assert_eq!(cancel.id(), WidgetId::new(200));
    assert_eq!(cancel.label(), "Stop");
    assert_eq!(cancel.role(), ButtonRole::Cancel);
    assert_eq!(pause.id(), WidgetId::new(201));
    assert_eq!(pause.label(), "Wait");
    assert_eq!(pause.role(), ButtonRole::Normal);
}

#[test]
fn status_message_dialog_converts_to_dialog_with_message_and_custom_button_ids() {
    let node: WidgetNode = StatusMessageDialog::with_widget_ids(
        WidgetId::new(20),
        "Progress",
        WidgetId::new(300),
        StatusDialogFlags::CANCEL_BUTTON | StatusDialogFlags::RESUME_BUTTON,
        WidgetId::new(250),
        "Working",
    )
    .with_title("Translated Progress")
    .with_help_ctx(44)
    .with_captions(StatusDialogCaptions {
        cancel: "~S~top".into(),
        pause: "~P~ause".into(),
        resume: "~G~o".into(),
    })
    .into();

    let WidgetNode::Dialog(dialog) = node else {
        panic!("expected status message dialog to lower to Dialog");
    };

    assert_eq!(dialog.title(), "Translated Progress");
    assert_eq!(dialog.help_ctx(), 44);
    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(300)),
        Some(WidgetNode::Button(button))
            if button.id() == WidgetId::new(300)
                && button.command() == CommandId::CANCEL
                && button.label() == "~S~top"
    ));
    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(301)),
        Some(WidgetNode::Button(button))
            if button.id() == WidgetId::new(301)
                && button.command() == CommandId::STATUS_RESUME
                && button.label() == "~G~o"
    ));
    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(250)),
        Some(WidgetNode::StaticText(text)) if text.id() == WidgetId::new(250)
    ));
}

#[test]
fn custom_standard_dialogs_use_selected_dialog_palette_family() {
    let theme = Theme::default();
    let controls = theme.dialog_control_themes(PaletteFamily::Secondary);

    let mut list_dialog = ListDialog::new(
        WidgetId::new(1),
        "List",
        "Items",
        ["One", "Two"],
        ListDialogOptions::NEW_EDIT_DELETE,
    )
    .with_palette_family(PaletteFamily::Secondary);
    list_dialog.apply_theme(&theme);
    assert_eq!(
        list_dialog.list_box.list_box.normal_style.resolve(),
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
        FileDialogOptions::OPEN_BUTTON,
        1,
    )
    .with_palette_family(PaletteFamily::Secondary);
    file_dialog.apply_theme(&theme);
    assert_eq!(
        file_dialog.file_name.style.resolve(),
        controls.input_line.normal_style
    );

    let mut change_directory_dialog = ChangeDirectoryDialog::new(WidgetId::new(30), 1)
        .with_palette_family(PaletteFamily::Secondary);
    change_directory_dialog.apply_theme(&theme);
    assert_eq!(
        change_directory_dialog.dir_input.style.resolve(),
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
        StatusDialogFlags::CANCEL_BUTTON,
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
        FileDialogOptions::OPEN_BUTTON,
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
        .with_child(Label::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 1, 8, 1),
            "Label",
        ))
        .with_child(
            InputLine::with_bounds(WidgetId::new(3), Rect::new(1, 2, 8, 1), 8).with_text("text"),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(4),
                Rect::new(1, 3, 4, 1),
                "OK",
                CommandId::new(1),
            )
            .default(),
        );

    root.push_child(window);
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
    root.push_child(Window::new(
        WidgetId::new(1),
        "Main",
        Rect::new(1, 1, 10, 4),
    ));
    root.push_child(
        Dialog::new(WidgetId::new(2), "Dialog", Rect::new(12, 1, 16, 6)).with_child(
            InputLine::with_bounds(WidgetId::new(3), Rect::new(1, 1, 8, 1), 8).with_text("abc"),
        ),
    );

    root.set_focus(WidgetId::new(3));

    assert_eq!(root.focused(), Some(WidgetId::new(3)));
    assert_eq!(root.text_cursor_position(), Some(Point::new(15, 3)));
}

#[test]
fn radio_buttons_arrow_navigation_skips_disabled_items() {
    let mut radio = RadioButtons::with_bounds(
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
    let mut radio = RadioButtons::with_bounds(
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
fn dark_dialog_clusters_use_field_background() {
    let mut root = Root::new(Rect::new(0, 0, 30, 10));
    root.set_theme(Theme::dark());
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 22, 7)).with_child(
            RadioButtons::with_bounds(
                WidgetId::new(2),
                Rect::new(1, 1, 16, 3),
                ["~O~ne", "~T~wo", "~T~hree"],
            )
            .with_selected(1)
            .with_disabled_item(2),
        ),
    );

    let surface = root.render();
    let field_background = Color::Rgb(0x1B, 0x1B, 0x1B);

    assert_eq!(
        surface.get(18, 3).unwrap().style.background,
        field_background
    );
    assert_eq!(
        surface.get(4, 5).unwrap().style.background,
        field_background
    );
}

#[test]
fn check_boxes_space_toggles_selected_item() {
    let mut checks = CheckBoxes::with_bounds(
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
    let mut checks = CheckBoxes::with_bounds(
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
    let mut checks = CheckBoxes::with_bounds(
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
        CheckBoxes::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 14, 2),
            ["~S~hadow", "~C~olor"],
        ),
    );
    root.push_child(dialog);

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
    let mut radio = CommandRadioButtons::with_bounds(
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
    let mut checks = CommandCheckBoxes::with_bounds(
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
    let mut icon = CommandIcon::with_bounds(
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
    let mut radio = CommandRadioButtons::with_bounds(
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
    let mut radio = CommandRadioButtons::with_bounds(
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
    let mut checks = CommandCheckBoxes::with_bounds(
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
    let mut checks = CommandCheckBoxes::with_bounds(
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
    let mut icon = CommandIcon::with_bounds(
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
    let mut multi = MultiCheckBoxes::with_bounds(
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
    let mut multi = MultiCheckBoxes::with_bounds(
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
        MultiCheckBoxes::with_bounds(
            WidgetId::new(2),
            Rect::new(2, 2, 16, 2),
            ["~P~rint", "~W~atch"],
            2,
            " X?",
        ),
    );
    root.push_child(dialog);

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
    let mut list_box = ListBox::with_bounds(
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
fn list_box_keyboard_edges_empty_state_and_horizontal_scroll_are_stable() {
    let mut empty =
        ListBox::with_bounds(WidgetId::new(1), Rect::new(0, 0, 8, 3), Vec::<&str>::new());
    assert!(!empty.is_focusable());
    assert_eq!(empty.selected(), None);
    assert_eq!(
        empty.route_event_to(
            empty.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );

    let mut list_box = ListBox::with_bounds(
        WidgetId::new(2),
        Rect::new(0, 0, 6, 3),
        ["Alphabet", "Beta", "Gamma", "Delta", "Epsilon"],
    )
    .with_help_ctx(55)
    .with_horizontal_scrollbar()
    .with_vertical_scrollbar();

    assert_eq!(list_box.help_ctx(), 55);
    assert_eq!(list_box.max_top_item(), 2);
    assert!(list_box.has_active_horizontal_scrollbar());
    assert_eq!(
        list_box.horizontal_scrollbar_bounds(list_box.bounds()),
        Rect::new(0, 3, 6, 1)
    );
    assert_eq!(
        list_box.vertical_scrollbar_bounds(list_box.bounds()),
        Rect::new(6, 0, 1, 3)
    );

    assert!(
        list_box
            .route_event_to(
                list_box.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::End,
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert_eq!(list_box.selected(), Some(4));
    assert_eq!(list_box.top_item(), 2);

    assert!(
        list_box
            .route_event_to(
                list_box.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::PageUp,
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                }),
            )
            .is_handled()
    );
    assert_eq!(list_box.selected(), Some(0));
    assert_eq!(list_box.top_item(), 0);

    assert!(
        list_box
            .route_event_to(
                list_box.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::Right,
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert_eq!(list_box.horizontal_offset, 1);

    let mut surface = Surface::new(Size::new(8, 4));
    list_box.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 8, 4),
        Point::new(0, 0),
        Some(list_box.id()),
    );
    assert_eq!(surface.get(1, 0).unwrap().symbol, "l");
}

#[test]
fn list_box_mouse_drag_cancel_and_wheel_paths_keep_selection_consistent() {
    let mut list_box = ListBox::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 10, 3),
        ["Alpha", "Beta", "Gamma", "Delta"],
    )
    .with_vertical_scrollbar();
    let clip = Rect::new(0, 0, 20, 10);

    assert!(
        list_box
            .route_mouse_event_to(
                list_box.id(),
                MouseEvent::Down {
                    button: MouseButton::Left,
                    position: Point::new(2, 1),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert!(
        list_box
            .route_mouse_event_to(
                list_box.id(),
                MouseEvent::Drag {
                    button: MouseButton::Left,
                    position: Point::new(2, 3),
                    modifiers: Modifiers::default(),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert_eq!(list_box.selected(), Some(2));
    assert!(list_box.cancel_pointer_interaction(list_box.id()));
    assert!(!list_box.cancel_pointer_interaction(WidgetId::new(99)));
    assert_eq!(
        list_box.route_mouse_event_to(
            list_box.id(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(2, 3),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );

    assert!(
        list_box
            .route_mouse_event_to(
                list_box.id(),
                MouseEvent::ScrollDown {
                    position: Point::new(2, 2),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert_eq!(list_box.selected(), Some(3));

    let scrollbar_point = Point::new(11, 2);
    assert!(
        list_box
            .route_mouse_event_to(
                list_box.id(),
                MouseEvent::ScrollUp {
                    position: scrollbar_point,
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert_eq!(list_box.selected(), Some(2));
}

#[test]
fn list_box_draws_selected_style_when_unfocused_and_focused_style_when_active() {
    let mut root = Root::new(Rect::new(0, 0, 30, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "List", Rect::new(1, 1, 16, 8))
            .with_child(InputLine::with_bounds(
                WidgetId::new(3),
                Rect::new(2, 1, 8, 1),
                8,
            ))
            .with_child(
                ListBox::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 4), ["Alpha", "Beta"])
                    .with_selected(0),
            ),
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
        Dialog::new(WidgetId::new(1), "List", Rect::new(1, 1, 16, 8)).with_child(
            ListBox::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 4), ["Alpha", "Beta"])
                .without_divider(),
        ),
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
        Dialog::new(WidgetId::new(1), "List", Rect::new(1, 1, 16, 8)).with_child(
            ListBox::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 2, 10, 4),
                ["Alpha", "Beta", "Gamma"],
            ),
        ),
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
        Dialog::new(WidgetId::new(1), "Progress", Rect::new(1, 1, 20, 6)).with_child(
            ProgressBar::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 1), 0, 100)
                .with_position(50)
                .with_label(true),
        ),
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
                Gauge::with_bounds(WidgetId::new(2), Rect::new(2, 1, 8, 1), 0, 100)
                    .with_current(42),
            )
            .with_child(
                PercentGauge::with_bounds(WidgetId::new(3), Rect::new(2, 2, 8, 1), 0, 100)
                    .with_current(25),
            )
            .with_child(
                BarGauge::with_bounds(WidgetId::new(4), Rect::new(2, 3, 10, 1), 0, 100)
                    .with_current(60),
            )
            .with_child(
                ArrowGauge::with_bounds(WidgetId::new(5), Rect::new(2, 4, 8, 1), 0, 100, true)
                    .with_current(50),
            )
            .with_child(
                ArrowGauge::with_bounds(WidgetId::new(6), Rect::new(12, 4, 8, 1), 0, 100, false)
                    .with_current(50),
            )
            .with_child(
                SpinnerGauge::with_bounds(WidgetId::new(7), Rect::new(2, 5, 5, 1)).with_current(3),
            ),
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
                Gauge::with_bounds(WidgetId::new(2), Rect::new(2, 1, 8, 1), 100, 0)
                    .with_current(250),
            )
            .with_child(
                PercentGauge::with_bounds(WidgetId::new(3), Rect::new(2, 2, 8, 1), 5, 5)
                    .with_current(99),
            )
            .with_child(
                BarGauge::with_bounds(WidgetId::new(4), Rect::new(2, 3, 8, 1), 5, 5)
                    .with_current(0),
            ),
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
        StatusText::with_bounds(
            WidgetId::new(1),
            Rect::new(1, 1, 10, 2),
            CommandId::new(77),
            "one\ntwo\nthree",
        )
        .with_help_ctx(33),
    );
    root.push_child(
        AppStatusText::with_bounds(
            WidgetId::new(2),
            Rect::new(1, 4, 10, 1),
            CommandId::new(78),
            "app",
        )
        .with_text("app2"),
    );
    root.push_child(ClockView::with_bounds(
        WidgetId::new(3),
        Rect::new(14, 1, 8, 1),
    ));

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
fn status_text_direct_update_accessors_and_clipped_multiline_draw() {
    let mut status = StatusText::with_bounds(
        WidgetId::new(11),
        Rect::new(1, 1, 6, 2),
        CommandId::new(88),
        "one\ntwo\nthree",
    )
    .with_help_ctx(44);

    assert_eq!(status.id(), WidgetId::new(11));
    assert_eq!(status.bounds(), Rect::new(1, 1, 6, 2));
    assert_eq!(status.help_ctx(), 44);
    assert_eq!(status.update_command(), CommandId::new(88));
    assert!(!status.set_text_content("one\ntwo\nthree"));
    assert!(status.set_text_content("alpha\nbeta\ngamma"));

    let mut surface = Surface::new(Size::new(12, 6));
    status.draw(
        &mut surface,
        Point::new(2, 1),
        Rect::new(0, 3, 12, 1),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(3, 2).unwrap().symbol, " ");
    assert_eq!(surface.get(3, 3).unwrap().symbol, "b");
    assert_eq!(surface.get(6, 3).unwrap().symbol, "a");

    let app = AppStatusText::with_bounds(
        WidgetId::new(12),
        Rect::new(0, 0, 5, 1),
        CommandId::new(89),
        "app",
    )
    .with_help_ctx(45);
    assert_eq!(app.id(), WidgetId::new(12));
    assert_eq!(app.update_command(), CommandId::new(89));
    let app_node: WidgetNode = app.into();
    assert_eq!(app_node.help_ctx_for(WidgetId::new(12)), Some(45));

    let clock = ClockView::with_bounds(WidgetId::new(13), Rect::new(4, 0, 8, 1)).with_help_ctx(46);
    assert_eq!(clock.id(), WidgetId::new(13));
    assert_eq!(clock.bounds(), Rect::new(4, 0, 8, 1));
    assert_eq!(clock.help_ctx(), 46);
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
    assert!(!status.contains(StatusDialogFlags::CANCEL_BUTTON));
    status |= StatusDialogFlags::CANCEL_BUTTON;
    status |= StatusDialogFlags::PAUSE_BUTTON;
    assert!(status.contains(StatusDialogFlags::CANCEL_BUTTON));
    assert!(status.contains(StatusDialogFlags::PAUSE_BUTTON));
    assert!(status.intersects(StatusDialogFlags::ALL_BUTTONS));
    assert_eq!(
        status & StatusDialogFlags::ALL_BUTTONS,
        StatusDialogFlags::CANCEL_BUTTON.bits() | StatusDialogFlags::PAUSE_BUTTON.bits()
    );
    assert_eq!(status & StatusDialogFlags::RESUME_BUTTON.bits(), 0);

    let message = MessageBoxOptions::ERROR | MessageBoxOptions::OK_CANCEL;
    assert!(message.contains(MessageBoxOptions::ERROR));
    assert!(message.contains(MessageBoxOptions::OK_BUTTON));
    assert!(message.contains(MessageBoxOptions::CANCEL_BUTTON));
    assert!(MessageBoxOptions::WARNING.contains(MessageBoxOptions::empty()));
    assert!(
        MessageBoxOptions::CONFIRMATION
            .intersects(MessageBoxOptions::ERROR | MessageBoxOptions::INFORMATION)
    );

    let list = ListDialogOptions::NEW_EDIT_DELETE | ListDialogOptions::HELP;
    assert!(list.contains(ListDialogOptions::ALL_BUTTONS));
    assert!(!list.intersects(ListDialogOptions::NO_SCROLLBAR));

    let file = FileDialogOptions::OPEN_BUTTON
        | FileDialogOptions::HELP_BUTTON
        | FileDialogOptions::NO_LOAD_DIR;
    assert!(file.contains(FileDialogOptions::OPEN_BUTTON));
    assert!(file.intersects(FileDialogOptions::OK_BUTTON | FileDialogOptions::OPEN_BUTTON));
    assert_eq!(file & FileDialogOptions::REPLACE_BUTTON, 0);
    assert_eq!(FileDialogOptions::from_bits_retain(0xFFFF).bits(), 0xFFFF);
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
        ProgressBar::with_bounds(WidgetId::new(1), Rect::new(2, 1, 4, 1), 100, 0).with_help_ctx(55);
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
        ProgressBar::with_bounds(WidgetId::new(2), Rect::new(1, 2, 5, 1), 7, 7).with_label(true);
    full.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(1, 2).unwrap().symbol, "1");
    assert_eq!(surface.get(4, 2).unwrap().symbol, "%");

    let tiny = ProgressBar::with_bounds(WidgetId::new(3), Rect::new(7, 2, 1, 1), 0, 100)
        .with_position(100)
        .with_label(true);
    tiny.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
    assert_eq!(surface.get(7, 2).unwrap().symbol, " ");

    let zero = ProgressBar::with_bounds(WidgetId::new(4), Rect::new(8, 2, 0, 1), 0, 100);
    zero.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 10, 4),
        Point::new(0, 0),
    );
}

#[test]
fn list_box_attached_scrollbar_arrow_updates_selection() {
    let mut list_box = ListBox::with_bounds(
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("alpha"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(12, 2, 3, 1),
                WidgetId::new(2),
                1,
            )),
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
fn history_trigger_handles_keyboard_pointer_cancel_and_clipping() {
    let mut history = History::with_bounds(
        WidgetId::new(3),
        Rect::new(10, 4, 3, 1),
        WidgetId::new(2),
        7,
    );
    let origin = Point::new(1, 1);
    let clip = Rect::new(0, 0, 40, 12);
    let hit = Point::new(12, 5);

    assert_eq!(
        history.focus_target_at(hit, origin, clip),
        Some(WidgetId::new(2))
    );
    assert_eq!(history.hit_test(hit, origin, clip), Some(WidgetId::new(3)));

    let theme = Theme::dark();
    history.apply_control_theme(&theme.dialog_controls);
    let mut surface = Surface::new(Size::new(40, 12));
    history.draw(&mut surface, origin, clip, Point::new(0, 0), None);
    assert_eq!(surface.get(11, 5).unwrap().symbol, " ");
    assert_eq!(surface.get(12, 5).unwrap().symbol, "▼");
    assert_eq!(surface.get(13, 5).unwrap().symbol, " ");
    assert_eq!(
        surface.get(12, 5).unwrap().style,
        theme.dialog_controls.history.arrow_style
    );

    let down = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: hit,
        },
        origin,
        clip,
    );
    assert!(down.is_handled());
    assert_eq!(down.focus(), Some(WidgetId::new(2)));

    let drag_out = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Drag {
            button: MouseButton::Left,
            position: Point::new(30, 5),
            modifiers: Modifiers::default(),
        },
        origin,
        clip,
    );
    assert!(drag_out.is_handled());
    assert_eq!(drag_out.focus(), Some(WidgetId::new(2)));

    let up_out = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(30, 5),
        },
        origin,
        clip,
    );
    assert_eq!(up_out, EventResult::ignored());

    let down_again = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: hit,
        },
        origin,
        clip,
    );
    assert!(down_again.is_handled());
    assert!(history.cancel_pointer_interaction(WidgetId::new(3)));

    let canceled_up = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: hit,
        },
        origin,
        clip,
    );
    assert_eq!(canceled_up, EventResult::ignored());

    let command = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: hit,
        },
        origin,
        clip,
    );
    assert!(command.is_handled());
    let command = history.route_mouse_event_to(
        WidgetId::new(3),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: hit,
        },
        origin,
        clip,
    );
    assert_eq!(command.command_id(), Some(CommandId::FILE_HISTORY));
    assert_eq!(command.focus(), Some(WidgetId::new(2)));

    assert_eq!(
        history
            .route_event_to(
                WidgetId::new(3),
                &Event::Key(KeyEvent {
                    code: KeyCode::Down,
                    modifiers: Modifiers::default(),
                }),
            )
            .command_id(),
        Some(CommandId::FILE_HISTORY)
    );
    assert_eq!(
        history.route_event_to(
            WidgetId::new(3),
            &Event::Key(KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(
        history.hit_test(Point::new(12, 5), origin, Rect::new(0, 0, 5, 5)),
        None
    );
    assert_eq!(
        history.route_mouse_event_to(
            WidgetId::new(99),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: hit,
            },
            origin,
            clip,
        ),
        EventResult::ignored()
    );
}

#[test]
fn down_on_input_line_opens_linked_history_popup() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 24, 6))
            .with_child(
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("alpha"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(12, 2, 3, 1),
                WidgetId::new(2),
                1,
            )),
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
        Dialog::new(WidgetId::new(1), "DropDown", Rect::new(1, 1, 24, 6)).with_child(
            DropDown::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 2, 12, 1),
                ["Alpha", "Beta", "Gamma"],
            )
            .with_selected(1),
        ),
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
        Dialog::new(WidgetId::new(1), "DropDown", Rect::new(1, 1, 24, 6)).with_child(
            DropDown::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 2, 12, 1),
                ["Alpha", "Beta", "Gamma"],
            ),
        ),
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
        Dialog::new(WidgetId::new(1), "DropDown", Rect::new(1, 1, 24, 6)).with_child(
            DropDown::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 2, 12, 1),
                ["Alpha", "Beta", "Gamma"],
            )
            .with_selected(0),
        ),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("third"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(12, 2, 3, 1),
                WidgetId::new(2),
                1,
            )),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 20)
                    .with_text("value"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                7,
            )),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 24)
                    .with_text("history"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                1,
            )),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                7,
            )),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                7,
            )),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                7,
            )),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 24)
                    .with_text("current"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                1,
            )),
    );
    root.history_add(1, "older");

    assert!(root.open_history_for_input(WidgetId::new(2)));
    assert_eq!(root.handle_event(&Event::Command(CommandId::CANCEL)), None);
    assert!(root.history_popup.is_none());

    assert!(root.open_history_for_input(WidgetId::new(2)));
    assert_eq!(root.handle_event(&Event::Command(CommandId::OK)), None);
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10)
                    .with_text("alpha"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(12, 2, 3, 1),
                WidgetId::new(2),
                1,
            ))
            .with_child(
                InputLine::with_bounds(WidgetId::new(4), Rect::new(2, 4, 10, 1), 10)
                    .with_text("beta"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(5),
                Rect::new(12, 4, 3, 1),
                WidgetId::new(4),
                2,
            )),
    );

    assert_eq!(
        root.handle_event(&Event::Command(CommandId::RECORD_HISTORY)),
        None
    );
    assert_eq!(root.history_store.get(&1), Some(&vec!["alpha".to_string()]));
    assert_eq!(root.history_store.get(&2), Some(&vec!["beta".to_string()]));
}

#[test]
fn button_command_records_history_before_dispatch() {
    let mut root = Root::new(Rect::new(0, 0, 40, 14));
    root.push_child(
        Dialog::new(WidgetId::new(1), "History", Rect::new(1, 1, 28, 8))
            .with_child(
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 12)
                    .with_text("typed-value"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                1,
            ))
            .with_child(
                Button::with_bounds(
                    WidgetId::new(4),
                    Rect::new(2, 4, 8, 2),
                    "OK",
                    CommandId::new(42),
                )
                .default(),
            ),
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
                BrowseInputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 12, 9)
                    .with_text("linked-value"),
            )
            .with_child(BrowseButton::with_bounds(
                WidgetId::new(3),
                Rect::new(15, 2, 8, 2),
                "Browse",
                CommandId::new(77),
                WidgetId::new(2),
            ))
            .with_child(
                InputLine::with_bounds(WidgetId::new(4), Rect::new(2, 5, 12, 1), 12)
                    .with_text("other"),
            ),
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
                InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 12, 1), 64)
                    .with_text("palette-history-entry-with-a-very-long-name"),
            )
            .with_child(History::with_bounds(
                WidgetId::new(3),
                Rect::new(14, 2, 3, 1),
                WidgetId::new(2),
                7,
            )),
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
    let message_box = MessageBox::new(
        WidgetId::new(10),
        "Hello",
        MessageBoxOptions::INFORMATION | MessageBoxOptions::OK_BUTTON,
    );
    assert_eq!(message_box.title(), "Information");
    assert_eq!(message_box.bounds().size, Size::new(40, 9));

    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(message_box);

    assert_eq!(
        root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        })),
        Some(CommandId::OK)
    );
}

#[test]
fn message_box_builders_keep_captions_order_roles_and_custom_ids() {
    let captions = MessageBoxCaptions::default()
        .with_warning_title("Warnung")
        .with_error_title("Fehler")
        .with_information_title("Info")
        .with_confirmation_title("Frage")
        .with_yes("~J~a")
        .with_no("~N~ein")
        .with_ok("~O~kay")
        .with_cancel("~A~bbruch");
    assert_eq!(captions.title_for(MessageBoxOptions::WARNING), "Warnung");
    assert_eq!(captions.title_for(MessageBoxOptions::ERROR), "Fehler");
    assert_eq!(captions.title_for(MessageBoxOptions::INFORMATION), "Info");
    assert_eq!(captions.title_for(MessageBoxOptions::CONFIRMATION), "Frage");

    let buttons =
        super::message_dialogs::message_box_buttons(MessageBoxOptions::YES_NO_CANCEL, &captions);
    assert_eq!(
        buttons,
        vec![
            ("~J~a".to_string(), CommandId::YES, ButtonRole::Normal),
            ("~N~ein".to_string(), CommandId::NO, ButtonRole::Normal),
            (
                "~A~bbruch".to_string(),
                CommandId::CANCEL,
                ButtonRole::Cancel
            ),
        ]
    );
    let message_box = MessageBox::new_with_widget_ids(
        WidgetId::new(10),
        WidgetId::new(80),
        WidgetId::new(90),
        "Question",
        MessageBoxOptions::CONFIRMATION | MessageBoxOptions::YES_NO_CANCEL,
    )
    .with_help_ctx(77)
    .with_captions(captions);
    assert_eq!(message_box.id(), WidgetId::new(10));
    assert_eq!(message_box.title(), "Frage");

    let WidgetNode::Dialog(dialog) = WidgetNode::from(message_box) else {
        panic!("expected message box dialog");
    };
    assert_eq!(dialog.help_ctx(), 77);
    assert_eq!(dialog.command_for(WidgetId::new(90)), Some(CommandId::YES));
    assert_eq!(dialog.command_for(WidgetId::new(91)), Some(CommandId::NO));
    assert_eq!(
        dialog.command_for(WidgetId::new(92)),
        Some(CommandId::CANCEL)
    );
    assert!(dialog.window.contains_id(WidgetId::new(80)));
}

#[test]
fn input_box_keeps_typed_text_and_activates_default_ok_button() {
    let input_box = InputBox::new(WidgetId::new(30), "Prompt", "~N~ame", 16).with_text("ab");
    assert_eq!(input_box.bounds().size, Size::new(60, 8));
    assert_eq!(input_box.input_id(), WidgetId::new(32));

    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(input_box);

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
        Some(CommandId::OK)
    );
}

#[test]
fn input_box_builders_keep_custom_ids_captions_and_initial_text() {
    let captions = InputBoxCaptions::default()
        .with_ok("~S~peichern")
        .with_cancel("~A~bbruch");
    assert_eq!(captions.ok, "~S~peichern");
    assert_eq!(captions.cancel, "~A~bbruch");

    let input_box = InputBox::new_with_widget_ids(
        WidgetId::new(30),
        WidgetId::new(70),
        WidgetId::new(71),
        WidgetId::new(80),
        "Prompt",
        "~N~ame",
        16,
    )
    .with_title("Renamed Prompt")
    .with_help_ctx(88)
    .with_text("Ada")
    .with_captions(captions);
    assert_eq!(input_box.id(), WidgetId::new(30));
    assert_eq!(input_box.input_id(), WidgetId::new(71));
    assert_eq!(input_box.title(), "Renamed Prompt");

    let WidgetNode::Dialog(dialog) = WidgetNode::from(input_box) else {
        panic!("expected input box dialog");
    };
    assert_eq!(dialog.help_ctx(), 88);
    assert_eq!(
        descendant(&dialog.window.children, WidgetId::new(71)).and_then(|child| match child {
            WidgetNode::InputLine(input) if input.id() == WidgetId::new(71) => {
                Some(input.text().to_string())
            }
            _ => None,
        }),
        Some("Ada".to_string())
    );
    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(70)),
        Some(WidgetNode::Label(label)) if label.text() == "~N~ame"
    ));
    assert_eq!(
        dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(WidgetId::new(71))
    );
    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(80)),
        Some(WidgetNode::Button(button))
            if button.id() == WidgetId::new(80)
                && button.command() == CommandId::OK
                && button.label() == "~S~peichern"
                && button.role() == ButtonRole::Default
    ));
    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(81)),
        Some(WidgetNode::Button(button))
            if button.id() == WidgetId::new(81)
                && button.command() == CommandId::CANCEL
                && button.label() == "~A~bbruch"
                && button.role() == ButtonRole::Cancel
    ));
}

#[test]
fn dialog_escape_clears_focused_filter_input_before_canceling() {
    let dialog = Dialog::new(WidgetId::new(60), "Filter", Rect::new(0, 0, 40, 10))
        .with_child(
            FilterInput::with_bounds(WidgetId::new(61), Rect::new(2, 2, 20, 1), 16)
                .with_text("abc"),
        )
        .with_child(
            Button::with_bounds(
                WidgetId::new(62),
                Rect::new(24, 6, 10, 2),
                "Cancel",
                CommandId::CANCEL,
            )
            .cancel(),
        );

    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(dialog);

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
        Some(CommandId::FILTER_CHANGED)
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
        Some(CommandId::CANCEL)
    );
}

#[test]
fn message_box_uses_normal_button_style_and_preserves_button_row_geometry() {
    let message_box = MessageBox::new(WidgetId::new(10), "Hello", MessageBoxOptions::OK_CANCEL);

    let WidgetNode::Dialog(dialog) = WidgetNode::from(message_box) else {
        panic!("expected dialog");
    };

    let ok_id = WidgetId::new(10).child(10);
    let cancel_id = WidgetId::new(ok_id.0 + 1);
    assert_eq!(dialog.command_for(ok_id), Some(CommandId::OK));
    assert_eq!(dialog.command_for(cancel_id), Some(CommandId::CANCEL));
    let ok = dialog
        .window
        .children
        .iter()
        .find_map(|child| {
            child.absolute_bounds_for(ok_id, dialog.bounds().origin.offset(1, 1), dialog.bounds())
        })
        .expect("ok button");
    let cancel = dialog
        .window
        .children
        .iter()
        .find_map(|child| {
            child.absolute_bounds_for(
                cancel_id,
                dialog.bounds().origin.offset(1, 1),
                dialog.bounds(),
            )
        })
        .expect("cancel button");
    assert_eq!(ok.size, Size::new(10, 2));
    assert_eq!(cancel.size, Size::new(10, 2));
    assert!(ok.origin.x < cancel.origin.x);
}

#[test]
fn input_box_preserves_label_and_button_layout() {
    let input_box = InputBox::new(WidgetId::new(30), "Prompt", "~N~ame", 16);

    let WidgetNode::Dialog(dialog) = WidgetNode::from(input_box) else {
        panic!("expected dialog");
    };

    assert!(matches!(
        descendant(&dialog.window.children, WidgetId::new(30).child(1)),
        Some(WidgetNode::Label(label)) if !label.show_markers()
    ));
    assert_eq!(
        dialog.find_button_by_role(ButtonRole::Default),
        Some(WidgetId::new(30).child(10))
    );
    assert_eq!(
        dialog.find_button_by_role(ButtonRole::Cancel),
        Some(WidgetId::new(WidgetId::new(30).child(10).0 + 1))
    );
}

#[test]
fn dialog_default_button_hotkey_stays_yellow() {
    let mut root = Root::new(Rect::new(0, 0, 24, 10));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 18, 6)).with_child(
            Button::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 2, 8, 2),
                "~O~K",
                CommandId::OK,
            )
            .default(),
        ),
    );

    let surface = root.render();
    let hotkey = surface.get(7, 4).unwrap();

    assert_eq!(hotkey.symbol, "O");
    assert_eq!(hotkey.style.foreground, Color::Rgb(255, 255, 85));
    assert_eq!(hotkey.style.background, test_palette_color(2));
}

#[test]
fn file_dialog_matches_current_fvision_geometry_and_enter_from_input_hands_focus_to_list() {
    let file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    );

    assert_eq!(file_dialog.bounds(), Rect::new(0, 0, 51, 19));
    assert_eq!(file_dialog.file_name.bounds(), Rect::new(1, 2, 29, 1));
    assert_eq!(file_dialog.file_history.bounds(), Rect::new(30, 2, 3, 1));
    assert_eq!(file_dialog.file_list.bounds(), Rect::new(1, 5, 31, 8));
    assert_eq!(file_dialog.buttons[0].bounds(), Rect::new(35, 2, 11, 2));

    let mut root = Root::new(Rect::new(0, 0, 80, 24));
    let input_id = file_dialog.file_name.id();
    let list_id = file_dialog.file_list.id();
    root.push_child(file_dialog);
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
fn file_info_pane_uses_classic_cyan_on_blue_palette_and_inset_path() {
    let mut root = Root::new(Rect::new(0, 0, 80, 24));
    root.push_child(FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    ));

    let surface = root.render();
    let path_cell = surface.get(2, 16).unwrap();

    assert_ne!(path_cell.symbol, " ");
    assert_eq!(path_cell.style.background, Color::Rgb(0, 0, 170));
    assert_eq!(path_cell.style.foreground, Color::Rgb(0, 170, 170));
}

#[test]
fn file_info_pane_updates_path_mask_summary_and_empty_selection() {
    fn shrink_expected(text: &str, width: usize) -> String {
        let chars: Vec<char> = text.chars().collect();
        if chars.len() <= width {
            return text.to_string();
        }
        if width <= 3 {
            return chars.into_iter().take(width).collect();
        }
        let left = (width - 1) / 2;
        let right = width - left - 1;
        let mut output: String = chars.iter().take(left).collect();
        output.push('~');
        output.extend(chars.iter().rev().take(right).rev());
        output
    }

    fn row_text(surface: &Surface, y: usize) -> String {
        surface
            .rows()
            .nth(y)
            .expect("row")
            .iter()
            .map(|cell| cell.symbol.as_str())
            .collect::<String>()
    }

    let directory = PathBuf::from("alpha").join("beta").join("gamma");
    let file = FileDialogEntry {
        name: "report.txt".to_string(),
        is_dir: false,
        size: 1234,
        modified: None,
    };
    let dir = FileDialogEntry {
        name: "docs".to_string(),
        is_dir: true,
        size: 0,
        modified: None,
    };
    assert_eq!(file.display_name(), "report.txt");
    assert_eq!(dir.display_name(), "docs/");

    let mut pane = FileInfoPane::with_bounds(WidgetId::new(7), Rect::new(0, 0, 40, 2))
        .with_help_ctx(404)
        .with_contents("old", "old summary");
    assert_eq!(pane.id(), WidgetId::new(7));
    assert_eq!(pane.bounds(), Rect::new(0, 0, 40, 2));
    assert_eq!(pane.help_ctx(), 404);

    pane.update(&directory, "*.rs", Some(&file));
    let mut surface = Surface::new(Size::new(40, 2));
    pane.draw(
        &mut surface,
        Point::new(0, 0),
        Rect::new(0, 0, 40, 2),
        Point::new(0, 0),
    );
    let expected_path = shrink_expected(
        &format!("{}{}*.rs", directory.display(), std::path::MAIN_SEPARATOR),
        39,
    );
    assert!(row_text(&surface, 0).starts_with(&format!(" {expected_path}")));
    assert!(row_text(&surface, 1).contains("report.txt"));
    assert!(row_text(&surface, 1).contains("1234"));

    pane.update(&directory, "", None);
    let mut empty = Surface::new(Size::new(40, 2));
    pane.draw(
        &mut empty,
        Point::new(0, 0),
        Rect::new(0, 0, 40, 2),
        Point::new(0, 0),
    );
    assert!(row_text(&empty, 0).starts_with(&format!(" {}", directory.display())));
    assert!(row_text(&empty, 1).trim().is_empty());
}

#[test]
fn file_dialog_exposes_helper_widget_ids() {
    let file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        7,
    );

    assert_eq!(file_dialog.file_name_id(), WidgetId::new(101));
    assert_eq!(file_dialog.file_history_id(), WidgetId::new(103));
    assert_eq!(file_dialog.file_list_id(), WidgetId::new(104));
    assert_eq!(file_dialog.info_pane_id(), WidgetId::new(106));
}

#[test]
fn file_dialog_metadata_focus_help_and_command_state_stay_consistent() {
    let root = test_temp_directory("file-dialog-contracts");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");
    fs::write(current.join("main.rs"), b"fn main() {}\n").expect("create file");

    let mut file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*.rs",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        7,
    )
    .with_help_ctx(321)
    .with_title("Translated Open")
    .with_palette_family(PaletteFamily::Secondary)
    .with_file_name_text("main.rs");
    file_dialog.directory = current.clone();

    assert_eq!(file_dialog.title(), "Translated Open");
    assert_eq!(file_dialog.help_ctx(), 321);
    assert_eq!(
        file_dialog.first_focusable(),
        Some(file_dialog.file_name.id())
    );
    assert!(file_dialog.contains_focus(Some(file_dialog.file_list.id())));
    assert!(!file_dialog.contains_focus(None));
    assert_eq!(file_dialog.help_ctx_for(file_dialog.id()), Some(321));
    assert_eq!(
        file_dialog.help_ctx_for(file_dialog.file_name.id()),
        Some(file_dialog.file_name.help_ctx())
    );
    assert_eq!(
        file_dialog.help_ctx_for(file_dialog.info_pane.id()),
        Some(file_dialog.info_pane.help_ctx())
    );
    assert_eq!(file_dialog.help_ctx_for(WidgetId::new(999)), None);
    assert_eq!(
        file_dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(file_dialog.file_name.id())
    );
    assert_eq!(
        file_dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('f'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(file_dialog.file_list.id())
    );

    let mut focusable = Vec::new();
    file_dialog.collect_focusable_ids(&mut focusable);
    assert_eq!(focusable[0], file_dialog.file_name.id());
    assert!(focusable.contains(&file_dialog.file_list.id()));
    assert!(
        focusable
            .iter()
            .any(|id| file_dialog.command_for(*id).is_some())
    );

    let open_button = file_dialog
        .find_button_by_role(ButtonRole::Default)
        .unwrap();
    let cancel_button = file_dialog.find_button_by_role(ButtonRole::Cancel).unwrap();
    assert_eq!(
        file_dialog.command_for(open_button),
        Some(CommandId::FILE_OPEN)
    );
    assert_eq!(
        file_dialog.role_for(cancel_button),
        Some(ButtonRole::Cancel)
    );
    assert_eq!(file_dialog.feedback_for(open_button), None);
    assert_eq!(
        file_dialog.command_enabled_for(open_button, CommandId::FILE_OPEN, false),
        Some(true)
    );
    assert_eq!(
        file_dialog.command_enabled_for(open_button, CommandId::FILE_CLEAR, false),
        None
    );
    assert_eq!(
        file_dialog.command_enabled_for(WidgetId::new(999), CommandId::FILE_OPEN, false),
        None
    );
    assert_eq!(
        file_dialog.selected_path(),
        normalized_expected_path(&current.join("main.rs"))
    );

    let _ = file_dialog.file_name.set_text_content("");
    assert_eq!(
        file_dialog.command_enabled_for(open_button, CommandId::FILE_OPEN, false),
        Some(false)
    );
    assert_eq!(
        file_dialog.command_enabled_for(open_button, CommandId::FILE_CLEAR, false),
        None
    );
}

#[test]
fn file_dialog_submit_paths_validate_clear_filter_and_enter_directories() {
    let root = test_temp_directory("file-dialog-submit");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");
    fs::write(current.join("main.rs"), b"fn main() {}\n").expect("create file");

    let mut file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    );
    file_dialog.directory = current.clone();
    file_dialog.read_directory();

    let _ = file_dialog.file_name.set_text_content("   ");
    let empty = file_dialog.handle_submit(CommandId::FILE_OPEN);
    match empty {
        EventResult::Handled {
            focus, feedback, ..
        } => {
            assert_eq!(focus, None);
            let Some(FeedbackUpdate::Set(feedback)) = feedback else {
                panic!("expected missing-file-name feedback");
            };
            assert_eq!(feedback.message(), "Please enter or select a file name.");
            assert_eq!(feedback.source(), Some(file_dialog.file_name.id()));
        }
        other => panic!("expected validation feedback, got {other:?}"),
    }

    let _ = file_dialog.file_name.set_text_content("main.rs");
    assert_eq!(
        file_dialog.handle_submit(CommandId::FILE_CLEAR),
        EventResult::command(CommandId::FILE_CLEAR).with_focus(file_dialog.file_name.id())
    );
    assert_eq!(file_dialog.file_name.text(), "");

    let _ = file_dialog.file_name.set_text_content("*.rs");
    assert_eq!(
        file_dialog.handle_submit(CommandId::FILE_OPEN),
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
    assert_eq!(file_dialog.directory, current);
    assert_eq!(file_dialog.wildcard, "*.rs");
    assert_eq!(file_dialog.file_name.text(), "*.rs");

    let _ = file_dialog.file_name.set_text_content("child");
    assert_eq!(
        file_dialog.handle_submit(CommandId::FILE_OPEN),
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
    assert_eq!(file_dialog.directory, child);
    assert_eq!(file_dialog.file_name.text(), all_files_pattern());
}

#[test]
fn file_dialog_list_activation_handles_empty_parent_and_file_entries() {
    let root = test_temp_directory("file-dialog-activate");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");

    let mut file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    );
    file_dialog.file_entries.clear();
    file_dialog.file_list.items.clear();
    assert_eq!(
        file_dialog.activate_focused_entry(CommandId::FILE_OPEN),
        EventResult::ignored()
    );

    file_dialog.directory = current.clone();
    file_dialog.file_entries = vec![FileDialogEntry {
        name: "..".to_string(),
        is_dir: true,
        size: 0,
        modified: None,
    }];
    file_dialog.file_list.items = vec!["../".to_string()];
    assert_eq!(
        file_dialog.activate_focused_entry(CommandId::FILE_OPEN),
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
    assert_eq!(file_dialog.directory, root);

    file_dialog.directory = current.clone();
    file_dialog.file_entries = vec![FileDialogEntry {
        name: "notes.txt".to_string(),
        is_dir: false,
        size: 5,
        modified: None,
    }];
    file_dialog.file_list.items = vec!["notes.txt".to_string()];
    assert_eq!(
        file_dialog.activate_focused_entry(CommandId::FILE_OPEN),
        EventResult::command(CommandId::FILE_OPEN)
            .with_focus(file_dialog.file_name.id())
            .with_record_history()
    );
    assert_eq!(file_dialog.file_name.text(), "notes.txt");
}

#[test]
fn file_dialog_keeps_list_focus_after_opening_directory_from_list() {
    let mut file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    );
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

    let result = file_dialog.activate_focused_entry(CommandId::FILE_OPEN);

    assert_eq!(
        result,
        EventResult::handled().with_focus(file_dialog.file_list.id())
    );
}

#[test]
fn file_dialog_double_click_on_directory_activates_it_like_enter() {
    let mut file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    );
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
    assert_eq!(file_dialog.file_name.text(), all_files_pattern());
}

#[test]
fn file_dialog_list_selection_updates_filename_but_selected_path_stays_absolute() {
    let root = test_temp_directory("file-dialog-selection");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");
    let file_path = current.join("report.txt");
    fs::write(&file_path, b"demo").expect("create file");

    let mut file_dialog = FileDialog::new(
        WidgetId::new(1),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OK_BUTTON,
        9,
    );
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
    let mut file_dialog = FileDialog::new(
        WidgetId::new(100),
        "*",
        "Open",
        "~N~ame",
        FileDialogOptions::OPEN_BUTTON,
        1,
    );
    let cancel_button = file_dialog
        .buttons
        .iter()
        .find(|button| button.command() == CommandId::CANCEL)
        .expect("cancel button")
        .id();

    let result = file_dialog.route_event_to(
        cancel_button,
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    assert_eq!(result.command_id(), Some(CommandId::CANCEL));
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

    let mut dir_list = DirectoryListBox::with_bounds(WidgetId::new(1), Rect::new(0, 0, 29, 10));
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
fn directory_path_helpers_normalize_relative_and_display_forms() {
    let cwd = std::env::current_dir().expect("current dir");

    assert_eq!(normalize_directory_path(Path::new("")), cwd);
    assert_eq!(
        normalize_directory_path(Path::new("relative-child")),
        cwd.join("relative-child")
    );
    assert_eq!(
        directory_string_without_trailing_separator(Path::new("/")),
        std::path::MAIN_SEPARATOR.to_string()
    );
    assert_eq!(
        directory_string_with_trailing_separator(Path::new("/tmp")),
        format!("/tmp{}", std::path::MAIN_SEPARATOR)
    );
}

#[test]
fn dir_list_box_navigation_subdirectory_hints_and_mouse_activation_are_stable() {
    let root = test_temp_directory("dir-list-navigation");
    let current = root.join("current");
    let child = current.join("child");
    let grandchild = child.join("grandchild");
    fs::create_dir_all(&grandchild).expect("create grandchild");

    let mut dir_list =
        DirectoryListBox::with_bounds(WidgetId::new(1), Rect::new(0, 0, 29, 10)).with_help_ctx(404);
    dir_list.set_directory(&current);

    assert_eq!(dir_list.bounds(), Rect::new(0, 0, 29, 10));
    assert_eq!(dir_list.help_ctx(), 404);
    assert!(dir_list.selected_directory_has_subdirectories());
    assert_eq!(
        dir_list.route_event_to(
            dir_list.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::handled().with_focus(dir_list.id())
    );
    assert_eq!(dir_list.current_directory, current);

    assert!(dir_list.focus_directory(&child));
    assert_eq!(
        dir_list.route_event_to(
            dir_list.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::handled().with_focus(dir_list.id())
    );
    assert_eq!(dir_list.current_directory, child);

    assert_eq!(
        dir_list.route_event_to(
            dir_list.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::handled().with_focus(dir_list.id())
    );
    assert_eq!(dir_list.current_directory, current);

    let click = Point::new(1, 0);
    let clip = Rect::new(0, 0, 40, 12);
    let _ = dir_list.route_mouse_event_to(
        dir_list.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        clip,
    );
    let _ = dir_list.route_mouse_event_to(
        dir_list.id(),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        clip,
    );
    let _ = dir_list.route_mouse_event_to(
        dir_list.id(),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: click,
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(
        dir_list.route_mouse_event_to(
            dir_list.id(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position: click,
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::command(CommandId::CHANGE_DIR).with_focus(dir_list.id())
    );
    assert!(dir_list.cancel_pointer_interaction(dir_list.id()));
}

#[test]
fn change_directory_dialog_internal_commands_and_input_resolution_are_stable() {
    let root = test_temp_directory("change_directory-dialog-command-contracts");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9).with_directory(&current);
    let _ = dialog.dir_input.set_text_content("");
    assert_eq!(dialog.resolve_input_directory(), current);

    let _ = dialog.dir_input.set_text_content("child");
    assert_eq!(dialog.resolve_input_directory(), child);
    assert!(
        dialog
            .selected_directory()
            .ends_with(std::path::MAIN_SEPARATOR)
    );

    dialog.dir_list.entries.clear();
    assert_eq!(
        dialog.handle_internal_command(CommandId::CHANGE_DIR),
        EventResult::ignored()
    );

    dialog.set_directory(&current);
    assert!(dialog.dir_list.focus_directory(&child));
    assert_eq!(
        dialog.handle_internal_command(CommandId::CHANGE_DIR),
        EventResult::handled().with_focus(dialog.dir_list.id())
    );
    assert_eq!(dialog.dir_list.current_directory, child);

    assert_eq!(
        dialog.handle_internal_command(CommandId::OK),
        EventResult::command(CommandId::OK).with_focus(dialog.dir_input.id())
    );
    assert_eq!(
        dialog.handle_internal_command(CommandId::CANCEL),
        EventResult::command(CommandId::CANCEL).with_focus(dialog.dir_list.id())
    );
    assert_eq!(
        dialog.handle_internal_command(CommandId::new(0xDEAD)),
        EventResult::ignored()
    );

    let cwd = std::env::current_dir().expect("current dir");
    assert_eq!(
        dialog.handle_internal_command(CommandId::REVERT),
        EventResult::handled().with_focus(dialog.dir_list.id())
    );
    assert_eq!(dialog.dir_list.current_directory, cwd);
}

#[test]
fn change_directory_dialog_enter_on_tree_moves_into_selected_directory_and_keeps_list_focus() {
    let root = test_temp_directory("change_directory-dialog");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9).with_directory(&current);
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
fn change_directory_dialog_tree_right_enters_child_and_left_returns_to_parent() {
    let root = test_temp_directory("change_directory-dialog-arrows");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9).with_directory(&current);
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
fn change_directory_dialog_enter_on_input_moves_focus_to_tree_and_updates_directory() {
    let root = test_temp_directory("change_directory-dialog-input");
    let current = root.join("current");
    let child = current.join("child");
    fs::create_dir_all(&child).expect("create child");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9).with_directory(&current);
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
fn change_directory_dialog_tree_selection_updates_input_text() {
    let root = test_temp_directory("change_directory-dialog-selection");
    let current = root.join("current");
    let alpha = current.join("alpha");
    let beta = current.join("beta");
    fs::create_dir_all(&alpha).expect("create alpha");
    fs::create_dir_all(&beta).expect("create beta");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9).with_directory(&current);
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
fn change_directory_dialog_invalid_input_vetoes_ok_and_reports_feedback() {
    let root = test_temp_directory("change_directory-dialog-invalid-input");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(1), 9).with_directory(&current);
    let ok_button = dialog.find_button_by_role(ButtonRole::Default).unwrap();
    let missing = current.join("missing");
    let _ = dialog
        .dir_input
        .set_text_content(missing.to_string_lossy().to_string());

    assert_eq!(
        dialog.command_enabled_for(ok_button, CommandId::OK, false),
        Some(false)
    );
    let result = dialog.route_event_to(
        dialog.dir_input.id(),
        &Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
    );

    match result {
        EventResult::Handled {
            focus, feedback, ..
        } => {
            assert_eq!(focus, Some(dialog.dir_input.id()));
            let Some(FeedbackUpdate::Set(feedback)) = feedback else {
                panic!("expected invalid-directory feedback");
            };
            assert_eq!(feedback.message(), "Invalid directory.");
            assert_eq!(feedback.source(), Some(dialog.dir_input.id()));
        }
        other => panic!("expected handled validation error, got {other:?}"),
    }
}

#[test]
fn change_directory_dialog_mnemonics_hit_testing_and_roles_track_focus() {
    let root = test_temp_directory("change_directory-dialog-focus-contracts");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(10), 9)
        .with_directory(&current)
        .with_help_ctx(404);
    let clip = Rect::new(0, 0, 80, 30);

    assert_eq!(dialog.id(), WidgetId::new(10));
    assert_eq!(dialog.bounds(), Rect::new(0, 0, 48, 18));
    assert_eq!(dialog.help_ctx(), 404);
    assert!(dialog.contains_id(dialog.dir_history.id()));
    assert_eq!(dialog.help_ctx_for(dialog.id()), Some(404));
    assert_eq!(dialog.first_focusable(), Some(dialog.dir_input.id()));
    assert_eq!(
        dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(dialog.dir_input.id())
    );
    assert_eq!(
        dialog.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('t'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(dialog.dir_list.id())
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(2, 2), Point::new(0, 0), clip),
        Some(dialog.dir_input.id())
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(2, 5), Point::new(0, 0), clip),
        Some(dialog.dir_list.id())
    );
    assert_eq!(
        dialog.hit_test(Point::new(0, 0), Point::new(0, 0), clip),
        Some(dialog.id())
    );

    let mut focusable = Vec::new();
    dialog.collect_focusable_ids(&mut focusable);
    assert!(focusable.contains(&dialog.dir_input.id()));
    assert!(focusable.contains(&dialog.dir_list.id()));

    let ok_button = dialog.find_button_by_role(ButtonRole::Default).unwrap();
    assert_eq!(dialog.command_for(ok_button), Some(CommandId::OK));
    assert_eq!(dialog.role_for(ok_button), Some(ButtonRole::Default));
    assert_eq!(
        dialog.command_enabled_for(ok_button, CommandId::OK, false),
        Some(true)
    );

    dialog.apply_focus_change(Some(dialog.dir_input.id()), Some(dialog.dir_list.id()));
    let change_directory_button = dialog.find_button_by_role(ButtonRole::Default).unwrap();
    assert_eq!(
        dialog.command_for(change_directory_button),
        Some(CommandId::CHANGE_DIR)
    );
    assert_eq!(
        dialog.command_enabled_for(change_directory_button, CommandId::CHANGE_DIR, false),
        Some(true)
    );
    assert_eq!(
        dialog.command_enabled_for(change_directory_button, CommandId::REVERT, false),
        Some(true)
    );
    assert!(dialog.contains_focus(Some(dialog.dir_list.id())));
    assert!(!dialog.contains_focus(Some(WidgetId::new(999))));
}

#[test]
fn change_directory_dialog_command_cursor_and_pointer_contracts_are_stable() {
    let root = test_temp_directory("change_directory-dialog-routing-contracts");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");

    let mut dialog = ChangeDirectoryDialog::new(WidgetId::new(10), 9)
        .with_directory(&current)
        .with_palette_family(PaletteFamily::Secondary);
    let clip = Rect::new(0, 0, 80, 30);
    let ok_button = dialog.find_button_by_role(ButtonRole::Default).unwrap();

    assert!(dialog.first_invalid().is_none());
    assert!(
        dialog
            .text_cursor_position(Point::new(0, 0), clip, Some(dialog.dir_input.id()))
            .is_some()
    );
    assert_eq!(
        dialog.text_cursor_position(Point::new(0, 0), clip, Some(dialog.dir_list.id())),
        None
    );
    assert_eq!(
        dialog.command_enabled_for(WidgetId::new(999), CommandId::OK, false),
        None
    );

    let missing = current.join("missing");
    let _ = dialog
        .dir_input
        .set_text_content(missing.to_string_lossy().to_string());
    assert_eq!(
        dialog.command_enabled_for(ok_button, CommandId::OK, false),
        Some(false)
    );

    let _ = dialog
        .dir_input
        .set_text_content(current.to_string_lossy().to_string());
    let mut clipboard = Some("ignored".to_string());
    assert_eq!(
        dialog.route_command_to(ok_button, CommandId::FILE_OPEN, &mut clipboard),
        EventResult::ignored()
    );
    assert_eq!(
        dialog.route_command_to(ok_button, CommandId::OK, &mut clipboard),
        EventResult::command(CommandId::OK).with_focus(dialog.dir_input.id())
    );
    assert_eq!(clipboard, Some("ignored".to_string()));

    assert_eq!(
        dialog.route_event_to(
            WidgetId::new(999),
            &Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(
        dialog.route_event_to(
            dialog.id(),
            &Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            }),
        ),
        EventResult::command(CommandId::CANCEL)
    );

    dialog.dir_list.last_clicked_item = Some(0);
    assert!(dialog.cancel_pointer_interaction(dialog.dir_list.id()));
    assert_eq!(dialog.dir_list.last_clicked_item, None);
    assert!(dialog.cancel_pointer_interaction(dialog.id()));
    assert!(!dialog.cancel_pointer_interaction(WidgetId::new(999)));

    assert_eq!(
        dialog.route_mouse_event_to(
            WidgetId::new(999),
            MouseEvent::Move {
                position: Point::new(1, 1),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );
    assert_eq!(
        dialog.focus_target_at(Point::new(36, 6), Point::new(0, 0), clip),
        Some(ok_button)
    );
}

#[test]
fn edit_change_directory_dialog_builder_lowers_to_configured_change_directory_dialog() {
    let root = test_temp_directory("edit-change_directory-dialog-builder");
    let current = root.join("current");
    fs::create_dir_all(&current).expect("create current");

    let node: WidgetNode = EditableChangeDirectoryDialog::new(WidgetId::new(30), 12)
        .with_directory(&current)
        .with_help_ctx(505)
        .with_captions(
            ChangeDirectoryDialogCaptions::default()
                .with_directory_name("~P~ath")
                .with_directory_tree("~T~ree")
                .with_ok("~U~se")
                .with_change_directory("~O~pen")
                .with_revert("~R~eset"),
        )
        .with_title("Edit Directory")
        .into();

    let WidgetNode::ChangeDirectoryDialog(dialog) = node else {
        panic!("expected change_directory dialog");
    };

    assert_eq!(dialog.title(), "Edit Directory");
    assert_eq!(dialog.help_ctx(), 505);
    assert_eq!(dialog.input_label.text(), "~P~ath");
    assert_eq!(dialog.dir_list_label.text(), "~T~ree");
    assert_eq!(
        dialog
            .buttons
            .iter()
            .find(|button| button.command() == CommandId::OK)
            .map(Button::label),
        Some("~U~se")
    );
    assert_eq!(
        dialog.dir_input.text(),
        directory_string_without_trailing_separator(&current)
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
                .with_child(InputLine::with_bounds(
                    WidgetId::new(11),
                    Rect::new(1, 1, 10, 1),
                    16,
                )),
            TabPage::new("~O~ptions")
                .with_default_focus(WidgetId::new(21))
                .with_child(CheckBoxes::with_bounds(
                    WidgetId::new(21),
                    Rect::new(1, 1, 12, 1),
                    vec!["~R~ead only"],
                )),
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
    assert_eq!(
        result,
        EventResult::handled()
            .with_focus(WidgetId::new(21))
            .with_damage(WidgetId::new(1))
    );
}

#[test]
fn tab_alt_shortcut_switches_pages_but_skips_disabled_tab() {
    let mut tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 30, 8),
        vec![
            TabPage::new("~G~eneral")
                .with_default_focus(WidgetId::new(11))
                .with_child(InputLine::with_bounds(
                    WidgetId::new(11),
                    Rect::new(1, 1, 10, 1),
                    16,
                )),
            TabPage::new("~O~ptions")
                .with_default_focus(WidgetId::new(21))
                .with_child(CheckBoxes::with_bounds(
                    WidgetId::new(21),
                    Rect::new(1, 1, 12, 1),
                    vec!["~R~ead only"],
                )),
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
    assert_eq!(
        result,
        EventResult::handled()
            .with_focus(WidgetId::new(21))
            .with_damage(WidgetId::new(1))
    );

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
fn tab_empty_disabled_and_passive_pages_keep_stable_fallbacks() {
    let mut empty = Tab::new(WidgetId::new(1), Rect::new(0, 0, 20, 6), vec![]).with_help_ctx(10);
    let clip = Rect::new(0, 0, 40, 10);

    assert_eq!(empty.active_page(), 0);
    assert!(empty.active_page_ref().is_none());
    assert!(empty.active_page_mut().is_none());
    assert_eq!(empty.first_focusable(), None);
    assert_eq!(empty.help_ctx_for(WidgetId::new(1)), Some(10));
    assert_eq!(empty.help_ctx_for(WidgetId::new(99)), None);
    assert_eq!(
        empty.route_event_to(
            WidgetId::new(1),
            &Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(
        empty.route_mouse_event_to(
            WidgetId::new(1),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(0, 0),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );

    let all_disabled = Tab::new(
        WidgetId::new(2),
        Rect::new(0, 0, 24, 6),
        vec![
            TabPage::new("~O~ne").with_disabled(true),
            TabPage::new("~T~wo").with_disabled(true),
        ],
    );
    assert_eq!(all_disabled.active_page(), 0);
    assert_eq!(all_disabled.first_focusable(), Some(WidgetId::new(2)));

    let first_enabled = Tab::new(
        WidgetId::new(3),
        Rect::new(0, 0, 24, 6),
        vec![
            TabPage::new("~O~ne").with_disabled(true),
            TabPage::new("~T~wo").with_child(InputLine::with_bounds(
                WidgetId::new(31),
                Rect::new(1, 1, 8, 1),
                8,
            )),
        ],
    );
    assert_eq!(first_enabled.active_page(), 1);
    assert_eq!(first_enabled.first_focusable(), Some(WidgetId::new(31)));
}

#[test]
fn tab_header_mouse_and_focus_target_track_selectable_pages() {
    let mut tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 36, 8),
        vec![
            TabPage::new("~G~eneral")
                .with_default_focus(WidgetId::new(11))
                .with_child(InputLine::with_bounds(
                    WidgetId::new(11),
                    Rect::new(1, 1, 8, 1),
                    8,
                )),
            TabPage::new("~O~ptions")
                .with_default_focus(WidgetId::new(21))
                .with_child(InputLine::with_bounds(
                    WidgetId::new(21),
                    Rect::new(1, 1, 8, 1),
                    8,
                )),
            TabPage::new("~A~dvanced")
                .with_disabled(true)
                .with_child(InputLine::with_bounds(
                    WidgetId::new(31),
                    Rect::new(1, 1, 8, 1),
                    8,
                )),
        ],
    );
    let clip = Rect::new(0, 0, 60, 12);

    assert_eq!(
        tab.tab_index_at(Point::new(13, 0), Point::new(0, 0), clip),
        Some(1)
    );
    assert_eq!(
        tab.tab_index_at(Point::new(13, 2), Point::new(0, 0), clip),
        None
    );
    assert_eq!(
        tab.tab_index_at(Point::new(50, 0), Point::new(0, 0), clip),
        None
    );
    assert_eq!(
        tab.focus_target_at(Point::new(13, 0), Point::new(0, 0), clip),
        Some(WidgetId::new(21))
    );

    let result = tab.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(13, 0),
        },
        Point::new(0, 0),
        clip,
    );

    assert_eq!(
        result,
        EventResult::handled()
            .with_focus(WidgetId::new(21))
            .with_damage(WidgetId::new(1))
    );
    assert_eq!(tab.active_page(), 1);

    let disabled = tab.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(25, 0),
        },
        Point::new(0, 0),
        clip,
    );
    assert_eq!(disabled, EventResult::ignored());
    assert_eq!(tab.active_page(), 1);

    assert_eq!(
        tab.route_mouse_event_to(
            WidgetId::new(999),
            MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(13, 0),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );
}

#[test]
fn headless_tab_draws_page_content_without_frame_or_headers() {
    let mut root = Root::new(Rect::new(0, 0, 24, 8));
    root.push_child(
        Tab::new(
            WidgetId::new(1),
            Rect::new(2, 1, 12, 4),
            vec![
                TabPage::new("One").with_child(StaticText::with_bounds(
                    WidgetId::new(11),
                    Rect::new(0, 0, 8, 1),
                    "Page 1",
                )),
                TabPage::new("Two").with_child(StaticText::with_bounds(
                    WidgetId::new(12),
                    Rect::new(0, 0, 8, 1),
                    "Page 2",
                )),
            ],
        )
        .with_render_mode(TabRenderMode::Headless),
    );

    let first = root.render();
    assert_eq!(first.get(2, 1).unwrap().symbol, "P");
    assert_eq!(first.get(7, 1).unwrap().symbol, "1");
    assert_eq!(root.hit_test(Point::new(2, 1)), Some(WidgetId::new(1)));

    assert_eq!(root.tab_active_page(WidgetId::new(1)), Some(0));
    root.render_cached_with(|_| {});
    assert!(root.set_tab_active_page(WidgetId::new(1), 1));
    assert_eq!(root.tab_active_page(WidgetId::new(1)), Some(1));

    let mut metrics = RootRenderCacheMetrics::default();
    root.render_cached_with_observer(|_| {}, |observed| metrics = observed);
    assert_eq!(
        metrics,
        RootRenderCacheMetrics {
            rebuilt: false,
            damage_regions: 1,
            damage_cells: 48,
        }
    );

    let second = root.render();
    assert_eq!(second.get(2, 1).unwrap().symbol, "P");
    assert_eq!(second.get(7, 1).unwrap().symbol, "2");
    assert_eq!(root.hit_test(Point::new(2, 1)), Some(WidgetId::new(1)));
}

#[test]
fn visible_tab_keyboard_page_switch_damages_only_tab_bounds() {
    let mut root = Root::new(Rect::new(0, 0, 32, 10));
    root.push_child(Tab::new(
        WidgetId::new(1),
        Rect::new(2, 1, 16, 6),
        vec![
            TabPage::new("~O~ne").with_child(StaticText::with_bounds(
                WidgetId::new(11),
                Rect::new(0, 0, 8, 1),
                "Page 1",
            )),
            TabPage::new("~T~wo").with_child(StaticText::with_bounds(
                WidgetId::new(12),
                Rect::new(0, 0, 8, 1),
                "Page 2",
            )),
        ],
    ));
    root.set_focus(WidgetId::new(1));
    root.render_cached_with(|_| {});

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::PageDown,
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    }));

    assert_eq!(command, None);
    assert_eq!(root.tab_active_page(WidgetId::new(1)), Some(1));
    let mut metrics = RootRenderCacheMetrics::default();
    root.render_cached_with_observer(|_| {}, |observed| metrics = observed);
    assert_eq!(
        metrics,
        RootRenderCacheMetrics {
            rebuilt: false,
            damage_regions: 1,
            damage_cells: 96,
        }
    );
}

#[test]
fn headless_tab_ignores_visible_tab_keyboard_shortcuts() {
    let mut tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 12, 3),
        vec![TabPage::new("~O~ne"), TabPage::new("~T~wo")],
    )
    .with_render_mode(TabRenderMode::Headless);

    assert_eq!(
        tab.route_event_to(
            WidgetId::new(1),
            &Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(tab.active_page(), 0);

    assert_eq!(
        tab.route_event_to(
            WidgetId::new(1),
            &Event::Key(KeyEvent {
                code: KeyCode::Char('t'),
                modifiers: Modifiers {
                    alt: true,
                    ..Modifiers::default()
                },
            }),
        ),
        EventResult::ignored()
    );
    assert_eq!(tab.active_page(), 0);
}

#[test]
fn root_updates_button_label_by_widget_id() {
    let mut root = Root::new(Rect::new(0, 0, 20, 6));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Dialog", Rect::new(1, 1, 16, 4)).with_child(
            Button::with_bounds(
                WidgetId::new(2),
                Rect::new(3, 1, 10, 2),
                "~N~ext >",
                CommandId::OK,
            ),
        ),
    );

    assert!(root.set_button_label(WidgetId::new(2), "~F~inish"));
    let WidgetNode::Dialog(dialog) = &root.children[0] else {
        panic!("expected dialog");
    };
    let WidgetNode::Button(button) = &dialog.window.children[0] else {
        panic!("expected button");
    };
    assert_eq!(button.label(), "~F~inish");
    assert!(!root.set_button_label(WidgetId::new(999), "Missing"));
}

#[test]
fn tab_active_page_forwards_commands_hotkeys_feedback_and_cursor() {
    let mut tab = Tab::new(
        WidgetId::new(1),
        Rect::new(0, 0, 36, 9),
        vec![
            TabPage::new("~G~eneral")
                .with_default_focus(WidgetId::new(11))
                .with_child(
                    Label::with_bounds(WidgetId::new(10), Rect::new(1, 1, 8, 1), "~N~ame")
                        .with_link(WidgetId::new(11)),
                )
                .with_child(
                    InputLine::with_bounds(WidgetId::new(11), Rect::new(1, 2, 8, 1), 8)
                        .with_validator(require_non_empty)
                        .with_text("abc"),
                )
                .with_child(
                    Button::with_bounds(
                        WidgetId::new(12),
                        Rect::new(1, 4, 8, 1),
                        "~O~K",
                        CommandId::OK,
                    )
                    .with_role(ButtonRole::Default),
                ),
            TabPage::new("~O~ptions").with_child(Button::with_bounds(
                WidgetId::new(22),
                Rect::new(1, 1, 8, 1),
                "~A~pply",
                CommandId::EDIT,
            )),
        ],
    )
    .with_help_ctx(77);
    let clip = Rect::new(0, 0, 60, 12);

    assert_eq!(tab.command_for(WidgetId::new(12)), Some(CommandId::OK));
    assert_eq!(tab.command_for(WidgetId::new(22)), None);
    assert_eq!(
        tab.button_hotkey_target(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(WidgetId::new(12))
    );
    assert_eq!(
        tab.label_hotkey_target(KeyEvent {
            code: KeyCode::Char('n'),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        }),
        Some(WidgetId::new(11))
    );
    assert_eq!(
        tab.text_cursor_position(Point::new(0, 0), clip, Some(WidgetId::new(11))),
        Some(Point::new(3, 5))
    );
    assert_eq!(tab.help_ctx_for(WidgetId::new(999)), Some(77));

    assert!(
        tab.route_event_to(
            WidgetId::new(11),
            &Event::Key(KeyEvent {
                code: KeyCode::Backspace,
                modifiers: Modifiers::default(),
            }),
        )
        .is_handled()
    );
    assert_eq!(tab.first_invalid(), Some(WidgetId::new(11)));
    assert!(tab.feedback_for(WidgetId::new(11)).is_some());

    let switched = tab.route_event_to(
        WidgetId::new(11),
        &Event::Key(KeyEvent {
            code: KeyCode::PageDown,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );
    assert_eq!(
        switched,
        EventResult::handled()
            .with_focus(WidgetId::new(22))
            .with_damage(WidgetId::new(1))
    );
    assert_eq!(tab.command_for(WidgetId::new(22)), Some(CommandId::EDIT));
    assert_eq!(tab.command_for(WidgetId::new(12)), None);
}

#[test]
fn active_tab_label_uses_active_style_even_when_focus_is_outside_tab_group() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9))
            .with_child(InputLine::with_bounds(
                WidgetId::new(2),
                Rect::new(2, 1, 8, 1),
                8,
            ))
            .with_child(Tab::new(
                WidgetId::new(10),
                Rect::new(2, 3, 24, 5),
                vec![
                    TabPage::new("~G~eneral")
                        .with_default_focus(WidgetId::new(11))
                        .with_child(InputLine::with_bounds(
                            WidgetId::new(11),
                            Rect::new(1, 1, 8, 1),
                            8,
                        )),
                    TabPage::new("~O~ptions"),
                ],
            )),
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
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9)).with_child(Tab::new(
            WidgetId::new(10),
            Rect::new(2, 3, 24, 5),
            vec![TabPage::new("~G~eneral").with_child(InputLine::with_bounds(
                WidgetId::new(11),
                Rect::new(1, 1, 8, 1),
                8,
            ))],
        )),
    );

    root.set_focus(WidgetId::new(10));
    assert_ne!(root.focused(), Some(WidgetId::new(10)));
    assert_eq!(root.focused(), Some(WidgetId::new(11)));
}

#[test]
fn tab_default_focus_ignores_non_focusable_targets() {
    let page = TabPage::new("~N~otes")
        .with_default_focus(WidgetId::new(54))
        .with_child(StaticText::with_bounds(
            WidgetId::new(54),
            Rect::new(1, 1, 12, 1),
            "Passive content",
        ));

    assert_eq!(page.first_focusable(), None);
}

#[test]
fn switching_to_passive_tab_keeps_focus_in_same_dialog() {
    let mut root = Root::new(Rect::new(0, 0, 80, 25));
    root.push_child(
        Window::new(WidgetId::new(1), "Scratch", Rect::new(1, 1, 20, 8)).with_child(
            InputLine::with_bounds(WidgetId::new(2), Rect::new(2, 2, 10, 1), 10),
        ),
    );
    root.push_child(
        Dialog::new(WidgetId::new(10), "Tabs", Rect::new(25, 2, 40, 14))
            .with_child(Tab::new(
                WidgetId::new(20),
                Rect::new(2, 2, 30, 8),
                vec![
                    TabPage::new("~E~ditor")
                        .with_default_focus(WidgetId::new(21))
                        .with_child(InputLine::with_bounds(
                            WidgetId::new(21),
                            Rect::new(1, 1, 10, 1),
                            10,
                        )),
                    TabPage::new("~N~otes")
                        .with_default_focus(WidgetId::new(22))
                        .with_child(StaticText::with_bounds(
                            WidgetId::new(22),
                            Rect::new(1, 1, 16, 2),
                            "Passive tab page",
                        )),
                ],
            ))
            .with_child(
                Button::with_bounds(
                    WidgetId::new(11),
                    Rect::new(27, 10, 10, 2),
                    "~O~K",
                    CommandId::OK,
                )
                .with_role(ButtonRole::Default),
            ),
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
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9)).with_child(Tab::new(
            WidgetId::new(10),
            Rect::new(2, 3, 24, 5),
            vec![
                TabPage::new("~G~eneral"),
                TabPage::new("~A~dvanced").with_disabled(true),
            ],
        )),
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
fn monochrome_tab_hotkeys_use_white_on_black() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.set_theme(Theme::monochrome());
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9)).with_child(Tab::new(
            WidgetId::new(10),
            Rect::new(2, 3, 24, 5),
            vec![TabPage::new("~G~eneral"), TabPage::new("~O~ptions")],
        )),
    );

    let surface = root.render();
    let hotkey_style = Style::new(test_palette_color(15), test_palette_color(0));
    let header_row = surface.rows().nth(6).unwrap();
    let active_hotkey = header_row
        .iter()
        .find(|cell| cell.symbol == "G")
        .expect("active tab hotkey present");
    let inactive_hotkey = header_row
        .iter()
        .find(|cell| cell.symbol == "O")
        .expect("inactive tab hotkey present");

    assert_eq!(active_hotkey.style, hotkey_style);
    assert_eq!(inactive_hotkey.style, hotkey_style);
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
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9)).with_child(Tab::new(
            WidgetId::new(10),
            Rect::new(2, 3, 24, 5),
            vec![TabPage::new("~G~eneral"), TabPage::new("~O~ptions")],
        )),
    );

    let surface = root.render();
    assert_eq!(surface.get(4, 6).unwrap().symbol, "│");
}

#[test]
fn compact_tab_mode_removes_inter_tab_gap_and_uses_shared_boundaries() {
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(
        Dialog::new(WidgetId::new(1), "Tabs", Rect::new(1, 1, 30, 9)).with_child(
            Tab::new(
                WidgetId::new(10),
                Rect::new(2, 3, 24, 5),
                vec![
                    TabPage::new("~G~en"),
                    TabPage::new("~O~pt"),
                    TabPage::new("~T~ree"),
                ],
            )
            .with_render_mode(TabRenderMode::Compact),
        ),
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
    let mut outline = TreeView::with_bounds(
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
    let mut outline = TreeView::with_bounds(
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
    let mut outline = TreeView::with_bounds(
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
fn outline_keyboard_edges_scrollbars_and_pointer_cancel_are_stable() {
    let mut outline = TreeView::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 9, 2),
        TreeViewNode::new("Root")
            .with_child(
                TreeViewNode::new("src").with_expanded(false).with_child(
                    TreeViewNode::new("nested")
                        .with_expanded(false)
                        .with_child(TreeViewNode::new("very-long-file-name.rs")),
                ),
            )
            .with_child(TreeViewNode::new("tests"))
            .with_child(TreeViewNode::new("target")),
    )
    .with_help_ctx(88)
    .with_vertical_scrollbar()
    .with_horizontal_scrollbar();
    let clip = Rect::new(0, 0, 30, 10);

    assert!(outline.is_focusable());
    assert_eq!(outline.help_ctx(), 88);
    assert_eq!(outline.bounds(), Rect::new(1, 1, 9, 2));
    assert_eq!(
        outline.vertical_scrollbar_bounds(outline.bounds()),
        Rect::new(10, 1, 1, 2)
    );
    assert_eq!(
        outline.horizontal_scrollbar_bounds(outline.bounds()),
        Rect::new(1, 3, 9, 1)
    );

    assert!(
        outline
            .route_event_to(
                outline.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::PageDown,
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert_eq!(outline.focused_item, 2);
    assert_eq!(outline.top_item, 1);

    assert!(
        outline
            .route_event_to(
                outline.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::Home,
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert_eq!(outline.focused_item, 1);

    assert!(
        outline
            .route_event_to(
                outline.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::End,
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert_eq!(outline.focused_item, 2);

    assert!(
        outline
            .route_event_to(
                outline.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::PageUp,
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                }),
            )
            .is_handled()
    );
    assert_eq!(outline.focused_item, 0);

    assert!(outline.focus_item(1));
    assert!(
        outline
            .route_event_to(
                outline.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::Char('*'),
                    modifiers: Modifiers::default(),
                }),
            )
            .is_handled()
    );
    assert!(
        outline
            .visible_entries()
            .iter()
            .any(|entry| entry.text == "very-long-file-name.rs")
    );
    assert!(outline.has_active_horizontal_scrollbar());

    assert!(
        outline
            .route_event_to(
                outline.id(),
                &Event::Key(KeyEvent {
                    code: KeyCode::Right,
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                }),
            )
            .is_handled()
    );
    assert_eq!(outline.horizontal_offset, 1);

    assert_eq!(
        outline.hit_test(Point::new(10, 1), Point::new(0, 0), clip),
        Some(outline.id())
    );
    assert!(
        outline
            .route_mouse_event_to(
                outline.id(),
                MouseEvent::Down {
                    button: MouseButton::Left,
                    position: Point::new(2, 2),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert!(
        outline
            .route_mouse_event_to(
                outline.id(),
                MouseEvent::Drag {
                    button: MouseButton::Left,
                    position: Point::new(2, 1),
                    modifiers: Modifiers::default(),
                },
                Point::new(0, 0),
                clip,
            )
            .is_handled()
    );
    assert!(outline.cancel_pointer_interaction(outline.id()));
    assert!(!outline.cancel_pointer_interaction(WidgetId::new(99)));
    assert_eq!(
        outline.route_mouse_event_to(
            outline.id(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(2, 1),
            },
            Point::new(0, 0),
            clip,
        ),
        EventResult::ignored()
    );
}

#[test]
fn outline_mouse_graph_click_toggles_expansion_and_clamps_focus() {
    let mut outline = TreeView::with_bounds(
        WidgetId::new(1),
        Rect::new(2, 2, 20, 4),
        TreeViewNode::new("Root").with_child(
            TreeViewNode::new("Branch")
                .with_expanded(true)
                .with_child(TreeViewNode::new("Leaf A"))
                .with_child(TreeViewNode::new("Leaf B")),
        ),
    );
    outline.focus_item(3);
    assert_eq!(outline.visible_entries().len(), 4);

    let down = outline.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(5, 3),
        },
        Point::new(0, 0),
        Rect::new(0, 0, 40, 20),
    );
    assert_eq!(down.focus(), Some(WidgetId::new(1)));

    let up = outline.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::Up {
            button: MouseButton::Left,
            position: Point::new(5, 3),
        },
        Point::new(0, 0),
        Rect::new(0, 0, 40, 20),
    );

    assert!(up.is_handled());
    assert_eq!(outline.visible_entries().len(), 2);
    assert_eq!(outline.focused_item, 1);
}

#[test]
fn outline_horizontal_scrolling_uses_control_arrows_and_scrollbar() {
    let mut outline = TreeView::with_bounds(
        WidgetId::new(1),
        Rect::new(1, 1, 8, 3),
        TreeViewNode::new("Root").with_child(TreeViewNode::new("very-long-file-name.rs")),
    )
    .with_horizontal_scrollbar();

    assert!(outline.has_active_horizontal_scrollbar());
    let right = outline.route_event_to(
        WidgetId::new(1),
        &Event::Key(KeyEvent {
            code: KeyCode::Right,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        }),
    );
    assert!(right.is_handled());
    assert_eq!(outline.horizontal_offset, 1);

    let scrollbar_bounds = outline.horizontal_scrollbar_bounds(Rect::new(1, 1, 8, 3));
    let click = outline.route_mouse_event_to(
        WidgetId::new(1),
        MouseEvent::Down {
            button: MouseButton::Left,
            position: Point::new(scrollbar_bounds.right() - 1, scrollbar_bounds.top()),
        },
        Point::new(0, 0),
        Rect::new(0, 0, 30, 10),
    );
    assert!(click.is_handled());
    assert!(outline.horizontal_offset >= 1);
}

#[test]
fn outline_graph_strings_cover_leaf_branch_and_continuation_shapes() {
    assert_eq!(TreeView::graph_string(0, 0, false, false, true), "└──");
    assert_eq!(TreeView::graph_string(0, 0, true, true, false), "├─▾");
    assert_eq!(TreeView::graph_string(1, 1, true, false, true), "│  └─▸");
    assert_eq!(
        TreeView::graph_string(2, 0, false, false, false),
        "      ├──"
    );
}

#[test]
fn static_text_wraps_words_within_bounds() {
    let mut surface = Surface::new(crate::core::Size::new(12, 4));
    StaticText::with_bounds(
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

#[test]
fn retained_static_text_mutation_remeasures_and_rearranges_siblings() {
    let first = WidgetId::new(90_001);
    let second = WidgetId::new(90_002);
    let mut column = BorderBox::column(WidgetId::new(90_000)).with_spacing(1);
    column.push_child(StaticText::with_bounds(first, Rect::default(), "short"));
    column.push_child(StaticText::with_bounds(second, Rect::default(), "tail"));
    let window = Window::responsive(WidgetId::new(89_999), "Reflow")
        .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(14)))
        .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Fill))
        .with_viewport_margin(LayoutInsets::ZERO)
        .with_child(column);
    let mut root = Root::new(Rect::new(0, 0, 20, 10));
    root.push_child(window);
    root.render_cached_with_observer(|_| {}, |_| {});
    let top_level_before = root.children[0].bounds();
    let before = root.children[0]
        .absolute_bounds_for(second, root.bounds.origin, root.bounds)
        .expect("second text is mounted");

    assert!(root.set_static_text(first, "one two three four five six"));
    let after = root.children[0]
        .absolute_bounds_for(second, root.bounds.origin, root.bounds)
        .expect("second text remains mounted");
    assert!(after.origin.y > before.origin.y);
    assert!(!root.full_repaint_requested.get());
    assert_eq!(
        Root::coalesced_render_damage(root.render_damage.borrow().clone()),
        vec![Root::union_rect(
            top_level_before,
            root.children[0].bounds()
        )]
    );
}

#[test]
fn bounds_free_button_intrinsic_height_is_theme_independent() {
    let mut button: WidgetNode =
        Button::new(WidgetId::new(91_001), "~R~un", CommandId::new(1)).into();
    let available = MeasureContext::new(Size::new(40, 10));

    button.apply_theme_in_context(
        &Theme::classic(),
        ControlThemeContext::Window(PaletteFamily::Primary),
    );
    assert_eq!(button.measure(available).height.preferred, 2);

    button.apply_theme_in_context(
        &Theme::dark(),
        ControlThemeContext::Window(PaletteFamily::Primary),
    );
    assert_eq!(button.measure(available).height.preferred, 2);

    button.apply_theme_in_context(
        &Theme::monochrome(),
        ControlThemeContext::Window(PaletteFamily::Primary),
    );
    assert_eq!(button.measure(available).height.preferred, 2);

    let fixed: WidgetNode = Button::with_bounds(
        WidgetId::new(91_002),
        Rect::new(0, 0, 8, 1),
        "~R~un",
        CommandId::new(1),
    )
    .into();
    assert_eq!(fixed.measure(available).height.preferred, 1);
}

#[test]
fn theme_switch_preserves_retained_button_geometry() {
    let button_id = WidgetId::new(92_001);
    let tail_id = WidgetId::new(92_002);
    let mut column = BorderBox::column(WidgetId::new(92_000));
    column.push_child(Button::new(button_id, "~R~un", CommandId::new(1)));
    column.push_child(StaticText::with_bounds(tail_id, Rect::default(), "tail"));
    let window = Window::responsive(WidgetId::new(91_999), "Buttons")
        .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(20)))
        .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content))
        .with_viewport_margin(LayoutInsets::ZERO)
        .with_child(column);
    let mut root = Root::new(Rect::new(0, 0, 30, 12));

    root.push_child(window);
    let classic_button = descendant(&root.children, button_id)
        .expect("button")
        .bounds();
    let classic_tail = descendant(&root.children, tail_id).expect("tail").bounds();
    assert_eq!(classic_button.size.height, 2);

    root.set_theme(Theme::monochrome());
    let mono_button = descendant(&root.children, button_id)
        .expect("button")
        .bounds();
    let mono_tail = descendant(&root.children, tail_id).expect("tail").bounds();
    assert_eq!(mono_button.size.height, classic_button.size.height);
    assert_eq!(mono_tail.origin.y, classic_tail.origin.y);

    root.set_theme(Theme::dark());
    let dark_button = descendant(&root.children, button_id)
        .expect("button")
        .bounds();
    let dark_tail = descendant(&root.children, tail_id).expect("tail").bounds();
    assert_eq!(dark_button.size.height, classic_button.size.height);
    assert_eq!(dark_tail.origin.y, classic_tail.origin.y);
}

#[test]
fn row_layout_reserves_shadow_cell_for_buttons_in_every_theme() {
    let first = WidgetId::new(93_001);
    let second = WidgetId::new(93_002);
    let mut row = BorderBox::row(WidgetId::new(93_000)).with_spacing(1);
    row.push_child(Button::new(first, "One", CommandId::new(1)));
    row.push_child(Button::new(second, "Two", CommandId::new(2)));
    let window = Window::responsive(WidgetId::new(92_999), "Buttons")
        .with_width_policy(AxisSizePolicy::new(AxisSizeTarget::Content))
        .with_height_policy(AxisSizePolicy::new(AxisSizeTarget::Content))
        .with_viewport_margin(LayoutInsets::ZERO)
        .with_child(row);
    let mut root = Root::new(Rect::new(0, 0, 40, 12));
    root.push_child(window);

    let classic_first = descendant(&root.children, first).expect("first").bounds();
    let classic_second = descendant(&root.children, second).expect("second").bounds();
    assert_eq!(classic_first.size.width, 7);
    assert_eq!(classic_second.origin.x - classic_first.right(), 2);

    root.set_theme(Theme::monochrome());
    let mono_first = descendant(&root.children, first).expect("first").bounds();
    let mono_second = descendant(&root.children, second).expect("second").bounds();
    assert_eq!(mono_first, classic_first);
    assert_eq!(mono_second, classic_second);
}

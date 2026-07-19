use crate::core::{
    AxisSizePolicy, Cell, CommandId, ControlThemeContext, ControlThemeSet, Event, KeyCode,
    KeyEvent, LayoutInsets, Modifiers, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Style,
    Surface, SyntaxHighlighter, SyntaxLineTokens, SyntaxScopeStyle, SyntaxScopeStyleRule,
    SyntaxState, SyntaxTheme, SyntaxTokenSpan, Theme, ThemeMode,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::Window;
use super::commands::{is_editor_command, is_file_editor_command, is_window_shell_command};
use super::events::{EventResult, Feedback};
use super::file_dialogs::normalize_file_dialog_path;
use super::identity::{ButtonRole, HelpContext, NO_HELP_CONTEXT, WidgetId};
use super::indicator::Indicator;
use super::scrollbar::{StandardScrollBar, StandardScrollBarOptions};
use super::text::{
    byte_index_at_char, char_index_for_display_column, display_width_up_to_char, grapheme_cells,
};
use super::visuals::{FrameVisualState, Themed};

#[derive(Debug, Clone)]
pub struct Editor {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    lines: Vec<String>,
    cursor: Point,
    selection_anchor: Option<Point>,
    delta: Point,
    limit: Point,
    clipboard: Option<String>,
    undo_stack: Vec<EditorSnapshot>,
    redo_stack: Vec<EditorSnapshot>,
    modified: bool,
    auto_indent: bool,
    word_wrap: bool,
    tab_input: EditorTabInput,
    horizontal_scrollbar: Option<StandardScrollBar>,
    vertical_scrollbar: Option<StandardScrollBar>,
    style: Themed<Style>,
    focused_style: Themed<Style>,
    selection_style: Themed<Style>,
    syntax_theme: SyntaxTheme,
    syntax_theme_mode: ThemeMode,
    syntax_highlighter: Option<Box<dyn SyntaxHighlighter>>,
    syntax_scope_styles: Vec<SyntaxScopeStyleRule>,
    syntax_cache: Vec<EditorSyntaxLineCache>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EditorSyntaxLineCache {
    start_state: SyntaxState,
    end_state: SyntaxState,
    spans: Vec<SyntaxTokenSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EditorSnapshot {
    lines: Vec<String>,
    cursor: Point,
    selection_anchor: Option<Point>,
    delta: Point,
    modified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTabInput {
    FocusTraversal,
    LiteralTab,
    Spaces(u16),
}

impl Editor {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        let mut editor = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            lines: Vec::new(),
            cursor: Point::new(0, 0),
            selection_anchor: None,
            delta: Point::new(0, 0),
            limit: Point::new(0, 0),
            clipboard: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            modified: false,
            auto_indent: false,
            word_wrap: false,
            tab_input: EditorTabInput::FocusTraversal,
            horizontal_scrollbar: None,
            vertical_scrollbar: None,
            style: Themed::new(theme.window_controls.editor.normal_style),
            focused_style: Themed::new(theme.window_controls.editor.focused_style),
            selection_style: Themed::new(theme.window_controls.editor.selection_style),
            syntax_theme: theme.window_controls.editor.syntax,
            syntax_theme_mode: theme.mode,
            syntax_highlighter: None,
            syntax_scope_styles: Vec::new(),
            syntax_cache: Vec::new(),
        };
        editor.set_text(text);
        editor
    }
    #[must_use]
    pub fn new(id: WidgetId, text: impl Into<String>) -> Self {
        Self::with_bounds(id, Rect::default(), text)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.horizontal_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::horizontal(),
            &Theme::default(),
            ControlThemeContext::Desktop,
        ));
        self.sync_scrollbars();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.vertical_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::vertical(),
            &Theme::default(),
            ControlThemeContext::Desktop,
        ));
        self.sync_scrollbars();
        self
    }

    #[must_use]
    pub fn with_focused_style(mut self, style: Style) -> Self {
        self.focused_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_selection_style(mut self, style: Style) -> Self {
        self.selection_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_syntax_highlighter<H>(mut self, highlighter: H) -> Self
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        self.set_syntax_highlighter(highlighter);
        self
    }

    #[must_use]
    pub fn without_syntax_highlighter(mut self) -> Self {
        self.clear_syntax_highlighter();
        self
    }

    #[must_use]
    pub fn with_syntax_scope_style(mut self, rule: SyntaxScopeStyleRule) -> Self {
        self.syntax_scope_styles.push(rule);
        self
    }

    #[must_use]
    pub const fn with_tab_input(mut self, tab_input: EditorTabInput) -> Self {
        self.tab_input = tab_input;
        self
    }

    #[must_use]
    pub const fn with_tab_width(mut self, width: u16) -> Self {
        self.tab_input = EditorTabInput::Spaces(width);
        self
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn set_text_content(&mut self, text: impl Into<String>) {
        self.set_text(text);
    }

    pub fn set_tab_input(&mut self, tab_input: EditorTabInput) {
        self.tab_input = tab_input;
    }

    pub fn set_tab_width(&mut self, width: u16) {
        self.tab_input = EditorTabInput::Spaces(width);
    }

    pub fn set_syntax_highlighter<H>(&mut self, highlighter: H)
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        self.syntax_highlighter = Some(Box::new(highlighter));
        self.retokenize_syntax_from(0, true);
    }

    pub fn clear_syntax_highlighter(&mut self) {
        self.syntax_highlighter = None;
        self.syntax_cache.clear();
    }

    pub fn add_syntax_scope_style(&mut self, rule: SyntaxScopeStyleRule) {
        self.syntax_scope_styles.push(rule);
    }

    pub fn clear_syntax_scope_styles(&mut self) {
        self.syntax_scope_styles.clear();
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.editor.normal_style);
        self.focused_style
            .apply_theme(controls.editor.focused_style);
        self.selection_style
            .apply_theme(controls.editor.selection_style);
        self.syntax_theme = controls.editor.syntax;
    }

    pub(super) fn apply_theme_in_context(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.apply_control_theme(controls);
        self.syntax_theme_mode = theme.mode;
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme_in_context(theme, context);
        }
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme_in_context(theme, context);
        }
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection_bounds()?;
        if start == end {
            return None;
        }

        if start.y == end.y {
            let line = &self.lines[start.y as usize];
            let start_byte = byte_index_at_char(line, start.x as usize);
            let end_byte = byte_index_at_char(line, end.x as usize);
            return Some(line[start_byte..end_byte].to_string());
        }

        let start_y = start.y as usize;
        let end_y = end.y as usize;
        let start_byte = byte_index_at_char(&self.lines[start_y], start.x as usize);
        let end_byte = byte_index_at_char(&self.lines[end_y], end.x as usize);

        let mut parts = Vec::new();
        parts.push(self.lines[start_y][start_byte..].to_string());
        if end_y > start_y + 1 {
            parts.extend(
                self.lines[(start_y + 1)..end_y]
                    .iter()
                    .map(|line| format!("\n{line}")),
            );
        }
        parts.push(format!("\n{}", &self.lines[end_y][..end_byte]));
        Some(parts.concat())
    }

    pub(super) fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            lines: self.lines.clone(),
            cursor: self.cursor,
            selection_anchor: self.selection_anchor,
            delta: self.delta,
            modified: self.modified,
        }
    }

    pub(super) fn handle_command(
        &mut self,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match command {
            CommandId::CUT => {
                let Some(clipped) = self.selected_text() else {
                    return EventResult::handled();
                };
                self.clipboard = Some(clipped.clone());
                *clipboard = Some(clipped);
                self.push_undo_checkpoint();
                let _ = self.delete_selection_if_any_raw();
                EventResult::handled()
            }
            CommandId::COPY => {
                if let Some(text) = self.selected_text() {
                    self.clipboard = Some(text.clone());
                    *clipboard = Some(text);
                }
                EventResult::handled()
            }
            CommandId::PASTE => {
                let Some(text) = clipboard.clone().or_else(|| self.clipboard.clone()) else {
                    return EventResult::handled();
                };
                self.clipboard = Some(text.clone());
                self.push_undo_checkpoint();
                self.insert_text_raw(&text);
                EventResult::handled()
            }
            CommandId::UNDO => {
                if !self.can_undo() {
                    return EventResult::handled();
                }
                self.redo_stack.push(self.snapshot());
                let previous = self
                    .undo_stack
                    .pop()
                    .expect("undo stack should have at least 2");
                self.restore_snapshot(previous);
                EventResult::handled()
            }
            CommandId::REDO => {
                if !self.can_redo() {
                    return EventResult::handled();
                }
                let Some(state) = self.redo_stack.pop() else {
                    return EventResult::handled();
                };
                self.undo_stack.push(self.snapshot());
                self.restore_snapshot(state);
                EventResult::handled()
            }
            _ => EventResult::ignored(),
        }
    }

    pub(super) fn command_enabled_for(
        &self,
        command: CommandId,
        clipboard_available: bool,
    ) -> bool {
        match command {
            CommandId::CUT | CommandId::COPY => self.has_selection(),
            CommandId::PASTE => clipboard_available || self.clipboard.is_some(),
            CommandId::UNDO => self.can_undo(),
            CommandId::REDO => self.can_redo(),
            _ => false,
        }
    }

    pub(super) fn restore_snapshot(&mut self, state: EditorSnapshot) {
        self.lines = state.lines;
        self.cursor = state.cursor;
        self.selection_anchor = state.selection_anchor;
        self.delta = state.delta;
        self.modified = state.modified;
        self.recalculate_limit();
        self.track_cursor();
        self.retokenize_syntax_from(0, true);
    }

    pub(super) fn push_undo_checkpoint(&mut self) {
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    pub(super) fn can_undo(&self) -> bool {
        self.undo_stack.len() > 1
    }

    pub(super) fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub(super) fn maybe_keep_initial_undo_state(&mut self) {
        if self.undo_stack.is_empty() {
            self.undo_stack.push(self.snapshot());
        }
    }

    pub(super) fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.lines = text.lines().map(str::to_owned).collect();
        if self.lines.is_empty() || text.ends_with('\n') {
            self.lines.push(String::new());
        }
        self.cursor = Point::new(0, 0);
        self.selection_anchor = None;
        self.clipboard = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.modified = false;
        self.recalculate_limit();
        self.track_cursor();
        self.maybe_keep_initial_undo_state();
        self.retokenize_syntax_from(0, true);
    }

    pub(super) fn resize_to_fit_content_area(&mut self, content_size: crate::core::Size) {
        self.bounds.size = content_size;
        self.recalculate_limit();
        self.track_cursor();
    }

    pub(super) fn horizontal_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        (
            self.delta.x,
            0,
            self.max_delta_x(),
            (self.viewport_size().width.saturating_sub(1) as i32).max(1),
            1,
        )
    }

    pub(super) fn vertical_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        (
            self.delta.y,
            0,
            self.max_delta_y(),
            (self.viewport_size().height.saturating_sub(1) as i32).max(1),
            1,
        )
    }

    pub(super) fn apply_standard_scrollbar_values(
        &mut self,
        horizontal: Option<i32>,
        vertical: Option<i32>,
    ) {
        self.delta = Point::new(
            horizontal
                .unwrap_or(self.delta.x)
                .clamp(0, self.max_delta_x()),
            vertical
                .unwrap_or(self.delta.y)
                .clamp(0, self.max_delta_y()),
        );
        self.sync_scrollbars();
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers,
            }) if modifiers.control && !modifiers.shift && !modifiers.alt => {
                // Keep editing shortcuts as command signals so command surfaces can
                // consume them before any character insertion logic runs.
                match ch.to_ascii_lowercase() {
                    'x' => EventResult::command(CommandId::CUT),
                    'c' => EventResult::command(CommandId::COPY),
                    'v' => EventResult::command(CommandId::PASTE),
                    'z' => EventResult::command(CommandId::UNDO),
                    'y' => EventResult::command(CommandId::REDO),
                    _ => EventResult::ignored(),
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.move_left(modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.move_right(modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.move_vertical(-1, modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.move_vertical(1, modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.begin_selection_if_needed(modifiers.shift);
                self.cursor.x = 0;
                self.finish_selection_if_needed(modifiers.shift);
                self.track_cursor();
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.begin_selection_if_needed(modifiers.shift);
                self.cursor.x = self.current_line_len();
                self.finish_selection_if_needed(modifiers.shift);
                self.track_cursor();
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.move_vertical(-self.page_step_y(), modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if !modifiers.alt && !modifiers.control => {
                self.move_vertical(self.page_step_y(), modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Backspace,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.backspace();
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Delete,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.delete();
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.insert_newline();
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers,
            }) if *modifiers == Modifiers::default() => match self.tab_input {
                EditorTabInput::FocusTraversal => EventResult::ignored(),
                EditorTabInput::LiteralTab => {
                    self.insert_text("\t");
                    EventResult::handled()
                }
                EditorTabInput::Spaces(count) if count > 0 => {
                    self.insert_text(&" ".repeat(count as usize));
                    EventResult::handled()
                }
                EditorTabInput::Spaces(_) => EventResult::ignored(),
            },
            Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers,
            }) if *modifiers == Modifiers::default() && !ch.is_control() => {
                let mut buf = String::new();
                buf.push(*ch);
                self.insert_text(&buf);
                EventResult::handled()
            }
            _ => EventResult::ignored(),
        }
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(editor_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let content_bounds = self.content_bounds_in(absolute_bounds);
        let content_hit_bounds = content_bounds.intersect(editor_clip);
        let horizontal_scrollbar_hit_bounds = self
            .horizontal_scrollbar
            .as_ref()
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(editor_clip));
        let vertical_scrollbar_hit_bounds = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(editor_clip));

        let horizontal_scrollbar_value = if let (Some(scrollbar), Some(bounds)) = (
            &mut self.horizontal_scrollbar,
            horizontal_scrollbar_hit_bounds,
        ) {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = horizontal_scrollbar_value {
            self.apply_standard_scrollbar_values(Some(value), None);
            return EventResult::handled().with_focus(self.id);
        }

        let vertical_scrollbar_value = if let (Some(scrollbar), Some(bounds)) =
            (&mut self.vertical_scrollbar, vertical_scrollbar_hit_bounds)
        {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = vertical_scrollbar_value {
            self.apply_standard_scrollbar_values(None, Some(value));
            return EventResult::handled().with_focus(self.id);
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if content_hit_bounds.is_some_and(|bounds| bounds.contains(position)) => {
                self.selection_anchor = None;
                self.set_cursor_from_screen(position, content_bounds);
                self.selection_anchor = Some(self.cursor);
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Drag { position, .. } => {
                if self.selection_anchor.is_some() {
                    self.set_cursor_from_screen(position, content_bounds);
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Move { .. } => EventResult::ignored(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if self.selection_anchor.is_some() {
                    self.set_cursor_from_screen(position, content_bounds);
                    if !self.has_selection() {
                        self.selection_anchor = None;
                    }
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::ScrollUp { position }
                if content_hit_bounds.is_some_and(|bounds| bounds.contains(position))
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                self.delta.y = (self.delta.y - 1).max(0);
                self.sync_scrollbars();
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::ScrollDown { position }
                if content_hit_bounds.is_some_and(|bounds| bounds.contains(position))
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                self.delta.y = (self.delta.y + 1).min(self.max_delta_y());
                self.sync_scrollbars();
                EventResult::handled().with_focus(self.id)
            }
            _ => EventResult::ignored(),
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        let content_hit = self
            .content_bounds_in(absolute_bounds)
            .intersect(hit_bounds)
            .is_some_and(|bounds| bounds.contains(point));
        let horizontal_scrollbar_hit = self
            .horizontal_scrollbar
            .as_ref()
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(hit_bounds))
            .is_some_and(|bounds| bounds.contains(point));
        let vertical_scrollbar_hit = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(hit_bounds))
            .is_some_and(|bounds| bounds.contains(point));

        (content_hit || horizontal_scrollbar_hit || vertical_scrollbar_hit).then_some(self.id)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let content_bounds = self.content_bounds_in(absolute_bounds);
        let Some(content_clip) = content_bounds.intersect(clipped_bounds) else {
            return;
        };
        let style = if focused == Some(self.id) {
            self.focused_style.resolve()
        } else {
            self.style.resolve()
        };
        let selection_style = self.selection_style.resolve();

        for y in absolute_bounds.top()..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let visible_height = content_bounds.size.height as usize;
        let visible_width = content_bounds.size.width as usize;
        for (row, line) in self
            .lines
            .iter()
            .skip(self.delta.y.max(0) as usize)
            .take(visible_height)
            .enumerate()
        {
            let doc_y = self.delta.y.max(0) + row as i32;
            let viewport_left = display_width_up_to_char(line, self.delta.x.max(0) as usize);
            let viewport_right = viewport_left + visible_width;
            let mut cell_left = 0usize;
            for cell in grapheme_cells(line) {
                let cell_right = cell_left + cell.width;
                if cell_right <= viewport_left {
                    cell_left = cell_right;
                    continue;
                }
                if cell_left >= viewport_right {
                    break;
                }
                let screen_col = cell_left.saturating_sub(viewport_left);
                let syntax_style = self.syntax_style_for_range(
                    doc_y as usize,
                    cell.start_char,
                    cell.end_char,
                    style,
                );
                let cell_style = if self.is_selected_range(
                    doc_y,
                    cell.start_char as i32,
                    cell.end_char as i32,
                ) {
                    selection_style
                } else {
                    syntax_style
                };
                let _ = surface.write_cell(
                    Point::new(
                        content_bounds.left() + screen_col as i32,
                        content_bounds.top() + row as i32,
                    ),
                    Cell::new(cell.text.to_string(), cell_style),
                    surface_origin,
                    content_clip,
                );
                cell_left = cell_right;
            }
        }

        if let Some(scrollbar) = &self.horizontal_scrollbar {
            scrollbar.draw(
                surface,
                self.horizontal_scrollbar_bounds(absolute_bounds),
                clip,
                surface_origin,
            );
        }
        if let Some(scrollbar) = &self.vertical_scrollbar {
            scrollbar.draw(
                surface,
                self.vertical_scrollbar_bounds(absolute_bounds),
                clip,
                surface_origin,
            );
        }
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        if focused != Some(self.id) {
            return None;
        }
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let content_bounds = self.content_bounds_in(absolute_bounds);
        let visible = content_bounds.intersect(clip)?;
        let line = self.lines.get(self.cursor.y as usize)?;
        let viewport_left = display_width_up_to_char(line, self.delta.x.max(0) as usize) as i32;
        let cursor_col = display_width_up_to_char(line, self.cursor.x as usize) as i32;
        let x = content_bounds.left() + cursor_col - viewport_left;
        let y = content_bounds.top() + self.cursor.y - self.delta.y;
        let point = Point::new(x, y);
        visible.contains(point).then_some(point)
    }

    pub(super) fn cursor_location(&self) -> Point {
        self.cursor
    }

    pub(super) fn modified(&self) -> bool {
        self.modified
    }

    pub(super) fn auto_indent(&self) -> bool {
        self.auto_indent
    }

    pub(super) fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    pub(super) fn set_cursor_from_screen(&mut self, position: Point, absolute_bounds: Rect) {
        let local_x = (position.x - absolute_bounds.left()).max(0);
        let local_y = (position.y - absolute_bounds.top()).max(0) + self.delta.y;
        let line_index = local_y.clamp(0, self.lines.len() as i32 - 1);
        let line = &self.lines[line_index as usize];
        let viewport_left = display_width_up_to_char(line, self.delta.x.max(0) as usize);
        let target_column = viewport_left + local_x as usize;
        self.cursor.y = line_index;
        self.cursor.x = char_index_for_display_column(line, target_column)
            .min(self.line_len(line_index) as usize) as i32;
        self.track_cursor();
    }

    pub(super) fn move_left(&mut self, extend: bool) {
        self.begin_selection_if_needed(extend);
        if self.cursor.x > 0 {
            self.cursor.x -= 1;
        } else if self.cursor.y > 0 {
            self.cursor.y -= 1;
            self.cursor.x = self.line_len(self.cursor.y);
        }
        self.finish_selection_if_needed(extend);
        self.track_cursor();
    }

    pub(super) fn move_right(&mut self, extend: bool) {
        self.begin_selection_if_needed(extend);
        let line_len = self.current_line_len();
        if self.cursor.x < line_len {
            self.cursor.x += 1;
        } else if self.cursor.y + 1 < self.lines.len() as i32 {
            self.cursor.y += 1;
            self.cursor.x = 0;
        }
        self.finish_selection_if_needed(extend);
        self.track_cursor();
    }

    pub(super) fn move_vertical(&mut self, delta_y: i32, extend: bool) {
        self.begin_selection_if_needed(extend);
        self.cursor.y = (self.cursor.y + delta_y).clamp(0, self.lines.len() as i32 - 1);
        self.cursor.x = self.cursor.x.min(self.current_line_len());
        self.finish_selection_if_needed(extend);
        self.track_cursor();
    }

    // User-facing edit entry points create undo checkpoints first. The paired
    // `*_raw` helpers let command handlers and composed edits reuse the same
    // buffer mutation logic without pushing duplicate history states.
    pub(super) fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.push_undo_checkpoint();
        self.insert_text_raw(text);
    }

    pub(super) fn insert_text_raw(&mut self, text: &str) {
        let _ = self.delete_selection_if_any_raw();
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
        let byte_index = byte_index_at_char(&self.lines[y], x);
        self.lines[y].insert_str(byte_index, text);
        self.cursor.x += text.chars().count() as i32;
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
        self.retokenize_syntax_from(y, false);
    }

    pub(super) fn insert_newline(&mut self) {
        self.push_undo_checkpoint();
        self.insert_newline_raw();
    }

    pub(super) fn insert_newline_raw(&mut self) {
        let _ = self.delete_selection_if_any_raw();
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
        let byte_index = byte_index_at_char(&self.lines[y], x);
        let remainder = self.lines[y].split_off(byte_index);
        self.lines.insert(y + 1, remainder);
        self.cursor.y += 1;
        self.cursor.x = 0;
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
        self.retokenize_syntax_from(y, true);
    }

    pub(super) fn backspace(&mut self) {
        if !self.can_backspace() {
            return;
        }
        self.push_undo_checkpoint();
        let _ = self.backspace_raw();
    }

    pub(super) fn backspace_raw(&mut self) -> bool {
        if self.delete_selection_if_any_raw() {
            return true;
        }
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
        let invalidate_from = if x > 0 { y } else { y.saturating_sub(1) };
        if x > 0 {
            let start = byte_index_at_char(&self.lines[y], x - 1);
            let end = byte_index_at_char(&self.lines[y], x);
            self.lines[y].replace_range(start..end, "");
            self.cursor.x -= 1;
        } else if y > 0 {
            let current = self.lines.remove(y);
            self.cursor.y -= 1;
            self.cursor.x = self.lines[self.cursor.y as usize].chars().count() as i32;
            self.lines[self.cursor.y as usize].push_str(&current);
        } else {
            return false;
        }
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
        self.retokenize_syntax_from(invalidate_from, x == 0);
        true
    }

    pub(super) fn delete(&mut self) {
        if !self.can_delete_forward() {
            return;
        }
        self.push_undo_checkpoint();
        let _ = self.delete_raw();
    }

    pub(super) fn delete_raw(&mut self) -> bool {
        if self.delete_selection_if_any_raw() {
            return true;
        }
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
        let line_len = self.lines[y].chars().count();
        let mut changed_line_count = false;
        if x < line_len {
            let start = byte_index_at_char(&self.lines[y], x);
            let end = byte_index_at_char(&self.lines[y], x + 1);
            self.lines[y].replace_range(start..end, "");
        } else if y + 1 < self.lines.len() {
            let next = self.lines.remove(y + 1);
            self.lines[y].push_str(&next);
            changed_line_count = true;
        } else {
            return false;
        }
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
        self.retokenize_syntax_from(y, changed_line_count);
        true
    }

    pub(super) fn recalculate_limit(&mut self) {
        let max_width = self
            .lines
            .iter()
            .map(|line| line.chars().count() as i32)
            .max()
            .unwrap_or(0);
        self.limit = Point::new(max_width + 1, self.lines.len() as i32);
        self.delta.x = self.delta.x.clamp(0, self.max_delta_x());
        self.delta.y = self.delta.y.clamp(0, self.max_delta_y());
        self.cursor.y = self.cursor.y.clamp(0, self.lines.len() as i32 - 1);
        self.cursor.x = self.cursor.x.clamp(0, self.current_line_len());
        self.sync_scrollbars();
    }

    pub(super) fn begin_selection_if_needed(&mut self, extend: bool) {
        if extend {
            self.selection_anchor.get_or_insert(self.cursor);
        } else {
            self.selection_anchor = None;
        }
    }

    pub(super) fn finish_selection_if_needed(&mut self, extend: bool) {
        if !extend || !self.has_selection() {
            self.selection_anchor = None;
        }
    }

    pub(super) fn has_selection(&self) -> bool {
        self.selection_anchor
            .is_some_and(|anchor| anchor != self.cursor)
    }

    pub(super) fn selection_bounds(&self) -> Option<(Point, Point)> {
        let anchor = self.selection_anchor?;
        if anchor == self.cursor {
            return None;
        }
        Some(if compare_doc_points(anchor, self.cursor).is_le() {
            (anchor, self.cursor)
        } else {
            (self.cursor, anchor)
        })
    }

    pub(super) fn is_selected_range(&self, y: i32, start_x: i32, end_x: i32) -> bool {
        let Some((start, end)) = self.selection_bounds() else {
            return false;
        };
        if y < start.y || y > end.y {
            return false;
        }
        if start.y == end.y {
            return y == start.y && start_x < end.x && end_x > start.x;
        }
        if y == start.y {
            return end_x > start.x;
        }
        if y == end.y {
            return start_x < end.x;
        }
        true
    }

    pub(super) fn can_backspace(&self) -> bool {
        self.has_selection() || self.cursor.x > 0 || self.cursor.y > 0
    }

    pub(super) fn can_delete_forward(&self) -> bool {
        self.has_selection()
            || self.cursor.x < self.current_line_len()
            || (self.cursor.y as usize) + 1 < self.lines.len()
    }

    pub(super) fn delete_selection_if_any_raw(&mut self) -> bool {
        let Some((start, end)) = self.selection_bounds() else {
            return false;
        };

        if start.y == end.y {
            let y = start.y as usize;
            let start_byte = byte_index_at_char(&self.lines[y], start.x as usize);
            let end_byte = byte_index_at_char(&self.lines[y], end.x as usize);
            self.lines[y].replace_range(start_byte..end_byte, "");
        } else {
            let start_y = start.y as usize;
            let end_y = end.y as usize;
            let start_prefix = {
                let line = &self.lines[start_y];
                let byte = byte_index_at_char(line, start.x as usize);
                line[..byte].to_string()
            };
            let end_suffix = {
                let line = &self.lines[end_y];
                let byte = byte_index_at_char(line, end.x as usize);
                line[byte..].to_string()
            };
            self.lines[start_y] = format!("{start_prefix}{end_suffix}");
            self.lines.drain((start_y + 1)..=end_y);
        }

        self.cursor = start;
        self.selection_anchor = None;
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
        self.retokenize_syntax_from(start.y as usize, start.y != end.y);
        true
    }

    pub(super) fn track_cursor(&mut self) {
        let viewport = self.viewport_size();
        let width = viewport.width as i32;
        let height = viewport.height as i32;
        if width > 0 {
            if self.cursor.x < self.delta.x {
                self.delta.x = self.cursor.x;
            } else if self.cursor.x >= self.delta.x + width {
                self.delta.x = self.cursor.x - width + 1;
            }
        }
        if height > 0 {
            if self.cursor.y < self.delta.y {
                self.delta.y = self.cursor.y;
            } else if self.cursor.y >= self.delta.y + height {
                self.delta.y = self.cursor.y - height + 1;
            }
        }
        self.delta.x = self.delta.x.clamp(0, self.max_delta_x());
        self.delta.y = self.delta.y.clamp(0, self.max_delta_y());
        self.sync_scrollbars();
    }

    pub(super) fn line_len(&self, y: i32) -> i32 {
        self.lines[y as usize].chars().count() as i32
    }

    pub(super) fn current_line_len(&self) -> i32 {
        self.line_len(self.cursor.y)
    }

    pub(super) fn max_delta_x(&self) -> i32 {
        (self.limit.x - self.viewport_size().width as i32).max(0)
    }

    pub(super) fn max_delta_y(&self) -> i32 {
        (self.limit.y - self.viewport_size().height as i32).max(0)
    }

    pub(super) fn page_step_y(&self) -> i32 {
        (self.viewport_size().height.saturating_sub(1) as i32).max(1)
    }

    pub(super) fn mark_saved(&mut self) {
        self.modified = false;
    }

    pub(super) fn viewport_size(&self) -> crate::core::Size {
        crate::core::Size::new(
            self.bounds
                .size
                .width
                .saturating_sub(u16::from(self.vertical_scrollbar.is_some())),
            self.bounds
                .size
                .height
                .saturating_sub(u16::from(self.horizontal_scrollbar.is_some())),
        )
    }

    pub(super) fn content_bounds_in(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            self.viewport_size().width,
            self.viewport_size().height,
        )
    }

    pub(super) fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom() - 1,
            self.viewport_size().width,
            1,
        )
    }

    pub(super) fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right() - 1,
            absolute_bounds.top(),
            1,
            self.viewport_size().height,
        )
    }

    pub(super) fn sync_scrollbars(&mut self) {
        let (h_value, h_min, h_max, h_page_step, h_arrow_step) = self.horizontal_scrollbar_params();
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.set_params(h_value, h_min, h_max, h_page_step, h_arrow_step);
        }
        let (v_value, v_min, v_max, v_page_step, v_arrow_step) = self.vertical_scrollbar_params();
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.set_params(v_value, v_min, v_max, v_page_step, v_arrow_step);
        }
    }

    fn retokenize_syntax_from(&mut self, start_line: usize, force_to_end: bool) {
        let Some(highlighter) = self.syntax_highlighter.as_ref() else {
            self.syntax_cache.clear();
            return;
        };

        if self.lines.is_empty() {
            self.syntax_cache.clear();
            return;
        }

        if self.syntax_cache.len() != self.lines.len() {
            self.syntax_cache.truncate(self.lines.len());
        }

        let mut line_index = start_line.min(self.lines.len().saturating_sub(1));
        let mut state = if line_index == 0 {
            highlighter.initial_state()
        } else if let Some(previous) = self.syntax_cache.get(line_index - 1) {
            previous.end_state.clone()
        } else {
            line_index = 0;
            highlighter.initial_state()
        };

        while line_index < self.lines.len() {
            let previous_end_state = self
                .syntax_cache
                .get(line_index)
                .map(|cached| cached.end_state.clone());
            let had_cache = previous_end_state.is_some();
            let SyntaxLineTokens { spans, end_state } =
                highlighter.tokenize_line(&self.lines[line_index], line_index, &state);
            let normalized = normalize_syntax_spans(spans, self.lines[line_index].chars().count());
            let changed_end_state = previous_end_state.as_ref() != Some(&end_state);

            if line_index < self.syntax_cache.len() {
                self.syntax_cache[line_index] = EditorSyntaxLineCache {
                    start_state: state,
                    end_state: end_state.clone(),
                    spans: normalized,
                };
            } else {
                self.syntax_cache.push(EditorSyntaxLineCache {
                    start_state: state,
                    end_state: end_state.clone(),
                    spans: normalized,
                });
            }

            state = end_state;
            line_index += 1;

            if !force_to_end && had_cache && !changed_end_state {
                break;
            }
        }

        self.syntax_cache.truncate(self.lines.len());
    }

    fn syntax_style_for_range(
        &self,
        line_index: usize,
        start: usize,
        end: usize,
        base: Style,
    ) -> Style {
        let Some(cache) = self.syntax_cache.get(line_index) else {
            return base;
        };
        let Some(span) = cache
            .spans
            .iter()
            .rev()
            .find(|span| span.start < end && span.end > start)
        else {
            return base;
        };
        self.resolve_syntax_span_style(span, base)
    }

    fn resolve_syntax_span_style(&self, span: &SyntaxTokenSpan, base: Style) -> Style {
        let mut style = base;
        if let Some(custom) = span
            .scope
            .as_ref()
            .and_then(|scope| self.resolve_scope_style(scope.as_str()))
            && let Some(resolved) = self
                .syntax_theme
                .hint_for_mode(custom.foreground, self.syntax_theme_mode)
        {
            style = resolved.apply(style);
            style = custom.emphasis.apply(style);
            return style;
        }
        if let Some(role) = span.role {
            style = self.syntax_theme.role(role).apply(style);
        } else if let Some(accent) = span.accent {
            style = self.syntax_theme.accent(accent).apply(style);
        }
        span.emphasis.apply(style)
    }

    fn resolve_scope_style(&self, scope: &str) -> Option<SyntaxScopeStyle> {
        let mut current = Some(scope);
        while let Some(candidate) = current {
            if let Some(style) =
                self.scope_style_for_exact_scope(candidate, Some(self.syntax_theme_mode))
            {
                return Some(style);
            }
            if let Some(style) = self.scope_style_for_exact_scope(candidate, None) {
                return Some(style);
            }
            current = candidate.rsplit_once('.').map(|(parent, _)| parent);
        }
        None
    }

    fn scope_style_for_exact_scope(
        &self,
        scope: &str,
        theme_mode: Option<ThemeMode>,
    ) -> Option<SyntaxScopeStyle> {
        self.syntax_scope_styles
            .iter()
            .rev()
            .find(|rule| rule.scope.as_str() == scope && rule.theme_mode == theme_mode)
            .map(|rule| rule.style)
    }
}

fn normalize_syntax_spans(
    mut spans: Vec<SyntaxTokenSpan>,
    line_len: usize,
) -> Vec<SyntaxTokenSpan> {
    spans.retain_mut(|span| {
        span.start = span.start.min(line_len);
        span.end = span.end.min(line_len);
        span.start < span.end
    });
    spans.sort_by_key(|span| (span.start, span.end));
    spans
}

#[derive(Debug, Clone)]
pub struct FileEditor {
    pub(super) editor: Editor,
    file_name: Option<PathBuf>,
}

impl FileEditor {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        Self {
            editor: Editor::with_bounds(id, bounds, text),
            file_name: None,
        }
    }

    #[must_use]
    pub fn new(id: WidgetId, text: impl Into<String>) -> Self {
        Self::with_bounds(id, Rect::default(), text)
    }

    pub(crate) fn from_path_with_bounds(
        id: WidgetId,
        bounds: Rect,
        path: impl AsRef<Path>,
    ) -> std::io::Result<Self> {
        let normalized = normalize_file_dialog_path(path.as_ref());
        let bytes = fs::read(&normalized)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        Ok(Self {
            editor: Editor::with_bounds(id, bounds, text),
            file_name: Some(normalized),
        })
    }

    pub fn from_path(id: WidgetId, path: impl AsRef<Path>) -> std::io::Result<Self> {
        Self::from_path_with_bounds(id, Rect::default(), path)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.editor.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.editor.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.editor.help_ctx()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.editor = self.editor.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.editor = self.editor.with_horizontal_scrollbar();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.editor = self.editor.with_vertical_scrollbar();
        self
    }

    #[must_use]
    pub fn with_tab_input(mut self, tab_input: EditorTabInput) -> Self {
        self.editor = self.editor.with_tab_input(tab_input);
        self
    }

    #[must_use]
    pub fn with_tab_width(mut self, width: u16) -> Self {
        self.editor = self.editor.with_tab_width(width);
        self
    }

    #[must_use]
    pub fn with_syntax_highlighter<H>(mut self, highlighter: H) -> Self
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        self.editor = self.editor.with_syntax_highlighter(highlighter);
        self
    }

    #[must_use]
    pub fn without_syntax_highlighter(mut self) -> Self {
        self.editor = self.editor.without_syntax_highlighter();
        self
    }

    #[must_use]
    pub fn with_syntax_scope_style(mut self, rule: SyntaxScopeStyleRule) -> Self {
        self.editor = self.editor.with_syntax_scope_style(rule);
        self
    }

    #[must_use]
    pub fn file_name(&self) -> Option<&Path> {
        self.file_name.as_deref()
    }

    pub fn load_from_path(&mut self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let normalized = normalize_file_dialog_path(path.as_ref());
        let bytes = fs::read(&normalized)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        self.editor.set_text_content(text);
        self.file_name = Some(normalized);
        Ok(())
    }

    pub fn set_file_name(&mut self, path: impl AsRef<Path>) {
        self.file_name = Some(normalize_file_dialog_path(path.as_ref()));
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.editor.text()
    }

    pub fn set_text_content(&mut self, text: impl Into<String>) {
        self.editor.set_text_content(text);
    }

    pub fn set_tab_input(&mut self, tab_input: EditorTabInput) {
        self.editor.set_tab_input(tab_input);
    }

    pub fn set_tab_width(&mut self, width: u16) {
        self.editor.set_tab_width(width);
    }

    pub fn set_syntax_highlighter<H>(&mut self, highlighter: H)
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        self.editor.set_syntax_highlighter(highlighter);
    }

    pub fn clear_syntax_highlighter(&mut self) {
        self.editor.clear_syntax_highlighter();
    }

    pub fn add_syntax_scope_style(&mut self, rule: SyntaxScopeStyleRule) {
        self.editor.add_syntax_scope_style(rule);
    }

    pub fn clear_syntax_scope_styles(&mut self) {
        self.editor.clear_syntax_scope_styles();
    }

    #[must_use]
    pub fn modified(&self) -> bool {
        self.editor.modified()
    }

    pub fn save(&mut self) -> std::io::Result<()> {
        let Some(path) = self.file_name.clone() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "file editor has no file name",
            ));
        };
        fs::write(&path, self.editor.text())?;
        self.editor.mark_saved();
        Ok(())
    }

    pub fn save_as(&mut self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let normalized = normalize_file_dialog_path(path.as_ref());
        fs::write(&normalized, self.editor.text())?;
        self.file_name = Some(normalized);
        self.editor.mark_saved();
        Ok(())
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.editor.apply_control_theme(controls);
    }

    pub(super) fn apply_theme_in_context(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.editor.apply_theme_in_context(theme, context, controls);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.editor.route_event_to(target, event)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.editor
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.editor.hit_test(point, parent_origin, clip)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.editor
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.editor
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn handle_command(
        &mut self,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match command {
            CommandId::SAVE => {
                let _ = self.save();
                EventResult::handled()
            }
            CommandId::SAVE_AS => EventResult::ignored(),
            _ => self.editor.handle_command(command, clipboard),
        }
    }

    pub(super) fn command_enabled_for(
        &self,
        command: CommandId,
        clipboard_available: bool,
    ) -> bool {
        match command {
            CommandId::SAVE => self.file_name.is_some(),
            CommandId::SAVE_AS => false,
            _ => self
                .editor
                .command_enabled_for(command, clipboard_available),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum EditWindowBody {
    Editor(Editor),
    FileEditor(FileEditor),
}

impl EditWindowBody {
    pub(super) const fn id(&self) -> WidgetId {
        match self {
            Self::Editor(editor) => editor.id(),
            Self::FileEditor(file_editor) => file_editor.id(),
        }
    }

    pub(super) const fn help_ctx(&self) -> HelpContext {
        match self {
            Self::Editor(editor) => editor.help_ctx(),
            Self::FileEditor(file_editor) => file_editor.help_ctx(),
        }
    }

    pub(super) fn text(&self) -> String {
        match self {
            Self::Editor(editor) => editor.text(),
            Self::FileEditor(file_editor) => file_editor.text(),
        }
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) {
        let text = text.into();
        match self {
            Self::Editor(editor) => editor.set_text_content(text),
            Self::FileEditor(file_editor) => file_editor.set_text_content(text),
        }
    }

    #[cfg(test)]
    pub(super) const fn bounds(&self) -> Rect {
        match self {
            Self::Editor(editor) => editor.bounds(),
            Self::FileEditor(file_editor) => file_editor.bounds(),
        }
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        match self {
            Self::Editor(editor) => editor.apply_control_theme(controls),
            Self::FileEditor(file_editor) => file_editor.apply_control_theme(controls),
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        match self {
            Self::Editor(editor) => editor.route_event_to(target, event),
            Self::FileEditor(file_editor) => file_editor.route_event_to(target, event),
        }
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        match self {
            Self::Editor(editor) => editor.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::FileEditor(file_editor) => {
                file_editor.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        match self {
            Self::Editor(editor) => editor.hit_test(point, parent_origin, clip),
            Self::FileEditor(file_editor) => file_editor.hit_test(point, parent_origin, clip),
        }
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        match self {
            Self::Editor(editor) => {
                editor.draw(surface, parent_origin, clip, surface_origin, focused)
            }
            Self::FileEditor(file_editor) => {
                file_editor.draw(surface, parent_origin, clip, surface_origin, focused)
            }
        }
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        match self {
            Self::Editor(editor) => editor.text_cursor_position(parent_origin, clip, focused),
            Self::FileEditor(file_editor) => {
                file_editor.text_cursor_position(parent_origin, clip, focused)
            }
        }
    }

    pub(super) fn handle_command(
        &mut self,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match self {
            Self::Editor(editor) => editor.handle_command(command, clipboard),
            Self::FileEditor(file_editor) => file_editor.handle_command(command, clipboard),
        }
    }

    pub(super) fn command_enabled_for(
        &self,
        command: CommandId,
        clipboard_available: bool,
    ) -> bool {
        match self {
            Self::Editor(editor) => editor.command_enabled_for(command, clipboard_available),
            Self::FileEditor(file_editor) => {
                file_editor.command_enabled_for(command, clipboard_available)
            }
        }
    }

    pub(super) fn resize_to_fit_content_area(&mut self, size: crate::core::Size) {
        match self {
            Self::Editor(editor) => editor.resize_to_fit_content_area(size),
            Self::FileEditor(file_editor) => file_editor.editor.resize_to_fit_content_area(size),
        }
    }

    pub(super) fn horizontal_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        match self {
            Self::Editor(editor) => editor.horizontal_scrollbar_params(),
            Self::FileEditor(file_editor) => file_editor.editor.horizontal_scrollbar_params(),
        }
    }

    pub(super) fn vertical_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        match self {
            Self::Editor(editor) => editor.vertical_scrollbar_params(),
            Self::FileEditor(file_editor) => file_editor.editor.vertical_scrollbar_params(),
        }
    }

    pub(super) fn apply_standard_scrollbar_values(
        &mut self,
        horizontal: Option<i32>,
        vertical: Option<i32>,
    ) {
        match self {
            Self::Editor(editor) => editor.apply_standard_scrollbar_values(horizontal, vertical),
            Self::FileEditor(file_editor) => {
                file_editor
                    .editor
                    .apply_standard_scrollbar_values(horizontal, vertical);
            }
        }
    }

    pub(super) fn cursor_location(&self) -> Point {
        match self {
            Self::Editor(editor) => editor.cursor_location(),
            Self::FileEditor(file_editor) => file_editor.editor.cursor_location(),
        }
    }

    pub(super) fn auto_indent(&self) -> bool {
        match self {
            Self::Editor(editor) => editor.auto_indent(),
            Self::FileEditor(file_editor) => file_editor.editor.auto_indent(),
        }
    }

    pub(super) fn modified(&self) -> bool {
        match self {
            Self::Editor(editor) => editor.modified(),
            Self::FileEditor(file_editor) => file_editor.editor.modified(),
        }
    }

    pub(super) fn word_wrap(&self) -> bool {
        match self {
            Self::Editor(editor) => editor.word_wrap(),
            Self::FileEditor(file_editor) => file_editor.editor.word_wrap(),
        }
    }

    pub(super) fn set_tab_input(&mut self, tab_input: EditorTabInput) {
        match self {
            Self::Editor(editor) => editor.tab_input = tab_input,
            Self::FileEditor(file_editor) => file_editor.editor.tab_input = tab_input,
        }
    }

    pub(super) fn set_syntax_highlighter<H>(&mut self, highlighter: H)
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        match self {
            Self::Editor(editor) => editor.set_syntax_highlighter(highlighter),
            Self::FileEditor(file_editor) => file_editor.set_syntax_highlighter(highlighter),
        }
    }

    pub(super) fn clear_syntax_highlighter(&mut self) {
        match self {
            Self::Editor(editor) => editor.clear_syntax_highlighter(),
            Self::FileEditor(file_editor) => file_editor.clear_syntax_highlighter(),
        }
    }

    pub(super) fn add_syntax_scope_style(&mut self, rule: SyntaxScopeStyleRule) {
        match self {
            Self::Editor(editor) => editor.add_syntax_scope_style(rule),
            Self::FileEditor(file_editor) => file_editor.add_syntax_scope_style(rule),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EditWindow {
    pub(super) window: Window,
    pub(super) body: EditWindowBody,
    pub(super) horizontal_scrollbar: StandardScrollBar,
    pub(super) vertical_scrollbar: StandardScrollBar,
    pub(super) indicator: Indicator,
    pub(super) indicator_style: Themed<Style>,
    pub(super) indicator_drag_style: Themed<Style>,
}

impl EditWindow {
    pub(super) fn with_body(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        body: EditWindowBody,
    ) -> Self {
        let theme = Theme::default();
        let window = Window::new(id, title, bounds);
        let horizontal_scrollbar = StandardScrollBar::new(
            StandardScrollBarOptions::horizontal(),
            &theme,
            ControlThemeContext::Window(PaletteFamily::Primary),
        );
        let vertical_scrollbar = StandardScrollBar::new(
            StandardScrollBarOptions::vertical(),
            &theme,
            ControlThemeContext::Window(PaletteFamily::Primary),
        );
        let indicator = Indicator::new();
        let mut edit_window = Self {
            window,
            body,
            horizontal_scrollbar,
            vertical_scrollbar,
            indicator,
            indicator_style: Themed::new(theme.window_controls.editor.indicator_style),
            indicator_drag_style: Themed::new(theme.window_controls.editor.indicator_drag_style),
        };
        edit_window.body.set_tab_input(EditorTabInput::LiteralTab);
        edit_window.sync_editor_scrollbars();
        edit_window
    }

    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        text: impl Into<String>,
    ) -> Self {
        let body = EditWindowBody::Editor(
            Editor::with_bounds(WidgetId::new(id.0 + 1), Rect::new(0, 0, 1, 1), text)
                .with_help_ctx(300),
        );
        Self::with_body(id, title, bounds, body)
    }

    /// Creates a retained editor window whose bounds are resolved by layout policy.
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, text: impl Into<String>) -> Self {
        let title = title.into();
        let mut edit_window = Self::with_bounds(id, title.clone(), Rect::default(), text);
        edit_window.window = Window::responsive(id, title);
        edit_window.sync_editor_scrollbars();
        edit_window
    }

    pub(crate) fn from_path(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        path: impl AsRef<Path>,
    ) -> std::io::Result<Self> {
        let body = EditWindowBody::FileEditor(
            FileEditor::from_path_with_bounds(
                WidgetId::new(id.0 + 1),
                Rect::new(0, 0, 1, 1),
                path,
            )?
            .with_help_ctx(344),
        );
        Ok(Self::with_body(id, title, bounds, body))
    }

    /// Opens a file in a window whose final geometry is resolved by layout policy.
    pub fn from_path_responsive(
        id: WidgetId,
        title: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> std::io::Result<Self> {
        let mut edit_window = Self::from_path(id, title, Rect::new(0, 0, 1, 1), path)?;
        edit_window.window = Window::responsive(id, edit_window.window.title().to_string());
        edit_window.sync_editor_scrollbars();
        Ok(edit_window)
    }

    #[must_use]
    pub fn with_width_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.window = self.window.with_width_policy(policy);
        self
    }

    #[must_use]
    pub fn with_height_policy(mut self, policy: AxisSizePolicy) -> Self {
        self.window = self.window.with_height_policy(policy);
        self
    }

    #[must_use]
    pub fn with_viewport_margin(mut self, margin: LayoutInsets) -> Self {
        self.window = self.window.with_viewport_margin(margin);
        self
    }

    #[must_use]
    pub fn with_number(mut self, number: u16) -> Self {
        self.window = self.window.with_number(number);
        self
    }

    #[must_use]
    pub const fn number(&self) -> u16 {
        self.window.number()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.window.title()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.window = self.window.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.window = self.window.with_palette_family(family);
        self
    }

    #[must_use]
    pub fn with_custom_frame_theme(mut self, theme: crate::core::FrameTheme) -> Self {
        self.window = self.window.with_custom_frame_theme(theme);
        self
    }

    #[must_use]
    pub fn with_tab_input(mut self, tab_input: EditorTabInput) -> Self {
        self.body.set_tab_input(tab_input);
        self
    }

    #[must_use]
    pub fn with_tab_width(mut self, width: u16) -> Self {
        self.body.set_tab_input(EditorTabInput::Spaces(width));
        self
    }

    #[must_use]
    pub fn with_syntax_highlighter<H>(mut self, highlighter: H) -> Self
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        self.body.set_syntax_highlighter(highlighter);
        self
    }

    #[must_use]
    pub fn without_syntax_highlighter(mut self) -> Self {
        self.body.clear_syntax_highlighter();
        self
    }

    #[must_use]
    pub fn with_syntax_scope_style(mut self, rule: SyntaxScopeStyleRule) -> Self {
        self.body.add_syntax_scope_style(rule);
        self
    }

    #[must_use]
    pub const fn editor_id(&self) -> WidgetId {
        self.body.id()
    }

    #[must_use]
    pub const fn indicator(&self) -> &Indicator {
        &self.indicator
    }

    pub fn set_tab_input(&mut self, tab_input: EditorTabInput) {
        self.body.set_tab_input(tab_input);
    }

    pub fn set_tab_width(&mut self, width: u16) {
        self.body.set_tab_input(EditorTabInput::Spaces(width));
    }

    pub fn set_syntax_highlighter<H>(&mut self, highlighter: H)
    where
        H: SyntaxHighlighter + Clone + 'static,
    {
        self.body.set_syntax_highlighter(highlighter);
    }

    pub fn clear_syntax_highlighter(&mut self) {
        self.body.clear_syntax_highlighter();
    }

    pub fn add_syntax_scope_style(&mut self, rule: SyntaxScopeStyleRule) {
        self.body.add_syntax_scope_style(rule);
    }

    pub(super) const fn id(&self) -> WidgetId {
        self.window.id()
    }

    pub(super) const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    pub(super) const fn is_hidden(&self) -> bool {
        self.window.is_hidden()
    }

    pub(super) fn hide(&mut self) -> bool {
        self.window.hide()
    }

    pub(super) fn show(&mut self) -> bool {
        self.window.show()
    }

    pub(super) fn keep_grabbable_within(&mut self, desktop_bounds: Rect) {
        self.window.keep_grabbable_within(desktop_bounds);
        self.sync_editor_scrollbars();
    }

    pub(super) fn is_responsive(&self) -> bool {
        self.window.is_responsive()
    }

    pub(super) fn resolve_within(&mut self, desktop_bounds: Rect) {
        self.window.resolve_within(desktop_bounds);
        self.sync_editor_scrollbars();
    }

    pub(super) fn set_desktop_bounds(&mut self, desktop_bounds: Rect) {
        self.window.set_desktop_bounds(desktop_bounds);
    }

    pub(super) fn locate(&mut self, bounds: Rect) {
        self.window.locate(bounds);
        self.sync_editor_scrollbars();
    }

    pub(super) fn editor_content_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left() + 1,
            absolute_bounds.top() + 1,
            absolute_bounds.size.width.saturating_sub(3),
            absolute_bounds.size.height.saturating_sub(3),
        )
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        self.window.apply_theme(theme);
        let controls = theme.window_control_themes(self.window.palette_family);
        self.body.apply_control_theme(&controls);
        self.horizontal_scrollbar.apply_theme_in_context(
            theme,
            ControlThemeContext::Window(self.window.palette_family),
        );
        self.vertical_scrollbar.apply_theme_in_context(
            theme,
            ControlThemeContext::Window(self.window.palette_family),
        );
        self.indicator_style
            .apply_theme(controls.editor.indicator_style);
        self.indicator_drag_style
            .apply_theme(controls.editor.indicator_drag_style);
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.body.id());
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                self.sync_editor_scrollbars();
                return drag_result;
            }

            if *key
                == (KeyEvent {
                    code: KeyCode::Function(5),
                    modifiers: Modifiers {
                        control: true,
                        ..Modifiers::default()
                    },
                })
            {
                self.window.begin_keyboard_drag();
                return EventResult::handled();
            }
        }

        if target == self.body.id() {
            let result = self.body.route_event_to(target, event);
            if result.is_handled() {
                self.sync_editor_scrollbars();
                return result;
            }
            return result;
        }

        self.window.route_event_to(target, event)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if !self.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        if target == self.body.id() {
            let result = self.body.handle_command(command, clipboard);
            if result.is_handled() {
                self.sync_editor_scrollbars();
            }
            return result;
        }

        self.window.route_command_to(target, command, clipboard)
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if !self.contains_id(target) && self.id() != target {
            return None;
        }

        if is_window_shell_command(command) {
            return Some(self.window.command_enabled_here(command));
        }

        if target == self.body.id() {
            return (is_editor_command(command) || is_file_editor_command(command))
                .then_some(self.body.command_enabled_for(command, clipboard_available));
        }

        self.window
            .command_enabled_for(target, command, clipboard_available)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if target == self.id() {
            let absolute_bounds = self
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let Some(window_clip) = absolute_bounds.intersect(clip) else {
                return EventResult::ignored();
            };
            let horizontal_bounds = self
                .horizontal_scrollbar_bounds(absolute_bounds)
                .intersect(window_clip);
            let vertical_bounds = self
                .vertical_scrollbar_bounds(absolute_bounds)
                .intersect(window_clip);
            if let Some(bounds) = horizontal_bounds
                && self.horizontal_scrollbar.handle_mouse(mouse, bounds)
            {
                self.body
                    .apply_standard_scrollbar_values(Some(self.horizontal_scrollbar.value), None);
                self.sync_editor_scrollbars();
                return EventResult::handled();
            }
            if let Some(bounds) = vertical_bounds
                && self.vertical_scrollbar.handle_mouse(mouse, bounds)
            {
                self.body
                    .apply_standard_scrollbar_values(None, Some(self.vertical_scrollbar.value));
                self.sync_editor_scrollbars();
                return EventResult::handled();
            }
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            self.sync_editor_scrollbars();
            return result;
        }

        if target == self.body.id() {
            let absolute_bounds = self
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let Some(window_clip) = absolute_bounds.intersect(clip) else {
                return EventResult::ignored();
            };
            let content_bounds = self.editor_content_bounds(absolute_bounds);
            let content_origin = content_bounds.origin;
            let Some(content_clip) = content_bounds.intersect(window_clip) else {
                return EventResult::ignored();
            };
            let result =
                self.body
                    .route_mouse_event_to(target, mouse, content_origin, content_clip);
            if result.is_handled() {
                self.sync_editor_scrollbars();
            }
            return result;
        }

        EventResult::ignored()
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_bounds = self.editor_content_bounds(absolute_bounds);
        let content_origin = content_bounds.origin;
        let content_clip = content_bounds.intersect(window_clip)?;
        if self
            .body
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.body.id());
        }

        if self
            .horizontal_scrollbar_bounds(absolute_bounds)
            .contains(point)
            || self
                .vertical_scrollbar_bounds(absolute_bounds)
                .contains(point)
        {
            return Some(self.id());
        }

        Some(self.id())
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_bounds = self.editor_content_bounds(absolute_bounds);
        let content_origin = content_bounds.origin;
        let content_clip = content_bounds.intersect(window_clip)?;
        if self
            .body
            .hit_test(point, content_origin, content_clip)
            .is_some()
        {
            return Some(self.body.id());
        }
        Some(self.body.id())
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.body.id())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.id() {
            return self.window.cancel_pointer_interaction(target);
        }
        false
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let window_focused = if focused == Some(self.body.id()) {
            Some(self.window.id())
        } else {
            focused
        };
        self.window
            .draw(surface, parent_origin, clip, surface_origin, window_focused);

        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return;
        };
        let content_bounds = self.editor_content_bounds(absolute_bounds);
        let content_origin = content_bounds.origin;
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.body.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );

        let frame_state = self.window.frame_visual_state(window_focused);
        let indicator_bounds = self.indicator.bounds_in(absolute_bounds);
        let indicator_style = match frame_state {
            FrameVisualState::Dragging => self.indicator_drag_style.resolve(),
            FrameVisualState::Active => self.indicator_style.resolve(),
            FrameVisualState::Inactive => self.window.inactive_frame_style.resolve(),
        };
        let frame_char = match frame_state {
            FrameVisualState::Dragging => self.window.dragging_glyphs.resolve().horizontal,
            FrameVisualState::Active => self.window.active_glyphs.resolve().horizontal,
            FrameVisualState::Inactive => self.window.inactive_glyphs.resolve().horizontal,
        };
        self.indicator.draw(
            surface,
            indicator_bounds,
            clip,
            surface_origin,
            indicator_style,
            frame_char,
        );

        self.horizontal_scrollbar.draw(
            surface,
            self.horizontal_scrollbar_bounds(absolute_bounds),
            clip,
            surface_origin,
        );
        self.vertical_scrollbar.draw(
            surface,
            self.vertical_scrollbar_bounds(absolute_bounds),
            clip,
            surface_origin,
        );
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_bounds = self.editor_content_bounds(absolute_bounds);
        let content_origin = content_bounds.origin;
        let content_clip = content_bounds.intersect(window_clip)?;
        self.body
            .text_cursor_position(content_origin, content_clip, focused)
    }

    pub(super) fn find_button_by_role(&self, _role: ButtonRole) -> Option<WidgetId> {
        None
    }

    pub(super) fn command_for(&self, _target: WidgetId) -> Option<CommandId> {
        None
    }

    pub(super) fn role_for(&self, _target: WidgetId) -> Option<ButtonRole> {
        None
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        None
    }

    pub(super) fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.body.id() {
            return Some(self.body.help_ctx());
        }
        if target == self.id() {
            return Some(self.window.help_ctx());
        }
        None
    }

    pub(super) fn label_hotkey_target(&self, _key: KeyEvent) -> Option<WidgetId> {
        None
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id() || id == self.body.id()
    }

    pub(super) fn sync_editor_scrollbars(&mut self) {
        let content_size = crate::core::Size::new(
            self.window.bounds.size.width.saturating_sub(3),
            self.window.bounds.size.height.saturating_sub(3),
        );
        self.body.resize_to_fit_content_area(content_size);

        let (h_value, h_min, h_max, h_page_step, h_arrow_step) =
            self.body.horizontal_scrollbar_params();
        self.horizontal_scrollbar
            .set_params(h_value, h_min, h_max, h_page_step, h_arrow_step);
        self.body
            .apply_standard_scrollbar_values(Some(self.horizontal_scrollbar.value), None);

        let (v_value, v_min, v_max, v_page_step, v_arrow_step) =
            self.body.vertical_scrollbar_params();
        self.vertical_scrollbar
            .set_params(v_value, v_min, v_max, v_page_step, v_arrow_step);
        self.body
            .apply_standard_scrollbar_values(None, Some(self.vertical_scrollbar.value));

        self.indicator.set_value(
            self.body.cursor_location(),
            self.body.auto_indent(),
            self.body.modified(),
            self.body.word_wrap(),
        );
    }

    pub(super) fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left() + 18,
            absolute_bounds.bottom() - 1,
            absolute_bounds.size.width.saturating_sub(20),
            1,
        )
    }

    pub(super) fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right() - 1,
            absolute_bounds.top() + 1,
            1,
            absolute_bounds.size.height.saturating_sub(2),
        )
    }

    #[cfg(test)]
    pub(super) fn debug_text(&self) -> String {
        match &self.body {
            EditWindowBody::Editor(editor) => editor.lines.join("\n"),
            EditWindowBody::FileEditor(file_editor) => file_editor.editor.lines.join("\n"),
        }
    }

    #[cfg(test)]
    pub(super) fn debug_clipboard(&self) -> Option<String> {
        match &self.body {
            EditWindowBody::Editor(editor) => editor.clipboard.clone(),
            EditWindowBody::FileEditor(file_editor) => file_editor.editor.clipboard.clone(),
        }
    }
}

fn compare_doc_points(a: Point, b: Point) -> std::cmp::Ordering {
    (a.y, a.x).cmp(&(b.y, b.x))
}

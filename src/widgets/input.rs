use std::borrow::Cow;

use crate::core::{
    CM_CANCEL, CM_FILTER_CHANGED, CM_OK, Cell, CommandId, ControlThemeSet, Event, KeyCode,
    KeyEvent, Modifiers, MouseButton, MouseEvent, Point, Rect, Style, Surface, Theme,
};

use super::{
    Feedback, HC_NO_CONTEXT, HelpContext, HistoryId, InputValidator, Themed, ValidationResult,
    WidgetId,
    events::{EventResult, FeedbackUpdate},
    text::{char_index_for_display_column, display_width_up_to_char, grapheme_cells},
};

/// A single-line editable text field.
///
/// This is the first dialog control that meaningfully separates "focused
/// control handles the key" from "dialog default button handles Enter". It is
/// intentionally small at first: local editing, visible focus, and no
/// horizontal scrolling yet.
#[derive(Debug, Clone)]
pub struct InputLine {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    pub(super) max_len: usize,
    pub(super) password: bool,
    pub(super) text: String,
    pub(super) cursor: usize,
    pub(super) selection_anchor: Option<usize>,
    pub(super) validator: Option<InputValidator>,
    pub(super) validation_message: Option<Cow<'static, str>>,
    pub(super) style: Themed<Style>,
    pub(super) focused_style: Themed<Style>,
    pub(super) invalid_style: Themed<Style>,
    pub(super) selection_style: Themed<Style>,
    pub(super) cursor_style: Themed<Style>,
}

impl InputLine {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, max_len: usize) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            max_len,
            password: false,
            text: String::new(),
            cursor: 0,
            selection_anchor: None,
            validator: None,
            validation_message: None,
            style: Themed::new(theme.desktop_controls.input_line.normal_style),
            focused_style: Themed::new(theme.desktop_controls.input_line.focused_style),
            invalid_style: Themed::new(theme.desktop_controls.input_line.invalid_style),
            selection_style: Themed::new(theme.desktop_controls.input_line.selection_style),
            cursor_style: Themed::new(theme.desktop_controls.input_line.cursor_style),
        }
    }

    #[must_use]
    pub fn new(id: WidgetId, max_len: usize) -> Self {
        Self::with_bounds(id, Rect::default(), max_len)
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
    pub fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        self.text = text.into();
        self.clamp_state();
        self.select_all(true);
        self.validation_feedback_update()
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let _ = self.set_text_content(text);
        self
    }

    #[must_use]
    pub const fn with_password(mut self, enable: bool) -> Self {
        self.password = enable;
        self
    }

    #[must_use]
    pub fn with_validator(mut self, validator: fn(&str) -> ValidationResult) -> Self {
        self.validator = Some(InputValidator::custom(validator));
        let _ = self.revalidate();
        self
    }

    #[must_use]
    pub fn with_input_validator(mut self, validator: InputValidator) -> Self {
        self.validator = Some(validator);
        let _ = self.revalidate();
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.validation_message.is_none()
    }

    #[must_use]
    pub fn validation_message(&self) -> Option<&str> {
        self.validation_message.as_deref()
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.input_line.normal_style);
        self.focused_style
            .apply_theme(controls.input_line.focused_style);
        self.invalid_style
            .apply_theme(controls.input_line.invalid_style);
        self.selection_style
            .apply_theme(controls.input_line.selection_style);
        self.cursor_style
            .apply_theme(controls.input_line.cursor_style);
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

        let width = absolute_bounds.size.width as usize;
        let text_width = width.saturating_sub(2);
        let base_style = if !self.is_valid() {
            self.invalid_style.resolve()
        } else if focused == Some(self.id) {
            self.focused_style.resolve()
        } else {
            self.style.resolve()
        };
        let selection = (focused == Some(self.id))
            .then(|| self.selection_range())
            .flatten();
        for offset in 0..width {
            let position = absolute_bounds.origin.offset(offset as i32, 0);

            let _ = surface.write_cell(
                position,
                Cell::new(" ", base_style),
                surface_origin,
                clipped_bounds,
            );
        }

        // FV reserves the first cell as left padding / scroll-arrow space and
        // the last cell for the right-side indicator. Text therefore starts in
        // the second cell, not at the view origin.
        if self.password {
            let visible: Vec<char> = self
                .text
                .chars()
                .take(text_width)
                .map(|ch| if ch != ' ' { '*' } else { ch })
                .collect();
            for (index, symbol) in visible.into_iter().enumerate() {
                let style = if selection.is_some_and(|(start, end)| (start..end).contains(&index)) {
                    self.selection_style.resolve()
                } else {
                    base_style
                };
                let _ = surface.write_cell(
                    absolute_bounds.origin.offset((index + 1) as i32, 0),
                    Cell::new(symbol.to_string(), style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            return;
        }

        let mut display_col = 0usize;
        for cell in grapheme_cells(&self.text) {
            if display_col >= text_width {
                break;
            }
            let style = if selection
                .is_some_and(|(start, end)| start < cell.end_char && end > cell.start_char)
            {
                self.selection_style.resolve()
            } else {
                base_style
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset((display_col + 1) as i32, 0),
                Cell::new(cell.text.to_string(), style),
                surface_origin,
                clipped_bounds,
            );
            display_col += cell.width;
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                ..
            }) => {
                self.cursor = self.char_len();
                self.selection_anchor = None;
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers,
            }) if !modifiers.control && !modifiers.alt => {
                let feedback = self.insert_char(*ch);
                self.result_with_validation_feedback(feedback)
            }
            Event::Key(KeyEvent {
                code: KeyCode::Backspace,
                ..
            }) => {
                let feedback = self.backspace();
                self.result_with_validation_feedback(feedback)
            }
            Event::Key(KeyEvent {
                code: KeyCode::Delete,
                ..
            }) => {
                let feedback = self.delete();
                self.result_with_validation_feedback(feedback)
            }
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) => {
                self.move_cursor_left(modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) => {
                self.move_cursor_right(modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) => {
                self.move_cursor_to(0, modifiers.shift);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) => {
                self.move_cursor_to(self.char_len(), modifiers.shift);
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
        let Some(_) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.cursor = self.mouse_cursor(position, absolute_bounds);
                self.selection_anchor = Some(self.cursor);
                EventResult::handled()
            }
            MouseEvent::Drag { position, .. } => {
                // Drag selection should continue to work even after the pointer
                // leaves the field, so the position is clamped to the input's
                // horizontal extent rather than rejected outside its bounds.
                let new_cursor = self.mouse_cursor(position, absolute_bounds);
                self.move_cursor_to(new_cursor, true);
                EventResult::handled()
            }
            MouseEvent::Move { .. } => EventResult::ignored(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let new_cursor = self.mouse_cursor(position, absolute_bounds);
                self.move_cursor_to(new_cursor, true);
                if self.selection_range().is_none() {
                    self.selection_anchor = None;
                }
                EventResult::handled()
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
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

        hit_bounds.contains(point).then_some(self.id)
    }

    pub(super) fn clamp_state(&mut self) {
        let len = self.char_len();
        if len > self.max_len {
            self.text = self.text.chars().take(self.max_len).collect();
        }

        self.cursor = self.cursor.min(self.char_len());
        self.selection_anchor = self
            .selection_anchor
            .map(|anchor| anchor.min(self.char_len()));
    }

    pub(super) fn set_focus_state(&mut self, focused: bool) {
        if focused {
            self.select_all(true);
        }
    }

    pub(super) fn set_modal_focus_state(&mut self, focused: bool) {
        if focused {
            self.selection_anchor = None;
        }
    }

    pub(super) fn select_all(&mut self, enable: bool) {
        self.cursor = 0;
        self.selection_anchor = if enable {
            let len = self.char_len();
            (len > 0).then_some(len)
        } else {
            None
        };
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        (!self.revalidate()).then_some(self.id)
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        (self.id == target).then(|| {
            Feedback::error(
                self.validation_message
                    .clone()
                    .unwrap_or(Cow::Borrowed("Input is not valid.")),
            )
            .with_source(self.id)
        })
    }

    pub(super) fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    fn insert_char(&mut self, ch: char) -> Option<FeedbackUpdate> {
        if ch.is_control() {
            return None;
        }

        let max_len = self.max_len;
        self.apply_text_edit(|chars, cursor| {
            if chars.len() >= max_len {
                return false;
            }
            chars.insert(*cursor, ch);
            *cursor += 1;
            true
        })
    }

    fn backspace(&mut self) -> Option<FeedbackUpdate> {
        self.apply_text_edit(|chars, cursor| {
            if *cursor == 0 {
                return false;
            }
            *cursor -= 1;
            chars.remove(*cursor);
            true
        })
    }

    fn delete(&mut self) -> Option<FeedbackUpdate> {
        self.apply_text_edit(|chars, cursor| {
            if *cursor >= chars.len() {
                return false;
            }
            chars.remove(*cursor);
            true
        })
    }

    fn move_cursor_left(&mut self, extend_selection: bool) {
        self.move_cursor_to(self.cursor.saturating_sub(1), extend_selection);
    }

    fn move_cursor_right(&mut self, extend_selection: bool) {
        self.move_cursor_to((self.cursor + 1).min(self.char_len()), extend_selection);
    }

    fn move_cursor_to(&mut self, new_cursor: usize, extend_selection: bool) {
        if extend_selection {
            let anchor = self.selection_anchor.get_or_insert(self.cursor);
            self.cursor = new_cursor;
            if *anchor == self.cursor {
                self.selection_anchor = None;
            }
        } else {
            self.cursor = new_cursor;
            self.selection_anchor = None;
        }
    }

    fn mouse_cursor(&self, position: Point, absolute_bounds: Rect) -> usize {
        let relative_x = position.x - absolute_bounds.left();
        let text_column =
            (relative_x - 1).clamp(0, absolute_bounds.size.width.saturating_sub(2) as i32);
        char_index_for_display_column(&self.text, text_column as usize).min(self.char_len())
    }

    pub(super) fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.selection_anchor?;
        if anchor == self.cursor {
            return None;
        }

        Some((anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    fn apply_text_edit(
        &mut self,
        edit: impl FnOnce(&mut Vec<char>, &mut usize) -> bool,
    ) -> Option<FeedbackUpdate> {
        let selection = self.selection_range();
        let mut chars: Vec<char> = self.text.chars().collect();
        let mut cursor = self.cursor;

        if let Some((start, end)) = selection {
            chars.drain(start..end);
            cursor = start;
        }

        if !edit(&mut chars, &mut cursor) {
            return selection.is_some().then(|| {
                self.text = chars.into_iter().collect();
                self.cursor = cursor;
                self.selection_anchor = None;
                self.validation_feedback_update()
            })?;
        }

        let candidate: String = chars.iter().collect();
        let raw_prefix: String = chars.iter().take(cursor).collect();
        let (validated_candidate, validated_cursor) = match self.validator.as_ref() {
            Some(validator) => (
                validator.apply_input(&candidate),
                validator
                    .apply_input(&raw_prefix)
                    .map(|prefix| prefix.chars().count()),
            ),
            None => (Some(candidate), Some(cursor)),
        };
        let candidate = validated_candidate?;

        self.text = candidate;
        self.cursor = validated_cursor.unwrap_or(cursor);
        self.selection_anchor = None;
        self.clamp_state();
        self.validation_feedback_update()
    }

    pub(super) fn revalidate(&mut self) -> bool {
        let Some(ref validator) = self.validator else {
            self.validation_message = None;
            return true;
        };

        match validator.validate(&self.text) {
            ValidationResult::Valid => {
                self.validation_message = None;
                true
            }
            ValidationResult::Invalid(message) => {
                self.validation_message = Some(message);
                false
            }
        }
    }

    fn validation_feedback_update(&mut self) -> Option<FeedbackUpdate> {
        let was_valid = self.validation_message.is_none();
        let is_valid = self.revalidate();

        if is_valid {
            if !was_valid {
                return Some(FeedbackUpdate::ClearFrom(self.id));
            }
            return None;
        }

        self.validation_message
            .clone()
            .map(|message| FeedbackUpdate::Set(Feedback::error(message).with_source(self.id)))
    }

    fn result_with_validation_feedback(&self, feedback: Option<FeedbackUpdate>) -> EventResult {
        let result = EventResult::handled();
        match feedback {
            Some(feedback) => result.with_feedback(feedback),
            None => result,
        }
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        if focused != Some(self.id) || self.bounds.size.width == 0 {
            return None;
        }

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped_bounds = absolute_bounds.intersect(clip)?;
        let width = absolute_bounds.size.width as usize;
        let cursor_col =
            display_width_up_to_char(&self.text, self.cursor).min(width.saturating_sub(2));
        let cursor_x = absolute_bounds.left() + 1 + cursor_col as i32;
        let cursor_point = Point::new(cursor_x, absolute_bounds.top());
        clipped_bounds
            .contains(cursor_point)
            .then_some(cursor_point)
    }
}

/// FV-style inline modal field editor used by helper controls like
/// `TEditListBox`.
#[derive(Debug, Clone)]
pub struct ModalInputLine {
    pub(super) input_line: InputLine,
}

impl ModalInputLine {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, max_len: usize) -> Self {
        Self {
            input_line: InputLine::with_bounds(id, bounds, max_len),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, max_len: usize) -> Self {
        Self::with_bounds(id, Rect::default(), max_len)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.input_line.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.input_line.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.input_line.help_ctx()
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.input_line.text()
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let _ = self.input_line.set_text_content(text);
        self.input_line.selection_anchor = None;
        self
    }

    #[must_use]
    pub fn with_validator(mut self, validator: fn(&str) -> ValidationResult) -> Self {
        self.input_line = self.input_line.with_validator(validator);
        self
    }

    #[must_use]
    pub fn with_input_validator(mut self, validator: InputValidator) -> Self {
        self.input_line = self.input_line.with_input_validator(validator);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.input_line = self.input_line.with_help_ctx(help_ctx);
        self
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        let feedback = self.input_line.set_text_content(text);
        self.input_line.selection_anchor = None;
        feedback
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.input_line.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.input_line
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Up | KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                return EventResult::command(CM_CANCEL).with_focus(self.id());
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                if self.input_line.revalidate() {
                    return EventResult::command(CM_OK).with_focus(self.id());
                }
                let mut result = EventResult::handled().with_focus(self.id());
                if let Some(feedback) = self.input_line.feedback_for(self.id()) {
                    result = result.with_feedback(FeedbackUpdate::Set(feedback));
                }
                return result;
            }
            _ => {}
        }

        self.input_line.route_event_to(target, event)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let Some(hit_region) = clip.intersect(Rect::new(
            clip.left(),
            clip.top(),
            clip.size.width,
            clip.size.height,
        )) else {
            return EventResult::ignored();
        };
        let position = match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::Drag { position, .. }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => position,
        };

        if !absolute_bounds.contains(position) && hit_region.contains(position) {
            return EventResult::command(CM_CANCEL).with_focus(self.id());
        }

        self.input_line
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        _parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        clip.contains(point).then_some(self.id())
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        _parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        clip.contains(point).then_some(self.id())
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.input_line.first_invalid()
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.input_line.feedback_for(target)
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.input_line
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn set_focus_state(&mut self, focused: bool) {
        self.input_line.set_modal_focus_state(focused);
    }
}

/// FV-style browse-aware input line helper.
///
/// In Pascal this is mostly an `InputLine` that carries a history id through
/// data transfer. The Rust port keeps the same lightweight shape: ordinary
/// input behavior plus a public `history_id()` seam for browse workflows.
#[derive(Debug, Clone)]
pub struct BrowseInputLine {
    pub(super) input_line: InputLine,
    history_id: HistoryId,
}

impl BrowseInputLine {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        max_len: usize,
        history_id: HistoryId,
    ) -> Self {
        Self {
            input_line: InputLine::with_bounds(id, bounds, max_len),
            history_id,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, max_len: usize, history_id: HistoryId) -> Self {
        Self::with_bounds(id, Rect::default(), max_len, history_id)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.input_line.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.input_line.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.input_line.help_ctx()
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.input_line.text()
    }

    #[must_use]
    pub const fn history_id(&self) -> HistoryId {
        self.history_id
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let _ = self.input_line.set_text_content(text);
        self
    }

    #[must_use]
    pub fn with_validator(mut self, validator: fn(&str) -> ValidationResult) -> Self {
        self.input_line = self.input_line.with_validator(validator);
        self
    }

    #[must_use]
    pub fn with_input_validator(mut self, validator: InputValidator) -> Self {
        self.input_line = self.input_line.with_input_validator(validator);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.input_line = self.input_line.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_password(mut self, password: bool) -> Self {
        self.input_line = self.input_line.with_password(password);
        self
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        self.input_line.set_text_content(text)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.input_line.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.input_line
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.input_line.route_event_to(target, event)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.input_line
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.input_line.first_invalid()
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.input_line.feedback_for(target)
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.input_line
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn set_focus_state(&mut self, focused: bool) {
        self.input_line.set_focus_state(focused);
    }
}

/// A reusable live-filter input helper for list/tree style UIs.
#[derive(Debug, Clone)]
pub struct FilterInput {
    pub(super) input_line: InputLine,
    change_command: CommandId,
    clear_on_escape: bool,
}

impl FilterInput {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, max_len: usize) -> Self {
        Self {
            input_line: InputLine::with_bounds(id, bounds, max_len),
            change_command: CM_FILTER_CHANGED,
            clear_on_escape: true,
        }
    }

    #[must_use]
    pub fn new(id: WidgetId, max_len: usize) -> Self {
        Self::with_bounds(id, Rect::default(), max_len)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.input_line.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.input_line.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.input_line.help_ctx()
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.input_line.text()
    }

    #[must_use]
    pub const fn change_command(&self) -> CommandId {
        self.change_command
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let _ = self.input_line.set_text_content(text);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.input_line = self.input_line.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub const fn with_change_command(mut self, command: CommandId) -> Self {
        self.change_command = command;
        self
    }

    #[must_use]
    pub const fn with_clear_on_escape(mut self, enable: bool) -> Self {
        self.clear_on_escape = enable;
        self
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        self.input_line.set_text_content(text)
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.input_line.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.input_line
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        if self.clear_on_escape
            && matches!(
                event,
                Event::Key(KeyEvent {
                    code: KeyCode::Escape,
                    ..
                })
            )
            && !self.input_line.text.is_empty()
        {
            let feedback = self.input_line.set_text_content(String::new());
            let mut result = EventResult::command(self.change_command).with_focus(self.id());
            if let Some(feedback) = feedback {
                result = result.with_feedback(feedback);
            }
            return result;
        }

        let before = self.input_line.text.clone();
        let result = self.input_line.route_event_to(target, event);
        if self.input_line.text != before {
            let mut command = EventResult::command(self.change_command).with_focus(self.id());
            if let Some(feedback) = result.feedback().cloned() {
                command = command.with_feedback(feedback);
            }
            return command;
        }
        result
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.input_line
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        self.input_line.first_invalid()
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.input_line.feedback_for(target)
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.input_line
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn set_focus_state(&mut self, focused: bool) {
        self.input_line.set_focus_state(focused);
    }
}

/// FV-style numeric input helper modeled after `TInputLong`.
///
/// This is a specialized `InputLine` for signed 32-bit numeric input with a
/// configurable valid range. Like Pascal FV it can optionally accept hex
/// input, treat a blank field as zero, and format values as hex on data
/// transfer.
#[derive(Debug, Clone)]
pub struct InputLong {
    pub(super) input_line: InputLine,
    lower_limit: i32,
    upper_limit: i32,
    accept_hex: bool,
    blank_eq_zero: bool,
    display_hex: bool,
}

impl InputLong {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        max_len: usize,
        lower_limit: i32,
        upper_limit: i32,
    ) -> Self {
        Self {
            input_line: InputLine::with_bounds(id, bounds, max_len),
            lower_limit,
            upper_limit,
            accept_hex: false,
            blank_eq_zero: false,
            display_hex: false,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, max_len: usize, lower_limit: i32, upper_limit: i32) -> Self {
        Self::with_bounds(id, Rect::default(), max_len, lower_limit, upper_limit)
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.input_line.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.input_line.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.input_line.help_ctx()
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.input_line.text()
    }

    #[must_use]
    pub fn value(&self) -> Option<i32> {
        self.parse_numeric(self.input_line.text())
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.input_line = self.input_line.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let _ = self.set_text_content(text);
        self
    }

    #[must_use]
    pub fn with_value(mut self, value: i32) -> Self {
        self.set_numeric_value(value);
        self
    }

    #[must_use]
    pub const fn with_hex_input(mut self, enable: bool) -> Self {
        self.accept_hex = enable;
        self
    }

    #[must_use]
    pub const fn with_blank_eq_zero(mut self, enable: bool) -> Self {
        self.blank_eq_zero = enable;
        self
    }

    #[must_use]
    pub const fn with_display_hex(mut self, enable: bool) -> Self {
        self.display_hex = enable;
        if enable {
            self.accept_hex = true;
        }
        self
    }

    pub(super) fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        let feedback = self.clear_validation_feedback();
        let _ = self.input_line.set_text_content(text);
        feedback
    }

    pub(super) fn set_numeric_value(&mut self, value: i32) {
        let clamped = value.clamp(self.lower_limit, self.upper_limit);
        let mut text = if self.display_hex {
            Self::format_hex(clamped)
        } else {
            clamped.to_string()
        };
        if text.chars().count() > self.input_line.max_len {
            text = text.chars().take(self.input_line.max_len).collect();
        }
        self.input_line.text = text;
        self.input_line.clamp_state();
        self.input_line.validation_message = None;
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.input_line.apply_control_theme(controls);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.input_line
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Tab | KeyCode::BackTab,
                ..
            }) => {
                if !self.range_check() {
                    self.input_line.select_all(true);
                    let mut result = EventResult::handled().with_focus(self.id());
                    if let Some(feedback) = self.feedback_for(self.id()) {
                        result = result.with_feedback(FeedbackUpdate::Set(feedback));
                    }
                    return result;
                }
                return EventResult::ignored();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers,
            }) if !modifiers.control && !modifiers.alt => {
                let ch = ch.to_ascii_uppercase();
                if !self.accept_typed_char(ch) {
                    return EventResult::handled().with_focus(self.id());
                }
                let clear_feedback = self.clear_validation_feedback();
                let mut result = self.input_line.route_event_to(
                    target,
                    &Event::Key(KeyEvent {
                        code: KeyCode::Char(ch),
                        modifiers: *modifiers,
                    }),
                );
                if let Some(feedback) = clear_feedback {
                    result = result.with_feedback(feedback);
                }
                return result;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Backspace | KeyCode::Delete,
                ..
            }) => {
                let clear_feedback = self.clear_validation_feedback();
                let mut result = self.input_line.route_event_to(target, event);
                if let Some(feedback) = clear_feedback {
                    result = result.with_feedback(feedback);
                }
                return result;
            }
            _ => {}
        }

        self.input_line.route_event_to(target, event)
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.input_line
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    pub(super) fn focus_target_at(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    pub(super) fn first_invalid(&mut self) -> Option<WidgetId> {
        if self.range_check() {
            None
        } else {
            self.input_line.select_all(true);
            Some(self.id())
        }
    }

    pub(super) fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        if self.id() != target {
            return None;
        }

        self.input_line
            .validation_message
            .as_ref()
            .map(|message| Feedback::error(message.clone()).with_source(self.id()))
    }

    pub(super) fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.input_line
            .text_cursor_position(parent_origin, clip, focused)
    }

    pub(super) fn set_focus_state(&mut self, focused: bool) {
        self.input_line.set_focus_state(focused);
    }

    fn accept_typed_char(&self, ch: char) -> bool {
        match ch {
            '0'..='9' => true,
            '-' => self.lower_limit < 0 && self.input_line.cursor == 0,
            '$' => self.accept_hex,
            'A'..='F' => self.accept_hex && self.input_line.text.contains('$'),
            _ => false,
        }
    }

    fn clear_validation_feedback(&mut self) -> Option<FeedbackUpdate> {
        self.input_line
            .validation_message
            .take()
            .map(|_| FeedbackUpdate::ClearFrom(self.id()))
    }

    pub(super) fn range_check(&mut self) -> bool {
        if self.input_line.text.is_empty() && self.blank_eq_zero {
            self.input_line.text = "0".into();
            self.input_line.clamp_state();
        }

        let valid = self
            .parse_numeric(self.input_line.text())
            .is_some_and(|value| value >= self.lower_limit && value <= self.upper_limit);

        self.input_line.validation_message = if valid {
            None
        } else {
            Some(self.range_error_message())
        };
        valid
    }

    fn parse_numeric(&self, text: &str) -> Option<i32> {
        if text.is_empty() {
            return self.blank_eq_zero.then_some(0);
        }

        let upper = text.trim().to_ascii_uppercase();
        if upper.contains('$') {
            if !self.accept_hex {
                return None;
            }
            let (negative, digits) = if let Some(rest) = upper.strip_prefix("$-") {
                (true, rest)
            } else if let Some(rest) = upper.strip_prefix("-$") {
                (true, rest)
            } else if let Some(rest) = upper.strip_prefix('$') {
                (false, rest)
            } else {
                return None;
            };
            if digits.is_empty() || !digits.chars().all(|ch| matches!(ch, '0'..='9' | 'A'..='F')) {
                return None;
            }
            let value = i64::from_str_radix(digits, 16).ok()?;
            let signed = if negative { -value } else { value };
            i32::try_from(signed).ok()
        } else {
            upper.parse::<i32>().ok()
        }
    }

    fn range_error_message(&self) -> Cow<'static, str> {
        let mut lower = self.lower_limit.to_string();
        let mut upper = self.upper_limit.to_string();
        if self.accept_hex {
            lower.push('(');
            lower.push_str(&Self::format_hex(self.lower_limit));
            lower.push(')');
            upper.push('(');
            upper.push_str(&Self::format_hex(self.upper_limit));
            upper.push(')');
        }
        Cow::Owned(format!("Value not within range {lower} to {upper}"))
    }

    fn format_hex(value: i32) -> String {
        let negative = value < 0;
        let magnitude = if negative {
            -(value as i64)
        } else {
            value as i64
        };
        let mut result = format!("${magnitude:X}");
        if negative {
            result.insert(1, '-');
        }
        result
    }
}

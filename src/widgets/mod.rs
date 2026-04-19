//! High-level widget building blocks.

use std::{
    borrow::Cow,
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::core::{
    ButtonChrome, CM_CANCEL, CM_CHANGE_DIR, CM_CLOSE, CM_COPY, CM_CUT, CM_EDIT, CM_FILE_CLEAR,
    CM_FILE_HISTORY, CM_FILE_OPEN, CM_FILE_REPLACE, CM_NO, CM_OK, CM_OPEN_DROP_DOWN, CM_PASTE,
    CM_RECORD_HISTORY, CM_REDO, CM_RESIZE, CM_REVERT, CM_SAVE, CM_SAVE_AS, CM_STATUS_PAUSE,
    CM_STATUS_RESUME, CM_UNDO, CM_YES, CM_ZOOM, Cell, CommandId, ControlThemeContext,
    ControlThemeSet, Event, FrameGlyphs, KeyCode, KeyEvent, MenuPopupGlyphs, Modifiers,
    MouseButton, MouseEvent, Point, Rect, Style, Surface, TextEmphasis, Theme,
};

const SHADOW_OFFSET_X: i32 = 2;
const SHADOW_OFFSET_Y: i32 = 1;
const MIN_WINDOW_WIDTH: u16 = 16;
const MIN_WINDOW_HEIGHT: u16 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
enum EventResult {
    Ignored,
    Handled {
        focus: Option<WidgetId>,
        feedback: Option<FeedbackUpdate>,
    },
    Command {
        command: CommandId,
        focus: Option<WidgetId>,
        feedback: Option<FeedbackUpdate>,
        record_history: bool,
    },
}

/// Visual state for framed top-level views.
///
/// Free Vision distinguishes active, inactive, and dragging frames. The drag
/// state is not interactive yet in Rust, but the draw path should already
/// model it explicitly so later window movement does not require another
/// theming refactor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameVisualState {
    Inactive,
    Active,
    Dragging,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragInteraction {
    MouseMove {
        offset: Point,
    },
    MouseGrow {
        resize_offset: Point,
        original_bounds: Rect,
    },
    KeyboardResizeMove {
        original_bounds: Rect,
    },
}

impl EventResult {
    const fn ignored() -> Self {
        Self::Ignored
    }

    const fn handled() -> Self {
        Self::Handled {
            focus: None,
            feedback: None,
        }
    }

    const fn command(command: CommandId) -> Self {
        Self::Command {
            command,
            focus: None,
            feedback: None,
            record_history: false,
        }
    }

    fn with_record_history(self) -> Self {
        match self {
            Self::Command {
                command,
                focus,
                feedback,
                ..
            } => Self::Command {
                command,
                focus,
                feedback,
                record_history: true,
            },
            other => other,
        }
    }

    fn with_focus(self, target: WidgetId) -> Self {
        match self {
            Self::Ignored => Self::Handled {
                focus: Some(target),
                feedback: None,
            },
            Self::Handled { feedback, .. } => Self::Handled {
                focus: Some(target),
                feedback,
            },
            Self::Command {
                command,
                feedback,
                record_history,
                ..
            } => Self::Command {
                command,
                focus: Some(target),
                feedback,
                record_history,
            },
        }
    }

    fn with_feedback(self, feedback: FeedbackUpdate) -> Self {
        match self {
            Self::Ignored => Self::Handled {
                focus: None,
                feedback: Some(feedback),
            },
            Self::Handled { focus, .. } => Self::Handled {
                focus,
                feedback: Some(feedback),
            },
            Self::Command {
                command,
                focus,
                record_history,
                ..
            } => Self::Command {
                command,
                focus,
                feedback: Some(feedback),
                record_history,
            },
        }
    }

    const fn command_id(&self) -> Option<CommandId> {
        match self {
            Self::Command { command, .. } => Some(*command),
            Self::Ignored | Self::Handled { .. } => None,
        }
    }

    const fn is_handled(&self) -> bool {
        !matches!(self, Self::Ignored)
    }

    const fn focus(&self) -> Option<WidgetId> {
        match self {
            Self::Handled { focus, .. } | Self::Command { focus, .. } => *focus,
            Self::Ignored => None,
        }
    }

    const fn feedback(&self) -> Option<&FeedbackUpdate> {
        match self {
            Self::Handled { feedback, .. } | Self::Command { feedback, .. } => feedback.as_ref(),
            Self::Ignored => None,
        }
    }

    const fn should_record_history(&self) -> bool {
        match self {
            Self::Command { record_history, .. } => *record_history,
            Self::Ignored | Self::Handled { .. } => false,
        }
    }
}

/// A themed value with an optional control-specific override.
///
/// This keeps the first theming refactor practical: widgets can participate in
/// global theme changes while still allowing explicit per-widget styling to
/// survive instead of being overwritten every time the root theme changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Themed<T> {
    themed: T,
    local_override: Option<T>,
}

impl<T: Copy> Themed<T> {
    const fn new(themed: T) -> Self {
        Self {
            themed,
            local_override: None,
        }
    }

    fn resolve(&self) -> T {
        self.local_override.unwrap_or(self.themed)
    }

    fn apply_theme(&mut self, themed: T) {
        self.themed = themed;
    }

    fn set_override(&mut self, value: T) {
        self.local_override = Some(value);
    }
}

fn write_shadow_overlay(
    surface: &mut Surface,
    position: Point,
    shadow_style: Style,
    surface_origin: Point,
    clip: Rect,
) {
    if !clip.contains(position) {
        return;
    }

    let local_x = position.x - surface_origin.x;
    let local_y = position.y - surface_origin.y;
    if local_x < 0 || local_y < 0 {
        return;
    }

    let Some(existing) = surface.get(local_x as u16, local_y as u16).cloned() else {
        return;
    };

    let _ = surface.write_cell(
        position,
        Cell::new(existing.symbol, shadow_style),
        surface_origin,
        clip,
    );
}

/// A stable widget identity inside the retained tree.
///
/// Free Vision relies heavily on stable object identity. We keep that concept
/// early even though richer ownership and lookup mechanics will come later.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(pub u64);

impl WidgetId {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

/// A button's dialog-oriented meaning.
///
/// Free Vision dialogs distinguish between ordinary controls and buttons that
/// participate in default or cancel handling. Keeping that meaning explicit
/// lets dialogs own those semantics instead of relying on ad-hoc command IDs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ButtonRole {
    #[default]
    Normal,
    Default,
    Cancel,
}

/// Orientation for a standard Free Vision scrollbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollBarOrientation {
    Horizontal,
    Vertical,
}

/// Options for `TWindow`-style standard scrollbars.
///
/// In Free Vision, `TWindow.StandardScrollBar(...)` is a helper that creates a
/// frame-edge scrollbar in one of the standard positions and optionally lets
/// it preprocess navigation keys. We keep that meaning explicit instead of
/// overloading ordinary child widgets with frame semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StandardScrollBarOptions {
    pub orientation: ScrollBarOrientation,
    pub handle_keyboard: bool,
}

impl StandardScrollBarOptions {
    #[must_use]
    pub const fn horizontal() -> Self {
        Self {
            orientation: ScrollBarOrientation::Horizontal,
            handle_keyboard: false,
        }
    }

    #[must_use]
    pub const fn vertical() -> Self {
        Self {
            orientation: ScrollBarOrientation::Vertical,
            handle_keyboard: false,
        }
    }

    #[must_use]
    pub const fn with_keyboard(mut self) -> Self {
        self.handle_keyboard = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollBarPart {
    ArrowBackward,
    ArrowForward,
    PageBackward,
    PageForward,
    Indicator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollBarDrag {
    Indicator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StandardScrollBar {
    orientation: ScrollBarOrientation,
    handle_keyboard: bool,
    value: i32,
    min: i32,
    max: i32,
    page_step: i32,
    arrow_step: i32,
    track_style: Style,
    arrow_style: Style,
    thumb_style: Style,
    disabled_track_style: Style,
    horizontal_left_arrow: char,
    horizontal_right_arrow: char,
    vertical_up_arrow: char,
    vertical_down_arrow: char,
    track_char: char,
    thumb_char: char,
    disabled_track_char: char,
    drag: Option<ScrollBarDrag>,
}

impl StandardScrollBar {
    fn new(options: StandardScrollBarOptions, theme: &Theme) -> Self {
        let mut scrollbar = Self {
            orientation: options.orientation,
            handle_keyboard: options.handle_keyboard,
            value: 0,
            min: 0,
            max: 0,
            page_step: 1,
            arrow_step: 1,
            track_style: theme.scrollbar.track_style,
            arrow_style: theme.scrollbar.arrow_style,
            thumb_style: theme.scrollbar.thumb_style,
            disabled_track_style: theme.scrollbar.disabled_track_style,
            horizontal_left_arrow: theme.scrollbar.horizontal_left_arrow,
            horizontal_right_arrow: theme.scrollbar.horizontal_right_arrow,
            vertical_up_arrow: theme.scrollbar.vertical_up_arrow,
            vertical_down_arrow: theme.scrollbar.vertical_down_arrow,
            track_char: theme.scrollbar.track_char,
            thumb_char: theme.scrollbar.thumb_char,
            disabled_track_char: theme.scrollbar.disabled_track_char,
            drag: None,
        };
        scrollbar.apply_theme(theme);
        scrollbar
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.track_style = theme.scrollbar.track_style;
        self.arrow_style = theme.scrollbar.arrow_style;
        self.thumb_style = theme.scrollbar.thumb_style;
        self.disabled_track_style = theme.scrollbar.disabled_track_style;
        self.horizontal_left_arrow = theme.scrollbar.horizontal_left_arrow;
        self.horizontal_right_arrow = theme.scrollbar.horizontal_right_arrow;
        self.vertical_up_arrow = theme.scrollbar.vertical_up_arrow;
        self.vertical_down_arrow = theme.scrollbar.vertical_down_arrow;
        self.track_char = theme.scrollbar.track_char;
        self.thumb_char = theme.scrollbar.thumb_char;
        self.disabled_track_char = theme.scrollbar.disabled_track_char;
    }

    fn set_params(&mut self, value: i32, min: i32, max: i32, page_step: i32, arrow_step: i32) {
        let max = max.max(min);
        let value = value.clamp(min, max);
        self.value = value;
        self.min = min;
        self.max = max;
        self.page_step = page_step.max(1);
        self.arrow_step = arrow_step.max(1);
    }

    fn bounds_in(&self, window_bounds: Rect) -> Rect {
        match self.orientation {
            ScrollBarOrientation::Horizontal => Rect::new(
                window_bounds.left() + 2,
                window_bounds.bottom() - 1,
                window_bounds.size.width.saturating_sub(4),
                1,
            ),
            ScrollBarOrientation::Vertical => Rect::new(
                window_bounds.right() - 1,
                window_bounds.top() + 1,
                1,
                window_bounds.size.height.saturating_sub(2),
            ),
        }
    }

    fn span(&self, bounds: Rect) -> i32 {
        match self.orientation {
            ScrollBarOrientation::Horizontal => bounds.size.width as i32,
            ScrollBarOrientation::Vertical => bounds.size.height as i32,
        }
    }

    fn position_index(&self, span: i32) -> i32 {
        let span = span.max(3);
        let range = self.max - self.min;
        if range == 0 {
            1
        } else {
            (((self.value - self.min) * (span - 3)) + (range / 2)) / range + 1
        }
    }

    fn hit_part(&self, bounds: Rect, position: Point) -> Option<ScrollBarPart> {
        if !bounds.contains(position) {
            return None;
        }

        let mark = match self.orientation {
            ScrollBarOrientation::Horizontal => position.x - bounds.left(),
            ScrollBarOrientation::Vertical => position.y - bounds.top(),
        };
        let span = self.span(bounds).max(3);
        let pos = self.position_index(span);
        if mark >= pos && mark < pos + 1 {
            return Some(ScrollBarPart::Indicator);
        }

        if mark < 1 {
            Some(ScrollBarPart::ArrowBackward)
        } else if mark < pos {
            Some(ScrollBarPart::PageBackward)
        } else if mark < span - 1 {
            Some(ScrollBarPart::PageForward)
        } else {
            Some(ScrollBarPart::ArrowForward)
        }
    }

    fn scroll_step(&self, part: ScrollBarPart) -> i32 {
        let step = match part {
            ScrollBarPart::ArrowBackward | ScrollBarPart::ArrowForward => self.arrow_step,
            ScrollBarPart::PageBackward | ScrollBarPart::PageForward => self.page_step,
            ScrollBarPart::Indicator => 0,
        };
        match part {
            ScrollBarPart::ArrowBackward | ScrollBarPart::PageBackward => -step,
            ScrollBarPart::ArrowForward | ScrollBarPart::PageForward => step,
            ScrollBarPart::Indicator => 0,
        }
    }

    fn update_from_marker(&mut self, bounds: Rect, position: Point) {
        let span = self.span(bounds).max(3);
        let mark = match self.orientation {
            ScrollBarOrientation::Horizontal => position.x - bounds.left(),
            ScrollBarOrientation::Vertical => position.y - bounds.top(),
        }
        .clamp(0, span - 1);

        if self.max == self.min {
            return;
        }

        let mapped = (((mark) * (self.max - self.min)) + ((span - 1) / 2)) / (span - 1) + self.min;
        self.value = mapped.clamp(self.min, self.max);
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        if !self.handle_keyboard {
            return false;
        }

        let maybe_value = match self.orientation {
            ScrollBarOrientation::Horizontal => match key.code {
                KeyCode::Left => Some(self.value - self.arrow_step),
                KeyCode::Right => Some(self.value + self.arrow_step),
                KeyCode::Home => Some(self.min),
                KeyCode::End => Some(self.max),
                _ => None,
            },
            ScrollBarOrientation::Vertical => match key.code {
                KeyCode::Up => Some(self.value - self.arrow_step),
                KeyCode::Down => Some(self.value + self.arrow_step),
                KeyCode::PageUp => Some(self.value - self.page_step),
                KeyCode::PageDown => Some(self.value + self.page_step),
                KeyCode::Home => Some(self.min),
                KeyCode::End => Some(self.max),
                _ => None,
            },
        };

        let Some(value) = maybe_value else {
            return false;
        };
        self.value = value.clamp(self.min, self.max);
        true
    }

    fn handle_mouse(&mut self, mouse: MouseEvent, bounds: Rect) -> bool {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let Some(part) = self.hit_part(bounds, position) else {
                    return false;
                };
                match part {
                    ScrollBarPart::Indicator => {
                        self.drag = Some(ScrollBarDrag::Indicator);
                    }
                    _ => {
                        self.value =
                            (self.value + self.scroll_step(part)).clamp(self.min, self.max);
                    }
                }
                true
            }
            MouseEvent::Move { position } => {
                if matches!(self.drag, Some(ScrollBarDrag::Indicator)) {
                    self.update_from_marker(bounds, position);
                    true
                } else {
                    false
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if matches!(self.drag, Some(ScrollBarDrag::Indicator)) {
                    self.update_from_marker(bounds, position);
                    self.drag = None;
                    true
                } else {
                    false
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => false,
        }
    }

    fn draw(&self, surface: &mut Surface, bounds: Rect, clip: Rect, surface_origin: Point) {
        let span = self.span(bounds);
        if span <= 0 {
            return;
        }

        let arrow_back = match self.orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_left_arrow,
            ScrollBarOrientation::Vertical => self.vertical_up_arrow,
        };
        let arrow_forward = match self.orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_right_arrow,
            ScrollBarOrientation::Vertical => self.vertical_down_arrow,
        };
        let pos = self.position_index(span);

        for index in 0..span {
            let position = match self.orientation {
                ScrollBarOrientation::Horizontal => Point::new(bounds.left() + index, bounds.top()),
                ScrollBarOrientation::Vertical => Point::new(bounds.left(), bounds.top() + index),
            };
            let (symbol, style) = if index == 0 {
                (arrow_back, self.arrow_style)
            } else if index == span - 1 {
                (arrow_forward, self.arrow_style)
            } else if self.max == self.min {
                (self.disabled_track_char, self.disabled_track_style)
            } else if index == pos {
                (self.thumb_char, self.thumb_style)
            } else {
                (self.track_char, self.track_style)
            };

            let _ = surface.write_cell(
                position,
                Cell::new(symbol.to_string(), style),
                surface_origin,
                clip,
            );
        }
    }
}

/// Severity for generic application feedback.
///
/// This is kept separate from any one widget so the same signal can later
/// drive a status line, menu bar styling, dialogs, or logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackLevel {
    Info,
    Warning,
    Error,
}

/// A help-context identifier used to select context-sensitive UI affordances.
///
/// Free Vision uses help-context ranges to switch status-line content and
/// hints. Keeping that concept early gives us a stable hook for local command
/// sets without coupling them to concrete widget ids.
pub type HelpContext = u16;

/// The absence of a more specific help context.
pub const HC_NO_CONTEXT: HelpContext = 0;

/// The result of validating an input field's current text.
///
/// The validation message is stored for later use by rendering and future
/// dialog/status-line feedback, not just to return a boolean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationResult {
    Valid,
    Invalid(Cow<'static, str>),
}

/// A validator that accepts only characters from a specific allow-list.
///
/// This is the first Rust pass of FV's `TFilterValidator`: it can reject
/// invalid intermediate input while the user types and also validate the
/// whole field at commit time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterValidator {
    valid_chars: String,
    message: Cow<'static, str>,
}

impl FilterValidator {
    #[must_use]
    pub fn new(valid_chars: impl Into<String>) -> Self {
        Self {
            valid_chars: valid_chars.into(),
            message: Cow::Borrowed("Input contains invalid characters."),
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    fn validate_input(&self, value: &str) -> bool {
        value.chars().all(|ch| self.valid_chars.contains(ch))
    }

    fn validate(&self, value: &str) -> ValidationResult {
        if self.validate_input(value) {
            ValidationResult::Valid
        } else {
            ValidationResult::Invalid(self.message.clone())
        }
    }
}

/// A signed decimal range validator in the spirit of FV's `TRangeValidator`.
///
/// The first Rust pass keeps the parsing rules intentionally narrow and
/// predictable: decimal integers only, permissive intermediate typing, and a
/// strict final range check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeValidator {
    min: i64,
    max: i64,
    message: Cow<'static, str>,
}

impl RangeValidator {
    #[must_use]
    pub fn new(min: i64, max: i64) -> Self {
        Self {
            min,
            max,
            message: Cow::Owned(format!("Value must be between {min} and {max}.")),
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    fn validate_input(&self, value: &str) -> bool {
        if value.is_empty() {
            return true;
        }
        if value == "-" {
            return self.min < 0;
        }

        let mut chars = value.chars();
        match chars.next() {
            Some('-') => self.min < 0 && chars.all(|ch| ch.is_ascii_digit()),
            Some(first) => first.is_ascii_digit() && chars.all(|ch| ch.is_ascii_digit()),
            None => true,
        }
    }

    fn validate(&self, value: &str) -> ValidationResult {
        match value.parse::<i64>() {
            Ok(number) if (self.min..=self.max).contains(&number) => ValidationResult::Valid,
            _ => ValidationResult::Invalid(self.message.clone()),
        }
    }
}

/// A lookup validator similar to FV's `TStringLookupValidator`.
///
/// This variant does not constrain intermediate typing. It only checks that
/// the final value matches one of the configured entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringLookupValidator {
    values: Vec<String>,
    case_sensitive: bool,
    message: Cow<'static, str>,
}

impl StringLookupValidator {
    #[must_use]
    pub fn new(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            values: values.into_iter().map(Into::into).collect(),
            case_sensitive: true,
            message: Cow::Borrowed("Value is not in the allowed list."),
        }
    }

    #[must_use]
    pub const fn case_insensitive(mut self) -> Self {
        self.case_sensitive = false;
        self
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    fn validate(&self, value: &str) -> ValidationResult {
        let matches = if self.case_sensitive {
            self.values.iter().any(|candidate| candidate == value)
        } else {
            self.values
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(value))
        };

        if matches {
            ValidationResult::Valid
        } else {
            ValidationResult::Invalid(self.message.clone())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PictureStatus {
    Complete(String),
    Incomplete(String),
    Empty,
    Error,
    Syntax,
    Ambiguous(String),
    IncompNoFill(String),
}

/// A first-pass picture validator inspired by FV's `TPXPictureValidator`.
///
/// The Rust port now follows FV's full picture-grammar surface, including:
/// - simple masks (`#`, `?`, `&`, `!`, `@`)
/// - literal characters and `;` escapes
/// - alternatives separated by `,`
/// - optional groups `[...]`
/// - required groups `{...}`
/// - FV-style `*` repetition over the following segment
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureValidator {
    picture: String,
    auto_fill: bool,
    picture_chars: Vec<char>,
    syntax_ok: bool,
    message: Cow<'static, str>,
}

impl PictureValidator {
    #[must_use]
    pub fn new(picture: impl Into<String>, auto_fill: bool) -> Self {
        let picture = picture.into();
        let picture_chars: Vec<char> = picture.chars().collect();
        let syntax_ok = Self::syntax_check(&picture_chars);
        Self {
            picture,
            auto_fill,
            picture_chars,
            syntax_ok,
            message: Cow::Borrowed("Input does not conform to picture."),
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    #[must_use]
    pub fn picture(&self) -> &str {
        &self.picture
    }

    fn syntax_check(picture: &[char]) -> bool {
        if picture.is_empty() {
            return false;
        }

        let Some(last) = picture.last() else {
            return false;
        };
        if *last == ';' {
            return false;
        }
        if *last == '*' && picture.get(picture.len().saturating_sub(2)) != Some(&';') {
            return false;
        }

        let mut bracket_level = 0i32;
        let mut brace_level = 0i32;
        let mut index = 0usize;
        while index < picture.len() {
            match picture[index] {
                '[' => bracket_level += 1,
                ']' => bracket_level -= 1,
                '{' => brace_level += 1,
                '}' => brace_level -= 1,
                ';' => index += 1,
                _ => {}
            }
            index += 1;
        }

        bracket_level == 0 && brace_level == 0
    }

    fn is_complete(result: &PictureStatus) -> bool {
        matches!(
            result,
            PictureStatus::Complete(_) | PictureStatus::Ambiguous(_)
        )
    }

    fn is_incomplete(result: &PictureStatus) -> bool {
        matches!(
            result,
            PictureStatus::Incomplete(_) | PictureStatus::IncompNoFill(_)
        )
    }

    fn match_picture(&self, value: &str, auto_fill: bool) -> PictureStatus {
        if !self.syntax_ok {
            return PictureStatus::Syntax;
        }
        if value.is_empty() {
            return PictureStatus::Empty;
        }

        let mut engine = PictureEngine::new(&self.picture_chars, value);
        let mut result = engine.process(engine.picture.len());

        if !matches!(result, PictureStatus::Error | PictureStatus::Syntax)
            && engine.j < engine.input.len()
        {
            result = PictureStatus::Error;
        }

        if matches!(result, PictureStatus::Incomplete(_)) && auto_fill {
            let mut reprocess = false;
            while engine.i < engine.picture.len()
                && !PictureEngine::is_special(engine.picture[engine.i])
            {
                if engine.picture[engine.i] == ';' {
                    engine.i += 1;
                    if engine.i >= engine.picture.len() {
                        break;
                    }
                }
                engine.input.push(engine.picture[engine.i]);
                engine.i += 1;
                reprocess = true;
            }
            if reprocess {
                engine.i = 0;
                engine.j = 0;
                result = engine.process(engine.picture.len());
                if !matches!(result, PictureStatus::Error | PictureStatus::Syntax)
                    && engine.j < engine.input.len()
                {
                    result = PictureStatus::Error;
                }
            }
        }

        match result {
            PictureStatus::Ambiguous(output) => PictureStatus::Complete(output),
            PictureStatus::IncompNoFill(output) => PictureStatus::Incomplete(output),
            other => other,
        }
    }

    fn apply_input(&self, value: &str) -> Option<String> {
        match self.match_picture(value, self.auto_fill) {
            PictureStatus::Complete(output)
            | PictureStatus::Incomplete(output)
            | PictureStatus::Ambiguous(output)
            | PictureStatus::IncompNoFill(output) => Some(output),
            PictureStatus::Empty => Some(String::new()),
            PictureStatus::Error | PictureStatus::Syntax => None,
        }
    }

    fn validate(&self, value: &str) -> ValidationResult {
        match self.match_picture(value, false) {
            PictureStatus::Complete(_) | PictureStatus::Empty => ValidationResult::Valid,
            PictureStatus::Incomplete(_)
            | PictureStatus::Error
            | PictureStatus::Syntax
            | PictureStatus::Ambiguous(_)
            | PictureStatus::IncompNoFill(_) => ValidationResult::Invalid(self.message.clone()),
        }
    }
}

#[derive(Debug, Clone)]
struct PictureEngine<'a> {
    picture: &'a [char],
    input: Vec<char>,
    i: usize,
    j: usize,
}

impl<'a> PictureEngine<'a> {
    fn new(picture: &'a [char], value: &str) -> Self {
        Self {
            picture,
            input: value.chars().collect(),
            i: 0,
            j: 0,
        }
    }

    fn is_special(ch: char) -> bool {
        matches!(
            ch,
            '#' | '?' | '&' | '!' | '@' | '*' | '{' | '}' | '[' | ']' | ','
        )
    }

    fn current_output(&self) -> String {
        self.input.iter().collect()
    }

    fn consume(&mut self, ch: char) {
        if self.j < self.input.len() {
            self.input[self.j] = ch;
        } else {
            self.input.push(ch);
        }
        self.j += 1;
        self.i += 1;
    }

    fn to_group_end(&self, mut index: usize, term: usize) -> usize {
        let mut bracket_level = 0i32;
        let mut brace_level = 0i32;
        loop {
            if index != term {
                match self.picture[index] {
                    '[' => bracket_level += 1,
                    ']' => bracket_level -= 1,
                    '{' => brace_level += 1,
                    '}' => brace_level -= 1,
                    ';' => index += 1,
                    '*' => {
                        index += 1;
                        while index < term && self.picture[index].is_ascii_digit() {
                            index += 1;
                        }
                        index = self.to_group_end(index, term);
                        continue;
                    }
                    _ => {}
                }
                index += 1;
            }
            if (bracket_level == 0 && brace_level == 0) || index == term {
                break;
            }
        }
        index
    }

    fn skip_to_comma(&mut self, term: usize) -> bool {
        loop {
            self.i = self.to_group_end(self.i, term);
            if self.i == term || self.picture[self.i] == ',' {
                break;
            }
        }
        if self.i < term && self.picture[self.i] == ',' {
            self.i += 1;
        }
        self.i < term
    }

    fn calc_term(&self, term: usize) -> usize {
        self.to_group_end(self.i, term)
    }

    fn iteration(&mut self, term: usize) -> PictureStatus {
        let mut iteration_count = 0usize;
        self.i += 1;
        while self.i < term && self.picture[self.i].is_ascii_digit() {
            iteration_count = iteration_count * 10 + (self.picture[self.i] as u8 - b'0') as usize;
            self.i += 1;
        }
        if self.i > term {
            return PictureStatus::Syntax;
        }

        let restart_i = self.i;
        let new_term = self.calc_term(term);

        let mut result = PictureStatus::Error;
        if iteration_count != 0 {
            for _ in 0..iteration_count {
                self.i = restart_i;
                result = self.process(new_term);
                if !PictureValidator::is_complete(&result) {
                    if matches!(result, PictureStatus::Empty) {
                        result = PictureStatus::Incomplete(self.current_output());
                    }
                    self.i = new_term;
                    return result;
                }
            }
        } else {
            loop {
                self.i = restart_i;
                result = self.process(new_term);
                if !PictureValidator::is_complete(&result) {
                    break;
                }
            }
            if matches!(result, PictureStatus::Empty | PictureStatus::Error) {
                result = PictureStatus::Ambiguous(self.current_output());
            }
        }

        self.i = new_term;
        result
    }

    fn group(&mut self, term: usize) -> PictureStatus {
        let group_term = self.calc_term(term);
        self.i += 1;
        let result = self.process(group_term.saturating_sub(1));
        if !PictureValidator::is_incomplete(&result) {
            self.i = group_term;
        }
        result
    }

    fn check_complete(&self, mut result: PictureStatus, term: usize) -> PictureStatus {
        let mut index = self.i;
        if PictureValidator::is_incomplete(&result) {
            loop {
                if index >= term {
                    break;
                }
                match self.picture[index] {
                    '[' => index = self.to_group_end(index, term),
                    '*' if index + 1 >= term || !self.picture[index + 1].is_ascii_digit() => {
                        index += 1;
                        index = self.to_group_end(index, term);
                    }
                    _ => break,
                }
                if index == term {
                    result = PictureStatus::Ambiguous(self.current_output());
                    break;
                }
            }
        }
        result
    }

    fn scan(&mut self, term: usize) -> PictureStatus {
        let mut result = PictureStatus::Empty;
        while self.i != term && self.picture[self.i] != ',' {
            if self.j >= self.input.len() {
                return self.check_complete(result, term);
            }

            let ch = self.input[self.j];
            match self.picture[self.i] {
                '#' => {
                    if !ch.is_ascii_digit() {
                        return PictureStatus::Error;
                    }
                    self.consume(ch);
                }
                '?' => {
                    if !ch.is_ascii_alphabetic() {
                        return PictureStatus::Error;
                    }
                    self.consume(ch);
                }
                '&' => {
                    if !ch.is_ascii_alphabetic() {
                        return PictureStatus::Error;
                    }
                    self.consume(ch.to_ascii_uppercase());
                }
                '!' => self.consume(ch.to_ascii_uppercase()),
                '@' => self.consume(ch),
                '*' => {
                    result = self.iteration(term);
                    if !PictureValidator::is_complete(&result) {
                        return result;
                    }
                }
                '{' => {
                    result = self.group(term);
                    if !PictureValidator::is_complete(&result) {
                        return result;
                    }
                }
                '[' => {
                    result = self.group(term);
                    if PictureValidator::is_incomplete(&result) {
                        return result;
                    }
                    if matches!(result, PictureStatus::Error) {
                        result = PictureStatus::Ambiguous(self.current_output());
                    }
                }
                _ => {
                    if self.picture[self.i] == ';' {
                        self.i += 1;
                        if self.i >= term {
                            return PictureStatus::Syntax;
                        }
                    }
                    let expected = self.picture[self.i];
                    if !expected.eq_ignore_ascii_case(&ch) {
                        if ch != ' ' {
                            return PictureStatus::Error;
                        }
                    }
                    self.consume(expected);
                }
            }

            result = if matches!(result, PictureStatus::Ambiguous(_)) {
                PictureStatus::IncompNoFill(self.current_output())
            } else {
                PictureStatus::Incomplete(self.current_output())
            };
        }

        if matches!(result, PictureStatus::IncompNoFill(_)) {
            PictureStatus::Ambiguous(self.current_output())
        } else {
            PictureStatus::Complete(self.current_output())
        }
    }

    fn process(&mut self, term: usize) -> PictureStatus {
        let mut incomplete_seen = false;
        let mut incomplete_i = 0usize;
        let mut incomplete_j = 0usize;
        let mut old_i = self.i;
        let old_j = self.j;

        loop {
            let mut result = self.scan(term);
            if matches!(
                result,
                PictureStatus::Complete(_) | PictureStatus::Ambiguous(_)
            ) && incomplete_seen
                && self.j < incomplete_j
            {
                result = PictureStatus::Incomplete(self.current_output());
                self.j = incomplete_j;
            }

            if matches!(result, PictureStatus::Error | PictureStatus::Incomplete(_)) {
                let final_result = result.clone();
                if !incomplete_seen && matches!(result, PictureStatus::Incomplete(_)) {
                    incomplete_seen = true;
                    incomplete_i = self.i;
                    incomplete_j = self.j;
                }
                self.i = old_i;
                self.j = old_j;
                if !self.skip_to_comma(term) {
                    if incomplete_seen {
                        self.i = incomplete_i;
                        self.j = incomplete_j;
                        return PictureStatus::Incomplete(self.current_output());
                    }
                    return final_result;
                }
                old_i = self.i;
                continue;
            }

            return if matches!(result, PictureStatus::Complete(_)) && incomplete_seen {
                PictureStatus::Ambiguous(self.current_output())
            } else {
                result
            };
        }
    }
}

/// The first-pass validator family for `InputLine`.
///
/// FV has a richer validator hierarchy. Rust now exposes the most useful
/// built-in variants directly while still keeping a `Custom` escape hatch for
/// simple function-based checks.
#[derive(Debug, Clone)]
pub enum InputValidator {
    Custom(fn(&str) -> ValidationResult),
    Filter(FilterValidator),
    Range(RangeValidator),
    StringLookup(StringLookupValidator),
    Picture(PictureValidator),
}

impl InputValidator {
    #[must_use]
    pub const fn custom(validator: fn(&str) -> ValidationResult) -> Self {
        Self::Custom(validator)
    }

    #[must_use]
    pub fn filter(valid_chars: impl Into<String>) -> Self {
        Self::Filter(FilterValidator::new(valid_chars))
    }

    #[must_use]
    pub fn range(min: i64, max: i64) -> Self {
        Self::Range(RangeValidator::new(min, max))
    }

    #[must_use]
    pub fn string_lookup(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::StringLookup(StringLookupValidator::new(values))
    }

    #[must_use]
    pub fn picture(picture: impl Into<String>, auto_fill: bool) -> Self {
        Self::Picture(PictureValidator::new(picture, auto_fill))
    }

    fn apply_input(&self, value: &str) -> Option<String> {
        match self {
            Self::Custom(_) | Self::StringLookup(_) => Some(value.to_string()),
            Self::Filter(validator) => validator.validate_input(value).then(|| value.to_string()),
            Self::Range(validator) => validator.validate_input(value).then(|| value.to_string()),
            Self::Picture(validator) => validator.apply_input(value),
        }
    }

    fn validate(&self, value: &str) -> ValidationResult {
        match self {
            Self::Custom(validator) => validator(value),
            Self::Filter(validator) => validator.validate(value),
            Self::Range(validator) => validator.validate(value),
            Self::StringLookup(validator) => validator.validate(value),
            Self::Picture(validator) => validator.validate(value),
        }
    }
}

/// A generic feedback message emitted by widgets or containers.
///
/// The optional source lets the runtime clear stale feedback when the same
/// control becomes valid again, without assuming there is only one producer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feedback {
    source: Option<WidgetId>,
    level: FeedbackLevel,
    message: Cow<'static, str>,
}

impl Feedback {
    #[must_use]
    pub fn error(message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            source: None,
            level: FeedbackLevel::Error,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn with_source(mut self, source: WidgetId) -> Self {
        self.source = Some(source);
        self
    }

    #[must_use]
    pub const fn source(&self) -> Option<WidgetId> {
        self.source
    }

    #[must_use]
    pub const fn level(&self) -> FeedbackLevel {
        self.level
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FeedbackUpdate {
    Set(Feedback),
    ClearFrom(WidgetId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HistorySpec {
    widget_id: WidgetId,
    linked_input: WidgetId,
    history_id: u16,
    help_ctx: HelpContext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DropDownPopupData {
    widget_id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    items: Vec<String>,
    selected: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupTarget {
    HistoryInput(WidgetId),
    DropDown(WidgetId),
}

/// FV-style list viewer used inside a history chooser.
///
/// The Pascal implementation derives `THistoryViewer` from `TListViewer`.
/// Rust keeps it as a thin wrapper over `ListBox` so we can expose a stable
/// public type now while still reusing the already-tested list mechanics.
#[derive(Debug, Clone)]
pub struct HistoryViewer {
    history_id: u16,
    list_box: ListBox,
}

impl HistoryViewer {
    const ID: WidgetId = WidgetId(0xF0_0001);

    #[must_use]
    pub fn new(
        bounds: Rect,
        history_id: u16,
        items: Vec<String>,
        initial_selected: usize,
        theme: &Theme,
    ) -> Self {
        let list_width = bounds.size.width.saturating_sub(3);
        let max_item_width = items
            .iter()
            .map(|item| item.chars().count())
            .max()
            .unwrap_or(0);
        let horizontal_needed = max_item_width > list_width.saturating_sub(2) as usize;
        let visible_rows = bounds
            .size
            .height
            .saturating_sub(if horizontal_needed { 3 } else { 2 });
        let mut list_box = ListBox::new(Self::ID, Rect::new(1, 1, list_width, visible_rows), items)
            .without_divider()
            .with_vertical_scrollbar();
        if horizontal_needed {
            list_box = list_box.with_horizontal_scrollbar();
        }
        if !list_box.items.is_empty() {
            let _ = list_box.focus_item(initial_selected.min(list_box.items.len() - 1));
        }
        Self::apply_list_box_theme(&mut list_box, theme);
        Self {
            history_id,
            list_box,
        }
    }

    #[must_use]
    pub const fn history_id(&self) -> u16 {
        self.history_id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.list_box.bounds()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.list_box.selected()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.selected()
            .and_then(|index| self.list_box.items.get(index).map(String::as_str))
    }

    pub fn apply_theme(&mut self, theme: &Theme) {
        Self::apply_list_box_theme(&mut self.list_box, theme);
    }

    fn apply_list_box_theme(list_box: &mut ListBox, theme: &Theme) {
        list_box.apply_theme(theme, theme.control_themes(ControlThemeContext::Dialog));
        list_box
            .normal_style
            .apply_theme(theme.dialog_controls.input_line.normal_style);
        list_box
            .focused_style
            .apply_theme(theme.dialog_controls.input_line.selection_style);
        list_box
            .selected_style
            .apply_theme(theme.dialog_controls.input_line.selection_style);
        list_box
            .divider_style
            .apply_theme(theme.dialog_controls.input_line.normal_style);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        self.list_box
            .draw(surface, parent_origin, clip, surface_origin, Some(Self::ID));
    }

    fn route_event(&mut self, event: &Event) -> EventResult {
        self.list_box.route_event_to(Self::ID, event)
    }

    fn route_mouse_event(
        &mut self,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.list_box
            .route_mouse_event_to(Self::ID, mouse, parent_origin, clip)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> bool {
        self.list_box.hit_test(point, parent_origin, clip).is_some()
    }

    fn cancel_pointer_interaction(&mut self) {
        let _ = self.list_box.cancel_pointer_interaction(Self::ID);
    }
}

/// A framed FV-style history chooser window.
///
/// FV executes this as a separate modal window. Rust still keeps the modal
/// ownership in `Root` for now, but exposing a real `HistoryWindow` type keeps
/// the public model aligned with the Pascal design.
#[derive(Debug, Clone)]
pub struct HistoryWindow {
    linked_input: WidgetId,
    help_ctx: HelpContext,
    bounds: Rect,
    viewer: HistoryViewer,
    pointer_capture: bool,
    close_pressed: bool,
    last_clicked_item: Option<usize>,
}

impl HistoryWindow {
    #[must_use]
    pub fn new(
        bounds: Rect,
        linked_input: WidgetId,
        history_id: u16,
        help_ctx: HelpContext,
        items: Vec<String>,
        initial_selected: usize,
        theme: &Theme,
    ) -> Self {
        Self {
            linked_input,
            help_ctx,
            bounds,
            viewer: HistoryViewer::new(bounds, history_id, items, initial_selected, theme),
            pointer_capture: false,
            close_pressed: false,
            last_clicked_item: None,
        }
    }

    #[must_use]
    pub const fn linked_input(&self) -> WidgetId {
        self.linked_input
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn viewer(&self) -> &HistoryViewer {
        &self.viewer
    }

    #[must_use]
    pub fn selection(&self) -> Option<&str> {
        self.viewer.selected_text()
    }

    #[must_use]
    pub fn clicked_item_at(&self, position: Point, root_origin: Point) -> Option<usize> {
        let absolute_bounds = self.bounds.translate(root_origin.x, root_origin.y);
        let viewer_bounds = self
            .viewer
            .bounds()
            .translate(absolute_bounds.origin.x, absolute_bounds.origin.y);
        self.viewer
            .list_box
            .item_at_position(position, viewer_bounds)
    }

    pub fn apply_theme(&mut self, theme: &Theme) {
        self.viewer.apply_theme(theme);
    }

    fn draw(&self, surface: &mut Surface, root_origin: Point, clip: Rect, theme: &Theme) {
        let absolute_bounds = self.bounds.translate(root_origin.x, root_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let frame_glyphs = theme.window.active_glyphs;
        let frame_style = theme.dialog_controls.input_line.normal_style;
        let fill_style = theme.dialog_controls.input_line.normal_style;
        let icon_style = theme.window.active_icon_style;

        for y in absolute_bounds.top()..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let symbol = if y == absolute_bounds.top() && x == absolute_bounds.left() {
                    frame_glyphs.top_left
                } else if y == absolute_bounds.top() && x == absolute_bounds.right() - 1 {
                    frame_glyphs.top_right
                } else if y == absolute_bounds.bottom() - 1 && x == absolute_bounds.left() {
                    frame_glyphs.bottom_left
                } else if y == absolute_bounds.bottom() - 1 && x == absolute_bounds.right() - 1 {
                    frame_glyphs.bottom_right
                } else if y == absolute_bounds.top() || y == absolute_bounds.bottom() - 1 {
                    frame_glyphs.horizontal
                } else if x == absolute_bounds.left() || x == absolute_bounds.right() - 1 {
                    frame_glyphs.vertical
                } else {
                    ' '
                };
                let style = if x == absolute_bounds.left()
                    || x == absolute_bounds.right() - 1
                    || y == absolute_bounds.top()
                    || y == absolute_bounds.bottom() - 1
                {
                    frame_style
                } else {
                    fill_style
                };

                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(symbol.to_string(), style),
                    root_origin,
                    clipped_bounds,
                );
            }
        }

        let close_x = absolute_bounds.left() + 2;
        let top_y = absolute_bounds.top();
        let _ = surface.write_cell(
            Point::new(close_x, top_y),
            Cell::new("[", frame_style),
            root_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(close_x + 1, top_y),
            Cell::new(
                if self.close_pressed {
                    "*".to_string()
                } else {
                    frame_glyphs.close.to_string()
                },
                icon_style,
            ),
            root_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(close_x + 2, top_y),
            Cell::new("]", frame_style),
            root_origin,
            clipped_bounds,
        );

        self.viewer
            .draw(surface, absolute_bounds.origin, clipped_bounds, root_origin);
    }

    fn close_button_bounds(&self, root_origin: Point) -> Rect {
        let absolute_bounds = self.bounds.translate(root_origin.x, root_origin.y);
        Rect::new(absolute_bounds.left() + 2, absolute_bounds.top(), 3, 1)
    }
}

/// A status-line item that advertises and triggers a command.
///
/// The display text is developer-defined so we can support a more faithful FV
/// text/mnemonic format later without first locking in a parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusItem {
    text: String,
    key: KeyEvent,
    command: CommandId,
    enabled: bool,
}

impl StatusItem {
    #[must_use]
    pub fn new(text: impl Into<String>, key: KeyEvent, command: CommandId) -> Self {
        Self {
            text: text.into(),
            key,
            command,
            enabled: true,
        }
    }

    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    fn is_effectively_enabled(&self, is_command_enabled: &dyn Fn(CommandId) -> bool) -> bool {
        self.enabled && is_command_enabled(self.command)
    }

    fn display_text(&self) -> Cow<'_, str> {
        if !self.text.contains('~') {
            return Cow::Borrowed(&self.text);
        }

        Cow::Owned(self.text.chars().filter(|ch| *ch != '~').collect())
    }
}

/// A context range plus the status items that should be visible inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDef {
    min: HelpContext,
    max: HelpContext,
    items: Vec<StatusItem>,
}

impl StatusDef {
    #[must_use]
    pub fn new(min: HelpContext, max: HelpContext, items: Vec<StatusItem>) -> Self {
        Self { min, max, items }
    }

    const fn matches(&self, help_ctx: HelpContext) -> bool {
        help_ctx >= self.min && help_ctx <= self.max
    }
}

pub type StatusHintProvider = fn(HelpContext) -> Option<Cow<'static, str>>;

/// A context-sensitive command bar shown on the bottom row.
///
/// This mirrors Free Vision's model more closely than the temporary feedback
/// strip did: developer-defined status items stay visible, while hints and
/// generic feedback share the remainder of the bar.
#[derive(Debug, Clone)]
pub struct StatusLine {
    defs: Vec<StatusDef>,
    hint_provider: Option<StatusHintProvider>,
    normal_style: Themed<Style>,
    selected_style: Themed<Style>,
    disabled_style: Themed<Style>,
    selected_disabled_style: Themed<Style>,
    feedback_error_style: Themed<Style>,
    normal_hotkey_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
    separator_style: Themed<Style>,
    separator_text: Themed<&'static str>,
    pressed_index: Option<usize>,
}

impl StatusLine {
    #[must_use]
    pub fn new() -> Self {
        let theme = Theme::default();
        Self {
            defs: Vec::new(),
            hint_provider: None,
            normal_style: Themed::new(theme.status_line.normal_style),
            selected_style: Themed::new(theme.status_line.selected_style),
            disabled_style: Themed::new(theme.status_line.disabled_style),
            selected_disabled_style: Themed::new(theme.status_line.selected_disabled_style),
            feedback_error_style: Themed::new(theme.status_line.feedback_error_style),
            normal_hotkey_style: Themed::new(theme.status_line.normal_hotkey_style),
            selected_hotkey_style: Themed::new(theme.status_line.selected_hotkey_style),
            separator_style: Themed::new(theme.status_line.separator_style),
            separator_text: Themed::new(theme.status_line.separator_text),
            pressed_index: None,
        }
    }

    #[must_use]
    pub fn with_def(mut self, def: StatusDef) -> Self {
        self.defs.push(def);
        self
    }

    #[must_use]
    pub fn with_hint_provider(mut self, hint_provider: StatusHintProvider) -> Self {
        self.hint_provider = Some(hint_provider);
        self
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.normal_style
            .apply_theme(theme.status_line.normal_style);
        self.selected_style
            .apply_theme(theme.status_line.selected_style);
        self.disabled_style
            .apply_theme(theme.status_line.disabled_style);
        self.selected_disabled_style
            .apply_theme(theme.status_line.selected_disabled_style);
        self.feedback_error_style
            .apply_theme(theme.status_line.feedback_error_style);
        self.normal_hotkey_style
            .apply_theme(theme.status_line.normal_hotkey_style);
        self.selected_hotkey_style
            .apply_theme(theme.status_line.selected_hotkey_style);
        self.separator_style
            .apply_theme(theme.status_line.separator_style);
        self.separator_text
            .apply_theme(theme.status_line.separator_text);
    }

    fn active_items(&self, help_ctx: HelpContext) -> &[StatusItem] {
        self.defs
            .iter()
            .find(|def| def.matches(help_ctx))
            .map(|def| def.items.as_slice())
            .unwrap_or(&[])
    }

    fn hint_text(
        &self,
        help_ctx: HelpContext,
        feedback: Option<&Feedback>,
    ) -> Option<Cow<'static, str>> {
        if let Some(feedback) = feedback {
            return Some(Cow::Owned(format!("Error: {}", feedback.message())));
        }

        self.hint_provider.and_then(|provider| provider(help_ctx))
    }

    fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        surface_origin: Point,
        help_ctx: HelpContext,
        feedback: Option<&Feedback>,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        if bounds.size.height == 0 {
            return;
        }

        let items = self.active_items(help_ctx);
        let hint = self.hint_text(help_ctx, feedback);
        let normal_style = self.normal_style.resolve();
        let selected_style = self.selected_style.resolve();
        let disabled_style = self.disabled_style.resolve();
        let selected_disabled_style = self.selected_disabled_style.resolve();
        let feedback_error_style = self.feedback_error_style.resolve();
        let separator_style = self.separator_style.resolve();
        let row_y = bounds.top();

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, row_y),
                Cell::new(" ", normal_style),
                surface_origin,
                bounds,
            );
        }

        let mut x = bounds.left();
        for (index, item) in items.iter().enumerate() {
            let item_enabled = item.is_effectively_enabled(&is_command_enabled);
            let (style, hotkey_style) = match (self.pressed_index == Some(index), item_enabled) {
                (true, true) => (selected_style, self.selected_hotkey_style.resolve()),
                (false, true) => (normal_style, self.normal_hotkey_style.resolve()),
                (true, false) => (selected_disabled_style, selected_disabled_style),
                (false, false) => (disabled_style, disabled_style),
            };
            let text = format!(" {} ", item.display_text());
            let _ = surface.write_cell(
                Point::new(x, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            draw_menu_text(
                surface,
                Point::new(x + 1, row_y),
                &item.text,
                style,
                hotkey_style,
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(x + text.chars().count() as i32 - 1, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            x += text.chars().count() as i32;
        }

        if let Some(hint) = hint {
            if x < bounds.right() {
                if feedback.is_some() {
                    let separator = self.separator_text.resolve();
                    let separator_glyph = separator.chars().next().unwrap_or('│');
                    let _ = surface.write_cell(
                        Point::new(x, row_y),
                        Cell::new(separator_glyph.to_string(), separator_style),
                        surface_origin,
                        bounds,
                    );
                    x += 1;

                    for fill_x in x..bounds.right() {
                        let _ = surface.write_cell(
                            Point::new(fill_x, row_y),
                            Cell::new(" ", feedback_error_style),
                            surface_origin,
                            bounds,
                        );
                    }

                    if x < bounds.right() {
                        x += 1;
                    }
                } else {
                    let separator = self.separator_text.resolve();
                    surface.write_text(
                        Point::new(x, row_y),
                        separator,
                        separator_style,
                        surface_origin,
                        bounds,
                    );
                    x += separator.chars().count() as i32;
                }
            }

            if x < bounds.right() {
                let hint_style = if feedback.is_some() {
                    feedback_error_style
                } else {
                    normal_style
                };
                surface.write_text(
                    Point::new(x, row_y),
                    &hint,
                    hint_style,
                    surface_origin,
                    bounds,
                );
            }
        }
    }

    fn handle_key_event(
        &self,
        key: KeyEvent,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> EventResult {
        self.active_items(help_ctx)
            .iter()
            .find(|item| item.is_effectively_enabled(&is_command_enabled) && item.key == key)
            .map(|item| EventResult::command(item.command))
            .unwrap_or_else(EventResult::ignored)
    }

    fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        help_ctx: HelpContext,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> EventResult {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.pressed_index =
                    self.item_index_at(position, bounds, help_ctx, &is_command_enabled);
                if self.pressed_index.is_some() {
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { position } => {
                if self.pressed_index.is_none() {
                    return EventResult::ignored();
                }

                self.pressed_index =
                    self.item_index_at(position, bounds, help_ctx, &is_command_enabled);
                EventResult::handled()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let released = self.item_index_at(position, bounds, help_ctx, &is_command_enabled);
                let pressed = self.pressed_index.take();
                if let Some(index) = pressed.filter(|index| Some(*index) == released) {
                    if let Some(item) = self.active_items(help_ctx).get(index) {
                        if item.is_effectively_enabled(&is_command_enabled) {
                            return EventResult::command(item.command);
                        }
                        return EventResult::handled();
                    }
                }
                EventResult::handled()
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => {
                self.pressed_index = None;
                EventResult::ignored()
            }
        }
    }

    fn item_index_at(
        &self,
        position: Point,
        bounds: Rect,
        help_ctx: HelpContext,
        _is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Option<usize> {
        if !bounds.contains(position) {
            return None;
        }

        let mut x = bounds.left();
        for (index, item) in self.active_items(help_ctx).iter().enumerate() {
            let width = format!(" {} ", item.display_text()).chars().count() as i32;
            if position.x >= x && position.x < x + width {
                return Some(index);
            }
            x += width;
        }

        None
    }
}

impl Default for StatusLine {
    fn default() -> Self {
        Self::new()
    }
}

/// A keyboard shortcut advertised and handled by a menu item.
///
/// Free Vision stores both the raw keycode and the right-aligned label shown
/// inside popup menus, so the Rust model keeps those two concerns together.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MenuShortcut {
    key: KeyEvent,
    label: String,
}

/// A top-level or popup menu item.
///
/// This deliberately mirrors the Pascal menu record more closely than the
/// earlier command-only version: items can be separators, can advertise a
/// keyboard shortcut, and can be disabled without disappearing from the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    text: String,
    help_ctx: HelpContext,
    enabled: bool,
    shortcut: Option<MenuShortcut>,
    kind: MenuItemKind,
}

impl MenuItem {
    #[must_use]
    pub fn new(text: impl Into<String>, command: CommandId, help_ctx: HelpContext) -> Self {
        Self {
            text: text.into(),
            help_ctx,
            enabled: true,
            shortcut: None,
            kind: MenuItemKind::Command(command),
        }
    }

    #[must_use]
    pub fn submenu(text: impl Into<String>, help_ctx: HelpContext, items: Vec<MenuItem>) -> Self {
        Self {
            text: text.into(),
            help_ctx,
            enabled: true,
            shortcut: None,
            kind: MenuItemKind::SubMenu(items),
        }
    }

    #[must_use]
    pub fn separator() -> Self {
        Self {
            text: String::new(),
            help_ctx: HC_NO_CONTEXT,
            enabled: false,
            shortcut: None,
            kind: MenuItemKind::Separator,
        }
    }

    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    #[must_use]
    pub fn with_hotkey(mut self, label: impl Into<String>, key: KeyEvent) -> Self {
        self.shortcut = Some(MenuShortcut {
            key,
            label: label.into(),
        });
        self
    }

    fn display_text(&self) -> Cow<'_, str> {
        if !self.text.contains('~') {
            return Cow::Borrowed(&self.text);
        }

        Cow::Owned(self.text.chars().filter(|ch| *ch != '~').collect())
    }

    fn mnemonic(&self) -> Option<char> {
        let mut chars = self.text.chars();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                return chars.next().map(|mnemonic| mnemonic.to_ascii_uppercase());
            }
        }
        None
    }

    fn command(&self) -> Option<CommandId> {
        match self.kind {
            MenuItemKind::Command(command) => Some(command),
            MenuItemKind::Separator | MenuItemKind::SubMenu(_) => None,
        }
    }

    fn submenu_items(&self) -> Option<&[MenuItem]> {
        match &self.kind {
            MenuItemKind::Separator | MenuItemKind::Command(_) => None,
            MenuItemKind::SubMenu(items) => Some(items),
        }
    }

    fn is_separator(&self) -> bool {
        matches!(self.kind, MenuItemKind::Separator)
    }

    fn is_enabled(&self) -> bool {
        !self.is_separator() && self.enabled
    }

    fn is_effectively_enabled(&self, is_command_enabled: &dyn Fn(CommandId) -> bool) -> bool {
        self.enabled
            && !self.is_separator()
            && match self.kind {
                MenuItemKind::Separator => false,
                MenuItemKind::SubMenu(_) => true,
                MenuItemKind::Command(command) => is_command_enabled(command),
            }
    }

    fn matches_mnemonic(&self, ch: char) -> bool {
        self.is_enabled()
            && self
                .mnemonic()
                .is_some_and(|mnemonic| mnemonic == ch.to_ascii_uppercase())
    }

    fn matches_hotkey(&self, key: KeyEvent) -> bool {
        self.is_enabled()
            && self
                .shortcut
                .as_ref()
                .is_some_and(|shortcut| shortcut.key == key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuItemKind {
    Separator,
    Command(CommandId),
    SubMenu(Vec<MenuItem>),
}

/// A top-level menu bar.
///
/// The current implementation covers the first retained menu-bar milestone:
/// a selectable top row with help contexts and command activation. Popup menu
/// boxes can later grow out of this model instead of replacing it.
#[derive(Debug, Clone)]
pub struct MenuBar {
    items: Vec<MenuItem>,
    active_index: Option<usize>,
    pressed_index: Option<usize>,
    show_clock: bool,
    normal_style: Themed<Style>,
    selected_style: Themed<Style>,
    disabled_style: Themed<Style>,
    selected_disabled_style: Themed<Style>,
    normal_hotkey_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuBarAction {
    Ignored,
    Handled,
    OpenPopup(usize),
    Command(CommandId),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupAction {
    Ignored,
    Handled,
    Command(CommandId),
    OpenSubMenu(usize),
    NavigateLeft,
    NavigateRight,
    Close,
    CloseAndContinue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupDispatch {
    Consumed(Option<CommandId>),
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EventDispatch {
    Consumed(Option<CommandId>),
    Continue,
}

#[derive(Debug, Clone)]
struct MenuPopup {
    items: Vec<MenuItem>,
    active_index: Option<usize>,
    pressed_index: Option<usize>,
    bounds: Rect,
    normal_style: Themed<Style>,
    selected_style: Themed<Style>,
    disabled_style: Themed<Style>,
    selected_disabled_style: Themed<Style>,
    frame_style: Themed<Style>,
    shadow_style: Themed<Style>,
    glyphs: Themed<MenuPopupGlyphs>,
    normal_hotkey_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
    shadows_enabled: Themed<bool>,
}

#[derive(Debug, Clone, Default)]
struct PopupStack(Vec<MenuPopup>);

impl PopupStack {
    fn is_some(&self) -> bool {
        !self.0.is_empty()
    }

    #[cfg(test)]
    fn is_none(&self) -> bool {
        self.0.is_empty()
    }

    fn as_ref(&self) -> Option<&MenuPopup> {
        self.0.last()
    }

    fn len(&self) -> usize {
        self.0.len()
    }

    fn clear(&mut self) {
        self.0.clear();
    }

    fn pop(&mut self) -> Option<MenuPopup> {
        self.0.pop()
    }

    fn push(&mut self, popup: MenuPopup) {
        self.0.push(popup);
    }

    fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    fn get(&self, index: usize) -> Option<&MenuPopup> {
        self.0.get(index)
    }

    fn get_mut(&mut self, index: usize) -> Option<&mut MenuPopup> {
        self.0.get_mut(index)
    }

    fn iter(&self) -> impl Iterator<Item = &MenuPopup> {
        self.0.iter()
    }

    fn rposition_contains(&self, position: Point) -> Option<usize> {
        self.0.iter().rposition(|popup| popup.contains(position))
    }
}

impl MenuPopup {
    fn new(items: &[MenuItem], bounds: Rect) -> Self {
        let theme = Theme::default();
        let width = popup_width(items);
        let height = items.len() as u16 + 2;
        let popup_bounds = Rect::new(
            bounds.left(),
            bounds.top(),
            width.min(bounds.size.width.max(1)),
            height.min(bounds.size.height.max(1)),
        );

        Self {
            items: items.to_vec(),
            active_index: first_navigable_index(items, &|_| true),
            pressed_index: None,
            bounds: popup_bounds,
            normal_style: Themed::new(theme.menu_popup.normal_style),
            selected_style: Themed::new(theme.menu_popup.selected_style),
            disabled_style: Themed::new(theme.menu_popup.disabled_style),
            selected_disabled_style: Themed::new(theme.menu_popup.selected_disabled_style),
            frame_style: Themed::new(theme.menu_popup.frame_style),
            shadow_style: Themed::new(theme.menu_popup.shadow_style),
            glyphs: Themed::new(theme.menu_popup.glyphs),
            normal_hotkey_style: Themed::new(theme.menu_popup.normal_hotkey_style),
            selected_hotkey_style: Themed::new(theme.menu_popup.selected_hotkey_style),
            shadows_enabled: Themed::new(theme.menu_popup.shadows_enabled),
        }
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.normal_style.apply_theme(theme.menu_popup.normal_style);
        self.selected_style
            .apply_theme(theme.menu_popup.selected_style);
        self.disabled_style
            .apply_theme(theme.menu_popup.disabled_style);
        self.selected_disabled_style
            .apply_theme(theme.menu_popup.selected_disabled_style);
        self.frame_style.apply_theme(theme.menu_popup.frame_style);
        self.shadow_style.apply_theme(theme.menu_popup.shadow_style);
        self.glyphs.apply_theme(theme.menu_popup.glyphs);
        self.normal_hotkey_style
            .apply_theme(theme.menu_popup.normal_hotkey_style);
        self.selected_hotkey_style
            .apply_theme(theme.menu_popup.selected_hotkey_style);
        self.shadows_enabled
            .apply_theme(theme.menu_popup.shadows_enabled);
    }

    fn reposition_below(item_bounds: Rect, root_bounds: Rect, items: &[MenuItem]) -> Self {
        let width = i32::from(popup_width(items));
        let height = items.len() as i32 + 2;
        let mut left = item_bounds.left();
        let mut top = item_bounds.bottom();
        if left + width > root_bounds.right() {
            left = (root_bounds.right() - width).max(root_bounds.left());
        }
        if top + height > root_bounds.bottom() {
            top = (root_bounds.bottom() - height).max(root_bounds.top() + 1);
        }

        Self::new(
            items,
            Rect::new(left, top, width.max(1) as u16, height.max(1) as u16),
        )
    }

    fn reposition_right(item_bounds: Rect, root_bounds: Rect, items: &[MenuItem]) -> Self {
        let width = i32::from(popup_width(items));
        let height = items.len() as i32 + 2;
        // Keep cascading popups visually adjacent but non-overlapping so the
        // parent item continues to own hover tracking right up to its border.
        let mut left = item_bounds.right() + 1;
        let mut top = item_bounds.top();

        if left + width > root_bounds.right() {
            left = (item_bounds.left() - width - 1).max(root_bounds.left());
        }
        if top + height > root_bounds.bottom() {
            top = (root_bounds.bottom() - height).max(root_bounds.top());
        }

        Self::new(
            items,
            Rect::new(left, top, width.max(1) as u16, height.max(1) as u16),
        )
    }

    fn draw(
        &self,
        surface: &mut Surface,
        surface_origin: Point,
        clip: Rect,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        if self.shadows_enabled.resolve() {
            self.draw_shadow(surface, surface_origin, clip);
        }

        let Some(bounds) = self.bounds.intersect(clip) else {
            return;
        };
        let frame_style = self.frame_style.resolve();
        let glyphs = self.glyphs.resolve();

        let outer_left = self.bounds.left();
        let outer_right = self.bounds.right() - 1;
        let left = outer_left + 1;
        let right = outer_right - 1;
        let top = self.bounds.top();
        let bottom = self.bounds.bottom() - 1;

        for y in top..=bottom {
            let _ = surface.write_cell(
                Point::new(outer_left, y),
                Cell::new(" ", frame_style),
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(outer_right, y),
                Cell::new(" ", frame_style),
                surface_origin,
                bounds,
            );
        }

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), frame_style),
            surface_origin,
            bounds,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), frame_style),
            surface_origin,
            bounds,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), frame_style),
            surface_origin,
            bounds,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), frame_style),
            surface_origin,
            bounds,
        );

        for x in (left + 1)..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                bounds,
            );
        }
        for y in (top + 1)..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                bounds,
            );
        }

        for (index, item) in self.items.iter().enumerate() {
            let row_y = top + 1 + index as i32;
            if item.is_separator() {
                let _ = surface.write_cell(
                    Point::new(left, row_y),
                    Cell::new(glyphs.separator_left.to_string(), frame_style),
                    surface_origin,
                    bounds,
                );
                for x in (left + 1)..right {
                    let _ = surface.write_cell(
                        Point::new(x, row_y),
                        Cell::new(glyphs.separator_horizontal.to_string(), frame_style),
                        surface_origin,
                        bounds,
                    );
                }
                let _ = surface.write_cell(
                    Point::new(right, row_y),
                    Cell::new(glyphs.separator_right.to_string(), frame_style),
                    surface_origin,
                    bounds,
                );
                continue;
            }

            let item_enabled = item.is_effectively_enabled(&is_command_enabled);
            let style = self.item_style(index, item, &is_command_enabled);
            let hotkey_style = if self.active_index == Some(index) && item_enabled {
                self.selected_hotkey_style.resolve()
            } else if item_enabled {
                self.normal_hotkey_style.resolve()
            } else {
                style
            };
            for x in (left + 1)..right {
                let _ = surface.write_cell(
                    Point::new(x, row_y),
                    Cell::new(" ", style),
                    surface_origin,
                    bounds,
                );
            }

            let content_x = left + 1;
            let text = format!(" {} ", item.display_text());
            let _ = surface.write_cell(
                Point::new(content_x, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            draw_menu_text(
                surface,
                Point::new(content_x + 1, row_y),
                &item.text,
                style,
                hotkey_style,
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(content_x + text.chars().count() as i32 - 1, row_y),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );

            if let Some(shortcut) = &item.shortcut {
                let shortcut_x = outer_right - shortcut.label.chars().count() as i32 - 2;
                if shortcut_x > content_x {
                    surface.write_text(
                        Point::new(shortcut_x, row_y),
                        &shortcut.label,
                        style,
                        surface_origin,
                        bounds,
                    );
                }
            }

            if item.submenu_items().is_some() {
                let _ = surface.write_cell(
                    Point::new(outer_right - 3, row_y),
                    Cell::new(glyphs.submenu_marker.to_string(), style),
                    surface_origin,
                    bounds,
                );
            }
        }
    }

    fn draw_shadow(&self, surface: &mut Surface, surface_origin: Point, clip: Rect) {
        // Popup menus should use the same shadow geometry as dialogs/windows,
        // so their lower edge lands two cells to the right and one row below.
        let bounds = self.bounds;
        let shadow_style = self.shadow_style.resolve();

        for y in (bounds.top() + SHADOW_OFFSET_Y)..(bounds.bottom() + SHADOW_OFFSET_Y) {
            for x in bounds.right()..(bounds.right() + SHADOW_OFFSET_X) {
                write_shadow_overlay(
                    surface,
                    Point::new(x, y),
                    shadow_style,
                    surface_origin,
                    clip,
                );
            }
        }

        for x in (bounds.left() + SHADOW_OFFSET_X)..(bounds.right() + SHADOW_OFFSET_X) {
            write_shadow_overlay(
                surface,
                Point::new(x, bounds.bottom()),
                shadow_style,
                surface_origin,
                clip,
            );
        }
    }

    fn help_ctx(&self) -> Option<HelpContext> {
        self.active_index
            .and_then(|index| self.items.get(index))
            .map(|item| item.help_ctx)
    }

    fn contains(&self, position: Point) -> bool {
        self.bounds.contains(position)
    }

    fn handle_key_event(
        &mut self,
        key: KeyEvent,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> PopupAction {
        if let Some(command) = find_hotkey_in_items(&self.items, key, &is_command_enabled) {
            return PopupAction::Command(command);
        }

        match key.code {
            KeyCode::Up => {
                self.move_active(-1, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::Down => {
                self.move_active(1, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::Home => {
                self.active_index = first_navigable_index(&self.items, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::End => {
                self.active_index = last_navigable_index(&self.items, &is_command_enabled);
                PopupAction::Handled
            }
            KeyCode::Enter => self.current_action(&is_command_enabled),
            KeyCode::Left => PopupAction::NavigateLeft,
            KeyCode::Right => PopupAction::NavigateRight,
            KeyCode::Escape => PopupAction::Close,
            KeyCode::Char(ch) => {
                if let Some(index) = self.items.iter().position(|item| item.matches_mnemonic(ch)) {
                    self.active_index = Some(index);
                    self.current_action(&is_command_enabled)
                } else {
                    PopupAction::Ignored
                }
            }
            _ => PopupAction::Ignored,
        }
    }

    fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> PopupAction {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                if !self.contains(position) {
                    return PopupAction::CloseAndContinue;
                }
                if let Some(index) = self.mouse_hover_index(position, &is_command_enabled) {
                    self.active_index = Some(index);
                }
                self.pressed_index = self.active_index;
                PopupAction::Handled
            }
            MouseEvent::Move { position } => {
                if self.contains(position) {
                    let Some(index) = self.mouse_hover_index(position, &is_command_enabled) else {
                        if let Some(active_index) = self.active_submenu_index() {
                            if self.row_index_at(position) == Some(active_index) {
                                return PopupAction::OpenSubMenu(active_index);
                            }
                        }
                        return PopupAction::Handled;
                    };
                    if self.active_index == Some(index) {
                        return if self.items[index].submenu_items().is_some() {
                            PopupAction::OpenSubMenu(index)
                        } else {
                            PopupAction::Handled
                        };
                    }
                    self.active_index = Some(index);
                    if self.pressed_index.is_some() {
                        self.pressed_index = self.active_index;
                    }

                    if let Some(index) = self.active_submenu_index() {
                        PopupAction::OpenSubMenu(index)
                    } else {
                        PopupAction::Handled
                    }
                } else {
                    if self.pressed_index.is_some() {
                        PopupAction::Handled
                    } else {
                        PopupAction::Ignored
                    }
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if !self.contains(position) {
                    self.pressed_index = None;
                    return PopupAction::CloseAndContinue;
                }
                let released = self.mouse_hover_index(position, &is_command_enabled);
                let pressed = self.pressed_index.take();
                self.active_index = released.or(self.active_index);
                if pressed == released {
                    return self.current_action(&is_command_enabled);
                }
                PopupAction::Handled
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => PopupAction::Ignored,
        }
    }

    fn current_action(&self, is_command_enabled: &dyn Fn(CommandId) -> bool) -> PopupAction {
        let Some(index) = self.active_index else {
            return PopupAction::Ignored;
        };
        let Some(item) = self.items.get(index) else {
            return PopupAction::Ignored;
        };
        if !item.is_effectively_enabled(&is_command_enabled) {
            return PopupAction::Handled;
        }
        if item.submenu_items().is_some() {
            PopupAction::OpenSubMenu(index)
        } else if let Some(command) = item.command() {
            PopupAction::Command(command)
        } else {
            PopupAction::Ignored
        }
    }

    fn item_index_at(&self, position: Point) -> Option<usize> {
        if !self.contains(position) {
            return None;
        }
        if position.x < self.bounds.left() + 2 || position.x >= self.bounds.right() - 2 {
            return None;
        }
        let row = position.y - self.bounds.top() - 1;
        if row < 0 {
            return None;
        }
        let index = row as usize;
        self.items.get(index).map(|_| index)
    }

    fn row_index_at(&self, position: Point) -> Option<usize> {
        if !self.contains(position) {
            return None;
        }
        let row = position.y - self.bounds.top() - 1;
        if row < 0 {
            return None;
        }
        let index = row as usize;
        self.items.get(index).map(|_| index)
    }

    fn mouse_hover_index(
        &self,
        position: Point,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Option<usize> {
        let index = self.item_index_at(position)?;
        let item = &self.items[index];
        (!item.is_separator() && item.is_effectively_enabled(&is_command_enabled)).then_some(index)
    }

    fn move_active(&mut self, delta: i32, is_command_enabled: &dyn Fn(CommandId) -> bool) {
        let selectable = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                item.is_effectively_enabled(&is_command_enabled)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        if selectable.is_empty() {
            self.active_index = None;
            return;
        }
        let current_slot = self
            .active_index
            .and_then(|current| selectable.iter().position(|index| *index == current))
            .unwrap_or(0) as i32;
        let next_slot = (current_slot + delta).rem_euclid(selectable.len() as i32) as usize;
        self.active_index = Some(selectable[next_slot]);
    }

    fn item_style(
        &self,
        index: usize,
        item: &MenuItem,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Style {
        match (
            self.active_index == Some(index),
            item.is_effectively_enabled(&is_command_enabled),
        ) {
            (true, true) => self.selected_style.resolve(),
            (false, true) => self.normal_style.resolve(),
            (true, false) => self.selected_disabled_style.resolve(),
            (false, false) => self.disabled_style.resolve(),
        }
    }

    fn item_bounds(&self, index: usize) -> Option<Rect> {
        self.items.get(index)?;
        let row_y = self.bounds.top() + 1 + index as i32;
        Some(Rect::new(
            self.bounds.left() + 2,
            row_y,
            self.bounds.size.width.saturating_sub(4),
            1,
        ))
    }

    fn active_submenu_index(&self) -> Option<usize> {
        let index = self.active_index?;
        self.items
            .get(index)
            .and_then(MenuItem::submenu_items)
            .map(|_| index)
    }
}

impl MenuBar {
    #[must_use]
    pub fn new(items: Vec<MenuItem>) -> Self {
        let theme = Theme::default();
        Self {
            items,
            active_index: None,
            pressed_index: None,
            show_clock: false,
            normal_style: Themed::new(theme.menu_bar.normal_style),
            selected_style: Themed::new(theme.menu_bar.selected_style),
            disabled_style: Themed::new(theme.menu_bar.disabled_style),
            selected_disabled_style: Themed::new(theme.menu_bar.selected_disabled_style),
            normal_hotkey_style: Themed::new(theme.menu_bar.normal_hotkey_style),
            selected_hotkey_style: Themed::new(theme.menu_bar.selected_hotkey_style),
        }
    }

    #[must_use]
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    #[must_use]
    pub const fn show_clock(&self) -> bool {
        self.show_clock
    }

    #[must_use]
    pub const fn with_show_clock(mut self, show_clock: bool) -> Self {
        self.show_clock = show_clock;
        self
    }

    fn item(&self, index: usize) -> Option<&MenuItem> {
        self.items.get(index)
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.normal_style.apply_theme(theme.menu_bar.normal_style);
        self.selected_style
            .apply_theme(theme.menu_bar.selected_style);
        self.disabled_style
            .apply_theme(theme.menu_bar.disabled_style);
        self.selected_disabled_style
            .apply_theme(theme.menu_bar.selected_disabled_style);
        self.normal_hotkey_style
            .apply_theme(theme.menu_bar.normal_hotkey_style);
        self.selected_hotkey_style
            .apply_theme(theme.menu_bar.selected_hotkey_style);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        surface_origin: Point,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) {
        if bounds.size.height == 0 {
            return;
        }
        let normal_style = self.normal_style.resolve();
        let selected_style = self.selected_style.resolve();
        let disabled_style = self.disabled_style.resolve();
        let selected_disabled_style = self.selected_disabled_style.resolve();

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, bounds.top()),
                Cell::new(" ", normal_style),
                surface_origin,
                bounds,
            );
        }

        let mut x = bounds.left();
        for (index, item) in self.items.iter().enumerate() {
            let item_enabled = item.is_effectively_enabled(&is_command_enabled);
            let (style, hotkey_style) = match (self.active_index == Some(index), item_enabled) {
                (true, true) => (selected_style, self.selected_hotkey_style.resolve()),
                (false, true) => (normal_style, self.normal_hotkey_style.resolve()),
                (true, false) => (selected_disabled_style, selected_disabled_style),
                (false, false) => (disabled_style, disabled_style),
            };
            let text = format!(" {} ", item.display_text());
            let _ = surface.write_cell(
                Point::new(x, bounds.top()),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            draw_menu_text(
                surface,
                Point::new(x + 1, bounds.top()),
                &item.text,
                style,
                hotkey_style,
                surface_origin,
                bounds,
            );
            let _ = surface.write_cell(
                Point::new(x + text.chars().count() as i32 - 1, bounds.top()),
                Cell::new(" ", style),
                surface_origin,
                bounds,
            );
            x += text.chars().count() as i32;
        }

        if self.show_clock {
            let clock = current_local_time_string();
            let clock_width = clock.chars().count() as i32;
            let clock_x = bounds.right() - clock_width - 1;
            if clock_x >= x && clock_x >= bounds.left() {
                surface.write_text(
                    Point::new(clock_x, bounds.top()),
                    &clock,
                    normal_style,
                    surface_origin,
                    bounds,
                );
            }
        }
    }

    fn handle_key_event(
        &mut self,
        key: KeyEvent,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> MenuBarAction {
        if key.code == KeyCode::Function(10) && key.modifiers == crate::core::Modifiers::default() {
            let Some(first_enabled) = first_enabled_item_index(&self.items, &is_command_enabled)
            else {
                return MenuBarAction::Ignored;
            };
            self.active_index = Some(self.active_index.unwrap_or(first_enabled));
            self.pressed_index = None;
            return MenuBarAction::Handled;
        }

        if let Some(command) = find_hotkey_in_items(&self.items, key, &is_command_enabled) {
            return MenuBarAction::Command(command);
        }

        if key.modifiers.alt {
            if let Some(index) = self.items.iter().position(|item| match key.code {
                KeyCode::Char(ch) => item.matches_mnemonic(ch),
                _ => false,
            }) {
                self.active_index = Some(index);
                return self.item_action(index, &is_command_enabled);
            }
        }

        if !self.is_active() {
            return MenuBarAction::Ignored;
        }

        match key.code {
            KeyCode::Char(ch) => {
                if let Some(index) = self.items.iter().position(|item| item.matches_mnemonic(ch)) {
                    self.active_index = Some(index);
                    self.item_action(index, &is_command_enabled)
                } else {
                    MenuBarAction::Handled
                }
            }
            KeyCode::Left => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.activate_relative(-1, &is_command_enabled);
                MenuBarAction::Handled
            }
            KeyCode::Right => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.activate_relative(1, &is_command_enabled);
                MenuBarAction::Handled
            }
            KeyCode::Home => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.active_index = Some(0);
                MenuBarAction::Handled
            }
            KeyCode::End => {
                if self.items.is_empty() {
                    return MenuBarAction::Ignored;
                }
                self.active_index = Some(self.items.len() - 1);
                MenuBarAction::Handled
            }
            KeyCode::Enter | KeyCode::Down => {
                let Some(active) = self.active_index else {
                    return MenuBarAction::Ignored;
                };
                self.item_action(active, &is_command_enabled)
            }
            KeyCode::Escape => {
                if self.active_index.take().is_some() {
                    self.pressed_index = None;
                    MenuBarAction::Close
                } else {
                    MenuBarAction::Ignored
                }
            }
            _ => MenuBarAction::Handled,
        }
    }

    fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> MenuBarAction {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.active_index = self.mouse_hover_index(position, bounds, &is_command_enabled);
                self.pressed_index = self.active_index;
                if let Some(index) = self.active_index {
                    if self.item(index).and_then(MenuItem::submenu_items).is_some() {
                        MenuBarAction::OpenPopup(index)
                    } else {
                        MenuBarAction::Handled
                    }
                } else {
                    MenuBarAction::Ignored
                }
            }
            MouseEvent::Move { position } => {
                if self.pressed_index.is_none() && self.active_index.is_none() {
                    return MenuBarAction::Ignored;
                }

                let hovered = self.mouse_hover_index(position, bounds, &is_command_enabled);
                self.pressed_index = hovered;

                let Some(index) = hovered else {
                    return MenuBarAction::Handled;
                };

                if self.active_index == Some(index) {
                    return MenuBarAction::Handled;
                }

                self.active_index = Some(index);
                if self.item(index).and_then(MenuItem::submenu_items).is_some() {
                    MenuBarAction::OpenPopup(index)
                } else {
                    MenuBarAction::Handled
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let released = self.mouse_hover_index(position, bounds, &is_command_enabled);
                let pressed = self.pressed_index.take();
                self.active_index = released.or(self.active_index);
                if let Some(index) = pressed.filter(|index| Some(*index) == released) {
                    return self.item_action(index, &is_command_enabled);
                }
                MenuBarAction::Handled
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => MenuBarAction::Ignored,
        }
    }

    fn active_help_ctx(&self) -> Option<HelpContext> {
        self.active_index
            .and_then(|index| self.items.get(index))
            .map(|item| item.help_ctx)
    }

    fn is_active(&self) -> bool {
        self.active_index.is_some()
    }

    fn deactivate(&mut self) {
        self.active_index = None;
        self.pressed_index = None;
    }

    fn item_index_at(&self, position: Point, bounds: Rect) -> Option<usize> {
        if !bounds.contains(position) {
            return None;
        }

        let mut x = bounds.left();
        for (index, item) in self.items.iter().enumerate() {
            let width = format!(" {} ", item.display_text()).chars().count() as i32;
            if position.x >= x && position.x < x + width {
                return Some(index);
            }
            x += width;
        }

        None
    }

    fn mouse_hover_index(
        &self,
        position: Point,
        bounds: Rect,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> Option<usize> {
        let index = self.item_index_at(position, bounds)?;
        self.items[index]
            .is_effectively_enabled(&is_command_enabled)
            .then_some(index)
    }

    fn activate_relative(&mut self, delta: i32, is_command_enabled: &dyn Fn(CommandId) -> bool) {
        let selectable = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                item.is_effectively_enabled(&is_command_enabled)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        if selectable.is_empty() {
            self.active_index = None;
            return;
        }

        let current_slot = self
            .active_index
            .and_then(|current| selectable.iter().position(|index| *index == current))
            .unwrap_or(0) as i32;
        let next_slot = (current_slot + delta).rem_euclid(selectable.len() as i32) as usize;
        self.active_index = Some(selectable[next_slot]);
    }

    fn item_bounds(&self, index: usize, bounds: Rect) -> Option<Rect> {
        let mut x = bounds.left();
        for (current, item) in self.items.iter().enumerate() {
            let width = format!(" {} ", item.display_text()).chars().count() as i32;
            if current == index {
                return Some(Rect::new(x, bounds.top(), width as u16, 1));
            }
            x += width;
        }
        None
    }

    fn item_action(
        &self,
        index: usize,
        is_command_enabled: &dyn Fn(CommandId) -> bool,
    ) -> MenuBarAction {
        let Some(item) = self.item(index) else {
            return MenuBarAction::Ignored;
        };
        if !item.is_effectively_enabled(&is_command_enabled) {
            return MenuBarAction::Handled;
        }
        if item.submenu_items().is_some() {
            MenuBarAction::OpenPopup(index)
        } else if let Some(command) = item.command() {
            MenuBarAction::Command(command)
        } else {
            MenuBarAction::Ignored
        }
    }
}

fn popup_width(items: &[MenuItem]) -> u16 {
    let width = items
        .iter()
        .map(|item| {
            if item.is_separator() {
                0
            } else {
                // Free Vision sizes popup menus from the textual item payload
                // first, then adds a fixed chrome margin around it. For
                // command items with a visible shortcut parameter that payload
                // is `" " + Name + " - " + Param`, not just the left label.
                let mut content_width = item.display_text().chars().count() + 2;
                if let Some(shortcut) = &item.shortcut {
                    content_width += shortcut.label.chars().count() + 3;
                }
                content_width
            }
        })
        .max()
        .unwrap_or(0)
        + 5;
    width as u16
}

fn first_navigable_index(
    items: &[MenuItem],
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<usize> {
    items
        .iter()
        .position(|item| item.is_effectively_enabled(&is_command_enabled))
}

fn last_navigable_index(
    items: &[MenuItem],
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<usize> {
    items
        .iter()
        .rposition(|item| item.is_effectively_enabled(&is_command_enabled))
}

fn find_hotkey_in_items(
    items: &[MenuItem],
    key: KeyEvent,
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<CommandId> {
    for item in items {
        if item.matches_hotkey(key) && item.is_effectively_enabled(&is_command_enabled) {
            return item.command();
        }
        if let Some(children) = item.submenu_items() {
            if let Some(command) = find_hotkey_in_items(children, key, &is_command_enabled) {
                return Some(command);
            }
        }
    }

    None
}

fn first_enabled_item_index(
    items: &[MenuItem],
    is_command_enabled: &dyn Fn(CommandId) -> bool,
) -> Option<usize> {
    items
        .iter()
        .position(|item| item.is_effectively_enabled(&is_command_enabled))
}

fn draw_menu_text(
    surface: &mut Surface,
    position: Point,
    raw_text: &str,
    base_style: Style,
    hotkey_style: Style,
    surface_origin: Point,
    clip: Rect,
) {
    let mut x = position.x;
    let mut highlighted = false;
    for ch in raw_text.chars() {
        if ch == '~' {
            highlighted = !highlighted;
            continue;
        }

        let _ = surface.write_cell(
            Point::new(x, position.y),
            Cell::new(
                ch.to_string(),
                if highlighted {
                    hotkey_style
                } else {
                    base_style
                },
            ),
            surface_origin,
            clip,
        );
        x += 1;
    }
}

fn marked_text_width(raw_text: &str) -> usize {
    raw_text.chars().filter(|ch| *ch != '~').count()
}

fn text_mnemonic(raw_text: &str) -> Option<char> {
    let mut chars = raw_text.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            return chars.next().map(|mnemonic| mnemonic.to_ascii_uppercase());
        }
    }

    None
}

fn clamp_window_origin(window_bounds: Rect, desktop_bounds: Rect) -> Point {
    if desktop_bounds.size.is_empty() {
        return window_bounds.origin;
    }

    // Keep at least part of the frame reachable after a terminal resize.
    // For ordinary windows we do not recentre or resize them automatically,
    // but we also do not allow them to drift completely outside the desktop.
    let min_x = desktop_bounds.left() - window_bounds.size.width as i32 + 1;
    let max_x = desktop_bounds.right() - 1;
    let min_y = desktop_bounds.top();
    let max_y = desktop_bounds.bottom() - 1;

    Point::new(
        window_bounds.origin.x.clamp(min_x, max_x),
        window_bounds.origin.y.clamp(min_y, max_y),
    )
}

fn clamp_dialog_origin(dialog_bounds: Rect, desktop_bounds: Rect) -> Point {
    if desktop_bounds.size.is_empty() {
        return dialog_bounds.origin;
    }

    // Dialogs are not meant to disappear partly off-screen. Unlike ordinary
    // windows, they stay fully inside the desktop so the title bar remains
    // consistently reachable while moving them with mouse or keyboard.
    let min_x = desktop_bounds.left();
    let max_x = desktop_bounds.right() - dialog_bounds.size.width as i32;
    let min_y = desktop_bounds.top();
    let max_y = desktop_bounds.bottom() - dialog_bounds.size.height as i32;

    Point::new(
        dialog_bounds.origin.x.clamp(min_x, max_x.max(min_x)),
        dialog_bounds.origin.y.clamp(min_y, max_y.max(min_y)),
    )
}

/// The current retained widget tree.
///
/// This starts as an enum because it keeps the first rendering path simple
/// while we are still learning what abstraction the runtime really wants.
#[derive(Debug, Clone)]
pub enum WidgetNode {
    Window(Window),
    Dialog(Dialog),
    Tab(Tab),
    Editor(Editor),
    FileEditor(FileEditor),
    EditWindow(EditWindow),
    FileDialog(FileDialog),
    ChDirDialog(ChDirDialog),
    Scroller(Scroller),
    StaticText(StaticText),
    FileInfoPane(FileInfoPane),
    StatusText(StatusText),
    ClockView(ClockView),
    Label(Label),
    History(History),
    BrowseInputLine(BrowseInputLine),
    BrowseButton(BrowseButton),
    DropDown(DropDown),
    ProgressBar(ProgressBar),
    Gauge(Gauge),
    PercentGauge(PercentGauge),
    BarGauge(BarGauge),
    ArrowGauge(ArrowGauge),
    SpinnerGauge(SpinnerGauge),
    InputLine(InputLine),
    ModalInputLine(ModalInputLine),
    ListBox(ListBox),
    EditListBox(EditListBox),
    TreeView(TreeView),
    CommandRadioButtons(CommandRadioButtons),
    CommandCheckBoxes(CommandCheckBoxes),
    CommandIcon(CommandIcon),
    RadioButtons(RadioButtons),
    CheckBoxes(CheckBoxes),
    MultiCheckBoxes(MultiCheckBoxes),
    Button(Button),
}

impl WidgetNode {
    #[must_use]
    pub const fn id(&self) -> WidgetId {
        match self {
            Self::Window(window) => window.id(),
            Self::Dialog(dialog) => dialog.id(),
            Self::Tab(tab) => tab.id(),
            Self::Editor(editor) => editor.id(),
            Self::FileEditor(file_editor) => file_editor.id(),
            Self::EditWindow(edit_window) => edit_window.id(),
            Self::FileDialog(file_dialog) => file_dialog.id(),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.id(),
            Self::Scroller(scroller) => scroller.id(),
            Self::StaticText(text) => text.id(),
            Self::FileInfoPane(pane) => pane.id(),
            Self::StatusText(text) => text.id(),
            Self::ClockView(clock) => clock.id(),
            Self::Label(label) => label.id(),
            Self::History(history) => history.id(),
            Self::BrowseInputLine(input_line) => input_line.id(),
            Self::BrowseButton(button) => button.id(),
            Self::DropDown(drop_down) => drop_down.id(),
            Self::ProgressBar(progress_bar) => progress_bar.id(),
            Self::Gauge(gauge) => gauge.id(),
            Self::PercentGauge(gauge) => gauge.id(),
            Self::BarGauge(gauge) => gauge.id(),
            Self::ArrowGauge(gauge) => gauge.id(),
            Self::SpinnerGauge(gauge) => gauge.id(),
            Self::InputLine(input_line) => input_line.id(),
            Self::ModalInputLine(input_line) => input_line.id(),
            Self::ListBox(list_box) => list_box.id(),
            Self::EditListBox(edit_list_box) => edit_list_box.id(),
            Self::TreeView(outline) => outline.id(),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.id(),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.id(),
            Self::CommandIcon(icon) => icon.id(),
            Self::RadioButtons(radio_buttons) => radio_buttons.id(),
            Self::CheckBoxes(check_boxes) => check_boxes.id(),
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes.id(),
            Self::Button(button) => button.id(),
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        match self {
            Self::Window(window) => window.bounds(),
            Self::Dialog(dialog) => dialog.bounds(),
            Self::Tab(tab) => tab.bounds(),
            Self::Editor(editor) => editor.bounds(),
            Self::FileEditor(file_editor) => file_editor.bounds(),
            Self::EditWindow(edit_window) => edit_window.bounds(),
            Self::FileDialog(file_dialog) => file_dialog.bounds(),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.bounds(),
            Self::Scroller(scroller) => scroller.bounds(),
            Self::StaticText(text) => text.bounds(),
            Self::FileInfoPane(pane) => pane.bounds(),
            Self::StatusText(text) => text.bounds(),
            Self::ClockView(clock) => clock.bounds(),
            Self::Label(label) => label.bounds(),
            Self::History(history) => history.bounds(),
            Self::BrowseInputLine(input_line) => input_line.bounds(),
            Self::BrowseButton(button) => button.bounds(),
            Self::DropDown(drop_down) => drop_down.bounds(),
            Self::ProgressBar(progress_bar) => progress_bar.bounds(),
            Self::Gauge(gauge) => gauge.bounds(),
            Self::PercentGauge(gauge) => gauge.bounds(),
            Self::BarGauge(gauge) => gauge.bounds(),
            Self::ArrowGauge(gauge) => gauge.bounds(),
            Self::SpinnerGauge(gauge) => gauge.bounds(),
            Self::InputLine(input_line) => input_line.bounds(),
            Self::ModalInputLine(input_line) => input_line.bounds(),
            Self::ListBox(list_box) => list_box.bounds(),
            Self::EditListBox(edit_list_box) => edit_list_box.bounds(),
            Self::TreeView(outline) => outline.bounds(),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.bounds(),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.bounds(),
            Self::CommandIcon(icon) => icon.bounds(),
            Self::RadioButtons(radio_buttons) => radio_buttons.bounds(),
            Self::CheckBoxes(check_boxes) => check_boxes.bounds(),
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes.bounds(),
            Self::Button(button) => button.bounds(),
        }
    }

    fn apply_root_resize(&mut self, desktop_bounds: Rect) {
        match self {
            Self::Window(window) => window.keep_grabbable_within(desktop_bounds),
            Self::Dialog(dialog) => dialog.recenter_within(desktop_bounds),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => {}
            Self::EditWindow(edit_window) => edit_window.keep_grabbable_within(desktop_bounds),
            Self::FileDialog(file_dialog) => file_dialog.recenter_within(desktop_bounds),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.recenter_within(desktop_bounds),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => {}
        }
    }

    fn update_desktop_bounds(&mut self, desktop_bounds: Rect) {
        match self {
            Self::Window(window) => window.set_desktop_bounds(desktop_bounds),
            Self::Dialog(dialog) => dialog.window.set_desktop_bounds(desktop_bounds),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => {}
            Self::EditWindow(edit_window) => edit_window.set_desktop_bounds(desktop_bounds),
            Self::FileDialog(file_dialog) => file_dialog.window.set_desktop_bounds(desktop_bounds),
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.window.set_desktop_bounds(desktop_bounds)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => {}
        }
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.apply_theme_in_context(theme, ControlThemeContext::Desktop);
    }

    fn apply_theme_in_context(&mut self, theme: &Theme, context: ControlThemeContext) {
        match self {
            Self::Window(window) => window.apply_theme(theme),
            Self::Dialog(dialog) => dialog.apply_theme(theme),
            Self::Tab(tab) => tab.apply_theme(theme, context),
            Self::Editor(editor) => editor.apply_theme(theme, theme.control_themes(context)),
            Self::FileEditor(file_editor) => {
                file_editor.apply_theme(theme, theme.control_themes(context))
            }
            Self::EditWindow(edit_window) => edit_window.apply_theme(theme),
            Self::FileDialog(file_dialog) => file_dialog.apply_theme(theme),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.apply_theme(theme),
            Self::Scroller(scroller) => scroller.apply_control_theme(theme.control_themes(context)),
            Self::StaticText(text) => text.apply_control_theme(theme.control_themes(context)),
            Self::FileInfoPane(pane) => pane.apply_theme(theme.control_themes(context)),
            Self::StatusText(text) => text.apply_control_theme(theme.control_themes(context)),
            Self::ClockView(clock) => clock.apply_control_theme(theme.control_themes(context)),
            Self::Label(label) => label.apply_control_theme(theme.control_themes(context)),
            Self::History(history) => history.apply_control_theme(theme.control_themes(context)),
            Self::BrowseInputLine(input_line) => {
                input_line.apply_control_theme(theme.control_themes(context))
            }
            Self::BrowseButton(button) => button.apply_control_theme(theme.control_themes(context)),
            Self::DropDown(drop_down) => {
                drop_down.apply_control_theme(theme.control_themes(context))
            }
            Self::ProgressBar(progress_bar) => {
                progress_bar.apply_control_theme(theme.control_themes(context))
            }
            Self::Gauge(gauge) => gauge.apply_control_theme(theme.control_themes(context)),
            Self::PercentGauge(gauge) => gauge.apply_control_theme(theme.control_themes(context)),
            Self::BarGauge(gauge) => gauge.apply_control_theme(theme.control_themes(context)),
            Self::ArrowGauge(gauge) => gauge.apply_control_theme(theme.control_themes(context)),
            Self::SpinnerGauge(gauge) => gauge.apply_control_theme(theme.control_themes(context)),
            Self::InputLine(input_line) => {
                input_line.apply_control_theme(theme.control_themes(context))
            }
            Self::ModalInputLine(input_line) => {
                input_line.apply_control_theme(theme.control_themes(context))
            }
            Self::ListBox(list_box) => list_box.apply_theme(theme, theme.control_themes(context)),
            Self::EditListBox(edit_list_box) => {
                edit_list_box.apply_theme(theme, theme.control_themes(context))
            }
            Self::TreeView(outline) => outline.apply_theme(theme, theme.control_themes(context)),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.apply_control_theme(theme.control_themes(context))
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.apply_control_theme(theme.control_themes(context))
            }
            Self::CommandIcon(icon) => icon.apply_control_theme(theme.control_themes(context)),
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.apply_control_theme(theme.control_themes(context))
            }
            Self::CheckBoxes(check_boxes) => {
                check_boxes.apply_control_theme(theme.control_themes(context))
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.apply_control_theme(theme.control_themes(context))
            }
            Self::Button(button) => button.apply_control_theme(theme.control_themes(context)),
        }
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        match self {
            Self::Window(window) => {
                window.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Dialog(dialog) => {
                dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Tab(tab) => {
                tab.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Editor(editor) => {
                editor.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::FileEditor(file_editor) => {
                file_editor.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::EditWindow(edit_window) => {
                edit_window.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Scroller(scroller) => {
                scroller.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::StaticText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::FileInfoPane(pane) => {
                pane.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::StatusText(text) => {
                text.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::ClockView(clock) => {
                clock.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::Label(label) => label.draw(surface, parent_origin, clip, surface_origin, focused),
            Self::History(history) => {
                history.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::BrowseInputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::BrowseButton(button) => {
                button.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::DropDown(drop_down) => {
                drop_down.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ProgressBar(progress_bar) => {
                progress_bar.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::Gauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::PercentGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::BarGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::ArrowGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::SpinnerGauge(gauge) => gauge.draw(surface, parent_origin, clip, surface_origin),
            Self::InputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ModalInputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::ListBox(list_box) => {
                list_box.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::EditListBox(edit_list_box) => {
                edit_list_box.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::TreeView(outline) => {
                outline.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CommandIcon(icon) => {
                icon.draw(surface, parent_origin, clip, surface_origin);
            }
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::CheckBoxes(check_boxes) => {
                check_boxes.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.draw(surface, parent_origin, clip, surface_origin, focused);
            }
            Self::Button(button) => {
                button.draw(surface, parent_origin, clip, surface_origin, focused);
            }
        }
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        match self {
            Self::Window(window) => window.collect_focusable_ids(ids),
            Self::Dialog(dialog) => dialog.collect_focusable_ids(ids),
            Self::Tab(tab) => tab.collect_focusable_ids(ids),
            Self::Editor(editor) => ids.push(editor.id()),
            Self::FileEditor(file_editor) => ids.push(file_editor.id()),
            Self::EditWindow(edit_window) => edit_window.collect_focusable_ids(ids),
            Self::FileDialog(file_dialog) => file_dialog.collect_focusable_ids(ids),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.collect_focusable_ids(ids),
            Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => {}
            Self::DropDown(drop_down) => ids.push(drop_down.id()),
            Self::Scroller(scroller) => ids.push(scroller.id()),
            Self::InputLine(input_line) => ids.push(input_line.id()),
            Self::BrowseInputLine(input_line) => ids.push(input_line.id()),
            Self::ModalInputLine(input_line) => ids.push(input_line.id()),
            Self::ListBox(list_box) => {
                if list_box.is_focusable() {
                    ids.push(list_box.id());
                }
            }
            Self::EditListBox(edit_list_box) => {
                if edit_list_box.is_focusable() {
                    ids.push(edit_list_box.id());
                }
            }
            Self::TreeView(outline) => {
                if outline.is_focusable() {
                    ids.push(outline.id());
                }
            }
            Self::CommandRadioButtons(radio_buttons) => {
                if radio_buttons.is_focusable() {
                    ids.push(radio_buttons.id());
                }
            }
            Self::CommandCheckBoxes(check_boxes) => {
                if check_boxes.is_focusable() {
                    ids.push(check_boxes.id());
                }
            }
            Self::CommandIcon(_) => {}
            Self::RadioButtons(radio_buttons) => {
                if radio_buttons.is_focusable() {
                    ids.push(radio_buttons.id());
                }
            }
            Self::CheckBoxes(check_boxes) => {
                if check_boxes.is_focusable() {
                    ids.push(check_boxes.id());
                }
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                if multi_check_boxes.is_focusable() {
                    ids.push(multi_check_boxes.id());
                }
            }
            Self::BrowseButton(button) => ids.push(button.id()),
            Self::Button(button) => ids.push(button.id()),
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        match self {
            Self::Window(window) => window.route_event_to(target, event),
            Self::Dialog(dialog) => dialog.route_event_to(target, event),
            Self::Tab(tab) => tab.route_event_to(target, event),
            Self::Editor(editor) => editor.route_event_to(target, event),
            Self::FileEditor(file_editor) => file_editor.route_event_to(target, event),
            Self::EditWindow(edit_window) => edit_window.route_event_to(target, event),
            Self::FileDialog(file_dialog) => file_dialog.route_event_to(target, event),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.route_event_to(target, event),
            Self::Scroller(scroller) => scroller.route_event_to(target, event),
            Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => EventResult::ignored(),
            Self::History(history) => history.route_event_to(target, event),
            Self::BrowseInputLine(input_line) => input_line.route_event_to(target, event),
            Self::BrowseButton(button) => button.route_event_to(target, event),
            Self::DropDown(drop_down) => drop_down.route_event_to(target, event),
            Self::InputLine(input_line) => input_line.route_event_to(target, event),
            Self::ModalInputLine(input_line) => input_line.route_event_to(target, event),
            Self::ListBox(list_box) => list_box.route_event_to(target, event),
            Self::EditListBox(edit_list_box) => edit_list_box.route_event_to(target, event),
            Self::TreeView(outline) => outline.route_event_to(target, event),
            Self::CommandRadioButtons(radio_buttons) => radio_buttons.route_event_to(target, event),
            Self::CommandCheckBoxes(check_boxes) => check_boxes.route_event_to(target, event),
            Self::CommandIcon(icon) => icon.route_event_to(target, event),
            Self::RadioButtons(radio_buttons) => radio_buttons.route_event_to(target, event),
            Self::CheckBoxes(check_boxes) => check_boxes.route_event_to(target, event),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.route_event_to(target, event)
            }
            Self::Button(button) => button.route_event_to(target, event),
        }
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        match self {
            Self::Window(window) => window.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::Dialog(dialog) => dialog.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::Tab(tab) => tab.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::Editor(editor) => editor.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::FileEditor(file_editor) => {
                file_editor.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::EditWindow(edit_window) => {
                edit_window.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Scroller(scroller) => {
                scroller.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_) => EventResult::ignored(),
            Self::Label(label) => label.route_mouse_event_to(target, mouse, parent_origin, clip),
            Self::History(history) => {
                history.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::BrowseInputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::BrowseButton(button) => {
                button.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::DropDown(drop_down) => {
                drop_down.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => EventResult::ignored(),
            Self::InputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ModalInputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::ListBox(list_box) => {
                list_box.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::EditListBox(edit_list_box) => {
                edit_list_box.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::TreeView(outline) => {
                outline.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CommandIcon(icon) => {
                icon.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::CheckBoxes(check_boxes) => {
                check_boxes.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Button(button) => button.route_mouse_event_to(target, mouse, parent_origin, clip),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.hit_test(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.hit_test(point, parent_origin, clip),
            Self::Tab(tab) => tab.hit_test(point, parent_origin, clip),
            Self::Editor(editor) => editor.hit_test(point, parent_origin, clip),
            Self::FileEditor(file_editor) => file_editor.hit_test(point, parent_origin, clip),
            Self::EditWindow(edit_window) => edit_window.hit_test(point, parent_origin, clip),
            Self::FileDialog(file_dialog) => file_dialog.hit_test(point, parent_origin, clip),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.hit_test(point, parent_origin, clip),
            Self::Scroller(scroller) => scroller.hit_test(point, parent_origin, clip),
            Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_) => None,
            Self::Label(label) => label.hit_test(point, parent_origin, clip),
            Self::History(history) => history.hit_test(point, parent_origin, clip),
            Self::BrowseInputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::BrowseButton(button) => button.hit_test(point, parent_origin, clip),
            Self::DropDown(drop_down) => drop_down.hit_test(point, parent_origin, clip),
            Self::ProgressBar(progress_bar) => progress_bar.hit_test(point, parent_origin, clip),
            Self::Gauge(_) => None,
            Self::PercentGauge(_) => None,
            Self::BarGauge(_) => None,
            Self::ArrowGauge(_) => None,
            Self::SpinnerGauge(_) => None,
            Self::InputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::ModalInputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::ListBox(list_box) => list_box.hit_test(point, parent_origin, clip),
            Self::EditListBox(edit_list_box) => edit_list_box.hit_test(point, parent_origin, clip),
            Self::TreeView(outline) => outline.hit_test(point, parent_origin, clip),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.hit_test(point, parent_origin, clip)
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.hit_test(point, parent_origin, clip)
            }
            Self::CommandIcon(icon) => icon.hit_test(point, parent_origin, clip),
            Self::RadioButtons(radio_buttons) => radio_buttons.hit_test(point, parent_origin, clip),
            Self::CheckBoxes(check_boxes) => check_boxes.hit_test(point, parent_origin, clip),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.hit_test(point, parent_origin, clip)
            }
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.focus_target_at(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.focus_target_at(point, parent_origin, clip),
            Self::Tab(tab) => tab.focus_target_at(point, parent_origin, clip),
            Self::Editor(editor) => editor.hit_test(point, parent_origin, clip),
            Self::FileEditor(file_editor) => file_editor.hit_test(point, parent_origin, clip),
            Self::EditWindow(edit_window) => {
                edit_window.focus_target_at(point, parent_origin, clip)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.focus_target_at(point, parent_origin, clip)
            }
            Self::Scroller(scroller) => scroller.hit_test(point, parent_origin, clip),
            Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => None,
            Self::History(history) => history.focus_target_at(point, parent_origin, clip),
            Self::DropDown(drop_down) => drop_down.focus_target_at(point, parent_origin, clip),
            Self::InputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::BrowseInputLine(input_line) => {
                input_line.focus_target_at(point, parent_origin, clip)
            }
            Self::ModalInputLine(input_line) => {
                input_line.focus_target_at(point, parent_origin, clip)
            }
            Self::ListBox(list_box) => list_box.hit_test(point, parent_origin, clip),
            Self::EditListBox(edit_list_box) => {
                edit_list_box.focus_target_at(point, parent_origin, clip)
            }
            Self::TreeView(outline) => outline.hit_test(point, parent_origin, clip),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.focus_target_at(point, parent_origin, clip)
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.focus_target_at(point, parent_origin, clip)
            }
            Self::CommandIcon(icon) => icon.focus_target_at(point, parent_origin, clip),
            Self::RadioButtons(radio_buttons) => radio_buttons.hit_test(point, parent_origin, clip),
            Self::CheckBoxes(check_boxes) => check_boxes.hit_test(point, parent_origin, clip),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.hit_test(point, parent_origin, clip)
            }
            Self::BrowseButton(button) => button.hit_test(point, parent_origin, clip),
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        match self {
            Self::Window(window) => window.cancel_pointer_interaction(target),
            Self::Dialog(dialog) => dialog.cancel_pointer_interaction(target),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => false,
            Self::EditWindow(edit_window) => edit_window.cancel_pointer_interaction(target),
            Self::FileDialog(file_dialog) => file_dialog.cancel_pointer_interaction(target),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.cancel_pointer_interaction(target),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_) => false,
            Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => false,
            Self::DropDown(drop_down) => drop_down.cancel_pointer_interaction(target),
            Self::InputLine(_) => false,
            Self::BrowseInputLine(_) => false,
            Self::ModalInputLine(_) => false,
            Self::ListBox(list_box) => list_box.cancel_pointer_interaction(target),
            Self::EditListBox(edit_list_box) => edit_list_box.cancel_pointer_interaction(target),
            Self::TreeView(outline) => outline.cancel_pointer_interaction(target),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.cancel_pointer_interaction(target)
            }
            Self::CommandCheckBoxes(check_boxes) => check_boxes.cancel_pointer_interaction(target),
            Self::CommandIcon(icon) => icon.cancel_pointer_interaction(target),
            Self::RadioButtons(radio_buttons) => radio_buttons.cancel_pointer_interaction(target),
            Self::CheckBoxes(check_boxes) => check_boxes.cancel_pointer_interaction(target),
            Self::MultiCheckBoxes(multi_check_boxes) => {
                multi_check_boxes.cancel_pointer_interaction(target)
            }
            Self::BrowseButton(button) => button.cancel_pointer_interaction(target),
            Self::Button(button) => button.cancel_pointer_interaction(target),
        }
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_focusable(),
            Self::Dialog(dialog) => dialog.first_focusable(),
            Self::Tab(tab) => tab.first_focusable(),
            Self::Editor(editor) => Some(editor.id()),
            Self::FileEditor(file_editor) => Some(file_editor.id()),
            Self::EditWindow(edit_window) => edit_window.first_focusable(),
            Self::FileDialog(file_dialog) => file_dialog.first_focusable(),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.first_focusable(),
            Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => None,
            Self::DropDown(drop_down) => Some(drop_down.id()),
            Self::Scroller(scroller) => Some(scroller.id()),
            Self::InputLine(input_line) => Some(input_line.id()),
            Self::BrowseInputLine(input_line) => Some(input_line.id()),
            Self::ModalInputLine(input_line) => Some(input_line.id()),
            Self::ListBox(list_box) => list_box.is_focusable().then_some(list_box.id()),
            Self::EditListBox(edit_list_box) => {
                edit_list_box.is_focusable().then_some(edit_list_box.id())
            }
            Self::TreeView(outline) => outline.is_focusable().then_some(outline.id()),
            Self::CommandRadioButtons(radio_buttons) => {
                radio_buttons.is_focusable().then_some(radio_buttons.id())
            }
            Self::CommandCheckBoxes(check_boxes) => {
                check_boxes.is_focusable().then_some(check_boxes.id())
            }
            Self::CommandIcon(_) => None,
            Self::RadioButtons(radio_buttons) => {
                radio_buttons.is_focusable().then_some(radio_buttons.id())
            }
            Self::CheckBoxes(check_boxes) => check_boxes.is_focusable().then_some(check_boxes.id()),
            Self::MultiCheckBoxes(multi_check_boxes) => multi_check_boxes
                .is_focusable()
                .then_some(multi_check_boxes.id()),
            Self::BrowseButton(button) => Some(button.id()),
            Self::Button(button) => Some(button.id()),
        }
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.find_button_by_role(role),
            Self::Dialog(dialog) => dialog.find_button_by_role(role),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.find_button_by_role(role),
            Self::FileDialog(file_dialog) => file_dialog.find_button_by_role(role),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.find_button_by_role(role),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::Button(button) => (button.role() == role).then_some(button.id()),
        }
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        match self {
            Self::Window(window) => window.command_for(target),
            Self::Dialog(dialog) => dialog.command_for(target),
            Self::Tab(tab) => tab.command_for(target),
            Self::Editor(_) => None,
            Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.command_for(target),
            Self::FileDialog(file_dialog) => file_dialog.command_for(target),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.command_for(target),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::CommandIcon(icon) => (icon.id() == target).then_some(icon.command()),
            Self::BrowseButton(button) => (button.id() == target).then_some(button.command()),
            Self::Button(button) => (button.id() == target).then_some(button.command()),
        }
    }

    fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        match self {
            Self::Window(window) => window.role_for(target),
            Self::Dialog(dialog) => dialog.role_for(target),
            Self::Tab(_) | Self::Editor(_) | Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.role_for(target),
            Self::FileDialog(file_dialog) => file_dialog.role_for(target),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.role_for(target),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::Button(button) => (button.id() == target).then_some(button.role()),
        }
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_invalid(),
            Self::Dialog(dialog) => dialog.first_invalid(),
            Self::Tab(tab) => tab.first_invalid(),
            Self::Editor(_) => None,
            Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.first_invalid(),
            Self::FileDialog(file_dialog) => file_dialog.first_invalid(),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.first_invalid(),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::RadioButtons(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::InputLine(input_line) => input_line.first_invalid(),
            Self::BrowseInputLine(input_line) => input_line.first_invalid(),
            Self::ModalInputLine(input_line) => input_line.first_invalid(),
        }
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        match self {
            Self::Window(window) => window.feedback_for(target),
            Self::Dialog(dialog) => dialog.feedback_for(target),
            Self::Tab(tab) => tab.feedback_for(target),
            Self::Editor(_) => None,
            Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.feedback_for(target),
            Self::FileDialog(file_dialog) => file_dialog.feedback_for(target),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.feedback_for(target),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::InputLine(input_line) => input_line.feedback_for(target),
            Self::BrowseInputLine(input_line) => input_line.feedback_for(target),
            Self::ModalInputLine(input_line) => input_line.feedback_for(target),
            Self::ListBox(_) => None,
            Self::EditListBox(edit_list_box) => edit_list_box.feedback_for(target),
            Self::TreeView(_) => None,
        }
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        match self {
            Self::Window(window) => window.help_ctx_for(target),
            Self::Dialog(dialog) => dialog.help_ctx_for(target),
            Self::Tab(tab) => tab.help_ctx_for(target),
            Self::Editor(editor) => (editor.id() == target).then_some(editor.help_ctx()),
            Self::FileEditor(file_editor) => {
                (file_editor.id() == target).then_some(file_editor.help_ctx())
            }
            Self::EditWindow(edit_window) => edit_window.help_ctx_for(target),
            Self::FileDialog(file_dialog) => file_dialog.help_ctx_for(target),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.help_ctx_for(target),
            Self::Scroller(scroller) => (scroller.id() == target).then_some(scroller.help_ctx()),
            Self::StaticText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::FileInfoPane(pane) => (pane.id() == target).then_some(pane.help_ctx()),
            Self::StatusText(text) => (text.id() == target).then_some(text.help_ctx()),
            Self::ClockView(clock) => (clock.id() == target).then_some(clock.help_ctx()),
            Self::Label(label) => (label.id() == target).then_some(label.help_ctx()),
            Self::History(history) => (history.id() == target).then_some(history.help_ctx()),
            Self::BrowseInputLine(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::BrowseButton(button) => (button.id() == target).then_some(button.help_ctx()),
            Self::DropDown(drop_down) => (drop_down.id() == target).then_some(drop_down.help_ctx()),
            Self::ProgressBar(progress_bar) => {
                (progress_bar.id() == target).then_some(progress_bar.help_ctx())
            }
            Self::Gauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::PercentGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::BarGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::ArrowGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::SpinnerGauge(gauge) => (gauge.id() == target).then_some(gauge.help_ctx()),
            Self::InputLine(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::ModalInputLine(input_line) => {
                (input_line.id() == target).then_some(input_line.help_ctx())
            }
            Self::ListBox(list_box) => (list_box.id() == target).then_some(list_box.help_ctx()),
            Self::EditListBox(edit_list_box) => {
                (edit_list_box.id() == target).then_some(edit_list_box.help_ctx())
            }
            Self::TreeView(outline) => (outline.id() == target).then_some(outline.help_ctx()),
            Self::CommandRadioButtons(radio_buttons) => {
                (radio_buttons.id() == target).then_some(radio_buttons.help_ctx())
            }
            Self::CommandCheckBoxes(check_boxes) => {
                (check_boxes.id() == target).then_some(check_boxes.help_ctx())
            }
            Self::CommandIcon(icon) => (icon.id() == target).then_some(icon.help_ctx()),
            Self::RadioButtons(radio_buttons) => {
                (radio_buttons.id() == target).then_some(radio_buttons.help_ctx())
            }
            Self::CheckBoxes(check_boxes) => {
                (check_boxes.id() == target).then_some(check_boxes.help_ctx())
            }
            Self::MultiCheckBoxes(multi_check_boxes) => {
                (multi_check_boxes.id() == target).then_some(multi_check_boxes.help_ctx())
            }
            Self::Button(button) => (button.id() == target).then_some(button.help_ctx()),
        }
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        match self {
            Self::Window(window) => window.text_cursor_position(parent_origin, clip, focused),
            Self::Dialog(dialog) => dialog.text_cursor_position(parent_origin, clip, focused),
            Self::Tab(tab) => tab.text_cursor_position(parent_origin, clip, focused),
            Self::Editor(editor) => editor.text_cursor_position(parent_origin, clip, focused),
            Self::FileEditor(file_editor) => {
                file_editor.text_cursor_position(parent_origin, clip, focused)
            }
            Self::EditWindow(edit_window) => {
                edit_window.text_cursor_position(parent_origin, clip, focused)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.text_cursor_position(parent_origin, clip, focused)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => None,
            Self::EditListBox(edit_list_box) => {
                edit_list_box.text_cursor_position(parent_origin, clip, focused)
            }
            Self::InputLine(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
            Self::BrowseInputLine(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
            Self::ModalInputLine(input_line) => {
                input_line.text_cursor_position(parent_origin, clip, focused)
            }
        }
    }

    fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.label_hotkey_target(key),
            Self::Dialog(dialog) => dialog.label_hotkey_target(key),
            Self::Tab(tab) => tab.label_hotkey_target(key),
            Self::Editor(_) | Self::FileEditor(_) => None,
            Self::EditWindow(edit_window) => edit_window.label_hotkey_target(key),
            Self::FileDialog(file_dialog) => file_dialog.label_hotkey_target(key),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.label_hotkey_target(key),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => None,
            Self::Label(label) => label.matches_mnemonic(key),
            Self::History(_) => None,
            Self::BrowseInputLine(_) => None,
            Self::BrowseButton(_) => None,
            Self::DropDown(_) => None,
            Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_) => None,
        }
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match self {
            Self::Window(window) => window.route_command_to(target, command, clipboard),
            Self::Dialog(dialog) => dialog.route_command_to(target, command, clipboard),
            Self::Tab(tab) => tab.route_command_to(target, command, clipboard),
            Self::Editor(editor) => {
                if editor.id() == target {
                    editor.handle_command(command, clipboard)
                } else {
                    EventResult::ignored()
                }
            }
            Self::FileEditor(file_editor) => {
                if file_editor.id() == target {
                    file_editor.handle_command(command, clipboard)
                } else {
                    EventResult::ignored()
                }
            }
            Self::EditWindow(edit_window) => {
                edit_window.route_command_to(target, command, clipboard)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.route_command_to(target, command, clipboard)
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.route_command_to(target, command, clipboard)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => EventResult::ignored(),
            Self::EditListBox(edit_list_box) => {
                edit_list_box.route_command_to(target, command, clipboard)
            }
            Self::Button(_) => EventResult::ignored(),
        }
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        match self {
            Self::Window(window) => {
                window.command_enabled_for(target, command, clipboard_available)
            }
            Self::Dialog(dialog) => {
                dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::Tab(tab) => tab.command_enabled_for(target, command, clipboard_available),
            Self::Editor(editor) => (editor.id() == target)
                .then_some(editor.command_enabled_for(command, clipboard_available)),
            Self::FileEditor(file_editor) => (file_editor.id() == target)
                .then_some(file_editor.command_enabled_for(command, clipboard_available)),
            Self::EditWindow(edit_window) => {
                edit_window.command_enabled_for(target, command, clipboard_available)
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.command_enabled_for(target, command, clipboard_available)
            }
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_) => None,
            Self::EditListBox(edit_list_box) => {
                edit_list_box.command_enabled_for(target, command, clipboard_available)
            }
            Self::Button(_) => None,
        }
    }

    fn as_scroller_mut(&mut self) -> Option<&mut Scroller> {
        match self {
            Self::Scroller(scroller) => Some(scroller),
            _ => None,
        }
    }

    fn history_spec_for_linked_input(
        &self,
        linked_input: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<HistorySpec> {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                window.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog.window.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::Tab(tab) => {
                let origin = tab
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, Tab::HEADER_HEIGHT as i32);
                let child_clip = Rect::new(
                    origin.x,
                    origin.y,
                    tab.bounds.size.width.saturating_sub(2),
                    tab.bounds
                        .size
                        .height
                        .saturating_sub(Tab::HEADER_HEIGHT + 1),
                )
                .intersect(clip)?;
                tab.active_page_ref()?.children.iter().find_map(|child| {
                    child.history_spec_for_linked_input(linked_input, origin, child_clip)
                })
            }
            Self::FileDialog(file_dialog)
                if file_dialog.file_history.linked_to() == linked_input =>
            {
                let content_origin = file_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = file_dialog
                    .file_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                absolute_bounds.intersect(clip).map(|_| HistorySpec {
                    widget_id: file_dialog.file_history.id(),
                    linked_input,
                    history_id: file_dialog.file_history.history_id(),
                    help_ctx: file_dialog.file_history.help_ctx(),
                })
            }
            Self::ChDirDialog(ch_dir_dialog)
                if ch_dir_dialog.dir_history.linked_to() == linked_input =>
            {
                let content_origin = ch_dir_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = ch_dir_dialog
                    .dir_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                absolute_bounds.intersect(clip).map(|_| HistorySpec {
                    widget_id: ch_dir_dialog.dir_history.id(),
                    linked_input,
                    history_id: ch_dir_dialog.dir_history.history_id(),
                    help_ctx: ch_dir_dialog.dir_history.help_ctx(),
                })
            }
            Self::FileDialog(_) => None,
            Self::ChDirDialog(_) => None,
            Self::History(history) if history.linked_to() == linked_input => {
                let absolute_bounds = history.bounds().translate(parent_origin.x, parent_origin.y);
                absolute_bounds.intersect(clip).map(|_| HistorySpec {
                    widget_id: history.id(),
                    linked_input,
                    history_id: history.history_id(),
                    help_ctx: history.help_ctx(),
                })
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::History(_) => None,
        }
    }

    fn collect_history_specs(
        &self,
        specs: &mut Vec<HistorySpec>,
        parent_origin: Point,
        clip: Rect,
    ) {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let Some(child_clip) = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip) else {
                    return;
                };
                for child in &window.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let Some(child_clip) = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip) else {
                    return;
                };
                for child in &dialog.window.children {
                    child.collect_history_specs(specs, origin, child_clip);
                }
            }
            Self::Tab(tab) => {
                let origin = tab
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, Tab::HEADER_HEIGHT as i32);
                let Some(child_clip) = Rect::new(
                    origin.x,
                    origin.y,
                    tab.bounds.size.width.saturating_sub(2),
                    tab.bounds
                        .size
                        .height
                        .saturating_sub(Tab::HEADER_HEIGHT + 1),
                )
                .intersect(clip) else {
                    return;
                };
                if let Some(page) = tab.active_page_ref() {
                    for child in &page.children {
                        child.collect_history_specs(specs, origin, child_clip);
                    }
                }
            }
            Self::FileDialog(file_dialog) => {
                let content_origin = file_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = file_dialog
                    .file_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: file_dialog.file_history.id(),
                        linked_input: file_dialog.file_history.linked_to(),
                        history_id: file_dialog.file_history.history_id(),
                        help_ctx: file_dialog.file_history.help_ctx(),
                    });
                }
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                let content_origin = ch_dir_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                let absolute_bounds = ch_dir_dialog
                    .dir_history
                    .bounds()
                    .translate(content_origin.x, content_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: ch_dir_dialog.dir_history.id(),
                        linked_input: ch_dir_dialog.dir_history.linked_to(),
                        history_id: ch_dir_dialog.dir_history.history_id(),
                        help_ctx: ch_dir_dialog.dir_history.help_ctx(),
                    });
                }
            }
            Self::History(history) => {
                let absolute_bounds = history.bounds().translate(parent_origin.x, parent_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: history.id(),
                        linked_input: history.linked_to(),
                        history_id: history.history_id(),
                        help_ctx: history.help_ctx(),
                    });
                }
            }
            Self::BrowseInputLine(input_line) => {
                let absolute_bounds = input_line
                    .bounds()
                    .translate(parent_origin.x, parent_origin.y);
                if absolute_bounds.intersect(clip).is_some() {
                    specs.push(HistorySpec {
                        widget_id: input_line.id(),
                        linked_input: input_line.id(),
                        history_id: input_line.history_id(),
                        help_ctx: input_line.help_ctx(),
                    });
                }
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => {}
        }
    }

    fn drop_down_popup_data(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<DropDownPopupData> {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                window
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog
                    .window
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::Tab(tab) => {
                let origin = tab
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, Tab::HEADER_HEIGHT as i32);
                let child_clip = Rect::new(
                    origin.x,
                    origin.y,
                    tab.bounds.size.width.saturating_sub(2),
                    tab.bounds
                        .size
                        .height
                        .saturating_sub(Tab::HEADER_HEIGHT + 1),
                )
                .intersect(clip)?;
                tab.active_page_ref()?
                    .children
                    .iter()
                    .find_map(|child| child.drop_down_popup_data(target, origin, child_clip))
            }
            Self::FileDialog(_) => None,
            Self::ChDirDialog(_) => None,
            Self::DropDown(drop_down) if drop_down.id() == target => drop_down
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip)
                .map(|bounds| DropDownPopupData {
                    widget_id: drop_down.id(),
                    bounds,
                    help_ctx: drop_down.help_ctx(),
                    items: drop_down.items().to_vec(),
                    selected: drop_down.selected_index(),
                }),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::DropDown(_) => None,
        }
    }

    fn input_line_bounds_for(
        &self,
        target: WidgetId,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<Rect> {
        match self {
            Self::Window(window) => {
                let origin = window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    window.bounds.size.width.saturating_sub(2),
                    window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                window
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::Dialog(dialog) => {
                let origin = dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin;
                let child_clip = Rect::new(
                    origin.x + 1,
                    origin.y + 1,
                    dialog.window.bounds.size.width.saturating_sub(2),
                    dialog.window.bounds.size.height.saturating_sub(2),
                )
                .intersect(clip)?;
                dialog
                    .window
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::Tab(tab) => {
                let origin = tab
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, Tab::HEADER_HEIGHT as i32);
                let child_clip = Rect::new(
                    origin.x,
                    origin.y,
                    tab.bounds.size.width.saturating_sub(2),
                    tab.bounds
                        .size
                        .height
                        .saturating_sub(Tab::HEADER_HEIGHT + 1),
                )
                .intersect(clip)?;
                tab.active_page_ref()?
                    .children
                    .iter()
                    .find_map(|child| child.input_line_bounds_for(target, origin, child_clip))
            }
            Self::FileDialog(file_dialog) if file_dialog.file_name.id() == target => {
                let content_origin = file_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                file_dialog
                    .file_name
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::FileDialog(_) => None,
            Self::ChDirDialog(ch_dir_dialog) if ch_dir_dialog.dir_input.id() == target => {
                let content_origin = ch_dir_dialog
                    .window
                    .bounds
                    .translate(parent_origin.x, parent_origin.y)
                    .origin
                    .offset(1, 1);
                ch_dir_dialog
                    .dir_input
                    .bounds()
                    .translate(content_origin.x, content_origin.y)
                    .intersect(clip)
            }
            Self::ChDirDialog(_) => None,
            Self::InputLine(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::BrowseInputLine(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::ModalInputLine(input_line) if input_line.id() == target => input_line
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::EditListBox(edit_list_box) if edit_list_box.id() == target => edit_list_box
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::DropDown(drop_down) if drop_down.id() == target => drop_down
                .bounds()
                .translate(parent_origin.x, parent_origin.y)
                .intersect(clip),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::History(_) => None,
        }
    }

    fn input_line_text_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.input_line_text_owned(target)),
            Self::FileDialog(file_dialog) if file_dialog.file_name.id() == target => {
                Some(file_dialog.file_name.text().to_string())
            }
            Self::FileDialog(_) => None,
            Self::ChDirDialog(ch_dir_dialog) if ch_dir_dialog.dir_input.id() == target => {
                Some(ch_dir_dialog.dir_input.text().to_string())
            }
            Self::ChDirDialog(_) => None,
            Self::InputLine(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::BrowseInputLine(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::ModalInputLine(input_line) if input_line.id() == target => {
                Some(input_line.text().to_string())
            }
            Self::EditListBox(edit_list_box) if edit_list_box.id() == target => {
                edit_list_box.selected_text().map(str::to_string)
            }
            Self::DropDown(drop_down) if drop_down.id() == target => {
                Some(drop_down.selected_text().unwrap_or_default().to_string())
            }
            Self::Editor(editor) if editor.id() == target => Some(editor.text()),
            Self::FileEditor(file_editor) if file_editor.id() == target => Some(file_editor.text()),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::EditListBox(_) => None,
            Self::DropDown(_) => None,
            Self::InputLine(_) => None,
            Self::BrowseInputLine(_) => None,
            Self::ModalInputLine(_) => None,
        }
    }

    fn radio_buttons_selected_owned(&self, target: WidgetId) -> Option<usize> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.radio_buttons_selected_owned(target)),
            Self::CommandRadioButtons(radio_buttons) if radio_buttons.id() == target => {
                radio_buttons.selected()
            }
            Self::RadioButtons(radio_buttons) if radio_buttons.id() == target => {
                radio_buttons.selected()
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::FileDialog(_)
            | Self::ChDirDialog(_) => None,
            Self::CommandRadioButtons(_) | Self::RadioButtons(_) => None,
        }
    }

    fn check_boxes_checked_mask_owned(&self, target: WidgetId) -> Option<u32> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.check_boxes_checked_mask_owned(target)),
            Self::CommandCheckBoxes(check_boxes) if check_boxes.id() == target => {
                Some(check_boxes.checked_mask())
            }
            Self::CheckBoxes(check_boxes) if check_boxes.id() == target => {
                Some(check_boxes.checked_mask())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::BrowseInputLine(_)
            | Self::BrowseButton(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::RadioButtons(_)
            | Self::CommandRadioButtons(_)
            | Self::MultiCheckBoxes(_)
            | Self::Button(_)
            | Self::CommandIcon(_)
            | Self::FileDialog(_)
            | Self::ChDirDialog(_) => None,
            Self::CommandCheckBoxes(_) | Self::CheckBoxes(_) => None,
        }
    }

    fn file_dialog_selected_path_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.file_dialog_selected_path_owned(target)),
            Self::FileDialog(file_dialog) if file_dialog.id() == target => {
                Some(file_dialog.selected_path())
            }
            Self::ChDirDialog(ch_dir_dialog) if ch_dir_dialog.id() == target => {
                Some(ch_dir_dialog.selected_directory())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::FileDialog(_)
            | Self::ChDirDialog(_) => None,
        }
    }

    fn ch_dir_dialog_selected_directory_owned(&self, target: WidgetId) -> Option<String> {
        match self {
            Self::Window(window) => window
                .children
                .iter()
                .find_map(|child| child.ch_dir_dialog_selected_directory_owned(target)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .find_map(|child| child.ch_dir_dialog_selected_directory_owned(target)),
            Self::Tab(tab) => tab
                .active_page_ref()?
                .children
                .iter()
                .find_map(|child| child.ch_dir_dialog_selected_directory_owned(target)),
            Self::ChDirDialog(ch_dir_dialog) if ch_dir_dialog.id() == target => {
                Some(ch_dir_dialog.selected_directory())
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::FileDialog(_)
            | Self::ChDirDialog(_) => None,
        }
    }

    fn set_input_line_text(
        &mut self,
        target: WidgetId,
        text: &str,
    ) -> Option<Option<FeedbackUpdate>> {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::Tab(tab) => tab
                .active_page_mut()?
                .children
                .iter_mut()
                .find_map(|child| child.set_input_line_text(target, text)),
            Self::FileDialog(file_dialog) if file_dialog.file_name.id() == target => {
                Some(file_dialog.file_name.set_text_content(text))
            }
            Self::FileDialog(_) => None,
            Self::ChDirDialog(ch_dir_dialog) if ch_dir_dialog.dir_input.id() == target => {
                Some(ch_dir_dialog.dir_input.set_text_content(text))
            }
            Self::ChDirDialog(_) => None,
            Self::InputLine(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::BrowseInputLine(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::ModalInputLine(input_line) if input_line.id() == target => {
                Some(input_line.set_text_content(text))
            }
            Self::EditListBox(_) => None,
            Self::DropDown(drop_down) if drop_down.id() == target => {
                Some(Some(drop_down.set_text_selection(text)))
            }
            Self::Editor(editor) if editor.id() == target => {
                editor.set_text_content(text);
                Some(None)
            }
            Self::FileEditor(file_editor) if file_editor.id() == target => {
                file_editor.set_text_content(text);
                Some(None)
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::ListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => None,
            Self::DropDown(_) => None,
            Self::InputLine(_) => None,
            Self::BrowseInputLine(_) => None,
            Self::ModalInputLine(_) => None,
        }
    }

    fn set_drop_down_selected(&mut self, target: WidgetId, index: usize) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_drop_down_selected(target, index)),
            Self::Tab(tab) => tab.active_page_mut().is_some_and(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_drop_down_selected(target, index))
            }),
            Self::FileDialog(_) => false,
            Self::ChDirDialog(_) => false,
            Self::DropDown(drop_down) if drop_down.id() == target => drop_down.set_selected(index),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::DropDown(_) => false,
            _ => false,
        }
    }

    fn set_status_text(&mut self, target: WidgetId, text: &str) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_status_text(target, text)),
            Self::Tab(tab) => tab.active_page_mut().is_some_and(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_status_text(target, text))
            }),
            Self::FileDialog(_) => false,
            Self::ChDirDialog(_) => false,
            Self::StatusText(status) if status.id() == target => status.set_text_content(text),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    fn set_progress_bar_position(&mut self, target: WidgetId, position: u32) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_progress_bar_position(target, position)),
            Self::Tab(tab) => tab.active_page_mut().is_some_and(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_progress_bar_position(target, position))
            }),
            Self::FileDialog(_) => false,
            Self::ChDirDialog(_) => false,
            Self::ProgressBar(progress_bar) if progress_bar.id() == target => {
                progress_bar.set_position(position)
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_) => false,
            _ => false,
        }
    }

    fn set_gauge_current(&mut self, target: WidgetId, current: u32) -> bool {
        match self {
            Self::Window(window) => window
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter_mut()
                .any(|child| child.set_gauge_current(target, current)),
            Self::Tab(tab) => tab.active_page_mut().is_some_and(|page| {
                page.children
                    .iter_mut()
                    .any(|child| child.set_gauge_current(target, current))
            }),
            Self::FileDialog(_) => false,
            Self::ChDirDialog(_) => false,
            Self::Gauge(gauge) if gauge.id() == target => gauge.state.set_current(current),
            Self::PercentGauge(gauge) if gauge.id() == target => gauge.state.set_current(current),
            Self::BarGauge(gauge) if gauge.id() == target => gauge.state.set_current(current),
            Self::ArrowGauge(gauge) if gauge.id() == target => gauge.state.set_current(current),
            Self::SpinnerGauge(gauge) if gauge.id() == target => gauge.state.set_current(current),
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    fn apply_focus_change(&mut self, previous: Option<WidgetId>, current: Option<WidgetId>) {
        match self {
            Self::Window(window) => {
                for child in &mut window.children {
                    child.apply_focus_change(previous, current);
                }
            }
            Self::Dialog(dialog) => {
                for child in &mut dialog.window.children {
                    child.apply_focus_change(previous, current);
                }
            }
            Self::Tab(tab) => {
                tab.apply_focus_change(previous, current);
            }
            Self::FileDialog(file_dialog) => {
                file_dialog.apply_focus_change(previous, current);
            }
            Self::ChDirDialog(ch_dir_dialog) => {
                ch_dir_dialog.apply_focus_change(previous, current);
            }
            Self::Editor(_)
            | Self::FileEditor(_)
            | Self::EditWindow(_)
            | Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::DropDown(_) => {}
            Self::TreeView(_) => {}
            Self::CommandRadioButtons(_) | Self::CommandCheckBoxes(_) | Self::CommandIcon(_) => {}
            Self::InputLine(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::BrowseInputLine(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::ModalInputLine(input_line) => {
                if previous == Some(input_line.id()) {
                    input_line.set_focus_state(false);
                }
                if current == Some(input_line.id()) {
                    input_line.set_focus_state(true);
                }
            }
            Self::ListBox(_) => {}
            Self::EditListBox(edit_list_box) => {
                edit_list_box.apply_focus_change(previous, current);
            }
            Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => {}
        }
    }
}

impl From<Window> for WidgetNode {
    fn from(value: Window) -> Self {
        Self::Window(value)
    }
}

impl From<Dialog> for WidgetNode {
    fn from(value: Dialog) -> Self {
        Self::Dialog(value)
    }
}

impl From<Tab> for WidgetNode {
    fn from(value: Tab) -> Self {
        Self::Tab(value)
    }
}

impl From<Editor> for WidgetNode {
    fn from(value: Editor) -> Self {
        Self::Editor(value)
    }
}

impl From<FileEditor> for WidgetNode {
    fn from(value: FileEditor) -> Self {
        Self::FileEditor(value)
    }
}

impl From<FileDialog> for WidgetNode {
    fn from(value: FileDialog) -> Self {
        Self::FileDialog(value)
    }
}

impl From<ChDirDialog> for WidgetNode {
    fn from(value: ChDirDialog) -> Self {
        Self::ChDirDialog(value)
    }
}

impl From<EditWindow> for WidgetNode {
    fn from(value: EditWindow) -> Self {
        Self::EditWindow(value)
    }
}

impl From<StaticText> for WidgetNode {
    fn from(value: StaticText) -> Self {
        Self::StaticText(value)
    }
}

impl From<FileInfoPane> for WidgetNode {
    fn from(value: FileInfoPane) -> Self {
        Self::FileInfoPane(value)
    }
}

impl From<StatusText> for WidgetNode {
    fn from(value: StatusText) -> Self {
        Self::StatusText(value)
    }
}

impl From<ClockView> for WidgetNode {
    fn from(value: ClockView) -> Self {
        Self::ClockView(value)
    }
}

impl From<Scroller> for WidgetNode {
    fn from(value: Scroller) -> Self {
        Self::Scroller(value)
    }
}

impl From<Label> for WidgetNode {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<History> for WidgetNode {
    fn from(value: History) -> Self {
        Self::History(value)
    }
}

impl From<BrowseInputLine> for WidgetNode {
    fn from(value: BrowseInputLine) -> Self {
        Self::BrowseInputLine(value)
    }
}

impl From<BrowseButton> for WidgetNode {
    fn from(value: BrowseButton) -> Self {
        Self::BrowseButton(value)
    }
}

impl From<DropDown> for WidgetNode {
    fn from(value: DropDown) -> Self {
        Self::DropDown(value)
    }
}

impl From<ProgressBar> for WidgetNode {
    fn from(value: ProgressBar) -> Self {
        Self::ProgressBar(value)
    }
}

impl From<Gauge> for WidgetNode {
    fn from(value: Gauge) -> Self {
        Self::Gauge(value)
    }
}

impl From<PercentGauge> for WidgetNode {
    fn from(value: PercentGauge) -> Self {
        Self::PercentGauge(value)
    }
}

impl From<BarGauge> for WidgetNode {
    fn from(value: BarGauge) -> Self {
        Self::BarGauge(value)
    }
}

impl From<ArrowGauge> for WidgetNode {
    fn from(value: ArrowGauge) -> Self {
        Self::ArrowGauge(value)
    }
}

impl From<SpinnerGauge> for WidgetNode {
    fn from(value: SpinnerGauge) -> Self {
        Self::SpinnerGauge(value)
    }
}

impl From<InputLine> for WidgetNode {
    fn from(value: InputLine) -> Self {
        Self::InputLine(value)
    }
}

impl From<ModalInputLine> for WidgetNode {
    fn from(value: ModalInputLine) -> Self {
        Self::ModalInputLine(value)
    }
}

impl From<ListBox> for WidgetNode {
    fn from(value: ListBox) -> Self {
        Self::ListBox(value)
    }
}

impl From<EditListBox> for WidgetNode {
    fn from(value: EditListBox) -> Self {
        Self::EditListBox(value)
    }
}

impl From<TreeView> for WidgetNode {
    fn from(value: TreeView) -> Self {
        Self::TreeView(value)
    }
}

impl From<CommandRadioButtons> for WidgetNode {
    fn from(value: CommandRadioButtons) -> Self {
        Self::CommandRadioButtons(value)
    }
}

impl From<CommandCheckBoxes> for WidgetNode {
    fn from(value: CommandCheckBoxes) -> Self {
        Self::CommandCheckBoxes(value)
    }
}

impl From<CommandIcon> for WidgetNode {
    fn from(value: CommandIcon) -> Self {
        Self::CommandIcon(value)
    }
}

impl From<RadioButtons> for WidgetNode {
    fn from(value: RadioButtons) -> Self {
        Self::RadioButtons(value)
    }
}

impl From<CheckBoxes> for WidgetNode {
    fn from(value: CheckBoxes) -> Self {
        Self::CheckBoxes(value)
    }
}

impl From<MultiCheckBoxes> for WidgetNode {
    fn from(value: MultiCheckBoxes) -> Self {
        Self::MultiCheckBoxes(value)
    }
}

impl From<Button> for WidgetNode {
    fn from(value: Button) -> Self {
        Self::Button(value)
    }
}

/// The root of the retained tree.
///
/// The root establishes the coordinate space that a rendered surface covers and
/// owns the top-level widgets that will later correspond to desktop contents.
#[derive(Debug, Clone)]
pub struct Root {
    bounds: Rect,
    theme: Theme,
    children: Vec<WidgetNode>,
    background: Cell,
    focused: Option<WidgetId>,
    modal_child: Option<WidgetId>,
    pre_modal_focus: Option<Option<WidgetId>>,
    pointer_capture: Option<WidgetId>,
    feedback: Option<Feedback>,
    clipboard: Option<String>,
    menu_bar: Option<MenuBar>,
    menu_popup: PopupStack,
    status_line: Option<StatusLine>,
    history_store: BTreeMap<u16, Vec<String>>,
    history_popup: Option<HistoryWindow>,
    history_popup_target: Option<PopupTarget>,
}

impl Root {
    #[must_use]
    pub fn new(bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            bounds,
            theme,
            children: Vec::new(),
            background: Cell::new(theme.background_pattern.to_string(), theme.background_style),
            focused: None,
            modal_child: None,
            pre_modal_focus: None,
            pointer_capture: None,
            feedback: None,
            clipboard: None,
            menu_bar: None,
            menu_popup: PopupStack::default(),
            status_line: None,
            history_store: BTreeMap::new(),
            history_popup: None,
            history_popup_target: None,
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    #[must_use]
    pub const fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Installs a new global theme for existing and future widgets.
    ///
    /// The root owns theme propagation because it is the one place that sees
    /// the whole retained tree, menu chrome, and desktop background together.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.background = Cell::new(theme.background_pattern.to_string(), theme.background_style);
        for child in &mut self.children {
            child.apply_theme(&theme);
        }
        if let Some(menu_bar) = self.menu_bar.as_mut() {
            menu_bar.apply_theme(&theme);
        }
        if let Some(status_line) = self.status_line.as_mut() {
            status_line.apply_theme(&theme);
        }
        for popup in &mut self.menu_popup.0 {
            popup.apply_theme(&theme);
        }
        if let Some(history_popup) = self.history_popup.as_mut() {
            history_popup.apply_theme(&theme);
        }
    }

    /// Updates the root coordinate space after the terminal itself changes.
    ///
    /// Resizing is a terminal-level concern, so the root treats it as a layout
    /// reset point: transient chrome like popups and pointer capture are
    /// cleared because their coordinates are no longer trustworthy.
    pub(crate) fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
        let desktop_bounds = self.content_bounds();
        for child in &mut self.children {
            child.apply_root_resize(desktop_bounds);
        }
        self.pointer_capture = None;
        self.reset_menu_state();
        self.history_popup = None;
        self.history_popup_target = None;
        self.ensure_focus();
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        let mut child = child;
        child.update_desktop_bounds(self.content_bounds());
        child.apply_theme(&self.theme);
        self.children.push(child);
        self.ensure_focus();
    }

    /// Inserts one child as the active modal view.
    ///
    /// While a modal child is active, keyboard focus, hit testing, and focus
    /// traversal stay confined to that one top-level subtree.
    pub fn begin_modal(&mut self, child: WidgetNode) -> bool {
        if self.modal_child.is_some() {
            return false;
        }

        let modal_id = child.id();
        self.pre_modal_focus = Some(self.focused);
        self.pointer_capture = None;
        self.reset_menu_state();
        self.history_popup = None;
        self.history_popup_target = None;
        self.push_child(child);
        self.modal_child = Some(modal_id);
        self.ensure_focus();
        true
    }

    /// Removes the active modal child and restores pre-modal focus when
    /// possible.
    pub fn end_modal(&mut self, target: WidgetId) -> bool {
        if self.modal_child != Some(target) {
            return false;
        }

        let Some(target_index) = self.children.iter().position(|child| child.id() == target) else {
            self.modal_child = None;
            self.pre_modal_focus = None;
            self.ensure_focus();
            return false;
        };

        self.pointer_capture = None;
        self.children.remove(target_index);
        self.modal_child = None;
        let restore_focus = self.pre_modal_focus.take().flatten();
        self.ensure_focus();
        if let Some(restore_focus) = restore_focus {
            if self.focusable_ids().contains(&restore_focus) {
                self.change_focus(Some(restore_focus));
            }
        }
        true
    }

    #[must_use]
    pub const fn modal_child(&self) -> Option<WidgetId> {
        self.modal_child
    }

    pub fn set_status_line(&mut self, status_line: StatusLine) {
        let mut status_line = status_line;
        status_line.apply_theme(&self.theme);
        self.status_line = Some(status_line);
    }

    #[must_use]
    pub fn status_line(&self) -> Option<&StatusLine> {
        self.status_line.as_ref()
    }

    pub fn set_menu_bar(&mut self, menu_bar: MenuBar) {
        let mut menu_bar = menu_bar;
        menu_bar.apply_theme(&self.theme);
        self.menu_bar = Some(menu_bar);
    }

    #[must_use]
    pub fn menu_bar(&self) -> Option<&MenuBar> {
        self.menu_bar.as_ref()
    }

    #[must_use]
    pub const fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    /// Moves keyboard focus to a specific widget if it is currently focusable.
    ///
    /// This gives applications an explicit way to choose the startup focus of
    /// composite screens instead of relying entirely on top-level insertion
    /// order.
    pub fn set_focus(&mut self, target: WidgetId) {
        self.ensure_focus();
        if self.focusable_ids().contains(&target) {
            self.change_focus(Some(target));
        }
    }

    /// Adds one entry to an FV-style history list.
    ///
    /// This is useful for examples, tests, and applications that want to seed
    /// known history values before the user opens a linked history chooser.
    pub fn add_history_entry(&mut self, history_id: u16, text: &str) {
        self.history_add(history_id, text);
    }

    /// Reads the current contents of a specific input-like widget.
    ///
    /// This is primarily useful for examples and small applications that want
    /// to react to dialog state without reaching into the retained tree.
    #[must_use]
    pub fn input_line_text_value(&self, target: WidgetId) -> Option<String> {
        self.input_line_text(target)
    }

    /// Reads the resolved selection from a file dialog by widget id.
    ///
    /// The returned value uses the dialog's current directory plus the active
    /// file-name field, so callers do not need to reconstruct relative paths
    /// themselves after a modal file chooser closes.
    #[must_use]
    pub fn file_dialog_selected_path_value(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.file_dialog_selected_path_owned(target))
    }

    /// Reads the selected item index from a radio-button style cluster by id.
    #[must_use]
    pub fn radio_buttons_selected_value(&self, target: WidgetId) -> Option<usize> {
        self.radio_buttons_selected(target)
    }

    /// Reads the current bit mask from a checkbox-style cluster by id.
    #[must_use]
    pub fn check_boxes_checked_mask_value(&self, target: WidgetId) -> Option<u32> {
        self.check_boxes_checked_mask(target)
    }

    /// Reads the selected directory from a change-directory dialog by widget
    /// id, including the trailing separator FV returns from `SelectDir`.
    #[must_use]
    pub fn ch_dir_dialog_selected_directory_value(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.ch_dir_dialog_selected_directory_owned(target))
    }

    /// Updates an FV-style status text view by id.
    pub fn set_status_text(&mut self, target: WidgetId, text: impl Into<String>) -> bool {
        let text = text.into();
        for child in &mut self.children {
            if child.set_status_text(target, &text) {
                return true;
            }
        }
        false
    }

    /// Updates a progress bar widget by id.
    ///
    /// The value is clamped into the widget's configured `min..=max` range.
    pub fn set_progress_bar_position(&mut self, target: WidgetId, position: u32) -> bool {
        for child in &mut self.children {
            if child.set_progress_bar_position(target, position) {
                return true;
            }
        }
        false
    }

    /// Updates one of the FV gauge-family widgets by id.
    ///
    /// Gauges are passive status views, so applications normally drive them
    /// from external state changes rather than direct input.
    pub fn set_gauge_current(&mut self, target: WidgetId, current: u32) -> bool {
        for child in &mut self.children {
            if child.set_gauge_current(target, current) {
                return true;
            }
        }
        false
    }

    #[must_use]
    pub fn feedback(&self) -> Option<&Feedback> {
        self.feedback.as_ref()
    }

    /// Reports whether the current tree contains a passive clock gadget.
    ///
    /// The application loop uses this to decide whether it should wake up for
    /// periodic redraws even when no user input arrives.
    #[must_use]
    pub fn has_live_clock(&self) -> bool {
        self.menu_bar.as_ref().is_some_and(MenuBar::show_clock)
            || self.children.iter().any(WidgetNode::contains_clock_view)
    }

    /// Routes an event through the retained tree.
    ///
    /// Keyboard events still default to the focused widget, but pointer events
    /// now use hit-testing so the tree can evolve toward real Turbo Vision
    /// style dispatch instead of a focus-only shortcut.
    pub(crate) fn dispatch_event(&mut self, event: &Event) -> EventDispatch {
        self.ensure_focus();

        if self.history_popup.is_some() {
            return self.handle_history_popup_event(event);
        }

        if self.modal_child.is_some() {
            return self.handle_modal_event(event);
        }

        if let Event::Command(command) = event {
            return EventDispatch::Consumed(self.handle_command_output(*command));
        }

        if self.should_handle_menu_control_key(event) {
            if let Some(dispatch) = self.handle_menu_control_key(event) {
                return dispatch;
            }
        }

        if let Event::Mouse(mouse) = event {
            if self.menu_bar.as_ref().is_some_and(|_| {
                self.menu_bar_bounds()
                    .contains(Self::mouse_position(*mouse))
            }) {
                return self.handle_menu_bar_event(event);
            }
            if self.menu_popup.is_some() {
                match self.handle_menu_popup_event(event) {
                    Some(PopupDispatch::Consumed(result)) => {
                        return EventDispatch::Consumed(result);
                    }
                    Some(PopupDispatch::Continue) | None => {}
                }
            }
            if self.status_line.as_ref().is_some_and(|_| {
                self.status_line_bounds()
                    .contains(Self::mouse_position(*mouse))
            }) {
                return self
                    .handle_status_line_event(event)
                    .map_or(EventDispatch::Continue, |command| {
                        EventDispatch::Consumed(Some(command))
                    });
            }
            return self
                .handle_mouse_event(*mouse)
                .map_or(EventDispatch::Continue, |command| {
                    EventDispatch::Consumed(Some(command))
                });
        }

        if let Some(command) = self.handle_status_line_event(event) {
            return EventDispatch::Consumed(Some(command));
        }

        if self.menu_popup.is_some() {
            match self.handle_menu_popup_event(event) {
                Some(PopupDispatch::Consumed(result)) => {
                    return EventDispatch::Consumed(result);
                }
                Some(PopupDispatch::Continue) | None => {}
            }
        }

        match self.handle_menu_bar_event(event) {
            EventDispatch::Consumed(result) => return EventDispatch::Consumed(result),
            EventDispatch::Continue => {}
        }

        if let Some(focus_target) = self.handle_label_hotkey(event) {
            self.change_focus(Some(focus_target));
            return EventDispatch::Consumed(None);
        }

        if let Some(focused) = self.focused {
            let focused_result = self.route_event_to(focused, event);
            if focused_result.is_handled() {
                return EventDispatch::Consumed(self.apply_event_result(focused_result));
            }
        }

        if self.try_open_history_from_focused_input(event) {
            return EventDispatch::Consumed(None);
        }

        if self.handle_focus_navigation(event) {
            return EventDispatch::Consumed(None);
        }

        EventDispatch::Continue
    }

    fn should_handle_menu_control_key(&self, event: &Event) -> bool {
        matches!(
            event,
            Event::Key(KeyEvent {
                code: KeyCode::Escape | KeyCode::Function(10),
                modifiers,
            }) if *modifiers == crate::core::Modifiers::default()
        ) && (self.menu_popup.is_some() || self.menu_bar.as_ref().is_some_and(MenuBar::is_active))
    }

    fn handle_menu_control_key(&mut self, event: &Event) -> Option<EventDispatch> {
        let Event::Key(key) = event else {
            return None;
        };

        match key.code {
            KeyCode::Escape => {
                if self.menu_popup.is_some() {
                    self.menu_popup.pop();
                } else if let Some(menu_bar) = self.menu_bar.as_mut() {
                    menu_bar.deactivate();
                }
                Some(EventDispatch::Consumed(None))
            }
            KeyCode::Function(10) => {
                self.reset_menu_state();
                Some(EventDispatch::Consumed(None))
            }
            _ => None,
        }
    }

    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        match self.dispatch_event(event) {
            EventDispatch::Consumed(result) => result,
            EventDispatch::Continue => None,
        }
    }

    #[must_use]
    pub fn render(&self) -> Surface {
        let mut surface = Surface::new(self.bounds.size);
        self.render_into(&mut surface);
        surface
    }

    #[must_use]
    pub fn text_cursor_position(&self) -> Option<Point> {
        if self.history_popup.is_some() {
            return None;
        }
        let content_bounds = self.content_bounds();
        self.children.iter().find_map(|child| {
            child.text_cursor_position(self.bounds.origin, content_bounds, self.focused)
        })
    }

    pub fn render_into(&self, surface: &mut Surface) {
        surface.clear(self.background.clone());
        let content_bounds = self.content_bounds();

        if let Some(menu_bar) = &self.menu_bar {
            let focused = self.focused;
            let clipboard_available = self.clipboard.is_some();
            let children = &self.children;
            menu_bar.draw(
                surface,
                self.menu_bar_bounds(),
                self.bounds.origin,
                &|command| {
                    Self::is_command_enabled_for_children(
                        children,
                        focused,
                        clipboard_available,
                        command,
                    )
                },
            );
        }

        for child in &self.children {
            child.draw(
                surface,
                self.bounds.origin,
                content_bounds,
                self.bounds.origin,
                self.focused,
            );
        }

        if let Some(history_popup) = &self.history_popup {
            history_popup.draw(
                surface,
                self.bounds.origin,
                self.content_bounds(),
                &self.theme,
            );
        }

        for menu_popup in self.menu_popup.iter() {
            let focused = self.focused;
            let clipboard_available = self.clipboard.is_some();
            let children = &self.children;
            menu_popup.draw(
                surface,
                self.bounds.origin,
                self.content_bounds(),
                &|command| {
                    Self::is_command_enabled_for_children(
                        children,
                        focused,
                        clipboard_available,
                        command,
                    )
                },
            );
        }

        if let Some(status_line) = &self.status_line {
            let focused = self.focused;
            let clipboard_available = self.clipboard.is_some();
            let children = &self.children;
            status_line.draw(
                surface,
                self.status_line_bounds(),
                self.bounds.origin,
                self.current_help_ctx(),
                self.feedback.as_ref(),
                &|command| {
                    Self::is_command_enabled_for_children(
                        children,
                        focused,
                        clipboard_available,
                        command,
                    )
                },
            );
        }
    }

    fn ensure_focus(&mut self) {
        let ids = self.focusable_ids();

        if ids.is_empty() {
            self.change_focus(None);
            return;
        }

        if self.focused.is_none_or(|focused| !ids.contains(&focused)) {
            let preferred = self.focused.and_then(|focused| {
                self.iter_active_children()
                    .find(|child| child.contains_id(focused))
                    .and_then(|child| {
                        let mut child_ids = Vec::new();
                        child.collect_focusable_ids(&mut child_ids);
                        child_ids.into_iter().next()
                    })
            });
            self.change_focus(preferred.or_else(|| ids.first().copied()));
        }
    }

    fn focusable_ids(&self) -> Vec<WidgetId> {
        let mut ids = Vec::new();
        for child in self.iter_active_children() {
            child.collect_focusable_ids(&mut ids);
        }
        ids
    }

    fn handle_label_hotkey(&self, event: &Event) -> Option<WidgetId> {
        let Event::Key(key) = event else {
            return None;
        };

        self.iter_active_children()
            .find_map(|child| child.label_hotkey_target(*key))
    }

    fn handle_focus_navigation(&mut self, event: &Event) -> bool {
        let Event::Key(key) = event else {
            return false;
        };

        match key.code {
            KeyCode::Tab if !key.modifiers.shift => {
                self.move_focus(1);
                true
            }
            KeyCode::BackTab => {
                self.move_focus(-1);
                true
            }
            KeyCode::Tab if key.modifiers.shift => {
                self.move_focus(-1);
                true
            }
            // Free Vision uses F6 / Shift+F6 to switch between top-level
            // views. Arrow keys belong to the focused widget and should not
            // leak into global focus traversal.
            KeyCode::Function(6) if self.modal_child.is_some() => true,
            KeyCode::Function(6) if !key.modifiers.shift => {
                self.move_top_level_focus(1);
                true
            }
            KeyCode::Function(6) if key.modifiers.shift => {
                self.move_top_level_focus(-1);
                true
            }
            _ => false,
        }
    }

    fn move_focus(&mut self, direction: i32) {
        let ids = self.focusable_ids();
        if ids.is_empty() {
            self.change_focus(None);
            return;
        }

        let current_index = self
            .focused
            .and_then(|focused| ids.iter().position(|id| *id == focused))
            .unwrap_or(0) as i32;

        let next_index = (current_index + direction).rem_euclid(ids.len() as i32) as usize;
        self.change_focus(Some(ids[next_index]));
    }

    fn move_top_level_focus(&mut self, direction: i32) {
        if self.modal_child.is_some() {
            return;
        }
        if self.children.is_empty() {
            self.change_focus(None);
            return;
        }

        let current_index = self
            .focused
            .and_then(|focused| {
                self.children
                    .iter()
                    .position(|child| child.contains_id(focused))
            })
            .unwrap_or(0) as i32;

        for step in 1..=self.children.len() {
            let next_index = (current_index + direction * step as i32)
                .rem_euclid(self.children.len() as i32) as usize;
            let next_focus = self.children[next_index].first_focusable();
            if next_focus.is_some() {
                self.change_focus(next_focus);
                return;
            }
        }
    }

    fn change_focus(&mut self, new_focus: Option<WidgetId>) {
        if self.focused == new_focus {
            return;
        }

        let previous = self.focused;
        if let Some(previous) = previous {
            self.record_history_for_input(previous);
        }
        self.focused = new_focus;
        for child in &mut self.children {
            child.apply_focus_change(previous, new_focus);
        }
    }

    fn handle_mouse_event(&mut self, mouse: MouseEvent) -> Option<CommandId> {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                if let Some(captured) = self.pointer_capture {
                    let result = self.route_mouse_event_to(captured, MouseEvent::Move { position });
                    return self.apply_event_result(result);
                }

                self.cancel_pointer_interaction();

                if let Some(focus_target) = self.resolve_focus_target(position) {
                    self.change_focus(Some(focus_target));
                }

                let target = self.hit_test(position)?;
                self.pointer_capture = Some(target);
                let result = self.route_mouse_event_to(target, mouse);
                self.apply_event_result(result)
            }
            MouseEvent::Move { .. } => {
                let captured = self.pointer_capture?;
                let result = self.route_mouse_event_to(captured, mouse);
                self.apply_event_result(result)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let captured = self.pointer_capture.take()?;
                let release_target = self.hit_test(position);

                if release_target == Some(captured) {
                    let result = self.route_mouse_event_to(captured, mouse);
                    return self.apply_event_result(result);
                }

                self.cancel_pointer_interaction_for(captured);
                None
            }
            MouseEvent::ScrollUp { position } | MouseEvent::ScrollDown { position } => {
                if let Some(focus_target) = self.resolve_focus_target(position) {
                    self.change_focus(Some(focus_target));
                }
                let target = self.hit_test(position)?;
                let result = self.route_mouse_event_to(target, mouse);
                self.apply_event_result(result)
            }
            MouseEvent::Down { .. } | MouseEvent::Up { .. } => None,
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        let modal_child = self.modal_child;
        for child in &mut self.children {
            if modal_child.is_some_and(|modal| child.id() != modal) {
                continue;
            }
            let result = child.route_event_to(target, event);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
    }

    fn route_mouse_event_to(&mut self, target: WidgetId, mouse: MouseEvent) -> EventResult {
        let content_bounds = self.content_bounds();
        let parent_origin = self.bounds.origin;
        let modal_child = self.modal_child;
        for child in &mut self.children {
            if modal_child.is_some_and(|modal| child.id() != modal) {
                continue;
            }
            let result = child.route_mouse_event_to(target, mouse, parent_origin, content_bounds);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
    }

    fn apply_event_result(&mut self, result: EventResult) -> Option<CommandId> {
        if let Some(focus_target) = result.focus() {
            self.change_focus(Some(focus_target));
        }

        if let Some(feedback) = result.feedback() {
            self.apply_feedback_update(feedback.clone());
        }

        if result.should_record_history() {
            self.record_all_history_inputs();
        }

        let command = result.command_id();
        if let Some(command) = command {
            return self.handle_command_output(command);
        }
        None
    }

    fn apply_feedback_update(&mut self, update: FeedbackUpdate) {
        match update {
            FeedbackUpdate::Set(feedback) => self.feedback = Some(feedback),
            FeedbackUpdate::ClearFrom(source) => {
                if self
                    .feedback
                    .as_ref()
                    .is_some_and(|feedback| feedback.source() == Some(source))
                {
                    self.feedback = None;
                }
            }
        }
    }

    fn handle_internal_window_command(&mut self, command: CommandId) -> bool {
        let Some(focused) = self.focused else {
            return false;
        };

        let target_index = self
            .children
            .iter()
            .position(|child| child.contains_id(focused));

        let Some(target_index) = target_index else {
            return false;
        };

        match command {
            CM_CLOSE => {
                if matches!(
                    self.children.get(target_index),
                    Some(WidgetNode::Window(_) | WidgetNode::EditWindow(_))
                ) {
                    self.children.remove(target_index);
                    return true;
                }
                false
            }
            CM_ZOOM => match self.children.get_mut(target_index) {
                Some(WidgetNode::Window(window)) => {
                    window.toggle_zoom();
                    true
                }
                Some(WidgetNode::EditWindow(edit_window)) => {
                    edit_window.window.toggle_zoom();
                    edit_window.sync_editor_scrollbars();
                    true
                }
                _ => false,
            },
            CM_RESIZE => match self.children.get_mut(target_index) {
                Some(WidgetNode::Window(window)) => {
                    window.begin_keyboard_drag();
                    true
                }
                Some(WidgetNode::EditWindow(edit_window)) => {
                    edit_window.window.begin_keyboard_drag();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn route_command_to(&mut self, target: WidgetId, command: CommandId) -> EventResult {
        let modal_child = self.modal_child;
        for child in &mut self.children {
            if modal_child.is_some_and(|modal| child.id() != modal) {
                continue;
            }
            let result = child.route_command_to(target, command, &mut self.clipboard);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
    }

    fn command_enabled_for_children(
        children: &[WidgetNode],
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        children
            .iter()
            .find_map(|child| child.command_enabled_for(target, command, clipboard_available))
    }

    fn is_command_enabled_for_children(
        children: &[WidgetNode],
        focused: Option<WidgetId>,
        clipboard_available: bool,
        command: CommandId,
    ) -> bool {
        match command {
            CM_CUT | CM_COPY | CM_PASTE | CM_UNDO | CM_REDO => focused
                .and_then(|target| {
                    Self::command_enabled_for_children(
                        children,
                        target,
                        command,
                        clipboard_available,
                    )
                })
                .unwrap_or(false),
            _ => true,
        }
    }

    fn handle_command_output(&mut self, command: CommandId) -> Option<CommandId> {
        // FV popups are transient command surfaces: once a command is chosen,
        // the menu chrome should disappear whether the command is consumed
        // internally or bubbles out to the application.
        self.reset_menu_state();

        if command == CM_RECORD_HISTORY {
            self.record_all_history_inputs();
            return None;
        }

        if command == CM_FILE_HISTORY {
            if let Some(focused) = self.focused {
                if self.open_history_for_input(focused) {
                    return None;
                }
            }
        }

        if command == CM_OPEN_DROP_DOWN {
            if let Some(focused) = self.focused {
                if self.open_drop_down(focused) {
                    return None;
                }
            }
        }

        if self.handle_internal_window_command(command) {
            self.ensure_focus();
            return None;
        }

        if let Some(focused) = self.focused {
            let result = self.route_command_to(focused, command);
            if result.is_handled() {
                return self.apply_event_result(result);
            }
        }

        Some(command)
    }

    fn try_open_history_from_focused_input(&mut self, event: &Event) -> bool {
        let Event::Key(KeyEvent {
            code: KeyCode::Down,
            modifiers,
        }) = event
        else {
            return false;
        };
        if *modifiers != Modifiers::default() {
            return false;
        }

        self.focused
            .is_some_and(|focused| self.open_history_for_input(focused))
    }

    fn open_history_for_input(&mut self, input_id: WidgetId) -> bool {
        let Some(history) = self.find_history_for_input(input_id) else {
            return false;
        };

        let current_text = self.input_line_text(input_id).unwrap_or_default();
        self.history_add(history.history_id, &current_text);
        let items = self
            .history_store
            .get(&history.history_id)
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            return false;
        }
        let Some(input_bounds) = self.find_input_line_bounds(input_id) else {
            return false;
        };

        self.pointer_capture = None;
        self.history_popup_target = Some(PopupTarget::HistoryInput(history.linked_input));
        let initial_selected = usize::from(items.len() > 1);
        self.history_popup = Some(HistoryWindow::new(
            self.history_popup_bounds(input_bounds),
            history.linked_input,
            history.history_id,
            history.help_ctx,
            items,
            initial_selected,
            &self.theme,
        ));
        true
    }

    fn open_drop_down(&mut self, drop_down_id: WidgetId) -> bool {
        let Some(drop_down) = self.find_drop_down(drop_down_id) else {
            return false;
        };
        if drop_down.items.is_empty() {
            return false;
        }

        self.pointer_capture = None;
        self.history_popup_target = Some(PopupTarget::DropDown(drop_down.widget_id));
        self.history_popup = Some(HistoryWindow::new(
            self.history_popup_bounds(drop_down.bounds),
            drop_down.widget_id,
            0,
            drop_down.help_ctx,
            drop_down.items,
            drop_down.selected,
            &self.theme,
        ));
        true
    }

    fn handle_history_popup_event(&mut self, event: &Event) -> EventDispatch {
        let Some(window) = self.history_popup.as_mut() else {
            return EventDispatch::Continue;
        };

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            })
            | Event::Command(CM_CANCEL) => self.cancel_history_popup(),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            })
            | Event::Command(CM_OK) => self.accept_history_popup_selection(),
            Event::Key(key) => {
                window.last_clicked_item = None;
                let result = window.viewer.route_event(&Event::Key(*key));
                EventDispatch::Consumed(self.apply_event_result(result))
            }
            Event::Mouse(mouse) => self.handle_history_popup_mouse(*mouse),
            _ => EventDispatch::Consumed(None),
        }
    }

    fn handle_history_popup_mouse(&mut self, mouse: MouseEvent) -> EventDispatch {
        let Some(window) = self.history_popup.as_mut() else {
            return EventDispatch::Continue;
        };
        let absolute_bounds = window
            .bounds
            .translate(self.bounds.origin.x, self.bounds.origin.y);
        let close_bounds = window.close_button_bounds(self.bounds.origin);
        let inner_clip = Rect::new(
            absolute_bounds.left() + 1,
            absolute_bounds.top() + 1,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let close_hit = match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => close_bounds.contains(position),
        };
        let list_hit = match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => {
                window
                    .viewer
                    .hit_test(position, absolute_bounds.origin, inner_clip)
            }
        };
        let clicked_item = match mouse {
            MouseEvent::Down { position, .. } | MouseEvent::Up { position, .. } => {
                window.clicked_item_at(position, self.bounds.origin)
            }
            MouseEvent::Move { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } if close_hit => {
                window.last_clicked_item = None;
                window.close_pressed = true;
                EventDispatch::Consumed(None)
            }
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } if list_hit => {
                window.pointer_capture = true;
                if clicked_item.is_none() {
                    window.last_clicked_item = None;
                }
                let _ = window
                    .viewer
                    .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                EventDispatch::Consumed(None)
            }
            MouseEvent::Move { .. } if window.close_pressed => {
                window.close_pressed = close_hit;
                EventDispatch::Consumed(None)
            }
            MouseEvent::Move { .. } if window.pointer_capture => {
                let _ = window
                    .viewer
                    .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                EventDispatch::Consumed(None)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } if window.close_pressed => {
                let should_close = close_hit;
                window.close_pressed = false;
                if should_close {
                    self.history_popup = None;
                    self.history_popup_target = None;
                }
                EventDispatch::Consumed(None)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } if window.pointer_capture => {
                window.pointer_capture = false;
                if list_hit {
                    window
                        .viewer
                        .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                    if let Some(item) = clicked_item {
                        if window.last_clicked_item == Some(item) {
                            return self.accept_history_popup_selection();
                        }
                        window.last_clicked_item = Some(item);
                    } else {
                        window.last_clicked_item = None;
                    }
                } else {
                    window.viewer.cancel_pointer_interaction();
                    window.last_clicked_item = None;
                }
                EventDispatch::Consumed(None)
            }
            MouseEvent::ScrollUp { .. } | MouseEvent::ScrollDown { .. } if list_hit => {
                window.last_clicked_item = None;
                let _ = window
                    .viewer
                    .route_mouse_event(mouse, absolute_bounds.origin, inner_clip);
                EventDispatch::Consumed(None)
            }
            MouseEvent::Down { .. }
            | MouseEvent::Up { .. }
            | MouseEvent::Move { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => EventDispatch::Consumed(None),
        }
    }

    fn accept_history_popup_selection(&mut self) -> EventDispatch {
        let Some(window) = self.history_popup.take() else {
            return EventDispatch::Continue;
        };
        let target = self.history_popup_target.take();
        match target {
            Some(PopupTarget::HistoryInput(linked_input)) => {
                let selection = window.selection().map(ToOwned::to_owned);
                if let Some(selection) = selection {
                    self.apply_input_line_text(linked_input, &selection);
                    self.change_focus(Some(linked_input));
                }
            }
            Some(PopupTarget::DropDown(drop_down_id)) => {
                if let Some(selected) = window.viewer().selected() {
                    self.apply_drop_down_selection(drop_down_id, selected);
                    self.change_focus(Some(drop_down_id));
                }
            }
            None => {}
        }
        EventDispatch::Consumed(None)
    }

    fn cancel_history_popup(&mut self) -> EventDispatch {
        self.history_popup = None;
        self.history_popup_target = None;
        EventDispatch::Consumed(None)
    }

    fn find_history_for_input(&self, input_id: WidgetId) -> Option<HistorySpec> {
        self.children.iter().find_map(|child| {
            child.history_spec_for_linked_input(input_id, self.bounds.origin, self.content_bounds())
        })
    }

    fn all_history_specs(&self) -> Vec<HistorySpec> {
        let mut specs = Vec::new();
        for child in &self.children {
            child.collect_history_specs(&mut specs, self.bounds.origin, self.content_bounds());
        }
        specs
    }

    fn find_drop_down(&self, drop_down_id: WidgetId) -> Option<DropDownPopupData> {
        self.children.iter().find_map(|child| {
            child.drop_down_popup_data(drop_down_id, self.bounds.origin, self.content_bounds())
        })
    }

    fn find_input_line_bounds(&self, input_id: WidgetId) -> Option<Rect> {
        self.children.iter().find_map(|child| {
            child.input_line_bounds_for(input_id, self.bounds.origin, self.content_bounds())
        })
    }

    fn input_line_text(&self, target: WidgetId) -> Option<String> {
        self.children
            .iter()
            .find_map(|child| child.input_line_text_owned(target))
    }

    fn radio_buttons_selected(&self, target: WidgetId) -> Option<usize> {
        self.children
            .iter()
            .find_map(|child| child.radio_buttons_selected_owned(target))
    }

    fn check_boxes_checked_mask(&self, target: WidgetId) -> Option<u32> {
        self.children
            .iter()
            .find_map(|child| child.check_boxes_checked_mask_owned(target))
    }

    fn apply_input_line_text(&mut self, target: WidgetId, text: &str) {
        for child in &mut self.children {
            if let Some(feedback) = child.set_input_line_text(target, text) {
                if let Some(feedback) = feedback {
                    self.apply_feedback_update(feedback);
                }
                return;
            }
        }
    }

    fn apply_drop_down_selection(&mut self, target: WidgetId, selected: usize) {
        for child in &mut self.children {
            if child.set_drop_down_selected(target, selected) {
                return;
            }
        }
    }

    fn record_history_for_input(&mut self, input_id: WidgetId) {
        let Some(history) = self.find_history_for_input(input_id) else {
            return;
        };
        if let Some(text) = self.input_line_text(input_id) {
            self.history_add(history.history_id, &text);
        }
    }

    fn record_all_history_inputs(&mut self) {
        let specs = self.all_history_specs();
        for spec in specs {
            if let Some(text) = self.input_line_text(spec.linked_input) {
                self.history_add(spec.history_id, &text);
            }
        }
    }

    fn history_add(&mut self, history_id: u16, text: &str) {
        if text.is_empty() {
            return;
        }

        let entries = self.history_store.entry(history_id).or_default();
        entries.retain(|entry| entry != text);
        entries.insert(0, text.to_string());
    }

    fn history_popup_bounds(&self, input_bounds: Rect) -> Rect {
        let content = self.content_bounds();
        let width = (input_bounds.size.width + 2).min(content.size.width.max(1));
        let height = 8.min(content.size.height.max(1));
        let mut x = input_bounds.left() - 1;
        let mut y = input_bounds.top() - 1;

        if x + width as i32 > content.right() {
            x = content.right() - width as i32;
        }
        if y + height as i32 > content.bottom() {
            y = content.bottom() - height as i32;
        }
        x = x.max(content.left());
        y = y.max(content.top());

        Rect::new(x, y, width, height)
    }

    fn content_bounds(&self) -> Rect {
        let top_offset = if self.menu_bar.is_some() && self.bounds.size.height > 0 {
            1
        } else {
            0
        };
        let bottom_offset = if self.status_line.is_some() && self.bounds.size.height > 0 {
            1
        } else {
            0
        };

        Rect::new(
            self.bounds.left(),
            self.bounds.top() + top_offset,
            self.bounds.size.width,
            self.bounds
                .size
                .height
                .saturating_sub((top_offset + bottom_offset) as u16),
        )
    }

    fn menu_bar_bounds(&self) -> Rect {
        Rect::new(
            self.bounds.left(),
            self.bounds.top(),
            self.bounds.size.width,
            1,
        )
    }

    fn status_line_bounds(&self) -> Rect {
        Rect::new(
            self.bounds.left(),
            self.bounds.bottom() - 1,
            self.bounds.size.width,
            1,
        )
    }

    fn current_help_ctx(&self) -> HelpContext {
        if let Some(history_popup) = &self.history_popup {
            return history_popup.help_ctx();
        }
        if let Some(help_ctx) = self.menu_popup.as_ref().and_then(MenuPopup::help_ctx) {
            return help_ctx;
        }
        if let Some(help_ctx) = self.menu_bar.as_ref().and_then(MenuBar::active_help_ctx) {
            return help_ctx;
        }

        let Some(focused) = self.focused else {
            return HC_NO_CONTEXT;
        };

        self.children
            .iter()
            .rev()
            .find_map(|child| child.help_ctx_for(focused))
            .unwrap_or(HC_NO_CONTEXT)
    }

    fn handle_status_line_event(&mut self, event: &Event) -> Option<CommandId> {
        let help_ctx = self.current_help_ctx();
        let bounds = self.status_line_bounds();
        let focused = self.focused;
        let clipboard_available = self.clipboard.is_some();
        let children = &self.children;
        let Some(status_line) = self.status_line.as_mut() else {
            return None;
        };

        let result = match event {
            Event::Key(key) => status_line.handle_key_event(*key, help_ctx, &|command| {
                Self::is_command_enabled_for_children(
                    children,
                    focused,
                    clipboard_available,
                    command,
                )
            }),
            Event::Mouse(mouse) => {
                status_line.handle_mouse_event(*mouse, bounds, help_ctx, &|command| {
                    Self::is_command_enabled_for_children(
                        children,
                        focused,
                        clipboard_available,
                        command,
                    )
                })
            }
            _ => EventResult::ignored(),
        };

        if result.is_handled() {
            return self.apply_event_result(result);
        }

        None
    }

    fn handle_menu_bar_event(&mut self, event: &Event) -> EventDispatch {
        let bounds = self.menu_bar_bounds();
        let focused = self.focused;
        let clipboard_available = self.clipboard.is_some();
        let children = &self.children;
        let Some(menu_bar) = self.menu_bar.as_mut() else {
            return EventDispatch::Continue;
        };

        let result = match event {
            Event::Key(key) => menu_bar.handle_key_event(*key, &|command| {
                Self::is_command_enabled_for_children(
                    children,
                    focused,
                    clipboard_available,
                    command,
                )
            }),
            Event::Mouse(mouse) => menu_bar.handle_mouse_event(*mouse, bounds, &|command| {
                Self::is_command_enabled_for_children(
                    children,
                    focused,
                    clipboard_available,
                    command,
                )
            }),
            _ => MenuBarAction::Ignored,
        };

        self.apply_menu_bar_action(result, bounds)
    }

    fn handle_menu_popup_event(&mut self, event: &Event) -> Option<PopupDispatch> {
        let popup_index = match event {
            Event::Key(_) => self.menu_popup.len().checked_sub(1)?,
            Event::Mouse(mouse) => {
                let position = Self::mouse_position(*mouse);
                if let Some(index) = self.menu_popup.rposition_contains(position) {
                    index
                } else if matches!(mouse, MouseEvent::Move { .. })
                    && self.popup_bridge_contains(position)
                {
                    return Some(PopupDispatch::Consumed(None));
                } else {
                    return Some(match mouse {
                        MouseEvent::Down { .. } | MouseEvent::Up { .. } => self.apply_popup_action(
                            self.menu_popup.len().saturating_sub(1),
                            PopupAction::CloseAndContinue,
                        ),
                        MouseEvent::Move { .. }
                        | MouseEvent::ScrollUp { .. }
                        | MouseEvent::ScrollDown { .. } => PopupDispatch::Consumed(None),
                    });
                }
            }
            _ => return Some(PopupDispatch::Consumed(None)),
        };

        let focused = self.focused;
        let clipboard_available = self.clipboard.is_some();
        let children = &self.children;

        let action = {
            let Some(menu_popup) = self.menu_popup.get_mut(popup_index) else {
                return None;
            };
            match event {
                Event::Key(key) => menu_popup.handle_key_event(*key, &|command| {
                    Self::is_command_enabled_for_children(
                        children,
                        focused,
                        clipboard_available,
                        command,
                    )
                }),
                Event::Mouse(mouse) => menu_popup.handle_mouse_event(*mouse, &|command| {
                    Self::is_command_enabled_for_children(
                        children,
                        focused,
                        clipboard_available,
                        command,
                    )
                }),
                _ => PopupAction::Ignored,
            }
        };

        Some(self.apply_popup_action(popup_index, action))
    }

    fn popup_bridge_contains(&self, position: Point) -> bool {
        for child_index in 1..self.menu_popup.len() {
            let Some(parent_popup) = self.menu_popup.get(child_index - 1) else {
                continue;
            };
            let Some(child_popup) = self.menu_popup.get(child_index) else {
                continue;
            };
            let Some(item_index) = parent_popup.active_submenu_index() else {
                continue;
            };
            let Some(item_bounds) = parent_popup.item_bounds(item_index) else {
                continue;
            };

            let left = item_bounds.right() - 1;
            let right = child_popup.bounds.left();
            if right <= left {
                continue;
            }

            let top = item_bounds.top().min(child_popup.bounds.top()) - 1;
            let bottom = item_bounds.bottom().max(child_popup.bounds.bottom()) + 1;
            if position.x >= left && position.x < right && position.y >= top && position.y < bottom
            {
                return true;
            }
        }

        false
    }

    fn mouse_position(mouse: MouseEvent) -> Point {
        match mouse {
            MouseEvent::Down { position, .. }
            | MouseEvent::Up { position, .. }
            | MouseEvent::Move { position }
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => position,
        }
    }

    fn reset_menu_state(&mut self) {
        self.menu_popup.clear();
        if let Some(menu_bar) = self.menu_bar.as_mut() {
            menu_bar.deactivate();
        }
    }

    fn apply_menu_bar_action(&mut self, action: MenuBarAction, bounds: Rect) -> EventDispatch {
        match action {
            MenuBarAction::Ignored => EventDispatch::Continue,
            MenuBarAction::Handled => EventDispatch::Consumed(None),
            MenuBarAction::Close => {
                self.reset_menu_state();
                EventDispatch::Consumed(None)
            }
            MenuBarAction::Command(command) => {
                EventDispatch::Consumed(self.handle_command_output(command))
            }
            MenuBarAction::OpenPopup(index) => {
                self.open_popup_for_menu_index(index, bounds);
                EventDispatch::Consumed(None)
            }
        }
    }

    fn apply_popup_action(&mut self, popup_index: usize, action: PopupAction) -> PopupDispatch {
        match action {
            PopupAction::Ignored => PopupDispatch::Consumed(None),
            PopupAction::Handled => {
                self.menu_popup.truncate(popup_index + 1);
                PopupDispatch::Consumed(None)
            }
            PopupAction::Command(command) => {
                PopupDispatch::Consumed(self.handle_command_output(command))
            }
            PopupAction::Close => {
                self.menu_popup.truncate(popup_index);
                PopupDispatch::Consumed(None)
            }
            PopupAction::CloseAndContinue => {
                self.reset_menu_state();
                PopupDispatch::Continue
            }
            PopupAction::OpenSubMenu(item_index) => {
                self.open_child_popup_for_item(popup_index, item_index);
                PopupDispatch::Consumed(None)
            }
            PopupAction::NavigateLeft => {
                if popup_index == 0 {
                    let bounds = self.menu_bar_bounds();
                    if let Some(menu_bar) = self.menu_bar.as_mut() {
                        let focused = self.focused;
                        let clipboard_available = self.clipboard.is_some();
                        let children = &self.children;
                        menu_bar.activate_relative(-1, &|command| {
                            Self::is_command_enabled_for_children(
                                children,
                                focused,
                                clipboard_available,
                                command,
                            )
                        });
                        if let Some(index) = menu_bar.active_index {
                            self.open_popup_for_menu_index(index, bounds);
                        }
                    }
                } else {
                    self.menu_popup.truncate(popup_index);
                }
                PopupDispatch::Consumed(None)
            }
            PopupAction::NavigateRight => {
                let has_submenu = self
                    .menu_popup
                    .get(popup_index)
                    .and_then(MenuPopup::active_submenu_index);
                if let Some(item_index) = has_submenu {
                    self.open_child_popup_for_item(popup_index, item_index);
                } else if popup_index == 0 {
                    let bounds = self.menu_bar_bounds();
                    if let Some(menu_bar) = self.menu_bar.as_mut() {
                        let focused = self.focused;
                        let clipboard_available = self.clipboard.is_some();
                        let children = &self.children;
                        menu_bar.activate_relative(1, &|command| {
                            Self::is_command_enabled_for_children(
                                children,
                                focused,
                                clipboard_available,
                                command,
                            )
                        });
                        if let Some(index) = menu_bar.active_index {
                            self.open_popup_for_menu_index(index, bounds);
                        }
                    }
                }
                PopupDispatch::Consumed(None)
            }
        }
    }

    fn open_popup_for_menu_index(&mut self, index: usize, bounds: Rect) {
        let Some(menu_bar) = self.menu_bar.as_ref() else {
            return;
        };
        let Some(item) = menu_bar.item(index) else {
            return;
        };
        let Some(items) = item.submenu_items() else {
            self.menu_popup.clear();
            return;
        };
        let Some(item_bounds) = menu_bar.item_bounds(index, bounds) else {
            return;
        };

        self.menu_popup.clear();
        let mut popup = MenuPopup::reposition_below(item_bounds, self.content_bounds(), items);
        popup.apply_theme(&self.theme);
        self.menu_popup.push(popup);
    }

    fn open_child_popup_for_item(&mut self, popup_index: usize, item_index: usize) {
        let Some(parent_popup) = self.menu_popup.get(popup_index) else {
            return;
        };
        let Some(item) = parent_popup.items.get(item_index) else {
            return;
        };
        let Some(items) = item.submenu_items() else {
            self.menu_popup.truncate(popup_index + 1);
            return;
        };
        let Some(item_bounds) = parent_popup.item_bounds(item_index) else {
            return;
        };

        let mut popup = MenuPopup::reposition_right(item_bounds, self.content_bounds(), items);
        popup.apply_theme(&self.theme);
        self.menu_popup.truncate(popup_index + 1);
        self.menu_popup.push(popup);
    }

    fn hit_test(&self, point: Point) -> Option<WidgetId> {
        self.iter_active_children()
            .rev()
            .find_map(|child| child.hit_test(point, self.bounds.origin, self.content_bounds()))
    }

    fn resolve_focus_target(&self, point: Point) -> Option<WidgetId> {
        self.iter_active_children().rev().find_map(|child| {
            child.focus_target_at(point, self.bounds.origin, self.content_bounds())
        })
    }

    fn cancel_pointer_interaction(&mut self) {
        if let Some(target) = self.pointer_capture.take() {
            self.cancel_pointer_interaction_for(target);
        }
    }

    fn cancel_pointer_interaction_for(&mut self, target: WidgetId) {
        let modal_child = self.modal_child;
        for child in &mut self.children {
            if modal_child.is_some_and(|modal| child.id() != modal) {
                continue;
            }
            if child.cancel_pointer_interaction(target) {
                return;
            }
        }
    }

    fn handle_modal_event(&mut self, event: &Event) -> EventDispatch {
        if let Event::Command(command) = event {
            if let Some(focused) = self.focused {
                let result = self.route_command_to(focused, *command);
                if result.is_handled() {
                    return EventDispatch::Consumed(self.apply_event_result(result));
                }
            }
            return EventDispatch::Consumed(self.handle_command_output(*command));
        }

        if let Event::Mouse(mouse) = event {
            return self
                .handle_mouse_event(*mouse)
                .map_or(EventDispatch::Consumed(None), |command| {
                    EventDispatch::Consumed(Some(command))
                });
        }

        if let Some(focus_target) = self.handle_label_hotkey(event) {
            self.change_focus(Some(focus_target));
            return EventDispatch::Consumed(None);
        }

        if let Some(focused) = self.focused {
            let focused_result = self.route_event_to(focused, event);
            if focused_result.is_handled() {
                return EventDispatch::Consumed(self.apply_event_result(focused_result));
            }
        }

        if self.try_open_history_from_focused_input(event) {
            return EventDispatch::Consumed(None);
        }

        if self.handle_focus_navigation(event) {
            return EventDispatch::Consumed(None);
        }

        EventDispatch::Consumed(None)
    }

    fn iter_active_children(&self) -> impl DoubleEndedIterator<Item = &WidgetNode> {
        self.children
            .iter()
            .filter(move |child| self.modal_child.is_none_or(|modal| child.id() == modal))
    }
}

/// A scrolling text viewport with FV-style `Delta`/`Limit` state.
///
/// In Pascal, `TScroller` is the reusable ancestor that reacts to scrollbar
/// changes and keeps the visible origin (`Delta`) separate from the total
/// content extent (`Limit`). This first Rust version uses scrollable text as a
/// concrete payload, but it keeps the same state model so later owner-drawn or
/// editor-style scrollers can grow from the same runtime seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scroller {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    lines: Vec<String>,
    delta: Point,
    limit: Point,
    bind_horizontal_standard_scrollbar: bool,
    bind_vertical_standard_scrollbar: bool,
    style: Themed<Style>,
}

impl Scroller {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        let mut scroller = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            lines: Vec::new(),
            delta: Point::new(0, 0),
            limit: Point::new(0, 0),
            bind_horizontal_standard_scrollbar: false,
            bind_vertical_standard_scrollbar: false,
            style: Themed::new(theme.desktop_controls.static_text_style),
        };
        scroller.set_text(text);
        scroller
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
    pub const fn with_horizontal_standard_scrollbar(mut self) -> Self {
        self.bind_horizontal_standard_scrollbar = true;
        self
    }

    #[must_use]
    pub const fn with_vertical_standard_scrollbar(mut self) -> Self {
        self.bind_vertical_standard_scrollbar = true;
        self
    }

    #[must_use]
    pub const fn with_standard_scrollbars(mut self) -> Self {
        self.bind_horizontal_standard_scrollbar = true;
        self.bind_vertical_standard_scrollbar = true;
        self
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.lines = text.lines().map(str::to_owned).collect();
        if text.is_empty() {
            self.lines.push(String::new());
        } else if text.ends_with('\n') {
            self.lines.push(String::new());
        }
        self.recalculate_limit();
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.static_text_style);
    }

    fn binds_standard_scrollbars(&self) -> bool {
        self.bind_horizontal_standard_scrollbar || self.bind_vertical_standard_scrollbar
    }

    fn horizontal_scrollbar_params(&self) -> Option<(i32, i32, i32, i32, i32)> {
        self.bind_horizontal_standard_scrollbar.then(|| {
            (
                self.delta.x,
                0,
                self.max_delta_x(),
                (self.bounds.size.width.saturating_sub(1) as i32).max(1),
                1,
            )
        })
    }

    fn vertical_scrollbar_params(&self) -> Option<(i32, i32, i32, i32, i32)> {
        self.bind_vertical_standard_scrollbar.then(|| {
            (
                self.delta.y,
                0,
                self.max_delta_y(),
                (self.bounds.size.height.saturating_sub(1) as i32).max(1),
                1,
            )
        })
    }

    fn apply_standard_scrollbar_values(&mut self, horizontal: Option<i32>, vertical: Option<i32>) {
        let x = if self.bind_horizontal_standard_scrollbar {
            horizontal.unwrap_or(0)
        } else {
            self.delta.x
        };
        let y = if self.bind_vertical_standard_scrollbar {
            vertical.unwrap_or(0)
        } else {
            self.delta.y
        };
        self.scroll_to(x, y);
    }

    fn resize_to_fit_content_area(&mut self, content_size: crate::core::Size) {
        let available_width =
            (content_size.width as i32 - self.bounds.origin.x.max(0)).max(1) as u16;
        let available_height =
            (content_size.height as i32 - self.bounds.origin.y.max(0)).max(1) as u16;
        self.bounds.size = crate::core::Size::new(available_width, available_height);
        self.recalculate_limit();
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        // `TScroller` itself primarily reacts to scrollbar notifications.
        // We keep direct key handling intentionally small here and leave most
        // keyboard scrolling to bound scrollbars or future concrete scrollers.
        match event {
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_by(0, -self.vertical_page_step());
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_by(0, self.vertical_page_step());
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_to(self.delta.x, 0);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if *modifiers == Modifiers::default() && !self.bind_vertical_standard_scrollbar => {
                let _ = self.scroll_to(self.delta.x, self.max_delta_y());
                EventResult::handled()
            }
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => EventResult::handled(),
            MouseEvent::ScrollUp { position } if hit_bounds.contains(position) => {
                let _ = self.scroll_by(0, -1);
                EventResult::handled()
            }
            MouseEvent::ScrollDown { position } if hit_bounds.contains(position) => {
                let _ = self.scroll_by(0, 1);
                EventResult::handled()
            }
            _ => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id)
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        for y in absolute_bounds.top()..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", self.style.resolve()),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let vertical_offset = self.delta.y.max(0) as usize;
        let horizontal_offset = self.delta.x.max(0) as usize;
        let visible_height = absolute_bounds.size.height as usize;
        let visible_width = absolute_bounds.size.width as usize;

        for (row, line) in self
            .lines
            .iter()
            .skip(vertical_offset)
            .take(visible_height)
            .enumerate()
        {
            let visible_text: String = line
                .chars()
                .skip(horizontal_offset)
                .take(visible_width)
                .collect();
            surface.write_text(
                Point::new(absolute_bounds.left(), absolute_bounds.top() + row as i32),
                &visible_text,
                self.style.resolve(),
                surface_origin,
                clipped_bounds,
            );
        }
    }

    fn recalculate_limit(&mut self) {
        let max_width = self
            .lines
            .iter()
            .map(|line| line.chars().count() as i32)
            .max()
            .unwrap_or(0);
        self.limit = Point::new(max_width, self.lines.len() as i32);
        let _ = self.scroll_to(self.delta.x, self.delta.y);
    }

    fn scroll_by(&mut self, dx: i32, dy: i32) -> bool {
        self.scroll_to(self.delta.x + dx, self.delta.y + dy)
    }

    fn scroll_to(&mut self, x: i32, y: i32) -> bool {
        let clamped = Point::new(
            x.clamp(0, self.max_delta_x()),
            y.clamp(0, self.max_delta_y()),
        );
        if clamped == self.delta {
            return false;
        }
        self.delta = clamped;
        true
    }

    fn max_delta_x(&self) -> i32 {
        (self.limit.x - self.bounds.size.width as i32).max(0)
    }

    fn max_delta_y(&self) -> i32 {
        (self.limit.y - self.bounds.size.height as i32).max(0)
    }

    fn vertical_page_step(&self) -> i32 {
        (self.bounds.size.height.saturating_sub(1) as i32).max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    id: WidgetId,
    bounds: Rect,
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
    horizontal_scrollbar: Option<StandardScrollBar>,
    vertical_scrollbar: Option<StandardScrollBar>,
    style: Themed<Style>,
    focused_style: Themed<Style>,
    selection_style: Themed<Style>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EditorSnapshot {
    lines: Vec<String>,
    cursor: Point,
    selection_anchor: Option<Point>,
    delta: Point,
    modified: bool,
}

impl Editor {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        let mut editor = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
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
            horizontal_scrollbar: None,
            vertical_scrollbar: None,
            style: Themed::new(theme.window_controls.editor.normal_style),
            focused_style: Themed::new(theme.window_controls.editor.focused_style),
            selection_style: Themed::new(theme.window_controls.editor.selection_style),
        };
        editor.set_text(text);
        editor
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
        ));
        self.sync_scrollbars();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.vertical_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::vertical(),
            &Theme::default(),
        ));
        self.sync_scrollbars();
        self
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn set_text_content(&mut self, text: impl Into<String>) {
        self.set_text(text);
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.editor.normal_style);
        self.focused_style
            .apply_theme(controls.editor.focused_style);
        self.selection_style
            .apply_theme(controls.editor.selection_style);
    }

    fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.apply_control_theme(controls);
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme(theme);
        }
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme(theme);
        }
    }

    fn selected_text(&self) -> Option<String> {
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

    fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            lines: self.lines.clone(),
            cursor: self.cursor,
            selection_anchor: self.selection_anchor,
            delta: self.delta,
            modified: self.modified,
        }
    }

    fn handle_command(
        &mut self,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match command {
            CM_CUT => {
                let Some(clipped) = self.selected_text() else {
                    return EventResult::handled();
                };
                self.clipboard = Some(clipped.clone());
                *clipboard = Some(clipped);
                self.push_undo_checkpoint();
                let _ = self.delete_selection_if_any_raw();
                EventResult::handled()
            }
            CM_COPY => {
                if let Some(text) = self.selected_text() {
                    self.clipboard = Some(text.clone());
                    *clipboard = Some(text);
                }
                EventResult::handled()
            }
            CM_PASTE => {
                let Some(text) = clipboard.clone().or_else(|| self.clipboard.clone()) else {
                    return EventResult::handled();
                };
                self.clipboard = Some(text.clone());
                self.push_undo_checkpoint();
                self.insert_text_raw(&text);
                EventResult::handled()
            }
            CM_UNDO => {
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
            CM_REDO => {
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

    fn command_enabled_for(&self, command: CommandId, clipboard_available: bool) -> bool {
        match command {
            CM_CUT | CM_COPY => self.has_selection(),
            CM_PASTE => clipboard_available || self.clipboard.is_some(),
            CM_UNDO => self.can_undo(),
            CM_REDO => self.can_redo(),
            _ => false,
        }
    }

    fn restore_snapshot(&mut self, state: EditorSnapshot) {
        self.lines = state.lines;
        self.cursor = state.cursor;
        self.selection_anchor = state.selection_anchor;
        self.delta = state.delta;
        self.modified = state.modified;
        self.recalculate_limit();
        self.track_cursor();
    }

    fn push_undo_checkpoint(&mut self) {
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    fn can_undo(&self) -> bool {
        self.undo_stack.len() > 1
    }

    fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    fn maybe_keep_initial_undo_state(&mut self) {
        if self.undo_stack.is_empty() {
            self.undo_stack.push(self.snapshot());
        }
    }

    fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.lines = text.lines().map(str::to_owned).collect();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        } else if text.ends_with('\n') {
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
    }

    fn resize_to_fit_content_area(&mut self, content_size: crate::core::Size) {
        self.bounds.size = content_size;
        self.recalculate_limit();
        self.track_cursor();
    }

    fn horizontal_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        (
            self.delta.x,
            0,
            self.max_delta_x(),
            (self.viewport_size().width.saturating_sub(1) as i32).max(1),
            1,
        )
    }

    fn vertical_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        (
            self.delta.y,
            0,
            self.max_delta_y(),
            (self.viewport_size().height.saturating_sub(1) as i32).max(1),
            1,
        )
    }

    fn apply_standard_scrollbar_values(&mut self, horizontal: Option<i32>, vertical: Option<i32>) {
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

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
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
                    'x' => EventResult::command(CM_CUT),
                    'c' => EventResult::command(CM_COPY),
                    'v' => EventResult::command(CM_PASTE),
                    'z' => EventResult::command(CM_UNDO),
                    'y' => EventResult::command(CM_REDO),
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
            }) if *modifiers == Modifiers::default() => {
                self.insert_text("    ");
                EventResult::handled()
            }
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

    fn route_mouse_event_to(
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
            MouseEvent::Move { position }
                if content_hit_bounds.is_some_and(|bounds| bounds.contains(position)) =>
            {
                if self.selection_anchor.is_some() {
                    self.set_cursor_from_screen(position, content_bounds);
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Move { position } => {
                if self.selection_anchor.is_some() {
                    self.set_cursor_from_screen(position, content_bounds);
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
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

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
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

    fn draw(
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
            for (col, ch) in line
                .chars()
                .skip(self.delta.x.max(0) as usize)
                .take(visible_width)
                .enumerate()
            {
                let doc_x = self.delta.x.max(0) + col as i32;
                let cell_style = if self.is_selected(Point::new(doc_x, doc_y)) {
                    selection_style
                } else {
                    style
                };
                let _ = surface.write_cell(
                    Point::new(
                        content_bounds.left() + col as i32,
                        content_bounds.top() + row as i32,
                    ),
                    Cell::new(ch.to_string(), cell_style),
                    surface_origin,
                    content_clip,
                );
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

    fn text_cursor_position(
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
        let x = content_bounds.left() + self.cursor.x - self.delta.x;
        let y = content_bounds.top() + self.cursor.y - self.delta.y;
        let point = Point::new(x, y);
        visible.contains(point).then_some(point)
    }

    fn cursor_location(&self) -> Point {
        self.cursor
    }

    fn modified(&self) -> bool {
        self.modified
    }

    fn auto_indent(&self) -> bool {
        self.auto_indent
    }

    fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    fn set_cursor_from_screen(&mut self, position: Point, absolute_bounds: Rect) {
        let local_x = (position.x - absolute_bounds.left()).max(0) + self.delta.x;
        let local_y = (position.y - absolute_bounds.top()).max(0) + self.delta.y;
        let line_index = local_y.clamp(0, self.lines.len() as i32 - 1);
        self.cursor.y = line_index;
        self.cursor.x = local_x.clamp(0, self.line_len(line_index));
        self.track_cursor();
    }

    fn move_left(&mut self, extend: bool) {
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

    fn move_right(&mut self, extend: bool) {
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

    fn move_vertical(&mut self, delta_y: i32, extend: bool) {
        self.begin_selection_if_needed(extend);
        self.cursor.y = (self.cursor.y + delta_y).clamp(0, self.lines.len() as i32 - 1);
        self.cursor.x = self.cursor.x.min(self.current_line_len());
        self.finish_selection_if_needed(extend);
        self.track_cursor();
    }

    // User-facing edit entry points create undo checkpoints first. The paired
    // `*_raw` helpers let command handlers and composed edits reuse the same
    // buffer mutation logic without pushing duplicate history states.
    fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.push_undo_checkpoint();
        self.insert_text_raw(text);
    }

    fn insert_text_raw(&mut self, text: &str) {
        let _ = self.delete_selection_if_any_raw();
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
        let byte_index = byte_index_at_char(&self.lines[y], x);
        self.lines[y].insert_str(byte_index, text);
        self.cursor.x += text.chars().count() as i32;
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
    }

    fn insert_newline(&mut self) {
        self.push_undo_checkpoint();
        self.insert_newline_raw();
    }

    fn insert_newline_raw(&mut self) {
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
    }

    fn backspace(&mut self) {
        if !self.can_backspace() {
            return;
        }
        self.push_undo_checkpoint();
        let _ = self.backspace_raw();
    }

    fn backspace_raw(&mut self) -> bool {
        if self.delete_selection_if_any_raw() {
            return true;
        }
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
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
        true
    }

    fn delete(&mut self) {
        if !self.can_delete_forward() {
            return;
        }
        self.push_undo_checkpoint();
        let _ = self.delete_raw();
    }

    fn delete_raw(&mut self) -> bool {
        if self.delete_selection_if_any_raw() {
            return true;
        }
        let y = self.cursor.y as usize;
        let x = self.cursor.x as usize;
        let line_len = self.lines[y].chars().count();
        if x < line_len {
            let start = byte_index_at_char(&self.lines[y], x);
            let end = byte_index_at_char(&self.lines[y], x + 1);
            self.lines[y].replace_range(start..end, "");
        } else if y + 1 < self.lines.len() {
            let next = self.lines.remove(y + 1);
            self.lines[y].push_str(&next);
        } else {
            return false;
        }
        self.modified = true;
        self.recalculate_limit();
        self.track_cursor();
        true
    }

    fn recalculate_limit(&mut self) {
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

    fn begin_selection_if_needed(&mut self, extend: bool) {
        if extend {
            self.selection_anchor.get_or_insert(self.cursor);
        } else {
            self.selection_anchor = None;
        }
    }

    fn finish_selection_if_needed(&mut self, extend: bool) {
        if !extend {
            self.selection_anchor = None;
        } else if !self.has_selection() {
            self.selection_anchor = None;
        }
    }

    fn has_selection(&self) -> bool {
        self.selection_anchor
            .is_some_and(|anchor| anchor != self.cursor)
    }

    fn selection_bounds(&self) -> Option<(Point, Point)> {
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

    fn is_selected(&self, point: Point) -> bool {
        let Some((start, end)) = self.selection_bounds() else {
            return false;
        };
        compare_doc_points(point, start).is_ge() && compare_doc_points(point, end).is_lt()
    }

    fn can_backspace(&self) -> bool {
        self.has_selection() || self.cursor.x > 0 || self.cursor.y > 0
    }

    fn can_delete_forward(&self) -> bool {
        self.has_selection()
            || self.cursor.x < self.current_line_len()
            || (self.cursor.y as usize) + 1 < self.lines.len()
    }

    fn delete_selection_if_any_raw(&mut self) -> bool {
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
        true
    }

    fn track_cursor(&mut self) {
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

    fn line_len(&self, y: i32) -> i32 {
        self.lines[y as usize].chars().count() as i32
    }

    fn current_line_len(&self) -> i32 {
        self.line_len(self.cursor.y)
    }

    fn max_delta_x(&self) -> i32 {
        (self.limit.x - self.viewport_size().width as i32).max(0)
    }

    fn max_delta_y(&self) -> i32 {
        (self.limit.y - self.viewport_size().height as i32).max(0)
    }

    fn page_step_y(&self) -> i32 {
        (self.viewport_size().height.saturating_sub(1) as i32).max(1)
    }

    fn mark_saved(&mut self) {
        self.modified = false;
    }

    fn viewport_size(&self) -> crate::core::Size {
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

    fn content_bounds_in(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            self.viewport_size().width,
            self.viewport_size().height,
        )
    }

    fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom() - 1,
            self.viewport_size().width,
            1,
        )
    }

    fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right() - 1,
            absolute_bounds.top(),
            1,
            self.viewport_size().height,
        )
    }

    fn sync_scrollbars(&mut self) {
        let (h_value, h_min, h_max, h_page_step, h_arrow_step) = self.horizontal_scrollbar_params();
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.set_params(h_value, h_min, h_max, h_page_step, h_arrow_step);
        }
        let (v_value, v_min, v_max, v_page_step, v_arrow_step) = self.vertical_scrollbar_params();
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.set_params(v_value, v_min, v_max, v_page_step, v_arrow_step);
        }
    }
}

pub type Memo = Editor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indicator {
    width: u16,
    location: Point,
    modified: bool,
    auto_indent: bool,
    word_wrap: bool,
}

impl Indicator {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            width: 14,
            location: Point::new(0, 0),
            modified: false,
            auto_indent: false,
            word_wrap: false,
        }
    }

    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    #[must_use]
    pub const fn bounds_in(&self, window_bounds: Rect) -> Rect {
        Rect::new(
            window_bounds.left() + 2,
            window_bounds.bottom() - 1,
            self.width,
            1,
        )
    }

    pub fn set_value(
        &mut self,
        location: Point,
        auto_indent: bool,
        modified: bool,
        word_wrap: bool,
    ) {
        self.location = location;
        self.auto_indent = auto_indent;
        self.modified = modified;
        self.word_wrap = word_wrap;
    }

    #[must_use]
    pub const fn location(&self) -> Point {
        self.location
    }

    #[must_use]
    pub const fn modified(&self) -> bool {
        self.modified
    }

    #[must_use]
    pub const fn auto_indent(&self) -> bool {
        self.auto_indent
    }

    #[must_use]
    pub const fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    fn draw(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
        frame_char: char,
    ) {
        let Some(indicator_clip) = bounds.intersect(clip) else {
            return;
        };

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, bounds.top()),
                Cell::new(frame_char.to_string(), style),
                surface_origin,
                indicator_clip,
            );
        }

        if self.auto_indent {
            let _ = surface.write_cell(
                Point::new(bounds.left(), bounds.top()),
                Cell::new("I", style),
                surface_origin,
                indicator_clip,
            );
        }
        if self.modified {
            let _ = surface.write_cell(
                Point::new(bounds.left() + 1, bounds.top()),
                Cell::new("M", style),
                surface_origin,
                indicator_clip,
            );
        }
        if self.word_wrap {
            let _ = surface.write_cell(
                Point::new(bounds.left() + 2, bounds.top()),
                Cell::new("W", style),
                surface_origin,
                indicator_clip,
            );
        }

        let location_text = format!(" {}:{} ", self.location.y + 1, self.location.x + 1);
        let colon_pos = location_text.find(':').map(|index| index + 1).unwrap_or(1) as i32;
        let start = bounds.left() + 9 - colon_pos;
        surface.write_text(
            Point::new(start, bounds.top()),
            &location_text,
            style,
            surface_origin,
            indicator_clip,
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEditor {
    editor: Editor,
    file_name: Option<PathBuf>,
}

impl FileEditor {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        Self {
            editor: Editor::new(id, bounds, text),
            file_name: None,
        }
    }

    pub fn from_path(id: WidgetId, bounds: Rect, path: impl AsRef<Path>) -> std::io::Result<Self> {
        let normalized = normalize_file_dialog_path(path.as_ref());
        let bytes = fs::read(&normalized)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        Ok(Self {
            editor: Editor::new(id, bounds, text),
            file_name: Some(normalized),
        })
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

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.editor.apply_control_theme(controls);
    }

    fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.editor.apply_theme(theme, controls);
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.editor.route_event_to(target, event)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.editor
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.editor.hit_test(point, parent_origin, clip)
    }

    fn draw(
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

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.editor
            .text_cursor_position(parent_origin, clip, focused)
    }

    fn handle_command(
        &mut self,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match command {
            CM_SAVE => {
                let _ = self.save();
                EventResult::handled()
            }
            CM_SAVE_AS => EventResult::ignored(),
            _ => self.editor.handle_command(command, clipboard),
        }
    }

    fn command_enabled_for(&self, command: CommandId, clipboard_available: bool) -> bool {
        match command {
            CM_SAVE => self.file_name.is_some(),
            CM_SAVE_AS => false,
            _ => self
                .editor
                .command_enabled_for(command, clipboard_available),
        }
    }
}

#[derive(Debug, Clone)]
enum EditWindowBody {
    Editor(Editor),
    FileEditor(FileEditor),
}

impl EditWindowBody {
    const fn id(&self) -> WidgetId {
        match self {
            Self::Editor(editor) => editor.id(),
            Self::FileEditor(file_editor) => file_editor.id(),
        }
    }

    const fn help_ctx(&self) -> HelpContext {
        match self {
            Self::Editor(editor) => editor.help_ctx(),
            Self::FileEditor(file_editor) => file_editor.help_ctx(),
        }
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        match self {
            Self::Editor(editor) => editor.apply_control_theme(controls),
            Self::FileEditor(file_editor) => file_editor.apply_control_theme(controls),
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        match self {
            Self::Editor(editor) => editor.route_event_to(target, event),
            Self::FileEditor(file_editor) => file_editor.route_event_to(target, event),
        }
    }

    fn route_mouse_event_to(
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

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Editor(editor) => editor.hit_test(point, parent_origin, clip),
            Self::FileEditor(file_editor) => file_editor.hit_test(point, parent_origin, clip),
        }
    }

    fn draw(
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

    fn text_cursor_position(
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

    fn handle_command(
        &mut self,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        match self {
            Self::Editor(editor) => editor.handle_command(command, clipboard),
            Self::FileEditor(file_editor) => file_editor.handle_command(command, clipboard),
        }
    }

    fn command_enabled_for(&self, command: CommandId, clipboard_available: bool) -> bool {
        match self {
            Self::Editor(editor) => editor.command_enabled_for(command, clipboard_available),
            Self::FileEditor(file_editor) => {
                file_editor.command_enabled_for(command, clipboard_available)
            }
        }
    }

    fn resize_to_fit_content_area(&mut self, size: crate::core::Size) {
        match self {
            Self::Editor(editor) => editor.resize_to_fit_content_area(size),
            Self::FileEditor(file_editor) => file_editor.editor.resize_to_fit_content_area(size),
        }
    }

    fn horizontal_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        match self {
            Self::Editor(editor) => editor.horizontal_scrollbar_params(),
            Self::FileEditor(file_editor) => file_editor.editor.horizontal_scrollbar_params(),
        }
    }

    fn vertical_scrollbar_params(&self) -> (i32, i32, i32, i32, i32) {
        match self {
            Self::Editor(editor) => editor.vertical_scrollbar_params(),
            Self::FileEditor(file_editor) => file_editor.editor.vertical_scrollbar_params(),
        }
    }

    fn apply_standard_scrollbar_values(&mut self, horizontal: Option<i32>, vertical: Option<i32>) {
        match self {
            Self::Editor(editor) => editor.apply_standard_scrollbar_values(horizontal, vertical),
            Self::FileEditor(file_editor) => {
                file_editor
                    .editor
                    .apply_standard_scrollbar_values(horizontal, vertical);
            }
        }
    }

    fn cursor_location(&self) -> Point {
        match self {
            Self::Editor(editor) => editor.cursor_location(),
            Self::FileEditor(file_editor) => file_editor.editor.cursor_location(),
        }
    }

    fn auto_indent(&self) -> bool {
        match self {
            Self::Editor(editor) => editor.auto_indent(),
            Self::FileEditor(file_editor) => file_editor.editor.auto_indent(),
        }
    }

    fn modified(&self) -> bool {
        match self {
            Self::Editor(editor) => editor.modified(),
            Self::FileEditor(file_editor) => file_editor.editor.modified(),
        }
    }

    fn word_wrap(&self) -> bool {
        match self {
            Self::Editor(editor) => editor.word_wrap(),
            Self::FileEditor(file_editor) => file_editor.editor.word_wrap(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EditWindow {
    window: Window,
    body: EditWindowBody,
    horizontal_scrollbar: StandardScrollBar,
    vertical_scrollbar: StandardScrollBar,
    indicator: Indicator,
    indicator_style: Themed<Style>,
    indicator_drag_style: Themed<Style>,
}

impl EditWindow {
    fn with_body(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        body: EditWindowBody,
    ) -> Self {
        let theme = Theme::default();
        let window = Window::new(id, title, bounds);
        let horizontal_scrollbar =
            StandardScrollBar::new(StandardScrollBarOptions::horizontal(), &theme);
        let vertical_scrollbar =
            StandardScrollBar::new(StandardScrollBarOptions::vertical(), &theme);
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
        edit_window.sync_editor_scrollbars();
        edit_window
    }

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        text: impl Into<String>,
    ) -> Self {
        let body = EditWindowBody::Editor(
            Editor::new(WidgetId::new(id.0 + 1), Rect::new(0, 0, 1, 1), text).with_help_ctx(300),
        );
        Self::with_body(id, title, bounds, body)
    }

    pub fn from_path(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        path: impl AsRef<Path>,
    ) -> std::io::Result<Self> {
        let body = EditWindowBody::FileEditor(
            FileEditor::from_path(WidgetId::new(id.0 + 1), Rect::new(0, 0, 1, 1), path)?
                .with_help_ctx(344),
        );
        Ok(Self::with_body(id, title, bounds, body))
    }

    #[must_use]
    pub fn with_number(mut self, number: u16) -> Self {
        self.window = self.window.with_number(number);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.window = self.window.with_help_ctx(help_ctx);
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

    const fn id(&self) -> WidgetId {
        self.window.id()
    }

    const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    fn keep_grabbable_within(&mut self, desktop_bounds: Rect) {
        self.window.keep_grabbable_within(desktop_bounds);
        self.sync_editor_scrollbars();
    }

    fn set_desktop_bounds(&mut self, desktop_bounds: Rect) {
        self.window.set_desktop_bounds(desktop_bounds);
    }

    fn editor_content_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left() + 1,
            absolute_bounds.top() + 1,
            absolute_bounds.size.width.saturating_sub(3),
            absolute_bounds.size.height.saturating_sub(3),
        )
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.window.apply_theme(theme);
        self.body
            .apply_control_theme(theme.control_themes(ControlThemeContext::Window));
        self.horizontal_scrollbar.apply_theme(theme);
        self.vertical_scrollbar.apply_theme(theme);
        self.indicator_style
            .apply_theme(theme.window_controls.editor.indicator_style);
        self.indicator_drag_style
            .apply_theme(theme.window_controls.editor.indicator_drag_style);
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.body.id());
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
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

    fn route_command_to(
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

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if !self.contains_id(target) && self.id() != target {
            return None;
        }

        if target == self.body.id() {
            return Some(self.body.command_enabled_for(command, clipboard_available));
        }

        self.window
            .command_enabled_for(target, command, clipboard_available)
    }

    fn route_mouse_event_to(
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
            if let Some(bounds) = horizontal_bounds {
                if self.horizontal_scrollbar.handle_mouse(mouse, bounds) {
                    self.body.apply_standard_scrollbar_values(
                        Some(self.horizontal_scrollbar.value),
                        None,
                    );
                    self.sync_editor_scrollbars();
                    return EventResult::handled();
                }
            }
            if let Some(bounds) = vertical_bounds {
                if self.vertical_scrollbar.handle_mouse(mouse, bounds) {
                    self.body
                        .apply_standard_scrollbar_values(None, Some(self.vertical_scrollbar.value));
                    self.sync_editor_scrollbars();
                    return EventResult::handled();
                }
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

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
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

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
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

    fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.body.id())
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.id() {
            return self.window.cancel_pointer_interaction(target);
        }
        false
    }

    fn draw(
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

    fn text_cursor_position(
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

    fn find_button_by_role(&self, _role: ButtonRole) -> Option<WidgetId> {
        None
    }

    fn command_for(&self, _target: WidgetId) -> Option<CommandId> {
        None
    }

    fn role_for(&self, _target: WidgetId) -> Option<ButtonRole> {
        None
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        None
    }

    fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.body.id() {
            return Some(self.body.help_ctx());
        }
        if target == self.id() {
            return Some(self.window.help_ctx());
        }
        None
    }

    fn label_hotkey_target(&self, _key: KeyEvent) -> Option<WidgetId> {
        None
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id() || id == self.body.id()
    }

    fn sync_editor_scrollbars(&mut self) {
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

    fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left() + 18,
            absolute_bounds.bottom() - 1,
            absolute_bounds.size.width.saturating_sub(20),
            1,
        )
    }

    fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right() - 1,
            absolute_bounds.top() + 1,
            1,
            absolute_bounds.size.height.saturating_sub(2),
        )
    }

    #[cfg(test)]
    fn debug_text(&self) -> String {
        match &self.body {
            EditWindowBody::Editor(editor) => editor.lines.join("\n"),
            EditWindowBody::FileEditor(file_editor) => file_editor.editor.lines.join("\n"),
        }
    }

    #[cfg(test)]
    fn debug_clipboard(&self) -> Option<String> {
        match &self.body {
            EditWindowBody::Editor(editor) => editor.clipboard.clone(),
            EditWindowBody::FileEditor(file_editor) => file_editor.editor.clipboard.clone(),
        }
    }
}

fn byte_index_at_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .map(|(index, _)| index)
        .nth(char_index)
        .unwrap_or(text.len())
}

fn compare_doc_points(a: Point, b: Point) -> std::cmp::Ordering {
    (a.y, a.x).cmp(&(b.y, b.x))
}

/// A simple passive text widget.
///
/// Free Vision uses `TStaticText` for non-interactive text inside windows and
/// dialogs. Keeping it separate from `Label` avoids accidentally attaching
/// dialog-style focus/mnemonic behavior to ordinary window content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticText {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    text: String,
    style: Themed<Style>,
}

impl StaticText {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            text: text.into(),
            style: Themed::new(theme.desktop_controls.label.normal_style),
        }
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

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.static_text_style);
    }

    fn wrapped_lines(&self, width: usize) -> Vec<String> {
        if width == 0 {
            return Vec::new();
        }

        let mut lines = Vec::new();
        for raw_line in self.text.split('\n') {
            if raw_line.is_empty() {
                lines.push(String::new());
                continue;
            }

            let mut remaining = raw_line.trim_end();
            while !remaining.is_empty() {
                let char_count = remaining.chars().count();
                if char_count <= width {
                    lines.push(remaining.to_string());
                    break;
                }

                let split_byte = remaining
                    .char_indices()
                    .nth(width)
                    .map_or(remaining.len(), |(index, _)| index);
                let candidate = &remaining[..split_byte];
                let break_at = candidate
                    .char_indices()
                    .rev()
                    .find(|(_, ch)| ch.is_whitespace())
                    .map(|(index, _)| index)
                    .filter(|index| *index > 0)
                    .unwrap_or(split_byte);

                lines.push(remaining[..break_at].trim_end().to_string());
                remaining = remaining[break_at..].trim_start();
            }
        }

        lines
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        for (line_index, line) in self
            .wrapped_lines(absolute_bounds.size.width as usize)
            .into_iter()
            .enumerate()
        {
            let y = absolute_bounds.top() + line_index as i32;
            if y >= absolute_bounds.bottom() {
                break;
            }

            surface.write_text(
                Point::new(absolute_bounds.left(), y),
                &line,
                self.style.resolve(),
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// Standard FV status-dialog button flags.
///
/// These intentionally mirror the Pascal constants so higher-level helpers can
/// stay close to the original API shape even though the Rust runtime uses a
/// different internal event model.
pub const SD_CANCEL_BUTTON: u16 = 0x0001;
pub const SD_PAUSE_BUTTON: u16 = 0x0002;
pub const SD_RESUME_BUTTON: u16 = 0x0004;
pub const SD_ALL_BUTTONS: u16 = SD_CANCEL_BUTTON | SD_PAUSE_BUTTON | SD_RESUME_BUTTON;

/// Standard FV message-box class flags.
///
/// These mirror `MsgBox` closely enough that classic Free Vision code reads
/// naturally in Rust as well.
pub const MF_WARNING: u16 = 0x0000;
pub const MF_ERROR: u16 = 0x0001;
pub const MF_INFORMATION: u16 = 0x0002;
pub const MF_CONFIRMATION: u16 = 0x0003;

/// Standard FV message-box button flags.
pub const MF_YES_BUTTON: u16 = 0x0100;
pub const MF_NO_BUTTON: u16 = 0x0200;
pub const MF_OK_BUTTON: u16 = 0x0400;
pub const MF_CANCEL_BUTTON: u16 = 0x0800;
pub const MF_YES_NO_CANCEL: u16 = MF_YES_BUTTON | MF_NO_BUTTON | MF_CANCEL_BUTTON;
pub const MF_OK_CANCEL: u16 = MF_OK_BUTTON | MF_CANCEL_BUTTON;

fn message_box_title(options: u16) -> &'static str {
    match options & 0x0003 {
        MF_ERROR => "Error",
        MF_INFORMATION => "Information",
        MF_CONFIRMATION => "Confirm",
        _ => "Warning",
    }
}

fn message_box_buttons(options: u16) -> Vec<(&'static str, CommandId, ButtonRole)> {
    let mut buttons = Vec::new();
    if (options & MF_YES_BUTTON) != 0 {
        buttons.push(("~Y~es", CM_YES, ButtonRole::Normal));
    }
    if (options & MF_NO_BUTTON) != 0 {
        buttons.push(("~N~o", CM_NO, ButtonRole::Normal));
    }
    if (options & MF_OK_BUTTON) != 0 {
        buttons.push(("O~k~", CM_OK, ButtonRole::Normal));
    }
    if (options & MF_CANCEL_BUTTON) != 0 {
        buttons.push(("Cancel", CM_CANCEL, ButtonRole::Cancel));
    }
    buttons
}

fn centered_button_row_start(dialog_width: u16, button_count: usize) -> i32 {
    let total_width = (button_count as i32 * 10) + ((button_count.saturating_sub(1)) as i32 * 2);
    (dialog_width as i32 - total_width).max(0) / 2
}

/// A builder-style wrapper for FV's standard `MessageBox` dialogs.
///
/// Rust keeps this as a dialog wrapper rather than a global function so
/// applications can insert it into the retained tree using the same modal
/// command flow as the rest of the toolkit.
#[derive(Debug, Clone)]
pub struct MessageBox {
    dialog: Dialog,
}

impl MessageBox {
    #[must_use]
    pub fn new(
        id: WidgetId,
        message_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: u16,
    ) -> Self {
        Self::with_bounds(
            id,
            Rect::new(0, 0, 40, 9),
            message_id,
            button_id_base,
            message,
            options,
        )
    }

    #[must_use]
    pub fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        message_id: WidgetId,
        button_id_base: WidgetId,
        message: impl Into<String>,
        options: u16,
    ) -> Self {
        let mut dialog = Dialog::new(id, message_box_title(options), bounds);
        let message_bounds = Rect::new(
            3,
            2,
            bounds.size.width.saturating_sub(5),
            bounds.size.height.saturating_sub(5),
        );
        dialog.push_child(StaticText::new(message_id, message_bounds, message).into());

        let buttons = message_box_buttons(options);
        // Child coordinates are relative to the inner dialog content area, so
        // the FV helper row must sit one line higher than the raw Pascal
        // `Size.Y - 3` formula to keep the full button body and shadow visible.
        let button_y = bounds.size.height as i32 - 4;
        let mut button_x = centered_button_row_start(bounds.size.width, buttons.len());
        for (index, (label, command, role)) in buttons.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button = Button::new(id, Rect::new(button_x, button_y, 10, 2), label, command)
                .with_role(role);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            dialog.push_child(button.into());
            button_x += 12;
        }

        Self { dialog }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.dialog.bounds()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }
}

impl From<MessageBox> for WidgetNode {
    fn from(value: MessageBox) -> Self {
        WidgetNode::Dialog(value.dialog)
    }
}

/// A builder-style wrapper for FV's standard `InputBox` helper.
///
/// This keeps the Pascal "quick prompt dialog" convenience while still using
/// the ordinary `Dialog`, `InputLine`, and `Button` widgets underneath.
#[derive(Debug, Clone)]
pub struct InputBox {
    dialog: Dialog,
    input_id: WidgetId,
}

impl InputBox {
    #[must_use]
    pub fn new(
        id: WidgetId,
        label_id: WidgetId,
        input_id: WidgetId,
        button_id_base: WidgetId,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        Self::with_bounds(
            id,
            Rect::new(0, 0, 60, 8),
            label_id,
            input_id,
            button_id_base,
            title,
            label,
            limit,
        )
    }

    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        label_id: WidgetId,
        input_id: WidgetId,
        button_id_base: WidgetId,
        title: impl Into<String>,
        label: impl Into<String>,
        limit: usize,
    ) -> Self {
        let title = title.into();
        let label = label.into();
        let label_width = marked_text_width(&label) as i32;
        let mut dialog = Dialog::new(id, title, bounds);

        let input = InputLine::new(
            input_id,
            Rect::new(
                4 + label_width,
                2,
                bounds
                    .size
                    .width
                    .saturating_sub((7 + label_width.max(0)) as u16),
                1,
            ),
            limit,
        );
        dialog.push_child(input.into());
        dialog.push_child(
            Label::new(
                label_id,
                Rect::new(2, 2, (1 + label_width.max(0)) as u16, 1),
                label,
            )
            .with_link(input_id)
            .into(),
        );

        let button_y = bounds.size.height as i32 - 4;
        dialog.push_child(
            Button::new(
                button_id_base,
                Rect::new(bounds.size.width as i32 - 24, button_y, 10, 2),
                "O~k~",
                CM_OK,
            )
            .default()
            .into(),
        );
        dialog.push_child(
            Button::new(
                WidgetId::new(button_id_base.0 + 1),
                Rect::new(bounds.size.width as i32 - 12, button_y, 10, 2),
                "Cancel",
                CM_CANCEL,
            )
            .cancel()
            .into(),
        );

        Self { dialog, input_id }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.dialog.id()
    }

    #[must_use]
    pub const fn input_id(&self) -> WidgetId {
        self.input_id
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.dialog.bounds()
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        for child in &mut self.dialog.window.children {
            let _ = child.set_input_line_text(self.input_id, &text);
        }
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }
}

impl From<InputBox> for WidgetNode {
    fn from(value: InputBox) -> Self {
        WidgetNode::Dialog(value.dialog)
    }
}

/// Standard FV file-dialog button flags.
pub const FD_OK_BUTTON: u16 = 0x0001;
pub const FD_OPEN_BUTTON: u16 = 0x0002;
pub const FD_REPLACE_BUTTON: u16 = 0x0004;
pub const FD_CLEAR_BUTTON: u16 = 0x0008;
pub const FD_HELP_BUTTON: u16 = 0x0010;
pub const FD_NO_LOAD_DIR: u16 = 0x0100;

#[derive(Debug, Clone)]
struct FileDialogEntry {
    name: String,
    is_dir: bool,
    size: u64,
    modified: Option<SystemTime>,
}

impl FileDialogEntry {
    fn display_name(&self) -> String {
        if self.is_dir {
            format!("{}/", self.name)
        } else {
            self.name.clone()
        }
    }
}

/// FV-style file-name input line helper.
pub type FileInputLine = InputLine;

/// FV-style file-history button helper.
pub type FileHistory = History;

/// FV-style file list helper.
pub type FileList = ListBox;

/// FV-style sorted list box helper.
pub type SortedListBox = ListBox;

#[derive(Debug, Clone)]
pub struct FileInfoPane {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    path: String,
    summary: String,
    style: Themed<Style>,
}

impl FileInfoPane {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            path: String::new(),
            summary: String::new(),
            style: Themed::new(theme.dialog_controls.file_info_pane_style),
        }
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
    pub fn with_contents(mut self, path: impl Into<String>, summary: impl Into<String>) -> Self {
        self.path = path.into();
        self.summary = summary.into();
        self
    }

    pub fn set_contents(&mut self, path: impl Into<String>, summary: impl Into<String>) {
        self.path = path.into();
        self.summary = summary.into();
    }

    fn apply_theme(&mut self, controls: &ControlThemeSet) {
        // FV gives the file-info pane its own palette slot (`CInfoPane`)
        // instead of borrowing another dialog control family.
        self.style.apply_theme(controls.file_info_pane_style);
    }

    fn update(&mut self, directory: &Path, wildcard: &str, selected: Option<&FileDialogEntry>) {
        self.path = shrink_middle(
            &format!("{}{}", directory.display(), wildcard_suffix(wildcard)),
            self.bounds.size.width.saturating_sub(1) as usize,
        );
        self.summary = selected.map(file_entry_summary).unwrap_or_default();
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let style = self.style.resolve();
        for row in 0..self.bounds.size.height as i32 {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, absolute_bounds.top() + row),
                    Cell::new(" ", style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        surface.write_text(
            absolute_bounds.origin.offset(1, 0),
            &self.path,
            style,
            surface_origin,
            clipped_bounds,
        );
        if self.bounds.size.height > 1 {
            surface.write_text(
                absolute_bounds.origin.offset(0, 1),
                &self.summary,
                style,
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A first-pass FV-style standard file dialog.
///
/// This keeps the original `StdDlg` idea intact: a modal chooser built from an
/// input line, history button, file list, side buttons, and a live info pane.
#[derive(Debug, Clone)]
pub struct FileDialog {
    window: Window,
    help_ctx: HelpContext,
    file_name: FileInputLine,
    input_label: Label,
    file_history: FileHistory,
    file_list: FileList,
    files_label: Label,
    buttons: Vec<Button>,
    info_pane: FileInfoPane,
    file_entries: Vec<FileDialogEntry>,
    last_clicked_item: Option<usize>,
    wildcard: String,
    directory: PathBuf,
}

impl FileDialog {
    const FILE_NAME_OFFSET: u64 = 1;
    const INPUT_LABEL_OFFSET: u64 = 2;
    const FILE_HISTORY_OFFSET: u64 = 3;
    const FILE_LIST_OFFSET: u64 = 4;
    const FILES_LABEL_OFFSET: u64 = 5;
    const INFO_PANE_OFFSET: u64 = 6;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(
        id: WidgetId,
        wildcard: impl Into<String>,
        title: impl Into<String>,
        input_name: impl Into<String>,
        options: u16,
        history_id: u16,
    ) -> Self {
        Self::with_bounds(
            id,
            Rect::new(0, 0, 49, 19),
            wildcard,
            title,
            input_name,
            options,
            history_id,
        )
    }

    #[must_use]
    pub fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        wildcard: impl Into<String>,
        title: impl Into<String>,
        input_name: impl Into<String>,
        options: u16,
        history_id: u16,
    ) -> Self {
        let wildcard = wildcard.into();
        let title = title.into();
        let input_name = input_name.into();
        let (directory, wildcard_mask) = parse_wildcard_spec(&wildcard);
        let theme = Theme::default();

        let mut window = Window::new(id, title, bounds);
        window.apply_frame_theme(&theme.dialog);
        window.show_zoom = false;
        window.show_grow = false;

        let file_name_id = WidgetId::new(id.0 + Self::FILE_NAME_OFFSET);
        let file_list_id = WidgetId::new(id.0 + Self::FILE_LIST_OFFSET);

        let mut dialog = Self {
            help_ctx: HC_NO_CONTEXT,
            window,
            // Follow FV's file-dialog geometry closely here: the control block
            // starts high in the dialog, the text strip is a touch wider than
            // our first pass, and the file list / history strip line up with a
            // single spacer before the side-button column.
            file_name: InputLine::new(file_name_id, Rect::new(1, 2, 29, 1), 255)
                .with_text(wildcard.clone()),
            input_label: Label::new(
                WidgetId::new(id.0 + Self::INPUT_LABEL_OFFSET),
                Rect::new(1, 1, marked_text_width(&input_name) as u16 + 1, 1),
                input_name,
            )
            .with_link(file_name_id),
            file_history: History::new(
                WidgetId::new(id.0 + Self::FILE_HISTORY_OFFSET),
                Rect::new(30, 2, 3, 1),
                file_name_id,
                history_id,
            ),
            file_list: ListBox::new(
                file_list_id,
                Rect::new(1, 5, 31, 8),
                std::iter::empty::<&str>(),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            files_label: Label::new(
                WidgetId::new(id.0 + Self::FILES_LABEL_OFFSET),
                Rect::new(1, 4, 6, 1),
                "~F~iles",
            )
            .with_link(file_list_id),
            buttons: build_file_dialog_buttons(id, options),
            info_pane: FileInfoPane::new(
                WidgetId::new(id.0 + Self::INFO_PANE_OFFSET),
                Rect::new(0, 15, 47, 2),
            ),
            file_entries: Vec::new(),
            last_clicked_item: None,
            wildcard: wildcard_mask,
            directory,
        };
        dialog.apply_theme(&theme);
        if (options & FD_NO_LOAD_DIR) == 0 {
            dialog.read_directory();
        } else {
            dialog.sync_info_pane();
        }
        dialog
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.window.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn file_name_id(&self) -> WidgetId {
        self.file_name.id()
    }

    #[must_use]
    pub const fn file_history_id(&self) -> WidgetId {
        self.file_history.id()
    }

    #[must_use]
    pub const fn file_list_id(&self) -> WidgetId {
        self.file_list.id()
    }

    #[must_use]
    pub const fn info_pane_id(&self) -> WidgetId {
        self.info_pane.id()
    }

    #[must_use]
    pub fn selected_path(&self) -> String {
        let resolved = self.resolve_input_path(self.file_name.text());
        normalize_file_dialog_path(&resolved).display().to_string()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self.window = self.window.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_file_name_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        let _ = self.file_name.set_text_content(&text);
        self.sync_info_pane();
        self
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.window.apply_frame_theme(&theme.dialog);
        let controls = theme.control_themes(ControlThemeContext::Dialog);
        self.file_name.apply_control_theme(controls);
        self.input_label.apply_control_theme(controls);
        self.file_history.apply_control_theme(controls);
        self.file_list.apply_theme(theme, controls);
        self.files_label.apply_control_theme(controls);
        for button in &mut self.buttons {
            button.apply_control_theme(controls);
        }
        self.info_pane.apply_theme(controls);
    }

    fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.window.desktop_bounds = desktop_bounds;
        let width = self.window.bounds.size.width as i32;
        let height = self.window.bounds.size.height as i32;
        let centered_x = desktop_bounds.left() + ((desktop_bounds.size.width as i32 - width) / 2);
        let centered_y = desktop_bounds.top() + ((desktop_bounds.size.height as i32 - height) / 2);
        self.window.bounds.origin = self.window.clamp_origin(Rect::new(
            centered_x,
            centered_y,
            self.window.bounds.size.width,
            self.window.bounds.size.height,
        ));
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id() {
            return Some(self.help_ctx);
        }
        if target == self.file_name.id() {
            return Some(self.file_name.help_ctx());
        }
        if target == self.input_label.id() {
            return Some(self.input_label.help_ctx());
        }
        if target == self.file_history.id() {
            return Some(self.file_history.help_ctx());
        }
        if target == self.file_list.id() {
            return Some(self.file_list.help_ctx());
        }
        if target == self.files_label.id() {
            return Some(self.files_label.help_ctx());
        }
        if target == self.info_pane.id {
            return Some(self.info_pane.help_ctx);
        }
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::help_ctx)
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.file_name.id()
            || id == self.input_label.id()
            || id == self.file_history.id()
            || id == self.file_list.id()
            || id == self.files_label.id()
            || id == self.info_pane.id
            || self.buttons.iter().any(|button| button.id() == id)
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.file_name.id())
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.file_name.id());
        ids.push(self.file_list.id());
        ids.extend(self.buttons.iter().map(Button::id));
    }

    fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.input_label
            .matches_mnemonic(key)
            .or_else(|| self.files_label.matches_mnemonic(key))
    }

    fn read_directory(&mut self) {
        let entries = read_directory_entries(&self.directory, &self.wildcard);
        let selected_name = self.focused_entry().map(|entry| entry.name.clone());
        self.file_list.items = entries.iter().map(FileDialogEntry::display_name).collect();
        self.file_list.focused_item = selected_name
            .and_then(|name| entries.iter().position(|entry| entry.name == name))
            .unwrap_or(0);
        self.file_list.top_item = 0;
        self.file_list.horizontal_offset = 0;
        self.file_list.clamp_state();
        self.file_entries = entries;
        self.sync_list_focus_to_input();
        self.sync_info_pane();
    }

    fn focused_entry(&self) -> Option<&FileDialogEntry> {
        self.file_list
            .selected()
            .and_then(|index| self.file_entries.get(index))
    }

    fn sync_list_focus_to_input(&mut self) {
        if let Some(entry) = self.focused_entry() {
            let _ = self.file_name.set_text_content(&entry.display_name());
        }
    }

    fn sync_info_pane(&mut self) {
        let selected = self.focused_entry().cloned();
        self.info_pane
            .update(&self.directory, &self.wildcard, selected.as_ref());
    }

    fn set_directory_and_mask(&mut self, directory: PathBuf, wildcard: String) {
        self.directory = directory;
        self.wildcard = if wildcard.is_empty() {
            all_files_pattern().to_string()
        } else {
            wildcard
        };
        self.read_directory();
    }

    fn resolve_input_path(&self, text: &str) -> PathBuf {
        let trimmed = text.trim();
        let path = Path::new(trimmed);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.directory.join(path)
        }
    }

    fn handle_submit(&mut self, command: CommandId) -> EventResult {
        if command == CM_FILE_CLEAR {
            let _ = self.file_name.set_text_content("");
            self.sync_info_pane();
            return EventResult::command(CM_FILE_CLEAR).with_focus(self.file_name.id());
        }

        let raw = self.file_name.text().trim().to_string();
        if raw.is_empty() {
            return EventResult::handled().with_feedback(FeedbackUpdate::Set(
                Feedback::error("Please enter or select a file name.")
                    .with_source(self.file_name.id()),
            ));
        }

        if contains_wildcards(&raw) {
            let (directory, wildcard) = parse_wildcard_spec_from_base(&raw, &self.directory);
            self.set_directory_and_mask(directory, wildcard.clone());
            let _ = self.file_name.set_text_content(&raw);
            return EventResult::handled().with_focus(self.file_list.id());
        }

        let path = self.resolve_input_path(&raw);
        if path.is_dir() {
            self.set_directory_and_mask(path, self.wildcard.clone());
            let _ = self.file_name.set_text_content(all_files_pattern());
            return EventResult::handled().with_focus(self.file_list.id());
        }

        EventResult::command(command)
            .with_focus(self.file_name.id())
            .with_record_history()
    }

    fn activate_focused_entry(&mut self, command: CommandId) -> EventResult {
        let Some(entry) = self.focused_entry().cloned() else {
            return EventResult::ignored();
        };
        if entry.is_dir {
            let next_directory = if entry.name == ".." {
                self.directory
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| self.directory.clone())
            } else {
                self.directory.join(&entry.name)
            };
            self.set_directory_and_mask(next_directory, self.wildcard.clone());
            let _ = self.file_name.set_text_content(all_files_pattern());
            EventResult::handled().with_focus(self.file_list.id())
        } else {
            let _ = self.file_name.set_text_content(&entry.name);
            EventResult::command(command)
                .with_focus(self.file_name.id())
                .with_record_history()
        }
    }

    fn contains_focus(&self, focused: Option<WidgetId>) -> bool {
        let Some(focused) = focused else {
            return false;
        };
        self.contains_id(focused)
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let window_focused = if self.contains_focus(focused) {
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
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.file_name.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.input_label.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.file_history.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.file_list.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.files_label.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        for button in &self.buttons {
            button.draw(
                surface,
                content_origin,
                content_clip,
                surface_origin,
                focused,
            );
        }
        self.info_pane
            .draw(surface, content_origin, content_clip, surface_origin);
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        if focused != Some(self.file_name.id()) {
            return None;
        }
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.file_name
            .text_cursor_position(content_origin, content_clip, focused)
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.role() == role)
            .map(Button::id)
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::command)
    }

    fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::role)
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        let _ = target;
        None
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.file_name.first_invalid()
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.file_list.id() {
            self.last_clicked_item = None;
            return self.file_list.cancel_pointer_interaction(target);
        }
        if target == self.file_history.id() {
            self.file_history.pressed = false;
            return true;
        }
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            return button.cancel_pointer_interaction(target);
        }
        if target == self.id() {
            self.window.close_pressed = false;
            self.window.zoom_pressed = false;
            self.window.finish_drag();
            return true;
        }
        false
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if point.y == absolute_bounds.top() && absolute_bounds.contains(point) {
            return Some(self.id());
        }
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.file_name
            .hit_test(point, content_origin, content_clip)
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.file_history
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| self.file_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.files_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| absolute_bounds.contains(point).then_some(self.id()))
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.file_name
            .hit_test(point, content_origin, content_clip)
            .map(|_| self.file_name.id())
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.file_name.id())
            })
            .or_else(|| {
                self.file_history
                    .focus_target_at(point, content_origin, content_clip)
            })
            .or_else(|| self.file_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.files_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.file_list.id())
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| self.first_focusable())
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        let _ = clipboard;
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            if button.command() == command {
                return self.handle_submit(command);
            }
        }
        EventResult::ignored()
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        let _ = command;
        let _ = clipboard_available;
        if self.buttons.iter().any(|button| button.id() == target) {
            return Some(true);
        }
        None
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                return drag_result;
            }
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.file_list.id() => {
                self.last_clicked_item = None;
                return self.activate_focused_entry(CM_FILE_OPEN);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.file_name.id() => {
                self.last_clicked_item = None;
                let submit_command = self
                    .find_button_by_role(ButtonRole::Default)
                    .and_then(|button_id| self.command_for(button_id))
                    .unwrap_or(CM_FILE_OPEN);
                return self.handle_submit(submit_command);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some() {
                    if let Some(button) =
                        self.buttons.iter_mut().find(|button| button.id() == target)
                    {
                        let result = button.route_event_to(target, event);
                        if let Some(command) = result.command_id() {
                            return self.handle_submit(command);
                        }
                        return result;
                    }
                }
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default) {
                    if let Some(button) = self
                        .buttons
                        .iter_mut()
                        .find(|button| button.id() == default_button)
                    {
                        let result = button.route_event_to(default_button, event);
                        if let Some(command) = result.command_id() {
                            return self.handle_submit(command);
                        }
                        return result;
                    }
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => {
                self.last_clicked_item = None;
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel) {
                    if let Some(command) = self.command_for(cancel_button) {
                        return EventResult::command(command);
                    }
                }
            }
            _ => {}
        }

        let previous_selection = self.file_list.selected();
        let result = if target == self.file_name.id() {
            self.file_name.route_event_to(target, event)
        } else if target == self.file_history.id() {
            self.file_history.route_event_to(target, event)
        } else if target == self.file_list.id() {
            self.file_list.route_event_to(target, event)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_event_to(target, event)
        } else {
            EventResult::ignored()
        };

        if target == self.file_list.id() && self.file_list.selected() != previous_selection {
            self.sync_list_focus_to_input();
            self.sync_info_pane();
        }

        if let Some(command) = result.command_id() {
            return self.handle_submit(command);
        }
        result
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if target == self.id() {
            let absolute_bounds = self
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let Some(window_clip) = absolute_bounds.intersect(clip) else {
                return EventResult::ignored();
            };
            let close_activated = matches!(
                mouse,
                MouseEvent::Up {
                    button: MouseButton::Left,
                    position,
                } if self
                    .window
                    .close_pressed
                    && self
                        .window
                        .close_button_bounds(absolute_bounds)
                        .and_then(|bounds| bounds.intersect(window_clip))
                        .is_some_and(|bounds| bounds.contains(position))
            );
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            if close_activated {
                return EventResult::command(CM_CANCEL);
            }
            return result;
        }

        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return EventResult::ignored();
        };
        let clicked_item = match mouse {
            MouseEvent::Down { position, .. } | MouseEvent::Up { position, .. } => {
                self.file_list.item_at_position(
                    position,
                    self.file_list
                        .bounds
                        .translate(content_origin.x, content_origin.y),
                )
            }
            MouseEvent::Move { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        let previous_selection = self.file_list.selected();
        let result = if target == self.file_name.id() {
            self.last_clicked_item = None;
            self.file_name
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.input_label.id() {
            self.last_clicked_item = None;
            self.input_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.file_history.id() {
            self.last_clicked_item = None;
            self.file_history
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.file_list.id() {
            let result =
                self.file_list
                    .route_mouse_event_to(target, mouse, content_origin, content_clip);
            match mouse {
                MouseEvent::Down {
                    button: MouseButton::Left,
                    ..
                } => {
                    if clicked_item.is_none() {
                        self.last_clicked_item = None;
                    }
                }
                MouseEvent::Up {
                    button: MouseButton::Left,
                    ..
                } => {
                    if let Some(item) = clicked_item {
                        if self.last_clicked_item == Some(item) {
                            self.last_clicked_item = None;
                            return self.activate_focused_entry(CM_FILE_OPEN);
                        }
                        self.last_clicked_item = Some(item);
                    } else {
                        self.last_clicked_item = None;
                    }
                }
                MouseEvent::Move { .. }
                | MouseEvent::ScrollUp { .. }
                | MouseEvent::ScrollDown { .. }
                | MouseEvent::Down { .. }
                | MouseEvent::Up { .. } => {}
            }
            result
        } else if target == self.files_label.id() {
            self.last_clicked_item = None;
            self.files_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            self.last_clicked_item = None;
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            self.last_clicked_item = None;
            EventResult::ignored()
        };

        if target == self.file_list.id() && self.file_list.selected() != previous_selection {
            self.sync_list_focus_to_input();
            self.sync_info_pane();
        }

        if let Some(command) = result.command_id() {
            return self.handle_submit(command);
        }
        result
    }

    fn apply_focus_change(&mut self, previous: Option<WidgetId>, current: Option<WidgetId>) {
        if previous == Some(self.file_name.id()) {
            self.file_name.set_focus_state(false);
        }
        if current == Some(self.file_name.id()) {
            self.file_name.set_focus_state(true);
        }
    }
}

fn build_file_dialog_buttons(id: WidgetId, options: u16) -> Vec<Button> {
    let mut buttons = Vec::new();
    let mut y = 2;
    let mut role = ButtonRole::Default;
    for (label, command, enabled) in [
        ("~O~pen", CM_FILE_OPEN, (options & FD_OPEN_BUTTON) != 0),
        ("O~k~", CM_FILE_OPEN, (options & FD_OK_BUTTON) != 0),
        (
            "~R~eplace",
            CM_FILE_REPLACE,
            (options & FD_REPLACE_BUTTON) != 0,
        ),
        ("~C~lear", CM_FILE_CLEAR, (options & FD_CLEAR_BUTTON) != 0),
    ] {
        if !enabled {
            continue;
        }
        let mut button = Button::new(
            WidgetId::new(id.0 + FileDialog::BUTTON_BASE_OFFSET + buttons.len() as u64),
            Rect::new(34, y, 11, 2),
            label,
            command,
        )
        .with_role(role);
        if role == ButtonRole::Default {
            button = button.default();
            role = ButtonRole::Normal;
        }
        buttons.push(button);
        y += 3;
    }
    buttons.push(
        Button::new(
            WidgetId::new(id.0 + FileDialog::BUTTON_BASE_OFFSET + buttons.len() as u64),
            Rect::new(34, y, 11, 2),
            "Cancel",
            CM_CANCEL,
        )
        .cancel(),
    );
    buttons
}

fn build_ch_dir_dialog_buttons(id: WidgetId) -> Vec<Button> {
    let mut buttons = Vec::new();
    let mut y = 5;
    for (index, (label, command, role)) in [
        ("O~k~", CM_OK, ButtonRole::Default),
        ("~C~hdir", CM_CHANGE_DIR, ButtonRole::Normal),
        ("~R~evert", CM_REVERT, ButtonRole::Normal),
    ]
    .into_iter()
    .enumerate()
    {
        let mut button = Button::new(
            WidgetId::new(id.0 + ChDirDialog::BUTTON_BASE_OFFSET + index as u64),
            Rect::new(34, y, 10, 2),
            label,
            command,
        )
        .with_role(role);
        if role == ButtonRole::Default {
            button = button.default();
        }
        buttons.push(button);
        y += 3;
    }
    buttons
}

fn shrink_middle(text: &str, width: usize) -> String {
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

fn wildcard_suffix(mask: &str) -> String {
    if mask.is_empty() {
        String::new()
    } else if mask.starts_with(std::path::MAIN_SEPARATOR) {
        mask.to_string()
    } else {
        format!("{}{}", std::path::MAIN_SEPARATOR, mask)
    }
}

fn file_entry_summary(entry: &FileDialogEntry) -> String {
    if matches!(entry.name.as_str(), "" | "." | "..") {
        return String::new();
    }

    let (month, day, year, hour, minute, suffix) = entry
        .modified
        .and_then(format_file_timestamp_parts)
        .unwrap_or(("---".to_string(), 0, 0, 0, 0, 'a'));

    if entry.is_dir {
        format!(
            " {:<12} {:<9} {:>3} {:>2}, {:>4}  {:>2}:{:02}{}m",
            shrink_middle(&entry.name, 12),
            "<DIR>",
            month,
            day,
            year,
            hour,
            minute,
            suffix
        )
    } else {
        format!(
            " {:<12} {:>9} {:>3} {:>2}, {:>4}  {:>2}:{:02}{}m",
            shrink_middle(&entry.name, 12),
            entry.size,
            month,
            day,
            year,
            hour,
            minute,
            suffix
        )
    }
}

#[cfg(unix)]
fn format_file_timestamp_parts(modified: SystemTime) -> Option<(String, u32, i32, u32, u32, char)> {
    use std::mem::MaybeUninit;

    let duration = modified.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    let mut seconds = duration.as_secs() as libc::time_t;
    unsafe {
        let mut local = MaybeUninit::<libc::tm>::uninit();
        if libc::localtime_r(&mut seconds, local.as_mut_ptr()).is_null() {
            return None;
        }
        let local = local.assume_init();
        let month = match local.tm_mon {
            0 => "Jan",
            1 => "Feb",
            2 => "Mar",
            3 => "Apr",
            4 => "May",
            5 => "Jun",
            6 => "Jul",
            7 => "Aug",
            8 => "Sep",
            9 => "Oct",
            10 => "Nov",
            11 => "Dec",
            _ => "---",
        };
        let mut hour = (local.tm_hour % 12) as u32;
        if hour == 0 {
            hour = 12;
        }
        Some((
            month.to_string(),
            local.tm_mday as u32,
            local.tm_year + 1900,
            hour,
            local.tm_min as u32,
            if local.tm_hour >= 12 { 'p' } else { 'a' },
        ))
    }
}

#[cfg(not(unix))]
fn format_file_timestamp_parts(
    _modified: SystemTime,
) -> Option<(String, u32, i32, u32, u32, char)> {
    None
}

fn all_files_pattern() -> &'static str {
    #[cfg(unix)]
    {
        "*"
    }
    #[cfg(not(unix))]
    {
        "*.*"
    }
}

fn contains_wildcards(text: &str) -> bool {
    text.contains('*') || text.contains('?') || text.contains(';')
}

fn parse_wildcard_spec(spec: &str) -> (PathBuf, String) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    parse_wildcard_spec_from_base(spec, &cwd)
}

fn parse_wildcard_spec_from_base(spec: &str, base: &Path) -> (PathBuf, String) {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return (base.to_path_buf(), all_files_pattern().to_string());
    }

    let path = Path::new(trimmed);
    if !contains_wildcards(trimmed) && path.is_dir() {
        return (path.to_path_buf(), all_files_pattern().to_string());
    }

    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| {
            if parent.is_absolute() {
                parent.to_path_buf()
            } else {
                base.join(parent)
            }
        })
        .unwrap_or_else(|| base.to_path_buf());
    let wildcard = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(all_files_pattern())
        .to_string();
    (directory, wildcard)
}

fn normalize_file_dialog_path(path: &Path) -> PathBuf {
    if path.exists() {
        return path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    }

    let file_name = path.file_name().map(OsStr::to_os_string);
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
        Some(file_name) => normalized_parent.join(file_name),
        None => normalized_parent,
    }
}

fn read_directory_entries(directory: &Path, wildcard: &str) -> Vec<FileDialogEntry> {
    let mut entries = Vec::new();
    entries.push(FileDialogEntry {
        name: "..".to_string(),
        is_dir: true,
        size: 0,
        modified: None,
    });
    if let Ok(read_dir) = fs::read_dir(directory) {
        for item in read_dir.flatten() {
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            let name = item.file_name().to_string_lossy().to_string();
            if name == "." || name == ".." {
                continue;
            }
            if file_type.is_dir() || matches_mask_list(&name, wildcard) {
                let metadata = item.metadata().ok();
                entries.push(FileDialogEntry {
                    name,
                    is_dir: file_type.is_dir(),
                    size: metadata.as_ref().map_or(0, |meta| meta.len()),
                    modified: metadata.and_then(|meta| meta.modified().ok()),
                });
            }
        }
    }
    entries.sort_by(|left, right| {
        use std::cmp::Ordering;
        if left.name == ".." {
            return Ordering::Less;
        }
        if right.name == ".." {
            return Ordering::Greater;
        }
        match (left.is_dir, right.is_dir) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => compare_file_names(&left.name, &right.name),
        }
    });
    entries
}

fn compare_file_names(left: &str, right: &str) -> std::cmp::Ordering {
    #[cfg(unix)]
    {
        left.cmp(right)
    }
    #[cfg(not(unix))]
    {
        left.to_ascii_lowercase().cmp(&right.to_ascii_lowercase())
    }
}

fn matches_mask_list(name: &str, masks: &str) -> bool {
    masks
        .split(';')
        .any(|mask| wildcard_match(mask.trim(), name))
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t, mut star, mut match_index) = (0usize, 0usize, None, 0usize);

    while t < text.len() {
        let chars_equal = p < pattern.len() && char_eq(pattern[p], text[t]);
        if p < pattern.len() && (pattern[p] == '?' || chars_equal) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            p += 1;
            match_index = t;
        } else if let Some(star_index) = star {
            p = star_index + 1;
            match_index += 1;
            t = match_index;
        } else {
            return false;
        }
    }

    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

fn char_eq(left: char, right: char) -> bool {
    #[cfg(unix)]
    {
        left == right
    }
    #[cfg(not(unix))]
    {
        left.eq_ignore_ascii_case(&right)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DirListEntry {
    outline_path: Vec<usize>,
    directory: PathBuf,
}

fn normalize_directory_path(path: &Path) -> PathBuf {
    if path.as_os_str().is_empty() {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from(Path::new("/")));
    }
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

fn directory_string_without_trailing_separator(path: &Path) -> String {
    let display = path.display().to_string();
    if display.len() > 1 && display.ends_with(std::path::MAIN_SEPARATOR) {
        display
            .trim_end_matches(std::path::MAIN_SEPARATOR)
            .to_string()
    } else {
        display
    }
}

fn directory_string_with_trailing_separator(path: &Path) -> String {
    let display = path.display().to_string();
    if display.ends_with(std::path::MAIN_SEPARATOR) {
        display
    } else {
        format!("{display}{}", std::path::MAIN_SEPARATOR)
    }
}

fn outline_node_at_path_mut<'a>(
    node: &'a mut TreeViewNode,
    path: &[usize],
) -> Option<&'a mut TreeViewNode> {
    let mut current = node;
    for index in path {
        current = current.children.get_mut(*index)?;
    }
    Some(current)
}

fn build_directory_tree_outline(directory: &Path) -> (TreeViewNode, Vec<DirListEntry>, Vec<usize>) {
    let directory = normalize_directory_path(directory);
    let mut root = TreeViewNode::new(directory_string_with_trailing_separator(Path::new("/")))
        .with_expanded(true);
    let mut entries = Vec::new();

    #[cfg(unix)]
    {
        let mut current = PathBuf::from(Path::new("/"));
        let mut current_path = Vec::new();
        entries.push(DirListEntry {
            outline_path: current_path.clone(),
            directory: current.clone(),
        });

        for component in directory.components() {
            if !matches!(component, std::path::Component::Normal(_)) {
                continue;
            }
            let name = component.as_os_str().to_string_lossy().to_string();
            current.push(&name);
            let parent =
                outline_node_at_path_mut(&mut root, &current_path).expect("parent outline path");
            let child_index = parent.children.len();
            parent.push_child(TreeViewNode::new(name).with_expanded(true));
            current_path.push(child_index);
            entries.push(DirListEntry {
                outline_path: current_path.clone(),
                directory: current.clone(),
            });
        }

        let mut children = Vec::new();
        if let Ok(read_dir) = fs::read_dir(&directory) {
            for item in read_dir.flatten() {
                let Ok(file_type) = item.file_type() else {
                    continue;
                };
                if !file_type.is_dir() {
                    continue;
                }
                let name = item.file_name().to_string_lossy().to_string();
                if name == "." || name == ".." {
                    continue;
                }
                children.push((name, item.path()));
            }
        }
        children.sort_by(|left, right| compare_file_names(&left.0, &right.0));
        for (name, path) in children {
            let has_subdirs = fs::read_dir(&path)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|item| item.file_type().ok())
                .any(|file_type| file_type.is_dir());
            let parent =
                outline_node_at_path_mut(&mut root, &current_path).expect("current outline path");
            let child_index = parent.children.len();
            parent.push_child(
                TreeViewNode::new(name)
                    .with_expanded(false)
                    .with_has_children_hint(has_subdirs),
            );
            let mut child_path = current_path.clone();
            child_path.push(child_index);
            entries.push(DirListEntry {
                outline_path: child_path,
                directory: path,
            });
        }

        return (root, entries, current_path);
    }

    #[allow(unreachable_code)]
    {
        let label = directory_string_with_trailing_separator(&directory);
        root = TreeViewNode::new(label).with_expanded(true);
        entries.push(DirListEntry {
            outline_path: Vec::new(),
            directory: directory.clone(),
        });
        (root, entries, Vec::new())
    }
}

/// FV-style directory tree list used by `TChDirDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirListBox {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    outline: TreeView,
    entries: Vec<DirListEntry>,
    current_directory: PathBuf,
    last_clicked_item: Option<usize>,
}

impl DirListBox {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect) -> Self {
        let current_directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let mut dir_list = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            outline: TreeView::new(id, bounds, TreeViewNode::new("/")).with_vertical_scrollbar(),
            entries: Vec::new(),
            current_directory,
            last_clicked_item: None,
        };
        dir_list.set_directory(std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")));
        dir_list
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
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self.outline = self.outline.with_help_ctx(help_ctx);
        self
    }

    fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.outline.apply_theme(theme, controls);
    }

    fn is_focusable(&self) -> bool {
        self.outline.is_focusable()
    }

    fn set_directory(&mut self, directory: impl AsRef<Path>) {
        let directory = normalize_directory_path(directory.as_ref());
        let (root, entries, current_path) = build_directory_tree_outline(&directory);
        self.current_directory = directory;
        self.entries = entries;
        self.outline.root = root;
        let current_index = self
            .outline
            .visible_entries()
            .iter()
            .position(|entry| entry.path == current_path)
            .unwrap_or(0);
        self.outline.focused_item = current_index;
        self.outline.top_item = current_index.saturating_sub(self.outline.visible_rows() / 2);
        self.outline.horizontal_offset = 0;
        self.outline.clamp_state();
        self.last_clicked_item = None;
    }

    fn selected_directory(&self) -> Option<PathBuf> {
        let path = self.outline.current_path()?;
        self.entries
            .iter()
            .find(|entry| entry.outline_path == path)
            .map(|entry| entry.directory.clone())
    }

    #[cfg(test)]
    fn focus_directory(&mut self, directory: &Path) -> bool {
        let target = normalize_directory_path(directory);
        let Some(entry) = self.entries.iter().find(|entry| entry.directory == target) else {
            return false;
        };
        let Some(index) = self
            .outline
            .visible_entries()
            .iter()
            .position(|visible| visible.path == entry.outline_path)
        else {
            return false;
        };
        self.outline.focus_item(index)
    }

    fn selected_directory_has_subdirectories(&self) -> bool {
        let Some(directory) = self.selected_directory() else {
            return false;
        };
        fs::read_dir(&directory)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|item| item.file_type().ok())
            .any(|file_type| file_type.is_dir())
    }

    fn enter_selected_directory(&mut self) -> bool {
        let Some(directory) = self.selected_directory() else {
            return false;
        };
        if directory == self.current_directory {
            return false;
        }
        self.set_directory(directory);
        true
    }

    fn collapse_selected_directory(&mut self) -> bool {
        let Some(directory) = self.selected_directory() else {
            return false;
        };

        let target = if directory == self.current_directory {
            self.current_directory.parent().map(Path::to_path_buf)
        } else if self.current_directory.starts_with(&directory) {
            Some(directory)
        } else {
            None
        };

        let Some(target) = target else {
            return false;
        };
        let target = normalize_directory_path(&target);
        if target == self.current_directory {
            return false;
        }
        self.set_directory(target);
        true
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                return EventResult::command(CM_CHANGE_DIR).with_focus(self.id);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right | KeyCode::Char('+'),
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                if self.enter_selected_directory() {
                    return EventResult::handled().with_focus(self.id);
                }
                if self.selected_directory_has_subdirectories() {
                    return EventResult::handled().with_focus(self.id);
                }
                return EventResult::ignored();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Left | KeyCode::Char('-'),
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                return if self.collapse_selected_directory() {
                    EventResult::handled().with_focus(self.id)
                } else {
                    EventResult::ignored()
                };
            }
            _ => {}
        }

        self.outline.route_event_to(target, event)
    }

    fn route_mouse_event_to(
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
        let clicked_item = match mouse {
            MouseEvent::Down { position, .. } | MouseEvent::Up { position, .. } => {
                self.outline.item_at_position(position, absolute_bounds)
            }
            MouseEvent::Move { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. } => None,
        };

        let result = self
            .outline
            .route_mouse_event_to(target, mouse, parent_origin, clip);
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } => {
                if clicked_item.is_none() {
                    self.last_clicked_item = None;
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } => {
                if let Some(item) = clicked_item {
                    if self.last_clicked_item == Some(item) {
                        self.last_clicked_item = None;
                        return EventResult::command(CM_CHANGE_DIR).with_focus(self.id);
                    }
                    self.last_clicked_item = Some(item);
                } else {
                    self.last_clicked_item = None;
                }
            }
            MouseEvent::Move { .. }
            | MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => {}
        }
        result
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.outline.hit_test(point, parent_origin, clip)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.last_clicked_item = None;
        self.outline.cancel_pointer_interaction(target)
    }
}

/// FV-style change-directory dialog.
#[derive(Debug, Clone)]
pub struct ChDirDialog {
    window: Window,
    help_ctx: HelpContext,
    dir_input: InputLine,
    input_label: Label,
    dir_history: History,
    dir_list: DirListBox,
    dir_list_label: Label,
    buttons: Vec<Button>,
}

impl ChDirDialog {
    const DIR_INPUT_OFFSET: u64 = 1;
    const INPUT_LABEL_OFFSET: u64 = 2;
    const DIR_HISTORY_OFFSET: u64 = 3;
    const DIR_LIST_OFFSET: u64 = 4;
    const DIR_LIST_LABEL_OFFSET: u64 = 5;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(id: WidgetId, history_id: u16) -> Self {
        Self::with_bounds(id, Rect::new(0, 0, 48, 18), history_id)
    }

    #[must_use]
    pub fn with_bounds(id: WidgetId, bounds: Rect, history_id: u16) -> Self {
        let theme = Theme::default();
        let mut window = Window::new(id, "Change Directory", bounds);
        window.apply_frame_theme(&theme.dialog);
        window.show_zoom = false;
        window.show_grow = false;

        let dir_input_id = WidgetId::new(id.0 + Self::DIR_INPUT_OFFSET);
        let dir_list_id = WidgetId::new(id.0 + Self::DIR_LIST_OFFSET);

        let mut dialog = Self {
            window,
            help_ctx: HC_NO_CONTEXT,
            dir_input: InputLine::new(dir_input_id, Rect::new(2, 2, 27, 1), 259),
            input_label: Label::new(
                WidgetId::new(id.0 + Self::INPUT_LABEL_OFFSET),
                Rect::new(1, 1, 15, 1),
                "Directory ~n~ame",
            )
            .with_link(dir_input_id),
            dir_history: History::new(
                WidgetId::new(id.0 + Self::DIR_HISTORY_OFFSET),
                Rect::new(29, 2, 3, 1),
                dir_input_id,
                history_id,
            ),
            dir_list: DirListBox::new(
                WidgetId::new(id.0 + Self::DIR_LIST_OFFSET),
                Rect::new(2, 5, 29, 10),
            ),
            dir_list_label: Label::new(
                WidgetId::new(id.0 + Self::DIR_LIST_LABEL_OFFSET),
                Rect::new(1, 4, 15, 1),
                "Directory ~t~ree",
            )
            .with_link(dir_list_id),
            buttons: build_ch_dir_dialog_buttons(id),
        };
        dialog.apply_theme(&theme);
        dialog.reload_from_system_directory();
        dialog.update_button_roles(Some(dialog.dir_input.id()));
        dialog
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.window.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self.window = self.window.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_directory(mut self, directory: impl AsRef<Path>) -> Self {
        self.set_directory(directory.as_ref());
        self
    }

    #[must_use]
    pub fn selected_directory(&self) -> String {
        let resolved = self.resolve_input_directory();
        let normalized = resolved.canonicalize().unwrap_or(resolved);
        directory_string_with_trailing_separator(&normalized)
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.window.apply_frame_theme(&theme.dialog);
        let controls = theme.control_themes(ControlThemeContext::Dialog);
        self.dir_input.apply_control_theme(controls);
        self.input_label.apply_control_theme(controls);
        self.dir_history.apply_control_theme(controls);
        self.dir_list.apply_theme(theme, controls);
        self.dir_list_label.apply_control_theme(controls);
        for button in &mut self.buttons {
            button.apply_control_theme(controls);
        }
    }

    fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.window.desktop_bounds = desktop_bounds;
        let width = self.window.bounds.size.width as i32;
        let height = self.window.bounds.size.height as i32;
        let centered_x = desktop_bounds.left() + ((desktop_bounds.size.width as i32 - width) / 2);
        let centered_y = desktop_bounds.top() + ((desktop_bounds.size.height as i32 - height) / 2);
        self.window.bounds.origin = self.window.clamp_origin(Rect::new(
            centered_x,
            centered_y,
            self.window.bounds.size.width,
            self.window.bounds.size.height,
        ));
    }

    fn set_directory(&mut self, directory: &Path) {
        let directory = normalize_directory_path(directory);
        self.dir_list.set_directory(&directory);
        let _ = self
            .dir_input
            .set_text_content(directory_string_without_trailing_separator(&directory));
    }

    fn sync_selected_directory_to_input(&mut self) {
        if let Some(directory) = self.dir_list.selected_directory() {
            let _ = self
                .dir_input
                .set_text_content(directory_string_without_trailing_separator(&directory));
        }
    }

    fn reload_from_system_directory(&mut self) {
        let current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        self.set_directory(&current);
    }

    fn resolve_input_directory(&self) -> PathBuf {
        let text = self.dir_input.text().trim();
        if text.is_empty() {
            return self.dir_list.current_directory.clone();
        }
        let path = Path::new(text);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.dir_list.current_directory.join(path)
        }
    }

    fn handle_internal_command(&mut self, command: CommandId) -> EventResult {
        match command {
            CM_CHANGE_DIR => {
                let Some(directory) = self.dir_list.selected_directory() else {
                    return EventResult::ignored();
                };
                self.set_directory(&directory);
                EventResult::handled().with_focus(self.dir_list.id())
            }
            CM_REVERT => {
                self.reload_from_system_directory();
                EventResult::handled().with_focus(self.dir_list.id())
            }
            CM_OK | CM_CANCEL => EventResult::command(command).with_focus(if command == CM_OK {
                self.dir_input.id()
            } else {
                self.dir_list.id()
            }),
            _ => EventResult::ignored(),
        }
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id() {
            return Some(self.help_ctx);
        }
        if target == self.dir_input.id() {
            return Some(self.dir_input.help_ctx());
        }
        if target == self.input_label.id() {
            return Some(self.input_label.help_ctx());
        }
        if target == self.dir_history.id() {
            return Some(self.dir_history.help_ctx());
        }
        if target == self.dir_list.id() {
            return Some(self.dir_list.help_ctx());
        }
        if target == self.dir_list_label.id() {
            return Some(self.dir_list_label.help_ctx());
        }
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::help_ctx)
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.dir_input.id()
            || id == self.input_label.id()
            || id == self.dir_history.id()
            || id == self.dir_list.id()
            || id == self.dir_list_label.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.dir_input.id())
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.dir_input.id());
        if self.dir_list.is_focusable() {
            ids.push(self.dir_list.id());
        }
        ids.extend(self.buttons.iter().map(Button::id));
    }

    fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.input_label
            .matches_mnemonic(key)
            .or_else(|| self.dir_list_label.matches_mnemonic(key))
    }

    fn contains_focus(&self, focused: Option<WidgetId>) -> bool {
        let Some(focused) = focused else {
            return false;
        };
        self.contains_id(focused)
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let window_focused = if self.contains_focus(focused) {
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
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.dir_input.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.input_label.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.dir_history.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.dir_list.outline.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.dir_list_label.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        for button in &self.buttons {
            button.draw(
                surface,
                content_origin,
                content_clip,
                surface_origin,
                focused,
            );
        }
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        if focused != Some(self.dir_input.id()) {
            return None;
        }
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.dir_input
            .text_cursor_position(content_origin, content_clip, focused)
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.role() == role)
            .map(Button::id)
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::command)
    }

    fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::role)
    }

    fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.dir_input.first_invalid()
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.dir_list.id() {
            return self.dir_list.cancel_pointer_interaction(target);
        }
        if target == self.dir_history.id() {
            self.dir_history.pressed = false;
            return true;
        }
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            return button.cancel_pointer_interaction(target);
        }
        if target == self.id() {
            self.window.close_pressed = false;
            self.window.zoom_pressed = false;
            self.window.finish_drag();
            return true;
        }
        false
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if point.y == absolute_bounds.top() && absolute_bounds.contains(point) {
            return Some(self.id());
        }
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.dir_input
            .hit_test(point, content_origin, content_clip)
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.dir_history
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| self.dir_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.dir_list_label
                    .hit_test(point, content_origin, content_clip)
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| absolute_bounds.contains(point).then_some(self.id()))
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        self.dir_input
            .hit_test(point, content_origin, content_clip)
            .map(|_| self.dir_input.id())
            .or_else(|| {
                self.input_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.dir_input.id())
            })
            .or_else(|| {
                self.dir_history
                    .focus_target_at(point, content_origin, content_clip)
            })
            .or_else(|| self.dir_list.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.dir_list_label
                    .hit_test(point, content_origin, content_clip)
                    .map(|_| self.dir_list.id())
            })
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
            .or_else(|| self.first_focusable())
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        let _ = clipboard;
        if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            if button.command() == command {
                return self.handle_internal_command(command);
            }
        }
        EventResult::ignored()
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        let _ = command;
        let _ = clipboard_available;
        if self.buttons.iter().any(|button| button.id() == target) {
            return Some(true);
        }
        None
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                return drag_result;
            }
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.dir_input.id() => {
                let directory = self.resolve_input_directory();
                if directory.is_dir() {
                    self.set_directory(&directory);
                    return EventResult::handled().with_focus(self.dir_list.id());
                }
                return EventResult::handled()
                    .with_focus(self.dir_input.id())
                    .with_feedback(FeedbackUpdate::Set(
                        Feedback::error("Invalid directory.").with_source(self.dir_input.id()),
                    ));
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if target == self.dir_list.id() => {
                return self.handle_internal_command(CM_CHANGE_DIR);
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default) {
                    if let Some(button) = self
                        .buttons
                        .iter_mut()
                        .find(|button| button.id() == default_button)
                    {
                        let result = button.route_event_to(default_button, event);
                        if let Some(command) = result.command_id() {
                            return self.handle_internal_command(command);
                        }
                        return result;
                    }
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => return EventResult::command(CM_CANCEL),
            _ => {}
        }

        let previous_selection = if target == self.dir_list.id() {
            self.dir_list.selected_directory()
        } else {
            None
        };

        let result = if target == self.dir_input.id() {
            self.dir_input.route_event_to(target, event)
        } else if target == self.dir_history.id() {
            self.dir_history.route_event_to(target, event)
        } else if target == self.dir_list.id() {
            self.dir_list.route_event_to(target, event)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_event_to(target, event)
        } else {
            EventResult::ignored()
        };

        if target == self.dir_list.id() && self.dir_list.selected_directory() != previous_selection
        {
            self.sync_selected_directory_to_input();
        }

        if let Some(command) = result.command_id() {
            return self.handle_internal_command(command);
        }
        result
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if target == self.id() {
            let absolute_bounds = self
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let Some(window_clip) = absolute_bounds.intersect(clip) else {
                return EventResult::ignored();
            };
            let close_activated = matches!(
                mouse,
                MouseEvent::Up {
                    button: MouseButton::Left,
                    position,
                } if self
                    .window
                    .close_pressed
                    && self
                        .window
                        .close_button_bounds(absolute_bounds)
                        .and_then(|bounds| bounds.intersect(window_clip))
                        .is_some_and(|bounds| bounds.contains(position))
            );
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            if close_activated {
                return EventResult::command(CM_CANCEL);
            }
            return result;
        }

        let absolute_bounds = self
            .window
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return EventResult::ignored();
        };

        let previous_selection = if target == self.dir_list.id() {
            self.dir_list.selected_directory()
        } else {
            None
        };

        let result = if target == self.dir_input.id() {
            self.dir_input
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.input_label.id() {
            self.input_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.dir_history.id() {
            self.dir_history
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.dir_list.id() {
            self.dir_list
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.dir_list_label.id() {
            self.dir_list_label
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            EventResult::ignored()
        };

        if target == self.dir_list.id() && self.dir_list.selected_directory() != previous_selection
        {
            self.sync_selected_directory_to_input();
        }

        if let Some(command) = result.command_id() {
            return self.handle_internal_command(command);
        }
        result
    }

    fn update_button_roles(&mut self, focused: Option<WidgetId>) {
        let list_focused = focused == Some(self.dir_list.id());
        for button in &mut self.buttons {
            if button.command() == CM_OK {
                button.role = if list_focused {
                    ButtonRole::Normal
                } else {
                    ButtonRole::Default
                };
            } else if button.command() == CM_CHANGE_DIR {
                button.role = if list_focused {
                    ButtonRole::Default
                } else {
                    ButtonRole::Normal
                };
            }
        }
    }

    fn apply_focus_change(&mut self, previous: Option<WidgetId>, current: Option<WidgetId>) {
        if previous == Some(self.dir_input.id()) {
            self.dir_input.set_focus_state(false);
        }
        if current == Some(self.dir_input.id()) {
            self.dir_input.set_focus_state(true);
        }
        self.update_button_roles(current);
    }
}

/// FV-compatible editable change-directory dialog wrapper.
#[derive(Debug, Clone)]
pub struct EditChDirDialog {
    inner: ChDirDialog,
}

impl EditChDirDialog {
    #[must_use]
    pub fn new(id: WidgetId, history_id: u16) -> Self {
        Self {
            inner: ChDirDialog::new(id, history_id),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.inner.id()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.inner = self.inner.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_directory(mut self, directory: impl AsRef<Path>) -> Self {
        self.inner = self.inner.with_directory(directory);
        self
    }
}

impl From<EditChDirDialog> for WidgetNode {
    fn from(value: EditChDirDialog) -> Self {
        Self::ChDirDialog(value.inner)
    }
}

/// One page definition inside a tabbed container.
#[derive(Debug, Clone)]
pub struct TabPage {
    title: String,
    shortcut: Option<char>,
    disabled: bool,
    default_focus: Option<WidgetId>,
    children: Vec<WidgetNode>,
}

impl TabPage {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            shortcut: text_mnemonic(&title),
            title,
            disabled: false,
            default_focus: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_shortcut(mut self, shortcut: char) -> Self {
        self.shortcut = Some(shortcut.to_ascii_uppercase());
        self
    }

    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub const fn with_default_focus(mut self, target: WidgetId) -> Self {
        self.default_focus = Some(target);
        self
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| child.contains_id(id))
    }

    fn focusable_contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| {
            let mut ids = Vec::new();
            child.collect_focusable_ids(&mut ids);
            ids.contains(&id)
        })
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        self.default_focus
            .filter(|target| self.focusable_contains_id(*target))
            .or_else(|| self.children.iter().find_map(WidgetNode::first_focusable))
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
    }
}

/// Header rendering variants for a tab control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRenderMode {
    Wide,
    Compact,
}

#[derive(Debug, Clone, Copy)]
struct TabHeaderLayout {
    left: i32,
    right: i32,
    text_x: i32,
    draw_left_edge: bool,
    draw_right_edge: bool,
}

/// FV-style tabbed group container.
#[derive(Debug, Clone)]
pub struct Tab {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    pages: Vec<TabPage>,
    active_page: usize,
    frame_style: Themed<Style>,
    content_style: Themed<Style>,
    inactive_tab_style: Themed<Style>,
    inactive_hotkey_style: Themed<Style>,
    active_tab_style: Themed<Style>,
    active_hotkey_style: Themed<Style>,
    disabled_tab_style: Themed<Style>,
    render_mode: TabRenderMode,
}

impl Tab {
    const HEADER_HEIGHT: u16 = 3;

    fn disabled_label_style(controls: crate::core::ControlThemeSet) -> Style {
        let disabled = controls.cluster.disabled_style;
        Style {
            foreground: disabled.foreground,
            background: controls.static_text_style.background,
            bold: disabled.bold,
            underline: disabled.underline,
            reverse: disabled.reverse,
        }
    }

    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, pages: Vec<TabPage>) -> Self {
        let theme = Theme::default();
        let controls = theme.dialog_controls;
        let mut tab = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            pages,
            active_page: 0,
            frame_style: Themed::new(theme.dialog.active_frame_style),
            content_style: Themed::new(controls.static_text_style),
            inactive_tab_style: Themed::new(controls.static_text_style),
            inactive_hotkey_style: Themed::new(controls.label.hotkey_style),
            active_tab_style: Themed::new(theme.dialog.active_frame_style),
            active_hotkey_style: Themed::new(theme.dialog.active_frame_style),
            disabled_tab_style: Themed::new(Self::disabled_label_style(controls)),
            render_mode: TabRenderMode::Wide,
        };
        tab.ensure_valid_active_page();
        tab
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
    pub const fn active_page(&self) -> usize {
        self.active_page
    }

    #[must_use]
    pub const fn with_render_mode(mut self, render_mode: TabRenderMode) -> Self {
        self.render_mode = render_mode;
        self
    }

    fn tab_title_width(page: &TabPage) -> i32 {
        marked_text_width(&page.title) as i32
    }

    fn tab_slot_width(&self, index: usize) -> i32 {
        let title_width = Self::tab_title_width(&self.pages[index]);
        match self.render_mode {
            TabRenderMode::Wide => title_width + 4,
            TabRenderMode::Compact => {
                if index == self.active_page {
                    title_width + 2
                } else {
                    title_width + 1
                }
            }
        }
    }

    fn tab_spacing_after(&self, _index: usize) -> i32 {
        match self.render_mode {
            TabRenderMode::Wide => 1,
            TabRenderMode::Compact => 0,
        }
    }

    fn tab_layouts(&self, left_edge: i32, right_limit: i32) -> Vec<TabHeaderLayout> {
        let mut layouts = Vec::with_capacity(self.pages.len());
        let mut header_x = left_edge;
        for (index, _page) in self.pages.iter().enumerate() {
            let width = self.tab_slot_width(index);
            let right = (header_x + width - 1).min(right_limit);
            let (draw_left_edge, draw_right_edge, text_x) = match self.render_mode {
                TabRenderMode::Wide => (true, true, header_x + 2),
                TabRenderMode::Compact => {
                    if index < self.active_page {
                        (true, false, header_x + 1)
                    } else if index == self.active_page {
                        (true, true, header_x + 1)
                    } else {
                        (false, true, header_x)
                    }
                }
            };
            layouts.push(TabHeaderLayout {
                left: header_x,
                right,
                text_x,
                draw_left_edge,
                draw_right_edge,
            });
            header_x = right + 1 + self.tab_spacing_after(index);
            if header_x > right_limit {
                break;
            }
        }
        layouts
    }

    fn apply_theme(&mut self, theme: &Theme, context: ControlThemeContext) {
        let controls = theme.control_themes(context);
        self.frame_style.apply_theme(match context {
            ControlThemeContext::Desktop | ControlThemeContext::Window => {
                theme.window.active_frame_style
            }
            ControlThemeContext::Dialog => theme.dialog.active_frame_style,
        });
        self.content_style.apply_theme(controls.static_text_style);
        self.inactive_tab_style
            .apply_theme(controls.static_text_style);
        self.inactive_hotkey_style
            .apply_theme(controls.label.hotkey_style);
        self.active_tab_style.apply_theme(match context {
            ControlThemeContext::Desktop | ControlThemeContext::Window => {
                theme.window.active_frame_style
            }
            ControlThemeContext::Dialog => theme.dialog.active_frame_style,
        });
        self.active_hotkey_style.apply_theme(match context {
            ControlThemeContext::Desktop | ControlThemeContext::Window => {
                theme.window.active_frame_style
            }
            ControlThemeContext::Dialog => theme.dialog.active_frame_style,
        });
        self.disabled_tab_style
            .apply_theme(Self::disabled_label_style(*controls));

        for page in &mut self.pages {
            for child in &mut page.children {
                child.apply_theme_in_context(theme, context);
            }
        }
    }

    fn active_page_ref(&self) -> Option<&TabPage> {
        self.pages.get(self.active_page)
    }

    fn active_page_mut(&mut self) -> Option<&mut TabPage> {
        self.pages.get_mut(self.active_page)
    }

    fn ensure_valid_active_page(&mut self) {
        if self.pages.is_empty() {
            self.active_page = 0;
            return;
        }
        if self.active_page >= self.pages.len() || self.pages[self.active_page].disabled {
            self.active_page = self
                .pages
                .iter()
                .position(|page| !page.disabled)
                .unwrap_or(0);
        }
    }

    fn select_tab(&mut self, index: usize) -> Option<WidgetId> {
        if index >= self.pages.len() || self.pages[index].disabled {
            return None;
        }
        self.active_page = index;
        self.active_page_ref()
            .and_then(TabPage::first_focusable)
            .or(Some(self.id))
    }

    fn switch_relative(&mut self, delta: i32) -> Option<WidgetId> {
        if self.pages.is_empty() {
            return None;
        }
        let selectable: Vec<usize> = self
            .pages
            .iter()
            .enumerate()
            .filter_map(|(index, page)| (!page.disabled).then_some(index))
            .collect();
        if selectable.is_empty() {
            return None;
        }
        let current_slot = selectable
            .iter()
            .position(|index| *index == self.active_page)
            .unwrap_or(0) as i32;
        let next_slot = (current_slot + delta).rem_euclid(selectable.len() as i32) as usize;
        self.select_tab(selectable[next_slot])
    }

    fn tab_shortcut_index(&self, key: KeyEvent) -> Option<usize> {
        if !key.modifiers.alt {
            return None;
        }
        let KeyCode::Char(ch) = key.code else {
            return None;
        };
        let upper = ch.to_ascii_uppercase();
        self.pages
            .iter()
            .enumerate()
            .find(|(_, page)| !page.disabled && page.shortcut == Some(upper))
            .map(|(index, _)| index)
    }

    fn tab_index_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<usize> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }
        if point.y < absolute_bounds.top() || point.y > absolute_bounds.top() + 1 {
            return None;
        }
        let local = Point::new(
            point.x - absolute_bounds.left(),
            point.y - absolute_bounds.top(),
        );
        for (index, layout) in self
            .tab_layouts(0, self.bounds.size.width as i32 - 2)
            .iter()
            .enumerate()
        {
            if local.x >= layout.left && local.x <= layout.right {
                return Some(index);
            }
        }
        None
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id || self.pages.iter().any(|page| page.contains_id(id))
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        self.active_page_ref()
            .and_then(TabPage::first_focusable)
            .or_else(|| self.active_page_ref().map(|_| self.id))
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        if let Some(page) = self.active_page_ref() {
            let start_len = ids.len();
            page.collect_focusable_ids(ids);
            if ids.len() == start_len {
                ids.push(self.id);
            }
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            if let Some(index) = self.tab_shortcut_index(*key) {
                if index < self.pages.len() && !self.pages[index].disabled {
                    return self
                        .select_tab(index)
                        .map_or_else(EventResult::handled, |focus| {
                            EventResult::handled().with_focus(focus)
                        });
                }
            }
            match key.code {
                KeyCode::PageUp if key.modifiers.control => {
                    if self.pages.iter().any(|page| !page.disabled) {
                        return self
                            .switch_relative(-1)
                            .map_or_else(EventResult::handled, |focus| {
                                EventResult::handled().with_focus(focus)
                            });
                    }
                }
                KeyCode::PageDown if key.modifiers.control => {
                    if self.pages.iter().any(|page| !page.disabled) {
                        return self
                            .switch_relative(1)
                            .map_or_else(EventResult::handled, |focus| {
                                EventResult::handled().with_focus(focus)
                            });
                    }
                }
                _ => {}
            }
        }

        if target == self.id {
            return EventResult::ignored();
        }

        let Some(page) = self.active_page_mut() else {
            return EventResult::ignored();
        };
        for child in &mut page.children {
            let result = child.route_event_to(target, event);
            if result.is_handled() {
                return result;
            }
        }
        EventResult::ignored()
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if !self.contains_id(target) || target == self.id {
            return EventResult::ignored();
        }
        let Some(page) = self.active_page_mut() else {
            return EventResult::ignored();
        };
        for child in &mut page.children {
            let result = child.route_command_to(target, command, clipboard);
            if result.is_handled() {
                return result;
            }
        }
        EventResult::ignored()
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if !self.contains_id(target) || target == self.id {
            return None;
        }
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.command_enabled_for(target, command, clipboard_available))
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }

        if target == self.id {
            if let MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } = mouse
            {
                if let Some(index) = self.tab_index_at(position, parent_origin, clip) {
                    if index < self.pages.len() && !self.pages[index].disabled {
                        return self
                            .select_tab(index)
                            .map_or_else(EventResult::handled, |focus| {
                                EventResult::handled().with_focus(focus)
                            });
                    }
                }
            }
            return EventResult::ignored();
        }

        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let body_origin = absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds
                .size
                .height
                .saturating_sub(Self::HEADER_HEIGHT + 1),
        );
        let Some(body_clip) = body_bounds.intersect(clipped_bounds) else {
            return EventResult::ignored();
        };

        let Some(page) = self.active_page_mut() else {
            return EventResult::ignored();
        };
        for child in &mut page.children {
            let result = child.route_mouse_event_to(target, mouse, body_origin, body_clip);
            if result.is_handled() {
                return result;
            }
        }
        EventResult::ignored()
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }

        if self.tab_index_at(point, parent_origin, clip).is_some() {
            return Some(self.id);
        }

        let body_origin = absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds
                .size
                .height
                .saturating_sub(Self::HEADER_HEIGHT + 1),
        );
        let body_clip = body_bounds.intersect(clipped)?;
        if let Some(page) = self.active_page_ref() {
            for child in page.children.iter().rev() {
                if let Some(target) = child.hit_test(point, body_origin, body_clip) {
                    return Some(target);
                }
            }
        }
        Some(self.id)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        if !clipped.contains(point) {
            return None;
        }

        if self.tab_index_at(point, parent_origin, clip).is_some() {
            return self
                .tab_index_at(point, parent_origin, clip)
                .and_then(|index| self.pages.get(index))
                .and_then(TabPage::first_focusable);
        }

        let body_origin = absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds
                .size
                .height
                .saturating_sub(Self::HEADER_HEIGHT + 1),
        );
        let body_clip = body_bounds.intersect(clipped)?;
        if let Some(page) = self.active_page_ref() {
            for child in page.children.iter().rev() {
                if let Some(target) = child.focus_target_at(point, body_origin, body_clip) {
                    return Some(target);
                }
            }
        }
        self.first_focusable()
    }

    fn draw(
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

        let frame_style = self.frame_style.resolve();
        let content_style = self.content_style.resolve();

        for y in absolute_bounds.top() + Self::HEADER_HEIGHT as i32..absolute_bounds.bottom() {
            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", content_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let top_y = absolute_bounds.top() + Self::HEADER_HEIGHT as i32 - 1;
        for x in absolute_bounds.left() + 1..absolute_bounds.right() - 1 {
            let _ = surface.write_cell(
                Point::new(x, top_y),
                Cell::new("─", frame_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.left(), top_y),
            Cell::new("┌", frame_style),
            surface_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right() - 1, top_y),
            Cell::new("┐", frame_style),
            surface_origin,
            clipped_bounds,
        );
        for y in top_y + 1..absolute_bounds.bottom() - 1 {
            let _ = surface.write_cell(
                Point::new(absolute_bounds.left(), y),
                Cell::new("│", frame_style),
                surface_origin,
                clipped_bounds,
            );
            let _ = surface.write_cell(
                Point::new(absolute_bounds.right() - 1, y),
                Cell::new("│", frame_style),
                surface_origin,
                clipped_bounds,
            );
        }
        for x in absolute_bounds.left() + 1..absolute_bounds.right() - 1 {
            let _ = surface.write_cell(
                Point::new(x, absolute_bounds.bottom() - 1),
                Cell::new("─", frame_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.left(), absolute_bounds.bottom() - 1),
            Cell::new("└", frame_style),
            surface_origin,
            clipped_bounds,
        );
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right() - 1, absolute_bounds.bottom() - 1),
            Cell::new("┘", frame_style),
            surface_origin,
            clipped_bounds,
        );

        let layouts = self.tab_layouts(absolute_bounds.left(), absolute_bounds.right() - 2);
        for (index, page) in self.pages.iter().enumerate() {
            let Some(layout) = layouts.get(index) else {
                break;
            };
            let (tab_style, hotkey_style) = if page.disabled {
                (
                    self.disabled_tab_style.resolve(),
                    self.disabled_tab_style.resolve(),
                )
            } else if index == self.active_page {
                (
                    self.active_tab_style.resolve(),
                    self.active_hotkey_style.resolve(),
                )
            } else {
                (
                    self.inactive_tab_style.resolve(),
                    self.inactive_hotkey_style.resolve(),
                )
            };
            let left = layout.left;
            let right = layout.right;
            let top = absolute_bounds.top();
            let mid = absolute_bounds.top() + 1;

            for x in left..=right {
                let _ = surface.write_cell(
                    Point::new(x, top),
                    Cell::new("─", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_left_edge {
                let _ = surface.write_cell(
                    Point::new(left, top),
                    Cell::new("┌", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_right_edge {
                let _ = surface.write_cell(
                    Point::new(right, top),
                    Cell::new("┐", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            for x in left..=right {
                let _ = surface.write_cell(
                    Point::new(x, mid),
                    Cell::new(" ", tab_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_left_edge {
                let _ = surface.write_cell(
                    Point::new(left, mid),
                    Cell::new("│", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if layout.draw_right_edge {
                let _ = surface.write_cell(
                    Point::new(right, mid),
                    Cell::new("│", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            draw_menu_text(
                surface,
                Point::new(layout.text_x, mid),
                &page.title,
                tab_style,
                hotkey_style,
                surface_origin,
                clipped_bounds,
            );
            if index == self.active_page {
                let left_gap_glyph = if left == absolute_bounds.left() {
                    "│"
                } else {
                    "┘"
                };
                let _ = surface.write_cell(
                    Point::new(left, top_y),
                    Cell::new(left_gap_glyph, frame_style),
                    surface_origin,
                    clipped_bounds,
                );
                for x in left + 1..right {
                    let _ = surface.write_cell(
                        Point::new(x, top_y),
                        Cell::new(" ", content_style),
                        surface_origin,
                        clipped_bounds,
                    );
                }
                let _ = surface.write_cell(
                    Point::new(right, top_y),
                    Cell::new("└", frame_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let body_origin = absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds
                .size
                .height
                .saturating_sub(Self::HEADER_HEIGHT + 1),
        );
        let Some(body_clip) = body_bounds.intersect(clipped_bounds) else {
            return;
        };

        if let Some(page) = self.active_page_ref() {
            for child in &page.children {
                child.draw(surface, body_origin, body_clip, surface_origin, focused);
            }
        }
    }

    fn apply_focus_change(&mut self, previous: Option<WidgetId>, current: Option<WidgetId>) {
        for page in &mut self.pages {
            for child in &mut page.children {
                child.apply_focus_change(previous, current);
            }
        }
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.active_page_mut()?
            .children
            .iter_mut()
            .find_map(WidgetNode::first_invalid)
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if target == self.id {
            return Some(self.help_ctx);
        }
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.help_ctx_for(target))
            .or(Some(self.help_ctx))
    }

    fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.label_hotkey_target(key))
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.feedback_for(target))
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let clipped_bounds = absolute_bounds.intersect(clip)?;
        let body_origin = absolute_bounds.origin.offset(1, Self::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.bounds.size.width.saturating_sub(2),
            self.bounds
                .size
                .height
                .saturating_sub(Self::HEADER_HEIGHT + 1),
        );
        let body_clip = body_bounds.intersect(clipped_bounds)?;
        self.active_page_ref()?
            .children
            .iter()
            .find_map(|child| child.text_cursor_position(body_origin, body_clip, focused))
    }
}

/// An updateable status text view.
///
/// FV's `TStatus` descends from `TParamText` and is meant to be updated by an
/// external activity. The Rust port keeps that same "passive status view"
/// spirit, but uses direct setter APIs instead of pointer-based parameter
/// blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusText {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    update_command: CommandId,
    text: String,
    style: Themed<Style>,
}

impl StatusText {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        update_command: CommandId,
        text: impl Into<String>,
    ) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            update_command,
            text: text.into(),
            style: Themed::new(theme.desktop_controls.gauge.normal_style),
        }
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
    pub const fn update_command(&self) -> CommandId {
        self.update_command
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    fn set_text_content(&mut self, text: impl Into<String>) -> bool {
        let text = text.into();
        let changed = self.text != text;
        self.text = text;
        changed
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        // FV status views do not use ordinary static-text colors. They map
        // through the owner's status palette, which in our theme model lives
        // next to the gauge family because both descend from `TStatus`.
        self.style.apply_theme(controls.gauge.normal_style);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        for (line_index, line) in self.text.lines().enumerate() {
            let y = absolute_bounds.top() + line_index as i32;
            if y >= absolute_bounds.bottom() {
                break;
            }

            surface.write_text(
                Point::new(absolute_bounds.left(), y),
                line,
                self.style.resolve(),
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A desktop/application flavored status text view.
///
/// In FV, `TAppStatus` exists mainly to pick up the application palette
/// instead of dialog/window colors. In the Rust port the desktop owner already
/// provides that palette, so this wrapper is intentionally thin and semantic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppStatusText {
    inner: StatusText,
}

impl AppStatusText {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        update_command: CommandId,
        text: impl Into<String>,
    ) -> Self {
        Self {
            inner: StatusText::new(id, bounds, update_command, text),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.inner.id()
    }

    #[must_use]
    pub const fn update_command(&self) -> CommandId {
        self.inner.update_command()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.inner = self.inner.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.inner = self.inner.with_text(text);
        self
    }
}

impl From<AppStatusText> for WidgetNode {
    fn from(value: AppStatusText) -> Self {
        WidgetNode::StatusText(value.inner)
    }
}

/// A simple digital clock view.
///
/// FV's `TClockView` is a lightweight gadget that redraws a local time string.
/// The Rust port keeps it passive and non-focusable for now. It computes the
/// current time during drawing, so it updates whenever the application redraws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockView {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    style: Themed<Style>,
}

impl ClockView {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            style: Themed::new(theme.desktop_controls.gauge.other_style),
        }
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

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        // `TClockView` uses the owner's secondary color slot in Pascal.
        self.style.apply_theme(controls.gauge.other_style);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.style.resolve();
        let width = self.bounds.size.width as usize;
        for offset in 0..width {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        surface.write_text(
            absolute_bounds.origin,
            &current_local_time_string(),
            style,
            surface_origin,
            clipped_bounds,
        );
    }
}

#[cfg(unix)]
fn current_local_time_string() -> String {
    use std::mem::MaybeUninit;

    let mut now = 0 as libc::time_t;
    unsafe {
        libc::time(&mut now);
        let mut local = MaybeUninit::<libc::tm>::uninit();
        if libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
            return "00:00:00".to_string();
        }
        let local = local.assume_init();
        format!(
            "{:02}:{:02}:{:02}",
            local.tm_hour, local.tm_min, local.tm_sec
        )
    }
}

#[cfg(not(unix))]
fn current_local_time_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let day_seconds = seconds % 86_400;
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}

/// A linked/static text widget with mnemonic behavior.
///
/// Labels use bounds relative to their parent content area, not the global
/// screen. That keeps coordinate translation local to the retained tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    text: String,
    linked_to: Option<WidgetId>,
    show_markers: bool,
    normal_style: Themed<Style>,
    light_style: Themed<Style>,
    hotkey_style: Themed<Style>,
    marker_char: Themed<char>,
}

impl Label {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            text: text.into(),
            linked_to: None,
            show_markers: false,
            normal_style: Themed::new(theme.desktop_controls.label.normal_style),
            light_style: Themed::new(theme.desktop_controls.label.light_style),
            hotkey_style: Themed::new(theme.desktop_controls.label.hotkey_style),
            marker_char: Themed::new(theme.desktop_controls.label.marker_char),
        }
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
    pub fn with_style(mut self, style: Style) -> Self {
        self.normal_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_light_style(mut self, style: Style) -> Self {
        self.light_style.set_override(style);
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn with_link(mut self, target: WidgetId) -> Self {
        self.linked_to = Some(target);
        self
    }

    #[must_use]
    pub const fn with_markers(mut self, show_markers: bool) -> Self {
        self.show_markers = show_markers;
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.label.normal_style);
        self.light_style.apply_theme(controls.label.light_style);
        self.hotkey_style.apply_theme(controls.label.hotkey_style);
        self.marker_char.apply_theme(controls.label.marker_char);
    }

    fn draw(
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

        let linked_is_focused = self.linked_to.is_some_and(|target| Some(target) == focused);
        let style = if linked_is_focused {
            self.light_style.resolve()
        } else {
            self.normal_style.resolve()
        };
        let text_origin = if self.show_markers {
            let marker = if linked_is_focused {
                self.marker_char.resolve()
            } else {
                ' '
            };
            let _ = surface.write_cell(
                absolute_bounds.origin,
                Cell::new(marker.to_string(), style),
                surface_origin,
                clipped_bounds,
            );
            absolute_bounds.origin.offset(1, 0)
        } else {
            absolute_bounds.origin
        };

        draw_menu_text(
            surface,
            text_origin,
            &self.text,
            style,
            self.hotkey_style.resolve(),
            surface_origin,
            clipped_bounds,
        );
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => self
                .linked_to
                .map(|target| EventResult::handled().with_focus(target))
                .unwrap_or_else(EventResult::handled),
            _ => EventResult::ignored(),
        }
    }

    fn matches_mnemonic(&self, key: KeyEvent) -> Option<WidgetId> {
        let KeyEvent {
            code: KeyCode::Char(ch),
            modifiers,
        } = key
        else {
            return None;
        };
        if !modifiers.alt {
            return None;
        }

        let mut chars = self.text.chars();
        while let Some(current) = chars.next() {
            if current == '~' {
                let mnemonic = chars.next()?.to_ascii_uppercase();
                return (mnemonic == ch.to_ascii_uppercase())
                    .then_some(self.linked_to)
                    .flatten();
            }
        }

        None
    }
}

/// A small linked history trigger placed next to an input line.
///
/// In FV this is a dedicated control rather than a generic button. It exists
/// to advertise that a field has stored values and to open the transient
/// history chooser without making the input line itself visually heavier.
#[derive(Debug, Clone)]
pub struct History {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    linked_to: WidgetId,
    history_id: u16,
    pressed: bool,
    side_style: Themed<Style>,
    arrow_style: Themed<Style>,
}

impl History {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, linked_to: WidgetId, history_id: u16) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            linked_to,
            history_id,
            pressed: false,
            side_style: Themed::new(theme.desktop_controls.history.side_style),
            arrow_style: Themed::new(theme.desktop_controls.history.arrow_style),
        }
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
    pub const fn linked_to(&self) -> WidgetId {
        self.linked_to
    }

    #[must_use]
    pub const fn history_id(&self) -> u16 {
        self.history_id
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.side_style.apply_theme(controls.history.side_style);
        self.arrow_style.apply_theme(controls.history.arrow_style);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        _focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let symbols = if self.pressed {
            ["▐", "▼", "▌"]
        } else {
            ["▌", "▼", "▐"]
        };

        for offset in 0..self.bounds.size.width as i32 {
            let position = absolute_bounds.origin.offset(offset, 0);
            let symbol = symbols.get(offset as usize).copied().unwrap_or(" ");
            let style = if offset == 1 {
                self.arrow_style.resolve()
            } else {
                self.side_style.resolve()
            };
            let _ = surface.write_cell(
                position,
                Cell::new(symbol, style),
                surface_origin,
                clipped_bounds,
            );
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                EventResult::command(CM_FILE_HISTORY).with_focus(self.linked_to)
            }
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                self.pressed = true;
                EventResult::handled().with_focus(self.linked_to)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && hit_bounds.contains(position) {
                    EventResult::command(CM_FILE_HISTORY).with_focus(self.linked_to)
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { position } => {
                if self.pressed {
                    self.pressed = hit_bounds.contains(position);
                    return EventResult::handled().with_focus(self.linked_to);
                }
                EventResult::ignored()
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.hit_test(point, parent_origin, clip)
            .map(|_| self.linked_to)
    }
}

/// A read-only single-line chooser that opens a popup list.
///
/// Free Vision does not ship a stock dropdown, but the history chooser pieces
/// already give us the right interaction model for a compact "closed field
/// opens list window" control. The widget itself owns stable item ordering,
/// while the popup window is reused from the history family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropDown {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    items: Vec<String>,
    selected: usize,
    pressed: bool,
    normal_style: Themed<Style>,
    focused_style: Themed<Style>,
    divider_style: Themed<Style>,
    arrow_style: Themed<Style>,
}

impl DropDown {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        let mut drop_down = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            items,
            selected: 0,
            pressed: false,
            normal_style: Themed::new(theme.desktop_controls.drop_down.normal_style),
            focused_style: Themed::new(theme.desktop_controls.drop_down.focused_style),
            divider_style: Themed::new(theme.desktop_controls.drop_down.divider_style),
            arrow_style: Themed::new(theme.desktop_controls.drop_down.arrow_style),
        };
        drop_down.clamp_selected();
        drop_down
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
    pub fn items(&self) -> &[String] {
        &self.items
    }

    #[must_use]
    pub fn selected_index(&self) -> usize {
        self.selected
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.items.get(self.selected).map(String::as_str)
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self.clamp_selected();
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style
            .apply_theme(controls.drop_down.normal_style);
        self.focused_style
            .apply_theme(controls.drop_down.focused_style);
        self.divider_style
            .apply_theme(controls.drop_down.divider_style);
        self.arrow_style.apply_theme(controls.drop_down.arrow_style);
    }

    fn draw(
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
        if self.bounds.size.width == 0 {
            return;
        }

        let has_focus = focused == Some(self.id);
        let field_style = if has_focus {
            self.focused_style.resolve()
        } else {
            self.normal_style.resolve()
        };
        let arrow_style = self.arrow_style.resolve();
        let width = self.bounds.size.width as usize;
        let text_width = width.saturating_sub(3);

        for offset in 0..width {
            let position = absolute_bounds.origin.offset(offset as i32, 0);
            let style = match offset {
                idx if idx + 2 == width => field_style,
                idx if idx + 1 == width => arrow_style,
                _ => field_style,
            };
            let symbol = match offset {
                idx if idx + 2 == width => " ",
                idx if idx + 1 == width => "▼",
                _ => " ",
            };
            let _ = surface.write_cell(
                position,
                Cell::new(symbol, style),
                surface_origin,
                clipped_bounds,
            );
        }

        if let Some(text) = self.selected_text() {
            let visible_text: String = text.chars().take(text_width).collect();
            surface.write_text(
                Point::new(absolute_bounds.left() + 1, absolute_bounds.top()),
                &visible_text,
                field_style,
                surface_origin,
                clipped_bounds,
            );
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                EventResult::command(CM_OPEN_DROP_DOWN).with_focus(self.id)
            }
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                self.pressed = true;
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Move { position } => {
                if self.pressed {
                    self.pressed = hit_bounds.contains(position);
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && hit_bounds.contains(position) {
                    EventResult::command(CM_OPEN_DROP_DOWN).with_focus(self.id)
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.hit_test(point, parent_origin, clip)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }
        self.pressed = false;
        true
    }

    fn set_selected(&mut self, selected: usize) -> bool {
        if self.items.is_empty() {
            self.selected = 0;
            return false;
        }
        let selected = selected.min(self.items.len() - 1);
        let changed = self.selected != selected;
        self.selected = selected;
        changed
    }

    fn set_text_selection(&mut self, text: &str) -> FeedbackUpdate {
        if let Some(index) = self.items.iter().position(|item| item == text) {
            self.selected = index;
        }
        FeedbackUpdate::ClearFrom(self.id)
    }

    fn clamp_selected(&mut self) {
        if self.items.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.items.len() - 1);
        }
    }
}

/// A non-interactive single-line progress indicator.
///
/// Free Vision does not include a stock progress bar, so this is a deliberate
/// Rust extension for long-running tasks. It keeps the API small on purpose:
/// a numeric range, a current position, and an optional centered percentage
/// label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressBar {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    min: u32,
    max: u32,
    position: u32,
    label: bool,
    empty_style: Themed<Style>,
    filled_style: Themed<Style>,
    label_style: Themed<Style>,
}

impl ProgressBar {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        let theme = Theme::default();
        let mut progress_bar = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            min,
            max,
            position: min,
            label: false,
            empty_style: Themed::new(theme.desktop_controls.progress_bar.empty_style),
            filled_style: Themed::new(theme.desktop_controls.progress_bar.filled_style),
            label_style: Themed::new(theme.desktop_controls.progress_bar.label_style),
        };
        progress_bar.clamp_position();
        progress_bar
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
    pub const fn with_label(mut self, label: bool) -> Self {
        self.label = label;
        self
    }

    #[must_use]
    pub fn with_position(mut self, position: u32) -> Self {
        self.position = position;
        self.clamp_position();
        self
    }

    fn set_position(&mut self, position: u32) -> bool {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let clamped = position.clamp(lower, upper);
        let changed = self.position != clamped;
        self.position = clamped;
        changed
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.empty_style
            .apply_theme(controls.progress_bar.empty_style);
        self.filled_style
            .apply_theme(controls.progress_bar.filled_style);
        self.label_style
            .apply_theme(controls.progress_bar.label_style);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let width = self.bounds.size.width as usize;
        if width == 0 {
            return;
        }

        let filled_width = self.filled_width(width);
        let empty_style = self.empty_style.resolve();
        let filled_style = self.filled_style.resolve();

        for offset in 0..width {
            let style = if offset < filled_width {
                filled_style
            } else {
                empty_style
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }

        if !self.label {
            return;
        }

        let text = format!("{}%", self.percent_complete());
        let text_width = text.chars().count();
        if text_width == 0 || text_width > width {
            return;
        }
        let start = (width - text_width) / 2;
        let emphasis = self.label_style.resolve();
        for (index, ch) in text.chars().enumerate() {
            let column = start + index;
            let segment_style = if column < filled_width {
                filled_style
            } else {
                empty_style
            };
            let label_style = Style {
                foreground: emphasis.foreground,
                background: segment_style.background,
                bold: emphasis.bold,
                underline: emphasis.underline,
                reverse: emphasis.reverse,
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(column as i32, 0),
                Cell::new(ch.to_string(), label_style),
                surface_origin,
                clipped_bounds,
            );
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id)
    }

    fn clamp_position(&mut self) {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        self.position = self.position.clamp(lower, upper);
    }

    fn filled_width(&self, width: usize) -> usize {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return width;
        }
        let completed = self.position.saturating_sub(lower);
        ((completed as u64 * width as u64) / span as u64) as usize
    }

    fn percent_complete(&self) -> u32 {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return 100;
        }
        let completed = self.position.saturating_sub(lower);
        ((completed as u64 * 100) / span as u64) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GaugeState {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    min: u32,
    max: u32,
    current: u32,
    normal_style: Themed<Style>,
    other_style: Themed<Style>,
    highlight_style: Themed<Style>,
    empty_style: Themed<Style>,
    filled_style: Themed<Style>,
}

impl GaugeState {
    fn new(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        let theme = Theme::default();
        let mut state = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            min,
            max,
            current: min,
            normal_style: Themed::new(theme.desktop_controls.gauge.normal_style),
            other_style: Themed::new(theme.desktop_controls.gauge.other_style),
            highlight_style: Themed::new(theme.desktop_controls.gauge.highlight_style),
            empty_style: Themed::new(theme.desktop_controls.gauge.empty_style),
            filled_style: Themed::new(theme.desktop_controls.gauge.filled_style),
        };
        state.clamp_current();
        state
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.gauge.normal_style);
        self.other_style.apply_theme(controls.gauge.other_style);
        self.highlight_style
            .apply_theme(controls.gauge.highlight_style);
        self.empty_style.apply_theme(controls.gauge.empty_style);
        self.filled_style.apply_theme(controls.gauge.filled_style);
    }

    fn set_current(&mut self, current: u32) -> bool {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let clamped = current.clamp(lower, upper);
        let changed = self.current != clamped;
        self.current = clamped;
        changed
    }

    fn clamp_current(&mut self) {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        self.current = self.current.clamp(lower, upper);
    }

    fn percent_complete(&self) -> u32 {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return 100;
        }
        let completed = self.current.saturating_sub(lower);
        ((completed as u64 * 100) / span as u64) as u32
    }

    fn filled_width(&self, width: usize) -> usize {
        let lower = self.min.min(self.max);
        let upper = self.min.max(self.max);
        let span = upper.saturating_sub(lower);
        if span == 0 {
            return width;
        }
        let completed = self.current.saturating_sub(lower);
        ((completed as u64 * width as u64) / span as u64) as usize
    }
}

/// A textual numeric gauge.
///
/// This mirrors the concrete `TGauge` behavior more closely than our Rust
/// `ProgressBar`: it is part of the status/gauge family and simply displays
/// the current value as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gauge {
    state: GaugeState,
}

impl Gauge {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.state.normal_style.resolve();
        for offset in 0..self.state.bounds.size.width as usize {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        surface.write_text(
            absolute_bounds.origin,
            &self.state.current.to_string(),
            style,
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A centered textual percentage gauge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PercentGauge {
    state: GaugeState,
}

impl PercentGauge {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.state.normal_style.resolve();
        let width = self.state.bounds.size.width as usize;
        for offset in 0..width {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let text = format!("{}%", self.state.percent_complete());
        let text_width = text.chars().count();
        let start = width.saturating_sub(text_width) / 2;
        surface.write_text(
            absolute_bounds.origin.offset(start as i32, 0),
            &text,
            style,
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A filled bar gauge with centered percentage text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarGauge {
    state: GaugeState,
}

impl BarGauge {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, min: u32, max: u32) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let width = self.state.bounds.size.width as usize;
        if width == 0 {
            return;
        }
        let empty_style = self.state.empty_style.resolve();
        let filled_style = self.state.filled_style.resolve();
        let filled_width = self.state.filled_width(width);
        for offset in 0..width {
            let style = if offset < filled_width {
                filled_style
            } else {
                empty_style
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let text = format!("{}%", self.state.percent_complete());
        let text_width = text.chars().count();
        let start = width.saturating_sub(text_width) / 2;
        let label_style = if self.state.percent_complete() < 50 {
            empty_style
        } else {
            filled_style
        };
        surface.write_text(
            absolute_bounds.origin.offset(start as i32, 0),
            &text,
            label_style,
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A left- or right-facing arrow fill gauge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrowGauge {
    state: GaugeState,
    right: bool,
}

impl ArrowGauge {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, min: u32, max: u32, right: bool) -> Self {
        Self {
            state: GaugeState::new(id, bounds, min, max),
            right,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let width = self.state.bounds.size.width as usize;
        let style = self.state.normal_style.resolve();
        let fill_width = self.state.filled_width(width);
        let arrow = if self.right { ">" } else { "<" };
        for offset in 0..width {
            let symbol = if self.right {
                (offset < fill_width).then_some(arrow).unwrap_or(" ")
            } else if offset >= width.saturating_sub(fill_width) {
                arrow
            } else {
                " "
            };
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(symbol, style),
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A one-cell spinner gauge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpinnerGauge {
    state: GaugeState,
}

impl SpinnerGauge {
    const GLYPHS: [&'static str; 4] = ["│", "/", "─", "\\"];

    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect) -> Self {
        let mut state = GaugeState::new(id, bounds, 1, 4);
        let _ = state.set_current(1);
        Self { state }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.state.id
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.state.bounds
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.state.help_ctx
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.state.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_current(mut self, current: u32) -> Self {
        let _ = self.state.set_current(current);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.state.apply_control_theme(controls);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self
            .state
            .bounds
            .translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.state.normal_style.resolve();
        let width = self.state.bounds.size.width as usize;
        for offset in 0..width {
            let _ = surface.write_cell(
                absolute_bounds.origin.offset(offset as i32, 0),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let glyph_index = self.state.current.saturating_sub(1) as usize % Self::GLYPHS.len();
        let x = (width.saturating_sub(1) / 2) as i32;
        let _ = surface.write_cell(
            absolute_bounds.origin.offset(x, 0),
            Cell::new(Self::GLYPHS[glyph_index], style),
            surface_origin,
            clipped_bounds,
        );
    }
}

/// A single-line editable text field.
///
/// This is the first dialog control that meaningfully separates "focused
/// control handles the key" from "dialog default button handles Enter". It is
/// intentionally small at first: local editing, visible focus, and no
/// horizontal scrolling yet.
#[derive(Debug, Clone)]
pub struct InputLine {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    max_len: usize,
    password: bool,
    text: String,
    cursor: usize,
    selection_anchor: Option<usize>,
    validator: Option<InputValidator>,
    validation_message: Option<Cow<'static, str>>,
    style: Themed<Style>,
    focused_style: Themed<Style>,
    invalid_style: Themed<Style>,
    selection_style: Themed<Style>,
    cursor_style: Themed<Style>,
}

impl InputLine {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, max_len: usize) -> Self {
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

    fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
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

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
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

    fn draw(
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

        // FV reserves the first cell as left padding / scroll-arrow space and
        // the last cell for the right-side indicator. Text therefore starts in
        // the second cell, not at the view origin.
        let visible: Vec<char> = self
            .text
            .chars()
            .take(text_width)
            .map(|ch| if self.password && ch != ' ' { '*' } else { ch })
            .collect();
        for offset in 0..width {
            let position = absolute_bounds.origin.offset(offset as i32, 0);
            let text_index = offset.checked_sub(1);
            let symbol = text_index
                .and_then(|index| visible.get(index))
                .copied()
                .unwrap_or(' ');
            let style = if text_index.is_some_and(|index| {
                selection.is_some_and(|(start, end)| (start..end).contains(&index))
            }) {
                self.selection_style.resolve()
            } else {
                base_style
            };

            let _ = surface.write_cell(
                position,
                Cell::new(symbol.to_string(), style),
                surface_origin,
                clipped_bounds,
            );
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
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

    fn route_mouse_event_to(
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
            MouseEvent::Move { position } => {
                // Drag selection should continue to work even after the pointer
                // leaves the field, so the position is clamped to the input's
                // horizontal extent rather than rejected outside its bounds.
                let new_cursor = self.mouse_cursor(position, absolute_bounds);
                self.move_cursor_to(new_cursor, true);
                EventResult::handled()
            }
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

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
    }

    fn clamp_state(&mut self) {
        let len = self.char_len();
        if len > self.max_len {
            self.text = self.text.chars().take(self.max_len).collect();
        }

        self.cursor = self.cursor.min(self.char_len());
        self.selection_anchor = self
            .selection_anchor
            .map(|anchor| anchor.min(self.char_len()));
    }

    fn set_focus_state(&mut self, focused: bool) {
        if focused {
            self.select_all(true);
        }
    }

    fn set_modal_focus_state(&mut self, focused: bool) {
        if focused {
            self.selection_anchor = None;
        }
    }

    fn select_all(&mut self, enable: bool) {
        self.cursor = 0;
        self.selection_anchor = if enable {
            let len = self.char_len();
            (len > 0).then_some(len)
        } else {
            None
        };
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        (!self.revalidate()).then_some(self.id)
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        (self.id == target).then(|| {
            Feedback::error(
                self.validation_message
                    .clone()
                    .unwrap_or_else(|| Cow::Borrowed("Input is not valid.")),
            )
            .with_source(self.id)
        })
    }

    fn char_len(&self) -> usize {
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
        (text_column as usize).min(self.char_len())
    }

    fn selection_range(&self) -> Option<(usize, usize)> {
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
        let Some(candidate) = validated_candidate else {
            return None;
        };

        self.text = candidate;
        self.cursor = validated_cursor.unwrap_or(cursor);
        self.selection_anchor = None;
        self.clamp_state();
        self.validation_feedback_update()
    }

    fn revalidate(&mut self) -> bool {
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

    fn text_cursor_position(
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
        let cursor_x = absolute_bounds.left() + 1 + self.cursor.min(width.saturating_sub(2)) as i32;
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
    input_line: InputLine,
}

impl ModalInputLine {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, max_len: usize) -> Self {
        Self {
            input_line: InputLine::new(id, bounds, max_len),
        }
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

    fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        let feedback = self.input_line.set_text_content(text);
        self.input_line.selection_anchor = None;
        feedback
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.input_line.apply_control_theme(controls);
    }

    fn draw(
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

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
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

    fn route_mouse_event_to(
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
            | MouseEvent::ScrollUp { position }
            | MouseEvent::ScrollDown { position } => position,
        };

        if !absolute_bounds.contains(position) && hit_region.contains(position) {
            return EventResult::command(CM_CANCEL).with_focus(self.id());
        }

        self.input_line
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    fn hit_test(&self, point: Point, _parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        clip.contains(point).then_some(self.id())
    }

    fn focus_target_at(&self, point: Point, _parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        clip.contains(point).then_some(self.id())
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.input_line.first_invalid()
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.input_line.feedback_for(target)
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.input_line
            .text_cursor_position(parent_origin, clip, focused)
    }

    fn set_focus_state(&mut self, focused: bool) {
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
    input_line: InputLine,
    history_id: u16,
}

impl BrowseInputLine {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, max_len: usize, history_id: u16) -> Self {
        Self {
            input_line: InputLine::new(id, bounds, max_len),
            history_id,
        }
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
    pub const fn history_id(&self) -> u16 {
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

    fn set_text_content(&mut self, text: impl Into<String>) -> Option<FeedbackUpdate> {
        self.input_line.set_text_content(text)
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.input_line.apply_control_theme(controls);
    }

    fn draw(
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

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.input_line.route_event_to(target, event)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.input_line
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.input_line.hit_test(point, parent_origin, clip)
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.input_line.first_invalid()
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.input_line.feedback_for(target)
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.input_line
            .text_cursor_position(parent_origin, clip, focused)
    }

    fn set_focus_state(&mut self, focused: bool) {
        self.input_line.set_focus_state(focused);
    }
}

/// A one-column scrolling chooser modeled after FV's `TListBox`.
///
/// The Pascal implementation is built on top of `TListViewer`, but for the
/// first Rust pass we keep the public control concrete and predictable:
/// a list of strings with FV-style focus, top-item scrolling, and palette
/// roles. That gives dialogs a very common control now without locking us out
/// of a later `TListViewer` extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListBox {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    items: Vec<String>,
    focused_item: usize,
    top_item: usize,
    horizontal_offset: usize,
    pressed_item: Option<usize>,
    show_divider: bool,
    horizontal_scrollbar: Option<StandardScrollBar>,
    vertical_scrollbar: Option<StandardScrollBar>,
    normal_style: Themed<Style>,
    focused_style: Themed<Style>,
    selected_style: Themed<Style>,
    divider_style: Themed<Style>,
}

impl ListBox {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        let mut list_box = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            items,
            focused_item: 0,
            top_item: 0,
            horizontal_offset: 0,
            pressed_item: None,
            show_divider: true,
            horizontal_scrollbar: None,
            vertical_scrollbar: None,
            normal_style: Themed::new(theme.desktop_controls.list_viewer.normal_style),
            focused_style: Themed::new(theme.desktop_controls.list_viewer.focused_style),
            selected_style: Themed::new(theme.desktop_controls.list_viewer.selected_style),
            divider_style: Themed::new(theme.desktop_controls.list_viewer.divider_style),
        };
        list_box.clamp_state();
        list_box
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
    pub fn selected(&self) -> Option<usize> {
        (!self.items.is_empty()).then_some(self.focused_item)
    }

    #[must_use]
    pub fn top_item(&self) -> usize {
        self.top_item
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.focus_item(selected);
        self
    }

    #[must_use]
    pub const fn without_divider(mut self) -> Self {
        self.show_divider = false;
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.horizontal_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::horizontal(),
            &Theme::default(),
        ));
        self.sync_horizontal_scrollbar();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.vertical_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::vertical(),
            &Theme::default(),
        ));
        self.sync_vertical_scrollbar();
        self
    }

    fn is_focusable(&self) -> bool {
        !self.items.is_empty() && !self.bounds.size.is_empty()
    }

    fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.normal_style
            .apply_theme(controls.list_viewer.normal_style);
        self.focused_style
            .apply_theme(controls.list_viewer.focused_style);
        self.selected_style
            .apply_theme(controls.list_viewer.selected_style);
        self.divider_style
            .apply_theme(controls.list_viewer.divider_style);
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme(theme);
        }
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme(theme);
        }
    }

    fn draw(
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
        if self.bounds.size.is_empty() {
            return;
        }

        let rows = self.visible_rows();
        let divider_x = self.show_divider.then_some(absolute_bounds.right() - 1);
        let row_right = divider_x.unwrap_or_else(|| absolute_bounds.right());
        let text_width = self.content_text_width();
        let has_focus = focused == Some(self.id);

        for row in 0..rows {
            let item_index = self.top_item + row;
            let row_y = absolute_bounds.top() + row as i32;
            let row_style = if item_index == self.focused_item && item_index < self.items.len() {
                if has_focus {
                    self.focused_style.resolve()
                } else {
                    self.selected_style.resolve()
                }
            } else {
                self.normal_style.resolve()
            };

            for x in absolute_bounds.left()..row_right {
                let _ = surface.write_cell(
                    Point::new(x, row_y),
                    Cell::new(" ", row_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
            if let Some(divider_x) = divider_x {
                let _ = surface.write_cell(
                    Point::new(divider_x, row_y),
                    Cell::new("│", self.divider_style.resolve()),
                    surface_origin,
                    clipped_bounds,
                );
            }

            if let Some(text) = self.items.get(item_index) {
                let visible_text: String = text
                    .chars()
                    .skip(self.horizontal_offset)
                    .take(text_width)
                    .collect();
                surface.write_text(
                    Point::new(absolute_bounds.left() + 1, row_y),
                    &visible_text,
                    row_style,
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        if self.has_active_horizontal_scrollbar() {
            if let Some(scrollbar) = &self.horizontal_scrollbar {
                scrollbar.draw(
                    surface,
                    self.horizontal_scrollbar_bounds(absolute_bounds),
                    clip,
                    surface_origin,
                );
            }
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

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        let handled = match event {
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item_relative(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item_relative(1),
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item_relative(-(self.visible_rows() as i32))
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item_relative(self.visible_rows() as i32)
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item(0),
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item(self.items.len().saturating_sub(1))
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if modifiers.control => self.focus_item(0),
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if modifiers.control => self.focus_item(self.items.len().saturating_sub(1)),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.scroll_horizontal(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.scroll_horizontal(1),
            _ => false,
        };

        if handled {
            EventResult::handled()
        } else {
            EventResult::ignored()
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let horizontal_scrollbar_hit_bounds = self
            .horizontal_scrollbar
            .as_ref()
            .filter(|_| self.has_active_horizontal_scrollbar())
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let vertical_scrollbar_hit_bounds = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));

        let horizontal_scrollbar_value = if let (Some(scrollbar), Some(bounds)) = (
            &mut self.horizontal_scrollbar,
            horizontal_scrollbar_hit_bounds,
        ) {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value.max(0) as usize)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = horizontal_scrollbar_value {
            self.horizontal_offset = value.min(self.max_horizontal_offset());
            return EventResult::handled().with_focus(self.id);
        }

        let scrollbar_value = if let (Some(scrollbar), Some(bounds)) =
            (&mut self.vertical_scrollbar, vertical_scrollbar_hit_bounds)
        {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value.max(0) as usize)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = scrollbar_value {
            // FV pairs a list viewer with a neighboring scrollbar, so the
            // mouse interaction should stay local to the list control even
            // though the scrollbar lives just outside the item rectangle.
            let _ = self.focus_item(value);
            return EventResult::handled().with_focus(self.id);
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                if let Some(item) = self.item_at_position(position, absolute_bounds) {
                    self.focus_item(item);
                    self.pressed_item = Some(item);
                }
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Move { position } => {
                if self.pressed_item.is_some() && hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        self.focus_item(item);
                    }
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed_item.take();
                if hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        self.focus_item(item);
                    }
                    if was_pressed.is_some() {
                        return EventResult::handled().with_focus(self.id);
                    }
                }
                EventResult::ignored()
            }
            MouseEvent::ScrollUp { position }
                if hit_bounds.contains(position)
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                let _ = self.focus_item_relative(-1);
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::ScrollDown { position }
                if hit_bounds.contains(position)
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                let _ = self.focus_item_relative(1);
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let content_hit = absolute_bounds
            .intersect(clip)
            .is_some_and(|bounds| bounds.contains(point));
        let scrollbar_hit = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip))
            .is_some_and(|bounds| bounds.contains(point));
        let horizontal_scrollbar_hit = self
            .horizontal_scrollbar
            .as_ref()
            .filter(|_| self.has_active_horizontal_scrollbar())
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip))
            .is_some_and(|bounds| bounds.contains(point));

        (content_hit || scrollbar_hit || horizontal_scrollbar_hit).then_some(self.id)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }

        self.pressed_item = None;
        true
    }

    fn visible_rows(&self) -> usize {
        self.bounds.size.height as usize
    }

    fn content_text_width(&self) -> usize {
        // FV list-style rows keep a one-cell left margin before the text.
        // When the explicit divider is suppressed, we still leave a matching
        // trailing margin so long entries do not butt directly against the
        // right edge or an attached scrollbar.
        let reserved_columns = if self.show_divider { 2 } else { 2 };
        self.bounds.size.width.saturating_sub(reserved_columns) as usize
    }

    fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom(),
            absolute_bounds.size.width,
            1,
        )
    }

    fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right(),
            absolute_bounds.top(),
            1,
            absolute_bounds.size.height,
        )
    }

    fn max_horizontal_offset(&self) -> usize {
        self.items
            .iter()
            .map(|item| item.chars().count())
            .max()
            .unwrap_or(0)
            .saturating_sub(self.content_text_width())
    }

    fn has_active_horizontal_scrollbar(&self) -> bool {
        self.horizontal_scrollbar.is_some() && self.max_horizontal_offset() > 0
    }

    fn max_top_item(&self) -> usize {
        self.items.len().saturating_sub(self.visible_rows())
    }

    fn clamp_state(&mut self) {
        if self.items.is_empty() {
            self.focused_item = 0;
            self.top_item = 0;
            self.horizontal_offset = 0;
            return;
        }

        self.focused_item = self.focused_item.min(self.items.len() - 1);
        self.top_item = self.top_item.min(self.max_top_item());
        self.horizontal_offset = self.horizontal_offset.min(self.max_horizontal_offset());
        self.sync_horizontal_scrollbar();
        self.sync_vertical_scrollbar();
    }

    fn focus_item_relative(&mut self, delta: i32) -> bool {
        if self.items.is_empty() {
            return false;
        }

        let next = (self.focused_item as i32 + delta).clamp(0, self.items.len() as i32 - 1);
        self.focus_item(next as usize)
    }

    fn focus_item(&mut self, item: usize) -> bool {
        if self.items.is_empty() {
            self.focused_item = 0;
            self.top_item = 0;
            return false;
        }

        let item = item.min(self.items.len() - 1);
        let changed = self.focused_item != item;
        self.focused_item = item;
        if item < self.top_item {
            self.top_item = item;
        } else {
            let visible_rows = self.visible_rows();
            if visible_rows > 0 && item >= self.top_item + visible_rows {
                self.top_item = item + 1 - visible_rows;
            }
        }
        self.top_item = self.top_item.min(self.max_top_item());
        self.sync_vertical_scrollbar();
        changed
    }

    fn scroll_horizontal(&mut self, delta: i32) -> bool {
        if !self.has_active_horizontal_scrollbar() {
            return false;
        }

        let max = self.max_horizontal_offset();
        let new_offset = (self.horizontal_offset as i32 + delta).clamp(0, max as i32) as usize;
        let changed = self.horizontal_offset != new_offset;
        self.horizontal_offset = new_offset;
        self.sync_horizontal_scrollbar();
        changed
    }

    fn item_at_position(&self, position: Point, absolute_bounds: Rect) -> Option<usize> {
        if !absolute_bounds.contains(position) {
            return None;
        }

        let local_y = (position.y - absolute_bounds.top()) as usize;
        let item = self.top_item + local_y;
        (item < self.items.len()).then_some(item)
    }

    fn sync_vertical_scrollbar(&mut self) {
        let max = self.items.len().saturating_sub(1) as i32;
        let page_step = self.visible_rows().saturating_sub(1).max(1) as i32;
        let value = self.focused_item as i32;
        let Some(scrollbar) = &mut self.vertical_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }

    fn sync_horizontal_scrollbar(&mut self) {
        let max = self.max_horizontal_offset() as i32;
        let page_step = self.content_text_width().saturating_sub(1).max(1) as i32;
        let value = self.horizontal_offset as i32;
        let Some(scrollbar) = &mut self.horizontal_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }
}

/// FV-style list box with inline modal field editing.
///
/// The original `TEditListBox` opens a `TModalInputLine` over the focused row
/// when `Alt+E` is pressed. Rust keeps the first public version intentionally
/// concrete: a one-column editable list that reuses `ListBox` for scrolling
/// and `ModalInputLine` for the transient edit session.
#[derive(Debug, Clone)]
pub struct EditListBox {
    list_box: ListBox,
    validator: Option<InputValidator>,
    editor: Option<ModalInputLine>,
}

impl EditListBox {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            list_box: ListBox::new(id, bounds, items),
            validator: None,
            editor: None,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.list_box.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.list_box.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.list_box.help_ctx()
    }

    #[must_use]
    pub fn items(&self) -> &[String] {
        &self.list_box.items
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.list_box.selected()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.selected()
            .and_then(|index| self.list_box.items.get(index).map(String::as_str))
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.list_box = self.list_box.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.list_box = self.list_box.with_selected(selected);
        self
    }

    #[must_use]
    pub fn without_divider(mut self) -> Self {
        self.list_box = self.list_box.without_divider();
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.list_box = self.list_box.with_horizontal_scrollbar();
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.list_box = self.list_box.with_vertical_scrollbar();
        self
    }

    #[must_use]
    pub fn with_validator(mut self, validator: fn(&str) -> ValidationResult) -> Self {
        self.validator = Some(InputValidator::custom(validator));
        self
    }

    #[must_use]
    pub fn with_input_validator(mut self, validator: InputValidator) -> Self {
        self.validator = Some(validator);
        self
    }

    fn is_focusable(&self) -> bool {
        self.list_box.is_focusable()
    }

    fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.list_box.apply_theme(theme, controls);
        if let Some(editor) = &mut self.editor {
            editor.apply_control_theme(controls);
        }
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.list_box
            .draw(surface, parent_origin, clip, surface_origin, focused);
        if let Some(editor) = &self.editor {
            let editor_focus = (focused == Some(self.id())).then_some(editor.id());
            editor.draw(surface, parent_origin, clip, surface_origin, editor_focus);
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        if self.editor.is_some() {
            return self.route_event_to_editor(event);
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Char('e') | KeyCode::Char('E'),
                modifiers,
            }) if modifiers.alt && !modifiers.control => {
                return if self.start_editing() {
                    EventResult::handled().with_focus(self.id())
                } else {
                    EventResult::ignored()
                };
            }
            _ => {}
        }

        self.list_box.route_event_to(target, event)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        if self.editor.is_some() {
            return self.route_mouse_event_to_editor(mouse, parent_origin, clip);
        }

        self.list_box
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        if self.editor.is_some() {
            return clip.contains(point).then_some(self.id());
        }
        self.list_box.hit_test(point, parent_origin, clip)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        if self.editor.is_some() {
            return clip.contains(point).then_some(self.id());
        }
        self.list_box.hit_test(point, parent_origin, clip)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.editor.is_some() {
            return self.id() == target;
        }
        self.list_box.cancel_pointer_interaction(target)
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        _clipboard: &mut Option<String>,
    ) -> EventResult {
        if self.id() == target && command == CM_EDIT && self.start_editing() {
            return EventResult::handled().with_focus(self.id());
        }
        EventResult::ignored()
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        _clipboard_available: bool,
    ) -> Option<bool> {
        (self.id() == target && command == CM_EDIT).then_some(self.selected().is_some())
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.editor.as_ref()?.feedback_for(target)
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let editor = self.editor.as_ref()?;
        if focused != Some(self.id()) {
            return None;
        }
        editor.text_cursor_position(parent_origin, clip, Some(editor.id()))
    }

    fn apply_focus_change(&mut self, previous: Option<WidgetId>, current: Option<WidgetId>) {
        let id = self.id();
        let Some(editor) = &mut self.editor else {
            return;
        };
        if previous == Some(id) {
            editor.set_focus_state(false);
        }
        if current == Some(id) {
            editor.set_focus_state(true);
        }
    }

    fn editor_widget_id(&self) -> WidgetId {
        WidgetId::new(self.id().0 ^ (1_u64 << 63))
    }

    fn editor_bounds(&self) -> Option<Rect> {
        let selected = self.selected()?;
        if selected < self.list_box.top_item
            || selected >= self.list_box.top_item + self.list_box.visible_rows()
        {
            return None;
        }
        let row = (selected - self.list_box.top_item) as i32;
        Some(Rect::new(
            self.list_box.bounds.origin.x,
            self.list_box.bounds.origin.y + row,
            self.list_box.bounds.size.width,
            1,
        ))
    }

    fn start_editing(&mut self) -> bool {
        let Some(index) = self.selected() else {
            return false;
        };
        let Some(bounds) = self.editor_bounds() else {
            return false;
        };
        let mut editor = ModalInputLine::new(
            self.editor_widget_id(),
            bounds,
            self.list_box.bounds.size.width.saturating_sub(2) as usize,
        )
        .with_help_ctx(self.help_ctx())
        .with_text(self.list_box.items[index].clone());
        if let Some(validator) = &self.validator {
            editor = editor.with_input_validator(validator.clone());
        }
        editor.input_line.cursor = editor.text().chars().count();
        editor.set_focus_state(true);
        self.editor = Some(editor);
        true
    }

    fn route_event_to_editor(&mut self, event: &Event) -> EventResult {
        let Some(editor_id) = self.editor.as_ref().map(ModalInputLine::id) else {
            return EventResult::ignored();
        };
        let result = self
            .editor
            .as_mut()
            .map(|editor| editor.route_event_to(editor_id, event))
            .unwrap_or_else(EventResult::ignored);
        self.finish_editor_result(result)
    }

    fn route_mouse_event_to_editor(
        &mut self,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        let Some(editor_id) = self.editor.as_ref().map(ModalInputLine::id) else {
            return EventResult::ignored();
        };
        let result = self
            .editor
            .as_mut()
            .map(|editor| editor.route_mouse_event_to(editor_id, mouse, parent_origin, clip))
            .unwrap_or_else(EventResult::ignored);
        self.finish_editor_result(result)
    }

    fn finish_editor_result(&mut self, result: EventResult) -> EventResult {
        match result {
            EventResult::Command { command: CM_OK, .. } => {
                let feedback_source = self.editor.as_ref().map(ModalInputLine::id);
                self.commit_edit();
                let mut handled = EventResult::handled().with_focus(self.id());
                if let Some(source) = feedback_source {
                    handled = handled.with_feedback(FeedbackUpdate::ClearFrom(source));
                }
                handled
            }
            EventResult::Command {
                command: CM_CANCEL, ..
            } => {
                let feedback_source = self.editor.as_ref().map(ModalInputLine::id);
                self.editor = None;
                let mut handled = EventResult::handled().with_focus(self.id());
                if let Some(source) = feedback_source {
                    handled = handled.with_feedback(FeedbackUpdate::ClearFrom(source));
                }
                handled
            }
            EventResult::Handled { feedback, .. } => {
                let mut handled = EventResult::handled().with_focus(self.id());
                if let Some(feedback) = feedback {
                    handled = handled.with_feedback(feedback);
                }
                handled
            }
            EventResult::Ignored => EventResult::ignored(),
            EventResult::Command {
                command, feedback, ..
            } => {
                let mut command_result = EventResult::command(command).with_focus(self.id());
                if let Some(feedback) = feedback {
                    command_result = command_result.with_feedback(feedback);
                }
                command_result
            }
        }
    }

    fn commit_edit(&mut self) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        let Some(index) = self.selected() else {
            return;
        };
        if let Some(item) = self.list_box.items.get_mut(index) {
            *item = editor.text().to_string();
        }
        self.list_box.clamp_state();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeViewNode {
    text: String,
    expanded: bool,
    has_children_hint: bool,
    children: Vec<TreeViewNode>,
}

impl TreeViewNode {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            expanded: true,
            has_children_hint: false,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub const fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn push_child(&mut self, child: TreeViewNode) {
        self.children.push(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: TreeViewNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_children(mut self, children: impl IntoIterator<Item = TreeViewNode>) -> Self {
        self.children.extend(children);
        self
    }

    #[must_use]
    pub const fn with_has_children_hint(mut self, has_children_hint: bool) -> Self {
        self.has_children_hint = has_children_hint;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OutlineVisibleEntry {
    path: Vec<usize>,
    text: String,
    graph: String,
    graph_width: usize,
    visually_expanded: bool,
}

/// FV-style tree viewer modeled after `TOutline`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeView {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    root: TreeViewNode,
    focused_item: usize,
    top_item: usize,
    horizontal_offset: usize,
    pressed_item: Option<usize>,
    graph_pressed_item: Option<usize>,
    normal_style: Themed<Style>,
    expanded_style: Themed<Style>,
    focused_style: Themed<Style>,
    selected_style: Themed<Style>,
    vertical_scrollbar: Option<StandardScrollBar>,
    horizontal_scrollbar: Option<StandardScrollBar>,
}

impl TreeView {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, root: TreeViewNode) -> Self {
        let theme = Theme::default();
        let controls = theme.desktop_controls;
        let mut outline = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            root,
            focused_item: 0,
            top_item: 0,
            horizontal_offset: 0,
            pressed_item: None,
            graph_pressed_item: None,
            normal_style: Themed::new(controls.outline.normal_style),
            expanded_style: Themed::new(controls.outline.expanded_style),
            focused_style: Themed::new(controls.outline.focused_style),
            selected_style: Themed::new(controls.outline.selected_style),
            vertical_scrollbar: None,
            horizontal_scrollbar: None,
        };
        outline.clamp_state();
        outline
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
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub fn with_vertical_scrollbar(mut self) -> Self {
        self.vertical_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::vertical(),
            &Theme::default(),
        ));
        self.sync_vertical_scrollbar();
        self
    }

    #[must_use]
    pub fn with_horizontal_scrollbar(mut self) -> Self {
        self.horizontal_scrollbar = Some(StandardScrollBar::new(
            StandardScrollBarOptions::horizontal(),
            &Theme::default(),
        ));
        self.sync_horizontal_scrollbar();
        self
    }

    fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.outline.normal_style);
        self.expanded_style
            .apply_theme(controls.outline.expanded_style);
        self.focused_style
            .apply_theme(controls.outline.focused_style);
        self.selected_style
            .apply_theme(controls.outline.selected_style);
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme(theme);
        }
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme(theme);
        }
    }

    fn is_focusable(&self) -> bool {
        !self.bounds.size.is_empty() && !self.visible_entries().is_empty()
    }

    fn draw(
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
        if self.bounds.size.is_empty() {
            return;
        }

        let entries = self.visible_entries();
        let rows = self.visible_rows();
        let has_focus = focused == Some(self.id);

        for row in 0..rows {
            let row_index = self.top_item + row;
            let row_y = absolute_bounds.top() + row as i32;
            let row_style = if row_index == self.focused_item && row_index < entries.len() {
                if has_focus {
                    self.focused_style.resolve()
                } else {
                    self.selected_style.resolve()
                }
            } else if entries
                .get(row_index)
                .is_some_and(|entry| entry.visually_expanded)
            {
                self.expanded_style.resolve()
            } else {
                self.normal_style.resolve()
            };

            for x in absolute_bounds.left()..absolute_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, row_y),
                    Cell::new(" ", row_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            if let Some(entry) = entries.get(row_index) {
                let visible_text: String = format!("{}{}", entry.graph, entry.text)
                    .chars()
                    .skip(self.horizontal_offset)
                    .take(self.bounds.size.width as usize)
                    .collect();
                surface.write_text(
                    Point::new(absolute_bounds.left(), row_y),
                    &visible_text,
                    row_style,
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        if let Some(scrollbar) = &self.vertical_scrollbar {
            scrollbar.draw(
                surface,
                self.vertical_scrollbar_bounds(absolute_bounds),
                clip,
                surface_origin,
            );
        }

        if self.has_active_horizontal_scrollbar() {
            if let Some(scrollbar) = &self.horizontal_scrollbar {
                scrollbar.draw(
                    surface,
                    self.horizontal_scrollbar_bounds(absolute_bounds),
                    clip,
                    surface_origin,
                );
            }
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        let handled = match event {
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item_relative(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item_relative(1),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(false),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(true),
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item_relative(-(self.visible_rows() as i32))
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if *modifiers == Modifiers::default() => {
                self.focus_item_relative(self.visible_rows() as i32)
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            }) if modifiers.control => self.focus_item(0),
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            }) if modifiers.control => {
                self.focus_item(self.visible_entries().len().saturating_sub(1))
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item(self.top_item),
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
            }) if *modifiers == Modifiers::default() => self.focus_item(
                (self.top_item + self.visible_rows().saturating_sub(1))
                    .min(self.visible_entries().len().saturating_sub(1)),
            ),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
            }) if modifiers.control => self.scroll_horizontal(-1),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
            }) if modifiers.control => self.scroll_horizontal(1),
            Event::Key(KeyEvent {
                code: KeyCode::Char('+'),
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(true),
            Event::Key(KeyEvent {
                code: KeyCode::Char('-'),
                modifiers,
            }) if *modifiers == Modifiers::default() => self.set_current_expanded(false),
            Event::Key(KeyEvent {
                code: KeyCode::Char('*'),
                modifiers,
            }) if *modifiers == Modifiers::default() => self.expand_all_from_current(),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            })
            | Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => true,
            _ => false,
        };

        if handled {
            EventResult::handled()
        } else {
            EventResult::ignored()
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };
        let horizontal_scrollbar_hit_bounds = self
            .horizontal_scrollbar
            .as_ref()
            .filter(|_| self.has_active_horizontal_scrollbar())
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let vertical_scrollbar_hit_bounds = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));

        let horizontal_scrollbar_value = if let (Some(scrollbar), Some(bounds)) = (
            &mut self.horizontal_scrollbar,
            horizontal_scrollbar_hit_bounds,
        ) {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value.max(0) as usize)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = horizontal_scrollbar_value {
            self.horizontal_offset = value.min(self.max_horizontal_offset());
            return EventResult::handled().with_focus(self.id);
        }

        let scrollbar_value = if let (Some(scrollbar), Some(bounds)) =
            (&mut self.vertical_scrollbar, vertical_scrollbar_hit_bounds)
        {
            if scrollbar.handle_mouse(mouse, bounds) {
                Some(scrollbar.value.max(0) as usize)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(value) = scrollbar_value {
            let _ = self.focus_item(value);
            return EventResult::handled().with_focus(self.id);
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if hit_bounds.contains(position) => {
                if let Some(item) = self.item_at_position(position, absolute_bounds) {
                    let _ = self.focus_item(item);
                    self.pressed_item = Some(item);
                    self.graph_pressed_item =
                        self.local_point(position, absolute_bounds)
                            .and_then(|local| {
                                self.visible_entries()
                                    .get(item)
                                    .filter(|entry| local.x < entry.graph_width as i32)
                                    .map(|_| item)
                            });
                }
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::Move { position } => {
                if self.pressed_item.is_some() && hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        let _ = self.focus_item(item);
                    }
                    return EventResult::handled().with_focus(self.id);
                }
                EventResult::ignored()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed_item.take();
                let graph_pressed = self.graph_pressed_item.take();
                if hit_bounds.contains(position) {
                    if let Some(item) = self.item_at_position(position, absolute_bounds) {
                        let _ = self.focus_item(item);
                        if graph_pressed == Some(item) && was_pressed == Some(item) {
                            let _ = self.toggle_item_expanded(item);
                        }
                        if was_pressed.is_some() {
                            return EventResult::handled().with_focus(self.id);
                        }
                    }
                }
                EventResult::ignored()
            }
            MouseEvent::ScrollUp { position }
                if hit_bounds.contains(position)
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                let _ = self.focus_item_relative(-1);
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::ScrollDown { position }
                if hit_bounds.contains(position)
                    || vertical_scrollbar_hit_bounds
                        .is_some_and(|bounds| bounds.contains(position)) =>
            {
                let _ = self.focus_item_relative(1);
                EventResult::handled().with_focus(self.id)
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let content_hit = absolute_bounds
            .intersect(clip)
            .is_some_and(|bounds| bounds.contains(point));
        let scrollbar_hit = self
            .vertical_scrollbar
            .as_ref()
            .map(|_| self.vertical_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip))
            .is_some_and(|bounds| bounds.contains(point));
        let horizontal_scrollbar_hit = self
            .horizontal_scrollbar
            .as_ref()
            .filter(|_| self.has_active_horizontal_scrollbar())
            .map(|_| self.horizontal_scrollbar_bounds(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip))
            .is_some_and(|bounds| bounds.contains(point));

        (content_hit || scrollbar_hit || horizontal_scrollbar_hit).then_some(self.id)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }

        self.pressed_item = None;
        self.graph_pressed_item = None;
        true
    }

    fn visible_rows(&self) -> usize {
        self.bounds.size.height as usize
    }

    fn visible_entries(&self) -> Vec<OutlineVisibleEntry> {
        fn recurse(
            node: &TreeViewNode,
            path: &mut Vec<usize>,
            level: usize,
            lines: u64,
            last: bool,
            entries: &mut Vec<OutlineVisibleEntry>,
        ) {
            let has_children = node.has_children_hint || !node.children.is_empty();
            entries.push(OutlineVisibleEntry {
                path: path.clone(),
                text: node.text.clone(),
                graph: TreeView::graph_string(level, lines, has_children, node.expanded, last),
                graph_width: (level * 3) + 3,
                visually_expanded: !has_children || node.expanded,
            });

            if has_children && node.expanded {
                let child_lines = if last {
                    lines
                } else {
                    lines | (1_u64 << level)
                };
                let last_index = node.children.len().saturating_sub(1);
                for (index, child) in node.children.iter().enumerate() {
                    path.push(index);
                    recurse(
                        child,
                        path,
                        level + 1,
                        child_lines,
                        index == last_index,
                        entries,
                    );
                    let _ = path.pop();
                }
            }
        }

        let mut entries = Vec::new();
        recurse(&self.root, &mut Vec::new(), 0, 0, true, &mut entries);
        entries
    }

    fn graph_string(
        level: usize,
        lines: u64,
        has_children: bool,
        expanded: bool,
        last: bool,
    ) -> String {
        let mut graph = String::new();
        for ancestor in 0..level {
            if (lines & (1_u64 << ancestor)) != 0 {
                graph.push_str("│  ");
            } else {
                graph.push_str("   ");
            }
        }

        graph.push(if last { '└' } else { '├' });
        if has_children {
            graph.push('─');
            graph.push(if expanded { '▾' } else { '▸' });
        } else {
            graph.push('─');
            graph.push('─');
        }
        graph
    }

    fn visible_index_path(&self, index: usize) -> Option<Vec<usize>> {
        self.visible_entries()
            .get(index)
            .map(|entry| entry.path.clone())
    }

    fn current_path(&self) -> Option<Vec<usize>> {
        self.visible_index_path(self.focused_item)
    }

    fn node_at_path_mut(&mut self, path: &[usize]) -> Option<&mut TreeViewNode> {
        let mut node = &mut self.root;
        for index in path {
            node = node.children.get_mut(*index)?;
        }
        Some(node)
    }

    fn toggle_item_expanded(&mut self, item: usize) -> bool {
        let Some(path) = self.visible_index_path(item) else {
            return false;
        };
        let Some(node) = self.node_at_path_mut(&path) else {
            return false;
        };
        if node.children.is_empty() && !node.has_children_hint {
            return false;
        }
        node.expanded = !node.expanded;
        self.clamp_state();
        true
    }

    fn set_current_expanded(&mut self, expanded: bool) -> bool {
        let Some(path) = self.current_path() else {
            return false;
        };
        let Some(node) = self.node_at_path_mut(&path) else {
            return false;
        };
        if node.children.is_empty() && !node.has_children_hint {
            return false;
        }
        let changed = node.expanded != expanded;
        node.expanded = expanded;
        self.clamp_state();
        changed
    }

    fn expand_all_from_current(&mut self) -> bool {
        fn recurse(node: &mut TreeViewNode) {
            if node.children.is_empty() {
                return;
            }
            node.expanded = true;
            for child in &mut node.children {
                recurse(child);
            }
        }

        let Some(path) = self.current_path() else {
            return false;
        };
        let Some(node) = self.node_at_path_mut(&path) else {
            return false;
        };
        recurse(node);
        self.clamp_state();
        true
    }

    fn item_at_position(&self, position: Point, absolute_bounds: Rect) -> Option<usize> {
        if !absolute_bounds.contains(position) {
            return None;
        }

        let local_y = (position.y - absolute_bounds.top()) as usize;
        let item = self.top_item + local_y;
        (item < self.visible_entries().len()).then_some(item)
    }

    fn local_point(&self, position: Point, absolute_bounds: Rect) -> Option<Point> {
        absolute_bounds
            .contains(position)
            .then_some(position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
    }

    fn max_horizontal_offset(&self) -> usize {
        self.visible_entries()
            .iter()
            .map(|entry| entry.graph.chars().count() + entry.text.chars().count())
            .max()
            .unwrap_or(0)
            .saturating_sub(self.bounds.size.width as usize)
    }

    fn has_active_horizontal_scrollbar(&self) -> bool {
        self.horizontal_scrollbar.is_some() && self.max_horizontal_offset() > 0
    }

    fn max_top_item(&self) -> usize {
        self.visible_entries()
            .len()
            .saturating_sub(self.visible_rows())
    }

    fn clamp_state(&mut self) {
        let count = self.visible_entries().len();
        if count == 0 {
            self.focused_item = 0;
            self.top_item = 0;
            self.horizontal_offset = 0;
            return;
        }

        self.focused_item = self.focused_item.min(count - 1);
        self.top_item = self.top_item.min(self.max_top_item());
        self.horizontal_offset = self.horizontal_offset.min(self.max_horizontal_offset());
        self.sync_vertical_scrollbar();
        self.sync_horizontal_scrollbar();
    }

    fn focus_item_relative(&mut self, delta: i32) -> bool {
        let count = self.visible_entries().len();
        if count == 0 {
            self.focused_item = 0;
            self.top_item = 0;
            return false;
        }

        let next = (self.focused_item as i32 + delta).clamp(0, count as i32 - 1);
        self.focus_item(next as usize)
    }

    fn focus_item(&mut self, item: usize) -> bool {
        let count = self.visible_entries().len();
        if count == 0 {
            self.focused_item = 0;
            self.top_item = 0;
            return false;
        }

        let item = item.min(count - 1);
        let changed = self.focused_item != item;
        self.focused_item = item;
        if item < self.top_item {
            self.top_item = item;
        } else {
            let visible_rows = self.visible_rows();
            if visible_rows > 0 && item >= self.top_item + visible_rows {
                self.top_item = item + 1 - visible_rows;
            }
        }
        self.top_item = self.top_item.min(self.max_top_item());
        self.sync_vertical_scrollbar();
        changed
    }

    fn scroll_horizontal(&mut self, delta: i32) -> bool {
        if !self.has_active_horizontal_scrollbar() {
            return false;
        }

        let max = self.max_horizontal_offset();
        let new_offset = (self.horizontal_offset as i32 + delta).clamp(0, max as i32) as usize;
        let changed = self.horizontal_offset != new_offset;
        self.horizontal_offset = new_offset;
        self.sync_horizontal_scrollbar();
        changed
    }

    fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right(),
            absolute_bounds.top(),
            1,
            absolute_bounds.size.height,
        )
    }

    fn horizontal_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.left(),
            absolute_bounds.bottom(),
            absolute_bounds.size.width,
            1,
        )
    }

    fn sync_vertical_scrollbar(&mut self) {
        let max = self.visible_entries().len().saturating_sub(1) as i32;
        let page_step = self.visible_rows().saturating_sub(1).max(1) as i32;
        let value = self.focused_item as i32;
        let Some(scrollbar) = &mut self.vertical_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }

    fn sync_horizontal_scrollbar(&mut self) {
        let max = self.max_horizontal_offset() as i32;
        let page_step = self.bounds.size.width.saturating_sub(1).max(1) as i32;
        let value = self.horizontal_offset as i32;
        let Some(scrollbar) = &mut self.horizontal_scrollbar else {
            return;
        };
        scrollbar.set_params(value, 0, max, page_step, 1);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClusterItem {
    text: String,
    enabled: bool,
}

/// Shared layout and state for the `TCluster` family.
///
/// FV's radio and checkbox controls all use the same multi-column item grid,
/// keyboard navigation, and hotkey lookup rules. Keeping that behavior in one
/// place now avoids re-implementing the same edge cases for each concrete
/// control later.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ClusterState {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    items: Vec<ClusterItem>,
    selected: usize,
    pressed_item: Option<usize>,
    normal_style: Themed<Style>,
    normal_hotkey_style: Themed<Style>,
    selected_style: Themed<Style>,
    selected_hotkey_style: Themed<Style>,
    disabled_style: Themed<Style>,
}

impl ClusterState {
    fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
        controls: &ControlThemeSet,
    ) -> Self {
        let items: Vec<ClusterItem> = items
            .into_iter()
            .map(|text| ClusterItem {
                text: text.into(),
                enabled: true,
            })
            .collect();
        let mut state = Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            items,
            selected: 0,
            pressed_item: None,
            normal_style: Themed::new(controls.cluster.normal_style),
            normal_hotkey_style: Themed::new(controls.cluster.normal_hotkey_style),
            selected_style: Themed::new(controls.cluster.selected_style),
            selected_hotkey_style: Themed::new(controls.cluster.selected_hotkey_style),
            disabled_style: Themed::new(controls.cluster.disabled_style),
        };
        state.ensure_selectable_selection();
        state
    }

    const fn id(&self) -> WidgetId {
        self.id
    }

    const fn bounds(&self) -> Rect {
        self.bounds
    }

    const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.normal_style.apply_theme(controls.cluster.normal_style);
        self.normal_hotkey_style
            .apply_theme(controls.cluster.normal_hotkey_style);
        self.selected_style
            .apply_theme(controls.cluster.selected_style);
        self.selected_hotkey_style
            .apply_theme(controls.cluster.selected_hotkey_style);
        self.disabled_style
            .apply_theme(controls.cluster.disabled_style);
    }

    fn is_focusable(&self) -> bool {
        self.items.iter().any(|item| item.enabled)
    }

    fn set_help_ctx(&mut self, help_ctx: HelpContext) {
        self.help_ctx = help_ctx;
    }

    fn set_selected(&mut self, selected: usize) {
        self.selected = selected.min(self.items.len().saturating_sub(1));
        self.ensure_selectable_selection();
    }

    fn set_item_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(item) = self.items.get_mut(index) {
            item.enabled = enabled;
            self.ensure_selectable_selection();
        }
    }

    fn selected(&self) -> Option<usize> {
        self.items.get(self.selected).map(|_| self.selected)
    }

    fn ensure_selectable_selection(&mut self) {
        if self.items.is_empty() {
            self.selected = 0;
            self.pressed_item = None;
            return;
        }

        if self.item_enabled(self.selected) {
            return;
        }

        if let Some(next) = self.first_enabled_item() {
            self.selected = next;
        }
    }

    fn first_enabled_item(&self) -> Option<usize> {
        self.items.iter().position(|item| item.enabled)
    }

    fn item_enabled(&self, index: usize) -> bool {
        self.items.get(index).is_some_and(|item| item.enabled)
    }

    fn rows_per_column(&self) -> usize {
        usize::from(self.bounds.size.height.max(1))
    }

    fn column_starts(&self) -> Vec<i32> {
        let rows = self.rows_per_column();
        if self.items.is_empty() {
            return vec![0];
        }

        let mut starts = Vec::new();
        let mut col = 0_i32;
        let mut index = 0_usize;
        while index < self.items.len() {
            starts.push(col);
            let width = self.items[index..(index + rows).min(self.items.len())]
                .iter()
                .map(|item| marked_text_width(&item.text))
                .max()
                .unwrap_or(0) as i32;
            col += width + 6;
            index += rows;
        }
        starts
    }

    fn column_for_item(&self, item: usize) -> i32 {
        let rows = self.rows_per_column();
        self.column_starts()[item / rows]
    }

    fn segment_end_for_item(&self, item: usize) -> i32 {
        let rows = self.rows_per_column();
        let starts = self.column_starts();
        starts
            .get((item / rows) + 1)
            .copied()
            .unwrap_or(self.bounds.size.width as i32)
    }

    fn row_for_item(&self, item: usize) -> i32 {
        (item % self.rows_per_column()) as i32
    }

    fn item_at_local_point(&self, point: Point) -> Option<usize> {
        if point.x < 0
            || point.y < 0
            || point.x >= self.bounds.size.width as i32
            || point.y >= self.bounds.size.height as i32
        {
            return None;
        }

        let rows = self.rows_per_column();
        let starts = self.column_starts();
        let mut column_index = 0_usize;
        while column_index + 1 < starts.len() && point.x >= starts[column_index + 1] {
            column_index += 1;
        }

        let item = column_index * rows + point.y as usize;
        (item < self.items.len()).then_some(item)
    }

    fn move_selection(&mut self, key: KeyCode) -> bool {
        let Some(mut selected) = self.selected().map(|value| value as i32) else {
            return false;
        };
        if !self.is_focusable() {
            return false;
        }

        let count = self.items.len() as i32;
        let rows = self.rows_per_column() as i32;
        let mut visited = 0_i32;

        while visited <= count {
            visited += 1;
            match key {
                KeyCode::Up => selected -= 1,
                KeyCode::Down => selected += 1,
                KeyCode::Right => {
                    selected += rows;
                    if selected >= count {
                        selected = (selected + 1).rem_euclid(rows);
                    }
                }
                KeyCode::Left => {
                    selected -= rows;
                    if selected < 0 {
                        selected = (((count + rows - 1) / rows) * rows) + selected - 1;
                    }
                }
                _ => return false,
            }

            if selected >= count {
                selected = 0;
            }
            if selected < 0 {
                selected = count - 1;
            }

            if self.item_enabled(selected as usize) {
                self.selected = selected as usize;
                return true;
            }
        }

        false
    }

    fn activate_mnemonic(&mut self, key: KeyEvent) -> bool {
        let KeyEvent {
            code: KeyCode::Char(ch),
            modifiers,
        } = key
        else {
            return false;
        };
        if modifiers.control {
            return false;
        }

        let needle = ch.to_ascii_uppercase();
        let Some(index) = self.items.iter().position(|item| {
            item.enabled && text_mnemonic(&item.text).is_some_and(|mnemonic| mnemonic == needle)
        }) else {
            return false;
        };
        self.selected = index;
        true
    }

    fn draw_multibox(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: bool,
        icon: &str,
        marker_for_item: impl Fn(usize) -> char,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        let normal_style = self.normal_style.resolve();
        for y in 0..absolute_bounds.size.height as i32 {
            for x in 0..absolute_bounds.size.width as i32 {
                let _ = surface.write_cell(
                    Point::new(absolute_bounds.left() + x, absolute_bounds.top() + y),
                    Cell::new(" ", normal_style),
                    surface_origin,
                    clipped_bounds,
                );
            }
        }

        let icon_chars: Vec<char> = icon.chars().collect();
        for item_index in 0..self.items.len() {
            let item = &self.items[item_index];
            let local_x = self.column_for_item(item_index);
            let local_y = self.row_for_item(item_index);
            if local_x >= self.bounds.size.width as i32 {
                continue;
            }

            let base_style = if !item.enabled {
                self.disabled_style.resolve()
            } else if focused && self.selected == item_index {
                self.selected_style.resolve()
            } else {
                self.normal_style.resolve()
            };
            let hotkey_style = if !item.enabled {
                self.disabled_style.resolve()
            } else if focused && self.selected == item_index {
                self.selected_hotkey_style.resolve()
            } else {
                self.normal_hotkey_style.resolve()
            };

            let segment_end = self
                .segment_end_for_item(item_index)
                .min(self.bounds.size.width as i32);
            for fill_x in local_x..segment_end {
                let _ = surface.write_cell(
                    Point::new(
                        absolute_bounds.left() + fill_x,
                        absolute_bounds.top() + local_y,
                    ),
                    Cell::new(" ", base_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            for (offset, ch) in icon_chars.iter().enumerate() {
                let draw_x = local_x + offset as i32;
                if draw_x >= self.bounds.size.width as i32 {
                    break;
                }
                let _ = surface.write_cell(
                    Point::new(
                        absolute_bounds.left() + draw_x,
                        absolute_bounds.top() + local_y,
                    ),
                    Cell::new(ch.to_string(), base_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            let marker_x = local_x + 2;
            if marker_x < self.bounds.size.width as i32 {
                let _ = surface.write_cell(
                    Point::new(
                        absolute_bounds.left() + marker_x,
                        absolute_bounds.top() + local_y,
                    ),
                    Cell::new(marker_for_item(item_index).to_string(), base_style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            draw_menu_text(
                surface,
                Point::new(
                    absolute_bounds.left() + local_x + 5,
                    absolute_bounds.top() + local_y,
                ),
                &item.text,
                base_style,
                hotkey_style,
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A one-of-many option group modeled after FV's `TRadioButtons`.
///
/// Radio buttons are the first concrete member of the cluster family. They
/// intentionally reuse the shared cluster grid so later checkboxes and
/// multi-state boxes can adopt the same navigation and palette behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioButtons {
    cluster: ClusterState,
}

impl RadioButtons {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        Self {
            cluster: ClusterState::new(id, bounds, items, &theme.desktop_controls),
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.cluster.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.cluster.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.cluster.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.cluster.selected()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.cluster.set_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.cluster.set_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.cluster.set_item_enabled(index, false);
        self
    }

    fn is_focusable(&self) -> bool {
        self.cluster.is_focusable()
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.cluster.apply_control_theme(controls);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.cluster.draw_multibox(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused == Some(self.id()),
            " ( ) ",
            |item_index| {
                if self.selected() == Some(item_index) {
                    '*'
                } else {
                    ' '
                }
            },
        );
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent { code, .. })
                if matches!(
                    code,
                    KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
                ) =>
            {
                let _ = self.cluster.move_selection(*code);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => EventResult::handled(),
            Event::Key(key) if self.cluster.activate_mnemonic(*key) => EventResult::handled(),
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item.filter(|item| self.cluster.item_enabled(*item)) {
                    self.cluster.selected = item;
                    self.cluster.pressed_item = Some(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { .. } => EventResult::handled(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.cluster.pressed_item;
                self.cluster.pressed_item = None;
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item
                    .filter(|item| self.cluster.item_enabled(*item))
                    .filter(|item| Some(*item) == was_pressed)
                {
                    self.cluster.selected = item;
                    EventResult::handled()
                } else {
                    EventResult::handled()
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id())
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id() != target {
            return false;
        }

        self.cluster.pressed_item = None;
        true
    }
}

/// A many-of-many option group modeled after FV's `TCheckBoxes`.
///
/// Free Vision stores checkbox state as a bit mask. Keeping that shape here
/// makes later data exchange and command-surface work much more predictable
/// than hiding the selection inside an unrelated collection type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckBoxes {
    cluster: ClusterState,
    value: u32,
}

impl CheckBoxes {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let theme = Theme::default();
        Self {
            cluster: ClusterState::new(id, bounds, items, &theme.desktop_controls),
            value: 0,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.cluster.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.cluster.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.cluster.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.cluster.selected()
    }

    #[must_use]
    pub const fn checked_mask(&self) -> u32 {
        self.value
    }

    #[must_use]
    pub fn is_checked(&self, index: usize) -> bool {
        self.mask_for(index)
            .is_some_and(|mask| self.value & mask != 0)
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.cluster.set_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.cluster.set_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.cluster.set_item_enabled(index, false);
        self
    }

    #[must_use]
    pub fn with_checked_item(mut self, index: usize) -> Self {
        self.set_checked(index, true);
        self
    }

    #[must_use]
    pub fn with_checked_mask(mut self, value: u32) -> Self {
        self.value = value;
        self.clear_unused_bits();
        self
    }

    fn is_focusable(&self) -> bool {
        self.cluster.is_focusable()
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.cluster.apply_control_theme(controls);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.cluster.draw_multibox(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused == Some(self.id()),
            " [ ] ",
            |item_index| {
                if self.is_checked(item_index) {
                    'X'
                } else {
                    ' '
                }
            },
        );
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent { code, .. })
                if matches!(
                    code,
                    KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
                ) =>
            {
                let _ = self.cluster.move_selection(*code);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.toggle_item(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            Event::Key(key) if self.cluster.activate_mnemonic(*key) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.toggle_item(item);
                }
                EventResult::handled()
            }
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item.filter(|item| self.cluster.item_enabled(*item)) {
                    self.cluster.set_selected(item);
                    self.cluster.pressed_item = Some(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { .. } => EventResult::handled(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.cluster.pressed_item;
                self.cluster.pressed_item = None;
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item
                    .filter(|item| self.cluster.item_enabled(*item))
                    .filter(|item| Some(*item) == was_pressed)
                {
                    self.cluster.set_selected(item);
                    self.toggle_item(item);
                }
                EventResult::handled()
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id())
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id() != target {
            return false;
        }

        self.cluster.pressed_item = None;
        true
    }

    fn toggle_item(&mut self, index: usize) {
        if let Some(mask) = self.mask_for(index) {
            self.value ^= mask;
        }
    }

    fn set_checked(&mut self, index: usize, checked: bool) {
        let Some(mask) = self.mask_for(index) else {
            return;
        };

        if checked {
            self.value |= mask;
        } else {
            self.value &= !mask;
        }
    }

    fn clear_unused_bits(&mut self) {
        let item_count = self.cluster.items.len().min(u32::BITS as usize);
        self.value &= match item_count {
            0 => 0,
            count if count == u32::BITS as usize => u32::MAX,
            count => (1_u32 << count) - 1,
        };
    }

    fn mask_for(&self, index: usize) -> Option<u32> {
        (index < self.cluster.items.len() && index < u32::BITS as usize).then(|| 1_u32 << index)
    }
}

/// A multi-state checkbox group modeled after FV's `TMultiCheckBoxes`.
///
/// Each item owns a small state field inside one packed `u32` value. FV
/// cycles these states downward through a marker table, so this widget keeps
/// the same packed representation instead of flattening it into separate
/// booleans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiCheckBoxes {
    cluster: ClusterState,
    value: u32,
    bits_per_item: u8,
    state_count: u8,
    marker_states: Vec<char>,
}

impl MultiCheckBoxes {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        items: impl IntoIterator<Item = impl Into<String>>,
        bits_per_item: u8,
        marker_states: impl Into<String>,
    ) -> Self {
        let theme = Theme::default();
        let marker_states: Vec<char> = marker_states.into().chars().collect();
        let bits_per_item = bits_per_item.max(1);
        let state_count = marker_states.len().clamp(1, u8::MAX as usize) as u8;
        Self {
            cluster: ClusterState::new(id, bounds, items, &theme.desktop_controls),
            value: 0,
            bits_per_item,
            state_count,
            marker_states,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.cluster.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.cluster.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.cluster.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.cluster.selected()
    }

    #[must_use]
    pub const fn value(&self) -> u32 {
        self.value
    }

    #[must_use]
    pub const fn bits_per_item(&self) -> u8 {
        self.bits_per_item
    }

    #[must_use]
    pub const fn state_count(&self) -> u8 {
        self.state_count
    }

    #[must_use]
    pub fn state_for(&self, index: usize) -> u8 {
        self.mask_and_shift_for(index)
            .map_or(0, |(mask, shift)| ((self.value >> shift) & mask) as u8)
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.cluster.set_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.cluster.set_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.cluster.set_item_enabled(index, false);
        self
    }

    #[must_use]
    pub fn with_value(mut self, value: u32) -> Self {
        self.value = value;
        self.clear_unused_bits();
        self
    }

    fn is_focusable(&self) -> bool {
        self.cluster.is_focusable()
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.cluster.apply_control_theme(controls);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.cluster.draw_multibox(
            surface,
            parent_origin,
            clip,
            surface_origin,
            focused == Some(self.id()),
            " [ ] ",
            |item_index| self.marker_for_state(self.state_for(item_index)),
        );
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match event {
            Event::Key(KeyEvent { code, .. })
                if matches!(
                    code,
                    KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
                ) =>
            {
                let _ = self.cluster.move_selection(*code);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(' '),
                ..
            }) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.cycle_item(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            Event::Key(key) if self.cluster.activate_mnemonic(*key) => {
                if let Some(item) = self
                    .selected()
                    .filter(|item| self.cluster.item_enabled(*item))
                {
                    self.cycle_item(item);
                }
                EventResult::handled()
            }
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item.filter(|item| self.cluster.item_enabled(*item)) {
                    self.cluster.set_selected(item);
                    self.cluster.pressed_item = Some(item);
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { .. } => EventResult::handled(),
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.cluster.pressed_item;
                self.cluster.pressed_item = None;
                let item = hit_bounds
                    .contains(position)
                    .then(|| position.offset(-absolute_bounds.left(), -absolute_bounds.top()))
                    .and_then(|local| self.cluster.item_at_local_point(local));
                if let Some(item) = item
                    .filter(|item| self.cluster.item_enabled(*item))
                    .filter(|item| Some(*item) == was_pressed)
                {
                    self.cluster.set_selected(item);
                    self.cycle_item(item);
                }
                EventResult::handled()
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id())
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id() != target {
            return false;
        }

        self.cluster.pressed_item = None;
        true
    }

    fn cycle_item(&mut self, index: usize) {
        let current = self.state_for(index) as i16 - 1;
        let next = if current >= self.state_count as i16 || current < 0 {
            self.state_count.saturating_sub(1)
        } else {
            current as u8
        };
        self.set_state(index, next);
    }

    fn set_state(&mut self, index: usize, state: u8) {
        let Some((mask, shift)) = self.mask_and_shift_for(index) else {
            return;
        };

        let bounded = state
            .min(self.max_encodable_state())
            .min(self.state_count.saturating_sub(1));
        self.value = (self.value & !(mask << shift)) | ((u32::from(bounded) & mask) << shift);
    }

    fn marker_for_state(&self, state: u8) -> char {
        self.marker_states
            .get(state as usize)
            .copied()
            .unwrap_or(' ')
    }

    fn clear_unused_bits(&mut self) {
        let used_bits = self
            .cluster
            .items
            .len()
            .saturating_mul(self.bits_per_item as usize)
            .min(u32::BITS as usize);
        self.value &= match used_bits {
            0 => 0,
            bits if bits == u32::BITS as usize => u32::MAX,
            bits => (1_u32 << bits) - 1,
        };
    }

    fn max_encodable_state(&self) -> u8 {
        if self.bits_per_item >= u8::BITS as u8 {
            u8::MAX
        } else {
            ((1_u16 << self.bits_per_item) - 1) as u8
        }
    }

    fn mask_and_shift_for(&self, index: usize) -> Option<(u32, u32)> {
        let shift = index.checked_mul(self.bits_per_item as usize)?;
        if index >= self.cluster.items.len()
            || shift >= u32::BITS as usize
            || self.bits_per_item == 0
            || self.bits_per_item > u32::BITS as u8
        {
            return None;
        }

        let mask = if self.bits_per_item as u32 >= u32::BITS {
            u32::MAX
        } else {
            (1_u32 << self.bits_per_item) - 1
        };
        Some((mask, shift as u32))
    }
}

/// A command-emitting button widget.
///
/// Buttons are modeled in terms of commands because that mirrors Free Vision's
/// architecture and keeps widgets decoupled from application-specific logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    label: String,
    command: CommandId,
    role: ButtonRole,
    style: Themed<Style>,
    default_style: Themed<Style>,
    focused_style: Themed<Style>,
    pressed_style: Themed<Style>,
    shadow_style: Themed<Style>,
    chrome: Themed<ButtonChrome>,
    default_emphasis: Themed<TextEmphasis>,
    hotkey_style: Themed<Style>,
    hotkey_emphasis: Themed<TextEmphasis>,
    shadows_enabled: Themed<bool>,
    pressed: bool,
}

impl Button {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, label: impl Into<String>, command: CommandId) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            label: label.into(),
            command,
            role: ButtonRole::Normal,
            style: Themed::new(theme.desktop_controls.button.normal_style),
            default_style: Themed::new(theme.desktop_controls.button.default_style),
            focused_style: Themed::new(theme.desktop_controls.button.focused_style),
            pressed_style: Themed::new(theme.desktop_controls.button.pressed_style),
            shadow_style: Themed::new(theme.desktop_controls.button.shadow_style),
            chrome: Themed::new(theme.desktop_controls.button.chrome),
            default_emphasis: Themed::new(theme.desktop_controls.button.default_emphasis),
            hotkey_style: Themed::new(theme.desktop_controls.button.hotkey_style),
            hotkey_emphasis: Themed::new(theme.desktop_controls.button.hotkey_emphasis),
            shadows_enabled: Themed::new(theme.desktop_controls.button.shadows_enabled),
            pressed: false,
        }
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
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
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub const fn role(&self) -> ButtonRole {
        self.role
    }

    #[must_use]
    pub fn with_style(mut self, style: Style) -> Self {
        self.style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_focused_style(mut self, style: Style) -> Self {
        self.focused_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_pressed_style(mut self, style: Style) -> Self {
        self.pressed_style.set_override(style);
        self
    }

    #[must_use]
    pub const fn with_role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    #[must_use]
    pub const fn default(mut self) -> Self {
        self.role = ButtonRole::Default;
        self
    }

    #[must_use]
    pub const fn cancel(mut self) -> Self {
        self.role = ButtonRole::Cancel;
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.button.normal_style);
        self.default_style
            .apply_theme(controls.button.default_style);
        self.focused_style
            .apply_theme(controls.button.focused_style);
        self.pressed_style
            .apply_theme(controls.button.pressed_style);
        self.shadow_style.apply_theme(controls.button.shadow_style);
        self.chrome.apply_theme(controls.button.chrome);
        self.default_emphasis
            .apply_theme(controls.button.default_emphasis);
        self.hotkey_style.apply_theme(controls.button.hotkey_style);
        self.hotkey_emphasis
            .apply_theme(controls.button.hotkey_emphasis);
        self.shadows_enabled
            .apply_theme(controls.button.shadows_enabled);
    }

    fn resolved_hotkey_style(&self, base_style: Style) -> Style {
        let hotkey = self.hotkey_style.resolve();
        self.hotkey_emphasis.resolve().apply(Style {
            foreground: hotkey.foreground,
            background: base_style.background,
            bold: hotkey.bold,
            underline: hotkey.underline,
            reverse: hotkey.reverse,
        })
    }

    fn draw(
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

        let style = if focused == Some(self.id) {
            self.focused_style.resolve()
        } else if self.role == ButtonRole::Default {
            self.default_emphasis
                .resolve()
                .apply(self.default_style.resolve())
        } else {
            self.style.resolve()
        };

        let chrome = self.chrome.resolve();
        let (left_chrome, right_chrome) = if self.role == ButtonRole::Default {
            (chrome.default_left, chrome.default_right)
        } else {
            (chrome.normal_left, chrome.normal_right)
        };

        if absolute_bounds.size.width == 0 || absolute_bounds.size.height == 0 {
            return;
        }

        let use_fv_shadow_body = self.shadows_enabled.resolve()
            && left_chrome == ' '
            && right_chrome == ' '
            && absolute_bounds.size.width >= 2;
        if use_fv_shadow_body {
            self.draw_fv_shadow_button(
                surface,
                absolute_bounds,
                clipped_bounds,
                surface_origin,
                style,
            );
            return;
        }

        for x in absolute_bounds.left()..absolute_bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, absolute_bounds.top()),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }

        let mut text_left = absolute_bounds.left();
        let mut text_right = absolute_bounds.right();
        if self.pressed && text_left < text_right {
            let _ = surface.write_cell(
                Point::new(text_left, absolute_bounds.top()),
                Cell::new(" ", self.shadow_style.resolve()),
                surface_origin,
                clipped_bounds,
            );
            text_left += 1;
        }

        if left_chrome != ' ' && text_left < text_right {
            let _ = surface.write_cell(
                Point::new(text_left, absolute_bounds.top()),
                Cell::new(left_chrome.to_string(), style),
                surface_origin,
                clipped_bounds,
            );
            text_left += 1;
        }
        if right_chrome != ' ' && text_left < text_right {
            text_right -= 1;
            let _ = surface.write_cell(
                Point::new(text_right, absolute_bounds.top()),
                Cell::new(right_chrome.to_string(), style),
                surface_origin,
                clipped_bounds,
            );
        }
        let available_width = (text_right - text_left).max(0);
        let label_width = marked_text_width(&self.label) as i32;
        let label_x = text_left + ((available_width - label_width).max(0) / 2);

        draw_menu_text(
            surface,
            Point::new(label_x, absolute_bounds.top()),
            &self.label,
            style,
            self.resolved_hotkey_style(style),
            surface_origin,
            clipped_bounds,
        );
    }

    fn draw_fv_shadow_button(
        &self,
        surface: &mut Surface,
        absolute_bounds: Rect,
        clipped_bounds: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        let width = absolute_bounds.size.width as i32;
        let height = absolute_bounds.size.height as i32;
        let shadow_style = self.shadow_style.resolve();
        let top_y = absolute_bounds.top();
        let bottom_y = absolute_bounds.top() + 1;

        // FV color buttons are not bracketed. They are a filled title row with
        // a right/bottom half-block shadow that disappears into a lower-right
        // pressed offset while the button is down.
        if self.pressed {
            if height > 1 {
                for x in (absolute_bounds.left() + 1)..absolute_bounds.right() {
                    let _ = surface.write_cell(
                        Point::new(x, bottom_y),
                        Cell::new(" ", style),
                        surface_origin,
                        clipped_bounds,
                    );
                }

                let label_width = marked_text_width(&self.label) as i32;
                let label_x = absolute_bounds.left() + 1 + ((width - label_width).max(0) / 2);
                draw_menu_text(
                    surface,
                    Point::new(label_x, bottom_y),
                    &self.label,
                    style,
                    self.resolved_hotkey_style(style),
                    surface_origin,
                    clipped_bounds,
                );
            }

            return;
        }

        let label_width = marked_text_width(&self.label) as i32;
        let label_x = absolute_bounds.left() + ((width - label_width).max(0) / 2);
        for x in absolute_bounds.left()..(absolute_bounds.right() - 1) {
            let _ = surface.write_cell(
                Point::new(x, top_y),
                Cell::new(" ", style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right() - 1, top_y),
            Cell::new(" ", shadow_style),
            surface_origin,
            clipped_bounds,
        );

        draw_menu_text(
            surface,
            Point::new(label_x, top_y),
            &self.label,
            style,
            self.resolved_hotkey_style(style),
            surface_origin,
            clipped_bounds,
        );

        if height <= 1 {
            return;
        }

        let _ = surface.write_cell(
            Point::new(absolute_bounds.left(), bottom_y),
            Cell::new(" ", shadow_style),
            surface_origin,
            clipped_bounds,
        );
        for x in (absolute_bounds.left() + 1)..absolute_bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, bottom_y),
                Cell::new("▀", shadow_style),
                surface_origin,
                clipped_bounds,
            );
        }
        let _ = surface.write_cell(
            Point::new(absolute_bounds.right() - 1, top_y),
            Cell::new("▄", shadow_style),
            surface_origin,
            clipped_bounds,
        );
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if self.id != target {
            return EventResult::ignored();
        }

        match event {
            Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                ..
            }) => {
                self.pressed = true;
                EventResult::handled()
            }
            Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                ..
            }) => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed {
                    EventResult::command(self.command).with_record_history()
                } else {
                    EventResult::handled()
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                ..
            }) => EventResult::command(self.command).with_record_history(),
            _ => EventResult::ignored(),
        }
    }

    fn route_mouse_event_to(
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
        let Some(hit_bounds) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.pressed = hit_bounds.contains(position);
                EventResult::handled()
            }
            MouseEvent::Move { position } => {
                let now_pressed = hit_bounds.contains(position);
                if self.pressed != now_pressed {
                    self.pressed = now_pressed;
                }
                EventResult::handled()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && hit_bounds.contains(position) {
                    EventResult::command(self.command).with_record_history()
                } else {
                    EventResult::handled()
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id != target {
            return false;
        }

        self.pressed = false;
        true
    }
}

/// FV-style browse button linked to a browse input line.
///
/// The Pascal version sends its command together with a pointer to the linked
/// input line. Rust currently keeps command ids payload-free, so this helper
/// preserves the visible/button-side behavior and exposes the link explicitly
/// through `linked_to()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseButton {
    button: Button,
    linked_to: WidgetId,
}

impl BrowseButton {
    #[must_use]
    pub fn new(
        id: WidgetId,
        bounds: Rect,
        label: impl Into<String>,
        command: CommandId,
        linked_to: WidgetId,
    ) -> Self {
        Self {
            button: Button::new(id, bounds, label, command),
            linked_to,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.button.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.button.bounds()
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.button.command()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.button.help_ctx()
    }

    #[must_use]
    pub const fn linked_to(&self) -> WidgetId {
        self.linked_to
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.button = self.button.with_help_ctx(help_ctx);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.button.apply_control_theme(controls);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.button
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        self.button.route_event_to(target, event)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        self.button
            .route_mouse_event_to(target, mouse, parent_origin, clip)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.button.hit_test(point, parent_origin, clip)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.button.cancel_pointer_interaction(target)
    }
}

/// FV-style radio-button cluster that emits a command when its value changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRadioButtons {
    radio_buttons: RadioButtons,
    commands: Vec<CommandId>,
    mouse_selection_before_press: Option<Option<usize>>,
}

impl CommandRadioButtons {
    #[must_use]
    pub fn new<I, S>(id: WidgetId, bounds: Rect, items: I) -> Self
    where
        I: IntoIterator<Item = (S, CommandId)>,
        S: Into<String>,
    {
        let mut labels = Vec::new();
        let mut commands = Vec::new();
        for (label, command) in items {
            labels.push(label.into());
            commands.push(command);
        }
        Self {
            radio_buttons: RadioButtons::new(id, bounds, labels),
            commands,
            mouse_selection_before_press: None,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.radio_buttons.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.radio_buttons.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.radio_buttons.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.radio_buttons.selected()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.radio_buttons = self.radio_buttons.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.radio_buttons = self.radio_buttons.with_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.radio_buttons = self.radio_buttons.with_disabled_item(index);
        self
    }

    fn is_focusable(&self) -> bool {
        self.radio_buttons.is_focusable()
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.radio_buttons.apply_control_theme(controls);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.radio_buttons
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        let previous = self.selected();
        let result = self.radio_buttons.route_event_to(target, event);
        self.result_for_selection_change(previous, result)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } => {
                self.mouse_selection_before_press = Some(self.selected());
                self.radio_buttons
                    .route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } => {
                let previous = self
                    .mouse_selection_before_press
                    .take()
                    .unwrap_or(self.selected());
                let result =
                    self.radio_buttons
                        .route_mouse_event_to(target, mouse, parent_origin, clip);
                self.result_for_selection_change(previous, result)
            }
            _ => self
                .radio_buttons
                .route_mouse_event_to(target, mouse, parent_origin, clip),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.radio_buttons.hit_test(point, parent_origin, clip)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.radio_buttons.hit_test(point, parent_origin, clip)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.mouse_selection_before_press = None;
        self.radio_buttons.cancel_pointer_interaction(target)
    }

    fn result_for_selection_change(
        &self,
        previous: Option<usize>,
        result: EventResult,
    ) -> EventResult {
        let Some(selected) = self.selected() else {
            return result;
        };
        if previous == Some(selected) {
            return result;
        }
        let Some(command) = self.commands.get(selected).copied() else {
            return result;
        };
        if result.is_handled() {
            EventResult::command(command).with_focus(self.id())
        } else {
            result
        }
    }
}

/// FV-style checkbox cluster that emits a command when an item's value changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCheckBoxes {
    check_boxes: CheckBoxes,
    commands: Vec<CommandId>,
    mouse_mask_before_press: Option<u32>,
}

impl CommandCheckBoxes {
    #[must_use]
    pub fn new<I, S>(id: WidgetId, bounds: Rect, items: I) -> Self
    where
        I: IntoIterator<Item = (S, CommandId)>,
        S: Into<String>,
    {
        let mut labels = Vec::new();
        let mut commands = Vec::new();
        for (label, command) in items {
            labels.push(label.into());
            commands.push(command);
        }
        Self {
            check_boxes: CheckBoxes::new(id, bounds, labels),
            commands,
            mouse_mask_before_press: None,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.check_boxes.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.check_boxes.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.check_boxes.help_ctx()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.check_boxes.selected()
    }

    #[must_use]
    pub const fn checked_mask(&self) -> u32 {
        self.check_boxes.checked_mask()
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.check_boxes = self.check_boxes.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_selected(mut self, selected: usize) -> Self {
        self.check_boxes = self.check_boxes.with_selected(selected);
        self
    }

    #[must_use]
    pub fn with_disabled_item(mut self, index: usize) -> Self {
        self.check_boxes = self.check_boxes.with_disabled_item(index);
        self
    }

    #[must_use]
    pub fn with_checked_item(mut self, index: usize) -> Self {
        self.check_boxes = self.check_boxes.with_checked_item(index);
        self
    }

    #[must_use]
    pub fn with_checked_mask(mut self, value: u32) -> Self {
        self.check_boxes = self.check_boxes.with_checked_mask(value);
        self
    }

    fn is_focusable(&self) -> bool {
        self.check_boxes.is_focusable()
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.check_boxes.apply_control_theme(controls);
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.check_boxes
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        let previous_mask = self.checked_mask();
        let result = self.check_boxes.route_event_to(target, event);
        self.result_for_mask_change(previous_mask, result)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                ..
            } => {
                self.mouse_mask_before_press = Some(self.checked_mask());
                self.check_boxes
                    .route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                ..
            } => {
                let previous_mask = self
                    .mouse_mask_before_press
                    .take()
                    .unwrap_or(self.checked_mask());
                let result =
                    self.check_boxes
                        .route_mouse_event_to(target, mouse, parent_origin, clip);
                self.result_for_mask_change(previous_mask, result)
            }
            _ => self
                .check_boxes
                .route_mouse_event_to(target, mouse, parent_origin, clip),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.check_boxes.hit_test(point, parent_origin, clip)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.check_boxes.hit_test(point, parent_origin, clip)
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.mouse_mask_before_press = None;
        self.check_boxes.cancel_pointer_interaction(target)
    }

    fn result_for_mask_change(&self, previous_mask: u32, result: EventResult) -> EventResult {
        if self.checked_mask() == previous_mask {
            return result;
        }
        let Some(selected) = self.selected() else {
            return result;
        };
        let Some(command) = self.commands.get(selected).copied() else {
            return result;
        };
        if result.is_handled() {
            EventResult::command(command).with_focus(self.id())
        } else {
            result
        }
    }
}

/// FV-style static text that emits a command when clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandIcon {
    text: StaticText,
    command: CommandId,
}

impl CommandIcon {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>, command: CommandId) -> Self {
        Self {
            text: StaticText::new(id, bounds, text),
            command,
        }
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.text.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.text.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.text.help_ctx()
    }

    #[must_use]
    pub const fn command(&self) -> CommandId {
        self.command
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.text = self.text.with_help_ctx(help_ctx);
        self
    }

    fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.text.apply_control_theme(controls);
    }

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        self.text.draw(surface, parent_origin, clip, surface_origin);
    }

    fn route_event_to(&mut self, _target: WidgetId, _event: &Event) -> EventResult {
        EventResult::ignored()
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if self.id() != target {
            return EventResult::ignored();
        }

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } if self.hit_test(position, parent_origin, clip).is_some() => {
                EventResult::command(self.command)
            }
            _ => EventResult::ignored(),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds().translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;
        hit_bounds.contains(point).then_some(self.id())
    }

    fn focus_target_at(
        &self,
        _point: Point,
        _parent_origin: Point,
        _clip: Rect,
    ) -> Option<WidgetId> {
        None
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.id() == target
    }
}

/// A top-level framed region that can host other widgets.
///
/// This is the Rust starting point for the `TWindow` family in Free Vision.
#[derive(Debug, Clone)]
pub struct Window {
    id: WidgetId,
    title: String,
    bounds: Rect,
    desktop_bounds: Rect,
    help_ctx: HelpContext,
    active_frame_style: Themed<Style>,
    inactive_frame_style: Themed<Style>,
    dragging_frame_style: Themed<Style>,
    active_icon_style: Themed<Style>,
    inactive_icon_style: Themed<Style>,
    dragging_icon_style: Themed<Style>,
    active_title_style: Themed<Style>,
    inactive_title_style: Themed<Style>,
    dragging_title_style: Themed<Style>,
    active_content_style: Themed<Style>,
    inactive_content_style: Themed<Style>,
    dragging_content_style: Themed<Style>,
    shadow_style: Themed<Style>,
    active_glyphs: Themed<FrameGlyphs>,
    inactive_glyphs: Themed<FrameGlyphs>,
    dragging_glyphs: Themed<FrameGlyphs>,
    has_shadow: Themed<bool>,
    is_dragging: bool,
    drag_interaction: Option<DragInteraction>,
    close_pressed: bool,
    zoom_pressed: bool,
    show_close: bool,
    show_zoom: bool,
    show_grow: bool,
    number: u16,
    zoom_rect: Option<Rect>,
    horizontal_scrollbar: Option<StandardScrollBar>,
    vertical_scrollbar: Option<StandardScrollBar>,
    children: Vec<WidgetNode>,
}

impl Window {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            title: title.into(),
            bounds,
            desktop_bounds: bounds,
            help_ctx: HC_NO_CONTEXT,
            active_frame_style: Themed::new(theme.window.active_frame_style),
            inactive_frame_style: Themed::new(theme.window.inactive_frame_style),
            dragging_frame_style: Themed::new(theme.window.dragging_frame_style),
            active_icon_style: Themed::new(theme.window.active_icon_style),
            inactive_icon_style: Themed::new(theme.window.inactive_icon_style),
            dragging_icon_style: Themed::new(theme.window.dragging_icon_style),
            active_title_style: Themed::new(theme.window.active_title_style),
            inactive_title_style: Themed::new(theme.window.inactive_title_style),
            dragging_title_style: Themed::new(theme.window.dragging_title_style),
            active_content_style: Themed::new(theme.window.active_content_style),
            inactive_content_style: Themed::new(theme.window.inactive_content_style),
            dragging_content_style: Themed::new(theme.window.dragging_content_style),
            shadow_style: Themed::new(theme.window.shadow_style),
            active_glyphs: Themed::new(theme.window.active_glyphs),
            inactive_glyphs: Themed::new(theme.window.inactive_glyphs),
            dragging_glyphs: Themed::new(theme.window.dragging_glyphs),
            has_shadow: Themed::new(theme.window.shadows_enabled),
            is_dragging: false,
            drag_interaction: None,
            close_pressed: false,
            zoom_pressed: false,
            show_close: true,
            show_zoom: true,
            show_grow: true,
            number: 0,
            zoom_rect: None,
            horizontal_scrollbar: None,
            vertical_scrollbar: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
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
    pub const fn with_number(mut self, number: u16) -> Self {
        self.number = number;
        self
    }

    fn set_desktop_bounds(&mut self, desktop_bounds: Rect) {
        self.desktop_bounds = desktop_bounds;
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
        self.sync_standard_scrollbar_bindings();
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_shadow(mut self, has_shadow: bool) -> Self {
        self.has_shadow.set_override(has_shadow);
        self
    }

    #[must_use]
    pub fn with_standard_scrollbar(mut self, options: StandardScrollBarOptions) -> Self {
        self.set_standard_scrollbar(options);
        self
    }

    #[must_use]
    pub fn with_active_frame_style(mut self, style: Style) -> Self {
        self.active_frame_style.set_override(style);
        self
    }

    #[must_use]
    pub fn with_inactive_frame_style(mut self, style: Style) -> Self {
        self.inactive_frame_style.set_override(style);
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    pub fn set_standard_scrollbar(&mut self, options: StandardScrollBarOptions) {
        let scrollbar = StandardScrollBar::new(options, &Theme::default());
        match options.orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_scrollbar = Some(scrollbar),
            ScrollBarOrientation::Vertical => self.vertical_scrollbar = Some(scrollbar),
        }
        self.sync_standard_scrollbar_bindings();
    }

    pub fn set_scrollbar_params(
        &mut self,
        orientation: ScrollBarOrientation,
        value: i32,
        min: i32,
        max: i32,
        page_step: i32,
        arrow_step: i32,
    ) {
        let target = match orientation {
            ScrollBarOrientation::Horizontal => self.horizontal_scrollbar.as_mut(),
            ScrollBarOrientation::Vertical => self.vertical_scrollbar.as_mut(),
        };
        if let Some(scrollbar) = target {
            scrollbar.set_params(value, min, max, page_step, arrow_step);
        }
        self.sync_bound_scroller_from_standard_scrollbars();
    }

    fn apply_frame_theme(&mut self, theme: &crate::core::FrameTheme) {
        self.active_frame_style
            .apply_theme(theme.active_frame_style);
        self.inactive_frame_style
            .apply_theme(theme.inactive_frame_style);
        self.dragging_frame_style
            .apply_theme(theme.dragging_frame_style);
        self.active_icon_style.apply_theme(theme.active_icon_style);
        self.inactive_icon_style
            .apply_theme(theme.inactive_icon_style);
        self.dragging_icon_style
            .apply_theme(theme.dragging_icon_style);
        self.active_title_style
            .apply_theme(theme.active_title_style);
        self.inactive_title_style
            .apply_theme(theme.inactive_title_style);
        self.dragging_title_style
            .apply_theme(theme.dragging_title_style);
        self.active_content_style
            .apply_theme(theme.active_content_style);
        self.inactive_content_style
            .apply_theme(theme.inactive_content_style);
        self.dragging_content_style
            .apply_theme(theme.dragging_content_style);
        self.shadow_style.apply_theme(theme.shadow_style);
        self.active_glyphs.apply_theme(theme.active_glyphs);
        self.inactive_glyphs.apply_theme(theme.inactive_glyphs);
        self.dragging_glyphs.apply_theme(theme.dragging_glyphs);
        self.has_shadow.apply_theme(theme.shadows_enabled);
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.apply_frame_theme(&theme.window);
        if let Some(scrollbar) = &mut self.horizontal_scrollbar {
            scrollbar.apply_theme(theme);
        }
        if let Some(scrollbar) = &mut self.vertical_scrollbar {
            scrollbar.apply_theme(theme);
        }
        for child in &mut self.children {
            child.apply_theme_in_context(theme, ControlThemeContext::Window);
        }
        self.sync_standard_scrollbar_bindings();
    }

    fn keep_grabbable_within(&mut self, desktop_bounds: Rect) {
        self.desktop_bounds = desktop_bounds;
        self.bounds.origin = clamp_window_origin(self.bounds, desktop_bounds);
    }

    fn clamp_origin(&self, bounds: Rect) -> Point {
        clamp_dialog_origin(bounds, self.desktop_bounds)
    }

    fn clamp_size(&self, origin: Point, requested: crate::core::Size) -> crate::core::Size {
        let available_width = (self.desktop_bounds.right() - origin.x).max(1) as u16;
        let available_height = (self.desktop_bounds.bottom() - origin.y).max(1) as u16;
        let min_width = MIN_WINDOW_WIDTH.min(available_width);
        let min_height = MIN_WINDOW_HEIGHT.min(available_height);

        crate::core::Size::new(
            requested.width.clamp(min_width, available_width),
            requested.height.clamp(min_height, available_height),
        )
    }

    fn content_size(&self) -> crate::core::Size {
        crate::core::Size::new(
            self.bounds.size.width.saturating_sub(2),
            self.bounds.size.height.saturating_sub(2),
        )
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        let start_len = ids.len();
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
        if ids.len() == start_len {
            ids.push(self.id);
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if let Event::Key(key) = event {
            let drag_result = self.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                return drag_result;
            }

            if self
                .horizontal_scrollbar
                .as_mut()
                .is_some_and(|scrollbar| scrollbar.handle_key(*key))
                || self
                    .vertical_scrollbar
                    .as_mut()
                    .is_some_and(|scrollbar| scrollbar.handle_key(*key))
            {
                self.sync_bound_scroller_from_standard_scrollbars();
                return EventResult::handled();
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
                self.begin_keyboard_drag();
                return EventResult::handled();
            }
        }

        if target == self.id {
            return EventResult::ignored();
        }

        for child in &mut self.children {
            let result = child.route_event_to(target, event);
            if result.is_handled() {
                self.sync_standard_scrollbar_bindings();
                return result;
            }
        }

        EventResult::ignored()
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if target == self.id {
            return EventResult::ignored();
        }

        for child in &mut self.children {
            let result = child.route_command_to(target, command, clipboard);
            if result.is_handled() {
                self.sync_standard_scrollbar_bindings();
                return result;
            }
        }

        EventResult::ignored()
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if target == self.id {
            return None;
        }

        self.children
            .iter()
            .find_map(|child| child.command_enabled_for(target, command, clipboard_available))
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return EventResult::ignored();
        };

        if target == self.id {
            return self.handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return EventResult::ignored();
        };

        for child in &mut self.children {
            let result = child.route_mouse_event_to(target, mouse, content_origin, content_clip);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip);

        if let Some(content_clip) = content_clip {
            for child in self.children.iter().rev() {
                if let Some(target) = child.hit_test(point, content_origin, content_clip) {
                    return Some(target);
                }
            }
        }

        Some(self.id)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        if !window_clip.contains(point) {
            return None;
        }

        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip);

        if let Some(content_clip) = content_clip {
            for child in self.children.iter().rev() {
                if let Some(target) = child.focus_target_at(point, content_origin, content_clip) {
                    return Some(target);
                }
            }
        }

        self.first_focusable()
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(WidgetNode::first_focusable)
            .or(Some(self.id))
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        self.children.iter().any(|child| child.contains_id(id))
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.find_button_by_role(role))
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.children
            .iter()
            .find_map(|child| child.command_for(target))
    }

    fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.children
            .iter()
            .find_map(|child| child.role_for(target))
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.children.iter_mut().find_map(WidgetNode::first_invalid)
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.children
            .iter()
            .find_map(|child| child.feedback_for(target))
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if self.id == target {
            return Some(self.help_ctx);
        }

        let child_ctx = self
            .children
            .iter()
            .find_map(|child| child.help_ctx_for(target))?;
        if child_ctx == HC_NO_CONTEXT {
            Some(self.help_ctx)
        } else {
            Some(child_ctx)
        }
    }

    fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.children
            .iter()
            .find_map(|child| child.label_hotkey_target(key))
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if self.id == target {
            self.close_pressed = false;
            self.zoom_pressed = false;
            self.finish_drag();
            return true;
        }

        for child in &mut self.children {
            if child.cancel_pointer_interaction(target) {
                return true;
            }
        }

        false
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(window_clip) = absolute_bounds.intersect(clip) else {
            return;
        };

        let frame_state = self.frame_visual_state(focused);
        let frame_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_frame_style.resolve(),
            FrameVisualState::Active => self.active_frame_style.resolve(),
            FrameVisualState::Dragging => self.dragging_frame_style.resolve(),
        };
        let icon_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_icon_style.resolve(),
            FrameVisualState::Active => self.active_icon_style.resolve(),
            FrameVisualState::Dragging => self.dragging_icon_style.resolve(),
        };
        let title_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_title_style.resolve(),
            FrameVisualState::Active => self.active_title_style.resolve(),
            FrameVisualState::Dragging => self.dragging_title_style.resolve(),
        };
        let content_style = match frame_state {
            FrameVisualState::Inactive => self.inactive_content_style.resolve(),
            FrameVisualState::Active => self.active_content_style.resolve(),
            FrameVisualState::Dragging => self.dragging_content_style.resolve(),
        };
        let glyphs = match frame_state {
            FrameVisualState::Inactive => self.inactive_glyphs.resolve(),
            FrameVisualState::Active => self.active_glyphs.resolve(),
            FrameVisualState::Dragging => self.dragging_glyphs.resolve(),
        };

        if self.has_shadow.resolve() {
            self.draw_shadow(surface, absolute_bounds, clip, surface_origin);
        }
        self.draw_frame(
            surface,
            absolute_bounds,
            window_clip,
            surface_origin,
            frame_style,
            icon_style,
            title_style,
            glyphs,
            frame_state != FrameVisualState::Inactive,
        );

        // Child coordinates are relative to the inner content area, not the
        // outer frame, so widgets do not need to care about border thickness.
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let Some(content_clip) = content_bounds.intersect(window_clip) else {
            return;
        };

        self.draw_content_background(
            surface,
            content_bounds,
            content_clip,
            surface_origin,
            content_style,
        );

        for child in &self.children {
            child.draw(
                surface,
                content_origin,
                content_clip,
                surface_origin,
                focused,
            );
        }
    }

    fn contains_focus(&self, focused: Option<WidgetId>) -> bool {
        let Some(focused) = focused else {
            return false;
        };

        focused == self.id || self.children.iter().any(|child| child.contains_id(focused))
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let window_clip = absolute_bounds.intersect(clip)?;
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;

        self.children
            .iter()
            .find_map(|child| child.text_cursor_position(content_origin, content_clip, focused))
    }

    fn frame_visual_state(&self, focused: Option<WidgetId>) -> FrameVisualState {
        if self.is_dragging {
            FrameVisualState::Dragging
        } else if self.contains_focus(focused) {
            FrameVisualState::Active
        } else {
            FrameVisualState::Inactive
        }
    }

    fn draw_shadow(&self, surface: &mut Surface, bounds: Rect, clip: Rect, surface_origin: Point) {
        // Turbo Vision shadows affect cells outside the window proper. We keep
        // that idea here so later shadow refinement can stay compatible with
        // the Pascal rendering model instead of being bolted on afterwards.
        let vertical_shadow_x = bounds.right();
        let vertical_shadow_top = bounds.top() + SHADOW_OFFSET_Y;
        let vertical_shadow_bottom = bounds.bottom() + SHADOW_OFFSET_Y;

        for y in vertical_shadow_top..vertical_shadow_bottom {
            for x in vertical_shadow_x..(vertical_shadow_x + SHADOW_OFFSET_X) {
                write_shadow_overlay(
                    surface,
                    Point::new(x, y),
                    self.shadow_style.resolve(),
                    surface_origin,
                    clip,
                );
            }
        }

        let horizontal_shadow_y = bounds.bottom();
        for y in horizontal_shadow_y..(horizontal_shadow_y + SHADOW_OFFSET_Y) {
            for x in (bounds.left() + SHADOW_OFFSET_X)..(bounds.right() + SHADOW_OFFSET_X) {
                write_shadow_overlay(
                    surface,
                    Point::new(x, y),
                    self.shadow_style.resolve(),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    fn draw_content_background(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        // The client area is a real painted surface in Free Vision, not just
        // “whatever cells happen to remain after drawing the frame”.
        for y in bounds.top()..bounds.bottom() {
            for x in bounds.left()..bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    clip,
                );
            }
        }
    }

    fn draw_frame(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        frame_style: Style,
        icon_style: Style,
        title_style: Style,
        glyphs: FrameGlyphs,
        show_active_controls: bool,
    ) {
        if bounds.size.width < 2 || bounds.size.height < 2 {
            return;
        }

        let left = bounds.left();
        let right = bounds.right() - 1;
        let top = bounds.top();
        let bottom = bounds.bottom() - 1;

        let _ = surface.write_cell(
            Point::new(left, top),
            Cell::new(glyphs.top_left.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, top),
            Cell::new(glyphs.top_right.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(left, bottom),
            Cell::new(glyphs.bottom_left.to_string(), frame_style),
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(
            Point::new(right, bottom),
            Cell::new(glyphs.bottom_right.to_string(), frame_style),
            surface_origin,
            clip,
        );

        for x in (left + 1)..right {
            let _ = surface.write_cell(
                Point::new(x, top),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(x, bottom),
                Cell::new(glyphs.horizontal.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }

        for y in (top + 1)..bottom {
            let _ = surface.write_cell(
                Point::new(left, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, y),
                Cell::new(glyphs.vertical.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }

        if show_active_controls {
            self.draw_border_controls(
                surface,
                bounds,
                clip,
                surface_origin,
                frame_style,
                icon_style,
                glyphs,
            );
        }
        self.draw_title(surface, bounds, clip, surface_origin, title_style);
        self.draw_window_number(surface, bounds, clip, surface_origin, frame_style);
        self.draw_standard_scrollbars(surface, bounds, clip, surface_origin);

        if self.show_grow && show_active_controls {
            // FV overlays the last two bottom-row cells with a highlighted
            // single-line grow mark (`─┘` in CP437 terms), replacing the
            // double-line corner instead of drawing a separate ornament.
            let _ = surface.write_cell(
                Point::new(right - 1, bottom),
                Cell::new(glyphs.grow_left.to_string(), icon_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(right, bottom),
                Cell::new(glyphs.grow_right.to_string(), icon_style),
                surface_origin,
                clip,
            );
        }
    }

    fn draw_standard_scrollbars(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
    ) {
        if let Some(scrollbar) = &self.horizontal_scrollbar {
            scrollbar.draw(surface, scrollbar.bounds_in(bounds), clip, surface_origin);
        }
        if let Some(scrollbar) = &self.vertical_scrollbar {
            scrollbar.draw(surface, scrollbar.bounds_in(bounds), clip, surface_origin);
        }
    }

    fn draw_border_controls(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        frame_style: Style,
        icon_style: Style,
        glyphs: FrameGlyphs,
    ) {
        if self.show_close {
            let close_char = if self.close_pressed {
                '*'
            } else {
                glyphs.close
            };
            let close_x = bounds.left() + 2;
            let y = bounds.top();
            let _ = surface.write_cell(
                Point::new(close_x, y),
                Cell::new("[", frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(close_x + 1, y),
                Cell::new(close_char.to_string(), icon_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(close_x + 2, y),
                Cell::new("]", frame_style),
                surface_origin,
                clip,
            );
        }

        if self.show_zoom {
            let zoom_char = if self.zoom_pressed {
                '*'
            } else if self.is_zoomed() {
                glyphs.restore
            } else {
                glyphs.zoom
            };
            let zoom_x = bounds.right() - 5;
            let y = bounds.top();
            let _ = surface.write_cell(
                Point::new(zoom_x, y),
                Cell::new("[", frame_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(zoom_x + 1, y),
                Cell::new(zoom_char.to_string(), icon_style),
                surface_origin,
                clip,
            );
            let _ = surface.write_cell(
                Point::new(zoom_x + 2, y),
                Cell::new("]", frame_style),
                surface_origin,
                clip,
            );
        }
    }

    fn close_button_bounds(&self, bounds: Rect) -> Option<Rect> {
        self.show_close
            .then(|| Rect::new(bounds.left() + 2, bounds.top(), 3, 1))
    }

    fn zoom_button_bounds(&self, bounds: Rect) -> Option<Rect> {
        self.show_zoom
            .then(|| Rect::new(bounds.right() - 5, bounds.top(), 3, 1))
    }

    fn grow_bounds(&self, bounds: Rect) -> Option<Rect> {
        self.show_grow
            .then(|| Rect::new(bounds.right() - 2, bounds.bottom() - 1, 2, 1))
    }

    fn is_zoomed(&self) -> bool {
        self.zoom_rect.is_some()
    }

    fn begin_keyboard_drag(&mut self) {
        if self.drag_interaction.is_none() {
            self.drag_interaction = Some(DragInteraction::KeyboardResizeMove {
                original_bounds: self.bounds,
            });
        }
        self.is_dragging = true;
    }

    fn finish_drag(&mut self) {
        self.is_dragging = false;
        self.drag_interaction = None;
    }

    fn toggle_zoom(&mut self) {
        if let Some(restore_bounds) = self.zoom_rect.take() {
            self.bounds = restore_bounds;
            self.sync_standard_scrollbar_bindings();
            return;
        }

        self.zoom_rect = Some(self.bounds);
        self.bounds = self.desktop_bounds;
        self.sync_standard_scrollbar_bindings();
    }

    fn update_drag_position(&mut self, origin: Point) {
        let moved_bounds = Rect::new(
            origin.x,
            origin.y,
            self.bounds.size.width,
            self.bounds.size.height,
        );
        self.bounds.origin = self.clamp_origin(moved_bounds);
        self.zoom_rect = None;
    }

    fn update_drag_size(&mut self, requested: crate::core::Size) {
        self.bounds.size = self.clamp_size(self.bounds.origin, requested);
        self.zoom_rect = None;
        self.sync_standard_scrollbar_bindings();
    }

    fn sync_standard_scrollbar_bindings(&mut self) {
        let horizontal_value = self
            .horizontal_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);
        let vertical_value = self
            .vertical_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);
        let content_size = self.content_size();

        let mut horizontal_params = None;
        let mut vertical_params = None;
        if let Some(scroller) = self
            .children
            .iter_mut()
            .find_map(WidgetNode::as_scroller_mut)
            .filter(|scroller| scroller.binds_standard_scrollbars())
        {
            scroller.resize_to_fit_content_area(content_size);
            scroller.apply_standard_scrollbar_values(horizontal_value, vertical_value);
            horizontal_params = scroller.horizontal_scrollbar_params();
            vertical_params = scroller.vertical_scrollbar_params();
        }

        if let (Some(scrollbar), Some((value, min, max, page_step, arrow_step))) =
            (&mut self.horizontal_scrollbar, horizontal_params)
        {
            scrollbar.set_params(value, min, max, page_step, arrow_step);
        }

        if let (Some(scrollbar), Some((value, min, max, page_step, arrow_step))) =
            (&mut self.vertical_scrollbar, vertical_params)
        {
            scrollbar.set_params(value, min, max, page_step, arrow_step);
        }
    }

    fn sync_bound_scroller_from_standard_scrollbars(&mut self) {
        let horizontal_value = self
            .horizontal_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);
        let vertical_value = self
            .vertical_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.value);

        if let Some(scroller) = self
            .children
            .iter_mut()
            .find_map(WidgetNode::as_scroller_mut)
            .filter(|scroller| scroller.binds_standard_scrollbars())
        {
            scroller.apply_standard_scrollbar_values(horizontal_value, vertical_value);
            self.sync_standard_scrollbar_bindings();
        }
    }

    fn handle_drag_key_event(&mut self, key: KeyEvent) -> EventResult {
        let Some(drag_interaction) = self.drag_interaction else {
            return EventResult::ignored();
        };
        let DragInteraction::KeyboardResizeMove { original_bounds } = drag_interaction else {
            return EventResult::ignored();
        };

        match key {
            KeyEvent {
                code: KeyCode::Enter,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.finish_drag();
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Escape,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.bounds = original_bounds;
                self.finish_drag();
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Left,
                modifiers,
            } => {
                let delta: i16 = if modifiers.control { -8 } else { -1 };
                if modifiers.shift {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width.saturating_add_signed(delta),
                        self.bounds.size.height,
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(delta as i32, 0));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Right,
                modifiers,
            } => {
                let delta: i16 = if modifiers.control { 8 } else { 1 };
                if modifiers.shift {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width.saturating_add_signed(delta),
                        self.bounds.size.height,
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(delta as i32, 0));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Up,
                modifiers,
            } if !modifiers.alt && !modifiers.control => {
                if modifiers.shift {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width,
                        self.bounds.size.height.saturating_sub(1),
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(0, -1));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Down,
                modifiers,
            } if !modifiers.alt && !modifiers.control => {
                if modifiers.shift {
                    self.update_drag_size(crate::core::Size::new(
                        self.bounds.size.width,
                        self.bounds.size.height.saturating_add(1),
                    ));
                } else {
                    self.update_drag_position(self.bounds.origin.offset(0, 1));
                }
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::Home,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.desktop_bounds.left(),
                    self.bounds.origin.y,
                ));
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::End,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.desktop_bounds.right() - self.bounds.size.width as i32,
                    self.bounds.origin.y,
                ));
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.bounds.origin.x,
                    self.desktop_bounds.top(),
                ));
                EventResult::handled()
            }
            KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
            } if modifiers == Modifiers::default() => {
                self.update_drag_position(Point::new(
                    self.bounds.origin.x,
                    self.desktop_bounds.bottom() - self.bounds.size.height as i32,
                ));
                EventResult::handled()
            }
            _ => EventResult::handled(),
        }
    }

    fn handle_frame_mouse_event(
        &mut self,
        mouse: MouseEvent,
        absolute_bounds: Rect,
        clip: Rect,
    ) -> EventResult {
        let horizontal_scrollbar_bounds = self
            .horizontal_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.bounds_in(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let vertical_scrollbar_bounds = self
            .vertical_scrollbar
            .as_ref()
            .map(|scrollbar| scrollbar.bounds_in(absolute_bounds))
            .and_then(|bounds| bounds.intersect(clip));
        let close_bounds = self.close_button_bounds(absolute_bounds);
        let zoom_bounds = self.zoom_button_bounds(absolute_bounds);
        let grow_bounds = self.grow_bounds(absolute_bounds);
        let close_hit_bounds = close_bounds.and_then(|bounds| bounds.intersect(clip));
        let zoom_hit_bounds = zoom_bounds.and_then(|bounds| bounds.intersect(clip));
        let grow_hit_bounds = grow_bounds.and_then(|bounds| bounds.intersect(clip));

        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.horizontal_scrollbar, horizontal_scrollbar_bounds)
                {
                    if scrollbar.handle_mouse(mouse, bounds) {
                        self.sync_bound_scroller_from_standard_scrollbars();
                        return EventResult::handled();
                    }
                }
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.vertical_scrollbar, vertical_scrollbar_bounds)
                {
                    if scrollbar.handle_mouse(mouse, bounds) {
                        self.sync_bound_scroller_from_standard_scrollbars();
                        return EventResult::handled();
                    }
                }
                self.close_pressed =
                    close_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                self.zoom_pressed = zoom_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                if self.close_pressed {
                    EventResult::handled()
                } else if self.zoom_pressed {
                    EventResult::handled()
                } else if grow_hit_bounds.is_some_and(|bounds| bounds.contains(position)) {
                    self.drag_interaction = Some(DragInteraction::MouseGrow {
                        resize_offset: Point::new(
                            self.bounds.size.width as i32 - (position.x - absolute_bounds.left()),
                            self.bounds.size.height as i32 - (position.y - absolute_bounds.top()),
                        ),
                        original_bounds: self.bounds,
                    });
                    self.is_dragging = true;
                    EventResult::handled()
                } else if position.y == absolute_bounds.top() {
                    self.drag_interaction = Some(DragInteraction::MouseMove {
                        offset: Point::new(
                            absolute_bounds.left() - position.x,
                            absolute_bounds.top() - position.y,
                        ),
                    });
                    self.is_dragging = true;
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Move { position } => {
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.horizontal_scrollbar, horizontal_scrollbar_bounds)
                {
                    if scrollbar.handle_mouse(mouse, bounds) {
                        self.sync_bound_scroller_from_standard_scrollbars();
                        return EventResult::handled();
                    }
                }
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.vertical_scrollbar, vertical_scrollbar_bounds)
                {
                    if scrollbar.handle_mouse(mouse, bounds) {
                        self.sync_bound_scroller_from_standard_scrollbars();
                        return EventResult::handled();
                    }
                }
                if self.close_pressed {
                    self.close_pressed =
                        close_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                    EventResult::handled()
                } else if self.zoom_pressed {
                    self.zoom_pressed =
                        zoom_hit_bounds.is_some_and(|bounds| bounds.contains(position));
                    EventResult::handled()
                } else if let Some(DragInteraction::MouseMove { offset }) = self.drag_interaction {
                    self.update_drag_position(Point::new(
                        position.x + offset.x,
                        position.y + offset.y,
                    ));
                    EventResult::handled()
                } else if let Some(DragInteraction::MouseGrow { resize_offset, .. }) =
                    self.drag_interaction
                {
                    self.update_drag_size(crate::core::Size::new(
                        (position.x - absolute_bounds.left() + resize_offset.x).max(1) as u16,
                        (position.y - absolute_bounds.top() + resize_offset.y).max(1) as u16,
                    ));
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.horizontal_scrollbar, horizontal_scrollbar_bounds)
                {
                    if scrollbar.handle_mouse(mouse, bounds) {
                        self.sync_bound_scroller_from_standard_scrollbars();
                        return EventResult::handled();
                    }
                }
                if let (Some(scrollbar), Some(bounds)) =
                    (&mut self.vertical_scrollbar, vertical_scrollbar_bounds)
                {
                    if scrollbar.handle_mouse(mouse, bounds) {
                        self.sync_bound_scroller_from_standard_scrollbars();
                        return EventResult::handled();
                    }
                }
                let close_was_pressed = self.close_pressed;
                let zoom_was_pressed = self.zoom_pressed;
                self.close_pressed = false;
                self.zoom_pressed = false;
                if let Some(DragInteraction::MouseMove { .. }) = self.drag_interaction {
                    self.finish_drag();
                    EventResult::handled()
                } else if let Some(DragInteraction::MouseGrow {
                    resize_offset,
                    original_bounds: _,
                }) = self.drag_interaction
                {
                    self.update_drag_size(crate::core::Size::new(
                        (position.x - absolute_bounds.left() + resize_offset.x).max(1) as u16,
                        (position.y - absolute_bounds.top() + resize_offset.y).max(1) as u16,
                    ));
                    self.finish_drag();
                    EventResult::handled()
                } else if close_was_pressed
                    && close_hit_bounds.is_some_and(|bounds| bounds.contains(position))
                {
                    EventResult::command(CM_CLOSE)
                } else if zoom_was_pressed
                    && zoom_hit_bounds.is_some_and(|bounds| bounds.contains(position))
                {
                    EventResult::command(CM_ZOOM)
                } else if close_was_pressed || zoom_was_pressed {
                    EventResult::handled()
                } else {
                    EventResult::ignored()
                }
            }
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => EventResult::ignored(),
        }
    }

    fn draw_title(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        let mut available = bounds.size.width.saturating_sub(10) as usize;
        if self.show_close || self.show_zoom {
            available = available.saturating_sub(6);
        }
        if (1..10).contains(&self.number) {
            available = available.saturating_sub(4);
        }
        if available == 0 || self.title.is_empty() {
            return;
        }

        let title: String = self.title.chars().take(available).collect();
        let title_width = title.chars().count() as i32;
        let title_x = bounds.left() + ((bounds.size.width as i32 - title_width) / 2);

        let left_pad = Point::new(title_x - 1, bounds.top());
        let right_pad = Point::new(title_x + title_width, bounds.top());

        let _ = surface.write_cell(left_pad, Cell::new(" ", style), surface_origin, clip);
        surface.write_text(
            Point::new(title_x, bounds.top()),
            &title,
            style,
            surface_origin,
            clip,
        );
        let _ = surface.write_cell(right_pad, Cell::new(" ", style), surface_origin, clip);
    }

    fn draw_window_number(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
    ) {
        if !(1..10).contains(&self.number) {
            return;
        }

        let digit_x = bounds.left() + bounds.size.width as i32 - if self.show_zoom { 7 } else { 3 };
        let _ = surface.write_cell(
            Point::new(digit_x, bounds.top()),
            Cell::new(
                char::from_digit(self.number as u32, 10)
                    .unwrap()
                    .to_string(),
                style,
            ),
            surface_origin,
            clip,
        );
    }
}

/// A modal-oriented framed container with dialog semantics.
///
/// Free Vision dialogs inherit a lot of rendering machinery from windows, but
/// they change the meaning of `Enter`, `Esc`, and the available frame
/// controls. Keeping `Dialog` distinct in Rust preserves that behavioral seam
/// instead of burying it inside a generic window type.
#[derive(Debug, Clone)]
pub struct Dialog {
    window: Window,
}

impl Dialog {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        let mut window = Window::new(id, title, bounds);
        window.apply_frame_theme(&Theme::default().dialog);
        window.show_zoom = false;
        window.show_grow = false;

        Self { window }
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.window.title()
    }

    #[must_use]
    pub const fn id(&self) -> WidgetId {
        self.window.id()
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.window.bounds()
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.window.help_ctx()
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.window.push_child(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.window = self.window.with_help_ctx(help_ctx);
        self
    }

    fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.window.desktop_bounds = desktop_bounds;
        let width = self.window.bounds.size.width as i32;
        let height = self.window.bounds.size.height as i32;
        let centered_x = desktop_bounds.left() + ((desktop_bounds.size.width as i32 - width) / 2);
        let centered_y = desktop_bounds.top() + ((desktop_bounds.size.height as i32 - height) / 2);

        self.window.bounds.origin = self.window.clamp_origin(Rect::new(
            centered_x,
            centered_y,
            self.window.bounds.size.width,
            self.window.bounds.size.height,
        ));
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        self.window.collect_focusable_ids(ids);
    }

    fn apply_theme(&mut self, theme: &Theme) {
        self.window.apply_frame_theme(&theme.dialog);
        for child in &mut self.window.children {
            child.apply_theme_in_context(theme, ControlThemeContext::Dialog);
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        if let Event::Key(key) = event {
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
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

        match event {
            // In Free Vision, Enter in a dialog activates the dialog's
            // default action only when focus is not already on a button.
            // Focused buttons still own Enter themselves.
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some() {
                    let result = self.window.route_event_to(target, event);
                    return self.finalize_dialog_result(target, result);
                }

                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default) {
                    let result = self.window.route_event_to(default_button, event);
                    return self.finalize_dialog_result(default_button, result);
                }
            }
            // Escape is dialog cancellation. Returning the cancel command lets
            // the application loop stop modally without hard-wiring the dialog
            // into the runner.
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => {
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel) {
                    if let Some(command) = self.command_for(cancel_button) {
                        return EventResult::command(command);
                    }
                }
            }
            _ => {}
        }

        let result = self.window.route_event_to(target, event);
        self.finalize_dialog_result(target, result)
    }

    fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        let result = self.window.route_command_to(target, command, clipboard);
        self.finalize_dialog_result(target, result)
    }

    fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        if !self.window.contains_id(target) && self.id() != target {
            return None;
        }

        self.window
            .command_enabled_for(target, command, clipboard_available)
    }

    fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
            return EventResult::ignored();
        }

        if target == self.id() {
            let absolute_bounds = self
                .window
                .bounds
                .translate(parent_origin.x, parent_origin.y);
            let Some(window_clip) = absolute_bounds.intersect(clip) else {
                return EventResult::ignored();
            };
            let close_activated = matches!(
                mouse,
                MouseEvent::Up {
                    button: MouseButton::Left,
                    position,
                } if self
                    .window
                    .close_pressed
                    && self
                        .window
                        .close_button_bounds(absolute_bounds)
                        .and_then(|bounds| bounds.intersect(window_clip))
                        .is_some_and(|bounds| bounds.contains(position))
            );
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            if close_activated {
                return EventResult::command(CM_CANCEL);
            }
            return result;
        }

        let result = self
            .window
            .route_mouse_event_to(target, mouse, parent_origin, clip);
        self.finalize_dialog_result(target, result)
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.window.hit_test(point, parent_origin, clip)
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        self.window.focus_target_at(point, parent_origin, clip)
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        self.window.first_focusable()
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        self.window.cancel_pointer_interaction(target)
    }

    fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        self.window
            .draw(surface, parent_origin, clip, surface_origin, focused);
    }

    fn text_cursor_position(
        &self,
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
        self.window
            .text_cursor_position(parent_origin, clip, focused)
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.window.find_button_by_role(role)
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.window.command_for(target)
    }

    fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.window.role_for(target)
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.window.first_invalid()
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.window.feedback_for(target)
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        self.window.help_ctx_for(target)
    }

    fn label_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.window.label_hotkey_target(key)
    }

    fn finalize_dialog_result(&mut self, source: WidgetId, result: EventResult) -> EventResult {
        let Some(command) = result.command_id() else {
            return result;
        };
        let record_history = result.should_record_history();

        if self.role_for(source) == Some(ButtonRole::Cancel) {
            let result = EventResult::command(command);
            return if record_history {
                result.with_record_history()
            } else {
                result
            };
        }

        // Dialog acceptance should be vetoable by validating child controls.
        // Returning a focus target instead of a command keeps the modal loop
        // alive and steers the user back to the field that needs attention.
        if let Some(invalid) = self.first_invalid() {
            let feedback = self
                .feedback_for(invalid)
                .unwrap_or_else(|| Feedback::error("Input is not valid.").with_source(invalid));
            return EventResult::handled()
                .with_focus(invalid)
                .with_feedback(FeedbackUpdate::Set(feedback));
        }

        let result = EventResult::command(command);
        if record_history {
            result.with_record_history()
        } else {
            result
        }
    }
}

/// A builder-style wrapper for FV status dialogs.
///
/// The Rust port uses this as a convenience constructor around `Dialog`
/// rather than as a separate retained-tree primitive. It still emits the
/// standard FV status commands on its buttons, so applications can keep a
/// command-oriented workflow.
#[derive(Debug, Clone)]
pub struct StatusDialog {
    dialog: Dialog,
}

impl StatusDialog {
    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        button_id_base: WidgetId,
        flags: u16,
    ) -> Self {
        let mut dialog = Dialog::new(id, title, bounds);
        Self::insert_standard_buttons(&mut dialog, button_id_base, flags);
        Self { dialog }
    }

    fn insert_standard_buttons(dialog: &mut Dialog, button_id_base: WidgetId, flags: u16) {
        let mut labels = Vec::new();
        if (flags & SD_CANCEL_BUTTON) != 0 {
            labels.push(("Cancel", CM_CANCEL, ButtonRole::Cancel));
        }
        if (flags & SD_PAUSE_BUTTON) != 0 {
            labels.push(("~P~ause", CM_STATUS_PAUSE, ButtonRole::Normal));
        }
        if (flags & SD_RESUME_BUTTON) != 0 {
            labels.push(("~R~esume", CM_STATUS_RESUME, ButtonRole::Normal));
        }
        if labels.is_empty() {
            return;
        }

        let width = dialog.bounds().size.width as i32;
        let y = dialog.bounds().size.height as i32 - 3;
        let count = labels.len() as i32;
        let mut gap = (width - (count * 10) - 2) / (count + 1);
        if gap < 2 {
            gap = 2;
        }
        let mut x = gap;
        for (index, (label, command, role)) in labels.into_iter().enumerate() {
            let id = WidgetId::new(button_id_base.0 + index as u64);
            let mut button = Button::new(id, Rect::new(x, y, 10, 2), label, command);
            if role == ButtonRole::Cancel {
                button = button.cancel();
            }
            dialog.push_child(button.into());
            x += 12 + gap;
        }
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.dialog.push_child(child);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }
}

impl From<StatusDialog> for WidgetNode {
    fn from(value: StatusDialog) -> Self {
        WidgetNode::Dialog(value.dialog)
    }
}

/// A convenience status dialog with an explanatory static text block.
///
/// This mirrors the Pascal split between `TStatusDlg` and
/// `TStatusMessageDlg`, while still building on the regular Rust `Dialog`
/// primitive underneath.
#[derive(Debug, Clone)]
pub struct StatusMessageDialog {
    dialog: StatusDialog,
}

impl StatusMessageDialog {
    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        button_id_base: WidgetId,
        flags: u16,
        message_id: WidgetId,
        message: impl Into<String>,
    ) -> Self {
        let dialog = StatusDialog::new(id, title, bounds, button_id_base, flags).with_child(
            StaticText::new(
                message_id,
                Rect::new(
                    2,
                    2,
                    bounds.size.width.saturating_sub(4),
                    bounds.size.height,
                ),
                message,
            )
            .into(),
        );
        Self { dialog }
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.dialog = self.dialog.with_child(child);
        self
    }
}

impl From<StatusMessageDialog> for WidgetNode {
    fn from(value: StatusMessageDialog) -> Self {
        value.dialog.into()
    }
}

impl WidgetNode {
    fn contains_clock_view(&self) -> bool {
        match self {
            Self::ClockView(_) => true,
            Self::Window(window) => window.children.iter().any(WidgetNode::contains_clock_view),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(WidgetNode::contains_clock_view),
            Self::Tab(tab) => tab
                .active_page_ref()
                .is_some_and(|page| page.children.iter().any(WidgetNode::contains_clock_view)),
            Self::FileDialog(_) => false,
            Self::ChDirDialog(_) => false,
            Self::Editor(_) | Self::FileEditor(_) | Self::EditWindow(_) => false,
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }

    fn contains_id(&self, id: WidgetId) -> bool {
        if self.id() == id {
            return true;
        }

        match self {
            Self::Window(window) => window.children.iter().any(|child| child.contains_id(id)),
            Self::Dialog(dialog) => dialog
                .window
                .children
                .iter()
                .any(|child| child.contains_id(id)),
            Self::Tab(tab) => tab.contains_id(id),
            Self::FileDialog(file_dialog) => file_dialog.contains_id(id),
            Self::ChDirDialog(ch_dir_dialog) => ch_dir_dialog.contains_id(id),
            Self::Editor(_) | Self::FileEditor(_) => false,
            Self::EditWindow(edit_window) => edit_window.contains_id(id),
            Self::Scroller(_)
            | Self::StaticText(_)
            | Self::FileInfoPane(_)
            | Self::StatusText(_)
            | Self::ClockView(_)
            | Self::Label(_)
            | Self::History(_)
            | Self::DropDown(_)
            | Self::ProgressBar(_)
            | Self::Gauge(_)
            | Self::PercentGauge(_)
            | Self::BarGauge(_)
            | Self::ArrowGauge(_)
            | Self::SpinnerGauge(_)
            | Self::InputLine(_)
            | Self::BrowseInputLine(_)
            | Self::ModalInputLine(_)
            | Self::ListBox(_)
            | Self::EditListBox(_)
            | Self::TreeView(_)
            | Self::CommandRadioButtons(_)
            | Self::CommandCheckBoxes(_)
            | Self::CommandIcon(_)
            | Self::RadioButtons(_)
            | Self::CheckBoxes(_)
            | Self::MultiCheckBoxes(_)
            | Self::BrowseButton(_)
            | Self::Button(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Color, Modifiers, ThemeMode};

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
                    CommandId::new(20),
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
        let mut input =
            InputLine::new(WidgetId::new(1), Rect::new(0, 0, 8, 1), 8).with_text("abcd");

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
    fn edit_list_box_alt_e_opens_and_enter_commits() {
        let mut list =
            EditListBox::new(WidgetId::new(1), Rect::new(0, 0, 12, 3), ["Alpha", "Beta"])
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
        let mut list =
            EditListBox::new(WidgetId::new(1), Rect::new(0, 0, 12, 3), ["Alpha", "Beta"])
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
            button.default_style.resolve().background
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
        let enter_position =
            Point::new(child_popup.bounds.left() + 2, child_popup.bounds.top() + 1);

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
                RadioButtons::new(WidgetId::new(3), Rect::new(2, 3, 14, 2), ["~O~ne", "~T~wo"])
                    .into(),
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
                    CommandId::new(20),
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
        assert_eq!(root.handle_event(&release), Some(CommandId::new(20)));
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
                    CommandId::new(20),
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
                    CommandId::new(20),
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
        assert_eq!(command, Some(CommandId::new(20)));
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
                    CommandId::new(20),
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
                    CommandId::new(20),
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
                    CommandId::new(20),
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
                    CommandId::new(20),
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
                    CommandId::new(20),
                )
                .cancel()
                .into(),
            );

        root.push_child(dialog.into());

        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, Some(CommandId::new(20)));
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
                    CommandId::new(20),
                )
                .cancel()
                .into(),
            );

        root.push_child(dialog.into());
        let command = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }));

        assert_eq!(command, Some(CommandId::new(20)));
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
        let source_path =
            std::env::temp_dir().join(format!("fvision_file_editor_source_{unique}.txt"));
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
        assert_eq!(editor_text(&root), "    alpha");
        assert_eq!(root.handle_event(&ctrl('z')), None);
        assert_eq!(editor_text(&root), "alpha");
        assert_eq!(root.handle_event(&ctrl('y')), None);
        assert_eq!(editor_text(&root), "    alpha");

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Modifiers::default(),
        }));
        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }));
        assert_eq!(editor_text(&root), "    alpha\n");
        assert_eq!(root.handle_event(&ctrl('z')), None);
        assert_eq!(editor_text(&root), "    alpha");
        assert_eq!(root.handle_event(&ctrl('y')), None);
        assert_eq!(editor_text(&root), "    alpha\n");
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
        let message_box = MessageBox::new(
            WidgetId::new(10),
            WidgetId::new(11),
            WidgetId::new(20),
            "Hello",
            MF_INFORMATION | MF_OK_BUTTON,
        );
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
        let input_box = InputBox::new(
            WidgetId::new(30),
            WidgetId::new(31),
            WidgetId::new(32),
            WidgetId::new(40),
            "Prompt",
            "~N~ame",
            16,
        )
        .with_text("ab");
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
    fn message_box_uses_normal_button_style_and_pascal_row_position() {
        let message_box = MessageBox::new(
            WidgetId::new(10),
            WidgetId::new(11),
            WidgetId::new(20),
            "Hello",
            MF_OK_CANCEL,
        );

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
        let input_box = InputBox::new(
            WidgetId::new(30),
            WidgetId::new(31),
            WidgetId::new(32),
            WidgetId::new(40),
            "Prompt",
            "~N~ame",
            16,
        );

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
                    assert!(!label.show_markers);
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
                    Button::new(WidgetId::new(2), Rect::new(2, 2, 8, 2), "~O~k", CM_OK)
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
        let file_dialog =
            FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 1);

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
        let file_dialog =
            FileDialog::new(WidgetId::new(100), "*", "Open", "~N~ame", FD_OPEN_BUTTON, 7);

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

        let mut file_dialog =
            FileDialog::new(WidgetId::new(1), "*", "Open", "~N~ame", FD_OK_BUTTON, 9);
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
                    .with_child(
                        InputLine::new(WidgetId::new(11), Rect::new(1, 1, 10, 1), 16).into(),
                    ),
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
                    .with_child(
                        InputLine::new(WidgetId::new(11), Rect::new(1, 1, 10, 1), 16).into(),
                    ),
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
                                    InputLine::new(WidgetId::new(11), Rect::new(1, 1, 8, 1), 8)
                                        .into(),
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
                StaticText::new(WidgetId::new(54), Rect::new(1, 1, 12, 1), "Passive content")
                    .into(),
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
}

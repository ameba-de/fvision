//! High-level widget building blocks.

use std::borrow::Cow;

use crate::core::{
    Cell, Color, CommandId, Event, KeyCode, KeyEvent, MouseButton, MouseEvent, Point, Rect, Style,
    Surface,
};

const SHADOW_OFFSET_X: i32 = 2;
const SHADOW_OFFSET_Y: i32 = 1;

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
                command, feedback, ..
            } => Self::Command {
                command,
                focus: Some(target),
                feedback,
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
            Self::Command { command, focus, .. } => Self::Command {
                command,
                focus,
                feedback: Some(feedback),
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameGlyphs {
    top_left: char,
    top_right: char,
    bottom_left: char,
    bottom_right: char,
    horizontal: char,
    vertical: char,
    close: char,
    zoom: char,
    grow: char,
}

impl FrameGlyphs {
    const ACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '×',
        zoom: '□',
        grow: '◢',
    };

    const INACTIVE: Self = Self {
        top_left: '┌',
        top_right: '┐',
        bottom_left: '└',
        bottom_right: '┘',
        horizontal: '─',
        vertical: '│',
        close: '·',
        zoom: '·',
        grow: '·',
    };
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

/// A small, portable validation hook for `InputLine`.
///
/// Function pointers keep the first validation API simple and cloneable while
/// we are still shaping the widget runtime. If we later need richer captured
/// validators, we can widen this boundary deliberately.
pub type InputValidator = fn(&str) -> ValidationResult;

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

/// A status-line item that advertises and triggers a command.
///
/// The display text is developer-defined so we can support a more faithful FV
/// text/mnemonic format later without first locking in a parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusItem {
    text: String,
    key: KeyEvent,
    command: CommandId,
}

impl StatusItem {
    #[must_use]
    pub fn new(text: impl Into<String>, key: KeyEvent, command: CommandId) -> Self {
        Self {
            text: text.into(),
            key,
            command,
        }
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
    normal_style: Style,
    selected_style: Style,
    feedback_error_style: Style,
    separator_style: Style,
    pressed_index: Option<usize>,
}

impl StatusLine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            defs: Vec::new(),
            hint_provider: None,
            normal_style: Style::new(Color::Indexed(0), Color::Indexed(7)),
            selected_style: Style::new(Color::Indexed(15), Color::Indexed(4)).with_bold(true),
            feedback_error_style: Style::new(Color::Indexed(15), Color::Indexed(1)).with_bold(true),
            separator_style: Style::new(Color::Indexed(0), Color::Indexed(7)),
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

    fn active_items(&self, help_ctx: HelpContext) -> &[StatusItem] {
        self.defs
            .iter()
            .find(|def| def.matches(help_ctx))
            .map(|def| def.items.as_slice())
            .unwrap_or(&[])
    }

    fn hint_text(&self, help_ctx: HelpContext, feedback: Option<&Feedback>) -> Option<Cow<'static, str>> {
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
    ) {
        if bounds.size.height == 0 {
            return;
        }

        let items = self.active_items(help_ctx);
        let hint = self.hint_text(help_ctx, feedback);
        let base_style = if feedback.is_some() {
            self.feedback_error_style
        } else {
            self.normal_style
        };
        let row_y = bounds.top();

        for x in bounds.left()..bounds.right() {
            let _ = surface.write_cell(
                Point::new(x, row_y),
                Cell::new(" ", base_style),
                surface_origin,
                bounds,
            );
        }

        let mut x = bounds.left();
        for (index, item) in items.iter().enumerate() {
            let style = if self.pressed_index == Some(index) {
                self.selected_style
            } else {
                self.normal_style
            };
            let text = format!(" {} ", item.text);
            surface.write_text(Point::new(x, row_y), &text, style, surface_origin, bounds);
            x += text.chars().count() as i32;
        }

        if let Some(hint) = hint {
            if x < bounds.right() {
                let separator = " | ";
                surface.write_text(
                    Point::new(x, row_y),
                    separator,
                    self.separator_style,
                    surface_origin,
                    bounds,
                );
                x += separator.chars().count() as i32;
            }

            if x < bounds.right() {
                let hint_style = if feedback.is_some() {
                    self.feedback_error_style
                } else {
                    self.normal_style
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

    fn handle_key_event(&self, key: KeyEvent, help_ctx: HelpContext) -> EventResult {
        self.active_items(help_ctx)
            .iter()
            .find(|item| item.key == key)
            .map(|item| EventResult::command(item.command))
            .unwrap_or_else(EventResult::ignored)
    }

    fn handle_mouse_event(
        &mut self,
        mouse: MouseEvent,
        bounds: Rect,
        help_ctx: HelpContext,
    ) -> EventResult {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.pressed_index = self.item_index_at(position, bounds, help_ctx);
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

                self.pressed_index = self.item_index_at(position, bounds, help_ctx);
                EventResult::handled()
            }
            MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                let released = self.item_index_at(position, bounds, help_ctx);
                let pressed = self.pressed_index.take();
                if let Some(index) = pressed.filter(|index| Some(*index) == released) {
                    if let Some(item) = self.active_items(help_ctx).get(index) {
                        return EventResult::command(item.command);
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

    fn item_index_at(&self, position: Point, bounds: Rect, help_ctx: HelpContext) -> Option<usize> {
        if !bounds.contains(position) {
            return None;
        }

        let mut x = bounds.left();
        for (index, item) in self.active_items(help_ctx).iter().enumerate() {
            let width = format!(" {} ", item.text).chars().count() as i32;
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

/// The current retained widget tree.
///
/// This starts as an enum because it keeps the first rendering path simple
/// while we are still learning what abstraction the runtime really wants.
#[derive(Debug, Clone)]
pub enum WidgetNode {
    Window(Window),
    Dialog(Dialog),
    Label(Label),
    InputLine(InputLine),
    Button(Button),
}

impl WidgetNode {
    #[must_use]
    pub const fn id(&self) -> WidgetId {
        match self {
            Self::Window(window) => window.id(),
            Self::Dialog(dialog) => dialog.id(),
            Self::Label(label) => label.id(),
            Self::InputLine(input_line) => input_line.id(),
            Self::Button(button) => button.id(),
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        match self {
            Self::Window(window) => window.bounds(),
            Self::Dialog(dialog) => dialog.bounds(),
            Self::Label(label) => label.bounds(),
            Self::InputLine(input_line) => input_line.bounds(),
            Self::Button(button) => button.bounds(),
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
            Self::Label(label) => label.draw(surface, parent_origin, clip, surface_origin),
            Self::InputLine(input_line) => {
                input_line.draw(surface, parent_origin, clip, surface_origin, focused);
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
            Self::Label(_) => {}
            Self::InputLine(input_line) => ids.push(input_line.id()),
            Self::Button(button) => ids.push(button.id()),
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        match self {
            Self::Window(window) => window.route_event_to(target, event),
            Self::Dialog(dialog) => dialog.route_event_to(target, event),
            Self::Label(_) => EventResult::ignored(),
            Self::InputLine(input_line) => input_line.route_event_to(target, event),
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
            Self::Window(window) => {
                window.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Dialog(dialog) => {
                dialog.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Label(_) => EventResult::ignored(),
            Self::InputLine(input_line) => {
                input_line.route_mouse_event_to(target, mouse, parent_origin, clip)
            }
            Self::Button(button) => button.route_event_to(target, &Event::Mouse(mouse)),
        }
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.hit_test(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.hit_test(point, parent_origin, clip),
            Self::Label(label) => label.hit_test(point, parent_origin, clip),
            Self::InputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    fn focus_target_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.focus_target_at(point, parent_origin, clip),
            Self::Dialog(dialog) => dialog.focus_target_at(point, parent_origin, clip),
            Self::Label(_) => None,
            Self::InputLine(input_line) => input_line.hit_test(point, parent_origin, clip),
            Self::Button(button) => button.hit_test(point, parent_origin, clip),
        }
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        match self {
            Self::Window(window) => window.cancel_pointer_interaction(target),
            Self::Dialog(dialog) => dialog.cancel_pointer_interaction(target),
            Self::Label(_) => false,
            Self::InputLine(_) => false,
            Self::Button(button) => button.cancel_pointer_interaction(target),
        }
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_focusable(),
            Self::Dialog(dialog) => dialog.first_focusable(),
            Self::Label(_) => None,
            Self::InputLine(input_line) => Some(input_line.id()),
            Self::Button(button) => Some(button.id()),
        }
    }

    fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.find_button_by_role(role),
            Self::Dialog(dialog) => dialog.find_button_by_role(role),
            Self::Label(_) | Self::InputLine(_) => None,
            Self::Button(button) => (button.role() == role).then_some(button.id()),
        }
    }

    fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        match self {
            Self::Window(window) => window.command_for(target),
            Self::Dialog(dialog) => dialog.command_for(target),
            Self::Label(_) | Self::InputLine(_) => None,
            Self::Button(button) => (button.id() == target).then_some(button.command()),
        }
    }

    fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        match self {
            Self::Window(window) => window.role_for(target),
            Self::Dialog(dialog) => dialog.role_for(target),
            Self::Label(_) | Self::InputLine(_) => None,
            Self::Button(button) => (button.id() == target).then_some(button.role()),
        }
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        match self {
            Self::Window(window) => window.first_invalid(),
            Self::Dialog(dialog) => dialog.first_invalid(),
            Self::Label(_) | Self::Button(_) => None,
            Self::InputLine(input_line) => input_line.first_invalid(),
        }
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        match self {
            Self::Window(window) => window.feedback_for(target),
            Self::Dialog(dialog) => dialog.feedback_for(target),
            Self::Label(_) | Self::Button(_) => None,
            Self::InputLine(input_line) => input_line.feedback_for(target),
        }
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        match self {
            Self::Window(window) => window.help_ctx_for(target),
            Self::Dialog(dialog) => dialog.help_ctx_for(target),
            Self::Label(label) => (label.id() == target).then_some(label.help_ctx()),
            Self::InputLine(input_line) => (input_line.id() == target).then_some(input_line.help_ctx()),
            Self::Button(button) => (button.id() == target).then_some(button.help_ctx()),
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

impl From<Label> for WidgetNode {
    fn from(value: Label) -> Self {
        Self::Label(value)
    }
}

impl From<InputLine> for WidgetNode {
    fn from(value: InputLine) -> Self {
        Self::InputLine(value)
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
    children: Vec<WidgetNode>,
    background: Cell,
    focused: Option<WidgetId>,
    pointer_capture: Option<WidgetId>,
    feedback: Option<Feedback>,
    status_line: Option<StatusLine>,
}

impl Root {
    #[must_use]
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            children: Vec::new(),
            background: Cell::default(),
            focused: None,
            pointer_capture: None,
            feedback: None,
            status_line: None,
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
        self.ensure_focus();
    }

    pub fn set_status_line(&mut self, status_line: StatusLine) {
        self.status_line = Some(status_line);
    }

    #[must_use]
    pub fn status_line(&self) -> Option<&StatusLine> {
        self.status_line.as_ref()
    }

    #[must_use]
    pub const fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    #[must_use]
    pub fn feedback(&self) -> Option<&Feedback> {
        self.feedback.as_ref()
    }

    /// Routes an event through the retained tree.
    ///
    /// Keyboard events still default to the focused widget, but pointer events
    /// now use hit-testing so the tree can evolve toward real Turbo Vision
    /// style dispatch instead of a focus-only shortcut.
    pub fn handle_event(&mut self, event: &Event) -> Option<CommandId> {
        self.ensure_focus();

        if let Event::Mouse(mouse) = event {
            if self
                .status_line
                .as_ref()
                .is_some_and(|_| self.status_line_bounds().contains(Self::mouse_position(*mouse)))
            {
                return self.handle_status_line_event(event);
            }
            return self.handle_mouse_event(*mouse);
        }

        if let Some(command) = self.handle_status_line_event(event) {
            return Some(command);
        }

        if let Some(focused) = self.focused {
            let focused_result = self.route_event_to(focused, event);
            if focused_result.is_handled() {
                return self.apply_event_result(focused_result);
            }
        }

        if self.handle_focus_navigation(event) {
            return None;
        }

        None
    }

    #[must_use]
    pub fn render(&self) -> Surface {
        let mut surface = Surface::new(self.bounds.size);
        self.render_into(&mut surface);
        surface
    }

    pub fn render_into(&self, surface: &mut Surface) {
        surface.clear(self.background.clone());
        let content_bounds = self.content_bounds();

        for child in &self.children {
            child.draw(
                surface,
                self.bounds.origin,
                content_bounds,
                self.bounds.origin,
                self.focused,
            );
        }

        if let Some(status_line) = &self.status_line {
            status_line.draw(
                surface,
                self.status_line_bounds(),
                self.bounds.origin,
                self.current_help_ctx(),
                self.feedback.as_ref(),
            );
        }
    }

    fn ensure_focus(&mut self) {
        let ids = self.focusable_ids();

        if ids.is_empty() {
            self.focused = None;
            return;
        }

        if self.focused.is_none_or(|focused| !ids.contains(&focused)) {
            self.focused = ids.first().copied();
        }
    }

    fn focusable_ids(&self) -> Vec<WidgetId> {
        let mut ids = Vec::new();
        for child in &self.children {
            child.collect_focusable_ids(&mut ids);
        }
        ids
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
            // Global arrow focus movement is a pragmatic early approximation
            // for interactive testing. More widget-specific navigation can be
            // layered on later without discarding these decoded keys.
            KeyCode::Right | KeyCode::Down => {
                self.move_focus(1);
                true
            }
            KeyCode::Left | KeyCode::Up => {
                self.move_focus(-1);
                true
            }
            KeyCode::Home => {
                self.focus_first();
                true
            }
            KeyCode::End => {
                self.focus_last();
                true
            }
            _ => false,
        }
    }

    fn move_focus(&mut self, direction: i32) {
        let ids = self.focusable_ids();
        if ids.is_empty() {
            self.focused = None;
            return;
        }

        let current_index = self
            .focused
            .and_then(|focused| ids.iter().position(|id| *id == focused))
            .unwrap_or(0) as i32;

        let next_index = (current_index + direction).rem_euclid(ids.len() as i32) as usize;
        self.focused = Some(ids[next_index]);
    }

    fn focus_first(&mut self) {
        self.focused = self.focusable_ids().first().copied();
    }

    fn focus_last(&mut self) {
        self.focused = self.focusable_ids().last().copied();
    }

    fn handle_mouse_event(&mut self, mouse: MouseEvent) -> Option<CommandId> {
        match mouse {
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            } => {
                self.cancel_pointer_interaction();

                if let Some(focus_target) = self.resolve_focus_target(position) {
                    self.focused = Some(focus_target);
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
            MouseEvent::ScrollUp { .. }
            | MouseEvent::ScrollDown { .. }
            | MouseEvent::Down { .. }
            | MouseEvent::Up { .. } => None,
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        for child in &mut self.children {
            let result = child.route_event_to(target, event);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
    }

    fn route_mouse_event_to(&mut self, target: WidgetId, mouse: MouseEvent) -> EventResult {
        let content_bounds = self.content_bounds();
        for child in &mut self.children {
            let result = child.route_mouse_event_to(target, mouse, self.bounds.origin, content_bounds);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
    }

    fn apply_event_result(&mut self, result: EventResult) -> Option<CommandId> {
        if let Some(focus_target) = result.focus() {
            self.focused = Some(focus_target);
        }

        if let Some(feedback) = result.feedback() {
            self.apply_feedback_update(feedback.clone());
        }

        result.command_id()
    }

    fn apply_feedback_update(&mut self, update: FeedbackUpdate) {
        match update {
            FeedbackUpdate::Set(feedback) => self.feedback = Some(feedback),
            FeedbackUpdate::ClearFrom(source) => {
                if self.feedback.as_ref().is_some_and(|feedback| feedback.source() == Some(source)) {
                    self.feedback = None;
                }
            }
        }
    }

    fn content_bounds(&self) -> Rect {
        if self.status_line.is_some() && self.bounds.size.height > 0 {
            Rect::new(
                self.bounds.left(),
                self.bounds.top(),
                self.bounds.size.width,
                self.bounds.size.height - 1,
            )
        } else {
            self.bounds
        }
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
        let Some(status_line) = self.status_line.as_mut() else {
            return None;
        };

        let result = match event {
            Event::Key(key) => status_line.handle_key_event(*key, help_ctx),
            Event::Mouse(mouse) => status_line.handle_mouse_event(*mouse, bounds, help_ctx),
            _ => EventResult::ignored(),
        };

        if result.is_handled() {
            return self.apply_event_result(result);
        }

        None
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

    fn hit_test(&self, point: Point) -> Option<WidgetId> {
        self.children
            .iter()
            .rev()
            .find_map(|child| child.hit_test(point, self.bounds.origin, self.content_bounds()))
    }

    fn resolve_focus_target(&self, point: Point) -> Option<WidgetId> {
        self.children
            .iter()
            .rev()
            .find_map(|child| child.focus_target_at(point, self.bounds.origin, self.content_bounds()))
    }

    fn cancel_pointer_interaction(&mut self) {
        if let Some(target) = self.pointer_capture.take() {
            self.cancel_pointer_interaction_for(target);
        }
    }

    fn cancel_pointer_interaction_for(&mut self, target: WidgetId) {
        for child in &mut self.children {
            if child.cancel_pointer_interaction(target) {
                return;
            }
        }
    }
}

/// A simple static text widget.
///
/// Labels use bounds relative to their parent content area, not the global
/// screen. That keeps coordinate translation local to the retained tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    id: WidgetId,
    bounds: Rect,
    help_ctx: HelpContext,
    text: String,
    style: Style,
}

impl Label {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            text: text.into(),
            style: Style::new(Color::Default, Color::Default),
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
    pub const fn with_style(mut self, style: Style) -> Self {
        self.style = style;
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

    fn draw(&self, surface: &mut Surface, parent_origin: Point, clip: Rect, surface_origin: Point) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };

        surface.write_text(
            absolute_bounds.origin,
            &self.text,
            self.style,
            surface_origin,
            clipped_bounds,
        );
    }

    fn hit_test(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let hit_bounds = absolute_bounds.intersect(clip)?;

        hit_bounds.contains(point).then_some(self.id)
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
    text: String,
    cursor: usize,
    selection_anchor: Option<usize>,
    validator: Option<InputValidator>,
    validation_message: Option<Cow<'static, str>>,
    style: Style,
    focused_style: Style,
    invalid_style: Style,
    selection_style: Style,
    cursor_style: Style,
}

impl InputLine {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, max_len: usize) -> Self {
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            max_len,
            text: String::new(),
            cursor: 0,
            selection_anchor: None,
            validator: None,
            validation_message: None,
            style: Style::new(Color::Indexed(0), Color::Indexed(7)),
            focused_style: Style::new(Color::Indexed(0), Color::Indexed(7)),
            invalid_style: Style::new(Color::Indexed(15), Color::Indexed(1)).with_bold(true),
            selection_style: Style::new(Color::Indexed(15), Color::Indexed(4)),
            cursor_style: Style::new(Color::Indexed(0), Color::Indexed(7)).with_reverse(true),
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

    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self.clamp_state();
        let _ = self.revalidate();
        self
    }

    #[must_use]
    pub fn with_validator(mut self, validator: InputValidator) -> Self {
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
        let base_style = if !self.is_valid() {
            self.invalid_style
        } else if focused == Some(self.id) {
            self.focused_style
        } else {
            self.style
        };
        let selection = self.selection_range();

        // The first input-line version keeps the whole string visible and
        // relies on callers to choose a sensible max length for the field.
        let visible: Vec<char> = self.text.chars().take(width).collect();
        for offset in 0..width {
            let position = absolute_bounds.origin.offset(offset as i32, 0);
            let symbol = visible.get(offset).copied().unwrap_or(' ');
            let mut style = if selection.is_some_and(|(start, end)| (start..end).contains(&offset))
            {
                self.selection_style
            } else {
                base_style
            };

            if focused == Some(self.id) && offset == self.cursor.min(width.saturating_sub(1)) {
                style = if selection.is_some_and(|(start, end)| (start..end).contains(&offset)) {
                    style.with_underline(true)
                } else {
                    self.cursor_style
                };
            }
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

        let selection_feedback = self.delete_selection();
        if self.char_len() >= self.max_len {
            return selection_feedback;
        }

        let mut chars: Vec<char> = self.text.chars().collect();
        chars.insert(self.cursor, ch);
        self.cursor += 1;
        self.text = chars.into_iter().collect();
        self.selection_anchor = None;
        self.validation_feedback_update()
    }

    fn backspace(&mut self) -> Option<FeedbackUpdate> {
        if let Some(feedback) = self.delete_selection() {
            return Some(feedback);
        }

        if self.cursor == 0 {
            return None;
        }

        let mut chars: Vec<char> = self.text.chars().collect();
        self.cursor -= 1;
        chars.remove(self.cursor);
        self.text = chars.into_iter().collect();
        self.selection_anchor = None;
        self.validation_feedback_update()
    }

    fn delete(&mut self) -> Option<FeedbackUpdate> {
        if let Some(feedback) = self.delete_selection() {
            return Some(feedback);
        }

        let mut chars: Vec<char> = self.text.chars().collect();
        if self.cursor >= chars.len() {
            return None;
        }

        chars.remove(self.cursor);
        self.text = chars.into_iter().collect();
        self.selection_anchor = None;
        self.validation_feedback_update()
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
        let relative_x = (position.x - absolute_bounds.left()).clamp(0, absolute_bounds.size.width as i32);
        (relative_x as usize).min(self.char_len())
    }

    fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.selection_anchor?;
        if anchor == self.cursor {
            return None;
        }

        Some((anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    fn delete_selection(&mut self) -> Option<FeedbackUpdate> {
        let Some((start, end)) = self.selection_range() else {
            return None;
        };

        let mut chars: Vec<char> = self.text.chars().collect();
        chars.drain(start..end);
        self.text = chars.into_iter().collect();
        self.cursor = start;
        self.selection_anchor = None;
        self.validation_feedback_update()
    }

    fn revalidate(&mut self) -> bool {
        let Some(validator) = self.validator else {
            self.validation_message = None;
            return true;
        };

        match validator(&self.text) {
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

        self.validation_message.clone().map(|message| {
            FeedbackUpdate::Set(Feedback::error(message).with_source(self.id))
        })
    }

    fn result_with_validation_feedback(&self, feedback: Option<FeedbackUpdate>) -> EventResult {
        let result = EventResult::handled();
        match feedback {
            Some(feedback) => result.with_feedback(feedback),
            None => result,
        }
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
    style: Style,
    focused_style: Style,
    pressed_style: Style,
    pressed: bool,
}

impl Button {
    #[must_use]
    pub fn new(id: WidgetId, bounds: Rect, label: impl Into<String>, command: CommandId) -> Self {
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            label: label.into(),
            command,
            role: ButtonRole::Normal,
            style: Style::new(Color::Default, Color::Default),
            focused_style: Style::new(Color::Default, Color::Default).with_reverse(true),
            pressed_style: Style::new(Color::Default, Color::Default)
                .with_reverse(true)
                .with_bold(true),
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
    pub const fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    #[must_use]
    pub const fn with_focused_style(mut self, style: Style) -> Self {
        self.focused_style = style;
        self
    }

    #[must_use]
    pub const fn with_pressed_style(mut self, style: Style) -> Self {
        self.pressed_style = style;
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

        let style = if self.pressed {
            self.pressed_style
        } else if focused == Some(self.id) {
            self.focused_style
        } else if self.role == ButtonRole::Default {
            self.style.with_bold(true)
        } else {
            self.style
        };

        let content = format!("[{}]", self.label);
        surface.write_text(
            absolute_bounds.origin,
            &content,
            style,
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
                    EventResult::command(self.command)
                } else {
                    EventResult::handled()
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                ..
            }) => EventResult::command(self.command),
            _ => EventResult::ignored(),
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

/// A top-level framed region that can host other widgets.
///
/// This is the Rust starting point for the `TWindow` family in Free Vision.
#[derive(Debug, Clone)]
pub struct Window {
    id: WidgetId,
    title: String,
    bounds: Rect,
    help_ctx: HelpContext,
    active_frame_style: Style,
    inactive_frame_style: Style,
    active_title_style: Style,
    inactive_title_style: Style,
    active_content_style: Style,
    inactive_content_style: Style,
    shadow_style: Style,
    has_shadow: bool,
    show_close: bool,
    show_zoom: bool,
    show_grow: bool,
    children: Vec<WidgetNode>,
}

impl Window {
    #[must_use]
    pub fn new(id: WidgetId, title: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            title: title.into(),
            bounds,
            help_ctx: HC_NO_CONTEXT,
            active_frame_style: Style::new(Color::Indexed(15), Color::Indexed(4)),
            inactive_frame_style: Style::new(Color::Indexed(7), Color::Indexed(0)),
            active_title_style: Style::new(Color::Indexed(15), Color::Indexed(4)).with_bold(true),
            inactive_title_style: Style::new(Color::Indexed(7), Color::Indexed(0)),
            active_content_style: Style::new(Color::Indexed(15), Color::Indexed(1)),
            inactive_content_style: Style::new(Color::Indexed(7), Color::Indexed(0)),
            shadow_style: Style::new(Color::Default, Color::Indexed(8)),
            has_shadow: true,
            show_close: true,
            show_zoom: true,
            show_grow: true,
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

    pub fn push_child(&mut self, child: WidgetNode) {
        self.children.push(child);
    }

    #[must_use]
    pub fn with_child(mut self, child: WidgetNode) -> Self {
        self.push_child(child);
        self
    }

    #[must_use]
    pub const fn with_shadow(mut self, has_shadow: bool) -> Self {
        self.has_shadow = has_shadow;
        self
    }

    #[must_use]
    pub const fn with_active_frame_style(mut self, style: Style) -> Self {
        self.active_frame_style = style;
        self
    }

    #[must_use]
    pub const fn with_inactive_frame_style(mut self, style: Style) -> Self {
        self.inactive_frame_style = style;
        self
    }

    #[must_use]
    pub const fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        for child in &self.children {
            child.collect_focusable_ids(ids);
        }
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        for child in &mut self.children {
            let result = child.route_event_to(target, event);
            if result.is_handled() {
                return result;
            }
        }

        EventResult::ignored()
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
        self.children.iter().find_map(WidgetNode::first_focusable)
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
        self.children.iter().find_map(|child| child.role_for(target))
    }

    fn first_invalid(&mut self) -> Option<WidgetId> {
        self.children.iter_mut().find_map(WidgetNode::first_invalid)
    }

    fn feedback_for(&self, target: WidgetId) -> Option<Feedback> {
        self.children.iter().find_map(|child| child.feedback_for(target))
    }

    fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        if self.id == target {
            return Some(self.help_ctx);
        }

        let child_ctx = self.children.iter().find_map(|child| child.help_ctx_for(target))?;
        if child_ctx == HC_NO_CONTEXT {
            Some(self.help_ctx)
        } else {
            Some(child_ctx)
        }
    }

    fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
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

        let is_active = self.contains_focus(focused);
        let frame_style = if is_active {
            self.active_frame_style
        } else {
            self.inactive_frame_style
        };
        let title_style = if is_active {
            self.active_title_style
        } else {
            self.inactive_title_style
        };
        let content_style = if is_active {
            self.active_content_style
        } else {
            self.inactive_content_style
        };
        let glyphs = if is_active {
            FrameGlyphs::ACTIVE
        } else {
            FrameGlyphs::INACTIVE
        };

        if self.has_shadow {
            self.draw_shadow(surface, absolute_bounds, clip, surface_origin);
        }
        self.draw_frame(
            surface,
            absolute_bounds,
            window_clip,
            surface_origin,
            frame_style,
            title_style,
            glyphs,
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

        self.children.iter().any(|child| child.contains_id(focused))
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
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", self.shadow_style),
                    surface_origin,
                    clip,
                );
            }
        }

        let horizontal_shadow_y = bounds.bottom();
        for y in horizontal_shadow_y..(horizontal_shadow_y + SHADOW_OFFSET_Y) {
            for x in (bounds.left() + SHADOW_OFFSET_X)..(bounds.right() + SHADOW_OFFSET_X) {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", self.shadow_style),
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
        title_style: Style,
        glyphs: FrameGlyphs,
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

        self.draw_border_controls(surface, bounds, clip, surface_origin, frame_style, glyphs);
        self.draw_title(surface, bounds, clip, surface_origin, title_style);

        if self.show_grow {
            // Keep a visual grow marker in the bottom-right corner. Turbo
            // Vision exposes resize affordances inside the frame itself rather
            // than as a separate widget.
            let _ = surface.write_cell(
                Point::new(right - 1, bottom),
                Cell::new(glyphs.grow.to_string(), frame_style),
                surface_origin,
                clip,
            );
        }
    }

    fn draw_border_controls(
        &self,
        surface: &mut Surface,
        bounds: Rect,
        clip: Rect,
        surface_origin: Point,
        style: Style,
        glyphs: FrameGlyphs,
    ) {
        if self.show_close {
            let close = format!("[{}]", glyphs.close);
            surface.write_text(
                Point::new(bounds.left() + 2, bounds.top()),
                &close,
                style,
                surface_origin,
                clip,
            );
        }

        if self.show_zoom {
            let zoom = format!("[{}]", glyphs.zoom);
            let zoom_x = bounds.right() - 5;
            surface.write_text(
                Point::new(zoom_x, bounds.top()),
                &zoom,
                style,
                surface_origin,
                clip,
            );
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
        let reserved = 10;
        let available = bounds.size.width.saturating_sub(reserved) as usize;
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
        window.active_frame_style = Style::new(Color::Indexed(0), Color::Indexed(7));
        window.inactive_frame_style = Style::new(Color::Indexed(8), Color::Indexed(7));
        window.active_title_style =
            Style::new(Color::Indexed(0), Color::Indexed(7)).with_bold(true);
        window.inactive_title_style = Style::new(Color::Indexed(8), Color::Indexed(7));
        window.active_content_style = Style::new(Color::Indexed(0), Color::Indexed(7));
        window.inactive_content_style = Style::new(Color::Indexed(8), Color::Indexed(7));
        window.shadow_style = Style::new(Color::Default, Color::Indexed(8));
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

    fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        self.window.collect_focusable_ids(ids);
    }

    fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.window.contains_id(target) && self.id() != target {
            return EventResult::ignored();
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

    fn finalize_dialog_result(&mut self, source: WidgetId, result: EventResult) -> EventResult {
        let Some(command) = result.command_id() else {
            return result;
        };

        if self.role_for(source) == Some(ButtonRole::Cancel) {
            return EventResult::command(command);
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

        EventResult::command(command)
    }
}

impl WidgetNode {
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
            Self::Label(_) | Self::InputLine(_) | Self::Button(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Modifiers;

    fn require_non_empty(value: &str) -> ValidationResult {
        if value.trim().is_empty() {
            ValidationResult::Invalid("required".into())
        } else {
            ValidationResult::Valid
        }
    }

    fn test_hint(help_ctx: HelpContext) -> Option<Cow<'static, str>> {
        match help_ctx {
            10 => Some("Input hint".into()),
            20 => Some("Button hint".into()),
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

        assert_eq!(surface.get(1, 1).unwrap().symbol, "┌");
        assert_eq!(surface.get(12, 1).unwrap().symbol, "┐");
        assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
        assert_eq!(surface.get(4, 1).unwrap().symbol, "·");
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
        assert_eq!(surface.get(7, 2).unwrap().symbol, "│");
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
            Color::Indexed(0)
        );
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
        assert_eq!(surface.get(5, 3).unwrap().symbol, "c");
        assert!(surface.get(5, 3).unwrap().style.reverse);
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
        assert_eq!(surface.get(4, 3).unwrap().symbol, "b");
        assert_eq!(surface.get(5, 3).unwrap().symbol, "c");
        assert_eq!(
            surface.get(5, 3).unwrap().style.background,
            Color::Indexed(4)
        );
        assert_eq!(
            surface.get(6, 3).unwrap().style.background,
            Color::Indexed(4)
        );
        assert!(surface.get(5, 3).unwrap().style.underline);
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
    fn invalid_input_line_uses_invalid_style() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 14, 5)).with_child(
            InputLine::new(WidgetId::new(2), Rect::new(1, 1, 6, 1), 6)
                .with_validator(require_non_empty)
                .into(),
        );

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(4, 3).unwrap().style.background, Color::Indexed(1));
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
        assert_eq!(surface.get(5, 3).unwrap().symbol, "c");
        assert!(surface.get(5, 3).unwrap().style.reverse);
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
        assert_eq!(surface.get(4, 3).unwrap().symbol, "b");
        assert_eq!(surface.get(5, 3).unwrap().symbol, "c");
        assert_eq!(
            surface.get(4, 3).unwrap().style.background,
            Color::Indexed(4)
        );
        assert_eq!(
            surface.get(5, 3).unwrap().style.background,
            Color::Indexed(4)
        );
        assert_eq!(surface.get(6, 3).unwrap().symbol, "d");
        assert!(surface.get(6, 3).unwrap().style.reverse);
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

        assert_eq!(surface.get(3, 3).unwrap().symbol, "a");
        assert!(surface.get(3, 3).unwrap().style.reverse);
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

        assert_eq!(surface.get(3, 3).unwrap().symbol, "[");
        assert!(surface.get(3, 3).unwrap().style.reverse);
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
        assert_eq!(surface.get(10, 5).unwrap().symbol, "|");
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
    fn window_shadow_affects_cells_outside_window_bounds() {
        let mut root = Root::new(Rect::new(0, 0, 20, 8));
        let window = Window::new(WidgetId::new(1), "Main", Rect::new(1, 1, 10, 4));

        root.push_child(window.into());
        let surface = root.render();

        assert_eq!(surface.get(11, 2).unwrap().symbol, " ");
        assert_eq!(
            surface.get(11, 2).unwrap().style.background,
            Color::Indexed(8)
        );
        assert_eq!(surface.get(3, 5).unwrap().symbol, " ");
        assert_eq!(
            surface.get(3, 5).unwrap().style.background,
            Color::Indexed(8)
        );
    }

    #[test]
    fn arrow_keys_and_home_end_move_focus() {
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
            code: KeyCode::Right,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::Home,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(2)));

        let _ = root.handle_event(&Event::Key(KeyEvent {
            code: KeyCode::End,
            modifiers: Default::default(),
        }));
        assert_eq!(root.focused(), Some(WidgetId::new(3)));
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
            code: KeyCode::End,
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
        assert_eq!(surface.get(1, 9).unwrap().symbol, "|");
        assert_eq!(surface.get(3, 9).unwrap().symbol, "E");
        assert_eq!(surface.get(3, 9).unwrap().style.background, Color::Indexed(1));
        assert!(surface.get(3, 9).unwrap().style.bold);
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
        let surface = root.render();

        assert_eq!(surface.get(3, 1).unwrap().symbol, "[");
        assert_eq!(surface.get(4, 1).unwrap().symbol, "×");
        assert_ne!(surface.get(12, 1).unwrap().symbol, "□");
        assert_ne!(surface.get(15, 5).unwrap().symbol, "◢");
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
            Color::Indexed(7)
        );
    }
}

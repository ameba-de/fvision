//! Unicode special-character and emoji picker dialog.

use std::sync::OnceLock;

use crate::core::{
    AxisSizePolicy, AxisSizeTarget, Cell, CommandId, ControlThemeContext, ControlThemeSet, Event,
    KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Style,
    Surface, Theme,
};

use super::{
    Button, ButtonRole, Feedback, HelpContext, ListBox, NO_HELP_CONTEXT, Tab, TabPage,
    TabRenderMode, WidgetId, Window,
    buttons::{draw_button_group, set_button_label},
    events::EventResult,
    scrollbar::{StandardScrollBar, StandardScrollBarOptions},
    text::text_mnemonic,
};

const EMOJI_GRID_COMPACT_CELL_WIDTH: usize = 2;
const EMOJI_GRID_WIDE_CELL_WIDTH: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SpecialCharEntry {
    pub(super) text: String,
    pub(super) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SpecialCharGroup {
    pub(super) name: String,
    pub(super) entries: Vec<SpecialCharEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpecialCharBlockSpec {
    unicode_name: &'static str,
    display_name: &'static str,
    allowed_categories: &'static [char],
}

const SPECIAL_CHAR_BLOCKS: &[SpecialCharBlockSpec] = &[
    SpecialCharBlockSpec {
        unicode_name: "General Punctuation",
        display_name: "Punctuation",
        allowed_categories: &['P', 'S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Arrows",
        display_name: "Arrows",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Box Drawing",
        display_name: "Box Drawing",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Block Elements",
        display_name: "Block Elements",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Mathematical Operators",
        display_name: "Math",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Currency Symbols",
        display_name: "Currency",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Latin-1 Supplement",
        display_name: "Latin-1 Letters",
        allowed_categories: &['L'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Latin Extended-A",
        display_name: "Latin Extended-A",
        allowed_categories: &['L'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Geometric Shapes",
        display_name: "Geometric Shapes",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Miscellaneous Symbols",
        display_name: "Symbols",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Dingbats",
        display_name: "Dingbats",
        allowed_categories: &['S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Letterlike Symbols",
        display_name: "Letterlike Symbols",
        allowed_categories: &['L', 'S'],
    },
    SpecialCharBlockSpec {
        unicode_name: "Miscellaneous Technical",
        display_name: "Technical",
        allowed_categories: &['S'],
    },
];

pub(super) fn official_special_char_groups() -> &'static [SpecialCharGroup] {
    static GROUPS: OnceLock<Vec<SpecialCharGroup>> = OnceLock::new();
    GROUPS
        .get_or_init(parse_official_special_char_groups)
        .as_slice()
}

fn parse_official_special_char_groups() -> Vec<SpecialCharGroup> {
    const UNICODE_DATA: &str = include_str!("../../data/unicode/UnicodeData.txt");
    const BLOCKS: &str = include_str!("../../data/unicode/Blocks.txt");

    let mut ranges = Vec::new();
    for line in BLOCKS.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((range, name)) = line.split_once(';') else {
            continue;
        };
        let name = name.trim();
        let Some((spec_index, _)) = SPECIAL_CHAR_BLOCKS
            .iter()
            .enumerate()
            .find(|(_, spec)| spec.unicode_name == name)
        else {
            continue;
        };
        let Some((start, end)) = range.trim().split_once("..") else {
            continue;
        };
        let Ok(start) = u32::from_str_radix(start, 16) else {
            continue;
        };
        let Ok(end) = u32::from_str_radix(end, 16) else {
            continue;
        };
        ranges.push((start, end, spec_index));
    }

    let mut groups: Vec<SpecialCharGroup> = SPECIAL_CHAR_BLOCKS
        .iter()
        .map(|spec| SpecialCharGroup {
            name: spec.display_name.to_string(),
            entries: Vec::new(),
        })
        .collect();

    for line in UNICODE_DATA.lines() {
        let mut fields = line.split(';');
        let Some(code_str) = fields.next() else {
            continue;
        };
        let Some(name) = fields.next() else {
            continue;
        };
        let Some(category) = fields.next() else {
            continue;
        };
        if name.starts_with('<') {
            continue;
        }
        let Ok(codepoint) = u32::from_str_radix(code_str, 16) else {
            continue;
        };
        let Some((_, _, spec_index)) = ranges
            .iter()
            .find(|(start, end, _)| (*start..=*end).contains(&codepoint))
        else {
            continue;
        };
        let spec = &SPECIAL_CHAR_BLOCKS[*spec_index];
        if !spec
            .allowed_categories
            .iter()
            .any(|prefix| category.starts_with(*prefix))
        {
            continue;
        }
        let Some(ch) = char::from_u32(codepoint) else {
            continue;
        };
        groups[*spec_index].entries.push(SpecialCharEntry {
            text: ch.to_string(),
            name: humanize_unicode_name(name),
        });
    }

    groups.retain(|group| !group.entries.is_empty());
    groups
}

fn humanize_unicode_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EmojiEntry {
    pub(super) text: String,
    pub(super) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EmojiTopic {
    pub(super) name: String,
    pub(super) entries: Vec<EmojiEntry>,
}

pub(super) fn official_emoji_topics() -> &'static [EmojiTopic] {
    static TOPICS: OnceLock<Vec<EmojiTopic>> = OnceLock::new();
    TOPICS.get_or_init(parse_official_emoji_topics).as_slice()
}

fn parse_official_emoji_topics() -> Vec<EmojiTopic> {
    const EMOJI_TEST: &str = include_str!("../../data/unicode/emoji-test-17.0.txt");
    const SKIN_TONE_MODIFIERS: [&str; 5] = ["1F3FB", "1F3FC", "1F3FD", "1F3FE", "1F3FF"];

    let mut topics = Vec::new();
    let mut current_group: Option<String> = None;

    for line in EMOJI_TEST.lines() {
        let trimmed = line.trim();
        if let Some(group) = trimmed.strip_prefix("# group: ") {
            if group == "Component" {
                current_group = None;
                continue;
            }
            topics.push(EmojiTopic {
                name: group.to_string(),
                entries: Vec::new(),
            });
            current_group = Some(group.to_string());
            continue;
        }

        if trimmed.starts_with("# subgroup: ") {
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let Some(active_group) = &current_group else {
            continue;
        };

        let Some((left, right)) = trimmed.split_once('#') else {
            continue;
        };
        let Some((codepoints, status)) = left.split_once(';') else {
            continue;
        };
        if status.trim() != "fully-qualified" {
            continue;
        }

        let codepoints = codepoints.trim();
        if codepoints
            .split_whitespace()
            .any(|cp| SKIN_TONE_MODIFIERS.contains(&cp))
        {
            continue;
        }
        let mut right_parts = right.split_whitespace();
        let Some(symbol) = right_parts.next() else {
            continue;
        };
        let Some(version) = right_parts.next() else {
            continue;
        };
        if !version.starts_with('E') {
            continue;
        }
        let name = right_parts.collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            continue;
        }

        if let Some(topic) = topics.iter_mut().find(|topic| topic.name == *active_group) {
            topic.entries.push(EmojiEntry {
                text: symbol.to_string(),
                name,
            });
        }
    }

    topics.retain(|topic| !topic.entries.is_empty());
    topics
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpecialCharPage {
    Special,
    Emoji,
}

impl SpecialCharPage {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialCharDialogCaptions {
    pub title: String,
    pub special_tab: String,
    pub emoji_tab: String,
    pub preview: String,
    pub groups: String,
    pub characters: String,
    pub topics: String,
    pub emoji: String,
    pub insert: String,
    pub cancel: String,
}

impl Default for SpecialCharDialogCaptions {
    fn default() -> Self {
        Self {
            title: "Insert Character".into(),
            special_tab: " ~S~pecial characters ".into(),
            emoji_tab: " ~E~moji ".into(),
            preview: "Preview".into(),
            groups: "Groups".into(),
            characters: "Characters".into(),
            topics: "Topics".into(),
            emoji: "Emoji".into(),
            insert: "~I~nsert".into(),
            cancel: "Cancel".into(),
        }
    }
}

impl SpecialCharDialogCaptions {
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    #[must_use]
    pub fn with_special_tab(mut self, label: impl Into<String>) -> Self {
        self.special_tab = label.into();
        self
    }

    #[must_use]
    pub fn with_emoji_tab(mut self, label: impl Into<String>) -> Self {
        self.emoji_tab = label.into();
        self
    }

    #[must_use]
    pub fn with_preview(mut self, label: impl Into<String>) -> Self {
        self.preview = label.into();
        self
    }

    #[must_use]
    pub fn with_groups(mut self, label: impl Into<String>) -> Self {
        self.groups = label.into();
        self
    }

    #[must_use]
    pub fn with_characters(mut self, label: impl Into<String>) -> Self {
        self.characters = label.into();
        self
    }

    #[must_use]
    pub fn with_topics(mut self, label: impl Into<String>) -> Self {
        self.topics = label.into();
        self
    }

    #[must_use]
    pub fn with_emoji(mut self, label: impl Into<String>) -> Self {
        self.emoji = label.into();
        self
    }

    #[must_use]
    pub fn with_insert(mut self, label: impl Into<String>) -> Self {
        self.insert = label.into();
        self
    }

    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
}

#[derive(Debug, Clone)]
pub(super) struct EmojiGrid {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    entries: Vec<EmojiEntry>,
    selected: usize,
    top_row: usize,
    normal_style: Style,
    focused_style: Style,
    pub(super) scrollbar: StandardScrollBar,
    wide_rendering: bool,
}

impl EmojiGrid {
    fn cell_width(&self) -> usize {
        if self.wide_rendering {
            EMOJI_GRID_WIDE_CELL_WIDTH
        } else {
            EMOJI_GRID_COMPACT_CELL_WIDTH
        }
    }

    fn new(id: WidgetId, bounds: Rect) -> Self {
        let theme = Theme::default();
        let context = ControlThemeContext::Dialog(PaletteFamily::Primary);
        let controls = theme.control_themes(context);
        let mut grid = Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            entries: Vec::new(),
            selected: 0,
            top_row: 0,
            normal_style: controls.emoji_grid.normal_style,
            focused_style: controls.emoji_grid.focused_style,
            scrollbar: StandardScrollBar::new(
                StandardScrollBarOptions::vertical(),
                &theme,
                context,
            ),
            wide_rendering: false,
        };
        grid.sync_scrollbar();
        grid
    }

    const fn id(&self) -> WidgetId {
        self.id
    }

    fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self
    }

    fn with_wide_rendering(mut self, wide_rendering: bool) -> Self {
        self.wide_rendering = wide_rendering;
        self.sync_scrollbar();
        self
    }

    pub(super) fn apply_theme(
        &mut self,
        theme: &Theme,
        context: ControlThemeContext,
        controls: &ControlThemeSet,
    ) {
        self.normal_style = controls.emoji_grid.normal_style;
        self.focused_style = controls.emoji_grid.focused_style;
        self.scrollbar.apply_theme_in_context(theme, context);
    }

    fn set_entries(&mut self, entries: Vec<EmojiEntry>) {
        self.entries = entries;
        self.selected = 0;
        self.top_row = 0;
        self.sync_scrollbar();
    }

    fn current_entry(&self) -> Option<&EmojiEntry> {
        self.entries.get(self.selected)
    }

    fn layout(&self) -> (usize, usize, usize, bool) {
        let width_without_scrollbar = self.bounds.size.width as usize;
        let columns_without_scrollbar = (width_without_scrollbar / self.cell_width()).max(1);
        let rows_without_scrollbar = if self.entries.is_empty() {
            0
        } else {
            self.entries.len().div_ceil(columns_without_scrollbar)
        };
        if rows_without_scrollbar > self.visible_rows() {
            let width_with_scrollbar = self.bounds.size.width.saturating_sub(1) as usize;
            let columns_with_scrollbar = (width_with_scrollbar / self.cell_width()).max(1);
            let rows_with_scrollbar = if self.entries.is_empty() {
                0
            } else {
                self.entries.len().div_ceil(columns_with_scrollbar)
            };
            (
                width_with_scrollbar,
                columns_with_scrollbar,
                rows_with_scrollbar,
                true,
            )
        } else {
            (
                width_without_scrollbar,
                columns_without_scrollbar,
                rows_without_scrollbar,
                false,
            )
        }
    }

    fn content_width(&self) -> usize {
        self.layout().0
    }

    fn columns(&self) -> usize {
        self.layout().1
    }

    fn visible_rows(&self) -> usize {
        self.bounds.size.height as usize
    }

    fn total_rows(&self) -> usize {
        self.layout().2
    }

    fn max_top_row(&self) -> usize {
        self.total_rows().saturating_sub(self.visible_rows())
    }

    fn has_active_scrollbar(&self) -> bool {
        self.layout().3
    }

    fn ensure_selected_visible(&mut self) {
        let row = self.selected / self.columns();
        if row < self.top_row {
            self.top_row = row;
        } else {
            let visible_end = self.top_row + self.visible_rows();
            if row >= visible_end {
                self.top_row = row + 1 - self.visible_rows();
            }
        }
        self.top_row = self.top_row.min(self.max_top_row());
        self.sync_scrollbar();
    }

    fn sync_scrollbar(&mut self) {
        self.top_row = self.top_row.min(self.max_top_row());
        self.scrollbar.set_params(
            self.top_row as i32,
            0,
            self.max_top_row() as i32,
            self.visible_rows().max(1) as i32,
            1,
        );
    }

    fn cell_index_at(&self, point: Point, parent_origin: Point, clip: Rect) -> Option<usize> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let content_width = self.content_width() as i32;
        let content_bounds = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            content_width.max(0) as u16,
            absolute_bounds.size.height,
        );
        let content_clip = content_bounds.intersect(clip)?;
        if !content_clip.contains(point) {
            return None;
        }
        let local_x = point.x - content_bounds.left();
        let local_y = point.y - content_bounds.top();
        let column = (local_x / self.cell_width() as i32) as usize;
        let row = local_y as usize + self.top_row;
        let index = row * self.columns() + column;
        (index < self.entries.len()).then_some(index)
    }

    fn vertical_scrollbar_bounds(&self, absolute_bounds: Rect) -> Rect {
        Rect::new(
            absolute_bounds.right() - 1,
            absolute_bounds.top(),
            1,
            absolute_bounds.size.height,
        )
    }

    fn move_selection(&mut self, delta: i32) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        let next = (self.selected as i32 + delta).clamp(0, self.entries.len() as i32 - 1) as usize;
        if next == self.selected {
            return false;
        }
        self.selected = next;
        self.ensure_selected_visible();
        true
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if target != self.id {
            return EventResult::ignored();
        }
        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                self.move_selection(-1);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                self.move_selection(1);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                self.move_selection(-(self.columns() as i32));
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                self.move_selection(self.columns() as i32);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageUp,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                self.move_selection(-((self.columns() * self.visible_rows()) as i32));
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::PageDown,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                self.move_selection((self.columns() * self.visible_rows()) as i32);
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                if !self.entries.is_empty() {
                    self.selected = 0;
                    self.ensure_selected_visible();
                }
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::End,
                modifiers,
                ..
            }) if *modifiers == Modifiers::default() => {
                if !self.entries.is_empty() {
                    self.selected = self.entries.len() - 1;
                    self.ensure_selected_visible();
                }
                EventResult::handled()
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => EventResult::handled(),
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
        if target != self.id {
            return EventResult::ignored();
        }
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        if self.has_active_scrollbar() {
            let scrollbar_bounds = self.vertical_scrollbar_bounds(absolute_bounds);
            if self.scrollbar.handle_mouse(mouse, scrollbar_bounds) {
                self.top_row = self.scrollbar.value.max(0) as usize;
                self.sync_scrollbar();
                return EventResult::handled();
            }
        }

        match mouse {
            MouseEvent::ScrollUp { position } if absolute_bounds.contains(position) => {
                self.top_row = self.top_row.saturating_sub(1);
                self.sync_scrollbar();
                EventResult::handled()
            }
            MouseEvent::ScrollDown { position } if absolute_bounds.contains(position) => {
                self.top_row = (self.top_row + 1).min(self.max_top_row());
                self.sync_scrollbar();
                EventResult::handled()
            }
            MouseEvent::Down {
                button: MouseButton::Left,
                position,
            }
            | MouseEvent::Up {
                button: MouseButton::Left,
                position,
            } => {
                if let Some(index) = self.cell_index_at(position, parent_origin, clip) {
                    self.selected = index;
                    self.ensure_selected_visible();
                    return EventResult::handled();
                }
                EventResult::ignored()
            }
            _ => EventResult::ignored(),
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
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(bounds_clip) = absolute_bounds.intersect(clip) else {
            return;
        };
        let content_width = self.content_width() as i32;
        let content_bounds = Rect::new(
            absolute_bounds.left(),
            absolute_bounds.top(),
            content_width.max(0) as u16,
            absolute_bounds.size.height,
        );
        let Some(content_clip) = content_bounds.intersect(bounds_clip) else {
            return;
        };

        for row in 0..self.visible_rows() {
            for col in 0..self.columns() {
                let index = (self.top_row + row) * self.columns() + col;
                let cell_x = content_bounds.left() + (col as i32 * self.cell_width() as i32);
                let cell_y = content_bounds.top() + row as i32;
                let selected = index == self.selected;
                let style = if selected && focused == Some(self.id) {
                    self.focused_style
                } else {
                    self.normal_style
                };
                for fill in 0..self.cell_width() as i32 {
                    let _ = surface.write_cell(
                        Point::new(cell_x + fill, cell_y),
                        Cell::new(" ", style),
                        surface_origin,
                        content_clip,
                    );
                }
                if let Some(entry) = self.entries.get(index) {
                    let _ = surface.write_cell(
                        Point::new(cell_x + if self.wide_rendering { 1 } else { 0 }, cell_y),
                        Cell::new(entry.text.clone(), style),
                        surface_origin,
                        content_clip,
                    );
                    if self.wide_rendering && selected && focused == Some(self.id) {
                        let _ = surface.write_cell(
                            Point::new(cell_x, cell_y),
                            Cell::new("[", style),
                            surface_origin,
                            content_clip,
                        );
                        let _ = surface.write_cell(
                            Point::new(cell_x + 3, cell_y),
                            Cell::new("]", style),
                            surface_origin,
                            content_clip,
                        );
                    }
                }
            }
        }

        if self.has_active_scrollbar() {
            self.scrollbar.draw(
                surface,
                self.vertical_scrollbar_bounds(absolute_bounds),
                bounds_clip,
                surface_origin,
            );
        }
    }

    pub(super) fn hit_test(
        &self,
        point: Point,
        parent_origin: Point,
        clip: Rect,
    ) -> Option<WidgetId> {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        if !absolute_bounds.intersect(clip)?.contains(point) {
            return None;
        }
        Some(self.id)
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.id {
            self.scrollbar.drag = None;
            return true;
        }
        false
    }
}

/// A curated Unicode insertion dialog that combines special characters and
/// emoji into one picker.
#[derive(Debug, Clone)]
pub struct SpecialCharDialog {
    pub(super) window: Window,
    help_ctx: HelpContext,
    palette_family: PaletteFamily,
    pub(super) tab: Tab,
    active_page: SpecialCharPage,
    pub(super) groups: ListBox,
    items: ListBox,
    emoji_topics: ListBox,
    pub(super) emoji_grid: EmojiGrid,
    wide_emoji_rendering: bool,
    pub(super) buttons: Vec<Button>,
    pub(super) captions: SpecialCharDialogCaptions,
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    requested_size: Option<Size>,
}

impl SpecialCharDialog {
    const TAB_OFFSET: u64 = 5;
    const GROUPS_OFFSET: u64 = 1;
    const ITEMS_OFFSET: u64 = 2;
    const EMOJI_TOPICS_OFFSET: u64 = 3;
    const EMOJI_GRID_OFFSET: u64 = 4;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(id: WidgetId) -> Self {
        let bounds = Rect::new(0, 0, 76, 22);
        let captions = SpecialCharDialogCaptions::default();
        let mut window = Window::new(id, captions.title.clone(), bounds);
        window.apply_frame_theme(&Theme::default().dialog);
        window.show_zoom = false;
        window.show_grow = true;

        let mut dialog = Self {
            window,
            help_ctx: NO_HELP_CONTEXT,
            palette_family: PaletteFamily::Primary,
            tab: Tab::new(
                WidgetId::new(id.0 + Self::TAB_OFFSET),
                Rect::new(
                    1,
                    1,
                    bounds.size.width.saturating_sub(16),
                    bounds.size.height.saturating_sub(7),
                ),
                vec![
                    TabPage::new(captions.special_tab.clone()),
                    TabPage::new(captions.emoji_tab.clone()),
                ],
            )
            .with_render_mode(TabRenderMode::Compact),
            active_page: SpecialCharPage::Special,
            groups: ListBox::with_bounds(
                WidgetId::new(id.0 + Self::GROUPS_OFFSET),
                Rect::new(0, 1, 19, 10),
                official_special_char_groups()
                    .iter()
                    .map(|group| group.name.as_str()),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            items: ListBox::with_bounds(
                WidgetId::new(id.0 + Self::ITEMS_OFFSET),
                Rect::new(21, 1, 35, 10),
                std::iter::empty::<&str>(),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            emoji_topics: ListBox::with_bounds(
                WidgetId::new(id.0 + Self::EMOJI_TOPICS_OFFSET),
                Rect::new(0, 1, 19, 10),
                official_emoji_topics()
                    .iter()
                    .map(|topic| topic.name.as_str()),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            emoji_grid: EmojiGrid::new(
                WidgetId::new(id.0 + Self::EMOJI_GRID_OFFSET),
                Rect::new(21, 1, 37, 10),
            ),
            wide_emoji_rendering: false,
            buttons: build_special_char_dialog_buttons(id, bounds.size.width as i32, &captions),
            captions,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(76)
                .with_maximum(120),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(22)
                .with_maximum(40),
            requested_size: None,
        };
        dialog.arrange_controls();
        dialog.sync_items_from_group();
        dialog.sync_emoji_from_topic();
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
    pub fn title(&self) -> &str {
        self.window.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.window = self.window.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: SpecialCharDialogCaptions) -> Self {
        self.window = self.window.with_title(captions.title.clone());
        if let Some(page) = self.tab.pages.get_mut(0) {
            page.title = captions.special_tab.clone();
            page.shortcut = text_mnemonic(&page.title);
        }
        if let Some(page) = self.tab.pages.get_mut(1) {
            page.title = captions.emoji_tab.clone();
            page.shortcut = text_mnemonic(&page.title);
        }
        set_button_label(&mut self.buttons, CommandId::OK, &captions.insert);
        set_button_label(&mut self.buttons, CommandId::CANCEL, &captions.cancel);
        self.captions = captions;
        self
    }

    #[must_use]
    pub const fn help_ctx(&self) -> HelpContext {
        self.help_ctx
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.help_ctx = help_ctx;
        self.window = self.window.with_help_ctx(help_ctx);
        self.tab = self.tab.with_help_ctx(help_ctx);
        self.groups.help_ctx = help_ctx;
        self.items.help_ctx = help_ctx;
        self.emoji_topics.help_ctx = help_ctx;
        self.emoji_grid = self.emoji_grid.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.palette_family = family;
        self
    }

    #[must_use]
    pub fn with_wide_emoji_rendering(mut self, wide_emoji_rendering: bool) -> Self {
        self.wide_emoji_rendering = wide_emoji_rendering;
        self.emoji_grid = self.emoji_grid.with_wide_rendering(wide_emoji_rendering);
        self
    }

    fn current_group_index(&self) -> usize {
        self.groups
            .selected()
            .unwrap_or(0)
            .min(official_special_char_groups().len().saturating_sub(1))
    }

    fn current_emoji_topic_index(&self) -> usize {
        self.emoji_topics
            .selected()
            .unwrap_or(0)
            .min(official_emoji_topics().len().saturating_sub(1))
    }

    fn current_special_entry(&self) -> Option<SpecialCharEntry> {
        let group = official_special_char_groups().get(self.current_group_index())?;
        let index = self
            .items
            .selected()
            .unwrap_or(0)
            .min(group.entries.len().saturating_sub(1));
        group.entries.get(index).cloned()
    }

    fn current_selection(&self) -> Option<(String, String)> {
        match self.active_page {
            SpecialCharPage::Special => self
                .current_special_entry()
                .map(|entry| (entry.text, entry.name)),
            SpecialCharPage::Emoji => self
                .emoji_grid
                .current_entry()
                .map(|entry| (entry.text.clone(), entry.name.clone())),
        }
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        self.current_selection().map(|(text, _)| text)
    }

    fn sync_items_from_group(&mut self) {
        let group = &official_special_char_groups()[self.current_group_index()];
        self.items.items = group
            .entries
            .iter()
            .map(|entry| format!("{}  {}", entry.text, entry.name))
            .collect();
        self.items.focused_item = 0;
        self.items.top_item = 0;
        self.items.horizontal_offset = 0;
        self.items.clamp_state();
    }

    fn sync_emoji_from_topic(&mut self) {
        self.emoji_grid.set_entries(
            official_emoji_topics()[self.current_emoji_topic_index()]
                .entries
                .clone(),
        );
    }

    fn sync_active_page_from_tab(&mut self) {
        self.active_page = match self.tab.active_page() {
            1 => SpecialCharPage::Emoji,
            _ => SpecialCharPage::Special,
        };
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let context = ControlThemeContext::Dialog(self.palette_family);
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        self.tab.apply_theme(theme, context);
        let controls = theme.control_themes(context);
        self.groups
            .apply_theme_in_context(theme, context, &controls);
        self.items.apply_theme_in_context(theme, context, &controls);
        self.emoji_topics
            .apply_theme_in_context(theme, context, &controls);
        self.emoji_grid.apply_theme(theme, context, &controls);
        for button in &mut self.buttons {
            button.apply_control_theme(&controls);
        }
    }

    pub(super) fn recenter_within(&mut self, desktop_bounds: Rect) {
        self.window.desktop_bounds = desktop_bounds;
        let width_policy = self
            .requested_size
            .map_or(self.width_policy, |size| AxisSizePolicy {
                target: AxisSizeTarget::Cells(size.width),
                ..self.width_policy
            });
        let height_policy = self
            .requested_size
            .map_or(self.height_policy, |size| AxisSizePolicy {
                target: AxisSizeTarget::Cells(size.height),
                ..self.height_policy
            });
        let width = width_policy.resolve(desktop_bounds.size.width, 76, desktop_bounds.size.width);
        let height =
            height_policy.resolve(desktop_bounds.size.height, 22, desktop_bounds.size.height);
        let x =
            desktop_bounds.left() + i32::from(desktop_bounds.size.width.saturating_sub(width) / 2);
        let y =
            desktop_bounds.top() + i32::from(desktop_bounds.size.height.saturating_sub(height) / 2);
        self.window.locate(Rect::new(x, y, width, height));
        self.arrange_controls();
    }

    fn arrange_controls(&mut self) {
        let width = self.window.bounds.size.width.saturating_sub(2);
        let height = self.window.bounds.size.height.saturating_sub(2);
        let side_x = width.saturating_sub(11) as i32;
        let tab_width = width.saturating_sub(14).max(60);
        let tab_height = height.saturating_sub(5).max(15);
        self.tab.bounds = Rect::new(1, 1, tab_width, tab_height);
        let body_width = tab_width.saturating_sub(2);
        let left_width = (body_width / 3).max(19);
        let right_x = left_width.saturating_add(2) as i32;
        let right_width = body_width.saturating_sub(left_width).saturating_sub(2);
        let list_height = tab_height.saturating_sub(5).max(10);
        self.groups.bounds = Rect::new(0, 1, left_width, list_height);
        self.items.bounds = Rect::new(right_x, 1, right_width, list_height);
        self.emoji_topics.bounds = Rect::new(0, 1, left_width, list_height);
        self.emoji_grid.bounds = Rect::new(right_x, 1, right_width, list_height);
        for (index, button) in self.buttons.iter_mut().enumerate() {
            button.bounds = Rect::new(side_x, 4 + index as i32 * 3, 10, 2);
        }
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.tab.id()
            || id == self.groups.id()
            || id == self.items.id()
            || id == self.emoji_topics.id()
            || id == self.emoji_grid.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        Some(match self.active_page {
            SpecialCharPage::Special => self.groups.id(),
            SpecialCharPage::Emoji => self.emoji_topics.id(),
        })
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        match self.active_page {
            SpecialCharPage::Special => {
                ids.push(self.groups.id());
                ids.push(self.items.id());
            }
            SpecialCharPage::Emoji => {
                ids.push(self.emoji_topics.id());
                ids.push(self.emoji_grid.id());
            }
        }
        ids.extend(self.buttons.iter().map(Button::id));
    }

    pub(super) fn find_button_by_role(&self, role: ButtonRole) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.role() == role)
            .map(Button::id)
    }

    pub(super) fn command_for(&self, target: WidgetId) -> Option<CommandId> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::command)
    }

    pub(super) fn role_for(&self, target: WidgetId) -> Option<ButtonRole> {
        self.buttons
            .iter()
            .find(|button| button.id() == target)
            .map(Button::role)
    }

    pub(super) fn button_hotkey_target(&self, key: KeyEvent) -> Option<WidgetId> {
        self.buttons
            .iter()
            .find(|button| button.matches_mnemonic(key))
            .map(Button::id)
    }

    pub(super) fn help_ctx_for(&self, target: WidgetId) -> Option<HelpContext> {
        self.contains_id(target).then_some(self.help_ctx)
    }

    pub(super) fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
    }

    fn tab_body_geometry(&self, content_origin: Point, clip: Rect) -> Option<(Point, Rect)> {
        let absolute_bounds = self
            .tab
            .bounds
            .translate(content_origin.x, content_origin.y);
        let clipped = absolute_bounds.intersect(clip)?;
        let body_origin = absolute_bounds.origin.offset(1, Tab::HEADER_HEIGHT as i32);
        let body_bounds = Rect::new(
            body_origin.x,
            body_origin.y,
            self.tab.bounds.size.width.saturating_sub(2),
            self.tab
                .bounds
                .size
                .height
                .saturating_sub(Tab::HEADER_HEIGHT + 1),
        );
        let body_clip = body_bounds.intersect(clipped)?;
        Some((body_origin, body_clip))
    }

    fn current_preview_style(&self, focused: Option<WidgetId>) -> Style {
        match self.active_page {
            SpecialCharPage::Special => {
                if focused == Some(self.items.id()) {
                    self.items.focused_style.resolve()
                } else {
                    self.items.normal_style.resolve()
                }
            }
            // The emoji grid uses a dedicated high-contrast highlight slot,
            // but the shared preview should stay on the ordinary dialog
            // background so the glyph reads like content rather than a
            // selected grid cell.
            SpecialCharPage::Emoji => self.emoji_grid.normal_style,
        }
    }

    fn draw_preview(
        &self,
        surface: &mut Surface,
        content_origin: Point,
        clip: Rect,
        surface_origin: Point,
        focused: Option<WidgetId>,
    ) {
        let preview_bounds = Rect::new(
            1,
            self.tab.bounds.bottom(),
            self.tab.bounds.size.width.saturating_sub(2),
            3,
        )
        .translate(content_origin.x, content_origin.y);
        let Some(preview_clip) = preview_bounds.intersect(clip) else {
            return;
        };
        let base_style = self.window.active_content_style.resolve();
        for y in preview_bounds.top()..preview_bounds.bottom() {
            for x in preview_bounds.left()..preview_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", base_style),
                    surface_origin,
                    preview_clip,
                );
            }
        }

        let label_style = self.window.active_content_style.resolve();
        surface.write_text(
            preview_bounds.origin.offset(1, 0),
            &self.captions.preview,
            label_style,
            surface_origin,
            preview_clip,
        );

        if let Some((text, name)) = self.current_selection() {
            let preview_style = self.current_preview_style(focused);
            let glyph_x = preview_bounds.left() + 2;
            let codepoint = text
                .chars()
                .map(|ch| format!("U+{:04X}", ch as u32))
                .collect::<Vec<_>>()
                .join(" ");
            let _ = surface.write_cell(
                Point::new(glyph_x, preview_bounds.top() + 1),
                Cell::new(text.clone(), preview_style),
                surface_origin,
                preview_clip,
            );
            surface.write_text(
                Point::new(
                    glyph_x + if self.wide_emoji_rendering { 4 } else { 3 },
                    preview_bounds.top() + 1,
                ),
                &name,
                label_style,
                surface_origin,
                preview_clip,
            );
            surface.write_text(
                Point::new(
                    glyph_x + if self.wide_emoji_rendering { 4 } else { 3 },
                    preview_bounds.top() + 2,
                ),
                &codepoint,
                label_style,
                surface_origin,
                preview_clip,
            );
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
        let window_focused = if self.contains_id(focused.unwrap_or(WidgetId::new(u64::MAX))) {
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

        self.tab.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );

        let Some((body_origin, body_clip)) = self.tab_body_geometry(content_origin, content_clip)
        else {
            return;
        };

        let label_style = self.window.active_content_style.resolve();
        match self.active_page {
            SpecialCharPage::Special => {
                surface.write_text(
                    body_origin.offset(0, 0),
                    &self.captions.groups,
                    label_style,
                    surface_origin,
                    body_clip,
                );
                surface.write_text(
                    body_origin.offset(self.items.bounds.left(), 0),
                    &self.captions.characters,
                    label_style,
                    surface_origin,
                    body_clip,
                );
                self.groups
                    .draw(surface, body_origin, body_clip, surface_origin, focused);
                self.items
                    .draw(surface, body_origin, body_clip, surface_origin, focused);
            }
            SpecialCharPage::Emoji => {
                surface.write_text(
                    body_origin.offset(0, 0),
                    &self.captions.topics,
                    label_style,
                    surface_origin,
                    body_clip,
                );
                surface.write_text(
                    body_origin.offset(self.emoji_grid.bounds.left(), 0),
                    &self.captions.emoji,
                    label_style,
                    surface_origin,
                    body_clip,
                );
                self.emoji_topics
                    .draw(surface, body_origin, body_clip, surface_origin, focused);
                self.emoji_grid
                    .draw(surface, body_origin, body_clip, surface_origin, focused);
            }
        }

        self.draw_preview(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        draw_button_group(
            &self.buttons,
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
    }

    pub(super) fn text_cursor_position(
        &self,
        _parent_origin: Point,
        _clip: Rect,
        _focused: Option<WidgetId>,
    ) -> Option<Point> {
        None
    }

    fn route_event_to_target(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if target == self.groups.id() {
            self.groups.route_event_to(target, event)
        } else if target == self.items.id() {
            self.items.route_event_to(target, event)
        } else if target == self.emoji_topics.id() {
            self.emoji_topics.route_event_to(target, event)
        } else if target == self.emoji_grid.id() {
            self.emoji_grid.route_event_to(target, event)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_event_to(target, event)
        } else {
            EventResult::ignored()
        }
    }

    pub(super) fn route_event_to(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
        }
        if let Event::Key(key) = event {
            let tab_result = self.tab.route_event_to(self.tab.id(), event);
            if tab_result.is_handled() {
                self.sync_active_page_from_tab();
                return EventResult::handled()
                    .with_focus(self.first_focusable().unwrap_or(self.id()));
            }
            let previous_size = self.window.bounds.size;
            let drag_result = self.window.handle_drag_key_event(*key);
            if drag_result.is_handled() {
                if self.window.bounds.size != previous_size {
                    self.requested_size = Some(self.window.bounds.size);
                    self.arrange_controls();
                }
                return drag_result;
            }
            if key.modifiers.alt {
                let result = self.route_event_to_target(target, event);
                if result.is_handled() {
                    if let Some(command) = result.command_id() {
                        return self.handle_button_command(command);
                    }
                    self.sync_selection_side_effects(target);
                    return result;
                }
                if let Some(button_id) = self.button_hotkey_target(*key)
                    && let Some(command) = self.command_for(button_id)
                {
                    return self.handle_button_command(command);
                }
                return result;
            }
        }

        match event {
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                ..
            }) => {
                if let Some(cancel_button) = self.find_button_by_role(ButtonRole::Cancel)
                    && let Some(command) = self.command_for(cancel_button)
                {
                    return EventResult::command(command);
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                if self.command_for(target).is_some() {
                    let result = self.route_event_to_target(target, event);
                    if let Some(command) = result.command_id() {
                        return self.handle_button_command(command);
                    }
                    return result;
                }
                let result = self.route_event_to_target(target, event);
                self.sync_selection_side_effects(target);
                if result.is_handled() {
                    return EventResult::command(CommandId::OK);
                }
                if let Some(default_button) = self.find_button_by_role(ButtonRole::Default)
                    && let Some(command) = self.command_for(default_button)
                {
                    return self.handle_button_command(command);
                }
            }
            _ => {}
        }

        let result = self.route_event_to_target(target, event);
        self.sync_active_page_from_tab();
        self.sync_selection_side_effects(target);
        if let Some(command) = result.command_id() {
            return self.handle_button_command(command);
        }
        result
    }

    fn sync_selection_side_effects(&mut self, target: WidgetId) {
        if target == self.groups.id() {
            self.sync_items_from_group();
        } else if target == self.emoji_topics.id() {
            self.sync_emoji_from_topic();
        }
    }

    fn handle_button_command(&mut self, command: CommandId) -> EventResult {
        EventResult::command(command)
    }

    pub(super) fn route_command_to(
        &mut self,
        target: WidgetId,
        command: CommandId,
        clipboard: &mut Option<String>,
    ) -> EventResult {
        let _ = clipboard;
        if self.buttons.iter().any(|button| button.id() == target) {
            return self.handle_button_command(command);
        }
        EventResult::ignored()
    }

    pub(super) fn command_enabled_for(
        &self,
        target: WidgetId,
        command: CommandId,
        clipboard_available: bool,
    ) -> Option<bool> {
        let _ = clipboard_available;
        if !self.contains_id(target) {
            return None;
        }
        self.buttons
            .iter()
            .find(|button| button.command() == command)
            .map(|_| match command {
                CommandId::OK => self.current_selection().is_some(),
                _ => true,
            })
    }

    pub(super) fn route_mouse_event_to(
        &mut self,
        target: WidgetId,
        mouse: MouseEvent,
        parent_origin: Point,
        clip: Rect,
    ) -> EventResult {
        if !self.contains_id(target) {
            return EventResult::ignored();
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
        let (body_origin, body_clip) = self
            .tab_body_geometry(content_origin, content_clip)
            .unwrap_or((content_origin, content_clip));

        if target == self.id() {
            let close_activated = matches!(
                mouse,
                MouseEvent::Up { button: MouseButton::Left, position }
                    if self.window.close_pressed
                        && self.window.close_button_bounds(absolute_bounds)
                            .and_then(|bounds| bounds.intersect(window_clip))
                            .is_some_and(|bounds| bounds.contains(position))
            );
            let previous_size = self.window.bounds.size;
            let result = self
                .window
                .handle_frame_mouse_event(mouse, absolute_bounds, window_clip);
            if self.window.bounds.size != previous_size {
                self.requested_size = Some(self.window.bounds.size);
                self.arrange_controls();
            }
            if close_activated {
                return EventResult::command(CommandId::CANCEL);
            }
            return result;
        }

        let result = if target == self.tab.id() {
            let result = self
                .tab
                .route_mouse_event_to(target, mouse, content_origin, content_clip);
            if result.is_handled() {
                EventResult::handled().with_focus(self.first_focusable().unwrap_or(self.id()))
            } else {
                result
            }
        } else if target == self.groups.id() {
            self.groups
                .route_mouse_event_to(target, mouse, body_origin, body_clip)
        } else if target == self.items.id() {
            self.items
                .route_mouse_event_to(target, mouse, body_origin, body_clip)
        } else if target == self.emoji_topics.id() {
            self.emoji_topics
                .route_mouse_event_to(target, mouse, body_origin, body_clip)
        } else if target == self.emoji_grid.id() {
            self.emoji_grid
                .route_mouse_event_to(target, mouse, body_origin, body_clip)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            EventResult::ignored()
        };

        self.sync_active_page_from_tab();
        self.sync_selection_side_effects(target);
        if let Some(command) = result.command_id() {
            return self.handle_button_command(command);
        }
        result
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
        let (body_origin, body_clip) = self
            .tab_body_geometry(content_origin, content_clip)
            .unwrap_or((content_origin, content_clip));
        match self.active_page {
            SpecialCharPage::Special => self
                .groups
                .hit_test(point, body_origin, body_clip)
                .or_else(|| self.items.hit_test(point, body_origin, body_clip)),
            SpecialCharPage::Emoji => self
                .emoji_topics
                .hit_test(point, body_origin, body_clip)
                .or_else(|| self.emoji_grid.hit_test(point, body_origin, body_clip)),
        }
        .or_else(|| {
            self.buttons
                .iter()
                .find_map(|button| button.hit_test(point, content_origin, content_clip))
        })
        .or_else(|| self.tab.hit_test(point, content_origin, content_clip))
        .or_else(|| absolute_bounds.contains(point).then_some(self.id()))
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
        let content_origin = absolute_bounds.origin.offset(1, 1);
        let content_bounds = Rect::new(
            content_origin.x,
            content_origin.y,
            absolute_bounds.size.width.saturating_sub(2),
            absolute_bounds.size.height.saturating_sub(2),
        );
        let content_clip = content_bounds.intersect(window_clip)?;
        let (body_origin, body_clip) = self
            .tab_body_geometry(content_origin, content_clip)
            .unwrap_or((content_origin, content_clip));
        match self.active_page {
            SpecialCharPage::Special => self
                .groups
                .hit_test(point, body_origin, body_clip)
                .or_else(|| self.items.hit_test(point, body_origin, body_clip)),
            SpecialCharPage::Emoji => self
                .emoji_topics
                .hit_test(point, body_origin, body_clip)
                .or_else(|| self.emoji_grid.hit_test(point, body_origin, body_clip)),
        }
        .or_else(|| {
            self.buttons
                .iter()
                .find_map(|button| button.hit_test(point, content_origin, content_clip))
        })
        .or_else(|| {
            self.tab
                .focus_target_at(point, content_origin, content_clip)
                .and_then(|target| (target == self.tab.id()).then(|| self.first_focusable()))
                .flatten()
        })
        .or_else(|| self.first_focusable())
    }

    pub(super) fn cancel_pointer_interaction(&mut self, target: WidgetId) -> bool {
        if target == self.groups.id() {
            return self.groups.cancel_pointer_interaction(target);
        }
        if target == self.items.id() {
            return self.items.cancel_pointer_interaction(target);
        }
        if target == self.emoji_topics.id() {
            return self.emoji_topics.cancel_pointer_interaction(target);
        }
        if target == self.emoji_grid.id() {
            return self.emoji_grid.cancel_pointer_interaction(target);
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

    pub(super) fn apply_focus_change(
        &mut self,
        _previous: Option<WidgetId>,
        _current: Option<WidgetId>,
    ) {
    }
}

fn build_special_char_dialog_buttons(
    id: WidgetId,
    dialog_width: i32,
    captions: &SpecialCharDialogCaptions,
) -> Vec<Button> {
    [
        (
            captions.insert.as_str(),
            CommandId::OK,
            ButtonRole::Default,
            4,
        ),
        (
            captions.cancel.as_str(),
            CommandId::CANCEL,
            ButtonRole::Cancel,
            7,
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (label, command, role, line))| {
        let mut button = Button::with_bounds(
            WidgetId::new(id.0 + SpecialCharDialog::BUTTON_BASE_OFFSET + index as u64),
            Rect::new(dialog_width.saturating_sub(13), line, 10, 2),
            label,
            command,
        )
        .with_role(role);
        if role == ButtonRole::Default {
            button = button.default();
        } else if role == ButtonRole::Cancel {
            button = button.cancel();
        }
        button
    })
    .collect()
}

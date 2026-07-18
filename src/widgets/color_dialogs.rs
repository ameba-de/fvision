//! Palette/theme editing dialog.

use crate::core::{
    AxisSizePolicy, AxisSizeTarget, Cell, Color, CommandId, ControlThemeContext, Event, KeyCode,
    KeyEvent, MouseButton, MouseEvent, PaletteFamily, Point, Rect, Size, Style, Surface, Theme,
};

use super::{
    Button, ButtonRole, Feedback, HelpContext, IntegerInput, ListBox, NO_HELP_CONTEXT, Themed,
    WidgetId, Window,
    buttons::{draw_button_group, set_button_label},
    color_fields::{COLOR_GROUPS, ThemeStyleField, rgb_components, style_with_colors},
    events::{EventResult, FeedbackUpdate},
};

/// FVision color-group list helper.
pub type ColorGroupList = ListBox;

pub(super) const COLOR_APPLY_COMMAND: CommandId = CommandId::new(0x7F30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorDialogCaptions {
    pub title: String,
    pub groups: String,
    pub items: String,
    pub preview: String,
    pub foreground: String,
    pub background: String,
    pub red: String,
    pub green: String,
    pub blue: String,
    pub apply: String,
    pub ok: String,
    pub cancel: String,
}

impl Default for ColorDialogCaptions {
    fn default() -> Self {
        Self {
            title: "Colors".into(),
            groups: "Groups".into(),
            items: "Items".into(),
            preview: "Preview".into(),
            foreground: "FG".into(),
            background: "BG".into(),
            red: "R:".into(),
            green: "G:".into(),
            blue: "B:".into(),
            apply: "~A~pply".into(),
            ok: "~O~K".into(),
            cancel: "Cancel".into(),
        }
    }
}

impl ColorDialogCaptions {
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    #[must_use]
    pub fn with_groups(mut self, label: impl Into<String>) -> Self {
        self.groups = label.into();
        self
    }

    #[must_use]
    pub fn with_items(mut self, label: impl Into<String>) -> Self {
        self.items = label.into();
        self
    }

    #[must_use]
    pub fn with_preview(mut self, label: impl Into<String>) -> Self {
        self.preview = label.into();
        self
    }

    #[must_use]
    pub fn with_foreground(mut self, label: impl Into<String>) -> Self {
        self.foreground = label.into();
        self
    }

    #[must_use]
    pub fn with_background(mut self, label: impl Into<String>) -> Self {
        self.background = label.into();
        self
    }

    #[must_use]
    pub fn with_red(mut self, label: impl Into<String>) -> Self {
        self.red = label.into();
        self
    }

    #[must_use]
    pub fn with_green(mut self, label: impl Into<String>) -> Self {
        self.green = label.into();
        self
    }

    #[must_use]
    pub fn with_blue(mut self, label: impl Into<String>) -> Self {
        self.blue = label.into();
        self
    }

    #[must_use]
    pub fn with_apply(mut self, label: impl Into<String>) -> Self {
        self.apply = label.into();
        self
    }

    #[must_use]
    pub fn with_ok(mut self, label: impl Into<String>) -> Self {
        self.ok = label.into();
        self
    }

    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }
}

/// A practical palette/theme editor dialog.
///
/// It lets users browse color groups, select a concrete palette role, edit
/// foreground/background RGB values, and preview the result before accepting
/// the theme.
#[derive(Debug, Clone)]
pub struct ColorDialog {
    pub(super) window: Window,
    help_ctx: HelpContext,
    palette_family: PaletteFamily,
    pub(super) label_style: Themed<Style>,
    groups: ColorGroupList,
    items: ListBox,
    pub(super) fg_r: IntegerInput,
    pub(super) fg_g: IntegerInput,
    pub(super) fg_b: IntegerInput,
    pub(super) bg_r: IntegerInput,
    pub(super) bg_g: IntegerInput,
    pub(super) bg_b: IntegerInput,
    pub(super) buttons: Vec<Button>,
    edited_theme: Theme,
    pub(super) captions: ColorDialogCaptions,
    width_policy: AxisSizePolicy,
    height_policy: AxisSizePolicy,
    requested_size: Option<Size>,
}

impl ColorDialog {
    const GROUPS_OFFSET: u64 = 1;
    const ITEMS_OFFSET: u64 = 2;
    const FG_R_OFFSET: u64 = 10;
    const FG_G_OFFSET: u64 = 11;
    const FG_B_OFFSET: u64 = 12;
    const BG_R_OFFSET: u64 = 13;
    const BG_G_OFFSET: u64 = 14;
    const BG_B_OFFSET: u64 = 15;
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(id: WidgetId, theme: Theme) -> Self {
        let bounds = Rect::new(0, 0, 62, 20);
        let captions = ColorDialogCaptions::default();
        let mut window = Window::new(id, captions.title.clone(), bounds);
        window.apply_frame_theme(&theme.dialog);
        window.show_zoom = false;
        window.show_grow = true;

        let mut dialog = Self {
            window,
            help_ctx: NO_HELP_CONTEXT,
            palette_family: PaletteFamily::Primary,
            label_style: Themed::new(theme.dialog_controls.label.normal_style),
            groups: ListBox::with_bounds(
                WidgetId::new(id.0 + Self::GROUPS_OFFSET),
                Rect::new(1, 2, 16, 8),
                COLOR_GROUPS.iter().map(|group| group.name),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            items: ListBox::with_bounds(
                WidgetId::new(id.0 + Self::ITEMS_OFFSET),
                Rect::new(19, 2, 24, 8),
                std::iter::empty::<&str>(),
            )
            .without_divider()
            .with_vertical_scrollbar(),
            fg_r: IntegerInput::with_bounds(
                WidgetId::new(id.0 + Self::FG_R_OFFSET),
                Rect::new(7, 15, 5, 1),
                3,
                0,
                255,
            ),
            fg_g: IntegerInput::with_bounds(
                WidgetId::new(id.0 + Self::FG_G_OFFSET),
                Rect::new(16, 15, 5, 1),
                3,
                0,
                255,
            ),
            fg_b: IntegerInput::with_bounds(
                WidgetId::new(id.0 + Self::FG_B_OFFSET),
                Rect::new(25, 15, 5, 1),
                3,
                0,
                255,
            ),
            bg_r: IntegerInput::with_bounds(
                WidgetId::new(id.0 + Self::BG_R_OFFSET),
                Rect::new(7, 16, 5, 1),
                3,
                0,
                255,
            ),
            bg_g: IntegerInput::with_bounds(
                WidgetId::new(id.0 + Self::BG_G_OFFSET),
                Rect::new(16, 16, 5, 1),
                3,
                0,
                255,
            ),
            bg_b: IntegerInput::with_bounds(
                WidgetId::new(id.0 + Self::BG_B_OFFSET),
                Rect::new(25, 16, 5, 1),
                3,
                0,
                255,
            ),
            buttons: build_color_dialog_buttons(id, bounds.size.width as i32, &captions),
            edited_theme: theme,
            captions,
            width_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(70))
                .with_minimum(62)
                .with_maximum(100),
            height_policy: AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(20)
                .with_maximum(35),
            requested_size: None,
        };
        dialog.arrange_controls();
        let edited_theme = dialog.edited_theme;
        dialog.apply_theme(&edited_theme);
        dialog.sync_items_from_group();
        dialog.sync_rgb_inputs_from_theme();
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
    pub fn with_captions(mut self, captions: ColorDialogCaptions) -> Self {
        self.window = self.window.with_title(captions.title.clone());
        set_button_label(&mut self.buttons, COLOR_APPLY_COMMAND, &captions.apply);
        set_button_label(&mut self.buttons, CommandId::OK, &captions.ok);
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
        self
    }

    #[must_use]
    pub const fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.palette_family = family;
        self
    }

    #[must_use]
    pub fn theme(&self) -> Theme {
        self.edited_theme
    }

    fn current_group_index(&self) -> usize {
        self.groups
            .selected()
            .unwrap_or(0)
            .min(COLOR_GROUPS.len().saturating_sub(1))
    }

    fn current_field(&self) -> Option<ThemeStyleField> {
        let group = COLOR_GROUPS.get(self.current_group_index())?;
        let index = self.items.selected().unwrap_or(0);
        group.fields.get(index).copied()
    }

    fn sync_items_from_group(&mut self) {
        let group = &COLOR_GROUPS[self.current_group_index()];
        let selected = self.current_field().unwrap_or(group.fields[0]);
        self.items.items = group
            .fields
            .iter()
            .map(|field| field.name().to_string())
            .collect();
        self.items.focused_item = group
            .fields
            .iter()
            .position(|field| *field == selected)
            .unwrap_or(0);
        self.items.top_item = 0;
        self.items.horizontal_offset = 0;
        self.items.clamp_state();
    }

    fn sync_rgb_inputs_from_theme(&mut self) {
        let Some(field) = self.current_field() else {
            return;
        };
        let style = field.style(&self.edited_theme);
        let (fr, fg, fb) = rgb_components(style.foreground);
        let (br, bg, bb) = rgb_components(style.background);
        self.fg_r.set_numeric_value(fr as i32);
        self.fg_g.set_numeric_value(fg as i32);
        self.fg_b.set_numeric_value(fb as i32);
        self.bg_r.set_numeric_value(br as i32);
        self.bg_g.set_numeric_value(bg as i32);
        self.bg_b.set_numeric_value(bb as i32);
    }

    fn apply_inputs_to_theme(&mut self) -> EventResult {
        let Some(field) = self.current_field() else {
            return EventResult::ignored();
        };
        let (Some(fr), Some(fg), Some(fb), Some(br), Some(bg), Some(bb)) = (
            self.fg_r.value(),
            self.fg_g.value(),
            self.fg_b.value(),
            self.bg_r.value(),
            self.bg_g.value(),
            self.bg_b.value(),
        ) else {
            return EventResult::handled().with_feedback(FeedbackUpdate::Set(
                Feedback::error("RGB fields must contain values from 0 to 255.")
                    .with_source(self.fg_r.id()),
            ));
        };

        let style = field.style(&self.edited_theme);
        field.set_style(
            &mut self.edited_theme,
            style_with_colors(
                style,
                Color::Rgb(fr as u8, fg as u8, fb as u8),
                Color::Rgb(br as u8, bg as u8, bb as u8),
            ),
        );
        let edited_theme = self.edited_theme;
        self.apply_theme(&edited_theme);
        EventResult::handled()
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme) {
        let context = ControlThemeContext::Dialog(self.palette_family);
        self.window
            .apply_frame_theme(&theme.dialog_frame_theme(self.palette_family));
        let controls = theme.control_themes(context);
        self.label_style.apply_theme(controls.label.normal_style);
        self.groups
            .apply_theme_in_context(theme, context, &controls);
        self.items.apply_theme_in_context(theme, context, &controls);
        self.fg_r.apply_control_theme(&controls);
        self.fg_g.apply_control_theme(&controls);
        self.fg_b.apply_control_theme(&controls);
        self.bg_r.apply_control_theme(&controls);
        self.bg_g.apply_control_theme(&controls);
        self.bg_b.apply_control_theme(&controls);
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
        let width = width_policy.resolve(desktop_bounds.size.width, 62, desktop_bounds.size.width);
        let height =
            height_policy.resolve(desktop_bounds.size.height, 20, desktop_bounds.size.height);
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
        let main_width = width.saturating_sub(15).max(43);
        let groups_width = (main_width * 2 / 5).max(16);
        let items_x = groups_width.saturating_add(3) as i32;
        let items_width = main_width.saturating_sub(groups_width).saturating_sub(3);
        let list_height = height.saturating_sub(10).max(8);
        self.groups.bounds = Rect::new(1, 2, groups_width, list_height);
        self.items.bounds = Rect::new(items_x, 2, items_width, list_height);
        let rgb_y = height.saturating_sub(3) as i32;
        self.fg_r.input_line.bounds = Rect::new(7, rgb_y, 5, 1);
        self.fg_g.input_line.bounds = Rect::new(16, rgb_y, 5, 1);
        self.fg_b.input_line.bounds = Rect::new(25, rgb_y, 5, 1);
        self.bg_r.input_line.bounds = Rect::new(7, rgb_y + 1, 5, 1);
        self.bg_g.input_line.bounds = Rect::new(16, rgb_y + 1, 5, 1);
        self.bg_b.input_line.bounds = Rect::new(25, rgb_y + 1, 5, 1);
        for (index, button) in self.buttons.iter_mut().enumerate() {
            button.bounds = Rect::new(side_x, 2 + index as i32 * 3, 10, 2);
        }
    }

    pub(super) fn contains_id(&self, id: WidgetId) -> bool {
        id == self.id()
            || id == self.groups.id()
            || id == self.items.id()
            || id == self.fg_r.id()
            || id == self.fg_g.id()
            || id == self.fg_b.id()
            || id == self.bg_r.id()
            || id == self.bg_g.id()
            || id == self.bg_b.id()
            || self.buttons.iter().any(|button| button.id() == id)
    }

    pub(super) fn first_focusable(&self) -> Option<WidgetId> {
        Some(self.groups.id())
    }

    pub(super) fn collect_focusable_ids(&self, ids: &mut Vec<WidgetId>) {
        ids.push(self.groups.id());
        ids.push(self.items.id());
        ids.push(self.fg_r.id());
        ids.push(self.fg_g.id());
        ids.push(self.fg_b.id());
        ids.push(self.bg_r.id());
        ids.push(self.bg_g.id());
        ids.push(self.bg_b.id());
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
        if self.contains_id(target) {
            Some(self.help_ctx)
        } else {
            None
        }
    }

    pub(super) fn feedback_for(&self, _target: WidgetId) -> Option<Feedback> {
        None
    }

    fn preview_style(&self) -> Style {
        let Some(field) = self.current_field() else {
            return self.edited_theme.dialog_controls.static_text_style;
        };
        let base = field.style(&self.edited_theme);
        match (
            self.fg_r.value(),
            self.fg_g.value(),
            self.fg_b.value(),
            self.bg_r.value(),
            self.bg_g.value(),
            self.bg_b.value(),
        ) {
            (Some(fr), Some(fg), Some(fb), Some(br), Some(bg), Some(bb)) => style_with_colors(
                base,
                Color::Rgb(fr as u8, fg as u8, fb as u8),
                Color::Rgb(br as u8, bg as u8, bb as u8),
            ),
            _ => base,
        }
    }

    fn draw_preview(
        &self,
        surface: &mut Surface,
        content_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let preview_y = self.groups.bounds.bottom() + 2;
        let preview_width = self
            .items
            .bounds
            .right()
            .saturating_sub(self.groups.bounds.left()) as u16;
        let preview_bounds =
            Rect::new(1, preview_y, preview_width, 2).translate(content_origin.x, content_origin.y);
        let Some(preview_clip) = preview_bounds.intersect(clip) else {
            return;
        };
        let style = self.preview_style();
        for y in preview_bounds.top()..preview_bounds.bottom() {
            for x in preview_bounds.left()..preview_bounds.right() {
                let _ = surface.write_cell(
                    Point::new(x, y),
                    Cell::new(" ", style),
                    surface_origin,
                    preview_clip,
                );
            }
        }
        surface.write_text(
            preview_bounds.origin.offset(1, 0),
            " Sample text 0123 ",
            style,
            surface_origin,
            preview_clip,
        );
        let fg = rgb_components(style.foreground);
        let bg = rgb_components(style.background);
        surface.write_text(
            preview_bounds.origin.offset(1, 1),
            &format!(
                "FG {:03},{:03},{:03}  BG {:03},{:03},{:03}",
                fg.0, fg.1, fg.2, bg.0, bg.1, bg.2
            ),
            style,
            surface_origin,
            preview_clip,
        );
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

        let label_style = self.label_style.resolve();
        surface.write_text(
            content_origin.offset(1, 1),
            &self.captions.groups,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(self.items.bounds.left(), 1),
            &self.captions.items,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(1, self.groups.bounds.bottom() + 1),
            &self.captions.preview,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(1, self.fg_r.bounds().top()),
            &self.captions.foreground,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(4, self.fg_r.bounds().top()),
            &self.captions.red,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(13, self.fg_r.bounds().top()),
            &self.captions.green,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(22, self.fg_r.bounds().top()),
            &self.captions.blue,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(1, self.bg_r.bounds().top()),
            &self.captions.background,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(4, self.bg_r.bounds().top()),
            &self.captions.red,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(13, self.bg_r.bounds().top()),
            &self.captions.green,
            label_style,
            surface_origin,
            content_clip,
        );
        surface.write_text(
            content_origin.offset(22, self.bg_r.bounds().top()),
            &self.captions.blue,
            label_style,
            surface_origin,
            content_clip,
        );

        self.groups.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.items.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.fg_r.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.fg_g.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.fg_b.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.bg_r.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.bg_g.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.bg_b.draw(
            surface,
            content_origin,
            content_clip,
            surface_origin,
            focused,
        );
        self.draw_preview(surface, content_origin, content_clip, surface_origin);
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
        parent_origin: Point,
        clip: Rect,
        focused: Option<WidgetId>,
    ) -> Option<Point> {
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
        self.fg_r
            .text_cursor_position(content_origin, content_clip, focused)
            .or_else(|| {
                self.fg_g
                    .text_cursor_position(content_origin, content_clip, focused)
            })
            .or_else(|| {
                self.fg_b
                    .text_cursor_position(content_origin, content_clip, focused)
            })
            .or_else(|| {
                self.bg_r
                    .text_cursor_position(content_origin, content_clip, focused)
            })
            .or_else(|| {
                self.bg_g
                    .text_cursor_position(content_origin, content_clip, focused)
            })
            .or_else(|| {
                self.bg_b
                    .text_cursor_position(content_origin, content_clip, focused)
            })
    }

    fn route_event_to_target(&mut self, target: WidgetId, event: &Event) -> EventResult {
        if target == self.groups.id() {
            self.groups.route_event_to(target, event)
        } else if target == self.items.id() {
            self.items.route_event_to(target, event)
        } else if target == self.fg_r.id() {
            self.fg_r.route_event_to(target, event)
        } else if target == self.fg_g.id() {
            self.fg_g.route_event_to(target, event)
        } else if target == self.fg_b.id() {
            self.fg_b.route_event_to(target, event)
        } else if target == self.bg_r.id() {
            self.bg_r.route_event_to(target, event)
        } else if target == self.bg_g.id() {
            self.bg_g.route_event_to(target, event)
        } else if target == self.bg_b.id() {
            self.bg_b.route_event_to(target, event)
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
                if result.is_handled() {
                    self.sync_selection_side_effects(target);
                    return result;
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
        self.sync_selection_side_effects(target);
        if let Some(command) = result.command_id() {
            return self.handle_button_command(command);
        }
        result
    }

    fn sync_selection_side_effects(&mut self, target: WidgetId) {
        if target == self.groups.id() {
            self.sync_items_from_group();
            self.sync_rgb_inputs_from_theme();
        } else if target == self.items.id() {
            self.sync_rgb_inputs_from_theme();
        }
    }

    fn handle_button_command(&mut self, command: CommandId) -> EventResult {
        match command {
            COLOR_APPLY_COMMAND => {
                let apply = self.apply_inputs_to_theme();
                if apply.is_handled() && apply.command_id().is_none() && apply.feedback().is_none()
                {
                    EventResult::command(COLOR_APPLY_COMMAND).with_focus(self.items.id())
                } else {
                    apply
                }
            }
            CommandId::OK => {
                let apply = self.apply_inputs_to_theme();
                if apply.is_handled() && apply.command_id().is_none() && apply.feedback().is_none()
                {
                    EventResult::command(CommandId::OK)
                } else {
                    apply
                }
            }
            CommandId::CANCEL => EventResult::command(CommandId::CANCEL),
            _ => EventResult::command(command),
        }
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
            .map(|_| true)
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

        let result = if target == self.groups.id() {
            self.groups
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.items.id() {
            self.items
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.fg_r.id() {
            self.fg_r
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.fg_g.id() {
            self.fg_g
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.fg_b.id() {
            self.fg_b
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.bg_r.id() {
            self.bg_r
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.bg_g.id() {
            self.bg_g
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if target == self.bg_b.id() {
            self.bg_b
                .route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else if let Some(button) = self.buttons.iter_mut().find(|button| button.id() == target) {
            button.route_mouse_event_to(target, mouse, content_origin, content_clip)
        } else {
            EventResult::ignored()
        };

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
        self.groups
            .hit_test(point, content_origin, content_clip)
            .or_else(|| self.items.hit_test(point, content_origin, content_clip))
            .or_else(|| self.fg_r.hit_test(point, content_origin, content_clip))
            .or_else(|| self.fg_g.hit_test(point, content_origin, content_clip))
            .or_else(|| self.fg_b.hit_test(point, content_origin, content_clip))
            .or_else(|| self.bg_r.hit_test(point, content_origin, content_clip))
            .or_else(|| self.bg_g.hit_test(point, content_origin, content_clip))
            .or_else(|| self.bg_b.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
            })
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
        self.groups
            .hit_test(point, content_origin, content_clip)
            .or_else(|| self.items.hit_test(point, content_origin, content_clip))
            .or_else(|| self.fg_r.hit_test(point, content_origin, content_clip))
            .or_else(|| self.fg_g.hit_test(point, content_origin, content_clip))
            .or_else(|| self.fg_b.hit_test(point, content_origin, content_clip))
            .or_else(|| self.bg_r.hit_test(point, content_origin, content_clip))
            .or_else(|| self.bg_g.hit_test(point, content_origin, content_clip))
            .or_else(|| self.bg_b.hit_test(point, content_origin, content_clip))
            .or_else(|| {
                self.buttons
                    .iter()
                    .find_map(|button| button.hit_test(point, content_origin, content_clip))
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
        if target == self.fg_r.id()
            || target == self.fg_g.id()
            || target == self.fg_b.id()
            || target == self.bg_r.id()
            || target == self.bg_g.id()
            || target == self.bg_b.id()
        {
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

    pub(super) fn apply_focus_change(
        &mut self,
        previous: Option<WidgetId>,
        current: Option<WidgetId>,
    ) {
        for input in [
            &mut self.fg_r,
            &mut self.fg_g,
            &mut self.fg_b,
            &mut self.bg_r,
            &mut self.bg_g,
            &mut self.bg_b,
        ] {
            if previous == Some(input.id()) {
                input.input_line.set_focus_state(false);
            }
            if current == Some(input.id()) {
                input.input_line.set_focus_state(true);
            }
        }
    }
}

fn build_color_dialog_buttons(
    id: WidgetId,
    dialog_width: i32,
    captions: &ColorDialogCaptions,
) -> Vec<Button> {
    let button_defs = [
        (
            captions.apply.as_str(),
            COLOR_APPLY_COMMAND,
            ButtonRole::Normal,
            2,
        ),
        (captions.ok.as_str(), CommandId::OK, ButtonRole::Default, 5),
        (
            captions.cancel.as_str(),
            CommandId::CANCEL,
            ButtonRole::Cancel,
            8,
        ),
    ];
    button_defs
        .into_iter()
        .enumerate()
        .map(|(index, (label, command, role, line))| {
            let mut button = Button::with_bounds(
                WidgetId::new(id.0 + ColorDialog::BUTTON_BASE_OFFSET + index as u64),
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

use crate::core::{
    AxisConstraints, Cell, Color, ControlThemeSet, MeasureContext, Point, Rect, SizeConstraints,
    Style, Surface, Theme, ThemeMode, terminal_cell_width,
};

use super::{HC_NO_CONTEXT, HelpContext, Themed, WidgetId, colored_text_dos_style};

fn wrapped_static_text_lines(text: &str, width: usize) -> Vec<(String, bool)> {
    if width == 0 {
        return Vec::new();
    }

    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        let raw_line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let (centered, mut remaining) = if let Some(stripped) = raw_line.strip_prefix('\u{3}') {
            (true, stripped.trim_end())
        } else {
            (false, raw_line.trim_end())
        };

        if remaining.is_empty() {
            lines.push((String::new(), centered));
            continue;
        }

        while !remaining.is_empty() {
            let char_count = remaining.chars().count();
            if char_count <= width {
                lines.push((remaining.to_string(), centered));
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

            lines.push((remaining[..break_at].trim_end().to_string(), centered));
            remaining = remaining[break_at..].trim_start();
        }
    }

    lines
}

fn centered_text_x(bounds: Rect, text: &str, centered: bool) -> i32 {
    let width = bounds.size.width as usize;
    let line_width = text.chars().count();
    if centered && line_width < width {
        bounds.left() + ((width - line_width) / 2) as i32
    } else {
        bounds.left()
    }
}

fn clear_bounds(
    surface: &mut Surface,
    bounds: Rect,
    style: Style,
    surface_origin: Point,
    clip: Rect,
) {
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

/// A simple passive text widget.
///
/// Free Vision uses `TStaticText` for non-interactive text inside windows and
/// dialogs. Keeping it separate from `Label` avoids accidentally attaching
/// dialog-style focus/mnemonic behavior to ordinary window content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticText {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    text: String,
    style: Themed<Style>,
}

impl StaticText {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, text: impl Into<String>) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            text: text.into(),
            style: Themed::new(theme.desktop_controls.label.normal_style),
        }
    }

    /// Creates text whose geometry is assigned by its parent layout.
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
    pub fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn layout_constraints(&self, context: MeasureContext) -> SizeConstraints {
        let preferred_width = self
            .text
            .split('\n')
            .map(terminal_cell_width)
            .max()
            .unwrap_or(0)
            .min(u16::MAX as usize) as u16;
        let measured_width = preferred_width
            .min(context.available.width)
            .max(u16::from(preferred_width > 0));
        let measured_height = wrapped_static_text_lines(&self.text, usize::from(measured_width))
            .len()
            .min(u16::MAX as usize) as u16;
        SizeConstraints::new(
            AxisConstraints::new(
                1.min(preferred_width),
                preferred_width,
                Some(preferred_width),
            ),
            AxisConstraints::fixed(measured_height.max(1)),
        )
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

    pub fn set_text(&mut self, text: impl Into<String>) -> bool {
        let text = text.into();
        if self.text == text {
            return false;
        }
        self.text = text;
        true
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.static_text_style);
    }

    fn wrapped_lines(&self, width: usize) -> Vec<(String, bool)> {
        wrapped_static_text_lines(&self.text, width)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.style.resolve();

        clear_bounds(
            surface,
            absolute_bounds,
            style,
            surface_origin,
            clipped_bounds,
        );

        for (line_index, (line, centered)) in self
            .wrapped_lines(absolute_bounds.size.width as usize)
            .into_iter()
            .enumerate()
        {
            let y = absolute_bounds.top() + line_index as i32;
            if y >= absolute_bounds.bottom() {
                break;
            }

            surface.write_text(
                Point::new(centered_text_x(absolute_bounds, &line, centered), y),
                &line,
                style,
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// A dynamic formatted text view modeled after FV's `TParamText`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamTextArg {
    Int(i64),
    UInt(u64),
    Str(String),
    Char(char),
}

impl ParamTextArg {
    fn format_for(&self, spec: char) -> String {
        match spec {
            'd' | 'i' => match self {
                Self::Int(value) => value.to_string(),
                Self::UInt(value) => value.to_string(),
                Self::Str(value) => value.clone(),
                Self::Char(value) => value.to_string(),
            },
            'u' => match self {
                Self::Int(value) => (*value).max(0).to_string(),
                Self::UInt(value) => value.to_string(),
                Self::Str(value) => value.clone(),
                Self::Char(value) => (*value as u32).to_string(),
            },
            'x' => match self {
                Self::Int(value) => format!("{:x}", *value),
                Self::UInt(value) => format!("{:x}", *value),
                Self::Str(value) => value.clone(),
                Self::Char(value) => format!("{:x}", *value as u32),
            },
            'X' => match self {
                Self::Int(value) => format!("{:X}", *value),
                Self::UInt(value) => format!("{:X}", *value),
                Self::Str(value) => value.clone(),
                Self::Char(value) => format!("{:X}", *value as u32),
            },
            'c' => match self {
                Self::Char(value) => value.to_string(),
                Self::Int(value) => char::from_u32(*value as u32).unwrap_or('?').to_string(),
                Self::UInt(value) => char::from_u32(*value as u32).unwrap_or('?').to_string(),
                Self::Str(value) => value.chars().next().unwrap_or('?').to_string(),
            },
            's' => match self {
                Self::Str(value) => value.clone(),
                Self::Int(value) => value.to_string(),
                Self::UInt(value) => value.to_string(),
                Self::Char(value) => value.to_string(),
            },
            _ => self.format_for('s'),
        }
    }
}

impl From<i32> for ParamTextArg {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<i64> for ParamTextArg {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u32> for ParamTextArg {
    fn from(value: u32) -> Self {
        Self::UInt(u64::from(value))
    }
}

impl From<u64> for ParamTextArg {
    fn from(value: u64) -> Self {
        Self::UInt(value)
    }
}

impl From<String> for ParamTextArg {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<&str> for ParamTextArg {
    fn from(value: &str) -> Self {
        Self::Str(value.to_string())
    }
}

impl From<char> for ParamTextArg {
    fn from(value: char) -> Self {
        Self::Char(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamText {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    format: String,
    params: Vec<ParamTextArg>,
    style: Themed<Style>,
}

impl ParamText {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect, format: impl Into<String>) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            format: format.into(),
            params: Vec::new(),
            style: Themed::new(theme.desktop_controls.label.normal_style),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, format: impl Into<String>) -> Self {
        Self::with_bounds(id, Rect::default(), format)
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
    pub fn with_params<I, T>(mut self, params: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<ParamTextArg>,
    {
        self.set_params(params);
        self
    }

    pub fn set_params<I, T>(&mut self, params: I) -> bool
    where
        I: IntoIterator<Item = T>,
        T: Into<ParamTextArg>,
    {
        let params = params.into_iter().map(Into::into).collect::<Vec<_>>();
        let changed = self.params != params;
        self.params = params;
        changed
    }

    #[must_use]
    pub fn formatted_text(&self) -> String {
        let mut output = String::new();
        let mut chars = self.format.chars();
        let mut param_index = 0usize;

        while let Some(ch) = chars.next() {
            if ch != '%' {
                output.push(ch);
                continue;
            }

            match chars.next() {
                Some('%') => output.push('%'),
                Some(spec @ ('d' | 'i' | 'u' | 'x' | 'X' | 's' | 'c')) => {
                    if let Some(arg) = self.params.get(param_index) {
                        output.push_str(&arg.format_for(spec));
                    } else {
                        output.push('%');
                        output.push(spec);
                    }
                    param_index = param_index.saturating_add(1);
                }
                Some(other) => {
                    output.push('%');
                    output.push(other);
                }
                None => output.push('%'),
            }
        }

        output
    }

    pub(super) fn apply_control_theme(&mut self, controls: &ControlThemeSet) {
        self.style.apply_theme(controls.static_text_style);
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.style.resolve();

        clear_bounds(
            surface,
            absolute_bounds,
            style,
            surface_origin,
            clipped_bounds,
        );

        for (line_index, (line, centered)) in
            wrapped_static_text_lines(&self.formatted_text(), absolute_bounds.size.width as usize)
                .into_iter()
                .enumerate()
        {
            let y = absolute_bounds.top() + line_index as i32;
            if y >= absolute_bounds.bottom() {
                break;
            }

            surface.write_text(
                Point::new(centered_text_x(absolute_bounds, &line, centered), y),
                &line,
                style,
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

/// FV-style `TStaticText` variant with an explicit DOS color attribute.
///
/// In color mode this ignores the normal palette slot and renders with the
/// caller-provided attribute. In monochrome and black/white modes it behaves
/// like ordinary `StaticText`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColoredTextColorSpec {
    DosAttribute(u8),
    Style(Style),
}

#[derive(Debug, Clone)]
pub struct ColoredText {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    text: String,
    color_spec: ColoredTextColorSpec,
    fallback_style: Themed<Style>,
    theme_mode: ThemeMode,
}

impl ColoredText {
    #[must_use]
    pub(crate) fn with_bounds(
        id: WidgetId,
        bounds: Rect,
        text: impl Into<String>,
        attribute: u8,
    ) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            text: text.into(),
            color_spec: ColoredTextColorSpec::DosAttribute(attribute),
            fallback_style: Themed::new(theme.desktop_controls.static_text_style),
            theme_mode: theme.mode,
        }
    }
    #[must_use]
    pub fn new(id: WidgetId, text: impl Into<String>, attribute: u8) -> Self {
        Self::with_bounds(id, Rect::default(), text, attribute)
    }

    #[must_use]
    pub(crate) fn with_bounds_and_style(
        id: WidgetId,
        bounds: Rect,
        text: impl Into<String>,
        style: Style,
    ) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: HC_NO_CONTEXT,
            text: text.into(),
            color_spec: ColoredTextColorSpec::Style(style),
            fallback_style: Themed::new(theme.desktop_controls.static_text_style),
            theme_mode: theme.mode,
        }
    }

    #[must_use]
    pub fn new_with_style(id: WidgetId, text: impl Into<String>, style: Style) -> Self {
        Self::with_bounds_and_style(id, Rect::default(), text, style)
    }

    #[must_use]
    pub(crate) fn with_bounds_and_colors(
        id: WidgetId,
        bounds: Rect,
        text: impl Into<String>,
        foreground: Color,
        background: Color,
    ) -> Self {
        Self::with_bounds_and_style(id, bounds, text, Style::new(foreground, background))
    }

    #[must_use]
    pub fn new_with_colors(
        id: WidgetId,
        text: impl Into<String>,
        foreground: Color,
        background: Color,
    ) -> Self {
        Self::with_bounds_and_colors(id, Rect::default(), text, foreground, background)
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
    pub const fn with_dos_attribute(mut self, attribute: u8) -> Self {
        self.color_spec = ColoredTextColorSpec::DosAttribute(attribute);
        self
    }

    #[must_use]
    pub const fn with_style(mut self, style: Style) -> Self {
        self.color_spec = ColoredTextColorSpec::Style(style);
        self
    }

    #[must_use]
    pub const fn with_colors(mut self, foreground: Color, background: Color) -> Self {
        self.color_spec = ColoredTextColorSpec::Style(Style::new(foreground, background));
        self
    }

    pub(super) fn apply_theme(&mut self, theme: &Theme, controls: &ControlThemeSet) {
        self.fallback_style.apply_theme(controls.static_text_style);
        self.theme_mode = theme.mode;
    }

    fn style(&self) -> Style {
        match self.color_spec {
            ColoredTextColorSpec::DosAttribute(attribute) => {
                if self.theme_mode == ThemeMode::Color {
                    colored_text_dos_style(attribute)
                } else {
                    self.fallback_style.resolve()
                }
            }
            ColoredTextColorSpec::Style(style) => style,
        }
    }

    fn wrapped_lines(&self, width: usize) -> Vec<(String, bool)> {
        wrapped_static_text_lines(&self.text, width)
    }

    pub(super) fn draw(
        &self,
        surface: &mut Surface,
        parent_origin: Point,
        clip: Rect,
        surface_origin: Point,
    ) {
        let absolute_bounds = self.bounds.translate(parent_origin.x, parent_origin.y);
        let Some(clipped_bounds) = absolute_bounds.intersect(clip) else {
            return;
        };
        let style = self.style();
        let width = absolute_bounds.size.width as usize;

        clear_bounds(
            surface,
            absolute_bounds,
            style,
            surface_origin,
            clipped_bounds,
        );

        for (line_index, (line, centered)) in self.wrapped_lines(width).into_iter().enumerate() {
            let y = absolute_bounds.top() + line_index as i32;
            if y >= absolute_bounds.bottom() {
                break;
            }
            surface.write_text(
                Point::new(centered_text_x(absolute_bounds, &line, centered), y),
                &line,
                style,
                surface_origin,
                clipped_bounds,
            );
        }
    }
}

use std::{path::Path, time::SystemTime};

use crate::core::{Cell, ControlThemeSet, Point, Rect, Style, Surface, Theme};

use super::{HelpContext, NO_HELP_CONTEXT, Themed, WidgetId};

#[derive(Debug, Clone)]
pub(super) struct FileDialogEntry {
    pub(super) name: String,
    pub(super) is_dir: bool,
    pub(super) size: u64,
    pub(super) modified: Option<SystemTime>,
}

impl FileDialogEntry {
    pub(super) fn display_name(&self) -> String {
        if self.is_dir {
            format!("{}/", self.name)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileInfoPane {
    id: WidgetId,
    pub(super) bounds: Rect,
    help_ctx: HelpContext,
    path: String,
    summary: String,
    style: Themed<Style>,
}

impl FileInfoPane {
    #[must_use]
    pub(crate) fn with_bounds(id: WidgetId, bounds: Rect) -> Self {
        let theme = Theme::default();
        Self {
            id,
            bounds,
            help_ctx: NO_HELP_CONTEXT,
            path: String::new(),
            summary: String::new(),
            style: Themed::new(theme.dialog_controls.file_info_pane_style),
        }
    }
    #[must_use]
    pub fn new(id: WidgetId) -> Self {
        Self::with_bounds(id, Rect::default())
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

    pub(super) fn apply_theme(&mut self, controls: &ControlThemeSet) {
        // FVision gives the file-info pane its own palette slot (`CInfoPane`)
        // instead of borrowing another dialog control family.
        self.style.apply_theme(controls.file_info_pane_style);
    }

    pub(super) fn update(
        &mut self,
        directory: &Path,
        wildcard: &str,
        selected: Option<&FileDialogEntry>,
    ) {
        self.path = shrink_middle(
            &format!("{}{}", directory.display(), wildcard_suffix(wildcard)),
            self.bounds.size.width.saturating_sub(1) as usize,
        );
        self.summary = selected.map(file_entry_summary).unwrap_or_default();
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
    let seconds = libc::time_t::try_from(duration.as_secs()).ok()?;
    unsafe {
        // SAFETY: `seconds` is a valid `time_t` value and `local` is writable
        // storage for `localtime_r`; on null return we do not read it.
        let mut local = MaybeUninit::<libc::tm>::uninit();
        if libc::localtime_r(&seconds, local.as_mut_ptr()).is_null() {
            return None;
        }
        // SAFETY: successful `localtime_r` fully initialized `local`.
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

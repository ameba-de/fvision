use crate::core::{CM_CANCEL, CM_STATUS_PAUSE, CM_STATUS_RESUME, PaletteFamily, Rect};

use super::{
    Button, ButtonRole, Dialog, HelpContext, SD_CANCEL_BUTTON, SD_PAUSE_BUTTON, SD_RESUME_BUTTON,
    StaticText, StatusDialogFlags, WidgetId, WidgetNode,
};

/// Translatable built-in button captions for FV status dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDialogCaptions {
    pub cancel: String,
    pub pause: String,
    pub resume: String,
}

impl Default for StatusDialogCaptions {
    fn default() -> Self {
        Self {
            cancel: "Cancel".into(),
            pause: "~P~ause".into(),
            resume: "~R~esume".into(),
        }
    }
}

impl StatusDialogCaptions {
    #[must_use]
    pub fn with_cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }

    #[must_use]
    pub fn with_pause(mut self, label: impl Into<String>) -> Self {
        self.pause = label.into();
        self
    }

    #[must_use]
    pub fn with_resume(mut self, label: impl Into<String>) -> Self {
        self.resume = label.into();
        self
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
    pub(super) dialog: Dialog,
}

impl StatusDialog {
    const BUTTON_BASE_OFFSET: u64 = 20;

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        flags: StatusDialogFlags,
    ) -> Self {
        Self::with_widget_ids(id, title, bounds, id.child(Self::BUTTON_BASE_OFFSET), flags)
    }

    #[must_use]
    pub fn with_widget_ids(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        button_id_base: WidgetId,
        flags: StatusDialogFlags,
    ) -> Self {
        let mut dialog = Dialog::new(id, title, bounds);
        Self::insert_standard_buttons(
            &mut dialog,
            button_id_base,
            flags,
            &StatusDialogCaptions::default(),
        );
        Self { dialog }
    }

    fn insert_standard_buttons(
        dialog: &mut Dialog,
        button_id_base: WidgetId,
        flags: StatusDialogFlags,
        captions: &StatusDialogCaptions,
    ) {
        let mut labels = Vec::new();
        if (flags & SD_CANCEL_BUTTON) != 0 {
            labels.push((captions.cancel.as_str(), CM_CANCEL, ButtonRole::Cancel));
        }
        if (flags & SD_PAUSE_BUTTON) != 0 {
            labels.push((captions.pause.as_str(), CM_STATUS_PAUSE, ButtonRole::Normal));
        }
        if (flags & SD_RESUME_BUTTON) != 0 {
            labels.push((
                captions.resume.as_str(),
                CM_STATUS_RESUME,
                ButtonRole::Normal,
            ));
        }
        if labels.is_empty() {
            return;
        }

        let width = dialog.bounds().size.width as i32;
        // Child coordinates are relative to the inner dialog content area, so
        // the FV helper row needs to sit one line higher than the raw
        // `Size.Y - 3` formula to keep the full button body and shadow visible.
        let y = dialog.bounds().size.height as i32 - 4;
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
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: StatusDialogCaptions) -> Self {
        for child in &mut self.dialog.window.children {
            if let WidgetNode::Button(button) = child {
                match button.command() {
                    CM_CANCEL => button.label = captions.cancel.clone(),
                    CM_STATUS_PAUSE => button.label = captions.pause.clone(),
                    CM_STATUS_RESUME => button.label = captions.resume.clone(),
                    _ => {}
                }
            }
        }
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.dialog = self.dialog.with_palette_family(family);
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
    pub(super) dialog: StatusDialog,
}

impl StatusMessageDialog {
    const MESSAGE_OFFSET: u64 = 1;

    #[must_use]
    pub fn new(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        flags: StatusDialogFlags,
        message: impl Into<String>,
    ) -> Self {
        Self::with_widget_ids(
            id,
            title,
            bounds,
            id.child(StatusDialog::BUTTON_BASE_OFFSET),
            flags,
            id.child(Self::MESSAGE_OFFSET),
            message,
        )
    }

    #[must_use]
    pub fn with_widget_ids(
        id: WidgetId,
        title: impl Into<String>,
        bounds: Rect,
        button_id_base: WidgetId,
        flags: StatusDialogFlags,
        message_id: WidgetId,
        message: impl Into<String>,
    ) -> Self {
        let dialog = StatusDialog::with_widget_ids(id, title, bounds, button_id_base, flags)
            .with_child(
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

    #[must_use]
    pub fn title(&self) -> &str {
        self.dialog.title()
    }

    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.dialog = self.dialog.with_title(title);
        self
    }

    #[must_use]
    pub fn with_captions(mut self, captions: StatusDialogCaptions) -> Self {
        self.dialog = self.dialog.with_captions(captions);
        self
    }

    #[must_use]
    pub fn with_help_ctx(mut self, help_ctx: HelpContext) -> Self {
        self.dialog = self.dialog.with_help_ctx(help_ctx);
        self
    }

    #[must_use]
    pub fn with_palette_family(mut self, family: PaletteFamily) -> Self {
        self.dialog = self.dialog.with_palette_family(family);
        self
    }
}

impl From<StatusMessageDialog> for WidgetNode {
    fn from(value: StatusMessageDialog) -> Self {
        value.dialog.into()
    }
}

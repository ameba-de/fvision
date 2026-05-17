use crate::core::{Color, Style, Theme};

pub(super) fn rgb_components(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Indexed(index) => match index & 0x0F {
            0x0 => (0x00, 0x00, 0x00),
            0x1 => (0xAA, 0x00, 0x00),
            0x2 => (0x00, 0xAA, 0x00),
            0x3 => (0xAA, 0x55, 0x00),
            0x4 => (0x00, 0x00, 0xAA),
            0x5 => (0xAA, 0x00, 0xAA),
            0x6 => (0x00, 0xAA, 0xAA),
            0x7 => (0xAA, 0xAA, 0xAA),
            0x8 => (0x55, 0x55, 0x55),
            0x9 => (0xFF, 0x55, 0x55),
            0xA => (0x55, 0xFF, 0x55),
            0xB => (0xFF, 0xFF, 0x55),
            0xC => (0x55, 0x55, 0xFF),
            0xD => (0xFF, 0x55, 0xFF),
            0xE => (0x55, 0xFF, 0xFF),
            _ => (0xFF, 0xFF, 0xFF),
        },
        Color::Default => (0x00, 0x00, 0x00),
    }
}

pub(super) fn style_with_colors(style: Style, foreground: Color, background: Color) -> Style {
    Style {
        foreground,
        background,
        bold: style.bold,
        underline: style.underline,
        reverse: style.reverse,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ThemeStyleField {
    DesktopBackground,
    DesktopStaticText,
    DesktopInputNormal,
    DesktopInputSelection,
    WindowFrameActive,
    WindowFrameInactive,
    WindowTitleActive,
    WindowContentActive,
    WindowEditorNormal,
    WindowEditorSelection,
    WindowListNormal,
    WindowListFocused,
    DialogFrameActive,
    DialogIconActive,
    DialogTitleActive,
    DialogStaticText,
    DialogInputNormal,
    DialogInputSelection,
    DialogHistoryArrow,
    DialogHistorySide,
    DialogListNormal,
    DialogListFocused,
    DialogListSelected,
    DialogButtonNormal,
    DialogButtonDefault,
    DialogButtonHotkey,
    MenuBarNormal,
    MenuBarHotkey,
    MenuBarSelected,
    MenuPopupNormal,
    MenuPopupHotkey,
    MenuPopupSelected,
    StatusNormal,
    StatusHotkey,
    StatusSelected,
    ScrollTrack,
    ScrollArrow,
    ScrollThumb,
}

impl ThemeStyleField {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::DesktopBackground => "Background",
            Self::DesktopStaticText => "Text",
            Self::DesktopInputNormal => "Input normal",
            Self::DesktopInputSelection => "Input selection",
            Self::WindowFrameActive => "Frame active",
            Self::WindowFrameInactive => "Frame inactive",
            Self::WindowTitleActive => "Title active",
            Self::WindowContentActive => "Content active",
            Self::WindowEditorNormal => "Editor normal",
            Self::WindowEditorSelection => "Editor selection",
            Self::WindowListNormal => "List normal",
            Self::WindowListFocused => "List focused",
            Self::DialogFrameActive => "Frame active",
            Self::DialogIconActive => "Frame icon",
            Self::DialogTitleActive => "Title active",
            Self::DialogStaticText => "Text",
            Self::DialogInputNormal => "Input normal",
            Self::DialogInputSelection => "Input selection",
            Self::DialogHistoryArrow => "History arrow",
            Self::DialogHistorySide => "History side",
            Self::DialogListNormal => "List normal",
            Self::DialogListFocused => "List focused",
            Self::DialogListSelected => "List selected",
            Self::DialogButtonNormal => "Button normal",
            Self::DialogButtonDefault => "Button default",
            Self::DialogButtonHotkey => "Button hotkey",
            Self::MenuBarNormal => "Bar normal",
            Self::MenuBarHotkey => "Bar hotkey",
            Self::MenuBarSelected => "Bar selected",
            Self::MenuPopupNormal => "Popup normal",
            Self::MenuPopupHotkey => "Popup hotkey",
            Self::MenuPopupSelected => "Popup selected",
            Self::StatusNormal => "Status normal",
            Self::StatusHotkey => "Status hotkey",
            Self::StatusSelected => "Status selected",
            Self::ScrollTrack => "Track",
            Self::ScrollArrow => "Arrow",
            Self::ScrollThumb => "Thumb",
        }
    }

    pub(super) fn style(self, theme: &Theme) -> Style {
        match self {
            Self::DesktopBackground => theme.background_style,
            Self::DesktopStaticText => theme.desktop_controls.static_text_style,
            Self::DesktopInputNormal => theme.desktop_controls.input_line.normal_style,
            Self::DesktopInputSelection => theme.desktop_controls.input_line.selection_style,
            Self::WindowFrameActive => theme.window.active_frame_style,
            Self::WindowFrameInactive => theme.window.inactive_frame_style,
            Self::WindowTitleActive => theme.window.active_title_style,
            Self::WindowContentActive => theme.window.active_content_style,
            Self::WindowEditorNormal => theme.window_controls.editor.normal_style,
            Self::WindowEditorSelection => theme.window_controls.editor.selection_style,
            Self::WindowListNormal => theme.window_controls.list_viewer.normal_style,
            Self::WindowListFocused => theme.window_controls.list_viewer.focused_style,
            Self::DialogFrameActive => theme.dialog.active_frame_style,
            Self::DialogIconActive => theme.dialog.active_icon_style,
            Self::DialogTitleActive => theme.dialog.active_title_style,
            Self::DialogStaticText => theme.dialog_controls.static_text_style,
            Self::DialogInputNormal => theme.dialog_controls.input_line.normal_style,
            Self::DialogInputSelection => theme.dialog_controls.input_line.selection_style,
            Self::DialogHistoryArrow => theme.dialog_controls.history.arrow_style,
            Self::DialogHistorySide => theme.dialog_controls.history.side_style,
            Self::DialogListNormal => theme.dialog_controls.list_viewer.normal_style,
            Self::DialogListFocused => theme.dialog_controls.list_viewer.focused_style,
            Self::DialogListSelected => theme.dialog_controls.list_viewer.selected_style,
            Self::DialogButtonNormal => theme.dialog_controls.button.normal_style,
            Self::DialogButtonDefault => theme.dialog_controls.button.default_style,
            Self::DialogButtonHotkey => theme.dialog_controls.button.hotkey_style,
            Self::MenuBarNormal => theme.menu_bar.normal_style,
            Self::MenuBarHotkey => theme.menu_bar.normal_hotkey_style,
            Self::MenuBarSelected => theme.menu_bar.selected_style,
            Self::MenuPopupNormal => theme.menu_popup.normal_style,
            Self::MenuPopupHotkey => theme.menu_popup.normal_hotkey_style,
            Self::MenuPopupSelected => theme.menu_popup.selected_style,
            Self::StatusNormal => theme.status_line.normal_style,
            Self::StatusHotkey => theme.status_line.normal_hotkey_style,
            Self::StatusSelected => theme.status_line.selected_style,
            Self::ScrollTrack => theme.scrollbar.track_style,
            Self::ScrollArrow => theme.scrollbar.arrow_style,
            Self::ScrollThumb => theme.scrollbar.thumb_style,
        }
    }

    pub(super) fn set_style(self, theme: &mut Theme, style: Style) {
        match self {
            Self::DesktopBackground => theme.background_style = style,
            Self::DesktopStaticText => theme.desktop_controls.static_text_style = style,
            Self::DesktopInputNormal => theme.desktop_controls.input_line.normal_style = style,
            Self::DesktopInputSelection => {
                theme.desktop_controls.input_line.selection_style = style;
            }
            Self::WindowFrameActive => theme.window.active_frame_style = style,
            Self::WindowFrameInactive => theme.window.inactive_frame_style = style,
            Self::WindowTitleActive => theme.window.active_title_style = style,
            Self::WindowContentActive => theme.window.active_content_style = style,
            Self::WindowEditorNormal => theme.window_controls.editor.normal_style = style,
            Self::WindowEditorSelection => theme.window_controls.editor.selection_style = style,
            Self::WindowListNormal => theme.window_controls.list_viewer.normal_style = style,
            Self::WindowListFocused => theme.window_controls.list_viewer.focused_style = style,
            Self::DialogFrameActive => theme.dialog.active_frame_style = style,
            Self::DialogIconActive => theme.dialog.active_icon_style = style,
            Self::DialogTitleActive => theme.dialog.active_title_style = style,
            Self::DialogStaticText => theme.dialog_controls.static_text_style = style,
            Self::DialogInputNormal => theme.dialog_controls.input_line.normal_style = style,
            Self::DialogInputSelection => theme.dialog_controls.input_line.selection_style = style,
            Self::DialogHistoryArrow => theme.dialog_controls.history.arrow_style = style,
            Self::DialogHistorySide => theme.dialog_controls.history.side_style = style,
            Self::DialogListNormal => theme.dialog_controls.list_viewer.normal_style = style,
            Self::DialogListFocused => theme.dialog_controls.list_viewer.focused_style = style,
            Self::DialogListSelected => theme.dialog_controls.list_viewer.selected_style = style,
            Self::DialogButtonNormal => theme.dialog_controls.button.normal_style = style,
            Self::DialogButtonDefault => theme.dialog_controls.button.default_style = style,
            Self::DialogButtonHotkey => theme.dialog_controls.button.hotkey_style = style,
            Self::MenuBarNormal => theme.menu_bar.normal_style = style,
            Self::MenuBarHotkey => theme.menu_bar.normal_hotkey_style = style,
            Self::MenuBarSelected => theme.menu_bar.selected_style = style,
            Self::MenuPopupNormal => theme.menu_popup.normal_style = style,
            Self::MenuPopupHotkey => theme.menu_popup.normal_hotkey_style = style,
            Self::MenuPopupSelected => theme.menu_popup.selected_style = style,
            Self::StatusNormal => theme.status_line.normal_style = style,
            Self::StatusHotkey => theme.status_line.normal_hotkey_style = style,
            Self::StatusSelected => theme.status_line.selected_style = style,
            Self::ScrollTrack => theme.scrollbar.track_style = style,
            Self::ScrollArrow => theme.scrollbar.arrow_style = style,
            Self::ScrollThumb => theme.scrollbar.thumb_style = style,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ColorFieldGroup {
    pub(super) name: &'static str,
    pub(super) fields: &'static [ThemeStyleField],
}

const COLOR_GROUP_DESKTOP: &[ThemeStyleField] = &[
    ThemeStyleField::DesktopBackground,
    ThemeStyleField::DesktopStaticText,
    ThemeStyleField::DesktopInputNormal,
    ThemeStyleField::DesktopInputSelection,
];
const COLOR_GROUP_WINDOW: &[ThemeStyleField] = &[
    ThemeStyleField::WindowFrameActive,
    ThemeStyleField::WindowFrameInactive,
    ThemeStyleField::WindowTitleActive,
    ThemeStyleField::WindowContentActive,
    ThemeStyleField::WindowEditorNormal,
    ThemeStyleField::WindowEditorSelection,
    ThemeStyleField::WindowListNormal,
    ThemeStyleField::WindowListFocused,
];
const COLOR_GROUP_DIALOG: &[ThemeStyleField] = &[
    ThemeStyleField::DialogFrameActive,
    ThemeStyleField::DialogIconActive,
    ThemeStyleField::DialogTitleActive,
    ThemeStyleField::DialogStaticText,
    ThemeStyleField::DialogInputNormal,
    ThemeStyleField::DialogInputSelection,
    ThemeStyleField::DialogHistoryArrow,
    ThemeStyleField::DialogHistorySide,
    ThemeStyleField::DialogListNormal,
    ThemeStyleField::DialogListFocused,
    ThemeStyleField::DialogListSelected,
    ThemeStyleField::DialogButtonNormal,
    ThemeStyleField::DialogButtonDefault,
    ThemeStyleField::DialogButtonHotkey,
];
const COLOR_GROUP_MENU: &[ThemeStyleField] = &[
    ThemeStyleField::MenuBarNormal,
    ThemeStyleField::MenuBarHotkey,
    ThemeStyleField::MenuBarSelected,
    ThemeStyleField::MenuPopupNormal,
    ThemeStyleField::MenuPopupHotkey,
    ThemeStyleField::MenuPopupSelected,
];
const COLOR_GROUP_STATUS: &[ThemeStyleField] = &[
    ThemeStyleField::StatusNormal,
    ThemeStyleField::StatusHotkey,
    ThemeStyleField::StatusSelected,
];
const COLOR_GROUP_SCROLLBAR: &[ThemeStyleField] = &[
    ThemeStyleField::ScrollTrack,
    ThemeStyleField::ScrollArrow,
    ThemeStyleField::ScrollThumb,
];

pub(super) const COLOR_GROUPS: &[ColorFieldGroup] = &[
    ColorFieldGroup {
        name: "Desktop",
        fields: COLOR_GROUP_DESKTOP,
    },
    ColorFieldGroup {
        name: "Windows",
        fields: COLOR_GROUP_WINDOW,
    },
    ColorFieldGroup {
        name: "Dialogs",
        fields: COLOR_GROUP_DIALOG,
    },
    ColorFieldGroup {
        name: "Menus",
        fields: COLOR_GROUP_MENU,
    },
    ColorFieldGroup {
        name: "Status",
        fields: COLOR_GROUP_STATUS,
    },
    ColorFieldGroup {
        name: "Scrollbars",
        fields: COLOR_GROUP_SCROLLBAR,
    },
];

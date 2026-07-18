use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Write};
use std::mem::{self, MaybeUninit};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    COLORREF, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Console::{
    BACKGROUND_BLUE, BACKGROUND_GREEN, BACKGROUND_INTENSITY, BACKGROUND_RED, CHAR_INFO,
    CHAR_INFO_0, COMMON_LVB_UNDERSCORE, CONSOLE_CURSOR_INFO, CONSOLE_SCREEN_BUFFER_INFO,
    CONSOLE_SCREEN_BUFFER_INFOEX, COORD, ENABLE_ECHO_INPUT, ENABLE_EXTENDED_FLAGS,
    ENABLE_LINE_INPUT, ENABLE_MOUSE_INPUT, ENABLE_PROCESSED_INPUT, ENABLE_PROCESSED_OUTPUT,
    ENABLE_QUICK_EDIT_MODE, ENABLE_VIRTUAL_TERMINAL_INPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    ENABLE_WINDOW_INPUT, FOCUS_EVENT, FOREGROUND_BLUE, FOREGROUND_GREEN, FOREGROUND_INTENSITY,
    FOREGROUND_RED, FROM_LEFT_1ST_BUTTON_PRESSED, FROM_LEFT_2ND_BUTTON_PRESSED,
    FROM_LEFT_3RD_BUTTON_PRESSED, FROM_LEFT_4TH_BUTTON_PRESSED, GetConsoleCursorInfo,
    GetConsoleMode, GetConsoleScreenBufferInfo, GetConsoleScreenBufferInfoEx, GetStdHandle,
    INPUT_RECORD, KEY_EVENT, KEY_EVENT_RECORD, MOUSE_EVENT, MOUSE_EVENT_RECORD, MOUSE_MOVED,
    MOUSE_WHEELED, RIGHTMOST_BUTTON_PRESSED, ReadConsoleInputW, STD_INPUT_HANDLE,
    STD_OUTPUT_HANDLE, SetConsoleCursorInfo, SetConsoleCursorPosition, SetConsoleMode,
    SetConsoleScreenBufferInfoEx, WINDOW_BUFFER_SIZE_EVENT, WINDOW_BUFFER_SIZE_RECORD,
    WriteConsoleOutputW,
};
use windows_sys::Win32::System::Threading::WaitForSingleObject;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F12, VK_HOME, VK_INSERT, VK_LEFT,
    VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
};

use crate::core::{
    Color, ColorTable16, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, Point, Size,
    Style, Surface,
};
use crate::driver::{InputDriver, OutputDriver};

use super::color::{ANSI16_COLOR_TABLE, TerminalOutputColor, terminal_output_color_with_table};
use super::control::write_full_terminal_reset_with_profile;
use super::glyph::one_code_unit_cell_glyph;
use super::{
    AnsiInputDriver, AnsiOutputDriver, AutoHostDetection, TerminalCapabilities, TerminalColorMode,
    TerminalControlProfile, TerminalSessionOptions,
};

const STD_WAIT_FAILED: u32 = u32::MAX;
const CTRL_PRESSED: u32 = 0x0008 | 0x0004;
const ALT_PRESSED: u32 = 0x0002 | 0x0001;
const SHIFT_PRESSED: u32 = 0x0010;
const DEFAULT_NATIVE_ATTRIBUTES: u16 = FOREGROUND_RED | FOREGROUND_GREEN | FOREGROUND_BLUE;
const VK_0: u16 = b'0' as u16;
const VK_9: u16 = b'9' as u16;
const VK_A: u16 = b'A' as u16;
const VK_Z: u16 = b'Z' as u16;
const WINDOWS_NATIVE_INDEX_BY_ANSI: [usize; 16] =
    [0, 4, 2, 6, 1, 5, 3, 7, 8, 12, 10, 14, 9, 13, 11, 15];
#[cfg(test)]
const FV_NATIVE_COLOR_TABLE: [COLORREF; 16] =
    logical_color_table_to_windows_native(ANSI16_COLOR_TABLE);

const fn colorref(red: u8, green: u8, blue: u8) -> COLORREF {
    red as COLORREF | ((green as COLORREF) << 8) | ((blue as COLORREF) << 16)
}

const fn logical_color_table_to_windows_native(table: ColorTable16) -> [COLORREF; 16] {
    let logical = table.colors();
    let mut native = [0; 16];
    let mut index = 0;
    while index < 16 {
        let [red, green, blue] = logical[index];
        native[WINDOWS_NATIVE_INDEX_BY_ANSI[index]] = colorref(red, green, blue);
        index += 1;
    }
    native
}

const fn windows_native_to_logical_color_table(native: [COLORREF; 16]) -> ColorTable16 {
    let mut logical = [[0; 3]; 16];
    let mut index = 0;
    while index < 16 {
        let color = native[WINDOWS_NATIVE_INDEX_BY_ANSI[index]];
        logical[index] = [color as u8, (color >> 8) as u8, (color >> 16) as u8];
        index += 1;
    }
    ColorTable16::new(logical)
}

fn windows_palette_target(
    original_native: [COLORREF; 16],
    requested: Option<ColorTable16>,
) -> (ColorTable16, [COLORREF; 16], bool) {
    if let Some(table) = requested {
        (table, logical_color_table_to_windows_native(table), true)
    } else {
        (
            windows_native_to_logical_color_table(original_native),
            original_native,
            false,
        )
    }
}

#[derive(Debug, Default)]
pub(super) struct AnsiInputSession {
    console: WindowsConsoleInput,
}

#[derive(Debug, Default)]
pub(super) struct AnsiOutputSession {
    mode: Option<ConsoleModeGuard>,
    nesting: usize,
}

#[derive(Debug, Default)]
pub(super) struct WindowsInputSession {
    console: WindowsConsoleInput,
    options: TerminalSessionOptions,
}

#[derive(Debug)]
pub(super) struct WindowsOutputSession {
    mode: Option<ConsoleModeGuard>,
    cursor: Option<ConsoleCursorGuard>,
    palette: Option<ConsolePaletteGuard>,
    color_table_16: ColorTable16,
    custom_color_table_active: bool,
    last_surface: Option<Surface>,
    options: TerminalSessionOptions,
    nesting: usize,
}

#[derive(Debug, Default)]
struct WindowsConsoleInput {
    mode: Option<ConsoleModeGuard>,
    pending: VecDeque<Event>,
    last_button_state: u32,
    options: TerminalSessionOptions,
    nesting: usize,
}

#[derive(Debug)]
struct ConsoleModeGuard {
    handle: HANDLE,
    original_mode: u32,
}

struct ConsoleCursorGuard {
    handle: HANDLE,
    original_info: CONSOLE_CURSOR_INFO,
}

struct ConsolePaletteGuard {
    handle: HANDLE,
    original_table: [COLORREF; 16],
    current_table: [COLORREF; 16],
    current_logical_table: ColorTable16,
    custom_active: bool,
}

impl fmt::Debug for ConsoleCursorGuard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConsoleCursorGuard")
            .field("handle", &self.handle)
            .field("original_size", &self.original_info.dwSize)
            .field("original_visible", &self.original_info.bVisible)
            .finish()
    }
}

impl fmt::Debug for ConsolePaletteGuard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConsolePaletteGuard")
            .field("handle", &self.handle)
            .field("custom_active", &self.custom_active)
            .finish_non_exhaustive()
    }
}

impl Default for WindowsOutputSession {
    fn default() -> Self {
        Self::with_options(TerminalSessionOptions::default())
    }
}

pub(super) fn autodetect_host() -> AutoHostDetection {
    if virtual_terminal_available() {
        AutoHostDetection::windows_virtual_terminal_from_environment()
    } else {
        AutoHostDetection::windows_native_console()
    }
}

fn virtual_terminal_available() -> bool {
    output_virtual_terminal_available()
}

fn output_virtual_terminal_available() -> bool {
    let Ok(handle) = std_handle(STD_OUTPUT_HANDLE, "stdout") else {
        return false;
    };
    let Ok(original_mode) = console_mode(handle) else {
        return false;
    };
    let requested = original_mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
    if set_console_mode(handle, requested).is_err() {
        return false;
    }
    let _ = set_console_mode(handle, original_mode);
    true
}

impl AnsiInputSession {
    pub(super) fn enter(
        &mut self,
        _capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> io::Result<()> {
        self.console.set_options(options);
        self.console.enter(false)
    }

    pub(super) fn exit(&mut self) {
        self.console.exit();
    }
}

impl InputDriver for AnsiInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.platform.enter(self.capabilities, self.options)
    }

    fn exit(&mut self) -> io::Result<()> {
        self.platform.exit();
        Ok(())
    }

    fn read_event(&mut self) -> io::Result<Event> {
        self.platform.console.read_event()
    }

    fn supports_event_timeout(&self) -> bool {
        true
    }

    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        self.platform.console.read_event_timeout(timeout)
    }
}

impl AnsiOutputSession {
    pub(super) fn enter(
        &mut self,
        _capabilities: TerminalCapabilities,
        _options: TerminalSessionOptions,
    ) -> io::Result<()> {
        if self.nesting > 0 {
            self.nesting += 1;
            return Ok(());
        }
        self.mode = Some(ConsoleModeGuard::new_output_vt()?);
        self.nesting = 1;
        Ok(())
    }

    pub(super) fn exit(&mut self) {
        if self.nesting > 1 {
            self.nesting -= 1;
            return;
        }
        self.nesting = 0;
        self.mode.take();
    }

    pub(super) fn finish_session(
        &mut self,
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> io::Result<()> {
        if options.clear_on_finish && self.nesting == 1 {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            write_full_terminal_reset_with_profile(
                &mut handle,
                TerminalControlProfile::from_capabilities(capabilities),
            )?;
            handle.flush()?;
        }
        Ok(())
    }
}

impl OutputDriver for AnsiOutputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.platform.enter(self.capabilities, self.options)
    }

    fn exit(&mut self) -> io::Result<()> {
        self.platform.exit();
        Ok(())
    }

    fn finish_session(&mut self) -> io::Result<()> {
        self.platform
            .finish_session(self.capabilities, self.options)
    }

    fn invalidate_render_cache(&mut self) {
        self.backend.invalidate_render_cache();
    }

    fn blank_for_resize(&mut self, size: Size) -> io::Result<bool> {
        let _ = size;
        let stdout = io::stdout();
        let handle = stdout.lock();
        let mut handle = io::BufWriter::new(handle);
        self.backend.blank_for_resize(&mut handle)?;
        Ok(true)
    }

    fn size(&mut self) -> io::Result<Size> {
        query_console_size()
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        let stdout = io::stdout();
        let handle = stdout.lock();
        let mut handle = io::BufWriter::new(handle);
        self.backend
            .render_to(&mut handle, surface, cursor_position)
    }
}

impl WindowsInputSession {
    pub(super) fn with_options(options: TerminalSessionOptions) -> Self {
        Self {
            console: WindowsConsoleInput::with_options(options),
            options,
        }
    }

    pub(super) const fn options(&self) -> TerminalSessionOptions {
        self.options
    }

    pub(super) fn enter(&mut self) -> io::Result<()> {
        self.console.enter(false)
    }

    pub(super) fn exit(&mut self) {
        self.console.exit();
    }

    pub(super) fn read_event(&mut self) -> io::Result<Event> {
        self.console.read_event()
    }

    pub(super) fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        self.console.read_event_timeout(timeout)
    }
}

impl WindowsOutputSession {
    pub(super) const fn with_options(options: TerminalSessionOptions) -> Self {
        Self {
            mode: None,
            cursor: None,
            palette: None,
            color_table_16: ANSI16_COLOR_TABLE,
            custom_color_table_active: false,
            last_surface: None,
            options,
            nesting: 0,
        }
    }

    pub(super) const fn options(&self) -> TerminalSessionOptions {
        self.options
    }

    pub(super) fn enter(&mut self) -> io::Result<()> {
        if self.nesting > 0 {
            self.nesting += 1;
            return Ok(());
        }
        self.mode = Some(ConsoleModeGuard::new_output_native()?);
        self.palette = ConsolePaletteGuard::new().ok();
        if let Some(palette) = self.palette.as_ref() {
            self.color_table_16 = palette.current_logical_table;
        }
        self.cursor = Some(ConsoleCursorGuard::new()?);
        self.nesting = 1;
        Ok(())
    }

    pub(super) fn exit(&mut self) {
        if self.nesting > 1 {
            self.nesting -= 1;
            return;
        }
        self.nesting = 0;
        self.cursor.take();
        self.palette.take();
        self.color_table_16 = ANSI16_COLOR_TABLE;
        self.custom_color_table_active = false;
        self.last_surface = None;
        self.mode.take();
    }

    pub(super) fn finish_session(&mut self) -> io::Result<()> {
        if self.options.clear_on_finish && self.nesting == 1 {
            clear_native_screen()?;
        }
        Ok(())
    }

    pub(super) fn invalidate_render_cache(&mut self) {
        self.last_surface = None;
    }

    pub(super) fn blank_for_resize(&mut self) -> io::Result<()> {
        clear_native_screen()?;
        self.last_surface = None;
        Ok(())
    }

    pub(super) fn size(&mut self) -> io::Result<Size> {
        query_console_size()
    }

    pub(super) fn render(
        &mut self,
        surface: &Surface,
        cursor_position: Option<Point>,
    ) -> io::Result<()> {
        let (color_table_16, custom_active) = if let Some(palette) = self.palette.as_mut() {
            match palette.apply(surface.color_table_16()) {
                Ok(resolved) => resolved,
                Err(_) => {
                    let _ = palette.apply(None);
                    (palette.current_logical_table, palette.custom_active)
                }
            }
        } else {
            (ANSI16_COLOR_TABLE, false)
        };
        if self.color_table_16 != color_table_16 || self.custom_color_table_active != custom_active
        {
            self.color_table_16 = color_table_16;
            self.custom_color_table_active = custom_active;
            self.last_surface = None;
        }
        if self.last_surface.as_ref() == Some(surface) {
            set_native_cursor(cursor_position)?;
            return Ok(());
        }

        write_surface_native(surface, self.color_table_16, self.custom_color_table_active)?;
        set_native_cursor(cursor_position)?;
        self.last_surface = Some(surface.clone());
        Ok(())
    }
}

impl WindowsConsoleInput {
    fn with_options(options: TerminalSessionOptions) -> Self {
        Self {
            mode: None,
            pending: VecDeque::new(),
            last_button_state: 0,
            options,
            nesting: 0,
        }
    }

    fn set_options(&mut self, options: TerminalSessionOptions) {
        self.options = options;
    }

    fn enter(&mut self, virtual_terminal_input: bool) -> io::Result<()> {
        if self.nesting > 0 {
            self.nesting += 1;
            return Ok(());
        }
        self.mode = Some(ConsoleModeGuard::new_input(
            virtual_terminal_input,
            self.options,
        )?);
        self.nesting = 1;
        Ok(())
    }

    fn exit(&mut self) {
        if self.nesting > 1 {
            self.nesting -= 1;
            return;
        }
        self.nesting = 0;
        self.pending.clear();
        self.mode.take();
    }

    fn read_event(&mut self) -> io::Result<Event> {
        loop {
            if let Some(event) = self.pending.pop_front() {
                return Ok(event);
            }
            self.read_console_record()?;
        }
    }

    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        if let Some(event) = self.pending.pop_front() {
            return Ok(Some(event));
        }

        let handle = std_handle(STD_INPUT_HANDLE, "stdin")?;
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let timeout_ms = remaining
                .as_millis()
                .clamp(0, u32::MAX as u128)
                .try_into()
                .expect("clamped timeout fits in u32");
            // SAFETY: `handle` is a validated console input handle and the
            // timeout has been clamped to the Win32 `DWORD` range.
            match unsafe { WaitForSingleObject(handle, timeout_ms) } {
                WAIT_OBJECT_0 => {
                    self.read_console_record()?;
                    if let Some(event) = self.pending.pop_front() {
                        return Ok(Some(event));
                    }
                    if Instant::now() >= deadline {
                        return Ok(None);
                    }
                }
                WAIT_TIMEOUT => return Ok(None),
                STD_WAIT_FAILED => return Err(io::Error::last_os_error()),
                _ => return Err(io::Error::other("unexpected console wait result")),
            }
        }
    }

    fn read_console_record(&mut self) -> io::Result<()> {
        let handle = std_handle(STD_INPUT_HANDLE, "stdin")?;
        let mut record = MaybeUninit::<INPUT_RECORD>::uninit();
        let mut read = 0_u32;
        // SAFETY: `record` points to uninitialized storage for one
        // `INPUT_RECORD`; `read` records whether Win32 initialized it.
        let ok = unsafe { ReadConsoleInputW(handle, record.as_mut_ptr(), 1, &mut read) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if read == 0 {
            return Ok(());
        }

        // SAFETY: `ReadConsoleInputW` succeeded and reported one record read,
        // so the `INPUT_RECORD` storage has been initialized by Win32.
        let record = unsafe { record.assume_init() };
        match u32::from(record.EventType) {
            KEY_EVENT => {
                // SAFETY: `EventType == KEY_EVENT` selects the `KeyEvent`
                // field of the Win32 `INPUT_RECORD` union.
                let key = unsafe { record.Event.KeyEvent };
                queue_key_events(&mut self.pending, key);
            }
            MOUSE_EVENT => {
                // SAFETY: `EventType == MOUSE_EVENT` selects the `MouseEvent`
                // field of the Win32 `INPUT_RECORD` union.
                let mouse = unsafe { record.Event.MouseEvent };
                queue_mouse_event(&mut self.pending, mouse, &mut self.last_button_state);
            }
            WINDOW_BUFFER_SIZE_EVENT => {
                // SAFETY: `EventType == WINDOW_BUFFER_SIZE_EVENT` selects the
                // resize field of the Win32 `INPUT_RECORD` union.
                let resize = unsafe { record.Event.WindowBufferSizeEvent };
                self.pending.push_back(Event::Resize(
                    query_console_size().unwrap_or_else(|_| size_from_resize(resize)),
                ));
            }
            FOCUS_EVENT => {
                // SAFETY: `EventType == FOCUS_EVENT` selects the focus field
                // of the Win32 `INPUT_RECORD` union.
                let focus = unsafe { record.Event.FocusEvent };
                self.pending.push_back(if focus.bSetFocus != 0 {
                    Event::FocusGained
                } else {
                    Event::FocusLost
                });
            }
            _ => {}
        }
        Ok(())
    }
}

impl ConsoleModeGuard {
    fn new_input(
        virtual_terminal_input: bool,
        options: TerminalSessionOptions,
    ) -> io::Result<Self> {
        let handle = std_handle(STD_INPUT_HANDLE, "stdin")?;
        let original_mode = console_mode(handle)?;
        let mode = input_mode_for_options(original_mode, virtual_terminal_input, options);
        set_console_mode(handle, mode)?;
        Ok(Self {
            handle,
            original_mode,
        })
    }

    fn new_output_native() -> io::Result<Self> {
        let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
        let original_mode = console_mode(handle)?;
        set_console_mode(handle, original_mode | ENABLE_PROCESSED_OUTPUT)?;
        Ok(Self {
            handle,
            original_mode,
        })
    }

    fn new_output_vt() -> io::Result<Self> {
        let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
        let original_mode = console_mode(handle)?;
        set_console_mode(
            handle,
            original_mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        )?;
        Ok(Self {
            handle,
            original_mode,
        })
    }
}

fn input_mode_for_options(
    original_mode: u32,
    virtual_terminal_input: bool,
    options: TerminalSessionOptions,
) -> u32 {
    let mut mode = original_mode | ENABLE_EXTENDED_FLAGS;
    if options.resize_reporting {
        mode |= ENABLE_WINDOW_INPUT;
    } else {
        mode &= !ENABLE_WINDOW_INPUT;
    }
    if options.mouse_reporting {
        mode |= ENABLE_MOUSE_INPUT;
    } else {
        mode &= !ENABLE_MOUSE_INPUT;
    }
    if options.raw_mode {
        mode &= !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_QUICK_EDIT_MODE);
        mode |= ENABLE_PROCESSED_INPUT;
    }
    if virtual_terminal_input {
        mode |= ENABLE_VIRTUAL_TERMINAL_INPUT;
    } else {
        mode &= !ENABLE_VIRTUAL_TERMINAL_INPUT;
    }
    mode
}

impl Drop for ConsoleModeGuard {
    fn drop(&mut self) {
        let _ = set_console_mode(self.handle, self.original_mode);
    }
}

impl ConsoleCursorGuard {
    fn new() -> io::Result<Self> {
        let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
        let mut original_info = CONSOLE_CURSOR_INFO {
            dwSize: 0,
            bVisible: 0,
        };
        // SAFETY: `original_info` points to writable storage for the validated
        // console output handle's cursor information.
        if unsafe { GetConsoleCursorInfo(handle, &mut original_info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            handle,
            original_info,
        })
    }
}

impl Drop for ConsoleCursorGuard {
    fn drop(&mut self) {
        // SAFETY: `original_info` came from this handle via
        // `GetConsoleCursorInfo`; restoration is best-effort during drop.
        let _ = unsafe { SetConsoleCursorInfo(self.handle, &self.original_info) };
    }
}

impl ConsolePaletteGuard {
    fn new() -> io::Result<Self> {
        let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
        let info = console_screen_buffer_info_ex(handle)?;
        let original_table = info.ColorTable;
        let original_logical_table = windows_native_to_logical_color_table(original_table);
        Ok(Self {
            handle,
            original_table,
            current_table: original_table,
            current_logical_table: original_logical_table,
            custom_active: false,
        })
    }

    fn apply(&mut self, requested: Option<ColorTable16>) -> io::Result<(ColorTable16, bool)> {
        let (logical, native, custom_active) =
            windows_palette_target(self.original_table, requested);
        if native != self.current_table {
            let mut info = console_screen_buffer_info_ex(self.handle)?;
            info.ColorTable = native;
            set_console_screen_buffer_info_ex(self.handle, &info)?;
            self.current_table = native;
        }
        self.current_logical_table = logical;
        self.custom_active = custom_active;
        Ok((logical, custom_active))
    }
}

impl Drop for ConsolePaletteGuard {
    fn drop(&mut self) {
        if self.current_table == self.original_table {
            return;
        }
        let Ok(mut info) = console_screen_buffer_info_ex(self.handle) else {
            return;
        };
        info.ColorTable = self.original_table;
        let _ = set_console_screen_buffer_info_ex(self.handle, &info);
    }
}

fn queue_key_events(events: &mut VecDeque<Event>, key: KEY_EVENT_RECORD) {
    if key.bKeyDown == 0 {
        return;
    }

    if let Some(event) = key_event_from_record(key) {
        let repeat = key.wRepeatCount.max(1);
        events.extend(std::iter::repeat_n(Event::Key(event), repeat as usize));
    }
}

fn key_event_from_record(key: KEY_EVENT_RECORD) -> Option<KeyEvent> {
    let modifiers = modifiers_from_control_state(key.dwControlKeyState);
    let code = key_code_from_virtual_key(key.wVirtualKeyCode).or_else(|| {
        // SAFETY: `key` is a `KEY_EVENT_RECORD`, so the `UnicodeChar` member of
        // its character union is the documented wide-character view.
        let ch = unsafe { key.uChar.UnicodeChar };
        char::from_u32(u32::from(ch))
            .and_then(char_key_code)
            .or_else(|| printable_key_code_from_virtual_key(key.wVirtualKeyCode, modifiers))
    })?;

    Some(KeyEvent { code, modifiers })
}

fn printable_key_code_from_virtual_key(virtual_key: u16, modifiers: Modifiers) -> Option<KeyCode> {
    let ch = match virtual_key {
        VK_0..=VK_9 => char::from_u32(u32::from(virtual_key))?,
        VK_A..=VK_Z => {
            let ch = char::from_u32(u32::from(virtual_key))?;
            if modifiers.shift {
                ch
            } else {
                ch.to_ascii_lowercase()
            }
        }
        _ => return None,
    };
    Some(KeyCode::Char(ch))
}

fn key_code_from_virtual_key(virtual_key: u16) -> Option<KeyCode> {
    Some(match virtual_key {
        VK_BACK => KeyCode::Backspace,
        VK_TAB => KeyCode::Tab,
        VK_RETURN => KeyCode::Enter,
        VK_ESCAPE => KeyCode::Escape,
        VK_PRIOR => KeyCode::PageUp,
        VK_NEXT => KeyCode::PageDown,
        VK_END => KeyCode::End,
        VK_HOME => KeyCode::Home,
        VK_LEFT => KeyCode::Left,
        VK_UP => KeyCode::Up,
        VK_RIGHT => KeyCode::Right,
        VK_DOWN => KeyCode::Down,
        VK_INSERT => KeyCode::Insert,
        VK_DELETE => KeyCode::Delete,
        VK_F1..=VK_F12 => KeyCode::Function((virtual_key - VK_F1 + 1) as u8),
        _ => return None,
    })
}

fn char_key_code(ch: char) -> Option<KeyCode> {
    match ch {
        '\0' => None,
        '\r' | '\n' => Some(KeyCode::Enter),
        '\t' => Some(KeyCode::Tab),
        '\u{8}' | '\u{7f}' => Some(KeyCode::Backspace),
        ch => Some(KeyCode::Char(ch)),
    }
}

fn modifiers_from_control_state(state: u32) -> Modifiers {
    Modifiers {
        shift: state & SHIFT_PRESSED != 0,
        control: state & CTRL_PRESSED != 0,
        alt: state & ALT_PRESSED != 0,
    }
}

fn queue_mouse_event(
    events: &mut VecDeque<Event>,
    mouse: MOUSE_EVENT_RECORD,
    last_state: &mut u32,
) {
    let position = Point::new(
        i32::from(mouse.dwMousePosition.X),
        i32::from(mouse.dwMousePosition.Y),
    );
    if mouse.dwEventFlags == MOUSE_WHEELED {
        let delta = ((mouse.dwButtonState >> 16) & 0xffff) as u16 as i16;
        events.push_back(Event::Mouse(if delta > 0 {
            MouseEvent::ScrollUp { position }
        } else {
            MouseEvent::ScrollDown { position }
        }));
        return;
    }

    if mouse.dwEventFlags == MOUSE_MOVED {
        events.push_back(Event::Mouse(
            if let Some(button) = primary_pressed_button(*last_state) {
                MouseEvent::Drag {
                    button,
                    position,
                    modifiers: modifiers_from_control_state(mouse.dwControlKeyState),
                }
            } else {
                MouseEvent::Move { position }
            },
        ));
        return;
    }

    let previous = *last_state;
    let current = mouse.dwButtonState;
    *last_state = current;
    let pressed = current & !previous;
    let released = previous & !current;

    if let Some(button) = primary_button_from_state(pressed) {
        events.push_back(Event::Mouse(MouseEvent::Down { button, position }));
    }
    if let Some(button) = primary_button_from_state(released) {
        events.push_back(Event::Mouse(MouseEvent::Up { button, position }));
    }
}

fn primary_pressed_button(state: u32) -> Option<MouseButton> {
    primary_button_from_state(state)
}

fn primary_button_from_state(state: u32) -> Option<MouseButton> {
    if state & FROM_LEFT_1ST_BUTTON_PRESSED != 0 {
        Some(MouseButton::Left)
    } else if state & RIGHTMOST_BUTTON_PRESSED != 0 {
        Some(MouseButton::Right)
    } else if state & FROM_LEFT_2ND_BUTTON_PRESSED != 0 {
        Some(MouseButton::Middle)
    } else if state & FROM_LEFT_3RD_BUTTON_PRESSED != 0 {
        Some(MouseButton::Other(4))
    } else if state & FROM_LEFT_4TH_BUTTON_PRESSED != 0 {
        Some(MouseButton::Other(5))
    } else {
        None
    }
}

fn size_from_resize(resize: WINDOW_BUFFER_SIZE_RECORD) -> Size {
    Size::new(resize.dwSize.X.max(0) as u16, resize.dwSize.Y.max(0) as u16)
}

fn query_console_size() -> io::Result<Size> {
    let info = console_screen_buffer_info()?;
    let window = info.srWindow;
    Ok(Size::new(
        (window.Right - window.Left + 1).max(1) as u16,
        (window.Bottom - window.Top + 1).max(1) as u16,
    ))
}

fn write_surface_native(
    surface: &Surface,
    color_table_16: ColorTable16,
    preserve_ansi16_slots: bool,
) -> io::Result<()> {
    let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
    let info = console_screen_buffer_info()?;
    let size = surface.size();
    let mut cells = Vec::with_capacity(size.width as usize * size.height as usize);
    for row in surface.rows() {
        for cell in row {
            cells.push(char_info_for_cell(
                &cell.symbol,
                cell.style,
                color_table_16,
                preserve_ansi16_slots,
            ));
        }
    }

    let buffer_size = COORD {
        X: size.width as i16,
        Y: size.height as i16,
    };
    let buffer_coord = COORD { X: 0, Y: 0 };
    let mut write_region = info.srWindow;
    // SAFETY: `cells` contains exactly `buffer_size.X * buffer_size.Y`
    // initialized `CHAR_INFO` entries and lives for the duration of the call;
    // `write_region` is initialized from the active console buffer window.
    let ok = unsafe {
        WriteConsoleOutputW(
            handle,
            cells.as_ptr(),
            buffer_size,
            buffer_coord,
            &mut write_region,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn char_info_for_cell(
    symbol: &str,
    style: Style,
    color_table_16: ColorTable16,
    preserve_ansi16_slots: bool,
) -> CHAR_INFO {
    CHAR_INFO {
        Char: CHAR_INFO_0 {
            UnicodeChar: one_code_unit_cell_glyph(symbol) as u16,
        },
        Attributes: attributes_for_style(style, color_table_16, preserve_ansi16_slots),
    }
}

fn attributes_for_style(
    style: Style,
    color_table_16: ColorTable16,
    preserve_ansi16_slots: bool,
) -> u16 {
    let mut foreground = style.foreground;
    let mut background = style.background;
    if style.reverse {
        mem::swap(&mut foreground, &mut background);
    }

    let mut attributes = color_attribute(foreground, false, color_table_16)
        | color_attribute(background, true, color_table_16);
    if style.bold && !preserve_ansi16_slots {
        attributes |= FOREGROUND_INTENSITY;
    }
    if style.underline {
        attributes |= COMMON_LVB_UNDERSCORE;
    }
    if attributes == 0 {
        DEFAULT_NATIVE_ATTRIBUTES
    } else {
        attributes
    }
}

fn color_attribute(color: Color, background: bool, color_table_16: ColorTable16) -> u16 {
    let index =
        match terminal_output_color_with_table(TerminalColorMode::Ansi16, color, color_table_16) {
            TerminalOutputColor::Default => {
                return if background {
                    0
                } else {
                    DEFAULT_NATIVE_ATTRIBUTES
                };
            }
            TerminalOutputColor::Ansi16(index) => index,
            TerminalOutputColor::Ansi256(_) | TerminalOutputColor::Rgb(_, _, _) => unreachable!(),
        };
    let mut attributes = 0;
    let low = index & 0b0111;
    if low & 0b0001 != 0 {
        attributes |= if background {
            BACKGROUND_RED
        } else {
            FOREGROUND_RED
        };
    }
    if low & 0b0010 != 0 {
        attributes |= if background {
            BACKGROUND_GREEN
        } else {
            FOREGROUND_GREEN
        };
    }
    if low & 0b0100 != 0 {
        attributes |= if background {
            BACKGROUND_BLUE
        } else {
            FOREGROUND_BLUE
        };
    }
    if index & 0b1000 != 0 {
        attributes |= if background {
            BACKGROUND_INTENSITY
        } else {
            FOREGROUND_INTENSITY
        };
    }
    attributes
}

fn set_native_cursor(cursor_position: Option<Point>) -> io::Result<()> {
    let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
    let info = console_screen_buffer_info()?;
    let visible = cursor_position.is_some();
    let cursor_info = CONSOLE_CURSOR_INFO {
        dwSize: 25,
        bVisible: i32::from(visible),
    };
    // SAFETY: `cursor_info` is fully initialized and `handle` is a validated
    // console output handle.
    if unsafe { SetConsoleCursorInfo(handle, &cursor_info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if let Some(position) = cursor_position {
        let coord = COORD {
            X: info.srWindow.Left.saturating_add(position.x.max(0) as i16),
            Y: info.srWindow.Top.saturating_add(position.y.max(0) as i16),
        };
        // SAFETY: `coord` is derived from the visible console window origin and
        // a non-negative logical cursor position.
        if unsafe { SetConsoleCursorPosition(handle, coord) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn clear_native_screen() -> io::Result<()> {
    let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
    let info = console_screen_buffer_info()?;
    let window = info.srWindow;
    let size = Size::new(
        (window.Right - window.Left + 1).max(1) as u16,
        (window.Bottom - window.Top + 1).max(1) as u16,
    );
    let cells: Vec<CHAR_INFO> = (0..usize::from(size.width) * usize::from(size.height))
        .map(|_| native_blank_cell(info.wAttributes))
        .collect();
    let buffer_size = COORD {
        X: size.width as i16,
        Y: size.height as i16,
    };
    let buffer_coord = COORD { X: 0, Y: 0 };
    let mut write_region = window;
    // SAFETY: `cells` contains exactly `buffer_size.X * buffer_size.Y`
    // initialized entries and `write_region` is the visible console window.
    if unsafe {
        WriteConsoleOutputW(
            handle,
            cells.as_ptr(),
            buffer_size,
            buffer_coord,
            &mut write_region,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    set_native_cursor(None)
}

pub(super) const fn native_blank_cell(attributes: u16) -> CHAR_INFO {
    CHAR_INFO {
        Char: CHAR_INFO_0 {
            UnicodeChar: b' ' as u16,
        },
        Attributes: attributes,
    }
}

fn console_screen_buffer_info() -> io::Result<CONSOLE_SCREEN_BUFFER_INFO> {
    let handle = std_handle(STD_OUTPUT_HANDLE, "stdout")?;
    let mut info = MaybeUninit::<CONSOLE_SCREEN_BUFFER_INFO>::uninit();
    // SAFETY: `info` points to writable storage that Win32 initializes on
    // success for the validated console output handle.
    if unsafe { GetConsoleScreenBufferInfo(handle, info.as_mut_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: success from `GetConsoleScreenBufferInfo` means `info` has been
    // fully initialized.
    Ok(unsafe { info.assume_init() })
}

fn console_screen_buffer_info_ex(handle: HANDLE) -> io::Result<CONSOLE_SCREEN_BUFFER_INFOEX> {
    // SAFETY: this Win32 struct is intended to be zero-initialized before
    // setting `cbSize`, after which the API fills the remaining fields.
    let mut info = unsafe { mem::zeroed::<CONSOLE_SCREEN_BUFFER_INFOEX>() };
    info.cbSize = mem::size_of::<CONSOLE_SCREEN_BUFFER_INFOEX>() as u32;
    // SAFETY: `info` has the required `cbSize` and writable storage for the
    // validated console output handle to fill.
    if unsafe { GetConsoleScreenBufferInfoEx(handle, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}

fn set_console_screen_buffer_info_ex(
    handle: HANDLE,
    info: &CONSOLE_SCREEN_BUFFER_INFOEX,
) -> io::Result<()> {
    // SAFETY: `info` is a fully initialized screen-buffer-info structure with
    // `cbSize` set by the constructor/helper path.
    if unsafe { SetConsoleScreenBufferInfoEx(handle, info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn std_handle(kind: u32, role: &str) -> io::Result<HANDLE> {
    // SAFETY: `kind` is one of the Win32 standard-handle constants supplied by
    // this module; invalid/null handles are rejected immediately below.
    let handle = unsafe { GetStdHandle(kind) };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::new(
            io::ErrorKind::NotConnected,
            format!("{role} is not connected to a Windows console"),
        ));
    }
    Ok(handle)
}

fn console_mode(handle: HANDLE) -> io::Result<u32> {
    let mut mode = 0_u32;
    // SAFETY: `mode` is writable storage for Win32 to fill for a validated
    // console handle.
    if unsafe { GetConsoleMode(handle, &mut mode) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(mode)
}

fn set_console_mode(handle: HANDLE, mode: u32) -> io::Result<()> {
    // SAFETY: `mode` is a Win32 console mode value captured or constructed by
    // this module for the validated console handle.
    if unsafe { SetConsoleMode(handle, mode) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Console::{
        KEY_EVENT_RECORD_0, MOUSE_EVENT_RECORD, SHIFT_PRESSED,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F5;

    fn key_record(virtual_key: u16, ch: char, state: u32) -> KEY_EVENT_RECORD {
        KEY_EVENT_RECORD {
            bKeyDown: 1,
            wRepeatCount: 1,
            wVirtualKeyCode: virtual_key,
            wVirtualScanCode: 0,
            uChar: KEY_EVENT_RECORD_0 {
                UnicodeChar: ch as u16,
            },
            dwControlKeyState: state,
        }
    }

    fn unicode_char(info: &CHAR_INFO) -> u16 {
        unsafe { info.Char.UnicodeChar }
    }

    #[test]
    fn native_char_info_uses_one_code_unit_policy() {
        let plain = char_info_for_cell("A", Style::default(), ANSI16_COLOR_TABLE, false);
        assert_eq!(unicode_char(&plain), b'A' as u16);

        let line = char_info_for_cell("┌", Style::default(), ANSI16_COLOR_TABLE, false);
        assert_eq!(unicode_char(&line), '┌' as u16);

        let composed_ui =
            char_info_for_cell("▶\u{fe0f}", Style::default(), ANSI16_COLOR_TABLE, false);
        assert_eq!(unicode_char(&composed_ui), b'>' as u16);

        let emoji = char_info_for_cell("😀", Style::default(), ANSI16_COLOR_TABLE, false);
        assert_eq!(unicode_char(&emoji), b'?' as u16);
        assert_ne!(unicode_char(&emoji), '😀' as u16);
    }

    #[test]
    fn native_char_info_preserves_style_attributes_for_fallback() {
        let style = Style::new(Color::Rgb(0xFF, 0xFF, 0x00), Color::Rgb(0x00, 0x00, 0xFF));
        let fallback = char_info_for_cell("😀", style, ANSI16_COLOR_TABLE, false);
        let direct = char_info_for_cell("?", style, ANSI16_COLOR_TABLE, false);

        assert_eq!(unicode_char(&fallback), b'?' as u16);
        assert_eq!(fallback.Attributes, direct.Attributes);
    }

    #[test]
    fn windows_key_records_map_navigation_and_modifiers() {
        assert_eq!(
            key_event_from_record(key_record(VK_PRIOR, '\0', CTRL_PRESSED)).unwrap(),
            KeyEvent {
                code: KeyCode::PageUp,
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            }
        );
        assert_eq!(
            key_event_from_record(key_record(VK_F5, '\0', SHIFT_PRESSED | ALT_PRESSED)).unwrap(),
            KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: true,
                },
            }
        );
    }

    #[test]
    fn windows_key_records_preserve_alt_character_mnemonics() {
        assert_eq!(
            key_event_from_record(key_record(0, 'q', ALT_PRESSED)).unwrap(),
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            }
        );
    }

    #[test]
    fn windows_key_records_fall_back_to_printable_virtual_keys() {
        assert_eq!(
            key_event_from_record(key_record(b'Q' as u16, '\0', ALT_PRESSED)).unwrap(),
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            }
        );
        assert_eq!(
            key_event_from_record(key_record(b'Q' as u16, '\0', ALT_PRESSED | SHIFT_PRESSED))
                .unwrap(),
            KeyEvent {
                code: KeyCode::Char('Q'),
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: true,
                },
            }
        );
    }

    #[test]
    fn windows_native_console_input_mode_keeps_vt_input_disabled() {
        let mode = input_mode_for_options(
            ENABLE_VIRTUAL_TERMINAL_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT,
            false,
            TerminalSessionOptions::default(),
        );

        assert_eq!(mode & ENABLE_VIRTUAL_TERMINAL_INPUT, 0);
        assert_eq!(mode & ENABLE_LINE_INPUT, 0);
        assert_eq!(mode & ENABLE_ECHO_INPUT, 0);
        assert_ne!(mode & ENABLE_MOUSE_INPUT, 0);
        assert_ne!(mode & ENABLE_WINDOW_INPUT, 0);
    }

    #[test]
    fn windows_native_console_input_options_can_disable_mouse_and_resize() {
        let mode = input_mode_for_options(
            ENABLE_MOUSE_INPUT | ENABLE_WINDOW_INPUT,
            false,
            TerminalSessionOptions {
                mouse_reporting: false,
                resize_reporting: false,
                ..TerminalSessionOptions::default()
            },
        );

        assert_eq!(mode & ENABLE_MOUSE_INPUT, 0);
        assert_eq!(mode & ENABLE_WINDOW_INPUT, 0);
    }

    #[test]
    fn windows_native_console_palette_uses_vga_attribute_order() {
        assert_eq!(FV_NATIVE_COLOR_TABLE[1], colorref(0x00, 0x00, 0xAA));
        assert_eq!(FV_NATIVE_COLOR_TABLE[3], colorref(0x00, 0xAA, 0xAA));
        assert_eq!(FV_NATIVE_COLOR_TABLE[4], colorref(0xAA, 0x00, 0x00));
        assert_eq!(FV_NATIVE_COLOR_TABLE[14], colorref(0xFF, 0xFF, 0x55));
    }

    #[test]
    fn windows_native_palette_conversion_round_trips_logical_ansi_slots() {
        let logical = ColorTable16::new(std::array::from_fn(|index| {
            [index as u8, index as u8 + 16, index as u8 + 32]
        }));
        let native = logical_color_table_to_windows_native(logical);

        assert_eq!(native[1], colorref(4, 20, 36));
        assert_eq!(native[4], colorref(1, 17, 33));
        assert_eq!(windows_native_to_logical_color_table(native), logical);
    }

    #[test]
    fn windows_native_palette_target_restores_the_exact_captured_table() {
        let original = std::array::from_fn(|index| colorref(index as u8, 255 - index as u8, 0x42));
        let custom = ColorTable16::new([[0x23, 0x45, 0x67]; 16]);

        let (active_logical, active_native, custom_active) =
            windows_palette_target(original, Some(custom));
        assert_eq!(active_logical, custom);
        assert_eq!(active_native, logical_color_table_to_windows_native(custom));
        assert!(custom_active);

        let (restored_logical, restored_native, custom_active) =
            windows_palette_target(original, None);
        assert_eq!(restored_native, original);
        assert_eq!(
            restored_logical,
            windows_native_to_logical_color_table(original)
        );
        assert!(!custom_active);
    }

    #[test]
    fn windows_native_custom_palette_attributes_use_the_active_logical_table() {
        let table = ColorTable16::new(std::array::from_fn(|index| {
            [index as u8, index as u8, index as u8]
        }));
        let style = Style::new(Color::Rgb(5, 5, 5), Color::Rgb(13, 13, 13)).with_bold(true);

        assert_eq!(
            attributes_for_style(style, table, true),
            FOREGROUND_RED
                | FOREGROUND_BLUE
                | BACKGROUND_RED
                | BACKGROUND_BLUE
                | BACKGROUND_INTENSITY
        );
    }

    #[test]
    fn windows_mouse_records_map_press_release_drag_and_wheel() {
        let mut events = VecDeque::new();
        let mut last = 0;
        queue_mouse_event(
            &mut events,
            MOUSE_EVENT_RECORD {
                dwMousePosition: COORD { X: 3, Y: 4 },
                dwButtonState: FROM_LEFT_1ST_BUTTON_PRESSED,
                dwControlKeyState: 0,
                dwEventFlags: 0,
            },
            &mut last,
        );
        queue_mouse_event(
            &mut events,
            MOUSE_EVENT_RECORD {
                dwMousePosition: COORD { X: 5, Y: 6 },
                dwButtonState: FROM_LEFT_1ST_BUTTON_PRESSED,
                dwControlKeyState: SHIFT_PRESSED,
                dwEventFlags: MOUSE_MOVED,
            },
            &mut last,
        );
        queue_mouse_event(
            &mut events,
            MOUSE_EVENT_RECORD {
                dwMousePosition: COORD { X: 5, Y: 6 },
                dwButtonState: 0,
                dwControlKeyState: 0,
                dwEventFlags: 0,
            },
            &mut last,
        );
        queue_mouse_event(
            &mut events,
            MOUSE_EVENT_RECORD {
                dwMousePosition: COORD { X: 7, Y: 8 },
                dwButtonState: (120_u32) << 16,
                dwControlKeyState: 0,
                dwEventFlags: MOUSE_WHEELED,
            },
            &mut last,
        );

        assert_eq!(
            events.pop_front(),
            Some(Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            }))
        );
        assert_eq!(
            events.pop_front(),
            Some(Event::Mouse(MouseEvent::Drag {
                button: MouseButton::Left,
                position: Point::new(5, 6),
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            }))
        );
        assert_eq!(
            events.pop_front(),
            Some(Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(5, 6),
            }))
        );
        assert_eq!(
            events.pop_front(),
            Some(Event::Mouse(MouseEvent::ScrollUp {
                position: Point::new(7, 8),
            }))
        );
    }
}

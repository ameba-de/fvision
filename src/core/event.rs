//! Input and command event types.

use crate::core::{Point, Size};

/// A stable application command identifier.
///
/// Free Vision is strongly command-oriented, so commands stay first-class in
/// the Rust design instead of being hidden behind widget-local callbacks only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId(pub u32);

impl CommandId {
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }
}

/// Command IDs borrowed from FV's historical `FVConsts` unit.
///
/// These values are intentionally stable constants, even when the Rust side
/// uses a different implementation strategy.
pub const CM_VALID: CommandId = CommandId::new(0);
pub const CM_QUIT: CommandId = CommandId::new(1);
pub const CM_ERROR: CommandId = CommandId::new(2);
pub const CM_MENU: CommandId = CommandId::new(3);
pub const CM_CLOSE: CommandId = CommandId::new(4);
pub const CM_ZOOM: CommandId = CommandId::new(5);
pub const CM_RESIZE: CommandId = CommandId::new(6);
pub const CM_NEXT: CommandId = CommandId::new(7);
pub const CM_PREV: CommandId = CommandId::new(8);
pub const CM_HELP: CommandId = CommandId::new(9);
pub const CM_OK: CommandId = CommandId::new(10);
pub const CM_CANCEL: CommandId = CommandId::new(11);
pub const CM_YES: CommandId = CommandId::new(12);
pub const CM_NO: CommandId = CommandId::new(13);
pub const CM_DEFAULT: CommandId = CommandId::new(14);

/// Clipboard/editing commands.
pub const CM_CUT: CommandId = CommandId::new(20);
pub const CM_COPY: CommandId = CommandId::new(21);
pub const CM_PASTE: CommandId = CommandId::new(22);
pub const CM_UNDO: CommandId = CommandId::new(23);
pub const CM_CLEAR: CommandId = CommandId::new(24);

/// View/window management commands.
pub const CM_TILE: CommandId = CommandId::new(25);
pub const CM_CASCADE: CommandId = CommandId::new(26);
pub const CM_HIDE: CommandId = CommandId::new(27);
pub const CM_RECEIVED_FOCUS: CommandId = CommandId::new(50);
pub const CM_RELEASED_FOCUS: CommandId = CommandId::new(51);
pub const CM_COMMAND_SET_CHANGED: CommandId = CommandId::new(52);
pub const CM_SCROLLBAR_CHANGED: CommandId = CommandId::new(53);
pub const CM_SCROLLBAR_CLICKED: CommandId = CommandId::new(54);
pub const CM_SELECT_WINDOW_NUM: CommandId = CommandId::new(55);
pub const CM_LIST_ITEM_SELECTED: CommandId = CommandId::new(56);
pub const CM_QUIT_APP: CommandId = CommandId::new(57);
pub const CM_RECORD_HISTORY: CommandId = CommandId::new(60);
pub const CM_OPEN_DROP_DOWN: CommandId = CommandId::new(61);
pub const CM_FILTER_CHANGED: CommandId = CommandId::new(62);

/// FV status-view commands.
pub const CM_STATUS_UPDATE: CommandId = CommandId::new(300);
pub const CM_STATUS_DONE: CommandId = CommandId::new(301);
pub const CM_STATUS_PAUSE: CommandId = CommandId::new(302);
pub const CM_STATUS_RESUME: CommandId = CommandId::new(303);

/// App/menu-level convenience commands.
pub const CM_NEW: CommandId = CommandId::new(30);
pub const CM_OPEN: CommandId = CommandId::new(31);
pub const CM_SAVE: CommandId = CommandId::new(32);
pub const CM_SAVE_AS: CommandId = CommandId::new(33);
pub const CM_SAVE_ALL: CommandId = CommandId::new(34);
pub const CM_CHANGE_DIR: CommandId = CommandId::new(35);
pub const CM_DOS_SHELL: CommandId = CommandId::new(36);
pub const CM_CLOSE_ALL: CommandId = CommandId::new(37);
pub const CM_DELETE: CommandId = CommandId::new(38);
pub const CM_EDIT: CommandId = CommandId::new(40);
pub const CM_ABOUT: CommandId = CommandId::new(41);
pub const CM_DESKTOP_LOAD: CommandId = CommandId::new(42);
pub const CM_DESKTOP_STORE: CommandId = CommandId::new(43);
pub const CM_NEW_DESKTOP: CommandId = CommandId::new(44);
pub const CM_NEW_MENUBAR: CommandId = CommandId::new(45);
pub const CM_NEW_STATUS_LINE: CommandId = CommandId::new(46);
pub const CM_NEW_VIDEO: CommandId = CommandId::new(47);
pub const CM_TRANSFER: CommandId = CommandId::new(48);
pub const CM_RESIZE_APP: CommandId = CommandId::new(49);

/// Editor navigation/editing commands.
pub const CM_FIND: CommandId = CommandId::new(82);
pub const CM_REPLACE: CommandId = CommandId::new(83);
pub const CM_SEARCH_AGAIN: CommandId = CommandId::new(84);
pub const CM_PRINT: CommandId = CommandId::new(85);
pub const CM_REDO: CommandId = CommandId::new(86);
pub const CM_JUMP_LINE: CommandId = CommandId::new(87);
pub const CM_WINDOW_LIST: CommandId = CommandId::new(88);
pub const CM_CHAR_LEFT: CommandId = CommandId::new(500);
pub const CM_CHAR_RIGHT: CommandId = CommandId::new(501);
pub const CM_WORD_LEFT: CommandId = CommandId::new(502);
pub const CM_WORD_RIGHT: CommandId = CommandId::new(503);
pub const CM_LINE_START: CommandId = CommandId::new(504);
pub const CM_LINE_END: CommandId = CommandId::new(505);
pub const CM_LINE_UP: CommandId = CommandId::new(506);
pub const CM_LINE_DOWN: CommandId = CommandId::new(507);
pub const CM_PAGE_UP: CommandId = CommandId::new(508);
pub const CM_PAGE_DOWN: CommandId = CommandId::new(509);
pub const CM_TEXT_START: CommandId = CommandId::new(510);
pub const CM_TEXT_END: CommandId = CommandId::new(511);
pub const CM_NEWLINE: CommandId = CommandId::new(512);
pub const CM_BACKSPACE: CommandId = CommandId::new(513);
pub const CM_DEL_CHAR: CommandId = CommandId::new(514);
pub const CM_DEL_WORD: CommandId = CommandId::new(515);
pub const CM_DEL_START: CommandId = CommandId::new(516);
pub const CM_DEL_END: CommandId = CommandId::new(517);
pub const CM_DEL_LINE: CommandId = CommandId::new(518);
pub const CM_INS_MODE: CommandId = CommandId::new(519);
pub const CM_START_SELECT: CommandId = CommandId::new(520);
pub const CM_HIDE_SELECT: CommandId = CommandId::new(521);
pub const CM_END_SELECT: CommandId = CommandId::new(522);
pub const CM_INDENT_MODE: CommandId = CommandId::new(523);
pub const CM_UPDATE_TITLE: CommandId = CommandId::new(524);
pub const CM_REFORM_PARA: CommandId = CommandId::new(525);
pub const CM_TAB_KEY: CommandId = CommandId::new(526);
pub const CM_INSERT_LINE: CommandId = CommandId::new(527);
pub const CM_SCROLL_UP: CommandId = CommandId::new(528);
pub const CM_SCROLL_DOWN: CommandId = CommandId::new(529);
pub const CM_HOME_PAGE: CommandId = CommandId::new(530);
pub const CM_END_PAGE: CommandId = CommandId::new(531);
pub const CM_JUMP_MARK_0: CommandId = CommandId::new(532);
pub const CM_JUMP_MARK_1: CommandId = CommandId::new(533);
pub const CM_JUMP_MARK_2: CommandId = CommandId::new(534);
pub const CM_JUMP_MARK_3: CommandId = CommandId::new(535);
pub const CM_JUMP_MARK_4: CommandId = CommandId::new(536);
pub const CM_JUMP_MARK_5: CommandId = CommandId::new(537);
pub const CM_JUMP_MARK_6: CommandId = CommandId::new(538);
pub const CM_JUMP_MARK_7: CommandId = CommandId::new(539);
pub const CM_JUMP_MARK_8: CommandId = CommandId::new(540);
pub const CM_JUMP_MARK_9: CommandId = CommandId::new(541);
pub const CM_REFORM_DOC: CommandId = CommandId::new(542);
pub const CM_SET_MARK_0: CommandId = CommandId::new(543);
pub const CM_SET_MARK_1: CommandId = CommandId::new(544);
pub const CM_SET_MARK_2: CommandId = CommandId::new(545);
pub const CM_SET_MARK_3: CommandId = CommandId::new(546);
pub const CM_SET_MARK_4: CommandId = CommandId::new(547);
pub const CM_SET_MARK_5: CommandId = CommandId::new(548);
pub const CM_SET_MARK_6: CommandId = CommandId::new(549);
pub const CM_SET_MARK_7: CommandId = CommandId::new(550);
pub const CM_SET_MARK_8: CommandId = CommandId::new(551);
pub const CM_SET_MARK_9: CommandId = CommandId::new(552);
pub const CM_SELECT_WORD: CommandId = CommandId::new(553);
pub const CM_SAVE_EXIT: CommandId = CommandId::new(554);
pub const CM_CENTER_TEXT: CommandId = CommandId::new(555);
pub const CM_SET_TABS: CommandId = CommandId::new(556);
pub const CM_RIGHT_MARGIN: CommandId = CommandId::new(557);
pub const CM_WORD_WRAP: CommandId = CommandId::new(558);
pub const CM_BLUDGEON_STATS: CommandId = CommandId::new(559);
pub const CM_PRINTER_SETUP: CommandId = CommandId::new(560);
pub const CM_CLIPBOARD: CommandId = CommandId::new(561);
pub const CM_SPELL_CHECK: CommandId = CommandId::new(562);
pub const CM_COPY_BLOCK: CommandId = CommandId::new(563);
pub const CM_MOVE_BLOCK: CommandId = CommandId::new(564);
pub const CM_DELETE_SELECTION: CommandId = CommandId::new(565);
pub const CM_IDENT_BLOCK: CommandId = CommandId::new(566);
pub const CM_UNIDENT_BLOCK: CommandId = CommandId::new(567);
pub const CM_FILE_HISTORY: CommandId = CommandId::new(600);
pub const CM_FILE_OPEN: CommandId = CommandId::new(601);
pub const CM_FILE_REPLACE: CommandId = CommandId::new(602);
pub const CM_FILE_CLEAR: CommandId = CommandId::new(603);
pub const CM_CURSOR_CHANGED: CommandId = CommandId::new(700);
pub const CM_REVERT: CommandId = CommandId::new(805);

/// A normalized key identity after terminal decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Enter,
    Escape,
    Backspace,
    Tab,
    BackTab,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    Function(u8),
}

/// Modifier state paired with a key event.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
    };

    #[must_use]
    pub const fn shift() -> Self {
        Self {
            shift: true,
            control: false,
            alt: false,
        }
    }

    #[must_use]
    pub const fn control() -> Self {
        Self {
            shift: false,
            control: true,
            alt: false,
        }
    }

    #[must_use]
    pub const fn alt() -> Self {
        Self {
            shift: false,
            control: false,
            alt: true,
        }
    }
}

/// A keyboard event as seen by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub modifiers: Modifiers,
}

impl KeyEvent {
    #[must_use]
    pub const fn new(code: KeyCode, modifiers: Modifiers) -> Self {
        Self { code, modifiers }
    }

    #[must_use]
    pub const fn plain(code: KeyCode) -> Self {
        Self::new(code, Modifiers::NONE)
    }

    #[must_use]
    pub const fn char(ch: char) -> Self {
        Self::plain(KeyCode::Char(ch))
    }

    #[must_use]
    pub const fn alt(ch: char) -> Self {
        Self::new(KeyCode::Char(ch), Modifiers::alt())
    }

    #[must_use]
    pub const fn control(code: KeyCode) -> Self {
        Self::new(code, Modifiers::control())
    }

    #[must_use]
    pub const fn control_char(ch: char) -> Self {
        Self::control(KeyCode::Char(ch))
    }

    #[must_use]
    pub const fn shift(code: KeyCode) -> Self {
        Self::new(code, Modifiers::shift())
    }

    #[must_use]
    pub const fn shift_char(ch: char) -> Self {
        Self::shift(KeyCode::Char(ch))
    }

    #[must_use]
    pub const fn function(number: u8) -> Self {
        Self::plain(KeyCode::Function(number))
    }

    #[must_use]
    pub const fn f(number: u8) -> Self {
        Self::function(number)
    }
}

/// A normalized mouse button identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other(u8),
}

/// Mouse input after backend-specific escape sequences have been normalized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseEvent {
    Down {
        button: MouseButton,
        position: Point,
    },
    Up {
        button: MouseButton,
        position: Point,
    },
    Move {
        position: Point,
    },
    Drag {
        button: MouseButton,
        position: Point,
        modifiers: Modifiers,
    },
    ScrollUp {
        position: Point,
    },
    ScrollDown {
        position: Point,
    },
}

/// The runtime event model used by `fvision`.
///
/// The goal is to preserve the important Free Vision event categories while
/// expressing them as idiomatic Rust enums rather than packed records.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Command(CommandId),
    Resize(Size),
    FocusGained,
    FocusLost,
    CloseRequested,
}

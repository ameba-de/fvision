//! Input and command event types.

use crate::core::{Point, Size};

/// A stable application command identifier.
///
/// FVision is strongly command-oriented, so commands stay first-class in
/// the Rust design instead of being hidden behind widget-local callbacks only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId(pub u32);

impl CommandId {
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// Built-in FVision command identifiers.
    ///
    /// Values are stable so applications, retained widgets, and standalone
    /// language implementations can share the same command protocol.
    pub const VALID: Self = Self::new(0);
    pub const QUIT: Self = Self::new(1);
    pub const ERROR: Self = Self::new(2);
    pub const MENU: Self = Self::new(3);
    pub const CLOSE: Self = Self::new(4);
    pub const ZOOM: Self = Self::new(5);
    pub const RESIZE: Self = Self::new(6);
    pub const NEXT: Self = Self::new(7);
    pub const PREV: Self = Self::new(8);
    pub const HELP: Self = Self::new(9);
    pub const OK: Self = Self::new(10);
    pub const CANCEL: Self = Self::new(11);
    pub const YES: Self = Self::new(12);
    pub const NO: Self = Self::new(13);
    pub const DEFAULT: Self = Self::new(14);

    /// Clipboard/editing commands.
    pub const CUT: Self = Self::new(20);
    pub const COPY: Self = Self::new(21);
    pub const PASTE: Self = Self::new(22);
    pub const UNDO: Self = Self::new(23);
    pub const CLEAR: Self = Self::new(24);

    /// View/window management commands.
    pub const TILE: Self = Self::new(25);
    pub const CASCADE: Self = Self::new(26);
    pub const HIDE: Self = Self::new(27);
    pub const RECEIVED_FOCUS: Self = Self::new(50);
    pub const RELEASED_FOCUS: Self = Self::new(51);
    pub const COMMAND_SET_CHANGED: Self = Self::new(52);
    pub const SCROLLBAR_CHANGED: Self = Self::new(53);
    pub const SCROLLBAR_CLICKED: Self = Self::new(54);
    pub const SELECT_WINDOW_NUM: Self = Self::new(55);
    pub const LIST_ITEM_SELECTED: Self = Self::new(56);
    pub const QUIT_APP: Self = Self::new(57);
    pub const RECORD_HISTORY: Self = Self::new(60);
    pub const OPEN_DROP_DOWN: Self = Self::new(61);
    pub const FILTER_CHANGED: Self = Self::new(62);

    /// FVision status-view commands.
    pub const STATUS_UPDATE: Self = Self::new(300);
    pub const STATUS_DONE: Self = Self::new(301);
    pub const STATUS_PAUSE: Self = Self::new(302);
    pub const STATUS_RESUME: Self = Self::new(303);

    /// App/menu-level convenience commands.
    pub const NEW: Self = Self::new(30);
    pub const OPEN: Self = Self::new(31);
    pub const SAVE: Self = Self::new(32);
    pub const SAVE_AS: Self = Self::new(33);
    pub const SAVE_ALL: Self = Self::new(34);
    pub const CHANGE_DIR: Self = Self::new(35);
    pub const CLOSE_ALL: Self = Self::new(37);
    pub const DELETE: Self = Self::new(38);
    pub const EDIT: Self = Self::new(40);
    pub const ABOUT: Self = Self::new(41);
    pub const DESKTOP_LOAD: Self = Self::new(42);
    pub const DESKTOP_STORE: Self = Self::new(43);
    pub const NEW_DESKTOP: Self = Self::new(44);
    pub const NEW_MENUBAR: Self = Self::new(45);
    pub const NEW_STATUS_LINE: Self = Self::new(46);
    pub const NEW_VIDEO: Self = Self::new(47);
    pub const TRANSFER: Self = Self::new(48);
    pub const RESIZE_APP: Self = Self::new(49);

    /// Editor navigation/editing commands.
    pub const FIND: Self = Self::new(82);
    pub const REPLACE: Self = Self::new(83);
    pub const SEARCH_AGAIN: Self = Self::new(84);
    pub const PRINT: Self = Self::new(85);
    pub const REDO: Self = Self::new(86);
    pub const JUMP_LINE: Self = Self::new(87);
    pub const WINDOW_LIST: Self = Self::new(88);
    pub const CHAR_LEFT: Self = Self::new(500);
    pub const CHAR_RIGHT: Self = Self::new(501);
    pub const WORD_LEFT: Self = Self::new(502);
    pub const WORD_RIGHT: Self = Self::new(503);
    pub const LINE_START: Self = Self::new(504);
    pub const LINE_END: Self = Self::new(505);
    pub const LINE_UP: Self = Self::new(506);
    pub const LINE_DOWN: Self = Self::new(507);
    pub const PAGE_UP: Self = Self::new(508);
    pub const PAGE_DOWN: Self = Self::new(509);
    pub const TEXT_START: Self = Self::new(510);
    pub const TEXT_END: Self = Self::new(511);
    pub const NEWLINE: Self = Self::new(512);
    pub const BACKSPACE: Self = Self::new(513);
    pub const DEL_CHAR: Self = Self::new(514);
    pub const DEL_WORD: Self = Self::new(515);
    pub const DEL_START: Self = Self::new(516);
    pub const DEL_END: Self = Self::new(517);
    pub const DEL_LINE: Self = Self::new(518);
    pub const INS_MODE: Self = Self::new(519);
    pub const START_SELECT: Self = Self::new(520);
    pub const HIDE_SELECT: Self = Self::new(521);
    pub const END_SELECT: Self = Self::new(522);
    pub const INDENT_MODE: Self = Self::new(523);
    pub const UPDATE_TITLE: Self = Self::new(524);
    pub const REFORM_PARA: Self = Self::new(525);
    pub const TAB_KEY: Self = Self::new(526);
    pub const INSERT_LINE: Self = Self::new(527);
    pub const SCROLL_UP: Self = Self::new(528);
    pub const SCROLL_DOWN: Self = Self::new(529);
    pub const HOME_PAGE: Self = Self::new(530);
    pub const END_PAGE: Self = Self::new(531);
    pub const JUMP_MARK_0: Self = Self::new(532);
    pub const JUMP_MARK_1: Self = Self::new(533);
    pub const JUMP_MARK_2: Self = Self::new(534);
    pub const JUMP_MARK_3: Self = Self::new(535);
    pub const JUMP_MARK_4: Self = Self::new(536);
    pub const JUMP_MARK_5: Self = Self::new(537);
    pub const JUMP_MARK_6: Self = Self::new(538);
    pub const JUMP_MARK_7: Self = Self::new(539);
    pub const JUMP_MARK_8: Self = Self::new(540);
    pub const JUMP_MARK_9: Self = Self::new(541);
    pub const REFORM_DOC: Self = Self::new(542);
    pub const SET_MARK_0: Self = Self::new(543);
    pub const SET_MARK_1: Self = Self::new(544);
    pub const SET_MARK_2: Self = Self::new(545);
    pub const SET_MARK_3: Self = Self::new(546);
    pub const SET_MARK_4: Self = Self::new(547);
    pub const SET_MARK_5: Self = Self::new(548);
    pub const SET_MARK_6: Self = Self::new(549);
    pub const SET_MARK_7: Self = Self::new(550);
    pub const SET_MARK_8: Self = Self::new(551);
    pub const SET_MARK_9: Self = Self::new(552);
    pub const SELECT_WORD: Self = Self::new(553);
    pub const SAVE_EXIT: Self = Self::new(554);
    pub const CENTER_TEXT: Self = Self::new(555);
    pub const SET_TABS: Self = Self::new(556);
    pub const RIGHT_MARGIN: Self = Self::new(557);
    pub const WORD_WRAP: Self = Self::new(558);
    pub const BLUDGEON_STATS: Self = Self::new(559);
    pub const PRINTER_SETUP: Self = Self::new(560);
    pub const CLIPBOARD: Self = Self::new(561);
    pub const SPELL_CHECK: Self = Self::new(562);
    pub const COPY_BLOCK: Self = Self::new(563);
    pub const MOVE_BLOCK: Self = Self::new(564);
    pub const DELETE_SELECTION: Self = Self::new(565);
    pub const IDENT_BLOCK: Self = Self::new(566);
    pub const UNIDENT_BLOCK: Self = Self::new(567);
    pub const FILE_HISTORY: Self = Self::new(600);
    pub const FILE_OPEN: Self = Self::new(601);
    pub const FILE_REPLACE: Self = Self::new(602);
    pub const FILE_CLEAR: Self = Self::new(603);
    pub const CURSOR_CHANGED: Self = Self::new(700);
    pub const REVERT: Self = Self::new(805);
}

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
/// The goal is to preserve the important FVision event categories while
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

#[cfg(test)]
mod tests {
    use super::CommandId;

    #[test]
    fn built_in_command_values_are_stable() {
        macro_rules! assert_commands {
            ($($name:ident = $value:expr),+ $(,)?) => {
                $(assert_eq!(CommandId::$name, CommandId::new($value));)+
            };
        }

        assert_commands!(
            VALID = 0,
            QUIT = 1,
            ERROR = 2,
            MENU = 3,
            CLOSE = 4,
            ZOOM = 5,
            RESIZE = 6,
            NEXT = 7,
            PREV = 8,
            HELP = 9,
            OK = 10,
            CANCEL = 11,
            YES = 12,
            NO = 13,
            DEFAULT = 14,
            CUT = 20,
            COPY = 21,
            PASTE = 22,
            UNDO = 23,
            CLEAR = 24,
            TILE = 25,
            CASCADE = 26,
            HIDE = 27,
            NEW = 30,
            OPEN = 31,
            SAVE = 32,
            SAVE_AS = 33,
            SAVE_ALL = 34,
            CHANGE_DIR = 35,
            CLOSE_ALL = 37,
            DELETE = 38,
            EDIT = 40,
            ABOUT = 41,
            DESKTOP_LOAD = 42,
            DESKTOP_STORE = 43,
            NEW_DESKTOP = 44,
            NEW_MENUBAR = 45,
            NEW_STATUS_LINE = 46,
            NEW_VIDEO = 47,
            TRANSFER = 48,
            RESIZE_APP = 49,
            RECEIVED_FOCUS = 50,
            RELEASED_FOCUS = 51,
            COMMAND_SET_CHANGED = 52,
            SCROLLBAR_CHANGED = 53,
            SCROLLBAR_CLICKED = 54,
            SELECT_WINDOW_NUM = 55,
            LIST_ITEM_SELECTED = 56,
            QUIT_APP = 57,
            RECORD_HISTORY = 60,
            OPEN_DROP_DOWN = 61,
            FILTER_CHANGED = 62,
            FIND = 82,
            REPLACE = 83,
            SEARCH_AGAIN = 84,
            PRINT = 85,
            REDO = 86,
            JUMP_LINE = 87,
            WINDOW_LIST = 88,
            STATUS_UPDATE = 300,
            STATUS_DONE = 301,
            STATUS_PAUSE = 302,
            STATUS_RESUME = 303,
            CHAR_LEFT = 500,
            CHAR_RIGHT = 501,
            WORD_LEFT = 502,
            WORD_RIGHT = 503,
            LINE_START = 504,
            LINE_END = 505,
            LINE_UP = 506,
            LINE_DOWN = 507,
            PAGE_UP = 508,
            PAGE_DOWN = 509,
            TEXT_START = 510,
            TEXT_END = 511,
            NEWLINE = 512,
            BACKSPACE = 513,
            DEL_CHAR = 514,
            DEL_WORD = 515,
            DEL_START = 516,
            DEL_END = 517,
            DEL_LINE = 518,
            INS_MODE = 519,
            START_SELECT = 520,
            HIDE_SELECT = 521,
            END_SELECT = 522,
            INDENT_MODE = 523,
            UPDATE_TITLE = 524,
            REFORM_PARA = 525,
            TAB_KEY = 526,
            INSERT_LINE = 527,
            SCROLL_UP = 528,
            SCROLL_DOWN = 529,
            HOME_PAGE = 530,
            END_PAGE = 531,
            JUMP_MARK_0 = 532,
            JUMP_MARK_1 = 533,
            JUMP_MARK_2 = 534,
            JUMP_MARK_3 = 535,
            JUMP_MARK_4 = 536,
            JUMP_MARK_5 = 537,
            JUMP_MARK_6 = 538,
            JUMP_MARK_7 = 539,
            JUMP_MARK_8 = 540,
            JUMP_MARK_9 = 541,
            REFORM_DOC = 542,
            SET_MARK_0 = 543,
            SET_MARK_1 = 544,
            SET_MARK_2 = 545,
            SET_MARK_3 = 546,
            SET_MARK_4 = 547,
            SET_MARK_5 = 548,
            SET_MARK_6 = 549,
            SET_MARK_7 = 550,
            SET_MARK_8 = 551,
            SET_MARK_9 = 552,
            SELECT_WORD = 553,
            SAVE_EXIT = 554,
            CENTER_TEXT = 555,
            SET_TABS = 556,
            RIGHT_MARGIN = 557,
            WORD_WRAP = 558,
            BLUDGEON_STATS = 559,
            PRINTER_SETUP = 560,
            CLIPBOARD = 561,
            SPELL_CHECK = 562,
            COPY_BLOCK = 563,
            MOVE_BLOCK = 564,
            DELETE_SELECTION = 565,
            IDENT_BLOCK = 566,
            UNIDENT_BLOCK = 567,
            FILE_HISTORY = 600,
            FILE_OPEN = 601,
            FILE_REPLACE = 602,
            FILE_CLEAR = 603,
            CURSOR_CHANGED = 700,
            REVERT = 805,
        );
    }
}

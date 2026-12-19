//! The 66 keys of the C64: their place on the PCB, their switch-matrix
//! position, the RP2040 pins of that matrix and what each key sends over USB.

/// Matrix rows. The firmware drives one row low at a time.
pub const ROWS: usize = 5;
/// Matrix columns, read through pull-ups (pressed = low).
pub const COLS: usize = 17;
/// Pico GPIO of each matrix row.
pub const ROW_PINS: [u8; ROWS] = [17, 18, 19, 20, 21];
/// Pico GPIO of each matrix column.
pub const COL_PINS: [u8; COLS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

/// One debounced or raw scan: bit `c` of `matrix[r]` is set while the switch
/// at row `r`, column `c` is closed.
pub type Matrix = [u32; ROWS];

/// What a key sends to the PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A HID keyboard usage (page 0x07).
    Key(u8),
    /// A bit in the report's modifier byte.
    Modifier(u8),
    /// SHIFT LOCK: toggles a latched left shift, like the C64's locking key.
    ShiftLock,
}

/// A key on the board. Positions and widths are in quarter key units
/// (1u = 19.05 mm = 4), `y` in whole rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDef {
    pub label: &'static str,
    pub row: u8,
    pub col: u8,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub action: Action,
}

/// HID usages (USB HID Usage Tables, page 0x07) of the PC keys VICE's
/// positional keymap (`C64/gtk3_pos.vkm`, `sdl_pos.vkm`) listens to.
pub mod usage {
    pub const A: u8 = 0x04;
    pub const N1: u8 = 0x1E;
    pub const N0: u8 = 0x27;
    pub const RETURN: u8 = 0x28;
    pub const ESCAPE: u8 = 0x29;
    pub const BACKSPACE: u8 = 0x2A;
    pub const TAB: u8 = 0x2B;
    pub const SPACE: u8 = 0x2C;
    pub const MINUS: u8 = 0x2D;
    pub const EQUAL: u8 = 0x2E;
    pub const LEFT_BRACKET: u8 = 0x2F;
    pub const RIGHT_BRACKET: u8 = 0x30;
    pub const BACKSLASH: u8 = 0x31;
    pub const SEMICOLON: u8 = 0x33;
    pub const APOSTROPHE: u8 = 0x34;
    pub const GRAVE: u8 = 0x35;
    pub const COMMA: u8 = 0x36;
    pub const PERIOD: u8 = 0x37;
    pub const SLASH: u8 = 0x38;
    pub const F1: u8 = 0x3A;
    pub const F3: u8 = 0x3C;
    pub const F5: u8 = 0x3E;
    pub const F7: u8 = 0x40;
    pub const HOME: u8 = 0x4A;
    pub const PAGE_UP: u8 = 0x4B;
    pub const END: u8 = 0x4D;
    pub const PAGE_DOWN: u8 = 0x4E;
    pub const RIGHT: u8 = 0x4F;
    pub const DOWN: u8 = 0x51;
    /// Reported in every key slot when more keys are down than fit.
    pub const ERROR_ROLL_OVER: u8 = 0x01;

    /// Modifier bits.
    pub const LEFT_CTRL: u8 = 0x01;
    pub const LEFT_SHIFT: u8 = 0x02;
    pub const RIGHT_SHIFT: u8 = 0x20;
}

/// Turns the SIO GPIO input word into a column bitmap: bit `c` is set when
/// column `c`'s pin reads low (its switch is closed onto the driven row).
pub fn columns_from_gpio(bank: u32) -> u32 {
    let mut cols = 0;
    for (c, &pin) in COL_PINS.iter().enumerate() {
        if bank & (1 << pin) == 0 {
            cols |= 1 << c;
        }
    }
    cols
}

const fn key(label: &'static str, row: u8, col: u8, x: u8, w: u8, action: Action) -> KeyDef {
    // Matrix row r is board row r, so a key's row is also its `y`.
    KeyDef { label, row, col, x, y: row, w, action }
}

use Action::{Key, Modifier, ShiftLock};
use usage as u;

/// The keyboard, row by row as on the C64. The main block is 16u wide; the
/// function keys sit in their own column on the right, like on the C64.
#[rustfmt::skip]
pub static KEYS: [KeyDef; 66] = [
    key("SPACE",      4,  0, 19, 25, Key(u::SPACE)),

    key("←",          0,  0,  0, 4, Key(u::GRAVE)),
    key("1",          0,  1,  4, 4, Key(u::N1)),
    key("2",          0,  2,  8, 4, Key(u::N1 + 1)),
    key("3",          0,  3, 12, 4, Key(u::N1 + 2)),
    key("4",          0,  4, 16, 4, Key(u::N1 + 3)),
    key("5",          0,  5, 20, 4, Key(u::N1 + 4)),
    key("6",          0,  6, 24, 4, Key(u::N1 + 5)),
    key("7",          0,  7, 28, 4, Key(u::N1 + 6)),
    key("8",          0,  8, 32, 4, Key(u::N1 + 7)),
    key("9",          0,  9, 36, 4, Key(u::N1 + 8)),
    key("0",          0, 10, 40, 4, Key(u::N0)),
    key("+",          0, 11, 44, 4, Key(u::MINUS)),
    key("-",          0, 12, 48, 4, Key(u::EQUAL)),
    key("£",          0, 13, 52, 4, Key(u::END)),
    key("CLR/HOME",   0, 14, 56, 4, Key(u::HOME)),
    key("INST/DEL",   0, 15, 60, 4, Key(u::BACKSPACE)),
    key("F1",         0, 16, 67, 6, Key(u::F1)),

    key("CTRL",       1,  0,  0, 6, Key(u::TAB)),
    key("Q",          1,  1,  6, 4, Key(u::A + 16)),
    key("W",          1,  2, 10, 4, Key(u::A + 22)),
    key("E",          1,  3, 14, 4, Key(u::A + 4)),
    key("R",          1,  4, 18, 4, Key(u::A + 17)),
    key("T",          1,  5, 22, 4, Key(u::A + 19)),
    key("Y",          1,  6, 26, 4, Key(u::A + 24)),
    key("U",          1,  7, 30, 4, Key(u::A + 20)),
    key("I",          1,  8, 34, 4, Key(u::A + 8)),
    key("O",          1,  9, 38, 4, Key(u::A + 14)),
    key("P",          1, 10, 42, 4, Key(u::A + 15)),
    key("@",          1, 11, 46, 4, Key(u::LEFT_BRACKET)),
    key("*",          1, 12, 50, 4, Key(u::RIGHT_BRACKET)),
    key("↑",          1, 13, 54, 4, Key(u::BACKSLASH)),
    key("RESTORE",    1, 14, 58, 6, Key(u::PAGE_UP)),
    key("F3",         1, 16, 67, 6, Key(u::F3)),

    key("RUN/STOP",   2,  0,  0, 4, Key(u::ESCAPE)),
    key("SHIFT LOCK", 2,  1,  4, 4, ShiftLock),
    key("A",          2,  2,  8, 4, Key(u::A)),
    key("S",          2,  3, 12, 4, Key(u::A + 18)),
    key("D",          2,  4, 16, 4, Key(u::A + 3)),
    key("F",          2,  5, 20, 4, Key(u::A + 5)),
    key("G",          2,  6, 24, 4, Key(u::A + 6)),
    key("H",          2,  7, 28, 4, Key(u::A + 7)),
    key("J",          2,  8, 32, 4, Key(u::A + 9)),
    key("K",          2,  9, 36, 4, Key(u::A + 10)),
    key("L",          2, 10, 40, 4, Key(u::A + 11)),
    key(":",          2, 11, 44, 4, Key(u::SEMICOLON)),
    key(";",          2, 12, 48, 4, Key(u::APOSTROPHE)),
    key("=",          2, 13, 52, 4, Key(u::PAGE_DOWN)),
    key("RETURN",     2, 14, 56, 8, Key(u::RETURN)),
    key("F5",         2, 16, 67, 6, Key(u::F5)),

    key("C=",         3,  0,  0, 4, Modifier(u::LEFT_CTRL)),
    key("LSHIFT",     3,  1,  4, 6, Modifier(u::LEFT_SHIFT)),
    key("Z",          3,  2, 10, 4, Key(u::A + 25)),
    key("X",          3,  3, 14, 4, Key(u::A + 23)),
    key("C",          3,  4, 18, 4, Key(u::A + 2)),
    key("V",          3,  5, 22, 4, Key(u::A + 21)),
    key("B",          3,  6, 26, 4, Key(u::A + 1)),
    key("N",          3,  7, 30, 4, Key(u::A + 13)),
    key("M",          3,  8, 34, 4, Key(u::A + 12)),
    key(",",          3,  9, 38, 4, Key(u::COMMA)),
    key(".",          3, 10, 42, 4, Key(u::PERIOD)),
    key("/",          3, 11, 46, 4, Key(u::SLASH)),
    key("RSHIFT",     3, 12, 50, 6, Modifier(u::RIGHT_SHIFT)),
    key("CRSR UD",    3, 13, 56, 4, Key(u::DOWN)),
    key("CRSR LR",    3, 14, 60, 4, Key(u::RIGHT)),
    key("F7",         3, 16, 67, 6, Key(u::F7)),
];

fn write_list(out: &mut impl core::fmt::Write, pins: &[u8]) -> core::fmt::Result {
    out.write_char('[')?;
    for (i, p) in pins.iter().enumerate() {
        if i > 0 {
            out.write_char(',')?;
        }
        write!(out, "{p}")?;
    }
    out.write_char(']')
}

/// Writes the layout and matrix pins as JSON, for the PCB generator.
pub fn write_json(out: &mut impl core::fmt::Write) -> core::fmt::Result {
    out.write_str("{\"rows\":")?;
    write_list(out, &ROW_PINS)?;
    out.write_str(",\"cols\":")?;
    write_list(out, &COL_PINS)?;
    out.write_str(",\"keys\":[\n")?;
    for (i, k) in KEYS.iter().enumerate() {
        let sep = if i + 1 < KEYS.len() { "," } else { "" };
        writeln!(
            out,
            "{{\"label\":\"{}\",\"row\":{},\"col\":{},\"x\":{},\"y\":{},\"w\":{}}}{sep}",
            k.label, k.row, k.col, k.x, k.y, k.w
        )?;
    }
    writeln!(out, "]}}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn key(label: &str) -> &'static KeyDef {
        KEYS.iter().find(|k| k.label == label).unwrap_or_else(|| panic!("no key {label}"))
    }

    #[test]
    fn has_all_66_c64_keys_with_unique_labels() {
        assert_eq!(KEYS.len(), 66);
        let labels: HashSet<_> = KEYS.iter().map(|k| k.label).collect();
        assert_eq!(labels.len(), 66);
    }

    #[test]
    fn every_key_has_its_own_matrix_position_inside_the_matrix() {
        let mut seen = HashSet::new();
        for k in &KEYS {
            assert!((k.row as usize) < ROWS && (k.col as usize) < COLS, "{}", k.label);
            assert!(seen.insert((k.row, k.col)), "{} shares a switch", k.label);
        }
    }

    #[test]
    fn keys_on_a_row_do_not_overlap_and_stay_on_the_board() {
        for a in &KEYS {
            assert!(a.w >= 4, "{} narrower than 1u", a.label);
            assert!(a.x as u32 + a.w as u32 <= 73, "{} past the right edge", a.label);
            for b in KEYS.iter().filter(|b| b.y == a.y && b.label != a.label) {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x, "{} overlaps {}", a.label, b.label);
            }
        }
    }

    #[test]
    fn main_block_rows_are_16_units_wide_like_the_c64() {
        for y in 0..4 {
            let row: Vec<_> = KEYS.iter().filter(|k| k.y == y && k.x < 64).collect();
            let width: u32 = row.iter().map(|k| k.w as u32).sum();
            assert_eq!(width, 64, "row {y}");
        }
    }

    #[test]
    fn rows_follow_the_c64_key_order() {
        let order = |y: u8| {
            let mut row: Vec<_> = KEYS.iter().filter(|k| k.y == y).collect();
            row.sort_by_key(|k| k.x);
            row.iter().map(|k| k.label).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(order(0), "← 1 2 3 4 5 6 7 8 9 0 + - £ CLR/HOME INST/DEL F1");
        assert_eq!(order(1), "CTRL Q W E R T Y U I O P @ * ↑ RESTORE F3");
        assert_eq!(order(2), "RUN/STOP SHIFT LOCK A S D F G H J K L : ; = RETURN F5");
        assert_eq!(order(3), "C= LSHIFT Z X C V B N M , . / RSHIFT CRSR UD CRSR LR F7");
        assert_eq!(order(4), "SPACE");
    }

    #[test]
    fn special_key_sizes() {
        assert_eq!(key("CTRL").w, 6);
        assert_eq!(key("RESTORE").w, 6);
        assert_eq!(key("RETURN").w, 8);
        assert_eq!(key("LSHIFT").w, 6);
        assert_eq!(key("RSHIFT").w, 6);
        // 6.25u: the standard spacebar size, so keycaps and stabilizers exist.
        assert_eq!((key("SPACE").x, key("SPACE").w), (19, 25));
        for f in ["F1", "F3", "F5", "F7"] {
            assert_eq!((key(f).x, key(f).w), (67, 6), "{f}");
        }
    }

    /// The PC key VICE's positional keymap (gtk3_pos.vkm) puts on each C64
    /// key, by keysym, and that keysym's HID usage.
    #[test]
    fn keys_send_what_vices_positional_keymap_expects() {
        let hid = |keysym: &str| -> Action {
            let k = |u| Action::Key(u);
            match keysym {
                "grave" => k(0x35),
                "minus" => k(0x2D),
                "equal" => k(0x2E),
                "End" => k(0x4D),
                "Home" => k(0x4A),
                "BackSpace" => k(0x2A),
                "Tab" => k(0x2B),
                "bracketleft" => k(0x2F),
                "bracketright" => k(0x30),
                "backslash" => k(0x31),
                "Page_Up" => k(0x4B),
                "Escape" => k(0x29),
                "semicolon" => k(0x33),
                "apostrophe" => k(0x34),
                "Page_Down" => k(0x4E),
                "Return" => k(0x28),
                "comma" => k(0x36),
                "period" => k(0x37),
                "slash" => k(0x38),
                "Down" => k(0x51),
                "Right" => k(0x4F),
                "F1" => k(0x3A),
                "F3" => k(0x3C),
                "F5" => k(0x3E),
                "F7" => k(0x40),
                "space" => k(0x2C),
                "Control_L" => Action::Modifier(0x01),
                "Shift_L" => Action::Modifier(0x02),
                "Shift_R" => Action::Modifier(0x20),
                _ => panic!("unknown keysym {keysym}"),
            }
        };
        let expected = [
            ("←", "grave"),
            ("+", "minus"),
            ("-", "equal"),
            ("£", "End"),
            ("CLR/HOME", "Home"),
            ("INST/DEL", "BackSpace"),
            ("CTRL", "Tab"),
            ("@", "bracketleft"),
            ("*", "bracketright"),
            ("↑", "backslash"),
            ("RESTORE", "Page_Up"),
            ("RUN/STOP", "Escape"),
            (":", "semicolon"),
            (";", "apostrophe"),
            ("=", "Page_Down"),
            ("RETURN", "Return"),
            ("C=", "Control_L"),
            ("LSHIFT", "Shift_L"),
            (",", "comma"),
            (".", "period"),
            ("/", "slash"),
            ("RSHIFT", "Shift_R"),
            ("CRSR UD", "Down"),
            ("CRSR LR", "Right"),
            ("F1", "F1"),
            ("F3", "F3"),
            ("F5", "F5"),
            ("F7", "F7"),
            ("SPACE", "space"),
        ];
        for (label, keysym) in expected {
            assert_eq!(key(label).action, hid(keysym), "{label} should send {keysym}");
        }
        for (i, d) in "1234567890".chars().enumerate() {
            assert_eq!(key(&d.to_string()).action, Action::Key(0x1E + i as u8), "{d}");
        }
        for (i, l) in ('A'..='Z').enumerate() {
            assert_eq!(key(&l.to_string()).action, Action::Key(0x04 + i as u8), "{l}");
        }
        assert_eq!(key("SHIFT LOCK").action, Action::ShiftLock);
    }

    #[test]
    fn matrix_pins_are_distinct_pico_header_gpios() {
        let all: Vec<u8> = ROW_PINS.iter().chain(&COL_PINS).copied().collect();
        let unique: HashSet<_> = all.iter().collect();
        assert_eq!(unique.len(), ROWS + COLS);
        // GP23-25 and GP29 are wired on the Pico itself, not to its header.
        for p in all {
            assert!(p <= 22 || (26..=28).contains(&p), "GP{p} is not on the header");
        }
    }

    #[test]
    fn columns_from_gpio_reports_low_column_pins_as_pressed() {
        assert_eq!(columns_from_gpio(u32::MAX), 0);
        let low = |pins: &[u8]| !pins.iter().fold(0u32, |m, &p| m | 1 << p);
        assert_eq!(columns_from_gpio(low(&[COL_PINS[0]])), 1);
        assert_eq!(columns_from_gpio(low(&[COL_PINS[16]])), 1 << 16);
        assert_eq!(columns_from_gpio(low(&[COL_PINS[3], COL_PINS[9]])), 1 << 3 | 1 << 9);
        // Row pins and unused pins never show up as columns.
        assert_eq!(columns_from_gpio(low(&ROW_PINS)), 0);
        assert_eq!(columns_from_gpio(low(&[25, 28])), 0);
        assert_eq!(columns_from_gpio(0), (1 << COLS) - 1);
    }

    #[test]
    fn json_lists_pins_and_every_key() {
        let mut s = String::new();
        write_json(&mut s).unwrap();
        assert!(s.starts_with(
            "{\"rows\":[17,18,19,20,21],\"cols\":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16],\"keys\":[\n"
        ));
        assert!(s.ends_with("]}\n"));
        assert!(s.contains("{\"label\":\"RETURN\",\"row\":2,\"col\":14,\"x\":56,\"y\":2,\"w\":8},\n"));
        assert!(s.contains("{\"label\":\"F7\",\"row\":3,\"col\":16,\"x\":67,\"y\":3,\"w\":6}\n]}"));
        assert_eq!(s.matches("\"label\"").count(), 66);
        for k in &KEYS {
            assert!(!k.label.contains(['"', '\\']), "{} needs escaping", k.label);
        }
    }
}

//! Turns raw matrix scans into USB HID boot-keyboard reports.

use crate::debounce::Debouncer;
use crate::layout::{Action, KEYS, Matrix, ROWS, usage};

/// A boot-keyboard input report: modifiers, reserved, six key usages.
pub type Report = [u8; 8];

pub struct Keyboard {
    debouncer: Debouncer,
    /// The debounced matrix of the previous scan, to see SHIFT LOCK go down.
    pressed: Matrix,
    shift_locked: bool,
    sent: Report,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Keyboard {
    pub const fn new() -> Self {
        Self { debouncer: Debouncer::new(), pressed: [0; ROWS], shift_locked: false, sent: [0; 8] }
    }

    /// Feeds one raw scan; returns the report to send when it changed.
    pub fn update(&mut self, raw: &Matrix) -> Option<Report> {
        let pressed = *self.debouncer.update(raw);
        let mut report: Report = [0; 8];
        let mut slots = 0;
        for k in &KEYS {
            let bit = 1 << k.col;
            if pressed[k.row as usize] & bit == 0 {
                continue;
            }
            match k.action {
                Action::Modifier(m) => report[0] |= m,
                Action::ShiftLock if self.pressed[k.row as usize] & bit == 0 => {
                    self.shift_locked = !self.shift_locked;
                }
                Action::ShiftLock => {}
                Action::Key(_) if slots == 6 => {
                    report[2..].fill(usage::ERROR_ROLL_OVER);
                }
                Action::Key(u) => {
                    report[2 + slots] = u;
                    slots += 1;
                }
            }
        }
        if self.shift_locked {
            report[0] |= usage::LEFT_SHIFT;
        }
        self.pressed = pressed;
        if report == self.sent {
            return None;
        }
        self.sent = report;
        Some(report)
    }

    /// Whether SHIFT LOCK is engaged (the firmware shows it on the Pico LED).
    pub fn shift_locked(&self) -> bool {
        self.shift_locked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debounce::DEBOUNCE_SCANS;
    use crate::layout::{KEYS, ROWS, usage};

    fn matrix(labels: &[&str]) -> Matrix {
        let mut m = [0; ROWS];
        for label in labels {
            let k = KEYS.iter().find(|k| k.label == *label).unwrap();
            m[k.row as usize] |= 1 << k.col;
        }
        m
    }

    /// Holds `labels` down long enough to debounce; returns every report sent.
    fn hold(kb: &mut Keyboard, labels: &[&str]) -> Vec<Report> {
        let m = matrix(labels);
        (0..DEBOUNCE_SCANS * 2).filter_map(|_| kb.update(&m)).collect()
    }

    fn report(modifiers: u8, keys: &[u8]) -> Report {
        let mut r = [0; 8];
        r[0] = modifiers;
        r[2..2 + keys.len()].copy_from_slice(keys);
        r
    }

    #[test]
    fn nothing_is_sent_while_nothing_changes() {
        let mut kb = Keyboard::new();
        assert_eq!(hold(&mut kb, &[]), Vec::<Report>::new());
    }

    #[test]
    fn a_key_is_sent_once_when_pressed_and_once_when_released() {
        let mut kb = Keyboard::new();
        assert_eq!(hold(&mut kb, &["A"]), vec![report(0, &[usage::A])]);
        assert_eq!(hold(&mut kb, &["A"]), Vec::<Report>::new());
        assert_eq!(hold(&mut kb, &[]), vec![report(0, &[])]);
    }

    #[test]
    fn modifiers_go_in_the_modifier_byte() {
        let mut kb = Keyboard::new();
        assert_eq!(
            hold(&mut kb, &["LSHIFT", "C=", "RSHIFT", "2"]),
            vec![report(usage::LEFT_SHIFT | usage::LEFT_CTRL | usage::RIGHT_SHIFT, &[usage::N1 + 1])]
        );
    }

    #[test]
    fn six_keys_fit_and_modifiers_do_not_take_a_slot() {
        let mut kb = Keyboard::new();
        let sent = hold(&mut kb, &["LSHIFT", "Q", "W", "E", "R", "T", "Y"]);
        let q = usage::A + 16;
        let (w, e, r, t, y) = (usage::A + 22, usage::A + 4, usage::A + 17, usage::A + 19, usage::A + 24);
        assert_eq!(sent, vec![report(usage::LEFT_SHIFT, &[q, w, e, r, t, y])]);
    }

    #[test]
    fn a_seventh_key_reports_roll_over_and_keeps_modifiers() {
        let mut kb = Keyboard::new();
        let sent = hold(&mut kb, &["C=", "Q", "W", "E", "R", "T", "Y", "U"]);
        assert_eq!(sent, vec![report(usage::LEFT_CTRL, &[usage::ERROR_ROLL_OVER; 6])]);
    }

    #[test]
    fn shift_lock_latches_left_shift_until_pressed_again() {
        let mut kb = Keyboard::new();
        assert!(!kb.shift_locked());
        assert_eq!(hold(&mut kb, &["SHIFT LOCK"]), vec![report(usage::LEFT_SHIFT, &[])]);
        assert!(kb.shift_locked());
        assert_eq!(hold(&mut kb, &[]), Vec::<Report>::new());
        assert_eq!(hold(&mut kb, &["A"]), vec![report(usage::LEFT_SHIFT, &[usage::A])]);
        assert_eq!(hold(&mut kb, &[]), vec![report(usage::LEFT_SHIFT, &[])]);
        assert_eq!(hold(&mut kb, &["SHIFT LOCK"]), vec![report(0, &[])]);
        assert!(!kb.shift_locked());
        assert_eq!(hold(&mut kb, &[]), Vec::<Report>::new());
        assert!(!kb.shift_locked());
    }

    #[test]
    fn shift_lock_does_not_take_a_key_slot() {
        let mut kb = Keyboard::new();
        let sent = hold(&mut kb, &["SHIFT LOCK", "1", "2", "3", "4", "5", "6"]);
        let digits: Vec<u8> = (0..6).map(|i| usage::N1 + i).collect();
        assert_eq!(sent, vec![report(usage::LEFT_SHIFT, &digits)]);
    }
}
